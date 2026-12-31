# Splice Project Status

**Last Updated:** December 31, 2026
**Version:** 0.12.1

## Project Overview

Splice is a blazingly fast circuit simulator written in Rust, designed for
high-performance simulation of analog and mixed-signal circuits.

## What works

### Core simulation engine
- Modified Nodal Analysis (MNA) with a Newton-Raphson solver and Armijo
  line search for non-linear circuits
- DC operating point (`.op`, `.dc`), transient (`.tran`, Backward Euler /
  Trapezoidal / BDF), AC small-signal (`.ac`) and noise (`.noise`, MVP) analysis
- Model capability typestate (`ModelKind`) routes assembly per analysis:
  constant base once, reactive stamps per frequency/timestep, nonlinear
  deltas per Newton iteration
- Structure-of-arrays device store (`Elements`, v0.10.0): frontends build
  it directly, the simulator evaluates per family in tight loops with zero
  allocations per Newton assembly; 32-bit node references; stamp patterns
  precomputed once per analysis

### Elements
- Passive: resistor, capacitor, inductor, coupled inductors
- Sources: voltage/current sources with DC, step, pulse and sine variants
- Semiconductors: diode (with breakdown, IKF/RS), BJT (Ebers-Moll + Gummel-Poon),
  MOSFET (LEVEL 1-3), JFET
- Switches (voltage/current controlled), controlled sources (E/G/F/H),
  integrator and summer for control blocks

### Inputs and outputs
- Frontends: SPICE netlist, ngspice, KiCad schematic, YAML/JSON
- SPICE parser is ngspice-compliant on the classic syntax: `+` continuation
  lines, realistic `.include` paths, parenthesized waveforms
  (`PULSE(...)`/`SIN(...)`/`STEP(...)`), `.temp`, unknown model parameters (warn and
  continue), leading-dot numbers, `gnd` ground alias, SI-suffixed waveform
  values
- Vendor-model validation: the 1N4148, BC546B and 2N7000 datasheet models
  load pristine and are compared against committed ngspice references
- Backends: CSV, SVG plot, HTML (interactive Plotly), raw binary
- MCP server: `splice mcp` (stdio JSON-RPC) exposing the session as agent tools
- CLI/model UX: `splice models [name]` lists supported model/source/command
  topics (case-insensitive aliases) and shows colocated syntax/default/help;
  simulation failures report a human-readable post-mortem (cause, source,
  where, hints) in CLI/MCP/serve paths

### Solvers
- SpliceSolver (own allocation-free sparse LU, real + complex)
- Faer (dense), FaerSparse, Nalgebra (dense), RSparse

## Metrics

| Metric | Value |
|--------|-------|
| Tests | 1009 unit (passing; 15 ignored manual/perf) + 1 integration + 11 doc tests (15 ignored) |
| Line coverage | 80.87% (`cargo llvm-cov`, 2026-12-21; target 90%) |
| Mutation score | Per-module tiers in `docs/notes/test-suite-goal-plan-2026-12-21.md`; closed modules 91-100% (klu 98.4%, mos0 93.0%, survivors allowlisted) |
| Element variants | 26 `Element` variants |
| Frontends | 4 (SPICE, ngspice, KiCad, YAML/JSON) |
| Solver backends | 5 (Splice, Faer, FaerSparse, Nalgebra, RSparse) |
| Backends | 4 (CSV, Plot, HTML, Raw) |

Performance: Splice is faster than ngspice 45 on the non-linear
resistor-diode ladder at every measured size from 10 to 1 000 000 sections
(1.4-2.3x; 17.8 s vs 33.4 s at 1M) - see `docs/notes/ngspice-comparison-2026-12-16.md`.

## Where to go from here

- **Open work / roadmap:** `todo.md` (the single backlog)
- **History:** `changelog.md`
- **Design and analysis documents:** `docs/notes/` (index in `docs/notes/README.md`)
- **Contributing:** `CONTRIBUTING.md`

## License

MIT OR Apache-2.0
