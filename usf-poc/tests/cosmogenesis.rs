use usf::{FieldError, FieldKey, Scale, Universe, UniverseSeed};

use usf_poc_test_support::COSMOLOGICAL_SEED;

#[test]
fn cosmogenesis_establishes_seed_once() {
    let universe = Universe::create(usf_poc_test_support::definition(), UniverseSeed(42));
    assert_eq!(
        universe.read_field(COSMOLOGICAL_SEED, Scale::SMax),
        Ok(None)
    );
    let mut runtime = universe.into_runtime();

    runtime.update();
    assert_eq!(
        runtime.read_field(COSMOLOGICAL_SEED, Scale::SMax),
        Ok(Some(42))
    );
    runtime.update();
    assert_eq!(
        runtime.read_field(COSMOLOGICAL_SEED, Scale::SMax),
        Ok(Some(42))
    );
}

#[test]
fn same_payload_type_does_not_conflate_named_fields() {
    const OTHER_SEED: FieldKey<u64> = FieldKey::new("other-seed");
    let mut definition = usf_poc_test_support::definition();
    definition.register_field(OTHER_SEED, Scale::SMax);

    let universe = Universe::create(definition, UniverseSeed(42));
    let mut runtime = universe.into_runtime();
    runtime.update();

    assert_eq!(
        runtime.read_field(COSMOLOGICAL_SEED, Scale::SMax),
        Ok(Some(42))
    );
    assert_eq!(runtime.read_field(OTHER_SEED, Scale::SMax), Ok(None));
}

#[test]
fn unavailable_is_not_unset() {
    const UNREGISTERED: FieldKey<u64> = FieldKey::new("unregistered");
    let universe = Universe::create(usf_poc_test_support::definition(), UniverseSeed(42));
    let runtime = universe.into_runtime();

    assert_eq!(
        runtime.read_field(UNREGISTERED, Scale::SMax),
        Err(FieldError::Unavailable)
    );
}

mod usf_poc_test_support {
    pub use usf_poc::cosmogenesis::{definition, COSMOLOGICAL_SEED};
}
