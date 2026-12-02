use log::info;

use crate::models::Element;
use crate::sim::commands::SimulationCommand;
use crate::sim::options::{IntegrationMethodEnum, SimulationOption};
use crate::spot::Numeric;

/// Represents a time constant analysis result
#[derive(Debug, Clone)]
struct TimeConstantAnalysis {
    min_time_constant: Option<Numeric>,
    max_time_constant: Option<Numeric>,
    has_rc_circuits: bool,
    has_rl_circuits: bool,
}

/// Represents circuit characteristics for autotuning
#[derive(Debug, Clone)]
struct CircuitCharacteristics {
    time_constants: TimeConstantAnalysis,
    has_nonlinear_elements: bool,
    has_capacitors: bool,
    has_inductors: bool,
    has_diodes: bool,
    has_mosfets: bool,
}

/// Analyzes the circuit and suggests optimal simulation settings
pub fn analyze_circuit_and_suggest_settings(
    elements: &[Element],
    commands: &[SimulationCommand],
) -> Vec<SimulationOption> {
    let mut options = Vec::new();

    info!("Analyzing circuit for optimal simulation settings...");

    // Perform comprehensive circuit analysis
    let circuit_analysis = analyze_circuit_elements(elements);

    // Analyze simulation commands
    let has_transient = commands
        .iter()
        .any(|cmd| matches!(cmd, SimulationCommand::Tran(_, _)));
    let has_ac = commands
        .iter()
        .any(|cmd| matches!(cmd, SimulationCommand::Ac(_, _, _, _)));
    let has_dc = commands
        .iter()
        .any(|cmd| matches!(cmd, SimulationCommand::Dc(_, _, _, _, _)));

    info!("Circuit analysis:");
    info!(
        "  Nonlinear elements: {}",
        circuit_analysis.has_nonlinear_elements
    );
    info!("  Capacitors: {}", circuit_analysis.has_capacitors);
    info!("  Inductors: {}", circuit_analysis.has_inductors);
    info!("  Diodes: {}", circuit_analysis.has_diodes);
    info!("  MOSFETs: {}", circuit_analysis.has_mosfets);
    info!("  Simulation types - Transient: {has_transient}, AC: {has_ac}, DC: {has_dc}");

    // Display time constant analysis
    if let Some(min_tc) = circuit_analysis.time_constants.min_time_constant {
        info!("  Min time constant: {min_tc:.2e} s");
    }
    if let Some(max_tc) = circuit_analysis.time_constants.max_time_constant {
        info!("  Max time constant: {max_tc:.2e} s");
    }

    // Suggest integration method based on circuit characteristics
    let integration_method = suggest_integration_method(
        circuit_analysis.has_nonlinear_elements,
        circuit_analysis.has_capacitors,
        circuit_analysis.has_inductors,
    );
    options.push(SimulationOption::IntegrationMethod(
        integration_method.clone(),
    ));

    // Suggest optimal timestep for transient simulations (collapsed if)
    if let Some(suggested_timestep) = suggest_optimal_timestep(&circuit_analysis)
        && has_transient
    {
        info!("  -> Suggested max timestep: {suggested_timestep:.2e} s for transient analysis");
        // Note: Time step suggestions for transient analysis
        // Current limitation: Time step is part of Tran command structure
    }

    // Suggest AC analysis parameters if applicable
    if has_ac {
        suggest_ac_parameters_based_on_circuit(&circuit_analysis);
    }

    info!("Autotune suggestions applied:");
    info!("  Integration method: {integration_method:?}");

    options
}

/// Analyzes circuit elements and extracts characteristics
fn analyze_circuit_elements(elements: &[Element]) -> CircuitCharacteristics {
    let mut characteristics = CircuitCharacteristics {
        time_constants: TimeConstantAnalysis {
            min_time_constant: None,
            max_time_constant: None,
            has_rc_circuits: false,
            has_rl_circuits: false,
        },
        has_nonlinear_elements: false,
        has_capacitors: false,
        has_inductors: false,
        has_diodes: false,
        has_mosfets: false,
    };

    // Collect resistors, capacitors, and inductors for time constant analysis
    let mut resistors = Vec::new();
    let mut capacitors = Vec::new();
    let mut inductors = Vec::new();

    elements.iter().for_each(|element| match element {
        Element::Resistor(res) => resistors.push(res.value()),
        Element::Capacitor(cap) => {
            capacitors.push(cap.value);
            characteristics.has_capacitors = true;
        }
        Element::Inductor(ind) => {
            inductors.push(ind.value);
            characteristics.has_inductors = true;
        }
        Element::Diode(_) => {
            characteristics.has_diodes = true;
            characteristics.has_nonlinear_elements = true;
        }
        Element::Mos0(_) => {
            characteristics.has_mosfets = true;
            characteristics.has_nonlinear_elements = true;
        }
        _ => {}
    });

    // Analyze time constants
    if !resistors.is_empty() {
        analyze_rc_time_constants(&resistors, &capacitors, &mut characteristics.time_constants);
        analyze_rl_time_constants(&resistors, &inductors, &mut characteristics.time_constants);
    }

    characteristics
}

/// Analyzes RC time constants from resistor and capacitor values
fn analyze_rc_time_constants(
    resistors: &[Numeric],
    capacitors: &[Numeric],
    analysis: &mut TimeConstantAnalysis,
) {
    if capacitors.is_empty() {
        return;
    }

    analysis.has_rc_circuits = true;
    let rc_time_constants: Vec<Numeric> = resistors
        .iter()
        .flat_map(|&r| capacitors.iter().map(move |&c| r * c))
        .collect();

    update_time_constants(analysis, &rc_time_constants);
}

/// Analyzes RL time constants from resistor and inductor values
fn analyze_rl_time_constants(
    resistors: &[Numeric],
    inductors: &[Numeric],
    analysis: &mut TimeConstantAnalysis,
) {
    if inductors.is_empty() {
        return;
    }

    analysis.has_rl_circuits = true;
    let rl_time_constants: Vec<Numeric> = inductors
        .iter()
        .flat_map(|&l| resistors.iter().map(move |&r| l / r))
        .collect();

    update_time_constants(analysis, &rl_time_constants);
}

/// Updates time constant analysis with new values
fn update_time_constants(analysis: &mut TimeConstantAnalysis, new_time_constants: &[Numeric]) {
    new_time_constants
        .iter()
        .copied()
        .filter(|&tc| tc > 1e-15 && tc < 1e3)
        .for_each(|tc| {
            analysis.min_time_constant =
                Some(analysis.min_time_constant.map_or(tc, |min| min.min(tc)));
            analysis.max_time_constant =
                Some(analysis.max_time_constant.map_or(tc, |max| max.max(tc)));
        });
}

/// Suggests the optimal integration method based on circuit characteristics
fn suggest_integration_method(
    has_nonlinear_elements: bool,
    has_capacitors: bool,
    has_inductors: bool,
) -> IntegrationMethodEnum {
    // Backward Euler is preferred for nonlinear elements due to:
    // 1. Unconditional stability (L-stable) - crucial for nonlinear convergence
    // 2. Numerical damping - prevents oscillations common with nonlinear elements
    // 3. Robustness - more forgiving with difficult nonlinearities (diodes, MOSFETs)
    //
    // Note: TRAPS would offer better accuracy but is not implemented.
    // Trapezoidal is more accurate but can cause numerical oscillations with nonlinear elements.
    if has_nonlinear_elements {
        info!("  -> Using Backward Euler for stability with nonlinear elements");
        return IntegrationMethodEnum::BackwardEuler;
    }

    // For circuits with capacitors and inductors, trapezoidal can be more accurate
    if has_capacitors && has_inductors {
        info!("  -> Using Trapezoidal for better accuracy with LC circuits");
        return IntegrationMethodEnum::Trapezoidal;
    }

    // For circuits with only capacitors, trapezoidal can be a good choice
    if has_capacitors {
        info!("  -> Using Trapezoidal for better accuracy with capacitive circuits");
        return IntegrationMethodEnum::Trapezoidal;
    }

    // Default to Backward Euler for general stability
    info!("  -> Using Backward Euler as default for stability");
    IntegrationMethodEnum::BackwardEuler
}

/// Suggests optimal timestep based on circuit time constants
fn suggest_optimal_timestep(analysis: &CircuitCharacteristics) -> Option<Numeric> {
    analysis.time_constants.min_time_constant.map(|min_tc| {
        // Use 1/20 to 1/50 of the smallest time constant as a good starting point
        // This ensures we capture the fastest dynamics in the circuit
        let suggested_timestep = min_tc / 20.0; // FIXME: This is a magic value that should be derived from the numeric type

        // Apply reasonable bounds
        suggested_timestep.clamp(1e-12, 1e-6)
    })
}

/// Suggests AC analysis parameters based on circuit characteristics
fn suggest_ac_parameters_based_on_circuit(analysis: &CircuitCharacteristics) {
    if let (Some(min_tc), Some(max_tc)) = (
        analysis.time_constants.min_time_constant,
        analysis.time_constants.max_time_constant,
    ) {
        // Calculate frequency range based on time constants
        // f_min = 1/(2π * max_time_constant)
        // f_max = 1/(2π * min_time_constant)
        let f_min = 1.0 / (2.0 * std::f64::consts::PI * max_tc); // FIXME: These should be constants from SPOT
        let f_max = 1.0 / (2.0 * std::f64::consts::PI * min_tc); // FIXME: These should be constants from SPOT

        info!("  -> Suggested AC frequency range: {f_min:.2e} Hz to {f_max:.2e} Hz");

        // Suggest logarithmic scale for wide frequency ranges
        if f_max / f_min > 100.0 {
            // FIXME: this should be a constant derived from the numeric type
            info!("  -> Suggested AC mode: Decade (logarithmic scale) for wide frequency range");
        }
    }
}

/// Analyzes transient simulation parameters and suggests optimal settings
pub const fn analyze_transient_parameters(tstep: Numeric, tstop: Numeric) -> (Numeric, Numeric) {
    // For now, just return the original parameters
    // In the future, we can add more sophisticated analysis
    (tstep, tstop)
}

/// Analyzes AC simulation parameters and suggests optimal settings
pub const fn analyze_ac_parameters(
    fstart: Numeric,
    fend: Numeric,
    steps: usize,
) -> (Numeric, Numeric, usize) {
    // For now, just return the original parameters
    // In the future, we can add more sophisticated analysis
    (fstart, fend, steps)
}
