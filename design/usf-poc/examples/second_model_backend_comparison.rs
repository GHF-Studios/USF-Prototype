//! Show that the existing typed POC host can run a second, independently
//! authored content model without changing the Universe implementation.

use usf::phenomenon::{Phenomenon, PhenomenonId};
use usf_poc::runtime::{SpatialScale, Universe, UniverseSeed};

const SCALE: SpatialScale = SpatialScale::new(4);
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
    let definition = OscillatorDefinition {
        phenomenon_id: PhenomenonId::new(700),
        initial_state: OscillatorState {
            position: 1.0,
            velocity: 0.0,
        },
        angular_frequency: 0.75,
        dt: 0.01,
    };

    let mut reference = vec![definition.initial_phenomenon()];
    let mut bevy = Universe::create(
        |context| {
            context.set_spatial_scale_traversal([SCALE]);
            context.install_phenomena(SCALE, vec![definition.initial_phenomenon()]);
            context.add_phenomenon_system(move |phenomena| definition.advance(phenomena));
        },
        UniverseSeed(0),
    );

    for _ in 0..TICKS {
        definition.advance(&mut reference);
        bevy.update();
        let observed = bevy
            .phenomena::<OscillatorState>(SCALE)
            .ok_or_else(|| "Bevy host omitted the oscillator Phenomenon".to_owned())?;
        if observed.len() != 1 || observed[0].id() != definition.phenomenon_id {
            return Err("oscillator Phenomenon identity/count changed in Bevy host".into());
        }
        let state_error = (observed[0].state().position - reference[0].state().position)
            .abs()
            .max((observed[0].state().velocity - reference[0].state().velocity).abs());
        if state_error > TOLERANCE {
            return Err(format!(
                "reference and Bevy oscillator diverged by {state_error:.3e}"
            ));
        }
    }

    println!(
        "same OscillatorDefinition matched through direct and Bevy hosts for {TICKS} ticks: x={:.6}, v={:.6}",
        reference[0].state().position,
        reference[0].state().velocity
    );
    Ok(())
}
