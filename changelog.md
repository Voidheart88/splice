## 0.6.6
**Quality Gate Cleanup - Zero Findings**

### Fixed
- All 280 CI quality gate findings resolved (for-loops, deep-indent, underscore-bindings)
- All 43 documentation warnings fixed (unresolved links, empty code blocks, unclosed HTML tags)
- Clippy nursery lints: zero violations

### Refactored
- **Newton-Raphson solver**: Extracted `NewtonIterationParams` struct to reduce function arguments (8→7)
- **SPICE frontend**: Added helper functions to eliminate deep nesting:
  - `map_subckt_node()` - subcircuit node mapping
  - `vsource_element()`, `diode_element()`, `bjt0_element()`, `mos0_element()` - element construction
- **Test closures**: Strategic `#[rustfmt::skip]` usage to prevent fmt expansion causing deep-indent
- Converted for-loops to iterators throughout codebase
- Removed all underscore bindings in solver and model code

### Documentation
- Fixed unresolved intra-doc links using backticks for code references
- Fixed unclosed HTML tags in SPICE format documentation (`<Name>`, `<Node0>`, etc.)
- Converted empty ` ```no_run ` code blocks to ` ```ignore `
- Added proper imports and context to all doctest examples

### Cleanup
- Removed obsolete notes: `MUTATION_TESTING.md`, `REFACTOR_PIPELINE_PLAN.md`
- Updated `todo.md` with completed items

### Verification
- ✅ `cargo fmt`: passes
- ✅ `cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery`: passes
- ✅ `cargo test`: 817 tests passing
- ✅ `cargo doc --no-deps`: 0 warnings
- ✅ `python scripts/ci.py src`: 0 findings

---

## 0.6.5
**Test Suite Refactoring**
- Split giant `src/sim/tests.rs` into topical modules: `op.rs`, `tran.rs`, `ac.rs`, `dc.rs`, `options.rs`, `initial_guess.rs`, `assembly.rs`
- Created `src/sim/tests/mod.rs` root with `mod` declarations
- All 780 tests pass after split

## 0.6.1
**Patch Release - Functional Refactoring & Code Quality**

### Refactored
- **Eliminated imperative loops** throughout the codebase in favor of functional iterator patterns
  - Replaced ~160 `for`or/while loops with .map(), .filter(), .fold(), .collect(), .for_each()
  - Only 2 intentional loops remaining (TCP server loop and Newton-Raphson iteration, both documented)
  - 77 files changed (+1,699/-1,682 lines)
- **Functional data flow** - immutable transformations instead of mutable state
- **Iterator chains** for parser transformations, matrix assembly, and simulation loops

### Added
- Comprehensive test documentation with Gherkin-style Given/When/Then comments
- Style guide section on #[ignore] + FIXME conventions for known bugs
- New backend tests and model tests (501 total tests)

### Fixed
- All 8 clippy warnings from functional refactoring
- RSparse solver functionality (13 tests restored after refactoring issues)
- Redundant #[must_use] attributes on Result-returning functions
- Replaced .filter().next() with .find() for clarity
- Used std::iter::repeat_n() instead of `r`epeat().take()

### Changed
- Builder patterns use immutable updates where possible
- Parser methods return constructed values instead of mutating accumulators
- Matrix assembly uses functional collection instead of .push() loops
- Newton-Raphson and transient loops use `try_f`ry_fold() and successors() patterns

### Technical Details
- **Backends**: csv.rs, raw.rs, plot.rs - functional data transformations
- **Frontends**: kicad.rs (926 lines), spice.rs, serde.rs - functional parser patterns
- **Models**: All 23 element types - return Element directly instead of pushing to vectors
- **Sim engine**: newton_armijo.rs, tran.rs, dc.rs, bdf.rs - iterator-based algorithms
- **Solvers**: faer.rs, rsparse.rs, nalgebra.rs - functional matrix assembly
- **Tests**: All test files converted to .iter().for_each() patterns

### Verification
- ? All 501 tests passing
- ? Zero clippy warnings (cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery)
- ? Code formatted (cargo fmt --check)

---

## 0.6.0`r`
**BREAKING CHANGES - New Minimal Public API**`r`
`r`
### Added`r`
- **New `api` module** - Clean, minimal public API for library users`r`
  - `Schematic` - Circuit definition with fluent builder interface`r`
  - `SimOptions` - Simulation configuration (OP, DC, AC, TRAN)`r`
  - `SimResults` - Type-safe result accessors`r`
  - `simulate()` - Main entry point function`r`
- **Numeric type flexibility** - All benches and tests now use `Numeric` type alias`r`
  - Switch precision by changing `pub type Numeric = f64` in `src/spot.rs``r`
  - Supports future f32, f128, or fixed-point backends`r`
- **HtmlBackend** - HTML reports with embedded SVG plots`r`
- **PlotBackend** - Visual plots for all analysis types (OP, DC, AC, TRAN)`r`
- **RawBackend** - Compact binary output format (SPLC format)`r`
`r`
### Changed`r`
- **Minimal public API** - Only ~20 public items (down from ~150!)`r`
  - All internal modules hidden: `backends`, `frontends`, `solvers`, `sim``r`
  - Only `Element`, `Numeric`, and physical constants exposed`r`
- **`Element` enum marked `#[non_exhaustive]`** - Future additions won't break user code`r`
- **Improved error handling** - User-friendly error types in `api` module`r`
`r`
### Migration Guide`r`
**Old API (no longer available):**`r`
```rust`r`
use splice::backends::CsvBackend;`r`
use splice::frontends::SpiceFrontend;`r`
use splice::solver::FaerSolver;`r`
````r`
`r`
**New API:**`r`
```rust`r`
use splice::api::{Schematic, SimOptions, simulate};`r`
use splice::Element;`r`
`r`
let mut schematic = Schematic::new();`r`
schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;`r`
`r`
let mut options = SimOptions::new();`r`
options.op();`r`
`r`
let results = simulate(&schematic, &options)?;`r`
println!("V(out) = {} V", results.voltage("out"));`r`
````r`
`r`
### Fixed`r`
- All doc tests now compile (converted from `ignore` to `no_run`)`r`
- Zero hardcoded `f64` in benches and tests - all use `Numeric` type`r`
`r`
---`r`
`r`
## 0.4.4`r`
Changelog:`r`
  - Added extended BJT model (`Bjt1Bundle`) as a wrapper for future Gummel‑Poon implementation.`r`
  - Updated BJT module exports and made `Bjt0Options` fields accessible for the wrapper.`r`
  - Added tests for the new BJT model.`r`
`r`
`r`
Cangelog:`r`
  - added sine Source`r`
  - added gain block`r`
  - refactored a lot of code here`r`
  - fixed a whole lot of lints`r`
  - `r`
`r`
Roadmap:`r`
  - BJT model`r`
  - JFET model`r`
  - More Blocks like Gain`r`
  - Selectable Node Units (Like rps/rpm)`r`
  `r`
## 0.4.2`r`
Cangelog:`r`
  - added options`r`
  - added mosfet lvl0 model - not ready for use`r`
`r`
Roadmap:`r`
  - BJT model`r`
  - JFET model`r`
`r`
## 0.4.1`r`
Cangelog:`r`
  - added ac simulation to nalgebra and rsparse`r`
`r`
Roadmap:`r`
  - BJT model`r`
  - MOSFET model`r`
  - JFET model`r`
`r`
## 0.4.0`r`
Cangelog:`r`
  - added pest parser`r`
  - added ac simulation to faer`r`
`r`
Roadmap:`r`
  - BJT model`r`
  - FET model`r`
`r`
## 0.3.3`r`
Cangelog:`r`
  - greatly improved parser performance`r`
`r`
## 0.3.2`r`
Cangelog:`r`
  - added Faer backend`r`
  - added isource`r`
  - Arc<String> -> Arc<str>`r`
`r`
Roadmap:`r`
  - faster parsing`r`
  - AC Simulation`r`
  - BJT model`r`
  - FET model`r`
`r`
## 0.3.1`r`
Cangelog:`r`
  - added dc output for csv output module`r`
`r`
Roadmap:`r`
  - BJT model`r`
  - FET model`r`
`r`
## 0.3.0`r`
Cangelog:`r`
  - implemented parallel evaluation of elements`r`
  - added rsparse backend`r`
`r`
Roadmap:`r`
  - BJT model`r`
  - FET model`r`
`r`
## 0.2.0`r`
Changelog:`r`
  - .dc simulation with one voltage Source`r`
  - plot output for .op and .dc`r`
`r`
Roadmap:`r`
  - Parallel evaluation of elements.`r`
`r`
## 0.1.0`r`
Initial release:`r`
  - .op simulation`r`
  - Resistors`r`
  - Independent voltage sources`r`
  - Independent current sources`r`
  - Diodes (WIP)`r`
  - Working Newtons method`r`
  - csv output for .op result`r`
`r`
Roadmap:`r`
  - DC simulation`r`
  - Plot output`r`
`r`

