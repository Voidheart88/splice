//! DC sweep analysis.
//!
//! Applies one or two nested source sweeps and solves the operating point
//! for every grid point, warm-starting each point from the previous
//! solution.
//!
//! The swept source value lives in the device store - both the stamp path
//! and the initial guess read it. Every write (each grid point and the
//! post-sweep restore) goes there.

use std::sync::Arc;

use crate::Simulator;
use crate::sim::SimulatorError;
use crate::sim::simulation_result::{DcResult, Sim};
use crate::solver::Solver;
use crate::spot::*;

/// The swept voltage sources: the store family index of each.
struct SweepSources {
    first_family: usize,
    second_family: Option<usize>,
}

fn missing_dc_source(name: &str) -> SimulatorError {
    SimulatorError::VoltageSourceNotFound {
        phase: "dc sweep",
        name: name.to_string(),
    }
}
fn sweep_point_context(value1: Numeric, value2: Option<Numeric>) -> String {
    value2.map_or_else(
        || format!("dc sweep point: source={value1}"),
        |v2| format!("dc sweep point: source1={value1}, source2={v2}"),
    )
}
/// Generates the values of one sweep: `start, start+step, ... <= stop`.
fn sweep_values(start: Numeric, stop: Numeric, step: Numeric) -> Vec<Numeric> {
    let steps = ((stop - start) / step).floor() as usize;
    (0..=steps)
        .map(|i| (i as Numeric).mul_add(step, start))
        .collect()
}

/// Builds the sweep grid as `(outer, inner)` pairs in outer-major order.
///
/// The first source is the outer loop, the optional second source the inner
/// loop, matching SPICE's `.dc V1 ... V2 ...` semantics. The inner
/// iteration inside `flat_map` is the Cartesian product - it has no
/// allocation-free single-iterator equivalent.
fn sweep_pairs(outer: &[Numeric], inner: Option<&[Numeric]>) -> Vec<(Numeric, Option<Numeric>)> {
    inner.map_or_else(
        || outer.iter().map(|&o| (o, None)).collect(),
        |values| {
            outer
                .iter()
                .flat_map(|&o| values.iter().map(move |&i| (o, Some(i))))
                .collect()
        },
    )
}

pub(super) trait DcSimulation<SO: Solver> {
    fn run_dc(
        &mut self,
        srcnam: &Arc<str>,
        vstart: &Numeric,
        vstop: &Numeric,
        vstep: &Numeric,
        optional: &Option<(Arc<str>, Numeric, Numeric, Numeric)>,
    ) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> Simulator<SO> {
    /// Applies one sweep point to the circuit's voltage sources (the store
    /// write the stamp path and the initial guess read).
    fn apply_sweep_point(&mut self, sources: &SweepSources, values: (Numeric, Option<Numeric>)) {
        self.store
            .vsources
            .set_value(sources.first_family, values.0);
        if let (Some(family), Some(inner)) = (sources.second_family, values.1) {
            self.store.vsources.set_value(family, inner);
        }
    }

    /// Sets the sweep sources and solves the operating point for every grid
    /// point. `points` is outer-major and the source voltages are restored by
    /// the caller afterwards.
    fn sweep_dc_points(
        &mut self,
        sources: &SweepSources,
        points: &[(Numeric, Option<Numeric>)],
    ) -> Result<Vec<Vec<(usize, Numeric)>>, SimulatorError> {
        let mut warm: Option<Vec<Numeric>> = None;
        points
            .iter()
            .map(|&(value1, value2)| {
                self.apply_sweep_point(sources, (value1, value2));
                let solved = self.find_op_with_guess(warm.take());
                let ctx = sweep_point_context(value1, value2);
                let solution = solved.map_err(|e| e.with_phase("dc sweep").with_context(ctx))?;
                warm = Some(solution.iter().map(|&(_, value)| value).collect());
                Ok(solution)
            })
            .collect()
    }
}

impl<SO: Solver> DcSimulation<SO> for Simulator<SO> {
    fn run_dc(
        &mut self,
        srcnam: &Arc<str>,
        vstart: &Numeric,
        vstop: &Numeric,
        vstep: &Numeric,
        optional: &Option<(Arc<str>, Numeric, Numeric, Numeric)>,
    ) -> Result<Sim, SimulatorError> {
        let first_family = self.store.vsources.index_of_name(srcnam).ok_or_else(|| {
            SimulatorError::VoltageSourceNotFound {
                phase: "dc sweep",
                name: srcnam.to_string(),
            }
        })?;
        // The restore reads come from the store - the sweep-written copy the
        // stamp path and the initial guess read.
        let voltage_0 = self.store.vsources.value(first_family);

        let second_family = optional
            .as_ref()
            .map(|(name, ..)| -> Result<usize, SimulatorError> {
                let vsrc = &self.store.vsources;
                let idx = vsrc.index_of_name(name);
                let err = missing_dc_source(name.as_ref());
                idx.ok_or(err)
            })
            .transpose()?;
        let sources = SweepSources {
            first_family,
            second_family,
        };
        let second_voltage_0 = sources
            .second_family
            .map(|family| self.store.vsources.value(family));

        let outer_values = sweep_values(*vstart, *vstop, *vstep);
        let inner_values = optional
            .as_ref()
            .map(|(_, start, stop, step)| sweep_values(*start, *stop, *step));
        let points = sweep_pairs(&outer_values, inner_values.as_deref());

        // Perform DC sweep: set voltages and solve operating point for each pair
        let dc_results = self.sweep_dc_points(&sources, &points)?;

        // Reset source voltages after sweep - the same store write path.
        self.apply_sweep_point(&sources, (voltage_0, second_voltage_0));

        Ok(Sim::Dc(DcResult {
            parameter: srcnam.clone(),
            values: outer_values,
            steps: dc_results,
            second_parameter: optional.as_ref().map(|(name, ..)| name.clone()),
            second_values: inner_values,
        }))
    }
}
