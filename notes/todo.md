# ToDos:

**Last Updated:** 2026-12-03  
**Status:** 2/3 categories complete, 3 minor items remaining

---

## ✅ Code Organisation: **DONE** (2026-12-03)

- [x] Make the data flow better visible in code:
  - ✅ Front-end produces data transformed via `From<frontend_data>` implementations
  - ✅ Applied to network loops (`src/frontends/network.rs`, `src/backends/network.rs`)
  - ✅ Applied to all levels of processing
  - ✅ Documented in coding guidelines below

**Evidence:**
- 19 `impl From<` implementations across codebase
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

## ⚠️ Documentation: **90% COMPLETE**

- [ ] Module descriptions (nice-to-have, low priority)
  - ⚠️ Missing: `src/sim/mod.rs`, `src/models/mod.rs`
  - ✅ Present: `api`, `frontends`, `backends`, `solver`, `lib`
  - Could extract from Rust docstrings automatically

- [ ] Integration method comparison (nice-to-have, low priority)
  - Compare: Backward Euler, Trapezoidal, BDF, Gear
  - Trade-offs: Stability vs. accuracy vs. computational cost
  - Could be added to element docs or separate guide

---

## ⚠️ Refactor: **95% COMPLETE**

- [x] Check if every f64 in the Codebase is of Numeric Type
  - ✅ `Numeric` type alias defined in `src/spot.rs`
  - ✅ All benches and tests use `Numeric`
  - ✅ External crate boundaries documented (plotters requires f64)
  - ⚠️ **1 remaining:** `src/sim/newton_armijo.rs:266` - uses `1.0_f64`

- [x] Refactor the Codebase to a data-transformation pattern
  - ✅ Implemented via `From` traits (19 implementations)
  - ✅ Pipeline pattern documented in frontends/backends/solver

---

## 📋 Remaining Action Items

### High Priority
(none)

### Low Priority (Nice-to-have)
1. **Fix 1 f64 literal** - `src/sim/newton_armijo.rs:266` → `Numeric::ONE` (5 min)
2. **Add module docs** - `src/sim/mod.rs`, `src/models/mod.rs` (15 min)
3. **Integration method guide** - Comparison of numerical integration methods (30 min)

### Future Considerations
- Auto-extract module docs from Rust docstrings (tooling needed)
- Add more `Element` convenience methods (inductor, diode, mosfet, etc.)
- SPICE netlist parsing in library API (currently CLI-only)

