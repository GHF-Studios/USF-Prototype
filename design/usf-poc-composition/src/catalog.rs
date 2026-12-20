use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValuePort {
    pub id: String,
    pub value_type: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldPort {
    pub id: String,
    pub value_type: String,
    pub address_type: String,
    pub suggested_rust_key_type: String,
    pub access: super::AccessMode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RustUnit {
    pub id: String,
    pub rust_path: String,
    #[serde(default)]
    pub inputs: Vec<ValuePort>,
    #[serde(default)]
    pub outputs: Vec<ValuePort>,
    #[serde(default)]
    pub fields: Vec<FieldPort>,
    #[serde(default)]
    pub variants: Vec<RustUnitVariant>,
    #[serde(default)]
    pub default_variant: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RustUnitVariant {
    pub id: String,
    pub rust_path: String,
    #[serde(default)]
    pub inputs: Vec<ValuePort>,
    #[serde(default)]
    pub outputs: Vec<ValuePort>,
    #[serde(default)]
    pub fields: Vec<FieldPort>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRustUnit<'a> {
    pub rust_path: &'a str,
    pub inputs: &'a [ValuePort],
    pub outputs: &'a [ValuePort],
    pub fields: &'a [FieldPort],
}

/// A graph-addressable Rust item and editor-facing declaration. `rust_path` is
/// intentionally not treated as a callable signature; authored adapters own
/// invocation and the Rust compiler checks generated calls.
impl RustUnit {
    pub fn new(id: impl Into<String>, rust_path: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            rust_path: rust_path.into(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            fields: Vec::new(),
            variants: Vec::new(),
            default_variant: None,
        }
    }

    pub fn input(mut self, id: impl Into<String>, value_type: impl Into<String>) -> Self {
        self.inputs.push(ValuePort {
            id: id.into(),
            value_type: value_type.into(),
        });
        self
    }

    pub fn output(mut self, id: impl Into<String>, value_type: impl Into<String>) -> Self {
        self.outputs.push(ValuePort {
            id: id.into(),
            value_type: value_type.into(),
        });
        self
    }

    pub fn field(
        mut self,
        id: impl Into<String>,
        value_type: impl Into<String>,
        address_type: impl Into<String>,
        suggested_rust_key_type: impl Into<String>,
        access: super::AccessMode,
    ) -> Self {
        self.fields.push(FieldPort {
            id: id.into(),
            value_type: value_type.into(),
            address_type: address_type.into(),
            suggested_rust_key_type: suggested_rust_key_type.into(),
            access,
        });
        self
    }

    pub fn default_variant(mut self, id: impl Into<String>) -> Self {
        self.default_variant = Some(id.into());
        self
    }

    pub fn variant(mut self, variant: RustUnitVariant) -> Self {
        self.variants.push(variant);
        self
    }
}

impl RustUnitVariant {
    pub fn new(id: impl Into<String>, rust_path: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            rust_path: rust_path.into(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            fields: Vec::new(),
        }
    }

    pub fn input(mut self, id: impl Into<String>, value_type: impl Into<String>) -> Self {
        self.inputs.push(ValuePort {
            id: id.into(),
            value_type: value_type.into(),
        });
        self
    }

    pub fn output(mut self, id: impl Into<String>, value_type: impl Into<String>) -> Self {
        self.outputs.push(ValuePort {
            id: id.into(),
            value_type: value_type.into(),
        });
        self
    }

    pub fn field(
        mut self,
        id: impl Into<String>,
        value_type: impl Into<String>,
        address_type: impl Into<String>,
        suggested_rust_key_type: impl Into<String>,
        access: super::AccessMode,
    ) -> Self {
        self.fields.push(FieldPort {
            id: id.into(),
            value_type: value_type.into(),
            address_type: address_type.into(),
            suggested_rust_key_type: suggested_rust_key_type.into(),
            access,
        });
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    units: BTreeMap<String, RustUnit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    DuplicateUnitId(String),
    DuplicatePortId { unit: String, port: String },
    DuplicateVariantId { unit: String, variant: String },
    MissingDefaultVariant(String),
    UnknownDefaultVariant { unit: String, variant: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogResolveError {
    UnknownUnit(String),
    MissingDefaultVariant(String),
    UnknownVariant { unit: String, variant: String },
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateUnitId(id) => write!(f, "duplicate Rust unit id `{id}`"),
            Self::DuplicatePortId { unit, port } => {
                write!(f, "Rust unit `{unit}` declares duplicate port id `{port}`")
            }
            Self::DuplicateVariantId { unit, variant } => {
                write!(
                    f,
                    "Rust unit `{unit}` declares duplicate variant `{variant}`"
                )
            }
            Self::MissingDefaultVariant(unit) => {
                write!(f, "Rust unit `{unit}` has variants but no default variant")
            }
            Self::UnknownDefaultVariant { unit, variant } => write!(
                f,
                "Rust unit `{unit}` declares unknown default variant `{variant}`"
            ),
        }
    }
}

impl std::error::Error for CatalogError {}

impl std::fmt::Display for CatalogResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownUnit(unit) => write!(f, "unknown Rust unit `{unit}`"),
            Self::MissingDefaultVariant(unit) => {
                write!(f, "Rust unit `{unit}` has no selected or default variant")
            }
            Self::UnknownVariant { unit, variant } => {
                write!(f, "Rust unit `{unit}` has no variant `{variant}`")
            }
        }
    }
}

impl std::error::Error for CatalogResolveError {}

impl Catalog {
    pub fn from_toml(source: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct CatalogFile {
            units: Vec<RustUnit>,
        }

        let file: CatalogFile = toml::from_str(source).map_err(|error| error.to_string())?;
        Self::try_new(file.units).map_err(|error| error.to_string())
    }

    pub fn try_new(units: impl IntoIterator<Item = RustUnit>) -> Result<Self, CatalogError> {
        let mut catalog = BTreeMap::new();
        for unit in units {
            if catalog.contains_key(&unit.id) {
                return Err(CatalogError::DuplicateUnitId(unit.id));
            }
            validate_port_ids(
                &unit.id,
                vec![
                    unit.inputs.iter().map(|port| port.id.as_str()).collect(),
                    unit.outputs.iter().map(|port| port.id.as_str()).collect(),
                    unit.fields.iter().map(|port| port.id.as_str()).collect(),
                ],
            )?;
            let mut variants = std::collections::BTreeSet::new();
            for variant in &unit.variants {
                if !variants.insert(variant.id.as_str()) {
                    return Err(CatalogError::DuplicateVariantId {
                        unit: unit.id.clone(),
                        variant: variant.id.clone(),
                    });
                }
                validate_port_ids(
                    &unit.id,
                    vec![
                        variant.inputs.iter().map(|port| port.id.as_str()).collect(),
                        variant
                            .outputs
                            .iter()
                            .map(|port| port.id.as_str())
                            .collect(),
                        variant.fields.iter().map(|port| port.id.as_str()).collect(),
                    ],
                )?;
            }
            if !unit.variants.is_empty() {
                let Some(default_variant) = unit.default_variant.as_deref() else {
                    return Err(CatalogError::MissingDefaultVariant(unit.id));
                };
                if !variants.contains(default_variant) {
                    return Err(CatalogError::UnknownDefaultVariant {
                        unit: unit.id,
                        variant: default_variant.into(),
                    });
                }
            }
            catalog.insert(unit.id.clone(), unit);
        }
        Ok(Self { units: catalog })
    }

    pub fn get(&self, id: &str) -> Option<&RustUnit> {
        self.units.get(id)
    }

    pub fn resolve(
        &self,
        id: &str,
        selected_variant: Option<&str>,
    ) -> Result<ResolvedRustUnit<'_>, CatalogResolveError> {
        let unit = self
            .get(id)
            .ok_or_else(|| CatalogResolveError::UnknownUnit(id.into()))?;
        let Some(variant_id) = selected_variant.or(unit.default_variant.as_deref()) else {
            if unit.variants.is_empty() {
                return Ok(ResolvedRustUnit {
                    rust_path: &unit.rust_path,
                    inputs: &unit.inputs,
                    outputs: &unit.outputs,
                    fields: &unit.fields,
                });
            }
            return Err(CatalogResolveError::MissingDefaultVariant(id.into()));
        };
        let variant = unit
            .variants
            .iter()
            .find(|variant| variant.id == variant_id)
            .ok_or_else(|| CatalogResolveError::UnknownVariant {
                unit: id.into(),
                variant: variant_id.into(),
            })?;
        Ok(ResolvedRustUnit {
            rust_path: &variant.rust_path,
            inputs: &variant.inputs,
            outputs: &variant.outputs,
            fields: &variant.fields,
        })
    }

    pub fn units(&self) -> impl Iterator<Item = &RustUnit> {
        self.units.values()
    }
}

fn validate_port_ids(unit: &str, groups: Vec<Vec<&str>>) -> Result<(), CatalogError> {
    for group in groups {
        let mut ids = std::collections::BTreeSet::new();
        for port in group {
            if !ids.insert(port) {
                return Err(CatalogError::DuplicatePortId {
                    unit: unit.into(),
                    port: port.into(),
                });
            }
        }
    }
    Ok(())
}
