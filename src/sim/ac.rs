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
        self.find_op()?;

        let freqs = generate_frequencies(*fstart, *fend, *steps, ac_option);

        info!("Run analysis");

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
