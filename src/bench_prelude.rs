//! Benchmark prelude module - common imports and utilities for benchmarks
//!
//! This module is feature-gated with `bench-internals` and should not be
//! included in public documentation.

pub use crate::frontends::create_simulation_from_spice;
pub use crate::frontends::serde::{SerdeCircuit, SerdeElement, SerdeOption, SerdeSimulation};
pub use crate::models::diode::{DiodeBundle, DiodeOptions};
pub use crate::models::resistor::ResistorBundle;
pub use crate::models::resistor::serde::SerdeResistor;
pub use crate::models::{Unit, Variable};
pub use crate::run_sim_for_benchmark;
pub use crate::run_sim_with_results;
pub use crate::sim::simulation_result::{Sim, SimulationResults};
pub use crate::sim::{IntegrationMethodEnum, SimulationOption};
pub use crate::solver::{FaerSolver, FaerSparseSolver, NalgebraSolver, RSparseSolver, Solver};
pub use crate::spot::Numeric;
pub use num::{One, Zero};
use rand::RngExt;
use rand::rng;
use std::collections::HashMap;

/// Generate a solvable linear system Ax = b for benchmarking solvers
///
/// Returns (A, b, x_true) where:
/// - A is a positive definite matrix constructed from L * L^T
/// - b = A * x_true
/// - x_true is the known solution
///
/// # Arguments
///
/// * `n` - Size of the system (n x n matrix)
/// * `density` - Sparsity density of the lower triangular matrix L (0.0 to 1.0)
///
/// # Example
///
/// ```ignore
/// let (a, b, x_true) = generate_solvable_system(10, 0.5);
/// ```
pub fn generate_solvable_system(
    n: usize,
    density: Numeric,
) -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) {
    let mut rng = rng();

    let l_entries: HashMap<(usize, usize), Numeric> = (0..n)
        .flat_map(|i| (0..=i).map(move |j| (i, j)))
        .filter_map(|(i, j)| {
            let val = if i == j {
                rng.random_range(0.5..2.0)
            } else if rng.random::<Numeric>() < density {
                rng.random_range(-Numeric::one()..Numeric::one())
            } else {
                return None;
            };
            Some(((i, j), val))
        })
        .collect();

    let mut l = vec![vec![Numeric::zero(); n]; n];
    l_entries.iter().for_each(|(&(i, j), &val)| {
        l[i][j] = val;
    });

    let a: Vec<Vec<Numeric>> = (0..n)
        .map(|i| (0..n).map(|j| dot_row(&l, i, j)).collect::<Vec<_>>())
        .collect();

    let x_true: Vec<Numeric> = (0..n)
        .map(|_| rng.random_range(-Numeric::from(5.0)..Numeric::from(5.0)))
        .collect();

    let b: Vec<Numeric> = a
        .iter()
        .map(|row| {
            row.iter()
                .zip(x_true.iter())
                .fold(Numeric::zero(), |acc, (&aij, &xj)| aij.mul_add(xj, acc))
        })
        .collect();

    (a, b, x_true)
}

/// Frobenius inner product of rows `i` and `j`.
fn dot_row(l: &[Vec<Numeric>], i: usize, j: usize) -> Numeric {
    l[i].iter()
        .zip(l[j].iter())
        .fold(Numeric::zero(), |acc, (&lik, &ljk)| lik.mul_add(ljk, acc))
}

/// Push a 1kΩ resistor between two node indices.
fn push_resistor(elements: &mut Vec<SerdeElement>, name: String, node0: usize, node1: usize) {
    elements.push(SerdeElement::Resistor(SerdeResistor {
        name,
        node0: node0.to_string(),
        node1: node1.to_string(),
        value: 1000.0,
    }));
}

/// Expand one grid row into horizontal and vertical resistors.
fn expand_row(
    elements: Vec<SerdeElement>,
    node_counter: usize,
    row: usize,
    rows: usize,
    cols: usize,
) -> (Vec<SerdeElement>, usize) {
    let (mut elements, node_counter) = (0..cols).fold(
        (elements, node_counter),
        |(mut elements, mut node_counter), col| {
            let current_node = if row == 0 && col == 0 {
                1
            } else {
                node_counter - 1
            };
            let next_node = if col == cols - 1 { 0 } else { node_counter };

            if next_node != 0 {
                let name = format!("R{row}_{col}");
                push_resistor(&mut elements, name, current_node, next_node);
                node_counter += 1;
            }
            (elements, node_counter)
        },
    );

    if row < rows - 1 {
        let start_node = if row == 0 { 1 } else { node_counter - cols };
        push_resistor(
            &mut elements,
            format!("Rvert_{row}"),
            start_node,
            node_counter,
        );
    }

    (elements, node_counter)
}

/// Generate a simple RC circuit for benchmarking
///
/// Returns a SerdeCircuit with:
/// - One voltage source (5V DC)
/// - One resistor (1kOhm)
/// - OP simulation
pub fn create_simple_rc_circuit() -> SerdeCircuit {
    use crate::models::vsource::serde::SerdeVSource;

    SerdeCircuit {
        elements: vec![
            SerdeElement::Resistor(SerdeResistor {
                name: "R1".to_string(),
                node0: "n1".to_string(),
                node1: "0".to_string(),
                value: 1000.0,
            }),
            SerdeElement::VSource(SerdeVSource {
                name: "V1".to_string(),
                node0: "0".to_string(),
                node1: "n1".to_string(),
                value: 5.0,
                ac_value: None,
            }),
        ],
        simulations: vec![SerdeSimulation::OP],
        options: vec![SerdeOption {
            out: Some("n1".to_string()),
            temp: None,
            autotune: None,
            integration: None,
            gmin: None,
            rshunt: None,
        }],
    }
}

/// Generate a medium-sized circuit with multiple components
///
/// # Arguments
///
/// * `size` - Number of resistors in the series chain
///
/// Returns a SerdeCircuit with:
/// - One voltage source (5V DC)
/// - `size` resistors in series (1kOhm each)
/// - One end resistor to ground
/// - OP simulation
pub fn create_medium_circuit(size: usize) -> SerdeCircuit {
    use crate::models::vsource::serde::SerdeVSource;

    let voltage_source = SerdeElement::VSource(SerdeVSource {
        name: "V1".to_string(),
        node0: "0".to_string(),
        node1: "n1".to_string(),
        value: 5.0,
        ac_value: None,
    });

    let resistors: Vec<_> = (1..=size)
        .map(|i| {
            let node0 = if i == 1 {
                "n1".to_string()
            } else {
                format!("n{i}")
            };
            SerdeElement::Resistor(SerdeResistor {
                name: format!("R{i}"),
                node0,
                node1: format!("n{}", i + 1),
                value: 1000.0,
            })
        })
        .collect();

    let end_resistor = SerdeElement::Resistor(SerdeResistor {
        name: "R_end".to_string(),
        node0: format!("n{}", size + 1),
        node1: "0".to_string(),
        value: 1000.0,
    });

    let elements: Vec<_> = std::iter::once(voltage_source)
        .chain(resistors)
        .chain(std::iter::once(end_resistor))
        .collect();

    SerdeCircuit {
        elements,
        simulations: vec![SerdeSimulation::OP],
        options: vec![SerdeOption {
            out: Some(format!("n{}", size + 1)),
            temp: None,
            autotune: None,
            integration: None,
            gmin: None,
            rshunt: None,
        }],
    }
}

/// Generate a large resistor grid circuit for stress testing
///
/// # Arguments
///
/// * `rows` - Number of rows in the grid
/// * `cols` - Number of columns in the grid
///
/// Returns a SerdeCircuit with a resistor grid pattern
pub fn create_large_circuit(rows: usize, cols: usize) -> SerdeCircuit {
    use crate::models::vsource::serde::SerdeVSource;

    let voltage_source = SerdeElement::VSource(SerdeVSource {
        name: "V1".to_string(),
        node0: "0".to_string(),
        node1: "n1".to_string(),
        value: 5.0,
        ac_value: None,
    });

    // Create resistor grid using fold to thread node_counter state
    let (grid_resistors, _) = (0..rows)
        .fold((Vec::new(), 2usize), |(elements, node_counter), row| {
            expand_row(elements, node_counter, row, rows, cols)
        });

    let elements: Vec<_> = std::iter::once(voltage_source)
        .chain(grid_resistors)
        .collect();

    SerdeCircuit {
        elements,
        simulations: vec![SerdeSimulation::OP],
        options: vec![SerdeOption {
            out: Some("n1".to_string()),
            temp: None,
            autotune: None,
            integration: None,
            gmin: None,
            rshunt: None,
        }],
    }
}

/// Generate an RC step response circuit for error benchmarking
///
/// Returns a SPICE circuit description with:
/// - One voltage source (10V DC step)
/// - One resistor (1kOhm)
/// - One capacitor (100nF)
///
/// # Arguments
///
/// * `r` - Resistance in Ohms (default: 1000)
/// * `c` - Capacitance in Farads (default: 100e-9)
/// * `v_final` - Final voltage in Volts (default: 10)
pub fn generate_rc_step_circuit(r: Numeric, c: Numeric, v_final: Numeric) -> String {
    format!(
        "V1 1 0 DC {}\nR1 1 2 {}\nC1 2 0 {}\n.tran 0.01 0.01",
        v_final, r, c
    )
}

/// Calculate the analytical solution for RC step response
///
/// Uses the standard formula: V(t) = V_final * (1 - exp(-t/RC))
///
/// # Arguments
///
/// * `t` - Time in seconds
/// * `r` - Resistance in Ohms
/// * `c` - Capacitance in Farads
/// * `v_final` - Final voltage in Volts
pub fn rc_analytical_solution_golden(
    t: Numeric,
    r: Numeric,
    c: Numeric,
    v_final: Numeric,
) -> Numeric {
    let tau = r * c;
    v_final * (Numeric::one() - (-t / tau).exp())
}
