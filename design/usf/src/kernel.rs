/// A reusable domain model. Applicability may span many scales and depend
/// on other properties; the model is distinct from any invocation.
pub struct KernelDefinition {
    operational_domain: OperationalDomain,
    /* ? behaviour */
}

/// One invocation at exactly one characteristic spatial scale.
/// Field capabilities can permit access to other scales.
pub struct KernelContext {
    scale: SpatialScale,
    fields: FieldAccess,
    /* ? applicable domain, resource budget */
    /* ? local spatial and temporal context and loaded coverage, as needed */
}
