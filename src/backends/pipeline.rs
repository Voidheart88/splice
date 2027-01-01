//! Backend Pipeline - Output Data Transformation
//!
//! This module defines the output transformation pipeline for backends.
//! It converts simulation results into backend-agnostic output data.
//!
//! # Transformation Pipeline
//!
//! ```text
//! SimulationResults → OutputData → Backend-specific Format → File/Network
//! ```
//!
//! # Example
//!
//! Transform results to output data and write using a backend:
//!
//! ```ignore
//! # use splice::backends::pipeline::prepare_output;
//! # use splice::sim::simulation_result::SimulationResults;
//! let results: SimulationResults = /* ... */;
//! let output_data = prepare_output(&results)?;
//! // backend.output_data(output_data)?;
//! ```

use crate::backends::BackendError;
use crate::models::Unit;
use crate::models::Variable;
use crate::sim::simulation_result::{DcResult, NoiseResult, Sim, SimulationResults, VariableTable};
use crate::spot::Numeric;
use num::Complex;
use serde::Serialize;

// Type aliases for complex AC and transient data types
/// AC analysis data: (frequency, [(variable index, `complex_value`), ...])
type AcDataPoint = (usize, Complex<Numeric>);
type AcDataSlice<'a> = &'a [(Numeric, Vec<AcDataPoint>)];

/// Transient analysis data: (time, [(variable index, value), ...])
type TranDataPoint = (usize, Numeric);
type TranDataSlice<'a> = &'a [(Numeric, Vec<TranDataPoint>)];

/// Backend-agnostic output data structure
///
/// This is the intermediate representation between simulation results
/// and backend-specific output formats (CSV, Plot, Network, etc.).
///
/// # Fields
///
/// - `analysis_type`: Type of analysis (op, dc, tran, ac)
/// - `variables`: List of variables in the output
/// - `data`: Numeric data points
/// - `metadata`: Additional metadata (frequencies, time points, etc.)
#[derive(Debug, Clone, Serialize)]
pub struct OutputData {
    /// Type of analysis: "op", "dc", "tran", or "ac"
    pub analysis_type: String,

    /// Variables being output (with their units)
    pub variables: Vec<OutputVariable>,

    /// Data points (2D array: `[point][variable]`)
    pub data: Vec<Vec<Numeric>>,

    /// Optional metadata (frequencies for AC, time points for TRAN, etc.)
    pub metadata: Option<Metadata>,

    /// Optional step sweep identity (name, value) for `.step` runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<(String, Numeric)>,
}

/// A variable in the output data
///
/// Contains the variable name and unit for labeling.
#[derive(Debug, Clone, Serialize)]
pub struct OutputVariable {
    /// Variable name (e.g., "V(1)", "I(R1)")
    pub name: String,

    /// Unit (e.g., "V", "A", "Ω")
    pub unit: String,
}

/// Metadata for specific analysis types
///
/// Contains analysis-specific information:
/// - AC: Frequency points
/// - TRAN: Time points
/// - DC: Sweep values
#[derive(Debug, Clone, Serialize)]
pub enum Metadata {
    /// AC analysis metadata
    Ac {
        /// Frequency points in Hz
        frequencies: Vec<Numeric>,
    },

    /// Transient analysis metadata
    Tran {
        /// Time points in seconds
        time_points: Vec<Numeric>,
    },

    /// DC sweep metadata
    Dc {
        /// Sweep parameter name
        parameter: String,
        /// Sweep values
        values: Vec<Numeric>,
        /// Second sweep parameter name for nested sweeps
        #[serde(skip_serializing_if = "Option::is_none")]
        second_parameter: Option<String>,
        /// Second sweep values (inner loop) for nested sweeps
        #[serde(skip_serializing_if = "Option::is_none")]
        second_values: Option<Vec<Numeric>>,
    },

    /// Noise analysis metadata
    Noise {
        /// Frequency points in Hz
        frequencies: Vec<Numeric>,
        /// Output node name
        output_node: String,
        /// Output reference node name
        output_ref: String,
        /// Input source name
        src: String,
        /// X-axis column name/label
        x_name: String,
    },
}

impl OutputData {
    /// Create new output data
    pub const fn new(
        analysis_type: String,
        variables: Vec<OutputVariable>,
        data: Vec<Vec<Numeric>>,
        metadata: Option<Metadata>,
    ) -> Self {
        Self {
            analysis_type,
            variables,
            data,
            metadata,
            step: None,
        }
    }

    /// Attach step identity metadata.
    #[must_use]
    pub fn with_step(mut self, step: Option<(String, Numeric)>) -> Self {
        self.step = step;
        self
    }

    /// Get the number of data points
    pub const fn num_points(&self) -> usize {
        self.data.len()
    }

    /// Get the number of variables
    pub const fn num_variables(&self) -> usize {
        self.variables.len()
    }
}

/// Transform simulation results into backend-agnostic output data
///
/// # Transformation
///
/// `SimulationResults → OutputData`
///
/// This function resolves the variable indices of the result IR against the
/// shared [`VariableTable`] and converts them into a format that can be
/// consumed by any backend (CSV, Plot, Network, etc.).
///
/// # Parameters
///
/// - `results`: Simulation results to transform
///
/// # Returns
///
/// Vector of output data (one per simulation command)
///
/// # Errors
///
/// Returns [`BackendError::ValidationError`] if a result references a
/// variable index that is not in the table.
///
/// # Example
///
/// Transform simulation results to output data:
///
/// ```ignore
/// # use splice::backends::pipeline::prepare_output;
/// # use splice::sim::simulation_result::SimulationResults;
/// let results = /* simulator.run()? */;
/// let output_data = prepare_output(&results)?;
///
/// for data in output_data {
///     // backend.output_data(data)?;
/// }
/// ```
pub fn prepare_output(results: &SimulationResults) -> Result<Vec<OutputData>, BackendError> {
    let variables = &results.variables;
    results
        .results
        .iter()
        .enumerate()
        .map(|(idx, sim)| {
            let mut out = match sim {
                Sim::Op(data) => prepare_op_output(data, variables)?,
                Sim::Dc(data) => prepare_dc_output(data, variables)?,
                Sim::Tran(data) => prepare_tran_output(data, variables)?,
                Sim::Ac(data) => prepare_ac_output(data, variables)?,
                Sim::Noise(data) => prepare_noise_output(data)?,
            };
            let step = results
                .step_labels
                .get(idx)
                .and_then(|s| s.as_ref().map(|(name, value)| (name.to_string(), *value)));
            out = out.with_step(step);
            Ok(out)
        })
        .collect()
}

/// Resolve one variable index to its output name and unit.
fn resolve_output_variable(
    variables: &VariableTable,
    idx: usize,
) -> Result<OutputVariable, BackendError> {
    let var = variables.get(idx).ok_or_else(|| {
        BackendError::ValidationError(format!(
            "Unknown variable index {idx} in simulation results"
        ))
    })?;
    Ok(OutputVariable {
        name: format_variable(var),
        unit: unit_to_string(var.unit()),
    })
}

/// Resolve the variable columns of one data point.
fn resolve_output_variables(
    variables: &VariableTable,
    indices: impl Iterator<Item = usize>,
) -> Result<Vec<OutputVariable>, BackendError> {
    indices
        .map(|idx| resolve_output_variable(variables, idx))
        .collect()
}

/// Transform operating point analysis results
pub fn prepare_op_output(
    data: &[(usize, Numeric)],
    variables: &VariableTable,
) -> Result<OutputData, BackendError> {
    let output_variables = resolve_output_variables(variables, data.iter().map(|(idx, _)| *idx))?;
    let data_point: Vec<Numeric> = data.iter().map(|(_, value)| *value).collect();

    Ok(OutputData::new(
        "op".to_string(),
        output_variables,
        vec![data_point],
        None,
    ))
}

/// Transform DC sweep analysis results
fn prepare_dc_output(
    data: &DcResult,
    variables: &VariableTable,
) -> Result<OutputData, BackendError> {
    if data.steps.is_empty() {
        return Ok(OutputData::new("dc".to_string(), vec![], vec![], None));
    }

    // Extract variables from first data point
    let output_variables =
        resolve_output_variables(variables, data.steps[0].iter().map(|(idx, _)| *idx))?;

    // Convert to 2D data array
    let output_data: Vec<Vec<Numeric>> = data
        .steps
        .iter()
        .map(|point| point.iter().map(|(_, value)| *value).collect())
        .collect();

    Ok(OutputData::new(
        "dc".to_string(),
        output_variables,
        output_data,
        Some(Metadata::Dc {
            parameter: data.parameter.to_string(),
            values: data.values.clone(),
            second_parameter: data.second_parameter.as_ref().map(ToString::to_string),
            second_values: data.second_values.clone(),
        }),
    ))
}

/// Transform transient analysis results
pub fn prepare_tran_output(
    data: TranDataSlice,
    variables: &VariableTable,
) -> Result<OutputData, BackendError> {
    if data.is_empty() {
        return Ok(OutputData::new("tran".to_string(), vec![], vec![], None));
    }

    // Extract time points for metadata
    let time_points: Vec<Numeric> = data.iter().map(|(time, _)| *time).collect();

    // Extract variables from first data point
    let output_variables =
        resolve_output_variables(variables, data[0].1.iter().map(|(idx, _)| *idx))?;

    // Convert to 2D data array (time is in metadata, not data)
    let output_data: Vec<Vec<Numeric>> = data
        .iter()
        .map(|(_, point)| point.iter().map(|(_, value)| *value).collect())
        .collect();

    Ok(OutputData::new(
        "tran".to_string(),
        output_variables,
        output_data,
        Some(Metadata::Tran { time_points }),
    ))
}

/// Transform AC analysis results
fn prepare_ac_output(
    data: AcDataSlice,
    variables: &VariableTable,
) -> Result<OutputData, BackendError> {
    if data.is_empty() {
        return Ok(OutputData::new("ac".to_string(), vec![], vec![], None));
    }

    // Extract frequency points for metadata
    let frequencies: Vec<Numeric> = data.iter().map(|(freq, _)| *freq).collect();

    // Extract variables from first data point
    let output_variables =
        resolve_output_variables(variables, data[0].1.iter().map(|(idx, _)| *idx))?;

    // Convert complex values to magnitude (or could be magnitude/phase)
    // For now, we'll output magnitude
    let output_data: Vec<Vec<Numeric>> = data
        .iter()
        .map(|(_, point)| point.iter().map(|(_, complex)| complex.norm()).collect())
        .collect();

    Ok(OutputData::new(
        "ac".to_string(),
        output_variables,
        output_data,
        Some(Metadata::Ac { frequencies }),
    ))
}

/// Transform noise analysis results
fn prepare_noise_output(data: &NoiseResult) -> Result<OutputData, BackendError> {
    if data.points.is_empty() {
        return Ok(OutputData::new("noise".to_string(), vec![], vec![], None));
    }

    let frequencies: Vec<Numeric> = data.points.iter().map(|(f, _, _)| *f).collect();
    let output_variables = vec![
        OutputVariable {
            name: "onoise_spectrum".to_string(),
            unit: "V/rtHz".to_string(),
        },
        OutputVariable {
            name: "inoise_spectrum".to_string(),
            unit: "V/rtHz".to_string(),
        },
    ];
    let output_data: Vec<Vec<Numeric>> = data
        .points
        .iter()
        .map(|(_, onoise, inoise)| vec![*onoise, *inoise])
        .collect();

    let x_name = format!(
        "frequency_hz noise_v({},{}) src={}",
        data.output_node,
        data.output_ref.as_deref().unwrap_or("0"),
        data.src,
    );

    Ok(OutputData::new(
        "noise".to_string(),
        output_variables,
        output_data,
        Some(Metadata::Noise {
            frequencies,
            output_node: data.output_node.to_string(),
            output_ref: data
                .output_ref
                .as_ref()
                .map_or_else(|| "0".to_string(), |s| s.to_string()),
            src: data.src.to_string(),
            x_name,
        }),
    ))
}

/// Format a variable for output
fn format_variable(var: &Variable) -> String {
    format!("{}({})", var.unit(), var.name())
}

/// Convert unit to string representation
fn unit_to_string(unit: Unit) -> String {
    match unit {
        Unit::Volt => "V".to_string(),
        Unit::Ampere => "A".to_string(),
        Unit::Kelvin => "K".to_string(),
        Unit::None => "".to_string(),
    }
}
