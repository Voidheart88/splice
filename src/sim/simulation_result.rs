use std::sync::Arc;

use num::Complex;
use serde::Serialize;

use crate::models::Variable;
use crate::spot::Numeric;

type BodeValue = (Numeric, Vec<(Variable, Complex<Numeric>)>);
type TranPoint = (Numeric, Vec<(Variable, Numeric)>);
type TranWaveform = Vec<TranPoint>;

/// Shared variable table for index-based results.
/// This table is shared across all result points to avoid storing full
/// Variable objects repeatedly in the result IR (B5: Result IR slimming).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct VariableTable {
    /// The variable metadata (name, unit, index)
    pub variables: Vec<Variable>,
}

impl VariableTable {
    /// Create a new variable table from a slice of variables.
    pub fn new(vars: &[Variable]) -> Self {
        Self {
            variables: vars.to_vec(),
        }
    }

    /// Get the variable at the given index.
    pub fn get(&self, idx: usize) -> Option<&Variable> {
        self.variables.get(idx)
    }

    /// Get the number of variables in the table.
    pub fn len(&self) -> usize {
        self.variables.len()
    }

    /// Check if the table is empty.
    pub fn is_empty(&self) -> bool {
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
    /// Operating point results for each sweep value.
    ///
    /// For a nested sweep the points are ordered outer-major: all inner
    /// sweep points of the first outer value come first.
    pub steps: Vec<Vec<(Variable, Numeric)>>,
    /// Name of the second swept parameter, if this is a nested sweep
    pub second_parameter: Option<Arc<str>>,
    /// Values the second parameter was swept over (inner loop)
    pub second_values: Option<Vec<Numeric>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Sim {
    /// Operating Point Analysis Results
    Op(Vec<(Variable, Numeric)>),
    /// DC Analysis Results
    Dc(DcResult),
    /// Transient Analysis Results (current Timestep, Vec with <(Variable,Value)>)
    Tran(TranWaveform),
    /// AC Analysis Results
    Ac(Vec<BodeValue>),
}

#[derive(Serialize)]
struct OpWrapper<'a> {
    r#type: &'static str,
    variables: &'a [(Variable, Numeric)],
}

#[derive(Serialize)]
struct DcWrapper<'a> {
    r#type: &'static str,
    parameter: &'a str,
    values: &'a [Numeric],
    steps: &'a [Vec<(Variable, Numeric)>],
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

type AcSerializedResult<'a> = Vec<(Numeric, Vec<(&'a Variable, (Numeric, Numeric))>)>;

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
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct SimulationResults {
    /// Shared variable table (new for B5 - reduces memory by not duplicating variable info)
    pub variables: VariableTable,
    pub results: Vec<Sim>,
}

impl From<Vec<Sim>> for SimulationResults {
    fn from(results: Vec<Sim>) -> Self {
        Self {
            results,
            variables: VariableTable::default(),
        }
    }
}

impl SimulationResults {
    pub fn op(&self) -> Option<&Vec<(Variable, Numeric)>> {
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
