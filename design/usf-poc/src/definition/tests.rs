use super::*;
use usf::runtime::{Universe, UniverseSeed};

#[test]
fn generation_requires_parent_context() {
    let mut mass = Field::<MatterMass>::default();
    let child = SpatialScale::new(34);
    generate_context(&ScaleContext {
        scale: child,
        parent_scale: Some(SpatialScale::new(35)),
    }, &mut mass);
    assert_eq!(mass.read(child), None);
}

#[test]
fn update_generates_the_scale_stack() {
    let mut universe = Universe::create(define, UniverseSeed(42));
    universe.run();
    for index in 0..=35 {
        assert_eq!(universe.field::<MatterMass>().read(SpatialScale::new(index)), Some(&1.0));
    }
    assert_eq!(universe.field::<MatterMass>().read(SpatialScale::new(-1)), None);
}

#[test]
fn independently_declared_fields_have_distinct_state() {
    struct OtherMass;
    impl FieldKey for OtherMass {
        type Value = f64;
        type Domain = PerScale;
    }

    let scale = SpatialScale::new(0);
    let mut universe = Universe::create(|builder| {
        define(builder);
        let other_mass_field_handle = builder.add_field::<OtherMass>();
        builder.add_system(scale..=scale, &other_mass_field_handle,
            |ctx, mass| mass.write(ctx.scale, 2.0));
    }, UniverseSeed(42));

    universe.run();
    assert_eq!(universe.field::<MatterMass>().read(scale), Some(&1.0));
    assert_eq!(universe.field::<OtherMass>().read(scale), Some(&2.0));
}
