# Regression Tests for Splice

Regression tests for issues identified during codebase exploration live in `src/tests/regression.rs`.

## Running

```bash
# Passing/documenting tests
cargo test --lib regression

# Known-issue tests (expected to fail until fixed)
cargo test --lib regression -- --ignored
```

## Status

- **Total**: 24 tests
- **Passing**: 13 (document current behavior / working paths)
- **Ignored**: 11 (known bugs/unimplemented behavior, with `#[ignore = "..."]` reason)

## Known-issue tests (`#[ignore]`)

| Test | Issue |
|------|-------|
| `test_bjt_spice_simulation` | BJT model not wired into simulator stamping |
| `test_vcvs_gain_simulation` | VCVS mis-stamped (wrong pattern/no output branch behavior) |
| `test_rl_transient_steady_state` | Inductor transient history accumulation incorrect |
| `test_forward_euler_differs_from_backward_euler` | ForwardEuler behaves like BackwardEuler / method selection not exposed |
| `test_trapezoidal_consistency` | Trapezoidal integration consistency not verified/fixed |
| `test_gear_bdf_order_matters` | Gear/BDF order handling not implemented |
| `test_ac_with_nonlinear_device` | Nonlinear devices not linearized for AC |
| `test_vsource_polarity` | VSource polarity inverted vs SPICE convention |
| `test_controlled_source_ground_handling` | Ground handling in controlled sources/variable utils |
| `test_faer_solver_singular_matrix` | Singular matrix not reported cleanly by FaerSolver |
| `test_dc_sweep_two_sources` | DC sweep with two sources not fully supported |

## Passing/documenting tests

| Test | Purpose |
|------|---------|
| `test_api_simulate_panics_with_constructed_elements` | Documents current API panic when constructed elements/nodes are unresolved (`vars=0`) |
| `test_resistor_constructor_issue_documented` | Documents resistor constructor node-name handling issue |
| `test_vsource_constructor_issue_documented` | Documents vsource constructor node-name handling issue |
| `test_bjt_get_constant_triples_returns_none` | Documents BJT stamping not wired through `Element` |
| `test_vsource_pulse_get_triples_returns_none` | Documents VSourcePulse stamping not wired through `Element` |
| `test_inductor_ac_admittance_sign` | Verifies inductor AC admittance sign/phase behavior |
| `test_coupled_inductors_mutual_inductance` | Verifies coupled inductors get computed mutual inductance during setup |
| `test_spice_si_suffixes` | Verifies SPICE parser handles SI suffixes (k,u,n,meg,m) |
| `test_triples_data_padding` | Documents `Triples::data()` padded-array behavior |
| `test_frontend_simulation_path` | Verifies frontend→prepare→simulate OP path works |
| `test_yaml_frontend` | Verifies YAML frontend path works |

## Notes

- These tests intentionally encode known behavior. Remove `#[ignore]` only after the corresponding fix lands and the assertion reflects correct behavior.
- Some ignored tests use SI-suffix-free netlists to avoid parser limitations unrelated to the specific issue under test.
