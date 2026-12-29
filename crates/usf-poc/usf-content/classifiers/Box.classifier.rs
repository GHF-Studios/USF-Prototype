use crate::usf_content::fields::boxes::BoxProcedure;
use crate::usf_content::semantic_states::solid_geometry::{self, SolidGeometryState};
use usf_core::{classifier::Classifier, definition::ClassifierDefinition};

/// Recognizes the authored analytical box procedure as accepted geometry.
/// This first classifier is exact by construction, not a reconstruction from
/// sampled points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoxClassifier;

impl BoxClassifier {
    pub const DEFINITION_ID: &'static str = "geometry.box-classifier";

    pub fn definition(&self) -> ClassifierDefinition {
        ClassifierDefinition {
            id: Self::DEFINITION_ID.into(),
            name: "Box procedure classifier".into(),
            rust_type: std::any::type_name::<Self>().into(),
            description: "Accepts geometric state directly from a validated BoxProcedure.".into(),
            input_field_ids: vec![
                crate::usf_content::fields::boxes::BoxField::DEFINITION_ID.into(),
            ],
            input_phenomenon_type_ids: Vec::new(),
            result_rust_type: std::any::type_name::<SolidGeometryState>().into(),
        }
    }
}

impl Classifier<BoxProcedure> for BoxClassifier {
    type Output = SolidGeometryState;

    fn classify(&mut self, procedure: &BoxProcedure) -> Self::Output {
        solid_geometry::instance(
            procedure.id.clone(),
            crate::usf_content::semantic_states::solid_geometry::SolidGeometry {
                center: procedure.center,
                half_extent: procedure.half_extent,
            },
        )
    }
}
