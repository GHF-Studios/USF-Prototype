use usf_bevy_runtime::DefinitionContext;

use usf_poc::{
    fields::relations::FieldPhenomenonRelations,
    gravity::GravitySettings,
    orbital::OrbitalClassifierDefinition,
    phenomena::{AnchoredMassPhenomenon, PointMassPhenomenon},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompiledNode {
    pub id: &'static str,
    pub unit: &'static str,
    pub variant: Option<&'static str>,
    pub callable: &'static str,
    pub inputs: &'static [CompiledInput],
    pub fields: &'static [CompiledFieldUse],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompiledInput {
    pub port: &'static str,
    pub value_type: &'static str,
    pub source_node: &'static str,
    pub source_port: &'static str,
    pub transfer: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompiledFieldUse {
    pub binding_id: &'static str,
    pub port: &'static str,
    pub value_type: &'static str,
    pub address_type: &'static str,
    pub rust_key_type: &'static str,
    pub access: &'static str,
}

pub(super) struct Context<'borrow, 'world> {
    pub(super) definition: &'borrow mut DefinitionContext<'world>,
    pub(crate) settings: GravitySettings,
    pub(crate) initial_masses: Vec<PointMassPhenomenon>,
    pub(crate) initial_anchored_masses: Vec<AnchoredMassPhenomenon>,
    pub(crate) field_relations: FieldPhenomenonRelations,
    pub(crate) orbital_classifier: OrbitalClassifierDefinition,
}

pub(crate) fn register(
    definition: &mut DefinitionContext<'_>,
    settings: GravitySettings,
    initial_masses: Vec<PointMassPhenomenon>,
    initial_anchored_masses: Vec<AnchoredMassPhenomenon>,
    field_relations: FieldPhenomenonRelations,
    orbital_classifier: OrbitalClassifierDefinition,
) {
    let mut context = Context {
        definition,
        settings,
        initial_masses,
        initial_anchored_masses,
        field_relations,
        orbital_classifier,
    };
    apply_graph(&mut context);
}

include!(concat!(env!("OUT_DIR"), "/gravity_graph.rs"));

pub(crate) fn compiled_graph() -> &'static [CompiledNode] {
    COMPILED_GRAPH
}
