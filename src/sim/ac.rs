use crate::Simulator;
use crate::sim::SimulatorError;
use crate::sim::commands::ACMode;
use crate::sim::simulation_result::Sim;
use crate::solver::Solver;
use crate::spot::*;
use log::info;

pub(super) trait AcSimulation<SO: Solver> {
    fn run_ac(
        &mut self,
        fstart: &Numeric,
        fend: &Numeric,
        steps: &usize,
        ac_option: &ACMode,
    ) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> AcSimulation<SO> for Simulator<SO> {
    fn run_ac(
        &mut self,
        fstart: &Numeric,
        fend: &Numeric,
        steps: &usize,
        ac_option: &ACMode,
    ) -> Result<Sim, SimulatorError> {
        info!("Run ac analysis");
        info!("Find operating point");

        // Run DC operating point analysis first
        let op_result = self.find_op()?;

        // Extract operating point voltages
        let op_voltages = extract_op_voltages_from_op_result(&op_result)?;

        // Extract small-signal parameters from nonlinear devices
        let params = extract_small_signal_parameters(self, &op_voltages)?;

        // Linearize the circuit by replacing nonlinear devices with small-signal models
        linearize_circuit_for_ac(self, &params)?;

        let freqs = generate_frequencies(*fstart, *fend, *steps, ac_option);

        info!("Run AC analysis on linearized circuit");

        let ac_results = freqs
            .into_iter()
            .map(|freq| {
                self.build_ac_a_mat(freq);
                self.build_ac_b_vec(freq);

                let x_new = self.solver.solve_cplx().cloned()?;
                let x_new = self.add_complex_var_name(x_new);
                Ok((freq, x_new))
            })
            .collect::<Result<Vec<_>, SimulatorError>>()?;

        Ok(Sim::Ac(ac_results))
    }
}

/// Extract operating point voltages from OP result
fn extract_op_voltages_from_op_result(
    op_data: &[(crate::models::Variable, Numeric)],
) -> Result<std::collections::HashMap<std::sync::Arc<str>, Numeric>, SimulatorError> {
    let mut voltages = std::collections::HashMap::new();

    for (var, value) in op_data {
        if var.unit() == crate::models::Unit::Volt {
            voltages.insert(var.name(), *value);
        }
    }
    Ok(voltages)
}

/// Get voltage for a node, treating None as ground (0V)
fn get_node_voltage(
    op_voltages: &std::collections::HashMap<std::sync::Arc<str>, Numeric>,
    node: Option<std::sync::Arc<str>>,
) -> Numeric {
    node.and_then(|n| op_voltages.get(&n).copied())
        .unwrap_or(0.0)
}

/// Extract small-signal conductance from diode at operating point
fn extract_diode_params(diode: &crate::models::DiodeBundle, v_d: Numeric) -> Numeric {
    let options = diode.options();
    let i_d = options.is * (Numeric::exp(v_d / (options.n * UT)) - 1.0);
    diode.small_signal_conductance(v_d, i_d)
}

/// Extract BJT small-signal parameters at operating point
fn extract_bjt_params(
    bjt: &crate::models::Bjt0Bundle,
    v_be: Numeric,
    v_ce: Numeric,
) -> crate::models::bjt::BJTACParams {
    let options = bjt.options();
    let vt = options.n * UT;
    let i_be = options.is * (Numeric::exp((v_be / vt).min(40.0)) - 1.0);
    let i_c = options.beta * i_be;
    let i_b = i_be / options.beta;
    bjt.small_signal_params(v_be, v_ce, i_c, i_b)
}

/// Extract MOSFET small-signal parameters at operating point
fn extract_mosfet_params(
    mos: &crate::models::Mos0Bundle,
    v_gs: Numeric,
    v_ds: Numeric,
    v_bs: Numeric,
) -> crate::models::mosfet::MOSFETACParams {
    let options = mos.options();
    let v_overdrive = v_gs - options.vt0;
    let i_d = if v_overdrive > 0.0 {
        options.kp * v_overdrive * v_overdrive
    } else {
        0.0
    };
    mos.small_signal_params(v_gs, v_ds, v_bs, i_d)
}

/// Extract small-signal parameters from all nonlinear devices at their operating point
fn extract_small_signal_parameters<SO: Solver>(
    simulation: &Simulator<SO>,
    op_voltages: &std::collections::HashMap<std::sync::Arc<str>, Numeric>,
) -> Result<crate::sim::SmallSignalParams, SimulatorError> {
    let mut params = crate::sim::SmallSignalParams::new();

    for element in &simulation.elements {
        match element {
            crate::models::Element::Diode(diode) => {
                // Handle ground nodes (None) as 0V
                let anode_name = diode.anode().map(|v| v.name());
                let cathode_name = diode.cathode().map(|v| v.name());

                // Skip if both terminals are ground (unlikely but possible)
                if anode_name.is_none() && cathode_name.is_none() {
                    continue;
                }

                let v_anode = get_node_voltage(op_voltages, anode_name.clone());
                let v_cathode = get_node_voltage(op_voltages, cathode_name.clone());
                let v_d = v_anode - v_cathode;

                let g_d = extract_diode_params(diode, v_d);
                params.diode_g.insert(diode.name().to_string(), g_d);
            }

            crate::models::Element::Bjt0(bjt) => {
                // Handle ground nodes (None) as 0V
                let base_name = bjt.base().map(|v| v.name());
                let collector_name = bjt.collector().map(|v| v.name());
                let emitter_name = bjt.emitter().map(|v| v.name());

                // Skip if all terminals are ground
                if base_name.is_none() && collector_name.is_none() && emitter_name.is_none() {
                    continue;
                }

                let v_base = get_node_voltage(op_voltages, base_name.clone());
                let v_collector = get_node_voltage(op_voltages, collector_name.clone());
                let v_emitter = get_node_voltage(op_voltages, emitter_name.clone());

                let v_be = v_base - v_emitter;
                let v_ce = v_collector - v_emitter;
                let ac_params = extract_bjt_params(bjt, v_be, v_ce);
                params.bjt_params.insert(bjt.name().to_string(), ac_params);
            }

            crate::models::Element::Bjt1(_) => {
                return Err(SimulatorError::CircuitError(
                    "BJT1 devices not supported in AC analysis".to_string(),
                ));
            }

            crate::models::Element::Mos0(mos) => {
                // Handle ground nodes (None) as 0V
                let gate_name = mos.gate().map(|v| v.name());
                let drain_name = mos.drain().map(|v| v.name());
                let source_name = mos.source().map(|v| v.name());

                // Skip if all terminals are ground
                if gate_name.is_none() && drain_name.is_none() && source_name.is_none() {
                    continue;
                }

                let v_gate = get_node_voltage(op_voltages, gate_name.clone());
                let v_drain = get_node_voltage(op_voltages, drain_name.clone());
                let v_source = get_node_voltage(op_voltages, source_name.clone());

                let v_gs = v_gate - v_source;
                let v_ds = v_drain - v_source;
                let v_bs = 0.0; // Assume body connected to source
                let ac_params = extract_mosfet_params(mos, v_gs, v_ds, v_bs);
                params.mos_params.insert(mos.name().to_string(), ac_params);
            }

            _ => {} // Linear devices don't need linearization
        }
    }

    Ok(params)
}

/// Linearize circuit for AC analysis
fn linearize_circuit_for_ac<SO: Solver>(
    simulation: &mut Simulator<SO>,
    params: &crate::sim::SmallSignalParams,
) -> Result<(), SimulatorError> {
    for element in simulation.elements.iter_mut() {
        match element {
            crate::models::Element::Diode(diode) => {
                if let Some(&g) = params.diode_g.get(&diode.name().to_string()) {
                    diode.set_ac_mode(g);
                }
            }

            crate::models::Element::Bjt0(bjt) => {
                if let Some(ac_params) = params.bjt_params.get(&bjt.name().to_string()) {
                    bjt.set_ac_mode(ac_params.clone());
                }
            }

            crate::models::Element::Bjt1(_bjt) => {
                // Bjt1 doesn't have set_ac_mode yet, skip for now
            }

            crate::models::Element::Mos0(mos) => {
                if let Some(ac_params) = params.mos_params.get(&mos.name().to_string()) {
                    mos.set_ac_mode(ac_params.clone());
                }
            }

            _ => {} // Linear devices unchanged
        }
    }
    Ok(())
}

fn generate_frequencies(
    fstart: Numeric,
    fend: Numeric,
    steps: usize,
    ac_option: &ACMode,
) -> Vec<Numeric> {
    match ac_option {
        ACMode::Lin => {
            let step_size = (fend - fstart) / (steps as Numeric);
            (0..=steps)
                .map(|i| (i as Numeric).mul_add(step_size, fstart))
                .collect()
        }
        ACMode::Dec => {
            let log_fstart = fstart.log10();
            let log_fend = fend.log10();
            let step_size = (log_fend - log_fstart) / (steps as Numeric);
            (0..=steps)
                .map(|i| NUMERIC_TEN.powf((i as Numeric).mul_add(step_size, log_fstart)))
                .collect()
        }
        ACMode::Oct => {
            let oct_fstart = fstart.log2();
            let oct_fend = fend.log2();
            let step_size = (oct_fend - oct_fstart) / (steps as Numeric);
            (0..=steps)
                .map(|i| (i as Numeric).mul_add(step_size, oct_fstart).exp2())
                .collect()
        }
    }
}
