use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::Catalog;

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
}

impl Node {
    pub fn new(id: impl Into<NodeId>, unit: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            unit: unit.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueConnection {
    pub from_node: NodeId,
    pub from_port: String,
    pub to_node: NodeId,
    pub to_port: String,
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
        }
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
    pub domain: String,
    pub rust_key_type: String,
    pub uses: Vec<FieldUse>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RustCall {
    pub path: String,
    pub field_key_types: Vec<String>,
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
    UnknownRustUnit { node: NodeId, unit: String },
    UnknownNode { from: NodeId, to: NodeId },
    UnknownValuePort { node: NodeId, port: String },
    ValueTypeMismatch { from: String, to: String },
    DuplicateFieldId(String),
    DuplicateFieldKeyType(String),
    UnknownFieldPort { node: NodeId, port: String },
    FieldTypeMismatch { binding: String, port: String },
    InitializerCount { binding: String, count: usize },
    DuplicateFieldUse { node: NodeId, port: String },
    UnboundFieldPort { node: NodeId, port: String },
    MissingFieldKeyType { binding: String },
}

impl std::fmt::Display for GraphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateNodeId(id) => write!(f, "duplicate node id `{id}`"),
            Self::UnknownRustUnit { node, unit } => {
                write!(f, "node `{}` references unknown Rust unit `{unit}`", node.0)
            }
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
                    "field binding type/domain does not match access `{port}` on `{binding}`"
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
    /// Return adapter call paths in the graph's authored composition order.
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
            .nodes
            .iter()
            .filter_map(|node| {
                catalog.get(&node.unit).map(|unit| RustCall {
                    path: unit.rust_path.clone(),
                    field_key_types: unit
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
                                .map(|binding| binding.rust_key_type.clone())
                        })
                        .collect(),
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
            match catalog.get(&node.unit) {
                Some(unit) => {
                    nodes.entry(node.id.clone()).or_insert(unit);
                }
                None => errors.push(GraphError::UnknownRustUnit {
                    node: node.id.clone(),
                    unit: node.unit.clone(),
                }),
            }
        }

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
                (Some(_), Some(_)) => {}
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
                if port.value_type != binding.value_type || port.domain != binding.domain {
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
            let Some(unit) = catalog.get(&node.unit) else {
                continue;
            };
            for port in &unit.fields {
                if !bound_ports.contains(&(node.id.clone(), port.id.clone())) {
                    errors.push(GraphError::UnboundFieldPort {
                        node: node.id.clone(),
                        port: port.id.clone(),
                    });
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
