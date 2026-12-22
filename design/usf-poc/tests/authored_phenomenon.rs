use usf::phenomenon::{Phenomenon, PhenomenonId};
use usf_poc::{
    definition::GravityDefinition,
    gravity::{GravitySettings, Vec3},
    gravity_poc::GravityPoc,
    phenomena::{PointMassPhenomenon, PointMassState},
    runtime::{SpatialScale, Universe, UniverseSeed},
};
use usf_runtime_api::{InspectableValue, ObservationContext, UniverseDefinition};

fn point_mass(id: u64, mass: f64, position: Vec3) -> PointMassPhenomenon {
    Phenomenon::new(
        PhenomenonId::new(id),
        PointMassState {
            mass,
            position,
            velocity: Vec3([0.0; 3]),
        },
    )
}

#[test]
fn one_authored_gravity_definition_drives_inventory_and_runtime_initial_state() {
    let authored = GravityDefinition::new(
        GravitySettings {
            dt: 0.025,
            gravitational_constant: 0.0,
            softening: 0.2,
        },
        vec![
            point_mass(81, 3.0, Vec3([-1.0, 0.0, 0.0])),
            point_mass(82, 5.0, Vec3([1.0, 0.0, 0.0])),
        ],
    );
    let definition = GravityPoc::new(authored.clone());

    assert_eq!(definition.definition(), &authored);
    assert_eq!(
        definition
            .inventory()
            .phenomenon_types
            .iter()
            .map(|phenomenon_type| phenomenon_type.id.as_str())
            .collect::<Vec<_>>(),
        ["point-mass"]
    );

    let context = ObservationContext {
        location: vec![0.0; 3],
        ..ObservationContext::default()
    };
    let snapshot = definition.instantiate(9).observe(&context);
    let mut ids = snapshot
        .phenomena
        .iter()
        .filter(|phenomenon| phenomenon.type_id.as_deref() == Some("point-mass"))
        .map(|phenomenon| phenomenon.id.get())
        .collect::<Vec<_>>();
    ids.sort_unstable();
    assert_eq!(ids, [81, 82]);
    let gravity = snapshot
        .computed_field_samples
        .iter()
        .find(|sample| sample.field_id == "gravity-acceleration")
        .unwrap();
    assert_eq!(gravity.result, Ok(InspectableValue::Vector(vec![0.0; 3])));
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Charge {
    value: i64,
}

fn charge(id: PhenomenonId, value: i64) -> Phenomenon<Charge> {
    Phenomenon::new(id, Charge { value })
}

#[test]
fn external_content_can_define_and_evolve_its_own_phenomenon_type() {
    let scale = SpatialScale::new(4);
    let mut universe = Universe::create(
        |definition| {
            definition.set_spatial_scales(SpatialScale::new(0)..=SpatialScale::new(4));
            definition.install_phenomena(scale, vec![charge(PhenomenonId::new(91), 12)]);
            definition.add_phenomenon_system::<Charge>(|charges| {
                charges[0].state_mut().value += 5;
            });
        },
        UniverseSeed(12),
    );

    universe.update();

    assert_eq!(
        universe.phenomena::<Charge>(scale),
        Some(vec![charge(PhenomenonId::new(91), 17)])
    );
}

#[derive(Clone, Debug, PartialEq)]
struct Oscillator {
    position: f64,
    velocity: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct OscillatorDefinition {
    id: PhenomenonId,
    initial_position: f64,
    initial_velocity: f64,
    dt: f64,
}

impl OscillatorDefinition {
    fn initial_state(self) -> Phenomenon<Oscillator> {
        Phenomenon::new(
            self.id,
            Oscillator {
                position: self.initial_position,
                velocity: self.initial_velocity,
            },
        )
    }

    fn advance(self, phenomenon: &mut Phenomenon<Oscillator>) {
        let oscillator = phenomenon.state_mut();
        let acceleration = -oscillator.position;
        oscillator.velocity += acceleration * self.dt;
        oscillator.position += oscillator.velocity * self.dt;
    }
}

#[test]
fn one_authored_definition_drives_bevy_and_plain_reference_paths() {
    let scale = SpatialScale::new(2);
    let authored = OscillatorDefinition {
        id: PhenomenonId::new(104),
        initial_position: 1.0,
        initial_velocity: -0.25,
        dt: 0.02,
    };
    let mut reference = authored.initial_state();
    let bevy_definition = authored;
    let mut universe = Universe::create(
        |definition| {
            definition.set_spatial_scales(SpatialScale::new(0)..=scale);
            definition.install_phenomena(scale, vec![bevy_definition.initial_state()]);
            definition.add_phenomenon_system::<Oscillator>(move |oscillators| {
                for oscillator in oscillators {
                    bevy_definition.advance(oscillator);
                }
            });
        },
        UniverseSeed(12),
    );

    for _ in 0..12 {
        universe.update();
        authored.advance(&mut reference);
        let actual = universe.phenomena::<Oscillator>(scale).unwrap();
        assert_eq!(actual[0].id(), reference.id());
        assert_eq!(actual, vec![reference.clone()]);
    }
}
