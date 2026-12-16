# Splice Project Status

**Last Updated:** December 15, 2026  
**Version:** 0.6.13

## 🎯 Project Overview

Splice is a blazingly fast circuit simulator written in Rust, designed for high-performance simulation of analog and mixed-signal circuits.

## ✅ Completed Features

### Core Simulation Engine
- ✅ **Modified Nodal Analysis (MNA)** implementation
- ✅ **Newton-Raphson solver** with Armijo line search for non-linear circuits
- ✅ **DC Operating Point Analysis** (`.op`, `.dc`)
- ✅ **Transient Analysis** (`.tran`) with multiple integration methods:
  - Backward Euler
  - Trapezoidal
  - BDF (Backward Differentiation Formula)
- ✅ **AC Analysis** (`.ac`) - small-signal frequency response

### Circuit Elements (15+ implemented)

#### Passive Elements
- ✅ **Resistor** (R) - with full AC/DC support
- ✅ **Capacitor** (C) - with transient history tracking
- ✅ **Inductor** (L) - with transient history tracking
- ✅ **Coupled Inductors** - transformer modeling

#### Independent Sources
- ✅ **Voltage Source** (V) - DC, with MNA branch variables
- ✅ **Current Source** (I) - DC
- ✅ **Voltage Source Variants:**
  - Step response (`vsource_step`)
  - Pulse waveform (`vsource_pulse`)
  - Sinusoidal (`vsource_sine`)
- ✅ **Current Source Variants:**
  - Step response (`isource_step`)
  - Pulse waveform (`isource_pulse`)
  - Sinusoidal (`isource_sine`)

#### Active Elements (Semiconductors)
- ✅ **Diode** (D) - with SPICE model parameters (incl. Zener breakdown)
- ✅ **BJT** (Q) - Bipolar Junction Transistor (Ebers-Moll + Gummel-Poon variants)
- ✅ **MOSFET** (M) - Metal-Oxide-Semiconductor FET (LEVEL 1-3)
- ✅ **JFET** (J) - Junction Field-Effect Transistor

#### Switches
- ✅ **Voltage-Controlled Switch** (S)
- ✅ **Current-Controlled Switch** (W)

#### Controlled Sources
- ✅ **VCVS** - Voltage-Controlled Voltage Source
- ✅ **VCCS** - Voltage-Controlled Current Source
- ✅ **CCCS** - Current-Controlled Current Source
- ✅ **CCVS** - Current-Controlled Voltage Source

#### Special Elements
- ✅ **Integrator** - for control systems
- ✅ **Summer** - signal summation

### Frontends (Input Formats)
- ✅ **SPICE Netlist Parser** - industry-standard format
- ✅ **KiCad Schematic Parser** - `.kicad_sch` files
  - S-expression parsing with pest grammar
  - Component extraction (R, L, C, V, I)
  - Net connection mapping
  - Value parsing with unit suffixes (k, m, u, n, p, f, meg)
- ✅ **YAML/JSON** - via Serde frontend

### Backends (Output Formats)
- ✅ **CSV Export** - tabular data
- ✅ **Plot Generation** - SVG/PNG visualization
- ✅ **Network API** - HTTP/MessagePack interface
- ✅ **Raw Binary** - for post-processing

### Solver Backends
- ✅ **Splice** - own allocation-free sparse LU (0 allocations per warm solve, real + complex)
- ✅ **Faer** - modern Rust linear algebra (dense)
- ✅ **FaerSparse** - sparse matrix support
- ✅ **Nalgebra** - alternative dense solver
- ✅ **RSparse** - alternative sparse solver

### Testing & Quality
- ✅ **838 unit + 5 integration + 20 doc tests passing** (7 ignored performance/manual tests)
- ✅ **Unit tests** for all modules
- ✅ **Integration tests** for full simulation flows
- ✅ **Cross-backend parity tests** - OP, transient and AC results agree across all solvers
- ✅ **Benchmarks** for performance tracking
- ✅ **Mutation testing** campaign documented in `notes/mutants-triage.md` and `notes/missed-mutants.md`

### Documentation
- ✅ **Architecture documentation** (Typst format)
- ✅ **Developer manual** (German & English)
- ✅ **User manual** (German & English)

## 🚧 In Progress

### KiCad Frontend Enhancement
- 🔧 Voltage and current sources - **COMPLETED** ✅
- 🔧 BJT/MOSFET support - **COMPLETED** ✅
- 🔧 Controlled sources - **COMPLETED** ✅
- 🔧 SPICE directives from KiCad properties - **COMPLETED** ✅

## 📋 Roadmap

### Short Term (v0.6)
- [x] Complete semiconductor support in KiCad frontend
- [x] Add controlled source support in KiCad frontend
- [x] Implement SPICE directive parsing from KiCad
- [x] Own allocation-free sparse solver (SpliceSolver, v0.6.12; sparse Phase 2 in v0.6.13)
- [ ] Improve error messages for unsupported components
- [ ] Add example circuits for documentation

### Medium Term (v0.7)
- [x] Subcircuit support (`.subckt`)
- [x] `.model` directive support (D, NPN/PNP, NJF/PJF, SW/CSW, NMOS/PMOS)
- [ ] Model library support (`.lib`)
- [ ] AC linearization for JFET/SW/CSW (currently panics for them in every backend)
- [ ] Temperature analysis (`.temp`)
- [ ] Noise analysis (`.noise`)
- [ ] Fourier analysis (`.four`)

### Long Term (v1.0)
- [ ] GUI frontend (web-based or desktop)
- [ ] Interactive waveform viewer
- [ ] Component library browser
- [ ] Schematic editor integration
- [ ] Plugin system for custom elements

## 📊 Current Metrics

| Metric | Value |
|--------|-------|
| **Test Coverage** | 838 unit + 5 integration + 20 doc tests passing |
| **Supported Elements** | 20+ element types (26 `Element` variants) |
| **Frontends** | 4 (SPICE, KiCad, YAML/JSON, Network) |
| **Solver Backends** | 5 (Splice, Faer, FaerSparse, Nalgebra, RSparse) |
| **Backends** | 5 (CSV, Plot, HTML, Raw, Network) |
| **Documentation Pages** | architecture + integration guide + developer/user manuals |

## 🔧 Development Tools

### Running Tests
```bash
# Full test suite
cargo test --lib

# Specific test category
cargo test --lib frontends::tests::kicad_tests
cargo test --lib sim::tests
```

### Benchmarks
```bash
# All benchmarks
cargo bench

# Specific benchmark
cargo bench --bench performance
```

## 🏗️ Architecture Highlights

### Two-Tier Visibility Strategy
- **`pub(crate)`** - Internal modules (guesser, backends, newton_armijo)
- **`pub`** - Benchmark-required modules (solver, spot, frontends/serde)

### Build Optimizations
- **LLD Linker** (Windows) - 2-3x faster linking
- **Profile Optimizations** - 30-50% faster incremental builds
- **LTO** (Release) - Maximum runtime performance

### Data Flow
```
Input (SPICE/KiCad/YAML)
  ↓
Frontend Parser
  ↓
Simulation Object
  ↓
Simulator (Newton-Armijo)
  ↓
Solver (Splice/Faer/Nalgebra/RSparse)
  ↓
Results → Backend (CSV/Plot/Network)
```

## 📝 Contributing

See `CONTRIBUTING.md` for development guidelines.

### Key Guidelines
1. **Visibility:** New internal modules should be `pub(crate)` by default
2. **Tests:** Every new module needs comprehensive tests
3. **Documentation:** Update docstrings when changing public APIs
4. **Benchmarks:** Document why `pub` visibility is required if needed

## 📄 License

MIT OR Apache-2.0

---

**For architecture details, see:** `doc/en/architecture.md`
