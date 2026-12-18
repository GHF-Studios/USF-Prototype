/// Exactly one structural spatial scale, rather than a layer bitmask.
/// Other property scales describe the operating conditions of models.
pub struct SpatialScale(pub i32);

/// A scale-local bucket of state and applicable work.
/// Not necessarily a Bevy World, schedule, or physical reference frame.
pub struct Scale {
    id: SpatialScale,
    /* ? scale-wide and regional state */
}
