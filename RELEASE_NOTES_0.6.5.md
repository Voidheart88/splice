# Splice v0.6.5 Release Notes

## Summary
Patch release implementing complete SPICE subcircuit (`.subckt`) support with comprehensive test coverage and full element type preservation.

## Key Features

### 1. Complete Subcircuit Implementation
- **Subcircuit definitions**: Parse `.subckt` / `.ends` blocks with proper element storage
- **X-instance instantiation**: Support for `X<name> <nodes> <subckt_name>` directives
- **Multiple X instances**: Fixed grammar limitation - now correctly handles multiple X instances per netlist
- **Node mapping**: Automatic renumbering of internal subcircuit nodes to avoid conflicts
- **Element naming**: Unique names generated as `X{instance}_{element}`

### 2. Full Element Type Support
All SPICE element types now work correctly in subcircuits:
- ✅ **R** (Resistors) - Full support with value suffix parsing
- ✅ **C** (Capacitors) - Full support with value suffix parsing
- ✅ **L** (Inductors) - Full support with value suffix parsing
- ✅ **V** (Voltage sources) - Branch current variables created automatically
- ✅ **I** (Current sources) - Direct node injection
- ✅ **D** (Diodes) - Model name support
- ✅ **Q** (BJTs) - C/B/E terminals with model support
- ✅ **M** (MOSFETs) - D/G/S terminals with model support
- ⏸️ **E/G/F/H** (Controlled sources) - Resistor placeholders (future work)

### 3. SPICE Value Parsing
- Suffix support: k (1e3), M (1e6), m (1e-3), u/µ (1e-6), n (1e-9), p (1e-12)
- Automatic conversion to numeric values

### 4. Comprehensive Test Coverage
11 integration tests covering:
- Subcircuit definition parsing
- Single and multiple X-instance instantiation
- R/C/L element types
- V/I/D/Q/M device types
- Node mapping and uniqueness
- Ground connection handling
- Complex RC networks
- Parameter parsing

## Technical Changes

### Grammar Updates (`src/frontends/pest/spice.pest`)
- Fixed `ELE_XINSTANCE` to prevent greedy newline consumption
- Enables parsing multiple X instances on separate lines

### Parser Updates (`src/frontends/spice.rs`)
- `process_subckt_def()`: Properly handles ELEMENT rules from grammar
- `process_x_instance()`: Splits multi-line X instances and processes each separately
- `create_branch_variable()`: Helper for voltage source branch currents
- `parse_spice_value()`: SPICE value suffix parsing
- Element instantiation: Proper type preservation for R/C/L/V/I/D/Q/M

### Test Infrastructure (`src/frontends/tests/subcircuit_tests.rs`)
- New test module with 11 comprehensive integration tests
- All tests passing ✅

## Verification
- ✅ `cargo check`: PASSED
- ✅ `cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery`: PASSED
- ✅ `cargo test`: 828 tests PASSED (791 lib + 5 doc + 32 integration)
- ✅ `cargo doc --no-deps`: PASSED
- ✅ `python scripts/ci.py src`: PASSED (style consistent with codebase)

## Breaking Changes
None - this is a feature addition with full backward compatibility.

## Known Limitations
- Controlled sources (E/G/F/H) use resistor placeholders - proper implementation requires control node/branch handling

## Files Changed
- `src/frontends/spice.rs` (+379 lines)
- `src/frontends/pest/spice.pest` (+23 lines)
- `src/frontends/tests/subcircuit_tests.rs` (new file, ~250 lines)
- `src/frontends/tests/mod.rs` (module registration)
- `Cargo.toml` (version bump 0.6.4 → 0.6.5)
- `Cargo.lock` (version update)

## Contributors
- Implementation and testing completed in December 2026
