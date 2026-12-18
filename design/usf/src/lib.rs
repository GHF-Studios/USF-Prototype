//! General-purpose simulation substrate (conceptual sketch).
//! Bevy is private execution machinery.

pub mod runtime;
pub mod universe;
pub mod scale;
pub mod field;
pub mod kernel;
pub mod chunk;

// Parked: hierarchy, topology, space, time, representation.
// Their requirements remain; their API shape has not been earned yet.
