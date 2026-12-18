use usf::{FieldKey, Kernel, KernelContext, Scale};

pub const COSMOLOGICAL_SEED: FieldKey<u64> = FieldKey::new("cosmological-seed");

pub struct Cosmogenesis;

impl Kernel for Cosmogenesis {
    fn run(&self, context: &mut KernelContext<'_>) {
        if context
            .read(COSMOLOGICAL_SEED)
            .expect("registered cosmological seed field")
            .is_none()
        {
            context
                .write(COSMOLOGICAL_SEED, context.universe_seed().0)
                .expect("registered cosmological seed field");
        }
    }
}

pub fn definition() -> usf::UniverseDefinition {
    let mut definition = usf::UniverseDefinition::default();
    definition.register_field(COSMOLOGICAL_SEED, Scale::SMax);
    definition.register_kernel(Cosmogenesis);
    definition
}
