/// A typed simulation mechanism from content-defined inputs to candidate output.
///
/// The input type makes consumed data explicit and the output type makes the
/// produced result explicit. Evaluating a Kernel does not grant authority to
/// publish that result into Universe state. Scheduling, input construction,
/// validation, and publication remain with content and its runtime host. A
/// mutable receiver lets a content-defined Kernel retain its own mechanism
/// state without requiring interior mutability.
pub trait Kernel<Inputs: ?Sized> {
    type Output;
    type Error;

    fn evaluate(&mut self, inputs: &Inputs) -> Result<Self::Output, Self::Error>;
}
