# Integration Methods in Splice

Transient analysis turns the differential equations of a circuit into a
sequence of algebraic systems, one per time step. The integration method
decides how the time derivative is approximated, and therefore how accurate,
stable, and expensive each step is.

All methods live in `src/sim/integration/` behind the `IntegrationMethod`
trait (single-step) and `MultiStepMethod` (history-based methods).

## How to select a method

| Entry point | Values |
|---|---|
| Library API `SimOptions::integration_method` | `BackwardEuler`, `Trapezoidal`, `ForwardEuler`, `Gear` (BDF2) |
| YAML/JSON frontend `integration_method` option | `"be"`/`"backward_euler"`, `"trapezoidal"`, `"forward_euler"`, `"gear"`/`"bdf"` |
| Default (nothing specified) | Backward Euler (`src/sim/options.rs`) |

```rust
let mut options = SimOptions::new();
options.integration_method(IntegrationMethod::Trapezoidal);
```

## Companion models

For a capacitor `I = C·dV/dt` and an inductor `V = L·dI/dt`, each method
produces an equivalent conductance `G_eq` and a history current that is moved
to the right-hand side.

| Method | Capacitor `G_eq` | Inductor `G_eq` | History term |
|---|---|---|---|
| Backward Euler | `C/Δt` | `Δt/L` | `G_eq · previous value` |
| Forward Euler | `C/Δt` | `Δt/L` | `G_eq · previous value` |
| Trapezoidal | `2C/Δt` | `2Δt/L` | `G_eq · previous value` |
| BDF-k | `α₀·C/Δt` | `α₀·Δt/L` | `Σ -αᵢ/α₀ · historyᵢ` |

`α₀..αₖ` are the BDF coefficients (see `BDF::bdf_coefficients`).

## Comparison

| Method | Order | Implicit | Stability | Cost per step | Damping |
|---|---|---|---|---|---|
| Backward Euler | 1 | yes | A-stable, L-stable | 1 solve | strong |
| Trapezoidal | 2 | yes | A-stable, not L-stable | 1 solve | weak (can ring) |
| Forward Euler | 1 | no | conditionally stable | no solve | none |
| BDF-1 | 1 | yes | same as Backward Euler | 1 solve | strong |
| BDF-2 | 2 | yes | A-stable | 1 solve | moderate |
| BDF-3..6 | 3–6 | yes | stiffly stable only | 1 solve | weak |

## Method notes

- **Backward Euler** (`backward_euler.rs`) is the default. It is the most
  robust choice: unconditional stability and heavy damping of fast modes make
  it forgiving with switching circuits and nonlinear devices, at the price of
  first-order accuracy (numerical diffusion on smooth waveforms).
- **Trapezoidal** (`trapezoidal.rs`) is second order and conserves energy
  better, which is exactly what makes it prone to ringing on stiff or
  discontinuous problems. Use it for smooth analog waveforms, not for ideal
  switches.
- **Forward Euler** (`forward_euler.rs`) is explicit: stable only while
  `Δt` is small relative to the fastest time constant. It is useful as a
  reference and for cheap steps, not for stiff circuits.
- **BDF / Gear** (`bdf.rs`) is the SPICE workhorse for high accuracy on stiff
  systems. Higher orders need several consistent history points to start; the
  first steps should run with a lower order. Orders above 2 are *stiffly
  stable*, not A-stable, so low-order methods are safer around
  discontinuities.

## Practical guidance

1. Start with **Backward Euler**; it is the default for a reason.
2. Switch to **Trapezoidal** when the waveform is smooth and accuracy matters
   more than robustness.
3. Use **BDF2** for stiff circuits that need better accuracy than Backward
   Euler but still behave well.
4. If a transient simulation oscillates unphysically, reduce the step or step
   down the order - adaptive step control (`ADAPTIVE_*` in `src/spot.rs`)
   reacts to local error, not to instability.
