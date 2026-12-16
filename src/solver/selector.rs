//! Intelligent solver selection based on circuit size.

/// Intelligent solver selector
#[derive(Debug, Clone, Copy, Default)]
pub struct SolverSelector;

impl SolverSelector {
    /// Create a new solver selector.
    pub const fn new() -> Self {
        Self
    }

    /// Get a recommendation for solver selection
    pub const fn recommend_solver(&self, vars: usize) -> &'static str {
        if vars < 10 {
            "NalgebraSolver (best for very small circuits)"
        } else if vars < 100 {
            "FaerSparseSolver (best for small-medium circuits)"
        } else {
            "FaerSparseSolver (best for large circuits)"
        }
    }
}
