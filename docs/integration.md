# Integration Method Comparison Guide

This guide provides a comprehensive comparison of numerical integration methods available in Splice for transient circuit simulation.

## Overview

Transient simulation solves the differential equations that describe circuit behavior over time. Splice supports four integration methods:

- **Backward Euler (BE)** - First-order implicit, L-stable
- **Trapezoidal (TRAP)** - Second-order implicit, A-stable
- **Backward Differentiation Formula (BDF)** - Multi-step implicit, higher-order
- **Forward Euler (FE)** - First-order explicit, conditionally stable

Each method makes different trade-offs between accuracy, stability, computational cost, and numerical damping.

---

## Method Details

### Backward Euler (BE)

**Default method in Splice**

#### Properties
- **Order**: 1 (first-order accuracy)
- **Stability**: L-stable (unconditionally stable with numerical damping)
- **Type**: Implicit (requires matrix solution)
- **Steps**: Single-step (only needs current state)

#### Formula
For a capacitor: `I = C · dV/dt`

Discretized:
```
G_eq = C / Δt
I_hist = G_eq · V_prev
```

For an inductor: `V = L · dI/dt`

Discretized:
```
G_eq = Δt / L
I_hist = G_eq · I_prev
```

#### Accuracy
- Global error: O(Δt)
- Local truncation error: O(Δt²)
- First-order convergence

#### Stability
- **L-stable**: Unconditionally stable for all Δt
- Provides numerical damping that suppresses high-frequency oscillations
- Can overdamp fast transients, reducing accuracy

#### Computational Cost
- **Low**: Single-step method, minimal history storage
- One matrix solve per timestep
- No history management overhead

#### Best For
- ✅ Default choice for most circuits
- ✅ Stiff circuits with widely separated time constants
- ✅ Circuits with switching events (damps ringing)
- ✅ Initial debugging and convergence problems
- ✅ Digital circuits with sharp edges

#### Avoid When
- ❌ High accuracy required for smooth waveforms
- ❌ Energy conservation critical (dissipates energy artificially)
- ❌ Oscillatory circuits where damping is undesirable

---

### Trapezoidal (TRAP)

**Most accurate for smooth waveforms**

#### Properties
- **Order**: 2 (second-order accuracy)
- **Stability**: A-stable (unconditionally stable, no damping)
- **Type**: Implicit (requires matrix solution)
- **Steps**: Single-step (only needs current state)

#### Formula
Trapezoidal rule averages derivatives at t and t+Δt:

For a capacitor:
```
G_eq = 2C / Δt
I_hist = (2C / Δt) · V_prev + I_prev
```

For an inductor:
```
G_eq = 2Δt / L
I_hist = (2Δt / L) · I_prev + V_prev
```

#### Accuracy
- Global error: O(Δt²)
- Local truncation error: O(Δt³)
- Second-order convergence (4× more accurate than BE for same Δt)

#### Stability
- **A-stable**: Unconditionally stable for all Δt
- **No numerical damping**: Preserves oscillations
- Can exhibit "trapezoidal ringing" for discontinuous inputs

#### Computational Cost
- **Low**: Single-step method, minimal history storage
- One matrix solve per timestep
- Slightly more complex history terms than BE

#### Best For
- ✅ High-accuracy analog circuits
- ✅ Smooth waveforms (sine waves, gradual transients)
- ✅ Energy-conserving systems
- ✅ RF and filter simulations
- ✅ When BE is too dissipative

#### Avoid When
- ❌ Circuits with switching events (causes ringing)
- ❌ Digital circuits with sharp edges
- ❌ Stiff circuits where BE converges better
- ❌ Initial convergence problems

---

### Backward Differentiation Formula (BDF)

**Higher-order accuracy for stiff circuits**

#### Properties
- **Order**: 1 to 6 (configurable, typically 2-3)
- **Stability**: A-stable for orders 1-2, stiffly stable for higher orders
- **Type**: Implicit (requires matrix solution)
- **Steps**: Multi-step (needs k previous states for order k)

#### Formula
BDF-k formula:
```
Σ(αᵢ · y(t-i·Δt)) = β · Δt · f(t, y(t))
```

BDF coefficients (α values):
- **BDF1**: [1, -1] (equivalent to Backward Euler)
- **BDF2**: [4/3, -1/3, -1]
- **BDF3**: [18/11, -9/11, 2/11, -1]
- Higher orders available but rarely used

For a capacitor (BDF2):
```
G_eq = (4/3) · C / Δt
I_hist = contribution from V(t) and V(t-Δt)
```

#### Accuracy
- Global error: O(Δtᵏ) for order k
- BDF2: 4× more accurate than BE
- BDF3: 8× more accurate than BE (theoretical)

#### Stability
- **BDF1**: L-stable (same as Backward Euler)
- **BDF2**: A-stable (good stability)
- **BDF3+**: Stiffly stable but not A-stable
- Higher orders less stable, more oscillatory

#### Computational Cost
- **Medium**: Multi-step method requires history management
- One matrix solve per timestep
- History storage: k values per energy element
- Startup requires special handling (use BE for first k steps)

#### Best For
- ✅ Stiff circuits requiring higher accuracy
- ✅ Long transient simulations where accuracy accumulates
- ✅ Precision analog circuits
- ✅ When TRAP has convergence issues
- ✅ BDF2: Good balance of accuracy and stability

#### Avoid When
- ❌ Short simulations (startup overhead dominates)
- ❌ Circuits with frequent discontinuities
- ❌ Memory-constrained environments (history storage)
- ❌ BDF4+ (rarely justified, stability issues)

---

### Forward Euler (FE)

**Explicit method for special cases**

#### Properties
- **Order**: 1 (first-order accuracy)
- **Stability**: Conditionally stable (Δt must be small)
- **Type**: Explicit (no matrix solve for energy elements)
- **Steps**: Single-step (only needs current state)

#### Formula
Forward difference approximation:

For a capacitor:
```
V(t+Δt) = V(t) + (Δt/C) · I(t)
```

For an inductor:
```
I(t+Δt) = I(t) + (Δt/L) · V(t)
```

#### Accuracy
- Global error: O(Δt)
- Local truncation error: O(Δt²)
- Same order as Backward Euler, but less stable

#### Stability
- **Conditionally stable**: Δt must satisfy stability criterion
- For RC circuits: Δt < 2RC
- For LC circuits: Δt < 2√(LC) (very restrictive)
- Unstable for stiff circuits

#### Computational Cost
- **Very low**: No matrix solve for energy elements
- Explicit update is O(1) per element
- But requires much smaller Δt, so more steps needed

#### Best For
- ✅ Educational purposes (simplest method)
- ✅ Real-time simulation with fixed small Δt
- ✅ Non-stiff circuits with slow dynamics
- ✅ Debugging (simplest to understand)

#### Avoid When
- ❌ Stiff circuits (will be unstable)
- ❌ Circuits with small time constants
- ❌ Production simulations (inefficient)
- ❌ LC or RLC circuits (very restrictive Δt)

---

## Comparison Table

| Method | Order | Stability | Accuracy | Cost | History | Recommended |
|--------|-------|-----------|----------|------|---------|-------------|
| **Backward Euler** | 1 | L-stable | Low | Low | None | ✅ Default |
| **Trapezoidal** | 2 | A-stable | High | Low | None | ✅ Analog |
| **BDF2** | 2 | A-stable | High | Medium | 2 steps | ⚠️ Stiff |
| **BDF3** | 3 | Stiff | Very High | Medium | 3 steps | ⚠️ Special |
| **Forward Euler** | 1 | Conditional | Low | Very Low | None | ❌ Avoid |

**Stability Types:**
- **L-stable**: Unconditionally stable with numerical damping (best for stiff)
- **A-stable**: Unconditionally stable, no damping (best for accuracy)
- **Stiffly stable**: Stable for stiff problems, limited stability region
- **Conditional**: Stable only if Δt is small enough

---

## Recommendations

### Default Choice

**Start with Backward Euler** for all simulations. It provides:
- Robust convergence
- Good enough accuracy for most purposes
- Numerical damping that helps with switching circuits
- Minimal computational overhead

### When to Switch

**Switch to Trapezoidal when:**
- BE shows excessive damping of oscillations
- High accuracy required for smooth waveforms
- Simulating filters or RF circuits
- Energy conservation is important

**Switch to BDF2 when:**
- TRAP has convergence issues
- Higher accuracy needed for stiff circuits
- Long simulations where error accumulation matters

**Use Forward Euler only for:**
- Educational demonstrations
- Very simple circuits with known stability margins

### Troubleshooting Guide

| Symptom | Likely Cause | Solution |
|---------|--------------|----------|
| Oscillations don't decay | BE too dissipative | Try TRAP |
| Ringing at switching edges | TRAP ringing | Switch to BE |
| Simulation diverges | Method unstable | Use BE or reduce Δt |
| Inaccurate steady-state | Low order method | Try TRAP or BDF2 |
| Slow convergence | Stiff circuit | Use BE or BDF2 |

---

## Examples

### RC Circuit Step Response

```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

// RC circuit: 1kΩ, 1µF, τ = 1ms
let mut schematic = Schematic::new();
schematic
    .add_element(Element::vsource_step("V1", "gnd", "in", 0.0, 5.0, 1e-6))?
    .add_element(Element::resistor("R1", "in", "out", 1000.0))?
    .add_element(Element::capacitor("C1", "out", "gnd", 1e-6))?;

// Default: Backward Euler
let mut options_be = SimOptions::new();
options_be.tran(1e-5, 5e-3);
let results_be = simulate(&schematic, &options_be)?;

// Trapezoidal for higher accuracy
let mut options_trap = SimOptions::new();
options_trap
    .tran(1e-5, 5e-3)
    .integration_method(splice::sim::IntegrationMethod::Trapezoidal);
let results_trap = simulate(&schematic, &options_trap)?;

// Compare: TRAP will show slightly faster rise (less damping)
```

### Stiff RLC Circuit

```rust
// Stiff RLC: R=1Ω, L=1mH, C=1µF
// Time constants: τ_L = L/R = 1ms, τ_C = RC = 1µs
// Stiffness ratio: 1000:1

let mut schematic = Schematic::new();
schematic
    .add_element(Element::vsource_step("V1", "gnd", "in", 0.0, 5.0, 1e-9))?
    .add_element(Element::resistor("R1", "in", "out", 1.0))?
    .add_element(Element::inductor("L1", "out", "n1", 1e-3))?
    .add_element(Element::capacitor("C1", "n1", "gnd", 1e-6))?;

// Backward Euler handles stiffness well
let mut options = SimOptions::new();
options.tran(1e-7, 10e-3); // Small Δt for fast dynamics
let results = simulate(&schematic, &options)?;

// BDF2 would also work well and be more accurate
```

### Debugging Non-Convergence

```rust
// If simulation doesn't converge:

// 1. Start with Backward Euler (most robust)
let mut options = SimOptions::new();
options
    .tran(1e-6, 1e-3)
    .integration_method(splice::sim::IntegrationMethod::BackwardEuler)
    .reltol(1e-3); // Relax tolerance initially

// 2. If still failing, reduce timestep
options.tran(1e-7, 1e-3); // 10× smaller

// 3. Once converging, switch to TRAP for accuracy
options.integration_method(splice::sim::IntegrationMethod::Trapezoidal);
```

---

## Implementation Details

### Location in Codebase

Integration methods are implemented in:
- `src/sim/integration/mod.rs` - Trait definitions
- `src/sim/integration/backward_euler.rs` - BE implementation
- `src/sim/integration/trapezoidal.rs` - TRAP implementation
- `src/sim/integration/bdf.rs` - BDF implementation
- `src/sim/integration/forward_euler.rs` - FE implementation

### IntegrationMethod Trait

All methods implement the `IntegrationMethod` trait:

```rust
pub trait IntegrationMethod {
    fn name(&self) -> &str;
    fn delta_t(&self) -> Numeric;
    fn capacitor_equivalent_conductance(&self, capacitance: Numeric) -> Numeric;
    fn inductor_equivalent_conductance(&self, inductance: Numeric) -> Numeric;
    fn capacitor_history_current(&self, capacitance: Numeric, previous_voltage: Numeric) -> Numeric;
    fn inductor_history_current(&self, inductance: Numeric, previous_current: Numeric) -> Numeric;
    fn is_implicit(&self) -> bool;
    fn order(&self) -> IntegrationOrder;
    fn is_multistep(&self) -> bool;
}
```

### Adaptive Timestep

Splice supports adaptive timestep control (see `src/sim/mod.rs::adjust_timestep`):
- Monitors solution change between steps
- Increases Δt when solution is smooth
- Decreases Δt near discontinuities
- Works with all integration methods

### History Management

Multi-step methods (BDF) require history management:
- History stored per energy element (C, L)
- BDF-k needs k previous values
- History initialized with BE for startup
- History cleared between simulations

---

## References

1. **SPICE2**: L.W. Nagel, "SPICE2: A Computer Program to Simulate Semiconductor Circuits," UC Berkeley, 1975.
2. **The SPICE Book**: Andrei Vladimirescu, "The SPICE Book," 2nd ed., Wiley, 1994.
3. **Numerical Recipes**: Press et al., "Numerical Recipes: The Art of Scientific Computing," 3rd ed., Cambridge, 2007.
4. **Circuit Simulation**: F. N. Najm, "Circuit Simulation," Wiley-IEEE Press, 2010.
5. **Modified Nodal Analysis**: C.W. Ho et al., "The Modified Nodal Approach to Network Analysis," IEEE Trans. Circuits Syst., 1975.

---

## Summary

| Goal | Recommended Method |
|------|-------------------|
| **Default / General purpose** | Backward Euler |
| **High accuracy (smooth)** | Trapezoidal |
| **Stiff circuits** | Backward Euler or BDF2 |
| **Switching circuits** | Backward Euler |
| **Energy conservation** | Trapezoidal |
| **Educational** | Forward Euler |

**Rule of thumb:** Start with Backward Euler. Switch to Trapezoidal if you need more accuracy and BE is too dissipative. Use BDF2 for stiff circuits requiring high accuracy. Avoid Forward Euler except for learning.
