# Splice - A Blazingly Fast Circuit Simulator

Splice is a modern, high-performance circuit simulator written in Rust. It provides accurate simulation with excellent error diagnostics and minimal resource usage.

## Quick Start

```bash
# Build for best performance
cargo build --release

# Run a simulation
./target/release/splice run test/simple_ac.cir
```

Or run directly without installing:
```bash
cargo run -- run test/simple_ac.cir
```

## Features

### Simulation Types
- ✅ DC operating point (`.op`)
- ✅ DC sweep (`.dc`)
- ✅ AC analysis (`.ac`)
- ✅ Transient analysis (`.tran`)

### Components
- Passive: Resistors, Capacitors, Inductors
- Active: Diodes, MOSFETs, BJTs
- Sources: Voltage, Current (DC, AC, Pulse, Sine)
- Controlled Sources: VCVS, VCCS, CCVS, CCCS
- Coupled Inductors

### Key Features
- **Adaptive Time Step Control** - Automatic step size adjustment for transient simulations
- **Multiple Integration Methods** - Backward Euler, Trapezoidal, BDF
- **Multiple Solvers** - Faer, FaerSparse, Nalgebra, RSparse
- **Network Mode** - Run as a server with MessagePack protocol
- **Excellent Error Messages** - Clear diagnostics for convergence issues

## Documentation

```bash
# Generate element documentation
cargo run --bin gen_element_docs

# Compile full documentation (requires Typst)
typst compile doc/en/splice.typ
```

See [`doc/en/PROJECT_STATUS.md`](doc/en/PROJECT_STATUS.md) for current status and roadmap.

## Architecture

Splice uses a clean, modular architecture:

```
┌─────────────┐    ┌──────────────┐    ┌──────────┐    ┌───────────┐
│  Frontends  │ -> │  Simulation  │ -> │  Solver  │ -> │  Backends │
│  (KiCad,    │    │  (MNA Setup) │    │ (Matrix  │    │ (CSV,Plot,│
│   SPICE)    │    │              │    │  Solve)  │    │ Network)  │
└─────────────┘    └──────────────┘    └──────────┘    └───────────┘
```

- **Frontends** - Parsers for KiCad, SPICE netlists, YAML, JSON
- **Simulation** - MNA matrix assembly and command execution
- **Solver** - Numerical linear algebra backends
- **Backends** - Output formats (CSV, plots, network)

For detailed architecture, see [`notes/TRANSFORMATION_PIPELINE.md`](notes/TRANSFORMATION_PIPELINE.md).

## Testing

```bash
# Run all tests
cargo test

# Run with output
cargo test -- --nocapture
```

## Benchmarking

```bash
# Run benchmarks
cargo bench

# Benchmark internal functions
cargo bench --features bench-internals
```

Benchmark results are stored in `target/criterion/`.

## Project Structure

```
src/
├── frontends/     # Parsers (KiCad, SPICE, YAML, JSON)
├── backends/      # Output (CSV, Plot, Network)
├── models/        # Circuit elements (R, L, C, V, I, D, BJT, MOSFET)
├── sim/           # Simulation orchestration (AC, DC, OP, TRAN)
├── solver/        # Numerical solvers (Faer, Nalgebra, RSparse)
└── main.rs        # CLI entry point
```

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for contribution guidelines.

## License

Dual-licensed under MIT and Apache-2.0. See LICENSE files for details.
