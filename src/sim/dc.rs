//! DC sweep analysis.
//!
//! Applies one or two nested source sweeps and solves the operating point
//! for every grid point, warm-starting each point from the previous
//! solution.

use std::sync::Arc;

use crate::Simulator;
use crate::models::Element;
use crate::sim::SimulatorError;
use crate::sim::get_vsource_value;
use crate::sim::is_vsource_with_name;
use crate::sim::simulation_result::{DcResult, Sim};
use crate::solver::Solver;
use crate::spot::*;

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

/// Applies one sweep point to the circuit's voltage sources.
const fn apply_sweep_point(
    elements: &mut [Element],
    first_idx: usize,
    second_idx: Option<usize>,
    values: (Numeric, Option<Numeric>),
) {
    set_vsource_voltage(&mut elements[first_idx], values.0);
    if let (Some(idx2), Some(inner)) = (second_idx, values.1) {
        set_vsource_voltage(&mut elements[idx2], inner);
    }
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
    /// Sets the sweep sources and solves the operating point for every grid
    /// point. `points` is outer-major and the source voltages are restored by
    /// the caller afterwards.
    fn sweep_dc_points(
        &mut self,
        first_idx: usize,
        second_idx: Option<usize>,
        points: &[(Numeric, Option<Numeric>)],
    ) -> Result<Vec<Vec<(usize, Numeric)>>, SimulatorError> {
        let mut warm: Option<Vec<Numeric>> = None;
        points
            .iter()
            .map(|&(value1, value2)| {
                apply_sweep_point(&mut self.elements, first_idx, second_idx, (value1, value2));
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
        let voltage_0 = self
            .elements
            .get_mut(first_idx)
            .and_then(get_vsource_value)
            .expect("Element should be a VSource");

        let second_idx = optional
            .as_ref()
            .map(|(name, ..)| find_vsource_index(&self.elements, name))
            .transpose()?;
        let second_voltage_0 = second_idx
            .and_then(|idx| self.elements.get_mut(idx))
            .and_then(get_vsource_value);

        let outer_values = sweep_values(*vstart, *vstop, *vstep);
        let inner_values = optional
            .as_ref()
            .map(|(_, start, stop, step)| sweep_values(*start, *stop, *step));
        let points = sweep_pairs(&outer_values, inner_values.as_deref());

        // Perform DC sweep: set voltages and solve operating point for each pair
        let dc_results = self.sweep_dc_points(first_idx, second_idx, &points)?;

        // Reset source voltages after sweep
        set_vsource_voltage(&mut self.elements[first_idx], voltage_0);
        if let (Some(idx2), Some(value2)) = (second_idx, second_voltage_0) {
            set_vsource_voltage(&mut self.elements[idx2], value2);
        }

        Ok(Sim::Dc(DcResult {
            parameter: srcnam.clone(),
            values: outer_values,
            steps: dc_results,
            second_parameter: optional.as_ref().map(|(name, ..)| name.clone()),
            second_values: inner_values,
        }))
    }
}
