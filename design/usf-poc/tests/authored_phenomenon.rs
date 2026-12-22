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
