//! Stateful simulation session behind the MCP tools.
//!
//! The server keeps exactly one circuit: loading a new netlist clears the
//! previous circuit and its results. A run stores one [`OutputData`] per
//! analysis command, addressed by index; columns are sliced one at a time.

use crate::backends::CsvBackend;
use crate::backends::PlotBackend;
use crate::backends::pipeline::{Metadata, OutputData, prepare_output};
use crate::frontends::Simulation;
use crate::frontends::ngspice::NgspiceFrontend;
use crate::frontends::spice::SpiceFrontend;
use crate::prelude::SimulationResults;
use crate::sim::commands::SimulationCommand;
use crate::sim::options::SimulationOption;
use crate::solver::Solvers;
use clap::ValueEnum;
use serde_json::{Value, json};

/// One loaded circuit and, after a run, its results.
pub struct McpSession {
    circuit: Option<LoadedCircuit>,
}

/// The single loaded circuit of a session.
struct LoadedCircuit {
    netlist: String,
    solver: Solvers,
    nodes: Vec<String>,
    elements: usize,
    commands: Vec<String>,
    results: Option<Vec<OutputData>>,
    error: Option<String>,
}

impl McpSession {
    /// A session without a circuit.
    pub const fn new() -> Self {
        Self { circuit: None }
    }

    /// Load an inline netlist, replacing any previous circuit and results.
    ///
    /// # Errors
    ///
    /// Returns the frontend error text when the netlist does not parse.
    pub fn load(&mut self, netlist: &str) -> Result<String, String> {
        self.circuit = None;
        let simulation = parse_netlist(netlist)?;
        if simulation.elements.is_empty() {
            return Err("the netlist contains no elements".to_string());
        }
        let circuit = LoadedCircuit::from_simulation(netlist, &simulation);
        let summary = format!(
            "Loaded circuit: {} elements, {} nodes, analyses: [{}]",
            circuit.elements,
            circuit.nodes.len(),
            circuit.commands.join(", ")
        );
        self.circuit = Some(circuit);
        Ok(summary)
    }

    /// Run every analysis of the loaded netlist and store the results.
    ///
    /// # Errors
    ///
    /// Returns the simulator error text when the circuit fails to converge;
    /// the failure is also kept for [`Self::state`].
    pub fn run(&mut self, solver: Option<Solvers>) -> Result<String, String> {
        let circuit = self
            .circuit
            .as_mut()
            .ok_or_else(|| "no circuit loaded - call load_circuit first".to_string())?;
        let solver = solver.unwrap_or(circuit.solver);
        circuit.solver = solver;
        circuit.results = None;
        circuit.error = None;
        let outcome = run_simulation(&circuit.netlist, solver);
        match outcome {
            Ok(outputs) => {
                let summary = run_summary(&outputs);
                circuit.results = Some(outputs);
                Ok(summary)
            }
            Err(error) => {
                circuit.error = Some(error.clone());
                Err(error)
            }
        }
    }

    /// Slice one result column as CSV rows (`index,value`).
    ///
    /// `column` may be `"*"` for the whole table (all sweep and variable
    /// columns, formatted by the CSV backend).
    ///
    /// # Errors
    ///
    /// Returns an error when no results exist yet, the analysis index is out
    /// of range or the column is unknown.
    pub fn slice(
        &self,
        analysis: usize,
        column: &str,
        offset: usize,
        limit: Option<usize>,
    ) -> Result<String, String> {
        let data = self.output(analysis)?;
        if column == "*" {
            return table_slice(data, offset, limit);
        }
        let values = column_values(data, column)?;
        let rows: String = values
            .iter()
            .enumerate()
            .skip(offset)
            .take(limit.unwrap_or(usize::MAX))
            .map(|(index, value)| format!("{index},{value}\n"))
            .collect();
        Ok(format!("index,{column}\n{rows}"))
    }

    /// Render one analysis result as a PNG plot.
    ///
    /// # Errors
    ///
    /// Returns an error when no results exist yet, the analysis index is out
    /// of range, a requested column is unknown or rendering fails.
    pub fn plot(&self, analysis: usize, columns: Option<&[String]>) -> Result<Vec<u8>, String> {
        let data = self.output(analysis)?;
        let subset = select_columns(data, columns)?;
        PlotBackend::default()
            .render_png(&subset)
            .map_err(|error| error.to_string())
    }

    /// Full state of the session as JSON.
    pub fn state(&self) -> Value {
        let Some(circuit) = &self.circuit else {
            return json!({"loaded": false});
        };
        json!({
            "loaded": true,
            "netlist": circuit.netlist,
            "solver": solver_name(circuit.solver),
            "elements": circuit.elements,
            "nodes": circuit.nodes,
            "commands": circuit.commands,
            "status": status(circuit),
            "error": circuit.error,
            "analyses": circuit.results.as_deref().map(analyses_state),
        })
    }

    /// Stored result of one analysis.
    fn output(&self, analysis: usize) -> Result<&OutputData, String> {
        let circuit = self
            .circuit
            .as_ref()
            .ok_or_else(|| "no circuit loaded - call load_circuit first".to_string())?;
        let results = circuit
            .results
            .as_ref()
            .ok_or_else(|| "no results yet - call run_simulation first".to_string())?;
        results
            .get(analysis)
            .ok_or_else(|| format!("analysis {analysis} out of range (0..{})", results.len()))
    }
}

impl Default for McpSession {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadedCircuit {
    /// Summarize a parsed simulation for the state tool.
    fn from_simulation(netlist: &str, simulation: &Simulation) -> Self {
        Self {
            netlist: netlist.to_string(),
            solver: Solvers::default(),
            nodes: simulation
                .variables
                .iter()
                .filter(|var| var.unit() == crate::models::Unit::Volt)
                .map(|var| var.name().to_string())
                .collect(),
            elements: simulation.elements.len(),
            commands: simulation.commands.iter().map(command_name).collect(),
            results: None,
            error: None,
        }
    }
}

/// Parse an inline netlist: SPICE first, ngspice dialect as fallback.
fn parse_netlist(netlist: &str) -> Result<Simulation, String> {
    match SpiceFrontend::parse_spice_code_at(netlist, "") {
        Ok(simulation) => Ok(simulation),
        Err(spice_error) => {
            let simulation = NgspiceFrontend::parse_ngspice_code_at(netlist, "")
                .map_err(|_| spice_error.to_string())?;
            // The ngspice dialect treats the first line as a title, so junk
            // often parses as an empty deck: report the SPICE error instead.
            if simulation.elements.is_empty() {
                return Err(spice_error.to_string());
            }
            Ok(simulation)
        }
    }
}

/// Run the netlist with the chosen solver and prepare the backend output.
fn run_simulation(netlist: &str, solver: Solvers) -> Result<Vec<OutputData>, String> {
    let mut simulation = parse_netlist(netlist)?;
    simulation.options.push(SimulationOption::Solver(solver));
    let results = SimulationResults::try_from(simulation).map_err(|error| error.to_string())?;
    prepare_output(&results).map_err(|error| error.to_string())
}

/// One-word name of an analysis command.
fn command_name(command: &SimulationCommand) -> String {
    match command {
        SimulationCommand::Op => "op".to_string(),
        SimulationCommand::Ac(..) => "ac".to_string(),
        SimulationCommand::Tran(..) => "tran".to_string(),
        SimulationCommand::Dc(..) => "dc".to_string(),
    }
}

/// CLI name of a solver backend.
fn solver_name(solver: Solvers) -> String {
    solver
        .to_possible_value()
        .map_or_else(String::new, |value| value.get_name().to_string())
}

/// Parse a solver name as accepted on the command line.
pub fn parse_solver(name: &str) -> Option<Solvers> {
    Solvers::from_str(name, true).ok()
}

/// Session status for the state tool.
const fn status(circuit: &LoadedCircuit) -> &'static str {
    if circuit.results.is_some() {
        "ran"
    } else if circuit.error.is_some() {
        "failed"
    } else {
        "loaded"
    }
}

/// One-line summary of a finished run.
fn run_summary(outputs: &[OutputData]) -> String {
    let points: usize = outputs.iter().map(OutputData::num_points).sum();
    format!("Ran {} analyses, {points} points total", outputs.len())
}

/// Slice a whole result table: the CSV rows `offset..offset+limit`.
///
/// The table is formatted by the CSV backend so the MCP output matches the
/// CLI exactly.
fn table_slice(data: &OutputData, offset: usize, limit: Option<usize>) -> Result<String, String> {
    let mut table = Vec::new();
    CsvBackend::write_table(data, &mut table).map_err(|error| error.to_string())?;
    let text = String::from_utf8(table).map_err(|error| error.to_string())?;
    let mut lines = text.lines();
    let header = lines.next().unwrap_or_default();
    let rows: Vec<&str> = lines
        .skip(offset)
        .take(limit.unwrap_or(usize::MAX))
        .collect();
    let mut sliced = format!("{header}\n");
    rows.iter().for_each(|row| {
        sliced.push_str(row);
        sliced.push('\n');
    });
    Ok(sliced)
}

/// Per-analysis state entries.
fn analyses_state(outputs: &[OutputData]) -> Vec<Value> {
    outputs.iter().enumerate().map(analysis_state).collect()
}

/// State entry of one analysis.
fn analysis_state((index, data): (usize, &OutputData)) -> Value {
    json!({
        "index": index,
        "type": data.analysis_type,
        "points": data.num_points(),
        "columns": column_names(data),
    })
}

/// Index of one output variable in a result.
fn select_index(data: &OutputData, column: &str) -> Result<usize, String> {
    data.variables
        .iter()
        .position(|var| var.name == column)
        .ok_or_else(|| format!("unknown column '{column}' - the plot needs output variables"))
}

/// Column names of a result: the sweep column (if any) and every variable.
fn column_names(data: &OutputData) -> Vec<String> {
    let sweep = sweep_column(data).map(|(name, _)| name);
    sweep
        .into_iter()
        .chain(data.variables.iter().map(|var| var.name.clone()))
        .collect()
}

/// The sweep column of an analysis: frequency, time or the DC parameter.
///
/// A nested DC sweep has more points than sweep values, so it falls back to
/// the row index.
fn sweep_column(data: &OutputData) -> Option<(String, Vec<f64>)> {
    let values = match data.metadata.as_ref()? {
        Metadata::Ac { frequencies } => ("frequency".to_string(), frequencies.clone()),
        Metadata::Tran { time_points } => ("time".to_string(), time_points.clone()),
        Metadata::Dc {
            parameter, values, ..
        } => (parameter.clone(), values.clone()),
    };
    let (name, values) = values;
    if values.len() == data.num_points() {
        return Some((name, values));
    }
    let indices = (0..data.num_points()).map(|index| index as f64).collect();
    Some(("index".to_string(), indices))
}

/// Values of one column: the sweep column or an output variable.
fn column_values(data: &OutputData, column: &str) -> Result<Vec<f64>, String> {
    if let Some((name, values)) = sweep_column(data)
        && name == column
    {
        return Ok(values);
    }
    let index = data
        .variables
        .iter()
        .position(|var| var.name == column)
        .ok_or_else(|| {
            format!(
                "unknown column '{column}' - available: {}",
                column_names(data).join(", ")
            )
        })?;
    Ok(data
        .data
        .iter()
        .map(|row| row.get(index).copied().unwrap_or_default())
        .collect())
}

/// Restrict a result to the requested output columns.
fn select_columns(data: &OutputData, columns: Option<&[String]>) -> Result<OutputData, String> {
    let Some(columns) = columns else {
        return Ok(data.clone());
    };
    let indices = columns
        .iter()
        .map(|column| select_index(data, column))
        .collect::<Result<Vec<_>, _>>()?;
    let variables = indices
        .iter()
        .map(|&index| data.variables[index].clone())
        .collect();
    let rows = data
        .data
        .iter()
        .map(|row| indices.iter().map(|&index| row[index]).collect())
        .collect();
    Ok(OutputData::new(
        data.analysis_type.clone(),
        variables,
        rows,
        data.metadata.clone(),
    ))
}
