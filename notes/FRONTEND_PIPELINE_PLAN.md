# Frontend Pipeline Refactoring Plan

## Status: IN PROGRESS

### Completed ✅

1. **Created `frontend_utils.rs` module** with:
   - `VariableBuilder` - Fluent interface for variable creation
   - `validate_unique_elements()` - Validation helper
   - `build_simulation()` - Final assembly function
   - Re-exports for convenience

2. **Module Structure**:
   ```rust
   pub(crate) mod frontend_utils;
   pub use frontend_utils::{VariableBuilder, build_simulation, validate_unique_elements};
   ```

### Next Steps

#### 1. Refactor SpiceFrontend (30 min)

**Current**:
```rust
impl Frontend for SpiceFrontend {
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        // 100+ lines of inline parsing...
    }
}
```

**Target**:
```rust
impl Frontend for SpiceFrontend {
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        // Explicit transformation pipeline
        let tokens = self.parse_file()?;           // File → Tokens
        let elements = self.build_elements(tokens)?; // Tokens → Elements
        let commands = self.parse_commands()?;      // Tokens → Commands
        let options = self.parse_options()?;        // Tokens → Options
        
        Ok(build_simulation(elements, variables, commands, options))
    }
}
```

#### 2. Refactor KicadFrontend (30 min)

Similar pattern:
```rust
impl Frontend for KicadFrontend {
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        let schematic = self.parse_schematic()?;    // File → Schematic
        let elements = self.build_elements(&schematic)?; // Schematic → Elements
        let commands = self.parse_commands()?;      // Schematic → Commands
        
        Ok(build_simulation(elements, variables, commands, options))
    }
}
```

#### 3. Refactor SerdeFrontend (15 min)

Simplest - already uses deserialization:
```rust
impl Frontend for SerdeFrontend {
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        let circuit = self.deserialize()?;          // File → SerdeCircuit
        let elements = Self::convert_elements(&circuit)?; // SerdeCircuit → Elements
        let commands = Self::convert_commands(&circuit)?; // SerdeCircuit → Commands
        
        Ok(build_simulation(elements, variables, commands, options))
    }
}
```

#### 4. Refactor NetworkFrontend (15 min)

Already follows a similar pattern - just make it explicit.

#### 5. Update Documentation (15 min)

Add pipeline documentation to each frontend module:
```rust
//! # Transformation Pipeline
//!
//! ```text
//! File → Tokens → Elements → Variables → Simulation
//! ```
```

---

## Benefits

1. **Explicit Data Flow**: Clear what transformation occurs at each step
2. **Testable**: Each transformation can be tested in isolation
3. **Maintainable**: Easier to understand and modify
4. **Consistent**: All frontends follow the same pattern
5. **Composable**: Can swap out individual transformations

---

## Metrics

| Frontend | Current Lines | Target Lines | Reduction |
|----------|---------------|--------------|-----------|
| Spice    | ~200          | ~100         | -50%      |
| Kicad    | ~400          | ~200         | -50%      |
| Serde    | ~100          | ~60          | -40%      |
| Network  | ~80           | ~50          | -37%      |

---

## Testing Strategy

Tests remain in `frontends/tests.rs`:

```rust
#[test]
fn test_spice_token_parsing() {
    // Test token parsing in isolation
    let tokens = SpiceFrontend::parse_tokens("R1 1 2 10k")?;
    assert_eq!(tokens.len(), 1);
}

#[test]
fn test_element_building() {
    // Test element building in isolation
    let elements = SpiceFrontend::build_elements(tokens)?;
    assert_eq!(elements.len(), 1);
    assert_eq!(elements[0].name(), "R1");
}
```

---

## Timeline

| Task | Time | Status |
|------|------|--------|
| Create frontend_utils | 30 min | ✅ DONE |
| Refactor SpiceFrontend | 30 min | ⏳ TODO |
| Refactor KicadFrontend | 30 min | ⏳ TODO |
| Refactor SerdeFrontend | 15 min | ⏳ TODO |
| Refactor NetworkFrontend | 15 min | ⏳ TODO |
| Update Documentation | 15 min | ⏳ TODO |
| **Total** | **2.5 hours** | **20% Complete** |
