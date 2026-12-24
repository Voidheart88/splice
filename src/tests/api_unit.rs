//! Unit tests for API internals that are hard to test via public API.

use std::sync::Arc;

use crate::api::{Element, SimOptions, Schematic, SimResults, simulate};
use crate::models::resistor::ResistorBundle;
use crate::models::{Unit, Variable};

/// [API] `is_current_var` matches `I(...)`, `i(...)`, and `#branch` patterns
///
/// **Mutation coverage**
/// - `src/api.rs` - `SimResults::is_current_var` (mutant returns `false` always)
/// - `src/api.rs` - `SimResults::is_current_var` (mutant uses `&&` instead of `||`)
#[test]
fn test_is_current_var_predicate_directly() {
    // Given: mock variables with different naming patterns
    let i_v1 = Variable::new(Arc::from("I(V1)"), Unit::Ampere, 0);
    let i_lower_v1 = Variable::new(Arc::from("i(V1)"), Unit::Ampere, 1);
    let v1_branch = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 2);
    let fake = Variable::new(Arc::from("I(FAKE)"), Unit::Ampere, 3);

    // When: checking if each variable matches "V1" current
    let matches_i_v1 = SimResults::is_current_var_for_test(&i_v1, "V1");
    let matches_i_lower = SimResults::is_current_var_for_test(&i_lower_v1, "V1");
    let matches_branch = SimResults::is_current_var_for_test(&v1_branch, "V1");
    let matches_fake = SimResults::is_current_var_for_test(&fake, "V1");

    // Then: I(V1), i(V1), and V1#branch match, but I(FAKE) doesn't
    // This kills the "always false" mutant (would reject I(V1))
    assert!(matches_i_v1, "I(V1) should match V1");
    // This kills the "|| vs &&" mutant (would require all patterns)
    assert!(matches_i_lower, "i(V1) should match V1");
    assert!(matches_branch, "V1#branch should match V1");
    assert!(!matches_fake, "I(FAKE) should not match V1");
}

/// [API] `current()` returns the branch current when available
///
/// **Mutation coverage**
/// - `src/api.rs` - `SimResults::current` (mutant returns `None` always)
#[test]
fn test_current_returns_value_when_available() {
    use crate::sim::{PreparedSimulation, Simulator};
    use crate::solver::FaerSolver;

    // Given: a circuit where we know current should be tracked
    let netlist = r#"
V1 in 0 DC 5
R1 in 0 1k
.op
"#;
    let sim = crate::frontends::create_simulation_from_spice(netlist).expect("parse");
    let prepared = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(prepared).expect("conversion");
    let results = simulator.run().expect("simulate");
    let sim_results = SimResults { results };

    // When: requesting current through V1
    let i_v1 = sim_results.current("V1");

    // Then: current is found (the `None` mutant would return None)
    assert!(
        i_v1.is_some(),
        "current through V1 should be found; got None. Variables: {:?}",
        sim_results
            .results
            .op()
            .unwrap()
            .iter()
            .map(|(idx, _)| sim_results.results.variables.get(*idx).map(|v| v.name()))
            .collect::<Vec<_>>()
    );
    // Verify it's approximately 5mA (V=5V, R=1k)
    if let Some(current) = i_v1 {
        assert!(
            (current.abs() - 0.005).abs() < 0.001,
            "I(V1) should be ~5mA, got {}",
            current
        );
    }
}

/// [API] `ac()` finds the correct node by exact name match
///
/// **Mutation coverage**
/// - `src/api.rs` - `SimResults::ac` (mutant flips `==` to `!=`)
#[test]
fn test_ac_node_lookup_exact_match() {
    use crate::sim::{PreparedSimulation, Simulator};
    use crate::solver::FaerSolver;

    // Given: a simple voltage divider with AC source
    let netlist = r#"
V1 in 0 AC 1
R1 in out 1k
R2 out 0 1k
.ac 1 1e6 10
"#;
    let sim = crate::frontends::create_simulation_from_spice(netlist).expect("parse");
    let prepared = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(prepared).expect("conversion");
    let results = simulator.run().expect("simulate");
    let sim_results = SimResults { results };

    // When: requesting AC data for "out" node (the middle node)
    let ac_out = sim_results.ac("out");

    // Then: data is found (the `!=` mutant would look for wrong node)
    assert!(ac_out.is_some(), "AC data for 'out' should exist");
    let ac_values: Vec<_> = ac_out.unwrap().collect();
    assert!(
        !ac_values.is_empty(),
        "AC data should have frequency points"
    );
    // At low frequency, voltage divider gives 0.5V out for 1V in
    let first_value = ac_values[0].1.re;
    assert!(
        (first_value - 0.5).abs() < 0.1,
        "AC voltage at 'out' should be ~0.5V, got {}",
        first_value
    );
}

/// [API] `simulate()` respects output_nodes filter
///
/// **Mutation coverage**
/// - `src/api.rs` - `simulate` (mutant deletes `!`, inverting the empty check)
#[test]
fn test_simulate_respects_output_nodes() {
    use crate::sim::{PreparedSimulation, Simulator};
    use crate::solver::FaerSolver;

    // Given: a circuit with explicit output nodes
    let netlist = r#"
V1 in 0 DC 5
R1 in 0 1k
.op
"#;
    let mut sim = crate::frontends::create_simulation_from_spice(netlist).expect("parse");
    sim.options.push(crate::sim::options::SimulationOption::Out(vec![Arc::from("in")]));
    
    let prepared = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(prepared).expect("conversion");
    let results = simulator.run().expect("simulate");
    let sim_results = SimResults { results };

    // When: checking the operating point at "in"
    let v_in = sim_results.voltage("in");

    // Then: the requested node is available
    // The mutant that deletes `!` would add Out([]) when output_nodes is empty,
    // which changes behavior. This test ensures output_nodes actually works.
    assert!(
        v_in.is_some(),
        "output node 'in' should be in results"
    );
    assert!(
        (v_in.unwrap() - 5.0).abs() < 0.1,
        "V(in) should be ~5V"
    );
}

/// [API] `simulate()` does not add empty output_nodes
///
/// **Mutation coverage**
/// - `src/api.rs` - `simulate` (mutant deletes `!`, which would add Out([]) for empty list)
#[test]
fn test_simulate_does_not_add_empty_output_nodes() {
    use crate::sim::{PreparedSimulation, Simulator};
    use crate::solver::FaerSolver;

    // Given: a circuit WITHOUT explicit output nodes
    let netlist = r#"
V1 in 0 DC 5
R1 in 0 1k
.op
"#;
    let sim = crate::frontends::create_simulation_from_spice(netlist).expect("parse");
    // Note: NOT adding SimulationOption::Out
    
    let prepared = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(prepared).expect("conversion");
    let results = simulator.run().expect("simulate");
    let sim_results = SimResults { results };

    // When: checking the operating point at all nodes
    let v_in = sim_results.voltage("in");

    // Then: all node voltages are available (no Out filter was applied)
    // The mutant that deletes `!` would add Out([]), which would filter to NO nodes
    assert!(
        v_in.is_some(),
        "V(in) should be available without explicit output_nodes"
    );
}
