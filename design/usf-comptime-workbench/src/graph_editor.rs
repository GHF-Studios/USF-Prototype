use std::{fs, path::PathBuf};

use eframe::egui;
use usf_poc_composition::{AccessMode, Catalog, FieldBinding, FieldUse, Graph, Node, NodeId};

pub(super) struct GraphEditor {
    path: PathBuf,
    graph: Graph,
    catalog: Catalog,
    selected_node: Option<NodeId>,
    selected_unit: String,
    status: String,
    dirty: bool,
}

impl GraphEditor {
    pub(super) fn load(path: PathBuf, catalog: Catalog) -> Result<Self, String> {
        let source =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let graph: Graph =
            toml::from_str(&source).map_err(|error| format!("{}: {error}", path.display()))?;
        let status = match graph.validate(&catalog) {
            Ok(()) => "Graph loaded".into(),
            Err(errors) => format!("{} graph validation issue(s)", errors.len()),
        };
        Ok(Self {
            path,
            graph,
            catalog,
            selected_node: None,
            selected_unit: String::new(),
            status,
            dirty: false,
        })
    }

    pub(super) fn failed(path: PathBuf, error: String, catalog: Catalog) -> Self {
        let selected_unit = catalog
            .units()
            .next()
            .map(|unit| unit.id.clone())
            .unwrap_or_default();
        Self {
            path,
            graph: Graph::default(),
            catalog,
            selected_node: None,
            selected_unit,
            status: error,
            dirty: false,
        }
    }

    fn add_selected_unit(&mut self) {
        let Some(unit) = self.catalog.get(&self.selected_unit).cloned() else {
            return;
        };
        let base = unit.id.replace('-', "_");
        let mut suffix = self.graph.nodes.len() + 1;
        let id = loop {
            let candidate = format!("{base}_{suffix}");
            if self.graph.nodes.iter().all(|node| node.id.0 != candidate) {
                break candidate;
            }
            suffix += 1;
        };
        let node_id = NodeId(id);
        self.graph
            .nodes
            .push(Node::new(node_id.clone(), unit.id.clone()));
        let mut ambiguous = Vec::new();
        for port in &unit.fields {
            let candidates: Vec<usize> = self
                .graph
                .fields
                .iter()
                .enumerate()
                .filter(|(_, field)| {
                    field.value_type == port.value_type
                        && field.domain == port.domain
                        && match port.access {
                            AccessMode::Initialize => !field.uses.iter().any(|usage| {
                                self.graph
                                    .nodes
                                    .iter()
                                    .find(|node| node.id == usage.node)
                                    .and_then(|node| self.catalog.get(&node.unit))
                                    .and_then(|unit| {
                                        unit.fields.iter().find(|field| field.id == usage.port)
                                    })
                                    .is_some_and(|field| field.access == AccessMode::Initialize)
                            }),
                            AccessMode::Read | AccessMode::Write | AccessMode::ReadWrite => {
                                field.uses.iter().any(|usage| {
                                    self.graph
                                        .nodes
                                        .iter()
                                        .find(|node| node.id == usage.node)
                                        .and_then(|node| self.catalog.get(&node.unit))
                                        .and_then(|unit| {
                                            unit.fields.iter().find(|field| field.id == usage.port)
                                        })
                                        .is_some_and(|field| field.access == AccessMode::Initialize)
                                })
                            }
                        }
                })
                .map(|(index, _)| index)
                .collect();
            if candidates.len() == 1 {
                self.graph.fields[candidates[0]]
                    .uses
                    .push(FieldUse::new(node_id.clone(), port.id.clone()));
            } else if candidates.len() > 1 {
                ambiguous.push(port.id.clone());
            } else {
                let base_binding_id = format!("{}_{}", port.value_type.to_lowercase(), suffix);
                let mut binding_id = base_binding_id.clone();
                let mut collision = 2;
                while self.graph.fields.iter().any(|field| field.id == binding_id) {
                    binding_id = format!("{base_binding_id}_{collision}");
                    collision += 1;
                }
                self.graph.fields.push(FieldBinding {
                    id: binding_id,
                    value_type: port.value_type.clone(),
                    domain: port.domain.clone(),
                    rust_key_type: port.suggested_rust_key_type.clone(),
                    uses: vec![FieldUse::new(node_id.clone(), port.id.clone())],
                });
            }
        }
        self.selected_node = Some(node_id);
        self.dirty = true;
        self.status = if ambiguous.is_empty() {
            format!("Added Rust unit `{}`", unit.id)
        } else {
            format!(
                "Added Rust unit `{}`; choose a field binding for ambiguous port(s): {}",
                unit.id,
                ambiguous.join(", ")
            )
        };
    }

    fn remove_selected_node(&mut self) {
        let Some(selected) = self.selected_node.take() else {
            return;
        };
        self.graph.nodes.retain(|node| node.id != selected);
        self.graph
            .values
            .retain(|edge| edge.from_node != selected && edge.to_node != selected);
        for field in &mut self.graph.fields {
            field.uses.retain(|usage| usage.node != selected);
        }
        self.graph.fields.retain(|field| !field.uses.is_empty());
        self.dirty = true;
        self.status = format!("Removed node `{}`", selected.0);
    }

    fn move_selected_node(&mut self, offset: isize) {
        let Some(selected) = self.selected_node.as_ref() else {
            return;
        };
        let Some(index) = self
            .graph
            .nodes
            .iter()
            .position(|node| &node.id == selected)
        else {
            return;
        };
        let destination =
            (index as isize + offset).clamp(0, self.graph.nodes.len() as isize - 1) as usize;
        if destination != index {
            let node = self.graph.nodes.remove(index);
            self.graph.nodes.insert(destination, node);
            self.dirty = true;
        }
    }

    fn save(&mut self) {
        let result = toml::to_string_pretty(&self.graph)
            .map_err(|error| error.to_string())
            .and_then(|source| fs::write(&self.path, source).map_err(|error| error.to_string()));
        match result {
            Ok(()) => {
                self.dirty = false;
                self.status = format!("Saved {}", self.path.display());
            }
            Err(error) => self.status = format!("Save failed: {error}"),
        }
    }

    fn render(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Rust Node Graph");
            ui.separator();
            ui.label(self.path.display().to_string());
            if self.dirty {
                ui.label("● unsaved");
            }
            if ui.button("Save graph").clicked() {
                self.save();
            }
        });
        ui.label("Nodes are authored Rust adapters. Shared field bindings represent persistent state access.");
        ui.separator();

        let mut add = false;
        let mut remove = false;
        let mut move_up = false;
        let mut move_down = false;
        ui.columns(3, |columns| {
            columns[0].heading("Rust units");
            columns[0].label("Select an authored Rust unit, then add it to the composition.");
            egui::ComboBox::from_id_salt("rust-unit-picker")
                .selected_text(
                    self.catalog
                        .get(&self.selected_unit)
                        .map(|unit| unit.id.as_str())
                        .unwrap_or("Choose a unit"),
                )
                .show_ui(&mut columns[0], |ui| {
                    for unit in self.catalog.units() {
                        ui.selectable_value(&mut self.selected_unit, unit.id.clone(), &unit.id);
                    }
                });
            if columns[0].button("Add node").clicked() {
                add = true;
            }
            columns[0].separator();
            for unit in self.catalog.units() {
                columns[0].group(|ui| {
                    ui.strong(&unit.id);
                    ui.monospace(&unit.rust_path);
                    for port in &unit.fields {
                        ui.small(format!(
                            "{}: {} / {}",
                            port.id,
                            port.value_type,
                            access_label(port.access)
                        ));
                    }
                });
            }

            columns[1].heading("Composition order");
            columns[1].label("The POC build emits calls in this order.");
            for node in &self.graph.nodes {
                let unit = self.catalog.get(&node.unit);
                let title = format!("{}  ·  {}", node.id.0, node.unit);
                let response = columns[1]
                    .selectable_label(self.selected_node.as_ref() == Some(&node.id), title);
                if response.clicked() {
                    self.selected_node = Some(node.id.clone());
                }
                if let Some(unit) = unit {
                    columns[1].monospace(&unit.rust_path);
                }
            }
            columns[1].horizontal(|ui| {
                move_up = ui.button("Move up").clicked();
                move_down = ui.button("Move down").clicked();
                remove = ui.button("Remove selected").clicked();
            });

            columns[2].heading("Persistent field contracts");
            columns[2].small("Rust key paths select typed fields. Adapters perform access; the POC build checks key paths against Rust.");
            for field in &mut self.graph.fields {
                columns[2].group(|ui| {
                    ui.strong(&field.id);
                    ui.label(format!("{} · {}", field.value_type, field.domain));
                    ui.horizontal(|ui| {
                        ui.label("Rust key");
                        ui.text_edit_singleline(&mut field.rust_key_type);
                    });
                    for usage in &field.uses {
                        let node = self.graph.nodes.iter().find(|node| node.id == usage.node);
                        let access = node
                            .and_then(|node| self.catalog.get(&node.unit))
                            .and_then(|unit| unit.fields.iter().find(|port| port.id == usage.port))
                            .map(|port| access_label(port.access))
                            .unwrap_or("unknown access");
                        ui.label(format!("{} · {} ({access})", usage.node.0, usage.port));
                    }
                });
            }
        });

        if add {
            self.add_selected_unit();
        }
        if remove {
            self.remove_selected_node();
        }
        if move_up {
            self.move_selected_node(-1);
        }
        if move_down {
            self.move_selected_node(1);
        }

        ui.separator();
        ui.small("This first graph emits Rust adapter calls in order. Declared value ports are preflight metadata; value edges do not yet emit data-flow code.");
        match self.graph.validate(&self.catalog) {
            Ok(()) => {
                ui.colored_label(
                    egui::Color32::LIGHT_GREEN,
                    "Declared graph contracts are compatible.",
                );
            }
            Err(errors) => {
                ui.colored_label(
                    egui::Color32::LIGHT_RED,
                    format!("{} graph issue(s)", errors.len()),
                );
                for error in errors {
                    ui.label(error.to_string());
                }
            }
        };
        ui.label(&self.status);
    }
}

impl eframe::App for GraphEditor {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}

fn access_label(access: AccessMode) -> &'static str {
    match access {
        AccessMode::Initialize => "initialize",
        AccessMode::Read => "read",
        AccessMode::Write => "write",
        AccessMode::ReadWrite => "read/write",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_and_removing_a_node_updates_its_field_binding() {
        let catalog = gravity_catalog();
        let graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let mut editor = GraphEditor {
            path: PathBuf::from("gravity.toml"),
            graph,
            catalog,
            selected_node: None,
            selected_unit: "advance-point-masses".into(),
            status: String::new(),
            dirty: false,
        };

        editor.add_selected_unit();
        assert_eq!(editor.graph.fields[0].uses.len(), 3);
        editor.remove_selected_node();
        assert_eq!(editor.graph.fields[0].uses.len(), 2);
    }

    #[test]
    fn adding_another_initializer_requires_a_distinct_rust_field_key() {
        let catalog = gravity_catalog();
        let graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let mut editor = GraphEditor {
            path: PathBuf::from("gravity.toml"),
            graph,
            catalog,
            selected_node: None,
            selected_unit: "initialize-point-masses".into(),
            status: String::new(),
            dirty: false,
        };

        editor.add_selected_unit();

        assert_eq!(editor.graph.fields.len(), 2);
        assert!(editor
            .graph
            .validate(&editor.catalog)
            .unwrap_err()
            .iter()
            .any(|error| matches!(
                error,
                usf_poc_composition::GraphError::DuplicateFieldKeyType(_)
            )));
        editor.graph.fields[1].rust_key_type = "crate::gravity::AnotherPointMasses".into();
        assert_eq!(editor.graph.validate(&editor.catalog), Ok(()));
    }

    #[test]
    fn save_and_reload_preserve_graph_edits() {
        let graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let path = std::env::temp_dir().join(format!("usf-graph-{}.toml", std::process::id()));
        let catalog = gravity_catalog();
        let mut editor = GraphEditor {
            path: path.clone(),
            graph,
            catalog: catalog.clone(),
            selected_node: None,
            selected_unit: "initialize-point-masses".into(),
            status: String::new(),
            dirty: false,
        };
        editor.graph.nodes[0].id = NodeId("renamed-in-editor".into());
        editor.dirty = true;
        editor.save();

        let loaded = GraphEditor::load(path.clone(), catalog).unwrap();
        assert_eq!(loaded.graph.nodes[0].id, NodeId("renamed-in-editor".into()));
        let _ = fs::remove_file(path);
    }

    fn gravity_catalog() -> Catalog {
        Catalog::from_toml(include_str!("../../usf-poc/graphs/rust-units.toml")).unwrap()
    }
}
