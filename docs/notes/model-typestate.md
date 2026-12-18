# Model typestate

Every element declares what its resolved model is *capable of* contributing
to an analysis, and every analysis asks only for the capabilities it needs.
The kind is a property of the model data (inline parameters or model card),
never of the analysis: a capacitor is reactive whether or not the current run
is an operating point - the OP simply never asks for its reactive stamp.

## The four kinds

`ModelKind` (`src/models/model_kind.rs`):

| Kind | Meaning |
|------|---------|
| `Linear` | Constant stamps only: assemble once. |
| `LinearReactive` | Constant stamps plus stamps that change with frequency or time step. |
| `Nonlinear` | Constant stamps plus stamps that depend on the solution. |
| `NonlinearReactive` | All three. |

Capability tests are `kind.is_nonlinear()` and `kind.is_reactive()`.

## Resolution

`Element::model_kind()` (`src/models/mod.rs`) classifies every device in one
exhaustive match - a new device must state its capabilities there. The kind is
resolved once per circuit in the Simulator construction
(`TryFrom<PreparedSimulation>`, `src/sim/mod.rs`), after model cards and
temperature are applied, into the Simulator-side `model_kinds` vector
parallel to `elements`.

Resolution returns `Result`: `validate_model_kind` rejects an element whose
model stamps a companion (frequency/time-dependent) contribution while being
classified as non-reactive - an assembly loop would silently drop it. The
error is `SimulatorError::ModelKindMismatch`, reported before any simulation
runs; the hot loops then run unchecked.

## Assembly routing

| Kind | Constant base | DC companion (OP/DC) | Per Newton | Per frequency (AC) | Per step (TRAN) |
|---|---|---|---|---|---|
| `Linear` | yes | - | - | - | - |
| `LinearReactive` | yes | yes | - | yes | yes |
| `Nonlinear` | yes | - | yes | - | - |
| `NonlinearReactive` | yes | yes | yes | yes | yes |

- **OP/DC**: the DC base (constant + DC companion) is assembled once per
  Newton solve; only nonlinear elements stamp the per-iteration delta.
- **AC**: the frequency-independent base is assembled once per sweep
  (`assemble_ac_into`), then each frequency point stamps only reactive
  elements (`stamp_ac_reactive`) on top and truncates back with
  `LinearSystem::mark`/`truncate`.
- **TRAN**: the constant stamps are assembled once per run, each timestep
  appends its time-variant companion stamps, and the Newton loop adds the
  nonlinear deltas.

## Benchmark

`rd-ladder-1k.cir` (1001 elements), dev profile (`opt-level 1`,
dependencies 3), same machine, `main` vs `feat/model-typestate`:

| Analysis | Deck | main | typestate | Speedup |
|----------|------|------|-----------|---------|
| AC | `.ac dec 1000 10 1meg` (5000 points) | 716 ms | 460 ms | **1.56x** |
| TRAN | `.tran 1u 0.1m` | 223 ms | 182 ms | **1.22x** |
| OP | `.op` | 117 ms | 121 ms | 0.97x (noise) |

AC and OP were measured 2026-12-17, TRAN best-of-3 on 2026-12-18 (single
shot 2026-12-17: 216 ms -> 281 ms, not reproducible - both builds emit the
same 102 rows, so the adaptive stepping is identical).

- AC: the gain grows with the number of frequency points and the share of
  non-reactive elements - the sweep does one solve per point either way, but
  only stamps what changes.
- TRAN: the constant stamps are assembled once per run instead of once per
  timestep; every step still stamps its companions and Newton deltas.
- OP: neutral by design - the kind vector only replaces equivalent
  per-element matches. Re-measured with interleaved runs of both binaries:
  the median ratio flips between 0.98x and 1.01x across two batches
  (n=12 and n=20) - no measurable difference, and the outputs are
  bit-identical.

## Per-model contribution layout

Each device groups its stamps by what they depend on:

```
src/models/<device>/
├── mod.rs          # bundle, options, constructors, accessors, model resolution
├── constant.rs     # stamps that never change (when the device has any)
├── reactive.rs     # frequency/time-dependent stamps (when it has any)
├── nonlinear.rs    # solution-dependent stamps (when it has any)
├── spice.rs        # parsing
├── serde.rs
└── tests.rs
```

Multi-model devices keep one folder per model: `bjt/bjt0/`, `bjt/bjt1/`,
`mosfet/mos0/`, `jfet/jfet0/`, with the family module above them. A device
only gets the contribution files it needs - a resistor has `constant.rs`, a
capacitor `reactive.rs`, a diode both `nonlinear.rs` and `reactive.rs`.

## Constraints honoured

- No dynamic dispatch: routing is a `match` over the `Element` enum.
- Numeric behaviour only changes by floating-point summation order
  (tolerance-level contract; corpus results within 1e-9 relative).
- MCP speaks one frontend language (SPICE).
