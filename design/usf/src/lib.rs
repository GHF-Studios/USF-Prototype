//! General-purpose simulation substrate (conceptual sketch).
//! Public concepts do not expose Bevy or its ECS implementation.

pub mod runtime;
pub mod universe;
pub mod field;
pub mod kernel;
pub mod chunk;
pub mod scale;
pub mod hierarchy;
pub mod topology;
pub mod space;
pub mod time;
pub mod representation;
