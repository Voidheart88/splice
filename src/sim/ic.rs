use crate::solver::Solver;
use crate::spot::Numeric;

use super::{Simulator, SimulatorError};

impl<SO: Solver> Simulator<SO> {
    pub(super) fn resolve_initial_condition(
        &self,
        ic: &crate::frontends::InitialCondition,
    ) -> Result<Option<usize>, SimulatorError> {
        use crate::frontends::IcTargetKind;
        let find = |name: &str| {
            self.vars
                .iter()
                .find(|v| v.name().as_ref() == name)
                .map(|v| v.idx())
        };
        let idx = match ic.kind {
            IcTargetKind::Node => find(ic.name.as_ref()),
            IcTargetKind::BranchCurrent => find(&format!("I({})", ic.name)),
            IcTargetKind::Auto => {
                find(ic.name.as_ref()).or_else(|| find(&format!("I({})", ic.name)))
            }
        };
        if let Some(i) = idx {
            return Ok(Some(i));
        }
        // Inductor current ICs are applied to store state (no solver var).
        if self.store.has_inductor_named(ic.name.as_ref()) {
            return Ok(None);
        }
        Err(SimulatorError::CircuitError {
            phase: "simulation",
            message: format!("unknown ic node/target '{}'", ic.name),
        })
    }

    pub(super) fn validate_initial_conditions(&self) -> Result<(), SimulatorError> {
        self.initial_conditions
            .iter()
            .try_for_each(|ic| self.resolve_initial_condition(ic).map(|_| ()))
    }

    pub(super) fn apply_initial_conditions_to_store(&mut self) {
        self.initial_conditions.iter().for_each(|ic| {
            let _ = self
                .store
                .set_inductor_initial_current(ic.name.as_ref(), ic.value);
        });
    }

    pub(super) fn apply_initial_conditions_to_solution(&self, x: &mut [Numeric]) {
        self.initial_conditions.iter().for_each(|ic| {
            if let Ok(Some(idx)) = self.resolve_initial_condition(ic)
                && let Some(slot) = x.get_mut(idx)
            {
                *slot = ic.value;
            }
        });
    }

    pub(super) const fn use_uic(&self, uic: bool) -> bool {
        uic || !self.initial_conditions.is_empty()
    }
}
