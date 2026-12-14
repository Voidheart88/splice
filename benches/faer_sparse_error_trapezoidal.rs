#![cfg(feature = "bench-internals")]

// Error benchmark for FaerSparse solver with Trapezoidal integration

use std::sync::Arc;

use splice::bench_prelude::*;
use splice::sim::simulation_result::{Sim, SimulationResults};

/// Calculate Sum of Squared Errors (SSE) between numerical and analytical solution
/// over the entire time series
/// Note: This measures the error at node 2 (capacitor voltage), not node 1 (input voltage)
fn calculate_sse(
    results: &SimulationResults,
    r: Numeric,
    c: Numeric,
    v_final: Numeric,
) -> Option<Numeric> {
    for result in &results.results {
        if let Sim::Tran(data) = result {
            let mut sse = Numeric::zero();
            let mut count = 0;

            for (t, vars) in data {
                // Calculate analytical solution at this time
                let analytical = rc_analytical_solution_golden(*t, r, c, v_final);

                // Find voltage at node 2 (capacitor voltage)
                for (var, val) in results.variables.resolve(vars) {
                    if var.name() == Arc::from("2") && var.unit() == splice::models::Unit::Volt {
                        let error = val - analytical;
                        sse = error.mul_add(error, sse);
                        count += 1;
                        break;
                    }
                }
            }

            if count > 0 {
                return Some(sse);
            }
            return None;
        }
    }
    None
}

/// Run exactness test for FaerSparse solver with Trapezoidal integration
/// Returns the Sum of Squared Errors (SSE) between numerical and analytical solution
pub fn run_faer_sparse_error_test_trapezoidal(
    spice_code: &str,
    r: Numeric,
    c: Numeric,
    v_final: Numeric,
) -> Result<Numeric, String> {
    let mut network = create_simulation_from_spice(spice_code)
        .map_err(|e| format!("FaerSparse: Failed to parse RC circuit: {:?}", e))?;

    // Set Trapezoidal integration method
    network
        .options
        .push(splice::sim::SimulationOption::IntegrationMethod(
            splice::sim::IntegrationMethodEnum::Trapezoidal,
        ));

    let results = run_sim_with_results::<FaerSparseSolver>(network)
        .map_err(|e| format!("FaerSparse: Simulation failed: {:?}", e))?;

    // Calculate SSE over the entire time series
    calculate_sse(&results, r, c, v_final).map_or_else(
        || Err("FaerSparse: Could not calculate SSE".to_string()),
        Ok,
    )
}
