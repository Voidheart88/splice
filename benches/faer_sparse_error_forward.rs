#![cfg(feature = "bench-internals")]
#![allow(
    clippy::single_match,
    clippy::let_and_return,
    clippy::missing_const_for_fn,
    clippy::suboptimal_flops,
    clippy::too_long_first_doc_paragraph,
    clippy::literal_string_with_formatting_args,
    clippy::option_if_let_else
)]

// Error benchmark for FaerSparse solver with Forward Euler integration

use std::sync::Arc;

use splice::bench_prelude::*;
use splice::sim::simulation_result::{Sim, SimulationResults};

/// Calculate Sum of Squared Errors (SSE) between numerical and analytical solution
/// over the entire time series
/// Note: This measures the error at node 2 (capacitor voltage), not node 1 (input voltage)
fn calculate_sse(results: &SimulationResults, r: f64, c: f64, v_final: f64) -> Option<f64> {
    for result in &results.results {
        match result {
            Sim::Tran(data) => {
                let mut sse = 0.0;
                let mut count = 0;

                for (t, vars) in data {
                    // Calculate analytical solution at this time
                    let analytical = rc_analytical_solution_golden(*t, r, c, v_final);

                    // Find voltage at node 2 (capacitor voltage)
                    for (var, val) in vars {
                        if var.name() == Arc::from("2") && var.unit() == splice::models::Unit::Volt
                        {
                            let error = val - analytical;
                            sse += error * error;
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
            _ => {}
        }
    }
    None
}

/// Run exactness test for FaerSparse solver with Forward Euler integration
/// Returns the Sum of Squared Errors (SSE) between numerical and analytical solution
pub fn run_faer_sparse_error_test_forward(
    spice_code: &str,
    r: f64,
    c: f64,
    v_final: f64,
) -> Result<f64, String> {
    let mut network = create_simulation_from_spice(spice_code)
        .map_err(|e| format!("FaerSparse: Failed to parse RC circuit: {:?}", e))?;

    // Set Forward Euler integration method
    network
        .options
        .push(splice::sim::SimulationOption::IntegrationMethod(
            splice::sim::IntegrationMethodEnum::ForwardEuler,
        ));

    let results = run_sim_with_results::<FaerSparseSolver>(network)
        .map_err(|e| format!("FaerSparse: Simulation failed: {:?}", e))?;

    // Calculate SSE over the entire time series
    if let Some(sse) = calculate_sse(&results, r, c, v_final) {
        Ok(sse)
    } else {
        Err("FaerSparse: Could not calculate SSE".to_string())
    }
}
