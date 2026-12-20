use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

use eframe::egui;
use egui_snarl::{
    InPin, InPinId, NodeId as CanvasNodeId, OutPin, OutPinId, Snarl,
    ui::{PinInfo, SnarlViewer, SnarlWidget},
};
use serde::{Deserialize, Serialize};
use usf_poc::composition_graph::{
    AccessMode, Catalog, FieldBinding, FieldUse, Graph, Node, NodeId, ValueConnection,
    generate_rust_body,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
struct CanvasPosition {
    x: f32,
    y: f32,
}

impl CanvasPosition {
    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Workbench document metadata is stored alongside the semantic graph, but
/// node positions remain editor-owned and keyed by stable USF node IDs.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct GraphDocument {
    #[serde(flatten)]
    graph: Graph,
    #[serde(default)]
    node_positions: BTreeMap<NodeId, CanvasPosition>,
}

pub(super) struct GraphEditor {
    path: PathBuf,
    graph: Graph,
    catalog: Catalog,
    layout: BTreeMap<NodeId, CanvasPosition>,
    canvas: Snarl<NodeId>,
    canvas_nodes: BTreeMap<NodeId, CanvasNodeId>,
    canvas_signature: String,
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
        let document: GraphDocument =
            toml::from_str(&source).map_err(|error| format!("{}: {error}", path.display()))?;
        let graph = document.graph;
        let status = match graph.validate(&catalog) {
            Ok(()) => "Graph loaded".into(),
            Err(errors) => format!("{} graph validation issue(s)", errors.len()),
        };
        let mut editor = Self {
            path,
            graph,
            catalog,
            layout: document
                .node_positions
                .into_iter()
                .filter(|(_, position)| position.is_finite())
                .collect(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
            selected_node: None,
            selected_unit: String::new(),
            pending_output: None,
            clone_value: false,
            status,
            dirty: false,
        };
        editor.rebuild_canvas();
        Ok(editor)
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
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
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
        self.layout.insert(
            node_id.clone(),
            CanvasPosition {
                x: 80.0 + (self.graph.nodes.len() % 3) as f32 * 250.0,
                y: 80.0 + (self.graph.nodes.len() / 3) as f32 * 190.0,
            },
        );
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
                            && edge.transfer == usf_poc::composition_graph::ValueTransfer::Move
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
                        && field.address_type == port.address_type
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
                    address_type: port.address_type.clone(),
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
        self.layout.remove(&selected);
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
        connect_named_value(
            &mut self.graph,
            &self.catalog,
            source_node,
            source_port,
            target_node,
            target_port,
            clone_value,
        )?;
        self.dirty = true;
        Ok(())
    }

    fn rebuild_canvas(&mut self) {
        let current_nodes: BTreeSet<_> = self
            .graph
            .nodes
            .iter()
            .map(|node| node.id.clone())
            .collect();
        self.layout
            .retain(|node_id, _| current_nodes.contains(node_id));
        for (_, position, node) in self.canvas.nodes_pos_ids() {
            if !current_nodes.contains(node) {
                continue;
            }
            self.layout.insert(
                node.clone(),
                CanvasPosition {
                    x: position.x,
                    y: position.y,
                },
            );
        }
        self.canvas = Snarl::new();
        self.canvas_nodes.clear();
        for (index, node) in self.graph.nodes.iter().enumerate() {
            let position = if let Some(position) = self.layout.get(&node.id) {
                *position
            } else {
                let position = CanvasPosition {
                    x: 70.0 + (index % 3) as f32 * 250.0,
                    y: 70.0 + (index / 3) as f32 * 190.0,
                };
                self.layout.insert(node.id.clone(), position);
                self.dirty = true;
                position
            };
            let canvas_id = self
                .canvas
                .insert_node(egui::pos2(position.x, position.y), node.id.clone());
            self.canvas_nodes.insert(node.id.clone(), canvas_id);
        }

        for edge in &self.graph.values {
            let Some((from, to)) = self.project_edge(edge) else {
                continue;
            };
            self.canvas.connect(from, to);
        }
        self.canvas_signature = self.graph_schema_signature();
    }

    fn project_edge(&self, edge: &ValueConnection) -> Option<(OutPinId, InPinId)> {
        let from_node = self
            .graph
            .nodes
            .iter()
            .find(|node| node.id == edge.from_node)?;
        let to_node = self
            .graph
            .nodes
            .iter()
            .find(|node| node.id == edge.to_node)?;
        let from_unit = self
            .catalog
            .resolve(&from_node.unit, from_node.variant.as_deref())
            .ok()?;
        let to_unit = self
            .catalog
            .resolve(&to_node.unit, to_node.variant.as_deref())
            .ok()?;
        let output = from_unit
            .outputs
            .iter()
            .position(|port| port.id == edge.from_port)?;
        let input = to_unit
            .inputs
            .iter()
            .position(|port| port.id == edge.to_port)?;
        if from_unit.outputs[output].value_type != to_unit.inputs[input].value_type {
            return None;
        }
        Some((
            OutPinId {
                node: *self.canvas_nodes.get(&edge.from_node)?,
                output,
            },
            InPinId {
                node: *self.canvas_nodes.get(&edge.to_node)?,
                input,
            },
        ))
    }

    fn graph_schema_signature(&self) -> String {
        let mut signature = String::new();
        for node in &self.graph.nodes {
            signature.push_str(&format!(
                "n:{}:{}:{:?};",
                node.id.0, node.unit, node.variant
            ));
            if let Ok(unit) = self.catalog.resolve(&node.unit, node.variant.as_deref()) {
                for port in unit.inputs {
                    signature.push_str(&format!("i:{}:{};", port.id, port.value_type));
                }
                for port in unit.outputs {
                    signature.push_str(&format!("o:{}:{};", port.id, port.value_type));
                }
            }
        }
        for edge in &self.graph.values {
            signature.push_str(&format!(
                "e:{}:{}:{}:{}:{:?};",
                edge.from_node.0, edge.from_port, edge.to_node.0, edge.to_port, edge.transfer
            ));
        }
        signature
    }

    fn capture_canvas_layout(&mut self) {
        for node in self.canvas.nodes_info_mut() {
            if !node.pos.x.is_finite() || !node.pos.y.is_finite() {
                node.pos = egui::pos2(0.0, 0.0);
            }
        }
        let positions: Vec<_> = self
            .canvas
            .nodes_pos_ids()
            .map(|(_, position, node)| {
                (
                    node.clone(),
                    CanvasPosition {
                        x: position.x,
                        y: position.y,
                    },
                )
            })
            .collect();
        for (node, position) in positions {
            if !position.is_finite() {
                continue;
            }
            if self.layout.get(&node) != Some(&position) {
                self.layout.insert(node, position);
                self.dirty = true;
            }
        }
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

    fn disconnect_value(&mut self, connection: &ValueConnection) {
        let before = self.graph.values.len();
        self.graph.values.retain(|edge| edge != connection);
        self.dirty |= self.graph.values.len() != before;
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

    fn save(&mut self) {
        let current_nodes: BTreeSet<_> = self
            .graph
            .nodes
            .iter()
            .map(|node| node.id.clone())
            .collect();
        self.layout
            .retain(|node_id, position| current_nodes.contains(node_id) && position.is_finite());
        let document = GraphDocument {
            graph: self.graph.clone(),
            node_positions: self.layout.clone(),
        };
        let result = toml::to_string_pretty(&document)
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
        if self.canvas_signature != self.graph_schema_signature() {
            self.rebuild_canvas();
        }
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

        ui.heading("Composition canvas");
        ui.small("Drag typed sockets to connect Rust units. Node positions belong to this workbench document.");
        let mut canvas_variant_change = None;
        let mut viewer = CanvasViewer {
            graph: &mut self.graph,
            catalog: &self.catalog,
            clone_value: self.clone_value,
            dirty: &mut self.dirty,
            status: &mut self.status,
            selected_node: &mut self.selected_node,
            variant_change: &mut canvas_variant_change,
        };
        let canvas_height = (ui.available_height() * 0.45).clamp(220.0, 420.0);
        let canvas_widget = SnarlWidget::new()
            .id_salt("usf-comptime-graph-canvas")
            .min_size(egui::vec2(ui.available_width(), 220.0))
            .max_size(egui::vec2(ui.available_width(), canvas_height));
        canvas_widget.show(&mut self.canvas, &mut viewer, ui);
        drop(viewer);
        if let Some((node, variant)) = canvas_variant_change {
            self.set_node_variant(&node, variant);
        }
        self.capture_canvas_layout();
        if self.canvas_signature != self.graph_schema_signature() {
            self.rebuild_canvas();
        }
        ui.separator();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(ui.available_height())
            .show(ui, |ui| {
        let mut add = false;
        let mut remove = false;
        let mut clicked_output = None;
        let mut connect_request = None;
        let mut disconnect_edge = None;
        let mut contract_changed = false;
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
            if columns[1].button("Remove selected node").clicked() {
                remove = true;
            }

            columns[2].heading("Persistent field contracts");
            columns[2].small("Rust key paths select typed fields. Adapters perform access; the POC build checks key paths against Rust.");
            for field in &mut self.graph.fields {
                columns[2].group(|ui| {
                    ui.strong(&field.id);
                    ui.label(format!("{} · {}", field.value_type, field.address_type));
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
        if let Some((binding, node, port)) = field_use_to_disconnect {
            self.disconnect_field_use(&binding, &node, &port);
        }
        if add {
            self.add_selected_unit();
        }
        if remove {
            self.remove_selected_node();
        }
        ui.separator();
        ui.heading("Value connections");
        ui.checkbox(&mut self.clone_value, "Clone this value when connecting");
        if let Some((node, port)) = &self.pending_output {
            ui.label(format!("Pending output: {} · {port}", node.0));
        }
        for edge in &self.graph.values {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{} · {}  →  {} · {}  ({})",
                    edge.from_node.0,
                    edge.from_port,
                    edge.to_node.0,
                    edge.to_port,
                    if edge.transfer == usf_poc::composition_graph::ValueTransfer::Clone {
                        "clone"
                    } else {
                        "move"
                    }
                ));
                if ui.small_button("Disconnect").clicked() {
                    disconnect_edge = Some(edge.clone());
                }
            });
        }
        if let Some(edge) = disconnect_edge {
            self.disconnect_value(&edge);
        }

        ui.collapsing("Generated Rust body", |ui| {
            match self.graph.ordered_rust_calls(&self.catalog) {
                Ok(calls) => {
                    ui.small("Generated by the same composer used by the POC build. This is a body fragment, not a complete module.");
                    ui.code(generate_rust_body(&calls));
                }
                Err(errors) => {
                    ui.colored_label(
                        egui::Color32::LIGHT_RED,
                        "Rust body unavailable until the graph validates.",
                    );
                    for error in errors {
                        ui.small(error.to_string());
                    }
                }
            }
        });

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
            });
    }
}

impl eframe::App for GraphEditor {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}

struct CanvasViewer<'a> {
    graph: &'a mut Graph,
    catalog: &'a Catalog,
    clone_value: bool,
    dirty: &'a mut bool,
    status: &'a mut String,
    selected_node: &'a mut Option<NodeId>,
    variant_change: &'a mut Option<(NodeId, String)>,
}

impl CanvasViewer<'_> {
    fn signature(&self, id: &NodeId) -> Option<usf_poc::composition_graph::ResolvedRustUnit<'_>> {
        let node = self.graph.nodes.iter().find(|node| &node.id == id)?;
        self.catalog
            .resolve(&node.unit, node.variant.as_deref())
            .ok()
    }

    fn field_accesses(&self, node_id: &NodeId) -> Vec<FieldAccessView> {
        let Some(node) = self.graph.nodes.iter().find(|node| &node.id == node_id) else {
            return Vec::new();
        };
        let Some(signature) = self.signature(node_id) else {
            return Vec::new();
        };
        signature
            .fields
            .iter()
            .map(|port| FieldAccessView {
                port: port.id.to_owned(),
                value_type: port.value_type.to_owned(),
                address_type: port.address_type.to_owned(),
                access: access_label(port.access),
                binding: self
                    .graph
                    .fields
                    .iter()
                    .find(|binding| {
                        binding
                            .uses
                            .iter()
                            .any(|usage| usage.node == node.id && usage.port == port.id)
                    })
                    .map(|binding| binding.id.clone()),
            })
            .collect()
    }

    fn port_node(&self, snarl: &Snarl<NodeId>, canvas_id: CanvasNodeId) -> Option<NodeId> {
        snarl.get_node(canvas_id).cloned()
    }
}

impl SnarlViewer<NodeId> for CanvasViewer<'_> {
    fn title(&mut self, node: &NodeId) -> String {
        self.graph
            .nodes
            .iter()
            .find(|candidate| candidate.id == *node)
            .map(|candidate| {
                let variant = candidate
                    .variant
                    .as_deref()
                    .map(|variant| format!(" [{variant}]"))
                    .unwrap_or_default();
                format!("{} · {}{variant}", node.0, candidate.unit)
            })
            .unwrap_or_else(|| format!("Unknown node · {}", node.0))
    }

    fn inputs(&mut self, node: &NodeId) -> usize {
        self.signature(node).map_or(0, |unit| unit.inputs.len())
    }

    fn outputs(&mut self, node: &NodeId) -> usize {
        self.signature(node).map_or(0, |unit| unit.outputs.len())
    }

    fn has_body(&mut self, node: &NodeId) -> bool {
        self.graph
            .nodes
            .iter()
            .find(|candidate| &candidate.id == node)
            .is_some_and(|candidate| {
                self.catalog
                    .get(&candidate.unit)
                    .is_some_and(|unit| !unit.variants.is_empty())
            })
            || !self.field_accesses(node).is_empty()
    }

    fn show_body(
        &mut self,
        canvas_node: CanvasNodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut egui::Ui,
        snarl: &mut Snarl<NodeId>,
    ) {
        let Some(node_id) = snarl.get_node(canvas_node).cloned() else {
            return;
        };
        let Some(node) = self.graph.nodes.iter().find(|node| node.id == node_id) else {
            return;
        };
        let unit_id = node.unit.clone();
        let active_variant = node
            .variant
            .as_deref()
            .or_else(|| {
                self.catalog
                    .get(&unit_id)
                    .and_then(|unit| unit.default_variant.as_deref())
            })
            .unwrap_or("default")
            .to_owned();
        let variants: Vec<_> = self
            .catalog
            .get(&unit_id)
            .map(|unit| {
                unit.variants
                    .iter()
                    .map(|variant| variant.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        if !variants.is_empty() {
            let mut selected = active_variant.clone();
            egui::ComboBox::from_id_salt(("canvas-node-variant", &node_id.0))
                .selected_text(format!("configuration · {active_variant}"))
                .show_ui(ui, |ui| {
                    for variant in variants {
                        ui.selectable_value(&mut selected, variant.clone(), variant);
                    }
                });
            if selected != active_variant {
                *self.variant_change = Some((node_id.clone(), selected));
            }
        }

        for field in self.field_accesses(&node_id) {
            let binding = field.binding.as_deref().unwrap_or("unbound");
            ui.small(format!(
                "field · {}: {} · {} · {} → {binding}",
                field.port, field.value_type, field.address_type, field.access
            ));
        }
    }

    fn show_header(
        &mut self,
        node: CanvasNodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut egui::Ui,
        snarl: &mut Snarl<NodeId>,
    ) {
        let Some(node_id) = snarl.get_node(node).cloned() else {
            return;
        };
        let response = ui.selectable_label(
            self.selected_node.as_ref() == Some(&node_id),
            self.title(&node_id),
        );
        if response.clicked() {
            *self.selected_node = Some(node_id);
        }
    }

    fn show_input(
        &mut self,
        pin: &InPin,
        ui: &mut egui::Ui,
        _snarl: &mut Snarl<NodeId>,
    ) -> impl egui_snarl::ui::SnarlPin + 'static {
        let label = self
            .port_node(_snarl, pin.id.node)
            .and_then(|node| self.signature(&node).map(|signature| (node, signature)))
            .and_then(|(node, signature)| {
                signature
                    .inputs
                    .get(pin.id.input)
                    .map(|port| (node, port.id.to_owned(), port.value_type.to_owned()))
            });
        if let Some((node, id, value_type)) = label {
            ui.label(format!("{id}  ·  {value_type}"));
            if self
                .graph
                .values
                .iter()
                .any(|edge| edge.to_node == node && edge.to_port == id)
            {
                ui.small("connected");
            }
        } else {
            ui.colored_label(egui::Color32::LIGHT_RED, "stale input");
        }
        PinInfo::default()
    }

    fn show_output(
        &mut self,
        pin: &OutPin,
        ui: &mut egui::Ui,
        snarl: &mut Snarl<NodeId>,
    ) -> impl egui_snarl::ui::SnarlPin + 'static {
        if let Some((node, id, value_type)) = self
            .port_node(snarl, pin.id.node)
            .and_then(|node| self.signature(&node).map(|signature| (node, signature)))
            .and_then(|(node, signature)| {
                signature
                    .outputs
                    .get(pin.id.output)
                    .map(|port| (node, port.id.to_owned(), port.value_type.to_owned()))
            })
        {
            ui.label(format!("{id}  ·  {value_type}"));
            let _ = node;
        } else {
            ui.colored_label(egui::Color32::LIGHT_RED, "stale output");
        }
        PinInfo::default()
    }

    fn connect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<NodeId>) {
        let endpoints = self
            .port_node(snarl, from.id.node)
            .zip(self.port_node(snarl, to.id.node))
            .and_then(|(source_node, target_node)| {
                self.signature(&source_node)
                    .and_then(|source| source.outputs.get(from.id.output))
                    .zip(
                        self.signature(&target_node)
                            .and_then(|target| target.inputs.get(to.id.input)),
                    )
                    .map(|(source, target)| {
                        (
                            source_node,
                            source.id.to_owned(),
                            target_node,
                            target.id.to_owned(),
                        )
                    })
            });
        let Some((source_node, source_port, target_node, target_port)) = endpoints else {
            *self.status = "Could not map canvas pin to a current USF port".into();
            return;
        };
        match connect_named_value(
            self.graph,
            self.catalog,
            source_node,
            source_port,
            target_node,
            target_port,
            self.clone_value,
        ) {
            Ok(()) => {
                for existing in snarl.in_pin(to.id).remotes {
                    snarl.disconnect(existing, to.id);
                }
                snarl.connect(from.id, to.id);
                *self.dirty = true;
                *self.status = "Connected typed value ports".into();
            }
            Err(error) => *self.status = format!("Connection rejected: {error}"),
        }
    }

    fn disconnect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<NodeId>) {
        if let (Some(source_node), Some(target_node)) = (
            self.port_node(snarl, from.id.node),
            self.port_node(snarl, to.id.node),
        ) {
            let ports = if let (Some(source), Some(target)) = (
                self.signature(&source_node)
                    .and_then(|unit| unit.outputs.get(from.id.output)),
                self.signature(&target_node)
                    .and_then(|unit| unit.inputs.get(to.id.input)),
            ) {
                Some((source.id.to_owned(), target.id.to_owned()))
            } else {
                None
            };
            if let Some((source_port, target_port)) = ports {
                self.graph.values.retain(|edge| {
                    edge.from_node != source_node
                        || edge.from_port != source_port
                        || edge.to_node != target_node
                        || edge.to_port != target_port
                });
                *self.dirty = true;
            }
        }
        snarl.disconnect(from.id, to.id);
    }

    fn drop_inputs(&mut self, pin: &InPin, snarl: &mut Snarl<NodeId>) {
        if let Some(node) = self.port_node(snarl, pin.id.node) {
            let port = self
                .signature(&node)
                .and_then(|unit| unit.inputs.get(pin.id.input))
                .map(|port| port.id.to_owned());
            if let Some(port) = port {
                self.graph
                    .values
                    .retain(|edge| edge.to_node != node || edge.to_port != port);
                *self.dirty = true;
            }
        }
        snarl.drop_inputs(pin.id);
    }

    fn drop_outputs(&mut self, pin: &OutPin, snarl: &mut Snarl<NodeId>) {
        if let Some(node) = self.port_node(snarl, pin.id.node) {
            let port = self
                .signature(&node)
                .and_then(|unit| unit.outputs.get(pin.id.output))
                .map(|port| port.id.to_owned());
            if let Some(port) = port {
                self.graph
                    .values
                    .retain(|edge| edge.from_node != node || edge.from_port != port);
                *self.dirty = true;
            }
        }
        snarl.drop_outputs(pin.id);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FieldAccessView {
    port: String,
    value_type: String,
    address_type: String,
    access: &'static str,
    binding: Option<String>,
}

fn connect_named_value(
    graph: &mut Graph,
    catalog: &Catalog,
    source_node: NodeId,
    source_port: String,
    target_node: NodeId,
    target_port: String,
    clone_value: bool,
) -> Result<(), String> {
    let source = graph
        .nodes
        .iter()
        .find(|node| node.id == source_node)
        .and_then(|node| catalog.resolve(&node.unit, node.variant.as_deref()).ok())
        .and_then(|unit| unit.outputs.iter().find(|port| port.id == source_port))
        .ok_or_else(|| format!("unknown output `{source_port}` on `{}`", source_node.0))?;
    let target = graph
        .nodes
        .iter()
        .find(|node| node.id == target_node)
        .and_then(|node| catalog.resolve(&node.unit, node.variant.as_deref()).ok())
        .and_then(|unit| unit.inputs.iter().find(|port| port.id == target_port))
        .ok_or_else(|| format!("unknown input `{target_port}` on `{}`", target_node.0))?;
    if source.value_type != target.value_type {
        return Err(format!(
            "type mismatch: `{}` cannot connect to `{}`",
            source.value_type, target.value_type
        ));
    }

    let previous_errors = graph.validate(catalog).err().unwrap_or_default();
    let mut candidate = graph.clone();
    candidate
        .values
        .retain(|edge| edge.to_node != target_node || edge.to_port != target_port);
    let edge = ValueConnection::new(source_node, source_port, target_node, target_port);
    candidate
        .values
        .push(if clone_value { edge.cloned() } else { edge });
    let introduced = candidate
        .validate(catalog)
        .err()
        .unwrap_or_default()
        .into_iter()
        .find(|error| !previous_errors.contains(error));
    if let Some(error) = introduced {
        return Err(error.to_string());
    }
    *graph = candidate;
    Ok(())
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
        let path =
            std::env::temp_dir().join(format!("usf-remove-layout-{}.toml", std::process::id()));
        let mut editor = GraphEditor {
            path: path.clone(),
            graph,
            catalog,
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
            selected_node: None,
            selected_unit: "advance-point-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };

        editor.rebuild_canvas();
        editor.add_selected_unit();
        assert_eq!(editor.graph.fields[0].uses.len(), 3);
        let added = editor.selected_node.clone().unwrap();
        editor.remove_selected_node();
        assert_eq!(editor.graph.fields[0].uses.len(), 2);
        editor.rebuild_canvas();
        assert!(!editor.layout.contains_key(&added));
        assert!(!editor.canvas_nodes.contains_key(&added));

        editor.save();
        let saved: GraphDocument = toml::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(!saved.node_positions.contains_key(&added));
        let _ = fs::remove_file(path);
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
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
            selected_node: None,
            selected_unit: "initialize-point-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };

        editor.add_selected_unit();
        for connection in &mut editor.graph.values {
            if connection.from_node == NodeId::from("initial-masses") {
                connection.transfer = usf_poc::composition_graph::ValueTransfer::Clone;
            }
        }

        assert_eq!(editor.graph.fields.len(), 2);
        assert!(
            editor
                .graph
                .validate(&editor.catalog)
                .unwrap_err()
                .iter()
                .any(|error| matches!(
                    error,
                    usf_poc::composition_graph::GraphError::DuplicateFieldKeyType(_)
                ))
        );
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
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
            selected_node: None,
            selected_unit: "initialize-point-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };
        editor.graph.nodes[0].id = NodeId("renamed-in-editor".into());
        editor.layout.insert(
            NodeId("renamed-in-editor".into()),
            CanvasPosition { x: 123.5, y: 87.0 },
        );
        editor.dirty = true;
        editor.save();

        let loaded = GraphEditor::load(path.clone(), catalog).unwrap();
        assert_eq!(loaded.graph.nodes[0].id, NodeId("renamed-in-editor".into()));
        assert_eq!(
            loaded.layout.get(&NodeId("renamed-in-editor".into())),
            Some(&CanvasPosition { x: 123.5, y: 87.0 })
        );
        let semantic_graph: Graph = toml::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(semantic_graph, loaded.graph);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn graph_document_loads_legacy_graphs_and_roundtrips_stable_layout_keys() {
        let legacy = include_str!("../../usf-poc/graphs/gravity.toml");
        let mut document: GraphDocument = toml::from_str(legacy).unwrap();
        assert!(document.node_positions.is_empty());
        let key = NodeId("advance-masses".into());
        document
            .node_positions
            .insert(key.clone(), CanvasPosition { x: 482.0, y: 196.5 });

        let encoded = toml::to_string_pretty(&document).unwrap();
        let decoded: GraphDocument = toml::from_str(&encoded).unwrap();
        let semantic_graph: Graph = toml::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.node_positions.get(&key),
            document.node_positions.get(&key)
        );
        assert_eq!(semantic_graph, document.graph);
    }

    #[test]
    fn canvas_projects_only_current_schema_ports_and_keeps_stable_named_bindings() {
        let catalog = gravity_catalog();
        let mut graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        graph
            .nodes
            .iter_mut()
            .find(|node| node.id == NodeId("initial-masses".into()))
            .unwrap()
            .variant = Some("provided".into());
        graph.values.push(ValueConnection::new(
            "initial-masses",
            "count",
            "initialize-masses",
            "masses",
        ));
        let mut editor = GraphEditor {
            path: PathBuf::from("gravity.toml"),
            graph,
            catalog,
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
            selected_node: None,
            selected_unit: "initialize-point-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };

        editor.rebuild_canvas();
        let projected: Vec<_> = editor.canvas.wires().collect();
        assert_eq!(projected.len(), 1);
        let source = editor.canvas_nodes[&NodeId("initial-masses".into())];
        let target = editor.canvas_nodes[&NodeId("initialize-masses".into())];
        assert!(projected.contains(&(
            OutPinId {
                node: source,
                output: 0
            },
            InPinId {
                node: target,
                input: 0
            },
        )));
        assert_eq!(
            editor.graph.values.len(),
            2,
            "the stale named edge stays in the USF graph for validation"
        );
    }

    #[test]
    fn applying_a_canvas_configuration_rebuilds_pins_and_preserves_stale_edges() {
        let catalog = gravity_catalog();
        let mut graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        graph.values.push(ValueConnection::new(
            "initial-masses",
            "count",
            "initialize-masses",
            "masses",
        ));
        let mut editor = GraphEditor {
            path: PathBuf::from("gravity.toml"),
            graph,
            catalog,
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
            selected_node: None,
            selected_unit: "take-initial-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };
        editor.rebuild_canvas();
        let connections = editor.graph.values.clone();
        let source = NodeId("initial-masses".into());

        editor.set_node_variant(&source, "provided".into());
        assert_ne!(editor.canvas_signature, editor.graph_schema_signature());
        assert_eq!(editor.graph.values, connections);
        editor.rebuild_canvas();

        assert_eq!(editor.canvas_signature, editor.graph_schema_signature());
        assert_eq!(editor.canvas.wires().count(), 1);
        assert_eq!(editor.graph.values, connections);
        assert!(editor.project_edge(&connections[1]).is_none());
        assert!(
            editor
                .graph
                .validate(&editor.catalog)
                .unwrap_err()
                .iter()
                .any(|error| matches!(
                    error,
                    usf_poc::composition_graph::GraphError::ValueTypeMismatch { .. }
                ))
        );
    }

    #[test]
    fn rebuilding_canvas_keeps_selection_on_the_semantic_node_id() {
        let catalog = gravity_catalog();
        let graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let selected = NodeId("initialize-masses".into());
        let mut editor = GraphEditor {
            path: PathBuf::from("gravity.toml"),
            graph,
            catalog,
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
            selected_node: Some(selected.clone()),
            selected_unit: "initialize-point-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };

        editor.graph.nodes.reverse();
        editor.rebuild_canvas();

        assert_eq!(editor.selected_node.as_ref(), Some(&selected));
        assert_eq!(
            editor.canvas.get_node(editor.canvas_nodes[&selected]),
            Some(&selected)
        );
    }

    #[test]
    fn non_finite_editor_positions_are_discarded_on_load_and_save() {
        let graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let path = std::env::temp_dir().join(format!("usf-layout-{}.toml", std::process::id()));
        let mut editor = GraphEditor {
            path: path.clone(),
            graph,
            catalog: gravity_catalog(),
            layout: BTreeMap::from([
                (
                    NodeId("initial-masses".into()),
                    CanvasPosition {
                        x: f32::NAN,
                        y: 0.0,
                    },
                ),
                (
                    NodeId("initialize-masses".into()),
                    CanvasPosition { x: 0.0, y: 100.0 },
                ),
            ]),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
            selected_node: None,
            selected_unit: "initialize-point-masses".into(),
            pending_output: None,
            clone_value: false,
            status: String::new(),
            dirty: false,
        };
        editor.save();
        assert!(editor.layout.values().all(|position| position.is_finite()));
        let loaded = GraphEditor::load(path.clone(), editor.catalog.clone()).unwrap();
        assert!(loaded.layout.values().all(|position| position.is_finite()));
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
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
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
            usf_poc::composition_graph::ValueTransfer::Clone
        );
        let edge = editor.graph.values[0].clone();
        editor.disconnect_value(&edge);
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
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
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
        assert!(
            editor
                .graph
                .validate(&editor.catalog)
                .unwrap_err()
                .iter()
                .any(|error| matches!(
                    error,
                    usf_poc::composition_graph::GraphError::UnboundValueInput { port, .. }
                        if port == "masses"
                ))
        );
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
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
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
            layout: BTreeMap::new(),
            canvas: Snarl::new(),
            canvas_nodes: BTreeMap::new(),
            canvas_signature: String::new(),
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

    #[test]
    fn canvas_field_accesses_show_shared_bindings_and_unbound_ports() {
        let catalog = gravity_catalog();
        let mut graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let initializer = NodeId("initialize-masses".into());
        let advance = NodeId("advance-masses".into());
        let binding = graph.fields[0].id.clone();
        let mut dirty = false;
        let mut variant_change = None;
        let mut status = String::new();
        let mut selection = None;
        let viewer = CanvasViewer {
            graph: &mut graph,
            catalog: &catalog,
            clone_value: false,
            dirty: &mut dirty,
            status: &mut status,
            selected_node: &mut selection,
            variant_change: &mut variant_change,
        };

        let initialized = viewer.field_accesses(&initializer);
        let advanced = viewer.field_accesses(&advance);
        assert_eq!(initialized.len(), 1);
        assert_eq!(initialized[0].access, "initialize");
        assert_eq!(initialized[0].binding.as_deref(), Some(binding.as_str()));
        assert_eq!(advanced.len(), 1);
        assert_eq!(advanced[0].access, "read/write");
        assert_eq!(advanced[0].binding.as_deref(), Some(binding.as_str()));
        drop(viewer);

        graph.fields[0].uses.retain(|usage| usage.node != advance);
        let viewer = CanvasViewer {
            graph: &mut graph,
            catalog: &catalog,
            clone_value: false,
            dirty: &mut dirty,
            status: &mut status,
            selected_node: &mut selection,
            variant_change: &mut variant_change,
        };
        assert_eq!(viewer.field_accesses(&advance)[0].binding, None);
    }

    #[test]
    fn generated_rust_preview_uses_the_poc_generator_and_hides_invalid_graphs() {
        let catalog = gravity_catalog();
        let graph: Graph =
            toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml")).unwrap();
        let calls = graph.ordered_rust_calls(&catalog).unwrap();
        let generated = generate_rust_body(&calls);
        assert!(generated.contains("initialize_point_masses"));
        assert!(generated.contains("advance_point_masses"));

        let mut invalid = graph;
        invalid.nodes[0].variant = Some("provided".into());
        let errors = invalid.ordered_rust_calls(&catalog).unwrap_err();
        assert!(!errors.is_empty());
    }

    fn gravity_catalog() -> Catalog {
        Catalog::from_toml(include_str!("../../usf-poc/graphs/rust-units.toml")).unwrap()
    }
}
