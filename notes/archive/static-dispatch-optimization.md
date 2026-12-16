# Static Dispatch Optimization for Device Models

## Motivation

Current MOSFET/BJT/Diode implementations show varying computational complexity based on model parameters:

- **Simple models**: LEVEL=1 MOSFET, ideal diode → minimal calculations
- **Complex models**: LEVEL=3 MOSFET, Gummel-Poon BJT → extensive parameter sets

Currently, all parameters are stored in option structs and checked at runtime, even when unused.

## Dream: Modular Calculation Based on Parameter Presence

### Concept
```rust
// Instead of:
struct Mos0Options {
    vto: Numeric,
    kp: Option<Numeric>,  // Checked at runtime
    gamma: Option<Numeric>,  // Checked at runtime
    // ... 24 more optional parameters
}

// Use type-level encoding:
trait MosfetModel {
    type Params: ModelParams;
    fn current(&self, params: Self::Params, voltages: Voltages) -> Current;
}

// Simple model - compile-time optimized
struct Level1Mosfet;
impl MosfetModel for Level1Mosfet {
    type Params = Level1Params; // Only VTO, KP
    // Compiler can inline and optimize aggressively
}

// Complex model - full parameter set
struct Level3Mosfet;
impl MosfetModel for Level3Mosfet {
    type Params = Level3Params; // All 27 parameters
}
```

## Potential Approaches

### 1. **Type-Level Parameter Sets**
Encode which parameters are present in the type system:

```rust
struct HasVto;
struct HasKp;
struct HasGamma;
struct None;

struct Mosfet<Vto, Kp, Gamma = None> {
    // Type parameters encode presence
}

// Usage:
let simple = Mosfet::<HasVto, HasKp>::new(vto, kp);
let complex = Mosfet::<HasVto, HasKp, HasGamma>::new(vto, kp, gamma);
```

**Pros**: Zero runtime overhead, compiler optimizes per variant
**Cons**: Complex API, many type combinations

### 2. **Trait-Based Model Selection**
Different traits for different complexity levels:

```rust
trait SimpleMosfet {
    fn level1_current(&self, v_gs: Numeric, v_ds: Numeric) -> Numeric;
}

trait AdvancedMosfet: SimpleMosfet {
    fn level2_current(&self, v_gs: Numeric, v_ds: Numeric, v_bs: Numeric) -> Numeric;
}

trait FullMosfet: AdvancedMosfet {
    fn level3_current(&self, /* all params */) -> Numeric;
}
```

**Pros**: Clear separation, incremental complexity
**Cons**: Trait object overhead if boxed, code duplication

### 3. **Compile-Time Feature Flags**
Use const generics or features:

```rust
struct Mosfet<const LEVEL: u8, const HAS_BULK_EFFECT: bool> {
    // Specialized per configuration
}

// Or cargo features:
// [features]
// level1 = []
// level2 = ["level1"]
// level3 = ["level2"]
```

**Pros**: Clean separation, single codebase
**Cons**: Recompilation for each variant, less flexible

### 4. **Lazy Parameter Evaluation** (Hybrid Approach)
Keep runtime flexibility but optimize hot paths:

```rust
struct CachedMosfet {
    level: u8,
    simple_params: SimpleParams,  // Always present
    advanced_params: OnceCell<AdvancedParams>,  // Lazy
    full_params: OnceCell<FullParams>,  // Lazy
}

impl CachedMosfet {
    fn current(&self, v: Voltages) -> Current {
        match self.level {
            1 => self.simple_current(v),  // Inlined, no Option checks
            2 => self.advanced_current(v),  // Checks OnceCell
            3 => self.full_current(v),  // Full calculation
        }
    }
}
```

**Pros**: Best of both worlds, runtime flexibility + compile-time optimization
**Cons**: More complex implementation

## Implementation Strategy

### Phase 1: Analysis
- [ ] Profile current implementations (MOSFET LEVEL=1/2/3, BJT, Diode)
- [ ] Measure parameter usage in typical circuits
- [ ] Identify hot paths (DC sweep, transient, AC)

### Phase 2: Design
- [ ] Choose approach based on profiling results
- [ ] Design backward-compatible API
- [ ] Create benchmarks for regression testing

### Phase 3: Implementation
- [ ] Start with MOSFET (cleanest separation: LEVEL=1/2/3)
- [ ] Add BJT (Gummel-Poon complexity)
- [ ] Add Diode (breakdown, recombination)

### Phase 4: Validation
- [ ] Performance benchmarks (target: 20-50% speedup for simple models)
- [ ] Correctness tests (existing 796 tests must pass)
- [ ] API ergonomics review

## Expected Benefits

| Model Type | Current Overhead | Potential Speedup |
|------------|-----------------|-------------------|
| LEVEL=1 MOSFET | Option checks, unused params | 30-50% |
| LEVEL=2 MOSFET | Partial optimization | 15-25% |
| LEVEL=3 MOSFET | Full calculation needed | 5-10% |
| Ideal Diode | Breakdown/recombination checks | 40-60% |
| BJT (simple) | Gummel-Poon overhead | 25-40% |

## Related Patterns

- **Sparse parameter storage**: Only store what's used
- **JIT compilation**: Generate optimized code per model (advanced)
- **SIMD vectorization**: Process multiple operating points in parallel
- **GPU offloading**: Massive parallelism for large circuits

## References

- Rust type system patterns: https://rust-lang.github.io/unsafe-code-guidelines/
- SPICE3 implementation analysis
- ngspice performance optimizations
- Xyce parallel device evaluation

---

**Status**: 📝 Design phase
**Priority**: Medium (after v0.7.0 release)
**Estimated Effort**: 2-3 weeks for MVP
