use crate::{
    definition,
    gravity::{
        GravityError, GravitySettings, PointMass, PointMasses, Vec3, initial_masses, step_masses,
    },
    phenomena::{Phenomenon, PhenomenonId, initial_hierarchy, is_permanent},
    runtime::{SpatialScale, Universe, UniverseSeed},
};
use std::sync::{Arc, Mutex};

pub struct WorkbenchSession {
    seed: u64,
    settings: GravitySettings,
    initial_masses: Vec<PointMass>,
    phenomena: Vec<Phenomenon>,
    next_phenomenon_id: u64,
    universe: Universe,
    update_count: u64,
    step_error: Arc<Mutex<Option<GravityError>>>,
}

impl WorkbenchSession {
    pub fn new(seed: u64) -> Self {
        let settings = GravitySettings::default();
        let initial_masses = initial_masses();
        let phenomena = initial_hierarchy();
        let step_error = Arc::new(Mutex::new(None));
        let universe = Self::create_universe(
            seed,
            settings,
            initial_masses.clone(),
            Arc::clone(&step_error),
        );
        Self {
            seed,
            settings,
            initial_masses,
            phenomena,
            next_phenomenon_id: 3,
            universe,
            update_count: 0,
            step_error,
        }
    }

    pub fn step(&mut self) -> Result<(), GravityError> {
        *self.step_error.lock().expect("gravity step status lock") = None;
        self.universe.update();
        if let Some(error) = self
            .step_error
            .lock()
            .expect("gravity step status lock")
            .take()
        {
            return Err(error);
        }
        self.update_count += 1;
        Ok(())
    }

    pub fn reset(&mut self) {
        *self.step_error.lock().expect("gravity step status lock") = None;
        self.universe = Self::create_universe(
            self.seed,
            self.settings,
            self.initial_masses.clone(),
            Arc::clone(&self.step_error),
        );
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

    pub fn edit_body(&mut self, id: PhenomenonId, body: PointMass) -> bool {
        if body.phenomenon != id || validate_body(&body).is_err() {
            return false;
        }
        let scale_zero = SpatialScale::new(0);
        let Some(mut masses) = self.masses_at(scale_zero).map(<[PointMass]>::to_vec) else {
            return false;
        };
        let Some(index) = masses.iter().position(|mass| mass.phenomenon == id) else {
            return false;
        };
        let Some(initial_index) = self
            .initial_masses
            .iter()
            .position(|mass| mass.phenomenon == id)
        else {
            return false;
        };
        masses[index] = body;
        if step_masses(&masses, self.settings).is_err() {
            return false;
        }
        self.universe
            .field_mut::<PointMasses>()
            .write(scale_zero, masses.clone());
        self.initial_masses[initial_index] = body;
        true
    }

    pub fn add_body(
        &mut self,
        mass: f64,
        position: Vec3,
        velocity: Vec3,
    ) -> Result<PhenomenonId, GravityError> {
        let id = PhenomenonId(self.next_phenomenon_id);
        let body = PointMass {
            phenomenon: id,
            mass,
            position,
            velocity,
        };
        validate_body(&body)?;
        let mut candidate = self
            .masses_at(SpatialScale::new(0))
            .map(<[PointMass]>::to_vec)
            .unwrap_or_default();
        candidate.push(body);
        step_masses(&candidate, self.settings)?;
        let next_id = self
            .next_phenomenon_id
            .checked_add(1)
            .ok_or(GravityError::IdSpaceExhausted)?;

        self.next_phenomenon_id = next_id;
        self.initial_masses.push(body);
        self.universe
            .field_mut::<PointMasses>()
            .write(SpatialScale::new(0), candidate);
        self.phenomena.push(Phenomenon {
            id,
            name: format!("Mass {}", id.0),
            kind: "Point mass".into(),
            parent: Some(PhenomenonId::UNIVERSE),
        });
        Ok(id)
    }

    pub fn remove_body(&mut self, id: PhenomenonId) -> bool {
        if is_permanent(id) {
            return false;
        }
        let Some(body_index) = self
            .masses_at(SpatialScale::new(0))
            .and_then(|masses| masses.iter().position(|body| body.phenomenon == id))
        else {
            return false;
        };
        let mut masses = self.masses_at(SpatialScale::new(0)).unwrap().to_vec();
        masses.remove(body_index);
        self.initial_masses.retain(|body| body.phenomenon != id);
        self.universe
            .field_mut::<PointMasses>()
            .write(SpatialScale::new(0), masses);
        self.phenomena.retain(|phenomenon| phenomenon.id != id);
        true
    }

    pub fn masses_at(&self, scale: SpatialScale) -> Option<&[PointMass]> {
        self.universe
            .field::<PointMasses>()
            .read(&scale)
            .map(Vec::as_slice)
    }

    pub fn phenomena(&self) -> &[Phenomenon] {
        &self.phenomena
    }

    pub fn phenomenon(&self, id: PhenomenonId) -> Option<&Phenomenon> {
        self.phenomena.iter().find(|phenomenon| phenomenon.id == id)
    }

    pub fn settings(&self) -> GravitySettings {
        self.settings
    }

    pub fn spatial_scale_indices(&self) -> std::ops::RangeInclusive<i32> {
        self.universe.spatial_scale_indices()
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn update_count(&self) -> u64 {
        self.update_count
    }

    pub fn compiled_composition(&self) -> &'static [crate::CompiledNode] {
        crate::composition::compiled_graph()
    }

    fn create_universe(
        seed: u64,
        settings: GravitySettings,
        initial_masses: Vec<PointMass>,
        step_error: Arc<Mutex<Option<GravityError>>>,
    ) -> Universe {
        Universe::create(
            move |definition| definition::define(definition, settings, initial_masses, step_error),
            UniverseSeed(seed),
        )
    }
}

fn validate_body(body: &PointMass) -> Result<(), GravityError> {
    if body.phenomenon == PhenomenonId::UNIVERSE
        || !body.mass.is_finite()
        || body.mass <= 0.0
        || !body.position.0.iter().all(|axis| axis.is_finite())
        || !body.velocity.0.iter().all(|axis| axis.is_finite())
    {
        Err(GravityError::InvalidBody(body.phenomenon))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::WorkbenchSession;
    use crate::{
        gravity::{GravityError, GravitySettings, PointMass, Vec3},
        phenomena::PhenomenonId,
        runtime::SpatialScale,
    };

    #[test]
    fn session_step_advances_once_and_keeps_higher_scales_empty() {
        let mut session = WorkbenchSession::new(42);
        let before = session.masses_at(SpatialScale::new(0)).unwrap().to_vec();

        session.step().unwrap();

        assert_eq!(session.update_count(), 1);
        assert_ne!(
            session.masses_at(SpatialScale::new(0)),
            Some(before.as_slice())
        );
        assert_eq!(session.masses_at(SpatialScale::new(1)), None);
        assert_eq!(session.masses_at(SpatialScale::new(35)), None);
    }

    #[test]
    fn body_edit_is_scale_local_and_reset_restores_edited_initial_state() {
        let mut session = WorkbenchSession::new(42);
        let original = session.masses_at(SpatialScale::new(0)).unwrap().to_vec();
        let edited = PointMass {
            phenomenon: PhenomenonId::MASS_A,
            mass: 2.0,
            position: Vec3([3.0, -4.0, 5.0]),
            velocity: Vec3([0.0, 1.0, 0.0]),
        };
        assert!(session.edit_body(PhenomenonId::MASS_A, edited));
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
        let before = session.masses_at(SpatialScale::new(0)).unwrap().to_vec();
        let invalid = PointMass {
            phenomenon: PhenomenonId::MASS_A,
            mass: f64::NAN,
            position: Vec3([0.0; 3]),
            velocity: Vec3([0.0; 3]),
        };

        assert!(!session.edit_body(PhenomenonId(999), before[0]));
        assert!(!session.edit_body(PhenomenonId::MASS_A, invalid));
        assert_eq!(
            session.masses_at(SpatialScale::new(0)),
            Some(before.as_slice())
        );
    }

    #[test]
    fn create_remove_reset_and_monotonic_identity_agree() {
        let mut session = WorkbenchSession::new(42);
        let first = session
            .add_body(1.0, Vec3([0.0, 3.0, 1.0]), Vec3([0.0; 3]))
            .unwrap();
        assert_eq!(first, PhenomenonId(3));
        assert_eq!(session.masses_at(SpatialScale::new(0)).unwrap().len(), 3);
        assert!(session.phenomenon(first).is_some());
        assert!(!session.remove_body(PhenomenonId::MASS_A));

        session.step().unwrap();
        assert!(session.remove_body(first));
        assert!(session.phenomenon(first).is_none());
        assert!(
            session
                .masses_at(SpatialScale::new(0))
                .unwrap()
                .iter()
                .all(|body| body.phenomenon != first)
        );
        assert!(!session.edit_body(
            first,
            PointMass {
                phenomenon: first,
                mass: 1.0,
                position: Vec3([0.0; 3]),
                velocity: Vec3([0.0; 3]),
            }
        ));

        session.reset();
        assert_eq!(session.update_count(), 0);
        assert_eq!(session.masses_at(SpatialScale::new(0)).unwrap().len(), 2);
        let second = session
            .add_body(1.0, Vec3([0.0, 3.0, 1.0]), Vec3([0.0; 3]))
            .unwrap();
        assert_eq!(second, PhenomenonId(4));
        assert_ne!(first, second);
    }

    #[test]
    fn reset_keeps_added_scene_membership_and_resets_motion() {
        let mut session = WorkbenchSession::new(42);
        let added = session
            .add_body(2.0, Vec3([0.0, 3.0, 1.0]), Vec3([0.0; 3]))
            .unwrap();
        session.step().unwrap();
        assert_ne!(
            session
                .masses_at(SpatialScale::new(0))
                .unwrap()
                .iter()
                .find(|body| body.phenomenon == added)
                .unwrap()
                .position,
            Vec3([0.0, 3.0, 1.0])
        );

        session.reset();

        let restored = session
            .masses_at(SpatialScale::new(0))
            .unwrap()
            .iter()
            .find(|body| body.phenomenon == added)
            .unwrap();
        assert_eq!(restored.position, Vec3([0.0, 3.0, 1.0]));
        assert_eq!(restored.velocity, Vec3([0.0; 3]));
        assert!(session.phenomenon(added).is_some());
        assert_eq!(session.update_count(), 0);
    }

    #[test]
    fn add_rejects_invalid_body_without_mutating_the_scene() {
        let mut session = WorkbenchSession::new(42);
        let before = session.masses_at(SpatialScale::new(0)).unwrap().to_vec();
        assert_eq!(
            session.add_body(0.0, Vec3([0.0; 3]), Vec3([0.0; 3])),
            Err(GravityError::InvalidBody(PhenomenonId(3)))
        );
        assert_eq!(
            session.masses_at(SpatialScale::new(0)),
            Some(before.as_slice())
        );
        assert!(session.phenomenon(PhenomenonId(3)).is_none());

        assert_eq!(
            session.add_body(1.0, Vec3([1.0e308, 0.0, 0.0]), Vec3([0.0; 3])),
            Err(GravityError::NumericalOverflow)
        );
        assert_eq!(
            session.masses_at(SpatialScale::new(0)),
            Some(before.as_slice())
        );
        assert!(session.phenomenon(PhenomenonId(3)).is_none());
    }

    #[test]
    fn hierarchy_and_field_have_the_same_active_identity_set() {
        let mut session = WorkbenchSession::new(42);
        let added = session
            .add_body(1.0, Vec3([0.0, 2.0, 0.0]), Vec3([0.0; 3]))
            .unwrap();
        let mass_ids: Vec<_> = session
            .masses_at(SpatialScale::new(0))
            .unwrap()
            .iter()
            .map(|body| body.phenomenon)
            .collect();
        let hierarchy_ids: Vec<_> = session
            .phenomena()
            .iter()
            .filter(|phenomenon| phenomenon.parent == Some(PhenomenonId::UNIVERSE))
            .map(|phenomenon| phenomenon.id)
            .collect();
        assert_eq!(mass_ids, hierarchy_ids);
        assert!(session.phenomenon(added).is_some());
    }

    #[test]
    fn compiled_composition_exposes_generated_node_order_and_connections() {
        let session = WorkbenchSession::new(42);
        let nodes = session.compiled_composition();

        assert_eq!(
            nodes.iter().map(|node| node.id).collect::<Vec<_>>(),
            ["initial-masses", "initialize-masses", "advance-masses"]
        );
        assert_eq!(nodes[0].variant, Some("scene"));
        assert_eq!(
            nodes[1].callable,
            "crate::definition::gravity::initialize_point_masses"
        );
        assert_eq!(nodes[1].inputs[0].source_node, "initial-masses");
        assert_eq!(nodes[1].fields[0].binding_id, "point-masses");
        assert_eq!(nodes[2].fields[0].access, "read_write");
    }

    #[test]
    fn reset_keeps_recorded_seed_and_applied_settings() {
        let mut session = WorkbenchSession::new(1234);
        let settings = GravitySettings {
            gravitational_constant: 0.0,
            ..GravitySettings::default()
        };
        assert!(session.apply_settings(settings));
        assert_eq!(session.seed(), 1234);
        session.step().unwrap();
        session.reset();
        assert_eq!(session.seed(), 1234);
        assert_eq!(session.settings(), settings);
        assert_eq!(session.update_count(), 0);
    }
}
