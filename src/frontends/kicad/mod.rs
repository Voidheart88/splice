//! `KiCad` Frontend - Parse `KiCad` schematics into Simulation
//!
//! # Transformation Pipeline
//!
//! ```text
//! File → Schematic → Components → Elements + Variables → Simulation
//! ```
//!
//! # Example
//!
//! Create KiCad frontend and parse schematic:
//!
//! ```ignore
//! # use splice::frontends::kicad::KicadFrontend;
//! let frontend = KicadFrontend::new();
//! // Requires a valid KiCad schematic file path via try_new_from_path()
//! // let simulation = frontend.simulation()?;
//! ```
//!
//! # Structure
//!
//! - [`types`] - parsed KiCad data structures
//! - [`parser`] - pest parser, schematic and pair parsing
//! - [`elements`] - component to element conversion
//! - [`models`] - value and model parameter parsing

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::sync::Arc;

use log::trace;
use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;

use super::{Frontend, FrontendError, Simulation, validate_unique_elements};
use crate::frontends::{CapacitorBundle, Element, InductorBundle, ResistorBundle};
use crate::models::Elements;
use crate::models::bjt::{Bjt0Bundle, Bjt0Options, TransistorType};
use crate::models::controlled_sources::{
    CCCSBundle, CCCSOptions, CCVSBundle, CCVSOptions, VCCSBundle, VCCSOptions, VCVSBundle,
    VCVSOptions,
};
use crate::models::isource::ISourceBundle;
use crate::models::mosfet::Mos0Bundle;
use crate::models::variable_utils::VariableBuilder;
use crate::models::vsource::VSourceBundle;
use crate::models::{Unit, Variable};
use crate::sim::commands::SimulationCommand;
use crate::spot::Numeric;

mod elements;
mod models;
mod parser;
mod types;

#[cfg(test)]
mod tests;

use types::*;

/// Elements and variables produced by processing a set of components.
type ProcessedComponents = (Elements, Vec<Variable>);

/// Accumulated element/variable state while processing components.
type ComponentState = (Elements, Vec<Variable>, HashMap<Arc<str>, usize>, usize);

/// Represents a `KiCad` component instance

#[derive(Default)]
pub struct KicadFrontend {
    pth: String,
}

impl KicadFrontend {
    pub const fn new() -> Self {
        Self { pth: String::new() }
    }

    pub fn try_new_from_path(path: String) -> Result<Self, FrontendError> {
        if !path.ends_with(".kicad_sch") {
            return Err(FrontendError::ParseError(format!(
                "Expected .kicad_sch file, got: {path}"
            )));
        }

        if !std::path::Path::new(&path).exists() {
            return Err(FrontendError::FileReadError(format!(
                "File not found: {path}"
            )));
        }

        Ok(Self { pth: path })
    }
}

impl Frontend for KicadFrontend {
    /// Transform `KiCad` schematic file into Simulation
    ///
    /// # Transformation Pipeline
    ///
    /// ```text
    /// File → Schematic → Components → Elements + Variables → Simulation
    /// ```
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        trace!("Parsing KiCad schematic: {}", self.pth);

        // Stage 1: Parse schematic file
        let schematic = self.parse_schematic()?;

        // Stage 2: Build net map (net names → node names)
        let net_map = Self::build_net_map(&schematic);

        // Stage 3: Process components (components → elements + variables)
        let (elements, variables) = self.process_components(&schematic, &net_map)?;

        // Stage 4: Validate
        validate_unique_elements(&elements)?;

        // Stage 5: Extract commands (or default to .op)
        let commands = if !schematic.simulation_commands.is_empty() {
            schematic.simulation_commands
        } else {
            vec![SimulationCommand::Op]
        };

        trace!(
            "KiCad schematic parsed: {} elements, {} nodes",
            elements.len(),
            variables.len()
        );

        // Stage 6: Assemble simulation
        Ok(Simulation::new(
            commands,
            Vec::new(),
            elements,
            variables,
            vec![],
            HashMap::new(),
        ))
    }
}

impl KicadFrontend {
    /// Process all components and extract elements and variables
    fn process_components(
        &self,
        schematic: &KicadSchematic,
        net_map: &HashMap<String, String>,
    ) -> Result<ProcessedComponents, FrontendError> {
        let initial = (Elements::default(), Vec::new(), HashMap::new(), 0usize);
        schematic
            .components
            .iter()
            .try_fold(initial, |state, comp| {
                Self::accumulate_component(state, comp, net_map, &schematic.no_connects)
            })
            .map(|(elements, variables, _, _)| (elements, variables))
    }

    fn accumulate_component(
        state: ComponentState,
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        no_connects: &HashSet<KicadNoConnect>,
    ) -> Result<ComponentState, FrontendError> {
        let (mut elements, mut variables, mut var_map, mut node_idx) = state;
        Self::process_component(
            comp,
            net_map,
            no_connects,
            &mut elements,
            &mut variables,
            &mut var_map,
            &mut node_idx,
        )?;
        Ok((elements, variables, var_map, node_idx))
    }
}
