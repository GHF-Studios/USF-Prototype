/// A typed recognition mechanism over a content-defined set of inputs.
///
/// Implementations may retain evidence between observations. Their
/// content-defined output may describe classifications, uncertainty, or
/// invalidation; a Classifier does not select an evolution model or publish
/// Semantic State into the Universe.
pub trait Classifier<Inputs: ?Sized> {
    type Output;

    fn classify(&mut self, inputs: &Inputs) -> Self::Output;
}
