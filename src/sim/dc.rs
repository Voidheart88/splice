//! DC sweep analysis.
//!
//! Applies one or two nested source sweeps and solves the operating point
//! for every grid point, warm-starting each point from the previous
//! solution.
//!
//! The swept source value lives twice during the adapter era: in the
//! element bundle (the initial guess and the sweep setup read it) and in
//! the device store (the stamp path reads it). Every write - each grid
//! point and the post-sweep restore - goes to both.

use std::sync::Arc;

use crate::Simulator;
use crate::models::Element;
use crate::sim::SimulatorError;
use crate::sim::is_vsource_with_name;
use crate::sim::simulation_result::{DcResult, Sim};
use crate::solver::Solver;
use crate::spot::*;

/// The swept voltage sources: the element index (the bundle write) and the
/// store family index (the stamp-path read) of each.
struct SweepSources {
    first_idx: usize,
    first_family: usize,
    second_idx: Option<usize>,
    second_family: Option<usize>,
}

/// Helper function to set voltage source voltage
/// Extracted to reduce nesting depth in DC sweep
const fn set_vsource_voltage(element: &mut Element, voltage: Numeric) {
    if let Element::VSource(source) = element {
        source.set_voltage(voltage);
    }
}

/// Generates the values of one sweep: `start, start+step, ... <= stop`.
fn sweep_values(start: Numeric, stop: Numeric, step: Numeric) -> Vec<Numeric> {
    let steps = ((stop - start) / step).floor() as usize;
    (0..=steps)
        .map(|i| (i as Numeric).mul_add(step, start))
        .collect()
}

/// Finds the element index of a voltage source by name.
fn find_vsource_index(elements: &[Element], srcnam: &Arc<str>) -> Result<usize, SimulatorError> {
    elements
        .iter()
        .position(|element| is_vsource_with_name(element, srcnam))
        .ok_or_else(|| SimulatorError::VoltageSourceNotFound(srcnam.to_string()))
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
    /// Applies one sweep point to the circuit's voltage sources: the
    /// bundle and the store both carry the swept value (the dual write).
    fn apply_sweep_point(&mut self, sources: &SweepSources, values: (Numeric, Option<Numeric>)) {
        set_vsource_voltage(&mut self.elements[sources.first_idx], values.0);
        self.store
            .vsources
            .set_value(sources.first_family, values.0);
        if let (Some(idx), Some(family), Some(inner)) =
            (sources.second_idx, sources.second_family, values.1)
        {
            set_vsource_voltage(&mut self.elements[idx], inner);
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
                let solution = self.find_op_with_guess(warm.take())?;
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
        let first_idx = find_vsource_index(&self.elements, srcnam)?;
        let first_family = self.store.vsources.index_of_name(srcnam);
        let first_family = first_family.expect("the swept source is in the store");
        // The restore reads come from the store - the sweep-written copy the
        // stamp path and the initial guess read (the bundle keeps a synced
        // copy for the dual write until the element vector is deleted).
        let voltage_0 = self.store.vsources.value(first_family);

        let second = optional
            .as_ref()
            .map(|(name, ..)| -> Result<(usize, usize), SimulatorError> {
                let idx = find_vsource_index(&self.elements, name)?;
                let family = self.store.vsources.index_of_name(name);
                let family = family.expect("the swept source is in the store");
                Ok((idx, family))
            })
            .transpose()?;
        let sources = SweepSources {
            first_idx,
            first_family,
            second_idx: second.map(|(idx, _)| idx),
            second_family: second.map(|(_, family)| family),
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

        // Reset source voltages after sweep - the same dual-write path.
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
