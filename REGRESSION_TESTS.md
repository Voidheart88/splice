# Regression Tests for Splice

This document summarizes the regression tests created to verify issues identified during the codebase exploration.

## Test Location

All regression tests are in `src/tests/regression.rs`.

## Test Categories

### Critical Issues (Must Fix)

| Test | Issue | Status |
|------|-------|--------|
| `test_api_simulate_panics_with_constructed_elements` | `Element::*` constructors discard node names; `Schematic` never resolves nodes; `simulate()` panics with `vars=0` | ✅ Test written (panics as expected) |
| `test_bjt_get_constant_triples_returns_none` | BJT `triples/pairs` exist but `Element::Bjt0` returns `None` for all stamping methods | ✅ Test written (ignored) |
| `test_vsource_pulse_get_triples_returns_none` | `VSourcePulse::triples()` exists but is never called by `Element` | ✅ Test written |
| `test_vcvs_gain_simulation` | VCVS stamps VCCS pattern, no output branch variable, wrong output | 🔴 Test written (ignored, fails) |
| `test_coupled_inductors_mutual_inductance` | `calculate_mutual_inductance` never called → `M=0` | 🔴 Test written (ignored, fails) |

### High Priority (Wrong Results)

| Test | Issue | Status |
|------|-------|--------|
| `test_rl_transient_steady_state` | Inductor history sets `i_prev = v·dt/L` instead of `i_prev += v·dt/L`; steady-state ~4.74V instead of 10V | 🔴 Test written (ignored, fails) |
| `test_trapezoidal_consistency` | Matrix uses `C/dt` but history uses `2C/dt` | 🔴 Test written (ignored) |
| `test_forward_euler_differs_from_backward_euler` | `ForwardEuler` ≡ `BackwardEuler` in `tran.rs` | 🔴 Test written (ignored) |
| `test_gear_bdf_order_matters` | `GearBdf{order}` ignores order, uses simplified BE | 🔴 Test written (ignored) |
| `test_inductor_ac_admittance_sign` | Inductor `ac_triples` uses `+j/(ωL)`, should be `-j/(ωL)` | 🔴 Test written (ignored) |
| `test_ac_with_nonlinear_device` | AC drops nonlinear devices (diode, MOSFET, BJT) | 🔴 Test written (ignored) |

### Medium Priority (Parser/Frontend)

| Test | Issue | Status |
|------|-------|--------|
| `test_vsource_polarity` | `V1 in 0 5` → `V(in)=-5V` (inverted vs SPICE `V(N+)−V(N-)=value`) | 🔴 Test written (ignored, fails) |
| `test_controlled_source_ground_handling` | `models::variable_utils` doesn't treat `"0"` as ground | 🔴 Test written (ignored) |
| `test_spice_si_suffixes` | Pest `VALUE` rule rejects `1k`, `1u`, `1n`, `meg` | 🔴 Test written (ignored) |
| `test_dc_sweep_two_sources` | `.dc` parses 2nd source but `dc.rs` ignores it | 🔴 Test written (ignored) |

### Low Priority (Technical Debt)

| Test | Issue | Status |
|------|-------|--------|
| `test_triples_data_padding` | `Triples::data()` returns full padded array including `(0,0,0.0)` | ✅ Test written (passes, documents behavior) |
| `test_faer_solver_singular_matrix` | `FaerSolver` never returns `MatrixNonInvertible` | 🔴 Test written (ignored) |

## Passing Tests (Document Current Behavior)

These tests pass and document the current (sometimes broken) behavior:

1. **`test_api_simulate_panics_with_constructed_elements`** - Verifies the API panic with `vars=0`
2. **`test_resistor_constructor_issue_documented`** - Documents that `Element::resistor()` discards node names
3. **`test_vsource_constructor_issue_documented`** - Documents that `Element::vsource()` discards node names
4. **`test_bjt_get_constant_triples_returns_none`** - Documents that BJT returns `None` for stamping
5. **`test_vsource_pulse_get_triples_returns_none`** - Documents that `VSourcePulse` returns `None`
6. **`test_triples_data_padding`** - Documents that `data()` returns padded arrays
7. **`test_frontend_simulation_path`** - Verifies that using frontends directly works
8. **`test_yaml_frontend`** - Verifies YAML frontend works

## Running the Tests

```bash
# Run all regression tests
cargo test --lib regression

# Run only failing/ignored tests (need fixes)
cargo test --lib regression -- --ignored

# Run all tests including regression
cargo test --lib
```

## Next Steps

1. **Fix Critical Issues First**:
   - Fix `splice::api::simulate()` to resolve nodes and create variables
   - Wire BJT models to simulator
   - Wire `VSourcePulse` matrix contributions
   - Fix VCVS stamping
   - Call `calculate_mutual_inductance` for coupled inductors

2. **Fix High Priority Issues**:
   - Fix inductor transient history accumulation
   - Fix integration method handling in `tran.rs`
   - Fix inductor AC admittance sign
   - Add small-signal linearization for AC

3. **Enable Tests**:
   - After each fix, remove `#[ignore]` from the corresponding test
   - Verify the test passes
   - Ensure no other tests regress

## Test Count Summary

- **Total regression tests**: 24
- **Passing**: 10
- **Ignored (need fixes)**: 14
- **Failing**: 0

All tests are tracked in this file and should be enabled after their corresponding fixes are implemented.
