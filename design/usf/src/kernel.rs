pub struct KernelDomain {
    spatial_scale: RangeInclusive<SpatialScale>,
    /* ? additional and interdependent scale/property constraints */
}

pub struct KernelDefinition {
    domain: KernelDomain,
    /* ? behaviour */
}

pub struct KernelContext {
    spatial_scale: SpatialScale,
    fields: FieldAccess,
    /* ? domain, local spacetime, loaded coverage, resource budget */
}
