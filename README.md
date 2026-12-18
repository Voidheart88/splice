# Splice - A Blazingly Fast Circuit Simulator

Splice is a modern, high-performance circuit simulator written in Rust. It provides accurate simulation with excellent error diagnostics and minimal resource usage.

## Library Usage (v0.6.0+)

Splice provides a clean, minimal API for circuit simulation:

```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

// Create a circuit
let mut schematic = Schematic::new();
schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;
schematic.add_element(Element::capacitor("C1", "out", "0", 1e-6))?;
schematic.add_element(Element::vsource("V1", "0", "in", 5.0))?;

// Configure simulation
let mut options = SimOptions::new();
options
    .op()  // Operating point
    .tran(1e-6, 1e-3)  // Transient: 1µs step, 1ms stop
    .output_node("out");

// Run simulation
let results = simulate(&schematic, &options)?;

// Get results
println!("V(out) = {} V", results.voltage("out").expect("node out"));

// Get transient waveform
if let Some(waveform) = results.transient("out") {
    for (time, voltage) in waveform {
        println!("t={:.6}s, V={:.6}V", time, voltage);
    }
}
```

## Command-Line Usage

For quick simulations from the command line:

```bash
# Build for best performance
cargo build --release

# Run a simulation
./target/release/splice src/tests/e2e/netlists/spice/simple_ac.cir
```

Or run directly without installing:
```bash
cargo run -- src/tests/e2e/netlists/spice/simple_ac.cir
```

## MCP Server (AI agents)

`splice mcp` runs a Model Context Protocol server over stdio, so AI agents
can drive a simulation session directly:

| Tool | Purpose |
|------|---------|
| `load_circuit` | Load an inline SPICE netlist (clears the previous session) |
| `run_simulation` | Run every analysis of the netlist (optional solver backend) |
| `get_results` | Slice one result column - or `*` for the whole table - as CSV |
| `get_plot` | Render one analysis as a PNG image |
| `get_state` | Netlist, nodes, solver, analyses, columns and status |

Point an MCP client at the binary:

```json
{"mcpServers": {"splice": {"command": "splice", "args": ["mcp"]}}}
```

## Features

### Simulation Types
- ✅ DC operating point (`.op`)
- ✅ DC sweep (`.dc`)
- ✅ AC analysis (`.ac`)
- ✅ Transient analysis (`.tran`)

### Components
- Passive: Resistors, Capacitors, Inductors, Coupled Inductors
- Active: Diodes, MOSFETs, BJTs, JFETs
- Switches: Voltage-controlled (S), Current-controlled (W)
- Sources: Voltage, Current (DC, AC, Pulse, Sine, Step)
- Controlled Sources: VCVS, VCCS, CCVS, CCCS
- Behavioral: Integrator, Summer, Gain

### Key Features
- **Adaptive Time Step Control** - Automatic step size adjustment for transient simulations
- **Multiple Integration Methods** - Backward Euler, Trapezoidal, BDF
- **Multiple Solvers** - Splice (own allocation-free LU), Faer, FaerSparse, Nalgebra, RSparse
- **Network Mode** - Run as a server (`splice serve`) with MessagePack protocol
- **Excellent Error Messages** - Clear diagnostics for convergence issues

## Documentation

Everything lives under [`docs/`](docs/README.md) - one home per purpose:

| Document | Content |
|---|---|
| [`docs/status.md`](docs/status.md) | Where the project stands right now |
| [`docs/todo.md`](docs/todo.md) | The backlog and roadmap |
| [`docs/changelog.md`](docs/changelog.md) | Release history |
| [`docs/notes/`](docs/notes/README.md) | Designs, analyses and records (indexed and pruned) |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Development workflow and release process |

The repository root keeps only this README and CONTRIBUTING; every project
document (changelog, todo, status, notes, papers, licenses) is under
`docs/` - never a second copy elsewhere.

## Architecture

Splice uses a clean, modular architecture:

```
┌─────────────┐    ┌──────────────┐    ┌──────────┐    ┌───────────┐
│  Frontends  │    │  Simulation  │    │  Solver  │    │  Backends │
│  (KiCad,    │ -> │  (MNA Setup) │ -> │ (Matrix  │ -> │ (CSV,Plot,│
│   SPICE)    │    │              │    │  Solve)  │    │  HTML)    │
└─────────────┘    └──────────────┘    └──────────┘    └───────────┘
```

- **Frontends** - Parsers for KiCad, SPICE/ngspice netlists, YAML/JSON
- **Simulation** - MNA matrix assembly and command execution
- **Solver** - Numerical linear algebra backends
- **Backends** - Output formats (CSV, plots, HTML, raw)

Network mode runs as a server (`splice serve`) speaking MessagePack over TCP.

For detailed architecture, see [`docs/notes/architecture.md`](docs/notes/architecture.md).

## Testing

```bash
# Run all tests
cargo test

# Run with output
cargo test -- --nocapture
```

## Benchmarking

```bash
# Run benchmarks (the bench targets require the bench-internals feature)
cargo bench --features bench-internals

# Run a specific benchmark
cargo bench --bench performance --features bench-internals
```

Benchmark results are stored in `target/criterion/`.

## Project Structure

```
src/
├── frontends/     # Parsers (KiCad, SPICE, YAML/JSON)
├── backends/      # Output (CSV, Plot, HTML, Raw)
├── models/        # Circuit elements (R, L, C, V, I, D, BJT, JFET, MOSFET, SW)
├── sim/           # Simulation orchestration (AC, DC, OP, TRAN)
├── solver/        # Numerical solvers (Splice, Faer, FaerSparse, Nalgebra, RSparse)
└── main.rs        # CLI entry point
```

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for contribution guidelines.

## License

Dual-licensed under MIT and Apache-2.0. See LICENSE files for details.
