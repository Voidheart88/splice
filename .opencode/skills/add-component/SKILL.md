---
name: add-component
description: Step-by-step checklist for adding new circuit models, frontends, or backends to Splice.
---

# Adding Components to Splice

## Adding a Circuit Model (`src/models/`)
1. Create module `src/models/<model_name>/` with `//!` module documentation.
2. Implement the `Element` trait (using `Numeric` from `src/spot.rs`, `Arc<str>` for names, and `mul_add` for MNA stamping).
3. Add serialization/deserialization support in `serde.rs`.
4. Add SPICE netlist parsing in `spice.rs`.
5. Re-export the model in `src/models/mod.rs`.
6. Delegate unit tests in `src/models/<model_name>/tests.rs` to `@test_engineer`.
7. Regenerate element Typst docs if applicable: `cargo run --bin gen_element_docs`.

## Adding a Frontend (`src/frontends/`)
1. Create `src/frontends/<name>.rs` and implement the `Frontend` trait (`fn simulation(&self) -> Result<Simulation, FrontendError>`).
2. Register in `src/frontends/mod.rs` and add unit + end-to-end tests.

## Adding a Backend (`src/backends/`)
1. Create `src/backends/<name>.rs` and implement the `Backend` trait (`fn output(&self, results: SimulationResults) -> Result<(), BackendError>`).
2. Register in `src/backends/mod.rs` and add unit + end-to-end tests.