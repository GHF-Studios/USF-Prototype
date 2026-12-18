use usf::domain::PerScale;
use usf::field::Field;
use usf::runtime::{KernelContext, KernelDomain, System, UniverseDefinition};
use usf::scale::SpatialScale;

#[derive(Default)]
pub struct State {
    matter_mass_kg: Field<f64, PerScale>,
}

pub fn create() -> UniverseDefinition<State> {
    let scales = SpatialScale::new(0)..=SpatialScale::new(35);
    UniverseDefinition {
        scales: scales.clone(),
        update: vec![System {
            domain: KernelDomain { spatial_scale: scales },
            run: generate_context,
        }],
    }
}

fn generate_context(ctx: &mut KernelContext<'_, State>) {
    let mass = &mut ctx.state.matter_mass_kg;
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
        let mut state = State::default();
        let child = SpatialScale::new(34);
        let parent = SpatialScale::new(35);
        generate_context(&mut KernelContext {
            scale: child,
            parent_scale: Some(parent),
            state: &mut state,
        });
        assert_eq!(state.matter_mass_kg.read(child), None);
    }

    #[test]
    fn update_generates_the_scale_stack() {
        let universe = UsfRuntime::new(Universe::create(create(), UniverseSeed(42))).run();
        for index in 0..=35 {
            assert_eq!(universe.state.matter_mass_kg.read(SpatialScale::new(index)), Some(&1.0));
        }
        assert_eq!(universe.state.matter_mass_kg.read(SpatialScale::new(-1)), None);
    }
}
