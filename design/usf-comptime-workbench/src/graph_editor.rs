use std::{fs, path::PathBuf};

use eframe::egui;
use usf_poc_composition::{
    AccessMode, Catalog, FieldBinding, FieldUse, Graph, Node, NodeId, ValueConnection,
};

pub(super) struct GraphEditor {
    path: PathBuf,
    graph: Graph,
    catalog: Catalog,
    selected_node: Option<NodeId>,
    selected_unit: String,
    pending_output: Option<(NodeId, String)>,
    clone_value: bool,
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
            pending_output: None,
            clone_value: false,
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
            pending_output: None,
            clone_value: false,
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
        let mut node = Node::new(node_id.clone(), unit.id.clone());
        if let Some(default_variant) = &unit.default_variant {
            node.variant = Some(default_variant.clone());
        }
        self.graph.nodes.push(node);
        let Ok(signature) = self
            .catalog
            .resolve(&unit.id, unit.default_variant.as_deref())
        else {
            self.status = format!("Could not resolve default signature for `{}`", unit.id);
            return;
        };
        let mut ambiguous_inputs = Vec::new();
        let mut ambiguous_fields = Vec::new();
        let mut unconnected_inputs = Vec::new();
        for input in signature.inputs {
            let sources: Vec<_> = self
                .graph
                .nodes
                .iter()
                .filter(|node| node.id != node_id)
                .filter_map(|node| {
                    self.catalog
                        .resolve(&node.unit, node.variant.as_deref())
                        .ok()
                        .map(|unit| (node, unit))
                })
                .flat_map(|(node, unit)| {
                    unit.outputs
                        .iter()
                        .filter(|output| output.value_type == input.value_type)
                        .map(move |output| (node.id.clone(), output.id.clone()))
                })
                .collect();
            match sources.as_slice() {
                [(source_node, source_port)] => {
                    let already_moved = self.graph.values.iter().any(|edge| {
                        edge.from_node == *source_node
                            && edge.from_port == *source_port
                            && edge.transfer == usf_poc_composition::ValueTransfer::Move
                    });
                    let edge = ValueConnection::new(
                        source_node.clone(),
                        source_port.clone(),
                        node_id.clone(),
                        input.id.clone(),
                    );
                    self.graph
                        .values
                        .push(if already_moved { edge.cloned() } else { edge });
                }
                [] => unconnected_inputs.push(input.id.clone()),
                _ => ambiguous_inputs.push(input.id.clone()),
            }
        }
        for port in signature.fields {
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
                                    .and_then(|node| {
                                        self.catalog
                                            .resolve(&node.unit, node.variant.as_deref())
                                            .ok()
                                    })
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
                                        .and_then(|node| {
                                            self.catalog
                                                .resolve(&node.unit, node.variant.as_deref())
                                                .ok()
                                        })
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
                ambiguous_fields.push(port.id.clone());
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
        self.status = if ambiguous_inputs.is_empty()
            && ambiguous_fields.is_empty()
            && unconnected_inputs.is_empty()
        {
            format!("Added Rust unit `{}`", unit.id)
        } else {
            format!(
                "Added Rust unit `{}`; unresolved port(s): {}",
                unit.id,
                ambiguous_inputs
                    .iter()
                    .chain(&unconnected_inputs)
                    .chain(&ambiguous_fields)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
    }

    fn remove_selected_node(&mut self) {
        let Some(selected) = self.selected_node.take() else {
            return;
        };
        self.graph.nodes.retain(|node| node.id != selected);
        if self
            .pending_output
            .as_ref()
            .is_some_and(|(node, _)| *node == selected)
        {
            self.pending_output = None;
        }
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

    fn connect_value(
        &mut self,
        source_node: NodeId,
        source_port: String,
        target_node: NodeId,
        target_port: String,
        clone_value: bool,
    ) -> Result<(), String> {
        let source = self
            .graph
            .nodes
            .iter()
            .find(|node| node.id == source_node)
            .and_then(|node| {
                self.catalog
                    .resolve(&node.unit, node.variant.as_deref())
                    .ok()
            })
            .and_then(|unit| unit.outputs.iter().find(|port| port.id == source_port))
            .ok_or_else(|| format!("unknown output `{source_port}` on `{}`", source_node.0))?;
        let target = self
            .graph
            .nodes
            .iter()
            .find(|node| node.id == target_node)
            .and_then(|node| {
                self.catalog
                    .resolve(&node.unit, node.variant.as_deref())
                    .ok()
            })
            .and_then(|unit| unit.inputs.iter().find(|port| port.id == target_port))
            .ok_or_else(|| format!("unknown input `{target_port}` on `{}`", target_node.0))?;
        if source.value_type != target.value_type {
            return Err(format!(
                "type mismatch: `{}` cannot connect to `{}`",
                source.value_type, target.value_type
            ));
        }

        self.graph
            .values
            .retain(|edge| edge.to_node != target_node || edge.to_port != target_port);
        let edge = ValueConnection::new(source_node, source_port, target_node, target_port);
        self.graph
            .values
            .push(if clone_value { edge.cloned() } else { edge });
        self.dirty = true;
        Ok(())
    }

    fn set_node_variant(&mut self, node_id: &NodeId, variant: String) {
        if let Some(node) = self.graph.nodes.iter_mut().find(|node| &node.id == node_id) {
            if node.variant.as_deref() != Some(&variant) {
                node.variant = Some(variant);
                if self
                    .pending_output
                    .as_ref()
                    .is_some_and(|(pending_node, _)| pending_node == node_id)
                {
                    self.pending_output = None;
                }
                self.dirty = true;
                self.status = format!(
                    "Changed `{}` configuration; existing connections were kept for review",
                    node.id.0
                );
            }
        }
    }

    fn disconnect_value(&mut self, index: usize) {
        if index < self.graph.values.len() {
            self.graph.values.remove(index);
            self.dirty = true;
        }
    }

    fn disconnect_field_use(&mut self, binding_id: &str, node: &NodeId, port: &str) {
        if let Some(binding) = self
            .graph
            .fields
            .iter_mut()
            .find(|binding| binding.id == binding_id)
        {
            let before = binding.uses.len();
            binding
                .uses
                .retain(|usage| usage.node != *node || usage.port != port);
            if binding.uses.len() != before {
                self.dirty = true;
                self.status = format!("Disconnected field access `{}`", port);
            }
        }
        self.graph.fields.retain(|binding| !binding.uses.is_empty());
    }

    fn set_field_key_type(&mut self, field_id: &str, rust_key_type: String) {
        if let Some(field) = self
            .graph
            .fields
            .iter_mut()
            .find(|field| field.id == field_id)
        {
            if field.rust_key_type != rust_key_type {
                field.rust_key_type = rust_key_type;
                self.dirty = true;
            }
        }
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
        let mut clicked_output = None;
        let mut connect_request = None;
        let mut disconnect_index = None;
        let mut contract_changed = false;
        let mut variant_change = None;
        let mut field_use_to_disconnect = None;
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
                    for variant in &unit.variants {
                        ui.small(format!(
                            "{} · {} input(s) / {} output(s)",
                            variant.id,
                            variant.inputs.len(),
                            variant.outputs.len()
                        ));
                    }
                });
            }

            columns[1].heading("Composition order");
            let ordered = self.graph.ordered_rust_calls(&self.catalog).ok();
            columns[1].label(if ordered.is_some() {
                "Effective Rust call order."
            } else {
                "Authored order (fix graph validation issues below)."
            });
            let display_nodes: Vec<_> = ordered
                .as_ref()
                .map(|calls| {
                    calls
                        .iter()
                        .map(|call| (call.node.clone(), call.path.clone()))
                        .collect()
                })
                .unwrap_or_else(|| {
                    self.graph
                        .nodes
                        .iter()
                        .map(|node| {
                            let path = self
                                .catalog
                                .resolve(&node.unit, node.variant.as_deref())
                                .map(|unit| unit.rust_path.to_owned())
                                .unwrap_or_else(|_| "unknown Rust unit".into());
                            (node.id.clone(), path)
                        })
                        .collect()
                });
            for (node_id, rust_path) in display_nodes {
                let Some(node) = self.graph.nodes.iter().find(|node| node.id == node_id) else {
                    continue;
                };
                let unit = self.catalog.get(&node.unit);
                let signature = self
                    .catalog
                    .resolve(&node.unit, node.variant.as_deref())
                    .ok();
                let title = match node.variant.as_deref() {
                    Some(variant) => format!("{}  ·  {}  [{variant}]", node.id.0, node.unit),
                    None => format!("{}  ·  {}", node.id.0, node.unit),
                };
                let response = columns[1]
                    .selectable_label(self.selected_node.as_ref() == Some(&node.id), title);
                if response.clicked() {
                    self.selected_node = Some(node.id.clone());
                }
                columns[1].monospace(rust_path);
                if let Some(unit) = unit {
                    if !unit.variants.is_empty() {
                        let selected = node
                            .variant
                            .as_deref()
                            .or(unit.default_variant.as_deref())
                            .unwrap_or("Choose configuration");
                        egui::ComboBox::from_id_salt(("node-variant", &node.id.0))
                            .selected_text(selected)
                            .show_ui(&mut columns[1], |ui| {
                                for variant in &unit.variants {
                                    if ui
                                        .selectable_label(selected == variant.id, &variant.id)
                                        .clicked()
                                    {
                                        variant_change =
                                            Some((node.id.clone(), variant.id.clone()));
                                    }
                                }
                            });
                    }
                    if let Some(signature) = signature {
                    columns[1].horizontal_wrapped(|ui| {
                        for output in signature.outputs {
                            if ui
                                .small_button(format!("out · {}: {}", output.id, output.value_type))
                                .clicked()
                            {
                                clicked_output = Some((node.id.clone(), output.id.clone()));
                            }
                        }
                        for input in signature.inputs {
                            let connected = self.graph.values.iter().any(|edge| {
                                edge.to_node == node.id && edge.to_port == input.id
                            });
                            let label = if connected { "in ●" } else { "in ○" };
                            if ui
                                .small_button(format!(
                                    "{label} · {}: {}",
                                    input.id, input.value_type
                                ))
                                .clicked()
                            {
                                if let Some((source_node, source_port)) =
                                    self.pending_output.clone()
                                {
                                    connect_request = Some((
                                        source_node,
                                        source_port,
                                        node.id.clone(),
                                        input.id.clone(),
                                        self.clone_value,
                                    ));
                                } else {
                                    self.status = "Choose an output socket first".into();
                                }
                            }
                        }
                    });
                    } else {
                        columns[1].colored_label(
                            egui::Color32::LIGHT_RED,
                            "Choose a valid configuration to repair this node.",
                        );
                    }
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
                        contract_changed |= ui.text_edit_singleline(&mut field.rust_key_type).changed();
                    });
                    for usage in &field.uses {
                        let node = self.graph.nodes.iter().find(|node| node.id == usage.node);
                        let access = node
                            .and_then(|node| {
                                self.catalog
                                    .resolve(&node.unit, node.variant.as_deref())
                                    .ok()
                            })
                            .and_then(|unit| unit.fields.iter().find(|port| port.id == usage.port))
                            .map(|port| access_label(port.access))
                            .unwrap_or("unknown access");
                        ui.horizontal(|ui| {
                            ui.label(format!("{} · {} ({access})", usage.node.0, usage.port));
                            if ui.small_button("×").on_hover_text("Disconnect field access").clicked() {
                                field_use_to_disconnect = Some((
                                    field.id.clone(),
                                    usage.node.clone(),
                                    usage.port.clone(),
                                ));
                            }
                        });
                    }
                });
            }
        });

        if contract_changed {
            self.dirty = true;
        }
        if let Some(output) = clicked_output {
            self.pending_output = Some(output.clone());
            self.status = format!("Selected output {} · {}", output.0 .0, output.1);
        }
        if let Some((from_node, from_port, to_node, to_port, clone_value)) = connect_request {
            match self.connect_value(from_node, from_port, to_node, to_port, clone_value) {
                Ok(()) => self.status = "Connected typed value ports".into(),
                Err(error) => self.status = format!("Connection failed: {error}"),
            }
        }
        if let Some((node, variant)) = variant_change {
            self.set_node_variant(&node, variant);
        }
        if let Some((binding, node, port)) = field_use_to_disconnect {
            self.disconnect_field_use(&binding, &node, &port);
        }
        if let Some(index) = disconnect_index {
            self.disconnect_value(index);
        }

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
        ui.heading("Value connections");
        ui.checkbox(&mut self.clone_value, "Clone this value when connecting");
        if let Some((node, port)) = &self.pending_output {
            ui.label(format!("Pending output: {} · {port}", node.0));
        }
        for (index, edge) in self.graph.values.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{} · {}  →  {} · {}  ({})",
                    edge.from_node.0,
                    edge.from_port,
                    edge.to_node.0,
                    edge.to_port,
                    if edge.transfer == usf_poc_composition::ValueTransfer::Clone {
                        "clone"
                    } else {
                        "move"
                    }
                ));
                if ui.small_button("Disconnect").clicked() {
                    disconnect_index = Some(index);
                }
            });
        }

        ui.separator();
        ui.small("Value connections emit Rust arguments. A clone wire calls `.clone()` and rustc checks that the value supports it.");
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
            pending_output: None,
            clone_value: false,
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
            pending_output: None,
            clone_value: false,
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
        let field_id = editor.graph.fields[1].id.clone();
        editor.set_field_key_type(&field_id, "crate::gravity::AnotherPointMasses".into());
        assert!(editor.dirty);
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
            pending_output: None,
            clone_value: false,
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

    #[test]
    fn value_connections_can_be_replaced_and_disconnected() {
        let catalog = gravity_catalog();
        let graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let mut editor = GraphEditor {
            path: PathBuf::from("gravity.toml"),
            graph,
            catalog,
            selected_node: None,
            selected_unit: "initialize-point-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };

        editor.graph.values.clear();
        editor
            .connect_value(
                NodeId("initial-masses".into()),
                "masses".into(),
                NodeId("initialize-masses".into()),
                "masses".into(),
                true,
            )
            .unwrap();

        assert!(editor.dirty);
        assert_eq!(editor.graph.values.len(), 1);
        assert_eq!(
            editor.graph.values[0].transfer,
            usf_poc_composition::ValueTransfer::Clone
        );
        editor.disconnect_value(0);
        assert!(editor.graph.values.is_empty());
    }

    #[test]
    fn changing_node_configuration_keeps_connections_and_marks_graph_dirty() {
        let catalog = gravity_catalog();
        let graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let connections = graph.values.clone();
        let mut editor = GraphEditor {
            path: PathBuf::from("gravity.toml"),
            graph,
            catalog,
            selected_node: None,
            selected_unit: "take-initial-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };

        editor.set_node_variant(&NodeId("initial-masses".into()), "provided".into());

        assert!(editor.dirty);
        assert_eq!(editor.graph.values, connections);
        assert!(editor.status.contains("connections were kept"));
        assert!(editor
            .graph
            .validate(&editor.catalog)
            .unwrap_err()
            .iter()
            .any(|error| matches!(
                error,
                usf_poc_composition::GraphError::UnboundValueInput { port, .. }
                    if port == "masses"
            )));
    }

    #[test]
    fn field_accesses_can_be_disconnected_from_a_binding() {
        let catalog = gravity_catalog();
        let graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let mut editor = GraphEditor {
            path: PathBuf::from("gravity.toml"),
            graph,
            catalog,
            selected_node: None,
            selected_unit: "advance-point-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };

        editor.disconnect_field_use(
            "point-masses",
            &NodeId("advance-masses".into()),
            "point-masses",
        );

        assert!(editor.dirty);
        assert_eq!(editor.graph.fields[0].uses.len(), 1);
        assert_eq!(
            editor.graph.fields[0].uses[0].node,
            NodeId("initialize-masses".into())
        );
    }

    #[test]
    fn connecting_incompatible_ports_is_rejected_without_changing_the_graph() {
        let catalog = gravity_catalog();
        let graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let mut editor = GraphEditor {
            path: PathBuf::from("gravity.toml"),
            graph,
            catalog,
            selected_node: None,
            selected_unit: "initialize-point-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };
        editor.graph.values.clear();

        let error = editor
            .connect_value(
                NodeId("initial-masses".into()),
                "missing".into(),
                NodeId("initialize-masses".into()),
                "masses".into(),
                false,
            )
            .unwrap_err();

        assert!(error.contains("unknown output"));
        assert!(editor.graph.values.is_empty());
        assert!(!editor.dirty);
    }

    fn gravity_catalog() -> Catalog {
        Catalog::from_toml(include_str!("../../usf-poc/graphs/rust-units.toml")).unwrap()
    }
}
