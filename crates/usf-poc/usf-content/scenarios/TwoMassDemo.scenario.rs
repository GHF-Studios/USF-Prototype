use crate::{
    Point3, Vec3,
    usf_content::relations::gravity_scale::PocGravityScaleRelation,
    usf_content::{
        classifiers::orbit::OrbitalClassifierDefinition,
        fields::mass::MassContribution,
        gravity::{
            PocClassifiers, PocFields, PocGravityKernels, PocGravityScaleContent, PocPhenomena,
            PocSemanticStates, SphericalMassCreation,
        },
        gravity_model::GravitySettings,
        phenomena::point_mass::PhenomenonId,
        semantic_states::orbit::OrbitalClassification,
        universes::poc::{
            PocContent, PocScaleDomain, PocUniverseDefinition, PocUniverseError, ScaleSpacetime,
            POC_SCALE,
        },
    },
};

const MASS_A_ID: PhenomenonId = PhenomenonId::new(1);
const MASS_B_ID: PhenomenonId = PhenomenonId::new(2);

/// The compact startup composition used to inspect the core gravity path.
pub(crate) fn definition() -> Result<PocUniverseDefinition, PocUniverseError> {
    let radius = 0.1_f64;
    let density = 3.0 / (4.0 * std::f64::consts::PI * radius.powi(3));
    PocUniverseDefinition::from_content(PocContent {
        canonical_step: GravitySettings::default().dt,
        canonical_time_unit: "simulation time unit",
        scale_domains: vec![PocScaleDomain {
            scale: POC_SCALE,
            parent: None,
            spacetime: ScaleSpacetime::IDENTITY,
        }],
        default_scale: POC_SCALE,
        gravity_scales: vec![PocGravityScaleContent {
            scale: POC_SCALE,
            fields: PocFields {
                mass_baseline_density: 0.0,
                gravity_baseline_acceleration: Vec3([0.0; 3]),
                mass: Vec::new(),
            },
            phenomena: PocPhenomena {
                spherical_mass_creations: vec![
                    creation(
                        "Mass A",
                        MASS_A_ID,
                        Vec3([-1.0, 0.0, 0.0]),
                        Vec3([0.0, -0.5, 0.0]),
                        radius,
                        density,
                    ),
                    creation(
                        "Mass B",
                        MASS_B_ID,
                        Vec3([1.0, 0.0, 0.0]),
                        Vec3([0.0, 0.5, 0.0]),
                        radius,
                        density,
                    ),
                ],
            },
            gravity: GravitySettings::default(),
            classifiers: PocClassifiers {
                mass: Default::default(),
                orbital: OrbitalClassifierDefinition::default(),
            },
            semantic_states: PocSemanticStates {
                orbital: OrbitalClassification::GravitationalTrajectory,
            },
            kernels: PocGravityKernels::default(),
        }],
        geometry: None,
        gravity_scale_relations: Vec::<PocGravityScaleRelation>::new(),
    })
}

fn creation(
    name: &str,
    identity: PhenomenonId,
    position: Vec3,
    velocity: Vec3,
    radius: f64,
    average_density: f64,
) -> SphericalMassCreation {
    SphericalMassCreation {
        name: name.into(),
        procedure: MassContribution {
            identity,
            position: Point3(position.0),
            velocity,
            radius,
            average_density,
        },
    }
}
