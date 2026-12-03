## 0.6.0
**BREAKING CHANGES - New Minimal Public API**

### Added
- **New `api` module** - Clean, minimal public API for library users
  - `Schematic` - Circuit definition with fluent builder interface
  - `SimOptions` - Simulation configuration (OP, DC, AC, TRAN)
  - `SimResults` - Type-safe result accessors
  - `simulate()` - Main entry point function
- **Numeric type flexibility** - All benches and tests now use `Numeric` type alias
  - Switch precision by changing `pub type Numeric = f64` in `src/spot.rs`
  - Supports future f32, f128, or fixed-point backends
- **HtmlBackend** - HTML reports with embedded SVG plots
- **PlotBackend** - Visual plots for all analysis types (OP, DC, AC, TRAN)
- **RawBackend** - Compact binary output format (SPLC format)

### Changed
- **Minimal public API** - Only ~20 public items (down from ~150!)
  - All internal modules hidden: `backends`, `frontends`, `solvers`, `sim`
  - Only `Element`, `Numeric`, and physical constants exposed
- **`Element` enum marked `#[non_exhaustive]`** - Future additions won't break user code
- **Improved error handling** - User-friendly error types in `api` module

### Migration Guide
**Old API (no longer available):**
```rust
use splice::backends::CsvBackend;
use splice::frontends::SpiceFrontend;
use splice::solver::FaerSolver;
```

**New API:**
```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

let mut schematic = Schematic::new();
schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;

let mut options = SimOptions::new();
options.op();

let results = simulate(&schematic, &options)?;
println!("V(out) = {} V", results.voltage("out"));
```

### Fixed
- All doc tests now compile (converted from `ignore` to `no_run`)
- Zero hardcoded `f64` in benches and tests - all use `Numeric` type

---

## 0.4.4
Changelog:
  - Added extended BJT model (`Bjt1Bundle`) as a wrapper for future Gummel‑Poon implementation.
  - Updated BJT module exports and made `Bjt0Options` fields accessible for the wrapper.
  - Added tests for the new BJT model.


Cangelog:
  - added sine Source
  - added gain block
  - refactored a lot of code here
  - fixed a whole lot of lints
  - 

Roadmap:
  - BJT model
  - JFET model
  - More Blocks like Gain
  - Selectable Node Units (Like rps/rpm)
  
## 0.4.2
Cangelog:
  - added options
  - added mosfet lvl0 model - not ready for use

Roadmap:
  - BJT model
  - JFET model

## 0.4.1
Cangelog:
  - added ac simulation to nalgebra and rsparse

Roadmap:
  - BJT model
  - MOSFET model
  - JFET model

## 0.4.0
Cangelog:
  - added pest parser
  - added ac simulation to faer

Roadmap:
  - BJT model
  - FET model

## 0.3.3
Cangelog:
  - greatly improved parser performance

## 0.3.2
Cangelog:
  - added Faer backend
  - added isource
  - Arc<String> -> Arc<str>

Roadmap:
  - faster parsing
  - AC Simulation
  - BJT model
  - FET model

## 0.3.1
Cangelog:
  - added dc output for csv output module

Roadmap:
  - BJT model
  - FET model

## 0.3.0
Cangelog:
  - implemented parallel evaluation of elements
  - added rsparse backend

Roadmap:
  - BJT model
  - FET model

## 0.2.0
Changelog:
  - .dc simulation with one voltage Source
  - plot output for .op and .dc

Roadmap:
  - Parallel evaluation of elements.

## 0.1.0
Initial release:
  - .op simulation
  - Resistors
  - Independent voltage sources
  - Independent current sources
  - Diodes (WIP)
  - Working Newtons method
  - csv output for .op result

Roadmap:
  - DC simulation
  - Plot output
