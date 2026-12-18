use usf::domain::PerScale;
use usf::field::{Field, FieldKey};
use usf::runtime::{ScaleContext, KernelDomain, UniverseDefinition};
use usf::scale::SpatialScale;

struct MatterMass;

impl FieldKey for MatterMass {
    type Value = f64;
    type Domain = PerScale;
}

pub fn create() -> UniverseDefinition {
    let scales = SpatialScale::new(0)..=SpatialScale::new(35);
    let mut definition = UniverseDefinition::new(scales.clone());
    let mass_field_handle = definition.add_field::<MatterMass>();
    definition.add_system(
        KernelDomain { spatial_scale: scales },
        &mass_field_handle,
        generate_context,
    );
    definition
}

fn generate_context(ctx: &ScaleContext, mass: &mut Field<MatterMass>) {
    if mass.read(ctx.scale).is_some() {
        return;
    }

    let value = match ctx.parent_scale {
        None => 1.0,
        Some(parent) => match mass.read(parent) {
            Some(value) => *value,
            None => return,
        },
    };

    mass.write(ctx.scale, value);
    println!("Scale {:+} initialized: {} kg", ctx.scale.index(), value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use usf::runtime::{Universe, UniverseSeed, UsfRuntime};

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
        let universe = UsfRuntime::new(Universe::create(create(), UniverseSeed(42))).run();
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

        let mut definition = create();
        let other_mass_field_handle = definition.add_field::<OtherMass>();
        let scale = SpatialScale::new(0);
        definition.add_system(
            KernelDomain { spatial_scale: scale..=scale },
            &other_mass_field_handle,
            |ctx, mass| mass.write(ctx.scale, 2.0),
        );

        let universe = UsfRuntime::new(Universe::create(definition, UniverseSeed(42))).run();
        assert_eq!(universe.field::<MatterMass>().read(scale), Some(&1.0));
        assert_eq!(universe.field::<OtherMass>().read(scale), Some(&2.0));
    }
}
