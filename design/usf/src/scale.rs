pub struct Scale<P> {
    index: i32,
    property: PhantomData<P>,
}

pub struct Length;
pub struct Duration;

pub type SpatialScale = Scale<Length>;
pub type TemporalScale = Scale<Duration>;

pub struct ScaleBucket {
    scale: SpatialScale,
    /* ? */
}
