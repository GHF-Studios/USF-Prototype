/// Failure from a bounded scalar bisection solve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BisectionError {
    InvalidSettings,
    NonFiniteEndpoint,
    NotBracketed,
    NonFiniteResidual,
    Stagnated,
    DidNotConverge,
}

/// Find a root in a finite bracket by bisection.
///
/// The function must be continuous over the bracket. `x_tolerance` bounds the
/// remaining interval width; `residual_tolerance` accepts a sufficiently
/// small function value. Domain-specific code chooses the bracket and both
/// tolerances.
pub fn bisect_root(
    mut function: impl FnMut(f64) -> f64,
    mut lower: f64,
    mut upper: f64,
    x_tolerance: f64,
    residual_tolerance: f64,
    max_iterations: usize,
) -> Result<f64, BisectionError> {
    if !lower.is_finite()
        || !upper.is_finite()
        || lower >= upper
        || !x_tolerance.is_finite()
        || x_tolerance <= 0.0
        || !residual_tolerance.is_finite()
        || residual_tolerance < 0.0
        || max_iterations == 0
    {
        return Err(BisectionError::InvalidSettings);
    }

    let mut lower_residual = function(lower);
    let upper_residual = function(upper);
    if !lower_residual.is_finite() || !upper_residual.is_finite() {
        return Err(BisectionError::NonFiniteEndpoint);
    }
    if lower_residual.abs() <= residual_tolerance {
        return Ok(lower);
    }
    if upper_residual.abs() <= residual_tolerance {
        return Ok(upper);
    }
    if lower_residual.is_sign_positive() == upper_residual.is_sign_positive() {
        return Err(BisectionError::NotBracketed);
    }

    for _ in 0..max_iterations {
        if upper - lower <= x_tolerance {
            return Ok(lower * 0.5 + upper * 0.5);
        }
        let midpoint = lower * 0.5 + upper * 0.5;
        if midpoint == lower || midpoint == upper {
            return Err(BisectionError::Stagnated);
        }
        let residual = function(midpoint);
        if !residual.is_finite() {
            return Err(BisectionError::NonFiniteResidual);
        }
        if residual.abs() <= residual_tolerance {
            return Ok(midpoint);
        }
        if residual.is_sign_positive() == lower_residual.is_sign_positive() {
            lower = midpoint;
            lower_residual = residual;
        } else {
            upper = midpoint;
        }
    }
    Err(BisectionError::DidNotConverge)
}
