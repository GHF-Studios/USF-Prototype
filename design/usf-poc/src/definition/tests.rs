use super::{define, matter::{MassSummaryKg, initialize_mass_summary}};
use usf::{
    domain::PerScale,
    field::{Field, FieldKey},
    runtime::{ScaleContext, Universe, UniverseSeed},
    scale::SpatialScale,
};

#[test]
fn summary_requires_coarser_context() {
    let mut mass = Field::<MassSummaryKg>::default();
    let child = SpatialScale::new(34);
    initialize_mass_summary(&ScaleContext {
        scale: child,
        coarser_scale: Some(SpatialScale::new(35)),
    }, &mut mass);
    assert_eq!(mass.read(child), None);
}

#[test]
fn update_initializes_mass_summaries() {
    let mut universe = Universe::create(define, UniverseSeed(42));
    assert_eq!(universe.field::<MassSummaryKg>().read(SpatialScale::new(35)), None);
    universe.update();
    for index in 0..=35 {
        assert_eq!(universe.field::<MassSummaryKg>().read(SpatialScale::new(index)), Some(&1.0));
    }
    assert_eq!(universe.field::<MassSummaryKg>().read(SpatialScale::new(-1)), None);
}

#[test]
fn independently_declared_fields_have_distinct_state() {
    struct OtherMass;
    impl FieldKey for OtherMass {
        type Value = f64;
        type Domain = PerScale;
    }

    let scale = SpatialScale::new(0);
    let mut universe = Universe::create(|definition| {
        define(definition);
        let other_mass_field_handle = definition.add_field::<OtherMass>();
        definition.add_scale_system(scale..=scale, &other_mass_field_handle,
            |ctx, mass| mass.write(ctx.scale, 2.0));
    }, UniverseSeed(42));

    universe.update();
    assert_eq!(universe.field::<MassSummaryKg>().read(scale), Some(&1.0));
    assert_eq!(universe.field::<OtherMass>().read(scale), Some(&2.0));
}
