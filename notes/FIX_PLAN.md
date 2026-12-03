# Fix Plan - Remaining TODO Items

**Created:** 2026-12-03  
**Total Estimated Time:** ~50 minutes  
**Priority:** Low (all items are nice-to-have)

---

## 📋 Overview

| # | Task | File(s) | Time | Priority |
|---|------|---------|------|----------|
| 1 | Fix f64 literal | `sim/newton_armijo.rs` | 5 min | Low |
| 2 | Add module docs | `sim/mod.rs`, `models/mod.rs` | 15 min | Low |
| 3 | Integration method guide | `docs/integration.md` | 30 min | Low |

---

## 🔧 Task 1: Fix f64 Literal

### Problem
```rust
// src/sim/newton_armijo.rs:266
let alpha = 1.0_f64;  // Hardcoded type
```

### Solution
```rust
// Use Numeric type alias
let alpha = Numeric::ONE;  // or 1.0 as Numeric
```

### Steps
1. Open `src/sim/newton_armijo.rs`
2. Navigate to line 266
3. Replace `1.0_f64` with `Numeric::ONE`
4. Verify imports include `Numeric` (from `crate::spot::*`)
5. Run `cargo build` to verify compilation
6. Run `cargo test` to verify no regressions

### Files to Modify
- `src/sim/newton_armijo.rs` (1 line)

### Verification
```bash
cargo build --lib
cargo test --lib
grep -n "f64" src/sim/newton_armijo.rs  # Should find none (except comments)
```

---

## 📝 Task 2: Add Module Documentation

### Problem
Two modules lack module-level documentation (`//!` comments):
- `src/sim/mod.rs`
- `src/models/mod.rs`

### Solution
Add comprehensive module-level doc comments that explain:
- Purpose of the module
- Key types and their roles
- How it fits in the data flow
- Usage examples (if applicable)

### Steps

#### 2a: Document `src/sim/mod.rs`

Add at the top of the file:
```rust
//! Simulation engine and control structures.
//!
//! This module contains the core simulation logic that orchestrates the
//! numerical solution of circuit equations. It manages the simulation
//! state, time stepping, and convergence checking.
//!
//! # Data Flow
//!
//! ```text
//! Simulation (circuit + options)
//!   ↓
//! Simulator::new() → Newton-Raphson loop
//!   ↓
//! Solver (linear system)
//!   ↓
//! Convergence check
//!   ↓
//! SimulationResults
//! ```
//!
//! # Key Types
//!
//! - [`Simulation`] - Circuit description with simulation parameters
//! - [`Simulator`] - Main simulation controller
//! - [`SimulationResults`] - Output data container
//!
//! # Example
//!
//! ```no_run
//! use splice::sim::{Simulation, Simulator};
//! use splice::solver::FaerSolver;
//!
//! let sim = Simulation::new(circuit, options);
//! let mut simulator = Simulator::<FaerSolver>::from(sim);
//! let results = simulator.run()?;
//! ```
//!
//! # Integration Methods
//!
//! The simulator supports multiple numerical integration methods:
//!
//! - **Backward Euler** - First-order, very stable, dissipative
//! - **Trapezoidal** - Second-order, accurate, can oscillate
//! - **BDF (Gear)** - Higher-order, good for stiff systems
//!
//! See the [integration method guide](../notes/integration.md) for detailed comparison.
```

#### 2b: Document `src/models/mod.rs`

Add at the top of the file:
```rust
//! Circuit element models and component definitions.
//!
//! This module defines all supported circuit elements, from passive
//! components (resistors, capacitors, inductors) to active devices
//! (diodes, MOSFETs, BJTs) and controlled sources.
//!
//! # Data Flow
//!
//! ```text
//! Element (component definition)
//!   ↓
//! stamp() → Network contributions
//!   ↓
//! System matrix (G, C, B, D, x, f)
//!   ↓
//! Solver
//! ```
//!
//! # Element Types
//!
//! ## Passive Components
//! - [`ResistorBundle`] - Linear resistor
//! - [`CapacitorBundle`] - Linear capacitor
//! - [`InductorBundle`] - Linear inductor
//! - [`CoupledInductorsBundle`] - Mutually coupled inductors
//!
//! ## Semiconductor Devices
//! - [`DiodeBundle`] - PN junction diode
//! - [`Mos0Bundle`] - MOSFET level 0 (simplified)
//! - [`Bjt0Bundle`] - BJT Gummel-Poon (simplified)
//! - [`Bjt1Bundle`] - BJT extended model
//!
//! ## Sources
//! - [`VSourceBundle`] - DC voltage source
//! - [`VSourceSinBundle`] - Sinusoidal voltage source
//! - [`VSourceStepBundle`] - Step voltage source
//! - [`VSourcePulseBundle`] - Pulse voltage source
//! - [`ISourceBundle`] - Current sources (same variants)
//!
//! ## Controlled Sources
//! - [`VCVSBundle`] - Voltage-controlled voltage source
//! - [`VCCSBundle`] - Voltage-controlled current source
//! - [`CCVSBundle`] - Current-controlled voltage source
//! - [`CCCSBundle`] - Current-controlled current source
//!
//! ## Functional Blocks
//! - [`GainBundle`] - Signal amplification
//! - [`IntegratorBundle`] - Continuous integration
//! - [`SummerBundle`] - Signal summation
//!
//! # Element Trait
//!
//! All elements implement the [`Element`] trait which provides:
//! - `stamp()` - Contribute to system matrices
//! - `init()` - Initialize element state
//! - `update()` - Update for new time step
//!
//! # Creating Elements
//!
//! Use the convenience methods on the [`Element`] enum:
//!
//! ```rust
//! use splice::Element;
//!
//! let r = Element::resistor("R1", "in", "out", 1000.0);
//! let c = Element::capacitor("C1", "out", "gnd", 1e-6);
//! let v = Element::vsource("V1", "gnd", "in", 5.0);
//! ```
//!
//! Or construct directly:
//!
//! ```rust
//! use splice::models::{Element, resistor::ResistorBundle};
//!
//! let r = Element::Resistor(ResistorBundle {
//!     name: "R1".to_string(),
//!     node0: "in".to_string(),
//!     node1: "out".to_string(),
//!     value: 1000.0,
//! });
//! ```
//!
//! # Note on `#[non_exhaustive]`
//!
//! The [`Element`] enum is marked `#[non_exhaustive]` to allow adding
//! new element types without breaking user code. When matching on
//! `Element`, always include a wildcard arm:
//!
//! ```rust
//! match element {
//!     Element::Resistor(r) => { /* ... */ }
//!     Element::Capacitor(c) => { /* ... */ }
//!     _ => { /* Handle other or future types */ }
//! }
//! ```
```

### Files to Modify
- `src/sim/mod.rs` (add ~40 lines of docs)
- `src/models/mod.rs` (add ~80 lines of docs)

### Verification
```bash
cargo doc --no-deps
# Check generated docs look correct
```

---

## 📚 Task 3: Integration Method Comparison Guide

### Problem
Users need guidance on choosing the right integration method for their simulation.

### Solution
Create a comprehensive guide comparing integration methods.

### Steps
1. Create `docs/integration.md` (or `notes/integration.md`)
2. Cover all supported methods
3. Include trade-offs and recommendations
4. Add examples

### Outline

```markdown
# Integration Method Comparison Guide

## Overview

Splice supports multiple numerical integration methods for transient analysis.
Each has different characteristics for stability, accuracy, and computational cost.

## Supported Methods

### Backward Euler (BE)

**Order:** 1st  
**Stability:** A-stable (unconditionally stable)  
**Accuracy:** Low (large numerical damping)  
**Cost:** Low (simple formula)

**Best for:**
- Stiff circuits
- Initial debugging
- When stability is more important than accuracy

**Avoid when:**
- High accuracy needed
- Oscillatory behavior important

**Formula:**
```
v[n+1] = v[n] + h * dv/dt[n+1]
```

### Trapezoidal (TRAP)

**Order:** 2nd  
**Stability:** A-stable  
**Accuracy:** High (no numerical damping)  
**Cost:** Low

**Best for:**
- Most general-purpose simulations
- When accuracy is important
- Non-stiff circuits

**Avoid when:**
- Very stiff circuits (can oscillate)
- Discontinuous inputs (ringing)

**Formula:**
```
v[n+1] = v[n] + (h/2) * (dv/dt[n] + dv/dt[n+1])
```

### Backward Differentiation Formula (BDF/Gear)

**Order:** 1st to 6th (adaptive)  
**Stability:** Stiffly stable  
**Accuracy:** High (adjustable order)  
**Cost:** Medium-High (more complex)

**Best for:**
- Very stiff circuits
- Wide time-scale separation
- Production simulations

**Avoid when:**
- Simple circuits (overkill)
- Computational resources limited

**Formula (1st order = Backward Euler):**
```
v[n+1] = sum(a_i * v[n-i]) + h * b * dv/dt[n+1]
```

### Forward Euler (FE)

**Order:** 1st  
**Stability:** Conditionally stable (small step required)  
**Accuracy:** Low  
**Cost:** Lowest

**Best for:**
- Educational purposes
- Very simple circuits
- When explicit method needed

**Avoid when:**
- Stiff circuits (unstable)
- Production use (too restrictive)

**Formula:**
```
v[n+1] = v[n] + h * dv/dt[n]
```

## Comparison Table

| Method | Order | Stability | Accuracy | Cost | Recommended |
|--------|-------|-----------|----------|------|-------------|
| Backward Euler | 1 | A-stable | Low | Low | ✅ Stiff circuits |
| Trapezoidal | 2 | A-stable | High | Low | ✅ General purpose |
| BDF (Gear) | 1-6 | Stiff | High | Medium | ✅ Very stiff |
| Forward Euler | 1 | Conditional | Low | Lowest | ❌ Avoid |

## Recommendations

### Default Choice
**Use Trapezoidal** for most simulations. It offers the best balance of accuracy and speed.

### When to Switch

**Switch to Backward Euler if:**
- Simulation fails to converge
- Circuit is very stiff
- You see oscillations in results

**Switch to BDF if:**
- Circuit has widely separated time constants
- Trapezoidal oscillates
- You need higher accuracy

**Never use Forward Euler** for production simulations.

## Examples

### RC Circuit (Simple)
```rust
use splice::api::{SimOptions, IntegrationMethod};

let mut options = SimOptions::new();
options
    .tran(1e-6, 1e-3)
    .integration_method(IntegrationMethod::Trapezoidal);  // ✅ Default choice
```

### Stiff RLC Circuit
```rust
let mut options = SimOptions::new();
options
    .tran(1e-9, 1e-6)
    .integration_method(IntegrationMethod::Gear);  // ✅ Handles stiffness
```

### Debugging Convergence Issues
```rust
let mut options = SimOptions::new();
options
    .tran(1e-6, 1e-3)
    .integration_method(IntegrationMethod::BackwardEuler);  // ✅ Most stable
```

## Implementation Details

### In Splice

Integration methods are implemented in:
- `src/sim/integrator.rs` - Core integration logic
- `src/sim/newton_armijo.rs` - Convergence control

The integrator computes companion models for energy storage elements:
- Capacitors: `i = C * dv/dt` → discretized
- Inductors: `v = L * di/dt` → discretized

### Adaptive Time Step

Splice uses adaptive time step control based on:
- Local truncation error estimate
- Convergence rate of Newton-Raphson
- Rate of change of solution

See `src/sim/timestep_control.rs` for details.

## References

- [SPICE2: A Computer Program to Simulate Semiconductor Circuits](https://www2.eecs.berkeley.edu/Pubs/TechRpts//1975/ERL-m-520.pdf)
- [The SPICE Book by Andrei Vladimirescu](https://www.wiley.com/en-us/The+SPICE+Book%3A+2nd+Edition-p-9780471609261)
- [Numerical Methods for Ordinary Differential Equations](https://mitpress.mit.edu/books/numerical-methods-ordinary-differential-equations)
```

### Files to Create
- `docs/integration.md` (~200 lines)

### Verification
```bash
# Check file exists
ls -la docs/integration.md

# Check links work
grep -n "integration" README.md API_GUIDE.md
```

---

## 📊 Execution Order

### Recommended Sequence

1. **Task 1** (5 min) - Quick win, fixes the f64 literal
2. **Task 2** (15 min) - Improves documentation
3. **Task 3** (30 min) - Comprehensive guide (optional)

### Alternative: All at Once
```bash
# Do everything in one session (~50 min)
# Commit after each task
```

---

## ✅ Completion Criteria

### Task 1
- [ ] `1.0_f64` replaced with `Numeric::ONE`
- [ ] Code compiles
- [ ] Tests pass

### Task 2
- [ ] `src/sim/mod.rs` has module-level docs
- [ ] `src/models/mod.rs` has module-level docs
- [ ] `cargo doc` generates without warnings

### Task 3
- [ ] `docs/integration.md` created
- [ ] All methods documented
- [ ] Examples provided
- [ ] Linked from README or API_GUIDE

---

## 🎯 Next Steps

**Choose one:**

**A)** Execute all tasks now (~50 min)  
**B)** Execute Task 1 only (~5 min)  
**C)** Execute Tasks 1+2 (~20 min)  
**D)** Skip all (low priority)

**Your call!** 🚀
