//! Intelligent solver selection from the circuit's sparsity pattern.

use crate::frontends::Simulation;
use crate::solver::splice_klu::{amd, btf, symbolic};
use crate::spot::Numeric;

use super::Solvers;

/// Intelligent solver selector
#[derive(Debug, Clone, Copy, Default)]
pub struct SolverSelector;

impl SolverSelector {
    /// Create a new solver selector
    pub const fn new() -> Self {
        Self
    }

    /// Get a size-based recommendation (human readable)
    pub const fn recommend_solver(&self, vars: usize) -> &'static str {
        if vars < 10 {
            "NalgebraSolver (best for very small circuits)"
        } else if vars < 100 {
            "FaerSparseSolver (best for small-medium circuits)"
        } else {
            "FaerSparseSolver (best for large circuits)"
        }
    }

    /// Resolves [`Solvers::Auto`] from a circuit's MNA pattern.
    #[must_use]
    pub fn for_simulation(simulation: &Simulation) -> Solvers {
        let n = simulation.variables.len();
        let mut columns = vec![Vec::new(); n];
        simulation
            .elements
            .iter()
            .filter_map(|element| element.get_stamp_indices())
            .flatten()
            .for_each(|(row, col)| columns[col].push(row));
        Self::choose(n, &columns)
    }

    /// Chooses the solver from the symbolic structure of a pattern.
    ///
    /// The supernodal solver wins when the analysis produces panels wider
    /// than a chain or dense columns; the column kernel wins on near-pure
    /// width-1 chains. The thresholds come from the measured sparsity sweep
    /// (`splice_klu_bench`) and are heuristic. The choice is logged at info
    /// level.
    #[must_use]
    pub fn choose(n: usize, columns: &[Vec<usize>]) -> Solvers {
        let choice = if n == 0 {
            Solvers::Splice
        } else {
            let btf = btf::block_triangular_form(n, columns);
            let orderings = amd::block_orderings(&btf, columns);
            let analysis = symbolic::analyze(n, columns, &btf, &orderings);
            let mean_width = n as Numeric / analysis.supernodes.len().max(1) as Numeric;
            let nnz_per_column = analysis.nnz() as Numeric / n as Numeric;
            log::info!(
                "auto solver: {} variables, {} supernode(s), {} stored entries \
                 (mean width {mean_width:.2}, {nnz_per_column:.2} nnz/column)",
                n,
                analysis.supernodes.len(),
                analysis.nnz()
            );
            if nnz_per_column > 5.0 || mean_width >= 1.4 {
                Solvers::SpliceKlu
            } else {
                Solvers::Splice
            }
        };
        log::info!("auto solver: selected {}", choice.name());
        choice
    }
}
