# ToDos

**Last Updated:** 2026-12-07
**Status:** Open items are tracked below.

---

## ✅ Code Organisation: DONE (2026-12-03)

- [x] Make the data flow better visible in code:
  - Front-end produces data transformed via `From<frontend_data>` implementations
  - Applied to network loops (`src/frontends/network.rs`, `src/backends/network.rs`)
  - Applied to all levels of processing
  - Documented in the coding guidelines

**Evidence:**
- 23 `impl From<` and 17 `impl TryFrom<` implementations across the codebase
- Explicit transformation pipelines documented:
  - Frontend: `Input → Tokens → Elements → Variables → Simulation`
  - Backend: `Results → OutputData → Format → File/Network`
  - Solver: `Simulation → Input → [run] → Output → Results`

**Coding Guidelines (Data Flow Pattern):**
```rust
// Use From/Into traits for explicit data transformations
impl From<SourceData> for TargetData {
    fn from(source: SourceData) -> Self {
        // Explicit transformation logic
    }
}

// Pipeline pattern: Input → Transform → Transform → Output
// Each stage consumes previous stage's output
```

---

## ⚠️ Documentation

- [x] Module descriptions - DONE (`src/sim/mod.rs`, `src/models/mod.rs` included)
- [x] Integration method comparison guide - DONE (`doc/en/integration.md`)

---

## ⚠️ Refactor

- [x] Check if every f64 in the codebase is of `Numeric` type - DONE (no stray f64 literals in `src/`)
- [x] Refactor the codebase to a data-transformation pattern - DONE (`From`/`TryFrom` pipeline in place)

---

## 📋 Remaining Action Items

### High Priority
(none)

### Low Priority (Nice-to-have)
1. **Integration method guide** - ✅ DONE (`doc/en/integration.md`):
   comparison of numerical integration methods
   (Backward Euler, Trapezoidal, BDF/Gear, Forward Euler: stability vs. accuracy vs. cost)

---

## ✅ Completion Summary

- **Tests:** 770 unit + 5 integration + 32 doc tests passing, 2 ignored performance tests (as of 2026-12-06)
- **Build:** Passing
- **Docs:** Generated without errors

### Future Considerations
- Auto-extract module docs from Rust docstrings (tooling needed)
- Add more `Element` convenience methods (inductor, diode, mosfet, etc.)
- SPICE netlist parsing in library API (currently CLI-only)
- `src/sim/tests/options.rs` is orphaned: not declared anywhere; `src/sim/tests.rs`
  contains an inline `mod options_tests` with the same tests. Either wire the file
  via `mod options;` and drop the inline module, or delete the file.

---

## 🔍 Open Findings: `underscore-binding` check (2026-12-06)

`scripts/ci.py` now flags `_XYZ` identifiers: values that are deliberately
unused/discarded and a common hiding place for dropped functionality
(54 findings as of this entry; line numbers may drift). Triage list:

### High Priority (suspected dropped functionality)
- [x] `src/api.rs` - `reltol`, `abstol`, `maxiter` are no-op setters (`_tol`, `_iter` discarded)
- [x] `src/sim/dc.rs` - `_optional`: second DC sweep source is parsed but ignored
- [ ] `src/models/coupled_inductors/mod.rs` - computed node indices discarded (`_node0_idx1` ...)
- [x] `src/frontends/kicad.rs` - `_ccvs_branch` created then dropped
- [ ] `src/frontends/spice_parser_helpers.rs` - unused parser parameters (`_element_type`, `_element_name`, `_value_name`)

### Review
- [ ] `src/frontends/spice.rs`, `src/frontends/serde.rs` - unused `_variables` / `_var_map` parameters
- [ ] `src/models/bjt/spice.rs` - `_model` parsed then dropped
- [ ] Trait-mandated unused params (likely fine): `models/{gain,summer,inductor,integrator}/mod.rs`, `models/mod.rs`, `solver/{faer,faer_sparse}.rs`, `sim/integration/bdf.rs`
- [ ] Test-only bindings (replace with `_` or remove): `src/sim/tests.rs`, `src/tests/regression.rs`, `src/tests/lib_coverage.rs`, `src/frontends/tests/kicad_tests.rs`

### Already Fixed
- [x] `Element::resistor/capacitor/inductor/vsource` discarding `_node0` / `_node1`
- [x] `Sim::Dc` losing sweep parameter/values (DC export)
- [x] `src/models/bjt/bjt0.rs` - `_g_m` / `_g_mr` dead code removed

---

## 🔍 New Findings (2026-12-07)

- [ ] Triage the 862 missed mutants from the 2026-12-07 cargo-mutants run
  (3392 total; 1788 caught, 740 unviable, 2 timeout). Full list per file:
  `notes/missed-mutants.md`. Biggest clusters: `kicad.rs` (92), `plot.rs` (71),
  `ac.rs` (65), `bench_prelude.rs` (59), `autotune.rs` (41).

- [ ] `scripts/compare_circuits_extended.py` still generates invalid ngspice
  netlists: the `.model` line is first (ngspice treats it as the title),
  devices do not reference the model, and BJT lines use invalid syntax
  (`Q1 2 0 3 NPN_IS=1e-14 N=1`). Same bugs that were just fixed in
  `scripts/compare_circuits.py`.
- [ ] Edge-alternating 2D R/D mesh (every grid edge alternates resistor/diode)
  does not converge in Splice even at 4x4 nodes, independent of diode
  orientation, while ngspice solves it. Investigate Newton convergence on
  2D diode meshes. The comparison script uses the shunt-alternating grid
  instead, which converges.
- [ ] Accuracy plots only cover OP analyses (R, RD, Checkerboard). Add
  transient accuracy (RC ladder, Chessboard-RC) against ngspice.
- [ ] `cargo fmt --check` fails at HEAD on `src/sim/tests/mod.rs` and
  `src/sim/tests/options.rs` (left over from the test-split commit). Run
  `cargo fmt` and commit the formatting fix.
- [ ] Bump the crate version: `changelog.md` already has a 0.6.5 entry while
  `Cargo.toml` still says 0.6.4.

### RSHUNT / GMIN behaviour (2026-12-07)

RSHUNT is not per device: in every simulator checked it is a single shunt
from every node to ground. GMIN is the per-junction option.

| Simulator | Option | Default | Semantics |
|---|---|---|---|
| Splice | `rshunt` + `gmin` | 1e9 Ohm + 1e-12 S | one node-to-ground conductance `gmin + 1/rshunt` |
| ngspice | `rshunt` | none | resistor from each analog node to ground (XSPICE); `gmin` sits on nonlinear junctions |
| LTspice | `gshunt` | 0 | conductance from every node to ground (`rshunt` not recognized) |
| HSPICE | `gshunt` | 0 | conductance from each node to ground |
| PSpice | `gshunt` | 0 | conductance from every node to ground |
| T-Spice | `gshunt` | 0 | conductance between every node and ground |
| ISSPICE | `rshunt` | - | resistor from every node to ground |
| Proteus VSM | `rshunt` | 1e12 | from every voltage node to ground |
| SPICE OPUS | `rshunt` | undefined | shunt resistance from analog nodes to ground |
| Keysight ADS | `rshunt` | - | small resistor from each node to ground |

- [ ] Splice folds GMIN into the node-to-ground shunt, ngspice keeps GMIN on
  nonlinear devices only. Purely linear circuits therefore still differ after
  matching `rshunt` (visible in `notes/accuracy_comparison.png`).
- [ ] `.options` cannot be parsed by Splice at all: `CMD_OP` (`^".op"`)
  matches the `.op` prefix of `.options`, so `.options gmin=... rshunt=...`
  fails. Fix the pest grammar (word boundary or rule order).
- [ ] Decide whether Splice's node-to-ground GMIN semantics should match
  ngspice (GMIN per nonlinear junction), or be documented as intentional.
