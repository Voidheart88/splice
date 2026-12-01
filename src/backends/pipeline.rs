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
//! ```rust
//! // Transform results to output data
//! let output_data = prepare_output(&results)?;
//!
//! // Write using backend
//! backend.output_data(output_data)?;
//! ```

use crate::models::Variable;
use crate::sim::simulation_result::{Sim, SimulationResults};
use crate::spot::Numeric;
use num::Complex;
use serde::Serialize;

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
    
    /// Data points (2D array: [point][variable])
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
    },
}

impl OutputData {
    /// Create new output data
    pub fn new(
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
    pub fn num_points(&self) -> usize {
        self.data.len()
    }
    
    /// Get the number of variables
    pub fn num_variables(&self) -> usize {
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
/// ```rust
/// let results = simulator.run()?;
/// let output_data = prepare_output(&results)?;
///
/// for data in output_data {
///     backend.output_data(data)?;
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
fn prepare_op_output(data: &[(Variable, Numeric)]) -> OutputData {
    let variables: Vec<OutputVariable> = data
        .iter()
        .map(|(var, _)| OutputVariable {
            name: format_variable(var),
            unit: unit_to_string(var.unit()),
        })
        .collect();
    
    let data_point: Vec<Numeric> = data.iter().map(|(_, value)| *value).collect();
    
    OutputData::new(
        "op".to_string(),
        variables,
        vec![data_point],
        None,
    )
}

/// Transform DC sweep analysis results
fn prepare_dc_output(data: &[Vec<(Variable, Numeric)>]) -> OutputData {
    if data.is_empty() {
        return OutputData::new("dc".to_string(), vec![], vec![], None);
    }
    
    // Extract variables from first data point
    let variables: Vec<OutputVariable> = data[0]
        .iter()
        .map(|(var, _)| OutputVariable {
            name: format_variable(var),
            unit: unit_to_string(var.unit()),
        })
        .collect();
    
    // Convert to 2D data array
    let output_data: Vec<Vec<Numeric>> = data
        .iter()
        .map(|point| point.iter().map(|(_, value)| *value).collect())
        .collect();
    
    OutputData::new("dc".to_string(), variables, output_data, None)
}

/// Transform transient analysis results
fn prepare_tran_output(data: &[(Numeric, Vec<(Variable, Numeric)>)]) -> OutputData {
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
fn prepare_ac_output(data: &[(Numeric, Vec<(Variable, Complex<Numeric>)>)]) -> OutputData {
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
        .map(|(_, point)| {
            point
                .iter()
                .map(|(_, complex)| complex.norm())
                .collect()
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_prepare_op_output() {
        // Test operating point output preparation
        let data = vec![
            (Variable::new("V1".into(), crate::models::Unit::Volt, 0), 5.0),
            (Variable::new("V2".into(), crate::models::Unit::Volt, 1), 3.3),
        ];
        
        let output = prepare_op_output(&data);
        
        assert_eq!(output.analysis_type, "op");
        assert_eq!(output.num_variables(), 2);
        assert_eq!(output.num_points(), 1);
    }
    
    #[test]
    fn test_prepare_tran_output() {
        // Test transient output preparation
        let data = vec![
            (0.0, vec![
                (Variable::new("V1".into(), crate::models::Unit::Volt, 0), 0.0),
            ]),
            (1.0, vec![
                (Variable::new("V1".into(), crate::models::Unit::Volt, 0), 1.0),
            ]),
        ];
        
        let output = prepare_tran_output(&data);
        
        assert_eq!(output.analysis_type, "tran");
        assert_eq!(output.num_variables(), 1);
        assert_eq!(output.num_points(), 2);
        
        // Check metadata
        if let Some(Metadata::Tran { time_points }) = output.metadata {
            assert_eq!(time_points.len(), 2);
            assert_eq!(time_points[0], 0.0);
            assert_eq!(time_points[1], 1.0);
        } else {
            panic!("Expected Tran metadata");
        }
    }
    
    #[test]
    fn test_output_data_structure() {
        let output = OutputData::new(
            "test".to_string(),
            vec![OutputVariable {
                name: "V(1)".to_string(),
                unit: "V".to_string(),
            }],
            vec![vec![1.0, 2.0, 3.0]],
            None,
        );
        
        assert_eq!(output.analysis_type, "test");
        assert_eq!(output.num_variables(), 1);
        assert_eq!(output.num_points(), 1);
        assert_eq!(output.data[0].len(), 3);
    }
}
