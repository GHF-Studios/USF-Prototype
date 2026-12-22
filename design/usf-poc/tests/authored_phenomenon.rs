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

impl Phenomenon for Oscillator {
    fn id(&self) -> PhenomenonId {
        self.id
    }
}

fn advance_oscillator(oscillator: &mut Oscillator, dt: f64) {
    let acceleration = -oscillator.position;
    oscillator.velocity += acceleration * dt;
    oscillator.position += oscillator.velocity * dt;
}

#[test]
fn independent_scalar_model_matches_a_plain_reference_loop() {
    let scale = SpatialScale::new(2);
    let dt = 0.02;
    let initial = Oscillator {
        id: PhenomenonId::new(104),
        position: 1.0,
        velocity: -0.25,
    };
    let mut reference = initial.clone();
    let mut universe = Universe::create(
        |definition| {
            definition.set_spatial_scales(SpatialScale::new(0)..=scale);
            definition.install_phenomena(scale, vec![initial]);
            definition.add_phenomenon_system::<Oscillator>(move |oscillators| {
                for oscillator in oscillators {
                    advance_oscillator(oscillator, dt);
                }
            });
        },
        UniverseSeed(12),
    );

    for _ in 0..12 {
        universe.update();
        advance_oscillator(&mut reference, dt);
        let actual = universe.phenomena::<Oscillator>(scale).unwrap();
        assert_eq!(actual, vec![reference.clone()]);
    }
}
