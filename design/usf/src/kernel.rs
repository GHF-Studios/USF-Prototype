/// Applicability of a reusable model, independent of any invocation.
pub struct KernelDefinition {
    operational_domain: OperationalDomain,
    geometry_requirements: GeometryRequirements,
    /* ? */
}

/// Particular circumstances and capabilities of one invocation.
/// Does not imply its own ECS World or a single chunk.
pub struct KernelContext {
    fields: FieldAccess,
    domain: DomainContext,
    scale: ScaleContext,
    space: SpatialContext,
    time: TemporalContext,
    resources: ResourceBudget,
    coverage: LoadedCoverage,
}
