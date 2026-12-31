//! Simulation result types.
//!
//! [`Sim`] is one analysis result stored by variable index; the
//! [`VariableTable`] resolves those indices to their metadata, and
//! [`SimulationResults`] collects the results of every command for the
//! backends.

use std::sync::Arc;

use num::Complex;
use serde::Serialize;

use crate::models::Variable;
use crate::spot::Numeric;

type BodeValue = (Numeric, Vec<(usize, Complex<Numeric>)>);
type TranPoint = (Numeric, Vec<(usize, Numeric)>);
type TranWaveform = Vec<TranPoint>;

/// Shared variable table for index-based results.
///
/// The result IR stores only variable indices; this table resolves them to
/// full [`Variable`] metadata (name, unit, index). Entries are ordered by
/// index, i.e. `variables[i].idx() == i`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct VariableTable {
    /// The variable metadata (name, unit, index)
    pub variables: Vec<Variable>,
}

impl VariableTable {
    /// Create a new variable table from a slice of variables.
    ///
    /// # Panics
    ///
    /// Debug builds assert that every variable's index matches its position.
    pub fn new(vars: &[Variable]) -> Self {
        debug_assert!(
            vars.iter().enumerate().all(|(idx, var)| var.idx() == idx),
            "variable table positions must match variable indices"
        );
        Self {
            variables: vars.to_vec(),
        }
    }

    /// Get the variable at the given index.
    pub fn get(&self, idx: usize) -> Option<&Variable> {
        self.variables.get(idx)
    }

    /// Resolve index-keyed values against this table.
    ///
    /// Values whose index is not in the table are dropped.
    pub fn resolve<T: Copy>(&self, values: &[(usize, T)]) -> Vec<(Variable, T)> {
        values
            .iter()
            .filter_map(|&(idx, value)| Some((self.get(idx)?.clone(), value)))
            .collect()
    }

    /// Get the number of variables in the table.
    pub const fn len(&self) -> usize {
        self.variables.len()
    }

    /// Check if the table is empty.
    pub const fn is_empty(&self) -> bool {
        self.variables.is_empty()
    }
}

/// DC sweep analysis results
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DcResult {
    /// Name of the swept parameter (e.g. the voltage source name)
    pub parameter: Arc<str>,
    /// Values the parameter was swept over
    pub values: Vec<Numeric>,
    /// Operating point results for each sweep value, keyed by variable index.
    ///
    /// For a nested sweep the points are ordered outer-major: all inner
    /// sweep points of the first outer value come first.
    pub steps: Vec<Vec<(usize, Numeric)>>,
    /// Name of the second swept parameter, if this is a nested sweep
    pub second_parameter: Option<Arc<str>>,
    /// Values the second parameter was swept over (inner loop)
    pub second_values: Option<Vec<Numeric>>,
}

/// Noise analysis results (ngspice-style spectra).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NoiseResult {
    /// Output node name (positive terminal).
    pub output_node: Arc<str>,
    /// Optional output reference node (None means ground).
    pub output_ref: Option<Arc<str>>,
    /// Input referred source name.
    pub src: Arc<str>,
    /// Per-frequency points: (frequency_hz, onoise_spectrum, inoise_spectrum).
    pub points: Vec<(Numeric, Numeric, Numeric)>,
}

/// Result IR: variable indices instead of full [`Variable`] objects.
///
/// Indices resolve through [`SimulationResults::variables`].
#[derive(Debug, Clone, PartialEq)]
pub enum Sim {
    /// Operating Point Analysis Results
    Op(Vec<(usize, Numeric)>),
    /// DC Analysis Results
    Dc(DcResult),
    /// Transient Analysis Results (current Timestep, Vec with <(Variable,Value)>)
    Tran(TranWaveform),
    /// AC Analysis Results
    Ac(Vec<BodeValue>),
    /// Noise Analysis Results
    Noise(NoiseResult),
}

#[derive(Serialize)]
struct OpWrapper<'a> {
    r#type: &'static str,
    variables: &'a [(usize, Numeric)],
}

#[derive(Serialize)]
struct DcWrapper<'a> {
    r#type: &'static str,
    parameter: &'a str,
    values: &'a [Numeric],
    steps: &'a [Vec<(usize, Numeric)>],
    #[serde(skip_serializing_if = "Option::is_none")]
    second_parameter: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    second_values: Option<&'a [Numeric]>,
}

#[derive(Serialize)]
struct TranWrapper<'a> {
    r#type: &'static str,
    points: &'a [TranPoint],
}

type AcSerializedResult<'a> = Vec<(Numeric, Vec<(&'a usize, (Numeric, Numeric))>)>;

/// Build the AC serialization wrapper for a set of bode values.
fn ac_wrapper<'a>(bode_values: &'a [BodeValue]) -> AcWrapper<'a> {
    AcWrapper {
        r#type: "ac",
        bode_values: convert_bode_values(bode_values),
    }
}

/// Convert complex AC bode values into real/imaginary pairs.
fn convert_bode_values<'a>(bode_values: &'a [BodeValue]) -> AcSerializedResult<'a> {
    bode_values
        .iter()
        .map(|(freq, vars)| {
            let converted_vars = vars.iter().map(|(var, c)| (var, (c.re, c.im))).collect();
            (*freq, converted_vars)
        })
        .collect()
}

#[derive(Serialize)]
struct AcWrapper<'a> {
    r#type: &'static str,
    bode_values: AcSerializedResult<'a>,
}

#[derive(Serialize)]
struct NoiseWrapper<'a> {
    r#type: &'static str,
    output_node: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    output_ref: Option<&'a str>,
    src: &'a str,
    points: &'a [(Numeric, Numeric, Numeric)],
}

impl Serialize for Sim {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Op(vars) => OpWrapper {
                r#type: "op",
                variables: vars,
            }
            .serialize(serializer),
            Self::Dc(dc) => DcWrapper {
                r#type: "dc",
                parameter: &dc.parameter,
                values: &dc.values,
                steps: &dc.steps,
                second_parameter: dc.second_parameter.as_deref(),
                second_values: dc.second_values.as_deref(),
            }
            .serialize(serializer),
            Self::Tran(points) => TranWrapper {
                r#type: "tran",
                points,
            }
            .serialize(serializer),
            Self::Ac(bode_values) => {
                let wrapper = ac_wrapper(bode_values);
                wrapper.serialize(serializer)
            }
            Self::Noise(noise) => NoiseWrapper {
                r#type: "noise",
                output_node: &noise.output_node,
                output_ref: noise.output_ref.as_deref(),
                src: &noise.src,
                points: &noise.points,
            }
            .serialize(serializer),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct SimulationResults {
    /// Shared variable table (new for B5 - reduces memory by not duplicating variable info)
    pub variables: VariableTable,
    pub results: Vec<Sim>,
    /// Optional per-result step identity (target name, value) for `.step`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub step_labels: Vec<Option<(String, Numeric)>>,
}

impl From<Vec<Sim>> for SimulationResults {
    fn from(results: Vec<Sim>) -> Self {
        let step_labels = vec![None; results.len()];
        Self {
            results,
            variables: VariableTable::default(),
            step_labels,
        }
    }
}

impl SimulationResults {
    pub fn op(&self) -> Option<&Vec<(usize, Numeric)>> {
        self.results.iter().find_map(|r| match r {
            Sim::Op(v) => Some(v),
            _ => None,
        })
    }

    pub fn tran(&self) -> Option<&TranWaveform> {
        self.results.iter().find_map(|r| match r {
            Sim::Tran(v) => Some(v),
            _ => None,
        })
    }

    pub fn ac(&self) -> Option<&Vec<BodeValue>> {
        self.results.iter().find_map(|r| match r {
            Sim::Ac(v) => Some(v),
            _ => None,
        })
    }

    pub fn dc(&self) -> Option<&DcResult> {
        self.results.iter().find_map(|r| match r {
            Sim::Dc(v) => Some(v),
            _ => None,
        })
    }
}
