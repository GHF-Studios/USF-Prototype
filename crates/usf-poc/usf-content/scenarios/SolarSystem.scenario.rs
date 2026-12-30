use crate::{
    usf_content::relations::gravity_scale::PocGravityScaleRelation,
    usf_content::{
        fields::mass::MassContribution,
        gravity::{
            PocClassifiers, PocFields, PocGravityKernels, PocGravityScaleContent, PocPhenomena,
            PocSemanticStates, SphericalMassCreation,
        },
        gravity_model::GravitySettings,
        semantic_states::orbit::OrbitalClassification,
        universes::poc::{
            PocContent, PocScaleDomain, PocUniverseDefinition, PocUniverseError, ScaleSpacetime,
            POC_SCALE,
        },
    },
    Point3, Vec3,
};
use usf_core::phenomenon::PhenomenonId;

pub(super) const AU_KM: f64 = 149_597_870.700;
pub(super) const SOLAR_GM_KM3_PER_S2: f64 = 132_712_440_041.279_4;
pub(super) const SOLAR_G_AU3_PER_DAY2: f64 = 0.000_295_912_208_284_119_56;

/// Geometric barycentric states from JPL Horizons, all at JDTDB 2461406.5
/// (2027-01-01 00:00 TDB), in J2000 ecliptic coordinates, AU and AU/day.
/// Planet/satellite ephemeris provenance and physical-value sources are
/// recorded in `docs/usf-solar-system-scenario.md`.
// Keep one compact row per authored body so the source remains a reviewable
// data table instead of rustfmt expanding each vector across many lines.
#[rustfmt::skip]
#[allow(clippy::excessive_precision)] // Preserve published ephemeris digits in the source table.
pub(super) const BODIES: &[SolarBody] = &[
    // Sun, Mercury, Venus, Earth, and Moon: DE441.
    body("Sun", SOLAR_GM_KM3_PER_S2, 695_700.0, [-7.061367687002532e-4, -4.872630031372872e-3, 8.295173903324299e-5], [5.583110313303771e-6, 3.330074283393645e-6, -1.219129647868549e-7]),
    body("Mercury", 22_031.868551, 2_439.4, [6.793556083630634e-2, -4.561900056069470e-1, -4.309616832912022e-2], [2.217720349953851e-2, 5.675644081328189e-3, -1.570047565976143e-3]),
    body("Venus", 324_858.592, 6_051.8, [-5.620652005023357e-1, 4.419811188808471e-1, 3.861425186662044e-2], [-1.266788672558407e-2, -1.592411668057711e-2, 5.122425600287596e-4]),
    body("Earth", 398_600.435507, 6_371.008_4, [-1.705357653663295e-1, 9.636943708467524e-1, 2.578054186196345e-5], [-1.722257979516588e-2, -3.027159767906205e-3, 4.761077102199979e-7]),
    body("Moon", 4_902.800118, 1_737.4, [-1.729145859825719e-1, 9.626240812816608e-1, -1.847038755871766e-4], [-1.701481816778232e-2, -3.565391905777109e-3, -2.556757794438836e-5]),
    // Mars: MAR099.
    body("Mars", 42_828.373_62, 3_389.50, [-1.025083095030413, 1.283346054457412, 5.219634532919284e-2], [-1.041945416179734e-2, -7.514597919640918e-3, 9.793183239991031e-5]),
    // Jupiter and the Galilean moons: JUP365.
    body("Jupiter", 126_686_531.9, 69_911.0, [-3.992057232667338, 3.535477233291739, 7.467764296897789e-2], [-5.093317884725886e-3, -5.295353202067414e-3, 1.359659221263765e-4]),
    body("Io", 5_959.915_47, 1_821.49, [-3.991807224141918, 3.538291020440638, 7.478323759530853e-2], [-1.503651107266397e-2, -4.375470204458201e-3, 2.607623789985111e-5]),
    body("Europa", 3_202.712_10, 1_560.80, [-3.996239850960912, 3.533910392080202, 7.454762493340955e-2], [-2.356907442815820e-3, -1.277618457623171e-2, -3.282140471071575e-5]),
    body("Ganymede", 9_887.832_75, 2_631.20, [-3.985098940379217, 3.533886773248235, 7.471881296437535e-2], [-3.690213630414239e-3, 8.400128402429270e-4, 3.911102333843492e-4]),
    body("Callisto", 7_179.283_40, 2_410.30, [-3.982874541077909, 3.543962636219204, 7.506691277003470e-2], [-8.316419036627956e-3, -1.782893613017868e-3, 2.026555734041187e-4]),
    // Saturn and selected major moons: SAT441.
    body("Saturn", 37_931_206.23, 58_232.0, [9.120012865968610, 2.261763709842422, -4.024540144210125e-1], [-1.649124501966590e-3, 5.402399392509101e-3, -2.810257812539859e-5]),
    body("Mimas", 2.50349, 198.20, [9.119532708154523, 2.260764941389256, -4.018453935209582e-1], [5.816977717449487e-3, 2.369895417805861e-3, 8.814922889510392e-4]),
    body("Enceladus", 7.21037, 252.10, [9.121273067988596, 2.260861963345953, -4.021034896918447e-1], [2.731177540764149e-3, 1.039878401585828e-2, -3.069226045876618e-3]),
    body("Tethys", 41.21353, 531.10, [9.119299139021583, 2.260169905219120, -4.015430209182260e-1], [4.444839859694690e-3, 3.104210962933428e-3, 7.254926277141108e-4]),
    body("Dione", 73.11607, 561.40, [9.122526812004754, 2.261631964643233, -4.026276282005893e-1], [-1.578901276543800e-3, 1.052940457674980e-2, -2.718793351011229e-3]),
    body("Rhea", 153.94175, 763.50, [9.116597300324338, 2.262631476917111, -4.025929561630844e-1], [-2.799945323908671e-3, 1.243461968051667e-3, 2.283329309010556e-3]),
    body("Titan", 8_978.137_10, 2_574.76, [9.123840852605657, 2.255358545912355, -3.995322421688040e-1], [1.183081606647757e-3, 6.740672037017017e-3, -9.998201246300068e-4]),
    body("Iapetus", 120.51511, 734.30, [9.139268528631044, 2.248652491987307, -4.033070919054464e-1], [-6.608580477006322e-4, 6.958391050690743e-3, -5.841394941442817e-4]),
    // Uranus and selected major moons: URA184.
    body("Uranus", 5_793_951.3, 25_362.0, [8.603916378618814, 17.409815561236499, -4.680758931837892e-2], [-3.555102395443853e-3, 1.559275729197291e-3, 5.199758893220098e-5]),
    body("Ariel", 83.5, 578.9, [8.603991800107980, 17.40997454515254, -4.554285058379606e-2], [-4.526775867409004e-4, 8.672214838659222e-4, -4.668904376044122e-5]),
    body("Umbriel", 85.1, 584.7, [8.604381203962756, 17.40995100645049, -4.510126889372554e-2], [-1.008629883265029e-3, 9.170459702105557e-4, -5.841564024080301e-4]),
    body("Titania", 226.9, 788.9, [8.606754387728101, 17.40917032736192, -4.697640603474237e-2], [-3.737439529419291e-3, 1.308611947377905e-3, -2.030681777624622e-3]),
    body("Oberon", 205.3, 761.4, [8.607506157985224, 17.40923216705023, -4.540882561557258e-2], [-2.962428595999173e-3, 1.190942060261641e-3, -1.630996930231720e-3]),
    body("Miranda", 4.3, 235.8, [8.604360960933409, 17.40958165430279, -4.751681765199089e-2], [-6.675280403884232e-3, 2.198091914737064e-3, -2.116882231979515e-3]),
    // Neptune and Triton: NEP098.
    body("Neptune", 6_835_099.97, 24_622.0, [29.81972794412984, 1.665149571234578, -7.215174090897196e-1], [-1.960282020059335e-4, 3.152502206568447e-3, -6.042771184990665e-5]),
    body("Triton", 1_428.495_46, 1_352.60, [29.81867139567366, 1.666209565782875, -7.196782773772162e-1], [1.636533300792033e-3, 4.904517857764643e-3, -1.759061649177881e-5]),
    // Pluto system: PLU060.
    body("Pluto", 869.3, 1_188.3, [20.20954087486323, -29.27656705480952, -2.713017226830211], [2.684148012617849e-3, 1.087062843904441e-3, -8.955517889568612e-4]),
    body("Charon", 106.1, 606.0, [20.20952840742085, -29.27664555120496, -2.713121364004913], [2.590243976251728e-3, 1.022373866672188e-3, -8.355688891116220e-4]),
    // Main-belt bodies: JPL small-body orbit solutions.
    body("Ceres", 62.6284, 469.7, [-6.834159677004470e-1, 2.504581567938946, 2.052817648045957e-1], [-1.019853933536743e-2, -3.554775406374886e-3, 1.766750120147534e-3]),
    body("Pallas", 13.63, 256.5, [2.057279628645449, 1.209554117304147, -1.019664214938851], [-8.433786386936457e-3, 6.118509677275639e-3, -3.508995648221927e-3]),
    body("Vesta", 17.28828, 261.385, [1.950559915424743, 1.573114761099684, -2.843593581820117e-1], [-6.026862065718571e-3, 8.510973148094644e-3, 4.819239390219257e-4]),
    body("Hygiea", 7.0, 203.56, [-2.711315360013176, 1.449740147847158, -1.544031053910635e-1], [-3.729593878489145e-3, -9.166826436276419e-3, -3.818532153900477e-4]),
    // Outer dwarf planets: JPL small-body orbit solutions; JPL physical table.
    body("Eris", 6.67430e-20 * 16_600.0e18, 1_200.0, [85.03712325333667, 39.77011141714668, -17.15706459063821], [-4.817401797537637e-4, 8.527103779908978e-4, 9.394450171136727e-4]),
    body("Haumea", 6.67430e-20 * 4_006.0e18, 715.0, [-36.51310179301364, -24.24916156289780, 23.49750886219272], [1.421011551493632e-3, -1.731497650574089e-3, -1.553190597918470e-4]),
    body("Makemake", 6.67430e-20 * 3_100.0e18, 714.0, [-45.91091978755401, -9.836519413245020, 24.02089032197564], [2.287170037879312e-4, -2.134265633349325e-3, -3.414441330475456e-4]),
];

#[derive(Clone, Copy)]
pub(super) struct SolarBody {
    pub(super) name: &'static str,
    pub(super) gm_km3_per_second2: f64,
    pub(super) radius_km: f64,
    pub(super) position_au: [f64; 3],
    pub(super) velocity_au_per_day: [f64; 3],
}

const fn body(
    name: &'static str,
    gm_km3_per_second2: f64,
    radius_km: f64,
    position_au: [f64; 3],
    velocity_au_per_day: [f64; 3],
) -> SolarBody {
    SolarBody {
        name,
        gm_km3_per_second2,
        radius_km,
        position_au,
        velocity_au_per_day,
    }
}

pub(crate) fn definition() -> Result<PocUniverseDefinition, PocUniverseError> {
    let creations = BODIES
        .iter()
        .enumerate()
        .map(|(index, body)| {
            let mass_in_solar_units = body.gm_km3_per_second2 / SOLAR_GM_KM3_PER_S2;
            let radius_au = body.radius_km / AU_KM;
            let volume = (4.0 / 3.0) * std::f64::consts::PI * radius_au.powi(3);
            SphericalMassCreation {
                name: body.name.to_owned(),
                procedure: MassContribution {
                    identity: PhenomenonId::new(index as u64 + 1),
                    position: Point3(body.position_au),
                    velocity: Vec3(body.velocity_au_per_day),
                    radius: radius_au,
                    average_density: mass_in_solar_units / volume,
                },
            }
        })
        .collect();

    PocUniverseDefinition::from_content(PocContent {
        canonical_step: 0.01,
        canonical_time_unit: "day",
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
                spherical_mass_creations: creations,
            },
            gravity: GravitySettings {
                dt: 0.01,
                gravitational_constant: SOLAR_G_AU3_PER_DAY2,
                softening: 1.0e-9,
            },
            classifiers: PocClassifiers {
                mass: Default::default(),
                orbital: Default::default(),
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
