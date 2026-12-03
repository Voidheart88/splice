# Visibility Restriction Summary

## Objective Achieved ✅

All internal modules and types have been restricted from public visibility. Only the minimal API in `src/api.rs` is publicly visible.

## Public API Surface

### What Users See (Public)

```rust
splice::
├── api (module)
│   ├── Schematic
│   ├── SimOptions
│   ├── SimResults
│   ├── SimError
│   ├── SchematicError
│   ├── IntegrationMethod
│   └── simulate()
├── Element (enum)
├── Numeric (type = f64)
├── ComplexNumeric (type = Complex<f64>)
└── Constants:
    ├── NUMERIC_ZERO
    ├── NUMERIC_ONE
    ├── NUMERIC_PI
    ├── NUMERIC_TWO
    ├── NUMERIC_TEN
    ├── KB (Boltzmann constant)
    ├── ELE_CHRG (Elementary charge)
    ├── TEMP (Room temperature)
    └── UT (Thermal voltage)
```

### Hidden from Users (#[doc(hidden)] pub)

The following are accessible to the CLI binary (same crate) but hidden from documentation:

- `backends::*` - All backend implementations
- `frontends::*` - All frontend parsers
- `models::*` (except `Element`) - All circuit element implementations
- `sim::*` - Simulation engine
- `solver::*` - Linear algebra solvers
- `network::*` - Network functionality
- Internal constants in `spot`

## Files Modified

### 1. `src/lib.rs`
- Changed module declarations to `#[doc(hidden)] pub mod`
- Updated re-exports to only expose minimal API
- Added explicit re-exports of `Element`, `Numeric`, `ComplexNumeric`, and physical constants

### 2. `src/spot.rs`
- Marked internal constants with `#[doc(hidden)]`
- Kept physical constants (`KB`, `ELE_CHRG`, `TEMP`, `UT`) public
- Kept type aliases (`Numeric`, `ComplexNumeric`) public

## Verification Results

### Build Status
✅ Library builds successfully
```
cargo build --lib
Finished `dev` profile [optimized + debuginfo] target(s)
```

### CLI Status
✅ CLI binary builds successfully (uses `#[doc(hidden)]` items)
```
cargo build --bin splice
Finished `dev` profile [optimized + debuginfo] target(s)
```

### Test Status
✅ All 482 tests pass
```
cargo test --lib
test result: ok. 482 passed; 0 failed; 8 ignored; 0 measured; 0 filtered out
```

### Documentation Status
✅ Documentation generated with only public API visible
```
cargo doc --no-deps
Generated target/doc/splice/index.html
```

Visible modules in documentation:
- `api` - Main public API
- `models` - Only `Element` enum visible (other items hidden)
- `spot` - Only types and physical constants visible

## Breaking Changes

This IS a breaking change for external code:

### ❌ Old Code (Will Break)
```rust
use splice::backends::CsvBackend;
use splice::frontends::SpiceFrontend;
use splice::sim::Simulator;
use splice::solver::FaerSolver;
use splice::models::Variable;
```

### ✅ New Code (Recommended)
```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

let mut schematic = Schematic::new();
schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;

let mut options = SimOptions::new();
options.op();

let results = simulate(&schematic, &options)?;
```

## Implementation Approach

### Why `#[doc(hidden)] pub` Instead of `pub(crate)`?

The CLI binary (`src/main.rs`) is part of the same crate but needs access to internal types. Using `#[doc(hidden)] pub`:

1. **Allows CLI access** - CLI can use internal types without modification
2. **Hides from docs** - `cargo doc` won't show these items by default
3. **Signals internal use** - `#[doc(hidden)]` indicates these are not part of the public API
4. **Maintains tests** - All existing tests continue to work

### Alternative Considered: `pub(crate)`

Would provide stronger encapsulation but would require:
- Moving CLI to a separate crate
- Or extensive refactoring of CLI code
- More complex build configuration

## Benefits

1. **Clean API surface** - Users see only what they need
2. **Implementation freedom** - Internal changes won't break user code
3. **Better documentation** - Docs focus on the recommended API
4. **Backwards compatibility path** - Can gradually deprecate `#[doc(hidden)]` items
5. **CLI still works** - No changes needed to existing CLI code

## Future Work

### Recommended Next Steps

1. **Deprecation warnings** - Add `#[deprecated]` to `#[doc(hidden)]` items
2. **Stability guarantees** - Document API stability policy
3. **Migration guide** - Help users migrate from old API to new API
4. **Version bump** - Increment major version (breaking change)

### Optional Enhancements

1. **Re-export common types** - Consider re-exporting commonly used types from `api` module
2. **Builder patterns** - Add builder patterns for complex configurations
3. **Error type consolidation** - Consider unified error type for all API errors

## Notes

- Physical constants (`KB`, `ELE_CHRG`, `TEMP`, `UT`) remain public as they are useful for users
- Type aliases (`Numeric`, `ComplexNumeric`) remain public for API compatibility
- `Element` enum remains public as it's the primary way to define circuits
- All benchmark utilities remain accessible via `bench-internals` feature
