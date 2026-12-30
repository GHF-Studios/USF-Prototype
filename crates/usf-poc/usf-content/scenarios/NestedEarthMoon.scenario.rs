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
            PocContent, PocScale, PocScaleDomain, PocUniverseDefinition, PocUniverseError,
            ScaleSpacetime,
        },
    },
};

use super::solar_system::{AU_KM, BODIES, SOLAR_GM_KM3_PER_S2, SOLAR_G_AU3_PER_DAY2};

const PARENT: PocScale = PocScale::new(1);
const EARTH_MOON: PocScale = PocScale::new(0);
const SUN_ID: PhenomenonId = PhenomenonId::new(1);
const AGGREGATE_ID: PhenomenonId = PhenomenonId::new(2);
const EARTH_ID: PhenomenonId = PhenomenonId::new(3);
const MOON_ID: PhenomenonId = PhenomenonId::new(4);
const CANONICAL_STEP_DAYS: f64 = 0.01;
const SECONDS_PER_DAY: f64 = 86_400.0;
const CHILD_TIME_MULTIPLIER: f64 = 2.0;
/// Slowly varies the child clock rate by one percent per 200 canonical days.
const CHILD_CLOCK_RATE_ACCELERATION: f64 = 8.64;

/// Nested Newtonian proof: the parent evolves the Sun and Earth–Moon
/// barycentre in AU/day; the child evolves Earth and Moon in km/second about a
/// translating barycentric origin. The child's clock starts at twice canonical
/// progression and its rate rises by one percent per 200 canonical days. Two
/// solver substeps cover each host tick's exact mapped local-time interval.
/// This is an authored Newtonian coordinate-time map, not relativistic proper
/// time.
pub(crate) fn definition() -> Result<PocUniverseDefinition, PocUniverseError> {
    let sun = body("Sun");
    let earth = body("Earth");
    let moon = body("Moon");

    let sun_mass = solar_mass(sun.gm_km3_per_second2);
    let earth_mass = solar_mass(earth.gm_km3_per_second2);
    let moon_mass = solar_mass(moon.gm_km3_per_second2);
    let pair_mass = earth_mass + moon_mass;
    let barycenter_au = weighted_vec(
        Vec3(earth.position_au),
        earth_mass,
        Vec3(moon.position_au),
        moon_mass,
    )
    .scale(1.0 / pair_mass);
    let barycenter_velocity_au_day = weighted_vec(
        Vec3(earth.velocity_au_per_day),
        earth_mass,
        Vec3(moon.velocity_au_per_day),
        moon_mass,
    )
    .scale(1.0 / pair_mass);
    let earth_offset_au = Vec3(earth.position_au).subtract(barycenter_au);
    let moon_offset_au = Vec3(moon.position_au).subtract(barycenter_au);
    let earth_relative_velocity =
        Vec3(earth.velocity_au_per_day).subtract(barycenter_velocity_au_day);
    let moon_relative_velocity =
        Vec3(moon.velocity_au_per_day).subtract(barycenter_velocity_au_day);

    let aggregate_radius_au = (earth_offset_au.magnitude() + earth.radius_km / AU_KM)
        .max(moon_offset_au.magnitude() + moon.radius_km / AU_KM);
    let aggregate = creation(
        "Earth–Moon barycentre",
        AGGREGATE_ID,
        barycenter_au,
        barycenter_velocity_au_day,
        aggregate_radius_au,
        density(pair_mass, aggregate_radius_au),
    );

    let child_scale_spatial_unit = 1.0 / AU_KM;
    let child_clock_unit_scale = SECONDS_PER_DAY;
    // Convert canonical AU/day units to km/s once. Semantic progression is
    // separate: the 2x local clock intentionally makes this domain evolve
    // twice as far per canonical interval, so it must not be folded into G.
    let child_gravitational_constant =
        SOLAR_G_AU3_PER_DAY2 / (child_scale_spatial_unit.powi(3) * SECONDS_PER_DAY.powi(2));
    let child = PocGravityScaleContent {
        scale: EARTH_MOON,
        fields: PocFields {
            mass_baseline_density: 0.0,
            gravity_baseline_acceleration: Vec3([0.0; 3]),
            mass: Vec::new(),
        },
        phenomena: PocPhenomena {
            spherical_mass_creations: vec![
                creation(
                    "Earth",
                    EARTH_ID,
                    earth_offset_au.scale(AU_KM),
                    earth_relative_velocity.scale(AU_KM / SECONDS_PER_DAY),
                    earth.radius_km,
                    density(earth_mass, earth.radius_km),
                ),
                creation(
                    "Moon",
                    MOON_ID,
                    moon_offset_au.scale(AU_KM),
                    moon_relative_velocity.scale(AU_KM / SECONDS_PER_DAY),
                    moon.radius_km,
                    density(moon_mass, moon.radius_km),
                ),
            ],
        },
        gravity: GravitySettings {
            dt: (SECONDS_PER_DAY * CHILD_TIME_MULTIPLIER * CANONICAL_STEP_DAYS
                + 0.5 * CHILD_CLOCK_RATE_ACCELERATION * CANONICAL_STEP_DAYS.powi(2))
                / 2.0,
            gravitational_constant: child_gravitational_constant,
            softening: 1.0,
        },
        classifiers: classifiers(),
        semantic_states: semantic_states(),
        kernels: PocGravityKernels {
            relate_scale: Some(Default::default()),
            ..PocGravityKernels::default()
        },
    };

    PocUniverseDefinition::from_content(PocContent {
        canonical_step: CANONICAL_STEP_DAYS,
        canonical_time_unit: "day",
        scale_domains: vec![
            PocScaleDomain {
                scale: PARENT,
                parent: None,
                spacetime: ScaleSpacetime {
                    spatial_unit: 1.0,
                    spatial_unit_name: "AU",
                    time_unit_name: "day",
                    ..ScaleSpacetime::IDENTITY
                },
            },
            PocScaleDomain {
                scale: EARTH_MOON,
                parent: Some(PARENT),
                spacetime: ScaleSpacetime {
                    canonical_epoch: 0.0,
                    local_epoch: 0.0,
                    clock_unit_scale: child_clock_unit_scale,
                    semantic_time_rate: CHILD_TIME_MULTIPLIER,
                    local_time_rate_acceleration: CHILD_CLOCK_RATE_ACCELERATION,
                    spatial_unit: child_scale_spatial_unit,
                    spatial_unit_name: "km",
                    time_unit_name: "s",
                    solver_substeps: 2,
                },
            },
        ],
        default_scale: EARTH_MOON,
        gravity_scales: vec![
            PocGravityScaleContent {
                scale: PARENT,
                fields: PocFields {
                    mass_baseline_density: 0.0,
                    gravity_baseline_acceleration: Vec3([0.0; 3]),
                    mass: Vec::new(),
                },
                phenomena: PocPhenomena {
                    spherical_mass_creations: vec![
                        creation(
                            "Sun",
                            SUN_ID,
                            Vec3(sun.position_au),
                            Vec3(sun.velocity_au_per_day),
                            sun.radius_km / AU_KM,
                            density(sun_mass, sun.radius_km / AU_KM),
                        ),
                        aggregate,
                    ],
                },
                gravity: GravitySettings {
                    dt: CANONICAL_STEP_DAYS,
                    gravitational_constant: SOLAR_G_AU3_PER_DAY2,
                    softening: 1.0e-9,
                },
                classifiers: classifiers(),
                semantic_states: semantic_states(),
                kernels: PocGravityKernels::default(),
            },
            child,
        ],
        geometry: None,
        gravity_scale_relations: vec![PocGravityScaleRelation {
            aggregate_scale: PARENT,
            aggregate: AGGREGATE_ID,
            detail_scale: EARTH_MOON,
            detail_basis_in_canonical: [
                Vec3([1.0, 0.0, 0.0]),
                Vec3([0.0, 1.0, 0.0]),
                Vec3([0.0, 0.0, 1.0]),
            ],
            members: vec![EARTH_ID, MOON_ID],
        }],
    })
}

fn body(name: &str) -> &'static super::solar_system::SolarBody {
    BODIES
        .iter()
        .find(|body| body.name == name)
        .expect("nested proof bodies are present in the pinned Solar System data")
}

fn solar_mass(gm_km3_per_second2: f64) -> f64 {
    gm_km3_per_second2 / SOLAR_GM_KM3_PER_S2
}

fn density(mass: f64, radius: f64) -> f64 {
    let volume = (4.0 / 3.0) * std::f64::consts::PI * radius.powi(3);
    mass / volume
}

fn weighted_vec(first: Vec3, first_mass: f64, second: Vec3, second_mass: f64) -> Vec3 {
    first.scale(first_mass).add(second.scale(second_mass))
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

fn classifiers() -> PocClassifiers {
    PocClassifiers {
        mass: Default::default(),
        orbital: OrbitalClassifierDefinition::default(),
    }
}

fn semantic_states() -> PocSemanticStates {
    PocSemanticStates {
        orbital: OrbitalClassification::GravitationalTrajectory,
    }
}
