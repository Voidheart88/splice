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

use crate::models::Variable;
use crate::sim::simulation_result::{DcResult, Sim, SimulationResults};
use crate::spot::Numeric;
use num::Complex;
use serde::Serialize;

// Type aliases for complex AC and transient data types
/// AC analysis data: (frequency, [(variable, `complex_value`), ...])
type AcDataPoint = (Variable, Complex<Numeric>);
type AcDataSlice<'a> = &'a [(Numeric, Vec<AcDataPoint>)];

/// Transient analysis data: (time, [(variable, value), ...])
type TranDataPoint = (Variable, Numeric);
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
        }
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
/// This function converts the simulation results into a format that can be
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
/// # Example
///
/// Transform simulation results to output data:
///
/// ```ignore
/// # use splice::backends::pipeline::prepare_output;
/// # use splice::sim::simulation_result::SimulationResults;
/// let results = /* simulator.run()? */;
/// let output_data = prepare_output(&results);
///
/// for data in output_data {
///     // backend.output_data(data)?;
/// }
/// ```
pub fn prepare_output(results: &SimulationResults) -> Vec<OutputData> {
    results
        .results
        .iter()
        .map(|sim| match sim {
            Sim::Op(data) => prepare_op_output(data),
            Sim::Dc(data) => prepare_dc_output(data),
            Sim::Tran(data) => prepare_tran_output(data),
            Sim::Ac(data) => prepare_ac_output(data),
        })
        .collect()
}

/// Transform operating point analysis results
pub fn prepare_op_output(data: &[(Variable, Numeric)]) -> OutputData {
    let variables: Vec<OutputVariable> = data
        .iter()
        .map(|(var, _)| OutputVariable {
            name: format_variable(var),
            unit: unit_to_string(var.unit()),
        })
        .collect();

    let data_point: Vec<Numeric> = data.iter().map(|(_, value)| *value).collect();

    OutputData::new("op".to_string(), variables, vec![data_point], None)
}

/// Transform DC sweep analysis results
fn prepare_dc_output(data: &DcResult) -> OutputData {
    if data.steps.is_empty() {
        return OutputData::new("dc".to_string(), vec![], vec![], None);
    }

    // Extract variables from first data point
    let variables: Vec<OutputVariable> = data.steps[0]
        .iter()
        .map(|(var, _)| OutputVariable {
            name: format_variable(var),
            unit: unit_to_string(var.unit()),
        })
        .collect();

    // Convert to 2D data array
    let output_data: Vec<Vec<Numeric>> = data
        .steps
        .iter()
        .map(|point| point.iter().map(|(_, value)| *value).collect())
        .collect();

    OutputData::new(
        "dc".to_string(),
        variables,
        output_data,
        Some(Metadata::Dc {
            parameter: data.parameter.to_string(),
            values: data.values.clone(),
            second_parameter: data.second_parameter.as_ref().map(ToString::to_string),
            second_values: data.second_values.clone(),
        }),
    )
}

/// Transform transient analysis results
pub fn prepare_tran_output(data: TranDataSlice) -> OutputData {
    if data.is_empty() {
        return OutputData::new("tran".to_string(), vec![], vec![], None);
    }

    // Extract time points for metadata
    let time_points: Vec<Numeric> = data.iter().map(|(time, _)| *time).collect();

    // Extract variables from first data point
    let variables: Vec<OutputVariable> = data[0]
        .1
        .iter()
        .map(|(var, _)| OutputVariable {
            name: format_variable(var),
            unit: unit_to_string(var.unit()),
        })
        .collect();

    // Convert to 2D data array (time is in metadata, not data)
    let output_data: Vec<Vec<Numeric>> = data
        .iter()
        .map(|(_, point)| point.iter().map(|(_, value)| *value).collect())
        .collect();

    OutputData::new(
        "tran".to_string(),
        variables,
        output_data,
        Some(Metadata::Tran { time_points }),
    )
}

/// Transform AC analysis results
fn prepare_ac_output(data: AcDataSlice) -> OutputData {
    if data.is_empty() {
        return OutputData::new("ac".to_string(), vec![], vec![], None);
    }

    // Extract frequency points for metadata
    let frequencies: Vec<Numeric> = data.iter().map(|(freq, _)| *freq).collect();

    // Extract variables from first data point
    let variables: Vec<OutputVariable> = data[0]
        .1
        .iter()
        .map(|(var, _)| OutputVariable {
            name: format_variable(var),
            unit: unit_to_string(var.unit()),
        })
        .collect();

    // Convert complex values to magnitude (or could be magnitude/phase)
    // For now, we'll output magnitude
    let output_data: Vec<Vec<Numeric>> = data
        .iter()
        .map(|(_, point)| point.iter().map(|(_, complex)| complex.norm()).collect())
        .collect();

    OutputData::new(
        "ac".to_string(),
        variables,
        output_data,
        Some(Metadata::Ac { frequencies }),
    )
}

/// Format a variable for output
fn format_variable(var: &Variable) -> String {
    format!("{}({})", var.unit(), var.name())
}

/// Convert unit to string representation
fn unit_to_string(unit: crate::models::Unit) -> String {
    match unit {
        crate::models::Unit::Volt => "V".to_string(),
        crate::models::Unit::Ampere => "A".to_string(),
        crate::models::Unit::None => "".to_string(),
    }
}
