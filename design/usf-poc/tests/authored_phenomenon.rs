use usf::phenomenon::{Phenomenon, PhenomenonId};
use usf_poc::runtime::{SpatialScale, Universe, UniverseSeed};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Charge {
    id: PhenomenonId,
    value: i64,
}

impl Phenomenon for Charge {
    fn id(&self) -> PhenomenonId {
        self.id
    }
}

#[test]
fn external_content_can_define_and_evolve_its_own_phenomenon_type() {
    let scale = SpatialScale::new(4);
    let mut universe = Universe::create(
        |definition| {
            definition.set_spatial_scales(SpatialScale::new(0)..=SpatialScale::new(4));
            definition.install_phenomena(
                scale,
                vec![Charge {
                    id: PhenomenonId::new(91),
                    value: 12,
                }],
            );
            definition.add_phenomenon_system::<Charge>(|charges| {
                charges[0].value += 5;
            });
        },
        UniverseSeed(12),
    );

    universe.update();

    assert_eq!(
        universe.phenomena::<Charge>(scale),
        Some(vec![Charge {
            id: PhenomenonId::new(91),
            value: 17,
        }])
    );
}

#[derive(Clone, Debug, PartialEq)]
struct Oscillator {
    id: PhenomenonId,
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
    fn initial_state(self) -> Oscillator {
        Oscillator {
            id: self.id,
            position: self.initial_position,
            velocity: self.initial_velocity,
        }
    }

    fn advance(self, oscillator: &mut Oscillator) {
        let acceleration = -oscillator.position;
        oscillator.velocity += acceleration * self.dt;
        oscillator.position += oscillator.velocity * self.dt;
    }
}

impl Phenomenon for Oscillator {
    fn id(&self) -> PhenomenonId {
        self.id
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
        assert_eq!(actual[0].id(), reference.id);
        assert_eq!(actual, vec![reference.clone()]);
    }
}
