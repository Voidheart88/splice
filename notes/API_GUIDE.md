# Splice Public API Guide (v0.6.0+)

This guide documents the minimal public API for Splice, designed for library users who want to run circuit simulations from Rust code.

---

## Table of Contents

- [Quick Start](#quick-start)
- [Core Types](#core-types)
  - [`Schematic`](#schematic)
  - [`SimOptions`](#simoptions)
  - [`SimResults`](#simresults)
  - [`Element`](#element)
  - [`Numeric`](#numeric)
- [Running Simulations](#running-simulations)
- [Examples](#examples)
  - [Simple RC Circuit](#simple-rc-circuit)
  - [DC Sweep](#dc-sweep)
  - [AC Analysis](#ac-analysis)
  - [Transient Analysis](#transient-analysis)
- [Error Handling](#error-handling)
- [Migration from Old API](#migration-from-old-api)

---

## Quick Start

```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

// Create a circuit
let mut schematic = Schematic::new();
schematic
    .add_element(Element::resistor("R1", "in", "out", 1000.0))?
    .add_element(Element::capacitor("C1", "out", "gnd", 1e-6))?
    .add_element(Element::vsource("V1", "gnd", "in", 5.0))?;

// Configure simulation
let mut options = SimOptions::new();
options.op();  // Operating point analysis

// Run simulation
let results = simulate(&schematic, &options)?;

// Get results
let v_out = results.voltage("out").unwrap_or(0.0);
println!("V(out) = {} V", v_out);
```

---

## Core Types

### `Schematic`

Represents a circuit schematic. Use this to define your circuit topology and components.

#### Methods

```rust
/// Create a new empty schematic
Schematic::new() -> Schematic

/// Add a circuit element
schematic.add_element(element: Element) -> Result<&mut Self, SchematicError>

/// Add multiple elements at once
schematic.add_elements(elements: impl IntoIterator<Item = Element>) -> Result<(), SchematicError>
```

#### Example

```rust
let mut schematic = Schematic::new();
schematic
    .add_element(Element::resistor("R1", "in", "out", 1000.0))?
    .add_element(Element::capacitor("C1", "out", "gnd", 1e-6))?;
```

---

### `SimOptions`

Configuration for simulation parameters and analysis type.

#### Methods

```rust
/// Create new default simulation options
SimOptions::new() -> SimOptions

/// Enable operating point analysis
options.op() -> &mut Self

/// Enable transient analysis
options.tran(tstep: Numeric, tstop: Numeric) -> &mut Self

/// Enable AC analysis
options.ac(fstart: Numeric, fstop: Numeric, steps: usize) -> &mut Self

/// Enable DC sweep analysis
options.dc(source: &str, start: Numeric, stop: Numeric, step: Numeric) -> &mut Self

/// Specify output node(s) to save
options.output_node(node: &str) -> &mut Self
options.output_nodes(nodes: &[&str]) -> &mut Self

/// Set integration method (for transient)
options.integration_method(method: IntegrationMethod) -> &mut Self

/// Set solver tolerances
options.reltol(tol: Numeric) -> &mut Self
options.abstol(tol: Numeric) -> &mut Self
options.maxiter(iter: usize) -> &mut Self
```

#### Integration Methods

```rust
enum IntegrationMethod {
    Gear,
    Trapezoidal,
    ForwardEuler,
    BackwardEuler,
}
```

For detailed comparison and selection guidance, see [`docs/integration.md`](../docs/integration.md).

#### Example

```rust
let mut options = SimOptions::new();
options
    .tran(1e-6, 1e-3)  // 1µs step, 1ms stop
    .output_node("out")
    .integration_method(IntegrationMethod::Trapezoidal)
    .reltol(1e-3);
```

---

### `SimResults`

Simulation results with user-friendly accessors.

#### Methods

```rust
/// Get operating point voltage for a node
results.voltage(node: &str) -> Option<Numeric>

/// Get operating point current through an element
results.current(element: &str) -> Option<Numeric>

/// Get transient waveform for a node
results.transient(node: &str) -> Option<impl Iterator<Item = (Numeric, Numeric)>>

/// Get AC analysis data for a node
results.ac(node: &str) -> Option<impl Iterator<Item = (Numeric, Complex<Numeric>)>>

/// Get DC sweep data for a node
results.dc(node: &str) -> Option<impl Iterator<Item = Numeric>>
```

#### Example

```rust
// Operating point
if let Some(v) = results.voltage("out") {
    println!("V(out) = {} V", v);
}

// Transient waveform
if let Some(waveform) = results.transient("out") {
    for (time, voltage) in waveform {
        println!("t={:.6}s, V={:.6}V", time, voltage);
    }
}

// AC analysis (Bode plot data)
if let Some(ac_data) = results.ac("out") {
    for (freq, v_complex) in ac_data {
        let magnitude_db = 20.0 * v_complex.norm().log10();
        let phase_deg = v_complex.arg() * 180.0 / std::f64::consts::PI;
        println!("f={:.0}Hz, |V|={:.2}dB, ∠={:.1}°", freq, magnitude_db, phase_deg);
    }
}
```

---

### `Element`

Enum representing circuit components. Use the convenience methods for easy construction.

#### Convenience Methods

```rust
Element::resistor(name: &str, node0: &str, node1: &str, value: Numeric) -> Element
Element::capacitor(name: &str, node0: &str, node1: &str, value: Numeric) -> Element
Element::inductor(name: &str, node0: &str, node1: &str, value: Numeric) -> Element
Element::vsource(name: &str, node0: &str, node1: &str, value: Numeric) -> Element
```

#### Direct Construction

```rust
Element::Resistor(ResistorBundle {
    name: "R1".to_string(),
    node0: "in".to_string(),
    node1: "out".to_string(),
    value: 1000.0,
})
```

#### Supported Elements

- Passive: `Resistor`, `Capacitor`, `Inductor`, `CoupledInductors`
- Sources: `VSource`, `VSourceSin`, `VSourceStep`, `VSourcePulse`, `ISource`, `ISourceSin`, `ISourceStep`, `ISourcePulse`
- Semiconductors: `Diode`, `Mos0`, `Bjt0`, `Bjt1`
- Controlled Sources: `VCVS`, `VCCS`, `CCCS`, `CCVS`
- Functional: `Gain`, `Integrator`, `Summer`

**Note:** `Element` is marked `#[non_exhaustive]`. Always include a wildcard when matching:

```rust
match element {
    Element::Resistor(r) => { /* ... */ }
    Element::Capacitor(c) => { /* ... */ }
    _ => { /* Handle other or future element types */ }
}
```

---

### `Numeric`

Type alias for numeric precision. Currently `f64`, but can be changed to `f32`, `f128`, or other types.

```rust
pub type Numeric = f64;
pub type ComplexNumeric = Complex<Numeric>;
```

#### Physical Constants

```rust
NUMERIC_ZERO: Numeric = 0.0
NUMERIC_ONE: Numeric = 1.0
NUMERIC_PI: Numeric = π
NUMERIC_TWO: Numeric = 2.0
NUMERIC_TEN: Numeric = 10.0
KB: Numeric = 1.380_649e-23  // Boltzmann constant
ELE_CHRG: Numeric = 1.602_176_634e-19  // Elementary charge
TEMP: Numeric = 293.15  // Room temperature (K)
UT: Numeric = KB * TEMP / ELE_CHRG  // Thermal voltage
```

---

## Running Simulations

### Main Entry Point

```rust
fn simulate(
    schematic: &Schematic,
    options: &SimOptions,
) -> Result<SimResults, SimError>
```

### Example Workflow

```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

fn main() -> Result<(), splice::api::SimError> {
    // 1. Create schematic
    let mut schematic = Schematic::new();
    schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;
    schematic.add_element(Element::capacitor("C1", "out", "gnd", 1e-6))?;
    schematic.add_element(Element::vsource("V1", "gnd", "in", 5.0))?;

    // 2. Configure simulation
    let mut options = SimOptions::new();
    options.op();

    // 3. Run simulation
    let results = simulate(&schematic, &options)?;

    // 4. Get results
    println!("V(out) = {} V", results.voltage("out").unwrap_or(0.0));
    
    Ok(())
}
```

---

## Examples

### Simple RC Circuit

```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

fn main() -> Result<(), splice::api::SimError> {
    let mut schematic = Schematic::new();
    schematic
        .add_element(Element::vsource("V1", "gnd", "in", 5.0))?
        .add_element(Element::resistor("R1", "in", "out", 1000.0))?
        .add_element(Element::capacitor("C1", "out", "gnd", 1e-6))?;

    let mut options = SimOptions::new();
    options.op();

    let results = simulate(&schematic, &options)?;
    
    let v_out = results.voltage("out").unwrap_or(0.0);
    println!("V(out) = {:.3} V", v_out);
    
    Ok(())
}
```

### DC Sweep

```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

fn main() -> Result<(), splice::api::SimError> {
    let mut schematic = Schematic::new();
    schematic
        .add_element(Element::vsource("V1", "gnd", "in", 0.0))?
        .add_element(Element::resistor("R1", "in", "out", 1000.0))?
        .add_element(Element::diode("D1", "out", "gnd", "1N4148"))?;

    let mut options = SimOptions::new();
    options
        .dc("V1", 0.0, 5.0, 0.1)  // Sweep V1 from 0V to 5V in 0.1V steps
        .output_node("out");

    let results = simulate(&schematic, &options)?;
    
    if let Some(voltages) = results.dc("out") {
        for (i, v) in voltages.enumerate() {
            let v_source = i as f64 * 0.1;
            println!("V1={:.2}V, V(out)={:.3}V", v_source, v);
        }
    }
    
    Ok(())
}
```

### AC Analysis

```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

fn main() -> Result<(), splice::api::SimError> {
    let mut schematic = Schematic::new();
    schematic
        .add_element(Element::vsource_sin("V1", "gnd", "in", 0.0, 1.0, 1000.0))?
        .add_element(Element::resistor("R1", "in", "out", 1000.0))?
        .add_element(Element::capacitor("C1", "out", "gnd", 1e-6))?;

    let mut options = SimOptions::new();
    options
        .ac(1.0, 1e6, 100)  // 1 Hz to 1 MHz, 100 points per decade
        .output_node("out");

    let results = simulate(&schematic, &options)?;
    
    if let Some(ac_data) = results.ac("out") {
        println!("Frequency\tMagnitude (dB)\tPhase (deg)");
        for (freq, v_complex) in ac_data {
            let mag_db = 20.0 * v_complex.norm().log10();
            let phase = v_complex.arg() * 180.0 / std::f64::consts::PI;
            println!("{:.0}\t\t{:.2}\t\t{:.1}", freq, mag_db, phase);
        }
    }
    
    Ok(())
}
```

### Transient Analysis

```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

fn main() -> Result<(), splice::api::SimError> {
    let mut schematic = Schematic::new();
    schematic
        .add_element(Element::vsource_pulse("V1", "gnd", "in", 0.0, 5.0, 0.0, 1e-6, 1e-6, 1e-3, 2e-3))?
        .add_element(Element::resistor("R1", "in", "out", 1000.0))?
        .add_element(Element::capacitor("C1", "out", "gnd", 1e-6))?;

    let mut options = SimOptions::new();
    options
        .tran(1e-6, 5e-3)  // 1µs step, 5ms stop
        .output_node("out");

    let results = simulate(&schematic, &options)?;
    
    if let Some(waveform) = results.transient("out") {
        println!("Time (s)\tVoltage (V)");
        for (time, voltage) in waveform {
            println!("{:.6}\t\t{:.3}", time, voltage);
        }
    }
    
    Ok(())
}
```

---

## Error Handling

### `SimError`

```rust
pub enum SimError {
    Schematic(SchematicError),
    Convergence {
        max_iterations: usize,
        tolerance: Numeric,
    },
    InvalidConfiguration(String),
    Solver(String),
}
```

### Example Error Handling

```rust
use splice::api::{Schematic, SimOptions, simulate, SimError};

fn run_simulation() -> Result<(), SimError> {
    let schematic = Schematic::new();
    let options = SimOptions::new();
    
    match simulate(&schematic, &options) {
        Ok(results) => {
            println!("Simulation successful!");
            Ok(())
        }
        Err(SimError::Convergence { max_iterations, tolerance }) => {
            eprintln!(
                "Simulation failed to converge after {} iterations (tolerance: {})",
                max_iterations, tolerance
            );
            Err(SimError::Convergence { max_iterations, tolerance })
        }
        Err(SimError::Schematic(e)) => {
            eprintln!("Circuit error: {}", e);
            Err(SimError::Schematic(e))
        }
        Err(e) => {
            eprintln!("Simulation error: {}", e);
            Err(e)
        }
    }
}
```

---

## Migration from Old API (v0.5.x and earlier)

### Breaking Changes in v0.6.0

The public API has been completely redesigned. Old code will not compile.

### Old API (v0.5.x)

```rust
// OLD - No longer works!
use splice::backends::CsvBackend;
use splice::frontends::SpiceFrontend;
use splice::solver::FaerSolver;

let mut frontend = SpiceFrontend::new("circuit.cir");
let simulation = frontend.simulation()?;
let mut simulator = Simulator::<FaerSolver>::from(simulation);
let results = simulator.run()?;
```

### New API (v0.6.0+)

```rust
// NEW - Use the api module
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

let mut schematic = Schematic::new();
schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;

let mut options = SimOptions::new();
options.op();

let results = simulate(&schematic, &options)?;
```

### Key Changes

1. **No more direct backend/frontend access** - All internal
2. **Use `Schematic` to define circuits** - Not file parsing
3. **Use `simulate()` function** - Not `Simulator` struct
4. **Solver selection is automatic** - Not user-specified
5. **`Element` is `#[non_exhaustive]`** - Add wildcard to matches

### If You Need File Parsing

For SPICE netlist parsing, use the CLI:

```bash
splice run circuit.cir --output results.csv
```

Or wait for a future `from_spice_file()` function in the API.

---

## Summary

The Splice public API provides:

- ✅ **Clean interface** - Only 5 core types to learn
- ✅ **Type safety** - Compile-time checking of circuit definitions
- ✅ **Easy to use** - Fluent builder pattern
- ✅ **Well documented** - Examples for all use cases
- ✅ **Future-proof** - `#[non_exhaustive]` prevents breakage

**Start simulating with just a few lines of code!** 🚀
