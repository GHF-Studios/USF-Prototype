//! Show that one authored state type can have independent Phenomena at
//! multiple scales without changing the Universe implementation.

use usf_bevy_host::{SpatialScale, Universe, UniverseSeed};
use usf_core::phenomenon::{Phenomenon, PhenomenonId};

const COARSE_SCALE: SpatialScale = SpatialScale::new(4);
const FINE_SCALE: SpatialScale = SpatialScale::new(0);
const TICKS: usize = 240;
const TOLERANCE: f64 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq)]
struct OscillatorState {
    position: f64,
    velocity: f64,
}

/// Authored scalar model and its evolution rule, independent of host storage.
#[derive(Clone, Copy)]
struct OscillatorDefinition {
    phenomenon_id: PhenomenonId,
    initial_state: OscillatorState,
    angular_frequency: f64,
    dt: f64,
}

impl OscillatorDefinition {
    fn initial_phenomenon(self) -> Phenomenon<OscillatorState> {
        Phenomenon::new(self.phenomenon_id, self.initial_state)
    }

    fn advance(self, phenomena: &mut [Phenomenon<OscillatorState>]) {
        let acceleration = self.angular_frequency.powi(2);
        for phenomenon in phenomena {
            let state = phenomenon.state_mut();
            state.velocity -= acceleration * state.position * self.dt;
            state.position += state.velocity * self.dt;
        }
    }
}

fn main() -> Result<(), String> {
    let coarse_definition = OscillatorDefinition {
        phenomenon_id: PhenomenonId::new(700),
        initial_state: OscillatorState {
            position: 2.0,
            velocity: 0.0,
        },
        angular_frequency: 0.5,
        dt: 0.02,
    };
    let fine_definition = OscillatorDefinition {
        phenomenon_id: PhenomenonId::new(701),
        initial_state: OscillatorState {
            position: 1.0,
            velocity: 0.0,
        },
        angular_frequency: 0.75,
        dt: 0.01,
    };

    let mut coarse_reference = vec![coarse_definition.initial_phenomenon()];
    let mut fine_reference = vec![fine_definition.initial_phenomenon()];
    let mut bevy = Universe::create(
        |context| {
            context.set_spatial_scale_traversal([COARSE_SCALE, FINE_SCALE]);
            context.install_phenomena(COARSE_SCALE, vec![coarse_definition.initial_phenomenon()]);
            context.install_phenomena(FINE_SCALE, vec![fine_definition.initial_phenomenon()]);
            context.add_phenomenon_system(COARSE_SCALE, move |phenomena| {
                coarse_definition.advance(phenomena)
            });
            context.add_phenomenon_system(FINE_SCALE, move |phenomena| {
                fine_definition.advance(phenomena)
            });
        },
        UniverseSeed(0),
    );

    for _ in 0..TICKS {
        coarse_definition.advance(&mut coarse_reference);
        fine_definition.advance(&mut fine_reference);
        bevy.update();
        compare_scale(
            &bevy,
            COARSE_SCALE,
            &coarse_reference,
            coarse_definition.phenomenon_id,
        )?;
        compare_scale(
            &bevy,
            FINE_SCALE,
            &fine_reference,
            fine_definition.phenomenon_id,
        )?;
    }

    println!(
        "same OscillatorState type evolved at two scales for {TICKS} ticks; coarse x={:.6}, fine x={:.6}",
        coarse_reference[0].state().position,
        fine_reference[0].state().position
    );
    Ok(())
}

fn compare_scale(
    bevy: &Universe,
    scale: SpatialScale,
    reference: &[Phenomenon<OscillatorState>],
    expected_id: PhenomenonId,
) -> Result<(), String> {
    let observed = bevy
        .phenomena::<OscillatorState>(scale)
        .ok_or_else(|| format!("Bevy host omitted the oscillator at scale {scale:?}"))?;
    if observed.len() != 1 || observed[0].id() != expected_id {
        return Err(format!(
            "oscillator identity/count changed at scale {scale:?}"
        ));
    }
    let state_error = (observed[0].state().position - reference[0].state().position)
        .abs()
        .max((observed[0].state().velocity - reference[0].state().velocity).abs());
    if state_error > TOLERANCE {
        return Err(format!(
            "reference and Bevy oscillator at scale {scale:?} diverged by {state_error:.3e}"
        ));
    }
    Ok(())
}
