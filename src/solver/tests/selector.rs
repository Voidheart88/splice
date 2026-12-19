use crate::solver::SolverSelector;

/// Solver Recommendation Test
///
/// **Given** a SolverSelector
/// **When** recommend_solver is called for sizes 5, 50, and 200
/// **Then** recommendations match expected solver names:
///   - Size 5: NalgebraSolver (best for very small circuits)
///   - Size 50: FaerSparseSolver (best for small-medium circuits)
///   - Size 200: FaerSparseSolver (best for large circuits)
#[test]
fn test_solver_recommendation() {
    // Given: default selector
    let selector = SolverSelector::new();

    // When: recommendations requested for different sizes
    // Then: correct solver names returned
    assert_eq!(
        selector.recommend_solver(5),
        "NalgebraSolver (best for very small circuits)"
    );

    assert_eq!(
        selector.recommend_solver(50),
        "FaerSparseSolver (best for small-medium circuits)"
    );

    assert_eq!(
        selector.recommend_solver(200),
        "FaerSparseSolver (best for large circuits)"
    );
}

/// [Auto] A near-pure width-1 chain selects the column solver
#[test]
fn test_choose_chain_selects_splice() {
    use crate::solver::Solvers;
    use crate::solver::selector::SolverSelector;

    // Given: a tridiagonal chain pattern
    let n = 100;
    let mut columns = vec![Vec::new(); n];
    (0..n).for_each(|i| {
        columns[i].push(i);
        if i + 1 < n {
            columns[i].push(i + 1);
            columns[i + 1].push(i);
        }
    });

    // When/Then: it selects the column kernel (measured faster there)
    assert_eq!(SolverSelector::choose(n, &columns), Solvers::Splice);
}

/// [Auto] A dense pattern selects the supernodal solver
#[test]
fn test_choose_dense_selects_klu() {
    use crate::solver::Solvers;
    use crate::solver::selector::SolverSelector;

    // Given: a fully dense pattern
    let n = 20;
    let columns: Vec<Vec<usize>> = (0..n).map(|_| (0..n).collect()).collect();

    // When/Then: it selects the supernodal solver
    assert_eq!(SolverSelector::choose(n, &columns), Solvers::SpliceKlu);
}

/// [Auto] A 2D mesh selects the supernodal solver
#[test]
fn test_choose_mesh_selects_klu() {
    use crate::solver::Solvers;
    use crate::solver::selector::SolverSelector;

    // Given: a 30x30 four-neighbour mesh
    let side = 30;
    let n = side * side;
    let mut columns = vec![Vec::new(); n];
    (0..side).for_each(|row| {
        (0..side).for_each(|col| {
            let node = row * side + col;
            columns[node].push(node);
            if col + 1 < side {
                columns[node].push(node + 1);
                columns[node + 1].push(node);
            }
            if row + 1 < side {
                columns[node].push(node + side);
                columns[node + side].push(node);
            }
        });
    });

    // When/Then: it selects the supernodal solver (measured 8x faster)
    assert_eq!(SolverSelector::choose(n, &columns), Solvers::SpliceKlu);
}

/// [Auto] The simulation-level selector reads the circuit pattern
#[test]
fn test_for_simulation_reads_the_pattern() {
    use crate::frontends::create_simulation_from_spice;
    use crate::solver::Solvers;
    use crate::solver::selector::SolverSelector;

    // Given: a parsed RC netlist
    let simulation = create_simulation_from_spice("V1 1 0 5\nR1 1 2 1k\nC1 2 0 1u\n.op\n")
        .expect("parse");

    // When: the automatic choice runs
    let choice = SolverSelector::for_simulation(&simulation);

    // Then: it resolves to a concrete solver
    assert!(matches!(choice, Solvers::Splice | Solvers::SpliceKlu));
}
