use crate::{
    definition,
    gravity::{initial_masses, GravitySettings, PointMass, PointMasses},
};
use usf::{
    runtime::{Universe, UniverseSeed},
    scale::SpatialScale,
};

pub struct WorkbenchSession {
    seed: u64,
    settings: GravitySettings,
    initial_masses: [PointMass; 2],
    universe: Universe,
    update_count: u64,
}

impl WorkbenchSession {
    pub fn new(seed: u64) -> Self {
        let settings = GravitySettings::default();
        let initial_masses = initial_masses();
        let universe = Self::create_universe(seed, settings, initial_masses);
        Self {
            seed,
            settings,
            initial_masses,
            universe,
            update_count: 0,
        }
    }

    pub fn step(&mut self) {
        self.universe.update();
        self.update_count += 1;
    }

    pub fn reset(&mut self) {
        self.universe = Self::create_universe(self.seed, self.settings, self.initial_masses);
        self.update_count = 0;
    }

    pub fn apply_settings(&mut self, settings: GravitySettings) -> bool {
        if !settings.is_valid() {
            return false;
        }
        self.settings = settings;
        self.reset();
        true
    }

    pub fn edit_body(&mut self, index: usize, body: PointMass) -> bool {
        if index >= 2 || !valid_body(body) {
            return false;
        }
        let scale_zero = SpatialScale::new(0);
        let Some(mut masses) = self
            .universe
            .field::<PointMasses>()
            .read(scale_zero)
            .copied()
        else {
            return false;
        };
        masses[index] = body;
        self.universe
            .field_mut::<PointMasses>()
            .write(scale_zero, masses);
        self.initial_masses[index] = body;
        true
    }

    pub fn masses_at(&self, scale: SpatialScale) -> Option<&[PointMass; 2]> {
        self.universe.field::<PointMasses>().read(scale)
    }

    pub fn settings(&self) -> GravitySettings {
        self.settings
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn update_count(&self) -> u64 {
        self.update_count
    }

    fn create_universe(
        seed: u64,
        settings: GravitySettings,
        initial_masses: [PointMass; 2],
    ) -> Universe {
        Universe::create(
            move |definition| definition::define(definition, settings, initial_masses),
            UniverseSeed(seed),
        )
    }
}

fn valid_body(body: PointMass) -> bool {
    body.mass.is_finite()
        && body.mass > 0.0
        && body
            .position
            .0
            .iter()
            .chain(body.velocity.0.iter())
            .all(|axis| axis.is_finite())
}

#[cfg(test)]
mod tests {
    use super::WorkbenchSession;
    use crate::gravity::{GravitySettings, PointMass, Vec3};
    use usf::scale::SpatialScale;

    #[test]
    fn session_step_advances_once() {
        let mut session = WorkbenchSession::new(42);
        let before = *session.masses_at(SpatialScale::new(0)).unwrap();

        session.step();

        assert_eq!(session.update_count(), 1);
        assert_ne!(session.masses_at(SpatialScale::new(0)), Some(&before));
        assert_eq!(session.masses_at(SpatialScale::new(1)), None);
    }

    #[test]
    fn body_edit_is_scale_local_and_reset_restores_edited_initial_state() {
        let mut session = WorkbenchSession::new(42);
        let original = *session.masses_at(SpatialScale::new(0)).unwrap();
        let edited = PointMass {
            mass: 2.0,
            position: Vec3([3.0, -4.0, 5.0]),
            velocity: Vec3([0.0, 1.0, 0.0]),
        };

        assert!(session.edit_body(0, edited));
        assert_eq!(session.masses_at(SpatialScale::new(0)).unwrap()[0], edited);
        assert_eq!(session.masses_at(SpatialScale::new(1)), None);

        session.reset();

        assert_eq!(session.update_count(), 0);
        assert_eq!(session.masses_at(SpatialScale::new(0)).unwrap()[0], edited);
        assert_eq!(
            session.masses_at(SpatialScale::new(0)).unwrap()[1],
            original[1]
        );
    }

    #[test]
    fn invalid_edit_is_rejected_without_changing_state() {
        let mut session = WorkbenchSession::new(42);
        let before = *session.masses_at(SpatialScale::new(0)).unwrap();
        let invalid = PointMass {
            mass: f64::NAN,
            position: Vec3([0.0; 3]),
            velocity: Vec3([0.0; 3]),
        };

        assert!(!session.edit_body(2, before[0]));
        assert!(!session.edit_body(0, invalid));
        assert_eq!(session.masses_at(SpatialScale::new(0)), Some(&before));
    }

    #[test]
    fn reset_rebuilds_using_applied_settings() {
        let mut session = WorkbenchSession::new(42);
        let zero_gravity = GravitySettings {
            dt: 0.01,
            gravitational_constant: 0.0,
            softening: 0.1,
        };

        assert!(session.apply_settings(zero_gravity));
        session.step();

        assert_eq!(session.update_count(), 1);
        assert_eq!(
            session.masses_at(SpatialScale::new(0)).unwrap()[0].position,
            Vec3([-1.0, 0.0, 0.0])
        );
        assert!(!session.apply_settings(GravitySettings {
            dt: f64::NAN,
            ..zero_gravity
        }));
    }
}
