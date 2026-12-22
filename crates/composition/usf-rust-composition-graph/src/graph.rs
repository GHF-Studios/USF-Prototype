use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{Catalog, CatalogResolveError};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub String);

impl From<&str> for NodeId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}
impl From<String> for NodeId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessMode {
    Initialize,
    Read,
    Write,
    ReadWrite,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
}

impl Node {
    pub fn new(id: impl Into<NodeId>, unit: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            unit: unit.into(),
            variant: None,
        }
    }

    pub fn with_variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueConnection {
    pub from_node: NodeId,
    pub from_port: String,
    pub to_node: NodeId,
    pub to_port: String,
    #[serde(default)]
    pub transfer: ValueTransfer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueTransfer {
    #[default]
    Move,
    Clone,
}

impl ValueConnection {
    pub fn new(
        from_node: impl Into<NodeId>,
        from_port: impl Into<String>,
        to_node: impl Into<NodeId>,
        to_port: impl Into<String>,
    ) -> Self {
        Self {
            from_node: from_node.into(),
            from_port: from_port.into(),
            to_node: to_node.into(),
            to_port: to_port.into(),
            transfer: ValueTransfer::Move,
        }
    }

    pub fn cloned(mut self) -> Self {
        self.transfer = ValueTransfer::Clone;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldUse {
    pub node: NodeId,
    pub port: String,
}

impl FieldUse {
    pub fn new(node: impl Into<NodeId>, port: impl Into<String>) -> Self {
        Self {
            node: node.into(),
            port: port.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldBinding {
    pub id: String,
    pub value_type: String,
    pub address_type: String,
    pub rust_key_type: String,
    pub uses: Vec<FieldUse>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RustCall {
    pub node: NodeId,
    pub path: String,
    pub field_key_types: Vec<String>,
    pub inputs: Vec<ValueInput>,
    pub outputs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueInput {
    pub port: String,
    pub source_node: NodeId,
    pub source_port: String,
    pub transfer: ValueTransfer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledDescription {
    pub calls: Vec<RustCall>,
    pub nodes: Vec<CompiledNode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledNode {
    pub id: NodeId,
    pub unit: String,
    pub variant: Option<String>,
    pub callable: String,
    pub inputs: Vec<CompiledValueInput>,
    pub fields: Vec<CompiledFieldUse>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledValueInput {
    pub port: String,
    pub value_type: String,
    pub source_node: NodeId,
    pub source_port: String,
    pub transfer: ValueTransfer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledFieldUse {
    pub binding_id: String,
    pub port: String,
    pub value_type: String,
    pub address_type: String,
    pub rust_key_type: String,
    pub access: AccessMode,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graph {
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub values: Vec<ValueConnection>,
    #[serde(default)]
    pub fields: Vec<FieldBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError {
    DuplicateNodeId(String),
    UnknownRustUnit {
        node: NodeId,
        unit: String,
    },
    UnknownNodeVariant {
        node: NodeId,
        unit: String,
        variant: String,
    },
    MissingNodeVariant {
        node: NodeId,
        unit: String,
    },
    UnknownNode {
        from: NodeId,
        to: NodeId,
    },
    UnknownValuePort {
        node: NodeId,
        port: String,
    },
    ValueTypeMismatch {
        from: String,
        to: String,
    },
    UnboundValueInput {
        node: NodeId,
        port: String,
    },
    DuplicateValueInput {
        node: NodeId,
        port: String,
    },
    ReusedMovedOutput {
        node: NodeId,
        port: String,
    },
    CompositionCycle,
    DuplicateFieldId(String),
    DuplicateFieldKeyType(String),
    UnknownFieldPort {
        node: NodeId,
        port: String,
    },
    FieldTypeMismatch {
        binding: String,
        port: String,
    },
    InitializerCount {
        binding: String,
        count: usize,
    },
    DuplicateFieldUse {
        node: NodeId,
        port: String,
    },
    UnboundFieldPort {
        node: NodeId,
        port: String,
    },
    MissingFieldKeyType {
        binding: String,
    },
}

impl std::fmt::Display for GraphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateNodeId(id) => write!(f, "duplicate node id `{id}`"),
            Self::UnknownRustUnit { node, unit } => {
                write!(f, "node `{}` references unknown Rust unit `{unit}`", node.0)
            }
            Self::UnknownNodeVariant { node, unit, variant } => write!(
                f,
                "node `{}` selects unknown variant `{variant}` for Rust unit `{unit}`",
                node.0
            ),
            Self::MissingNodeVariant { node, unit } => write!(
                f,
                "node `{}` needs a selected variant for Rust unit `{unit}`",
                node.0
            ),
            Self::UnknownNode { from, to } => {
                write!(
                    f,
                    "connection references unknown node `{}` or `{}`",
                    from.0, to.0
                )
            }
            Self::UnknownValuePort { node, port } => {
                write!(f, "node `{}` has no value port `{port}`", node.0)
            }
            Self::ValueTypeMismatch { from, to } => {
                write!(f, "value type mismatch: `{from}` cannot connect to `{to}`")
            }
            Self::UnboundValueInput { node, port } => {
                write!(f, "value input `{port}` on `{}` has no connection", node.0)
            }
            Self::DuplicateValueInput { node, port } => {
                write!(
                    f,
                    "value input `{port}` on `{}` has multiple connections",
                    node.0
                )
            }
            Self::ReusedMovedOutput { node, port } => write!(
                f,
                "value output `{port}` on `{}` is reused with a move connection; mark all connections as clone for fan-out",
                node.0
            ),
            Self::CompositionCycle => write!(f, "composition dependencies contain a cycle"),
            Self::DuplicateFieldId(id) => write!(f, "duplicate field binding id `{id}`"),
            Self::DuplicateFieldKeyType(key) => {
                write!(f, "multiple field bindings use Rust FieldKey type `{key}`")
            }
            Self::UnknownFieldPort { node, port } => {
                write!(f, "node `{}` has no field access port `{port}`", node.0)
            }
            Self::FieldTypeMismatch { binding, port } => {
                write!(
                    f,
                    "field binding value/address type does not match access `{port}` on `{binding}`"
                )
            }
            Self::InitializerCount { binding, count } => {
                write!(
                    f,
                    "field binding `{binding}` requires exactly one initializer, found {count}"
                )
            }
            Self::DuplicateFieldUse { node, port } => {
                write!(
                    f,
                    "field port `{}` on `{}` is bound more than once",
                    port, node.0
                )
            }
            Self::UnboundFieldPort { node, port } => {
                write!(
                    f,
                    "field port `{}` on `{}` has no persistent field binding",
                    port, node.0
                )
            }
            Self::MissingFieldKeyType { binding } => {
                write!(f, "field binding `{binding}` has no Rust FieldKey type")
            }
        }
    }
}

impl Graph {
    /// Describe the graph in the exact order and with the call paths validated for Rust generation.
    /// Port types and access modes are editor-authored catalogue metadata, not compiler reflection.
    pub fn compiled_description(
        &self,
        catalog: &Catalog,
    ) -> Result<CompiledDescription, Vec<GraphError>> {
        let calls = self.ordered_rust_calls(catalog)?;
        let mut nodes = Vec::with_capacity(calls.len());

        for call in &calls {
            let node = self
                .nodes
                .iter()
                .find(|node| node.id == call.node)
                .expect("validated Rust call has an authored node");
            let unit = catalog
                .resolve(&node.unit, node.variant.as_deref())
                .expect("validated Rust call resolves to a catalogue unit");
            let inputs = call
                .inputs
                .iter()
                .map(|input| {
                    let port = unit
                        .inputs
                        .iter()
                        .find(|port| port.id == input.port)
                        .expect("validated input exists in resolved unit");
                    CompiledValueInput {
                        port: input.port.clone(),
                        value_type: port.value_type.clone(),
                        source_node: input.source_node.clone(),
                        source_port: input.source_port.clone(),
                        transfer: input.transfer,
                    }
                })
                .collect();
            let fields = unit
                .fields
                .iter()
                .filter_map(|port| {
                    self.fields
                        .iter()
                        .find(|binding| {
                            binding
                                .uses
                                .iter()
                                .any(|usage| usage.node == node.id && usage.port == port.id)
                        })
                        .map(|binding| CompiledFieldUse {
                            binding_id: binding.id.clone(),
                            port: port.id.clone(),
                            value_type: binding.value_type.clone(),
                            address_type: binding.address_type.clone(),
                            rust_key_type: binding.rust_key_type.clone(),
                            access: port.access,
                        })
                })
                .collect();

            nodes.push(CompiledNode {
                id: call.node.clone(),
                unit: node.unit.clone(),
                variant: node.variant.clone(),
                callable: call.path.clone(),
                inputs,
                fields,
            });
        }

        Ok(CompiledDescription { calls, nodes })
    }

    /// Return adapter call paths in dependency order, preserving authored order among ready nodes.
    /// The actual calls are still checked when generated Rust is compiled.
    pub fn ordered_rust_paths(&self, catalog: &Catalog) -> Result<Vec<String>, Vec<GraphError>> {
        Ok(self
            .ordered_rust_calls(catalog)?
            .into_iter()
            .map(|call| call.path)
            .collect())
    }

    pub fn ordered_rust_calls(&self, catalog: &Catalog) -> Result<Vec<RustCall>, Vec<GraphError>> {
        self.validate(catalog)?;
        Ok(self
            .ordered_nodes(catalog)
            .expect("a valid graph has a topological node order")
            .into_iter()
            .filter_map(|node| {
                catalog
                    .resolve(&node.unit, node.variant.as_deref())
                    .ok()
                    .map(|unit| RustCall {
                        node: node.id.clone(),
                        path: unit.rust_path.to_owned(),
                        field_key_types: unit
                            .fields
                            .iter()
                            .filter_map(|port| {
                                self.fields
                                    .iter()
                                    .find(|binding| {
                                        binding.uses.iter().any(|usage| {
                                            usage.node == node.id && usage.port == port.id
                                        })
                                    })
                                    .map(|binding| binding.rust_key_type.clone())
                            })
                            .collect(),
                        inputs: unit
                            .inputs
                            .iter()
                            .filter_map(|port| {
                                self.values
                                    .iter()
                                    .find(|edge| edge.to_node == node.id && edge.to_port == port.id)
                                    .map(|edge| ValueInput {
                                        port: port.id.clone(),
                                        source_node: edge.from_node.clone(),
                                        source_port: edge.from_port.clone(),
                                        transfer: edge.transfer,
                                    })
                            })
                            .collect(),
                        outputs: unit.outputs.iter().map(|port| port.id.clone()).collect(),
                    })
            })
            .collect())
    }

    pub fn validate(&self, catalog: &Catalog) -> Result<(), Vec<GraphError>> {
        let mut errors = Vec::new();
        let mut nodes = BTreeMap::new();
        let mut ids = BTreeSet::new();

        for node in &self.nodes {
            if !ids.insert(node.id.clone()) {
                errors.push(GraphError::DuplicateNodeId(node.id.0.clone()));
            }
            match catalog.resolve(&node.unit, node.variant.as_deref()) {
                Ok(unit) => {
                    nodes.entry(node.id.clone()).or_insert(unit);
                }
                Err(CatalogResolveError::UnknownUnit(_)) => {
                    errors.push(GraphError::UnknownRustUnit {
                        node: node.id.clone(),
                        unit: node.unit.clone(),
                    });
                }
                Err(CatalogResolveError::MissingDefaultVariant(_)) => {
                    errors.push(GraphError::MissingNodeVariant {
                        node: node.id.clone(),
                        unit: node.unit.clone(),
                    });
                }
                Err(CatalogResolveError::UnknownVariant { variant, .. }) => {
                    errors.push(GraphError::UnknownNodeVariant {
                        node: node.id.clone(),
                        unit: node.unit.clone(),
                        variant,
                    });
                }
            }
        }

        let mut connected_inputs = BTreeSet::new();
        let mut output_uses = BTreeMap::new();
        for edge in &self.values {
            let (Some(from), Some(to)) = (nodes.get(&edge.from_node), nodes.get(&edge.to_node))
            else {
                errors.push(GraphError::UnknownNode {
                    from: edge.from_node.clone(),
                    to: edge.to_node.clone(),
                });
                continue;
            };
            let source = from.outputs.iter().find(|port| port.id == edge.from_port);
            let target = to.inputs.iter().find(|port| port.id == edge.to_port);
            match (source, target) {
                (Some(source), Some(target)) if source.value_type != target.value_type => {
                    errors.push(GraphError::ValueTypeMismatch {
                        from: source.value_type.clone(),
                        to: target.value_type.clone(),
                    });
                }
                (Some(_), Some(_)) => {
                    if !connected_inputs.insert((edge.to_node.clone(), edge.to_port.clone())) {
                        errors.push(GraphError::DuplicateValueInput {
                            node: edge.to_node.clone(),
                            port: edge.to_port.clone(),
                        });
                    }
                    let (count, has_move) = output_uses
                        .entry((edge.from_node.clone(), edge.from_port.clone()))
                        .or_insert((0, false));
                    *count += 1;
                    *has_move |= edge.transfer == ValueTransfer::Move;
                }
                (None, _) => errors.push(GraphError::UnknownValuePort {
                    node: edge.from_node.clone(),
                    port: edge.from_port.clone(),
                }),
                (_, None) => errors.push(GraphError::UnknownValuePort {
                    node: edge.to_node.clone(),
                    port: edge.to_port.clone(),
                }),
            }
        }

        for ((node, port), (count, has_move)) in output_uses {
            if count > 1 && has_move {
                errors.push(GraphError::ReusedMovedOutput { node, port });
            }
        }

        for node in &self.nodes {
            let Ok(unit) = catalog.resolve(&node.unit, node.variant.as_deref()) else {
                continue;
            };
            for port in unit.inputs {
                if !connected_inputs.contains(&(node.id.clone(), port.id.clone())) {
                    errors.push(GraphError::UnboundValueInput {
                        node: node.id.clone(),
                        port: port.id.clone(),
                    });
                }
            }
        }

        let mut field_ids = BTreeSet::new();
        let mut field_key_types = BTreeSet::new();
        let mut bound_ports = BTreeSet::new();
        for binding in &self.fields {
            if !field_ids.insert(binding.id.clone()) {
                errors.push(GraphError::DuplicateFieldId(binding.id.clone()));
                continue;
            }
            if binding.rust_key_type.trim().is_empty() {
                errors.push(GraphError::MissingFieldKeyType {
                    binding: binding.id.clone(),
                });
            } else if !field_key_types.insert(binding.rust_key_type.clone()) {
                errors.push(GraphError::DuplicateFieldKeyType(
                    binding.rust_key_type.clone(),
                ));
            }
            let mut initializers = 0;
            for usage in &binding.uses {
                if !bound_ports.insert((usage.node.clone(), usage.port.clone())) {
                    errors.push(GraphError::DuplicateFieldUse {
                        node: usage.node.clone(),
                        port: usage.port.clone(),
                    });
                }
                let Some(unit) = nodes.get(&usage.node) else {
                    errors.push(GraphError::UnknownNode {
                        from: usage.node.clone(),
                        to: usage.node.clone(),
                    });
                    continue;
                };
                let Some(port) = unit.fields.iter().find(|port| port.id == usage.port) else {
                    errors.push(GraphError::UnknownFieldPort {
                        node: usage.node.clone(),
                        port: usage.port.clone(),
                    });
                    continue;
                };
                if port.value_type != binding.value_type
                    || port.address_type != binding.address_type
                {
                    errors.push(GraphError::FieldTypeMismatch {
                        binding: binding.id.clone(),
                        port: usage.port.clone(),
                    });
                }
                if port.access == AccessMode::Initialize {
                    initializers += 1;
                }
            }
            if initializers != 1 {
                errors.push(GraphError::InitializerCount {
                    binding: binding.id.clone(),
                    count: initializers,
                });
            }
        }

        for node in &self.nodes {
            let Ok(unit) = catalog.resolve(&node.unit, node.variant.as_deref()) else {
                continue;
            };
            for port in unit.fields {
                if !bound_ports.contains(&(node.id.clone(), port.id.clone())) {
                    errors.push(GraphError::UnboundFieldPort {
                        node: node.id.clone(),
                        port: port.id.clone(),
                    });
                }
            }
        }

        let value_endpoints_known = self
            .values
            .iter()
            .all(|edge| nodes.contains_key(&edge.from_node) && nodes.contains_key(&edge.to_node));
        let field_endpoints_known =
            self.fields
                .iter()
                .flat_map(|binding| &binding.uses)
                .all(|usage| {
                    nodes
                        .get(&usage.node)
                        .is_some_and(|unit| unit.fields.iter().any(|port| port.id == usage.port))
                });
        if self.nodes.len() == ids.len()
            && nodes.len() == ids.len()
            && value_endpoints_known
            && field_endpoints_known
            && self.ordered_nodes(catalog).is_none()
        {
            errors.push(GraphError::CompositionCycle);
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn ordered_nodes<'a>(&'a self, catalog: &Catalog) -> Option<Vec<&'a Node>> {
        let mut dependencies: BTreeMap<NodeId, BTreeSet<NodeId>> = self
            .nodes
            .iter()
            .map(|node| (node.id.clone(), BTreeSet::new()))
            .collect();
        for edge in &self.values {
            dependencies
                .get_mut(&edge.to_node)?
                .insert(edge.from_node.clone());
        }
        for binding in &self.fields {
            let initializer = binding.uses.iter().find(|usage| {
                self.nodes
                    .iter()
                    .find(|node| node.id == usage.node)
                    .and_then(|node| catalog.resolve(&node.unit, node.variant.as_deref()).ok())
                    .and_then(|unit| unit.fields.iter().find(|port| port.id == usage.port))
                    .is_some_and(|port| port.access == AccessMode::Initialize)
            });
            if let Some(initializer) = initializer {
                for usage in &binding.uses {
                    if usage.node != initializer.node {
                        dependencies
                            .get_mut(&usage.node)?
                            .insert(initializer.node.clone());
                    }
                }
            }
        }

        let mut ordered = Vec::with_capacity(self.nodes.len());
        let mut completed = BTreeSet::new();
        while ordered.len() < self.nodes.len() {
            let node = self.nodes.iter().find(|node| {
                !completed.contains(&node.id)
                    && dependencies
                        .get(&node.id)
                        .is_some_and(|required| required.is_subset(&completed))
            })?;
            completed.insert(node.id.clone());
            ordered.push(node);
        }
        Some(ordered)
    }
}
