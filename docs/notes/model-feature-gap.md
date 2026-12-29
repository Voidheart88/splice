# Model Feature Gap Analysis: Splice vs ngspice

**Date:** 2026-12-09  
**Status:** Comprehensive analysis for achieving model parameter parity with ngspice

---

## Executive Summary

Splice currently implements **basic models** with 2-4 parameters each, while ngspice supports **20-40+ parameters** per device type. This gap prevents accurate simulation of real-world components and blocks compatibility with vendor model libraries.

**Current Coverage:**
- **Diode:** 3/15 parameters (20%)
- **BJT:** 4/30 parameters (13%)
- **MOSFET:** 2/40 parameters (5%)

**Priority:** Critical for correctness and real-world applicability

> **Update 2026-12-16:** the diode now applies IS temperature scaling
> (`EG`/`XTI`, from TNOM=27 C to the analysis temperature), which closes
> the measured ~4% gap vs ngspice on the rd-ladder benchmark (V(N2)
> 0.6924 -> 0.72005; ngspice 0.7201). Several other rows below have also
> landed since this analysis (BV/IBV breakdown, CJO/VJ/M/TT capacitance,
> IKF/ISR/NR) - the table reflects the 2026-12-09 state; `DiodeOptions`
> is the source of truth for the current parameter set.

---

## 1. Diode Models

### Current Implementation (`DiodeOptions`)
```rust
pub struct DiodeOptions {
    pub is: Numeric,    // Saturation current
    pub n: Numeric,     // Emission coefficient
    pub rs: Option<Numeric>, // Series resistance
}
```

### ngspice Diode Parameters (15 total)

| Priority | Parameter | Description | Unit | Default | Example | Status |
|----------|-----------|-------------|------|---------|---------|--------|
| **P0** | `IS` | Saturation current | A | 1e-14 | 4.352e-9 | ✅ Implemented |
| **P0** | `N` | Emission coefficient | - | 1.0 | 1.906 | ✅ Implemented |
| **P1** | `RS` | Series resistance | Ω | 0 | 0.6458 | ✅ Implemented (optional) |
| **P0** | `BV` | Reverse breakdown voltage | V | ∞ | 110 | ❌ Missing |
| **P0** | `IBV` | Current at breakdown voltage | A | 1e-10 | 1e-4 | ❌ Missing |
| **P1** | `CJO` | Zero-bias junction capacitance | F | 0 | 7.048e-13 | ❌ Missing |
| **P1** | `VJ` | Junction potential | V | 1.0 | 0.869 | ❌ Missing |
| **P1** | `M` | Grading coefficient | - | 0.5 | 0.03 | ❌ Missing |
| **P1** | `TT` | Transit time | s | 0 | 3.03e-9 | ❌ Missing |
| **P2** | `IKF` | High-injection knee current | A | ∞ | 0.3 | ❌ Missing |
| **P2** | `ISR` | Recombination current parameter | A | 0 | 1e-12 | ❌ Missing |
| **P2** | `NR` | Recombination emission coefficient | - | 2.0 | 1.5 | ❌ Missing |
| **P2** | `EG` | Activation energy | eV | 1.11 | 0.69 (Ge) | ❌ Missing |
| **P2** | `XTI` | IS temperature exponent | - | 3.0 | 2.0 | ❌ Missing |
| **P3** | `KF` | Flicker noise coefficient | - | 0 | 1e-18 | ❌ Missing |
| **P3** | `AF` | Flicker noise exponent | - | 1.0 | 1.2 | ❌ Missing |

### Implementation Priority

**Phase 1 (Critical - P0):**
- [ ] Add `BV` and `IBV` for reverse breakdown modeling
- [ ] Implement breakdown current equation: `I_rev = IBV * exp(V/BV)`

**Phase 2 (Essential - P1):**
- [ ] Add junction capacitance model (`CJO`, `VJ`, `M`)
- [ ] Implement depletion capacitance: `C_j = CJO / (1 - V/VJ)^M`
- [ ] Add diffusion capacitance via `TT` (transit time)

**Phase 3 (Advanced - P2):**
- [ ] High-injection effects (`IKF`)
- [ ] Recombination current (`ISR`, `NR`)
- [ ] Temperature modeling (`EG`, `XTI`)

**Phase 4 (Specialized - P3):**
- [ ] Noise modeling (`KF`, `AF`)

---

## 2. BJT (Bipolar Junction Transistor) Models

### Current Implementation (`Bjt0Options`)
```rust
pub struct Bjt0Options {
    pub is: Numeric,        // Saturation current
    pub n: Numeric,         // Emission coefficient
    pub beta: Numeric,      // Forward beta (BF)
    pub early_voltage: Numeric, // Early voltage (VAF)
}
```

### ngspice Gummel-Poon Parameters (30+ total)

#### DC Transport Model Parameters

| Priority | Parameter | Description | Unit | Default | Example | Status |
|----------|-----------|-------------|------|---------|---------|--------|
| **P0** | `IS` | Transport saturation current | A | 1e-16 | 50.7e-15 | ✅ Implemented |
| **P0** | `BF` | Ideal forward beta | - | 100 | 318 | ✅ (as `beta`) |
| **P0** | `BR` | Ideal reverse beta | - | 1.0 | 4.0 | ❌ Missing |
| **P0** | `NF` | Forward current emission coeff | - | 1.0 | 1.0 | ✅ (as `n`) |
| **P0** | `NR` | Reverse current emission coeff | - | 1.0 | 1.0 | ❌ Missing |
| **P0** | `VAF` | Forward Early voltage | V | ∞ | 145 | ✅ (as `early_voltage`) |
| **P0** | `VAR` | Reverse Early voltage | V | ∞ | 24 | ❌ Missing |
| **P0** | `IKF` | Forward beta high-current roll-off | A | ∞ | 0.3 | ❌ Missing |
| **P0** | `IKR` | Reverse beta high-current roll-off | A | ∞ | 0.45 | ❌ Missing |
| **P1** | `ISE` | B-E leakage saturation current | A | 0 | 15.9e-12 | ❌ Missing |
| **P1** | `ISC` | B-C leakage saturation current | A | 0 | 0 | ❌ Missing |
| **P1** | `NE` | B-E leakage emission coefficient | - | 1.5 | 2.0 | ❌ Missing |
| **P1** | `NC` | B-C leakage emission coefficient | - | 2.0 | 2.0 | ❌ Missing |

#### Ohmic Resistance Parameters

| Priority | Parameter | Description | Unit | Default | Example | Status |
|----------|-----------|-------------|------|---------|---------|--------|
| **P0** | `RB` | Zero-bias base resistance | Ω | 0 | 6.17 | ❌ Missing |
| **P0** | `RBM` | Minimum base resistance | Ω | RB | 0.5 | ❌ Missing |
| **P0** | `RE` | Emitter resistance | Ω | 0 | 1.54 | ❌ Missing |
| **P0** | `RC` | Collector resistance | Ω | 0 | 0.617 | ❌ Missing |
| **P1** | `IRB` | Current where RB drops to midpoint | A | ∞ | 1e-6 | ❌ Missing |

#### Junction Capacitance Parameters

| Priority | Parameter | Description | Unit | Default | Example | Status |
|----------|-----------|-------------|------|---------|---------|--------|
| **P1** | `CJE` | B-E zero-bias depletion cap | F | 0 | 20.8e-12 | ❌ Missing |
| **P1** | `VJE` | B-E built-in potential | V | 0.75 | 0.8 | ❌ Missing |
| **P1** | `MJE` | B-E grading coefficient | - | 0.33 | 0.38 | ❌ Missing |
| **P1** | `CJC` | B-C zero-bias depletion cap | F | 0 | 8.33e-12 | ❌ Missing |
| **P1** | `VJC` | B-C built-in potential | V | 0.75 | 0.6 | ❌ Missing |
| **P1** | `MJC` | B-C grading coefficient | - | 0.33 | 0.5 | ❌ Missing |
| **P1** | `CJS` | C-S zero-bias depletion cap | F | 0 | 0 | ❌ Missing |
| **P1** | `TF` | Ideal forward transit time | s | 0 | 611e-12 | ❌ Missing |
| **P1** | `TR` | Ideal reverse transit time | s | 0 | 138e-9 | ❌ Missing |
| **P2** | `XTF` | Coefficient for bias-dependent TF | - | 0 | 0.1 | ❌ Missing |
| **P2** | `VTF` | Voltage for TF depletion effect | V | ∞ | 1.0 | ❌ Missing |
| **P2** | `ITF` | Current for TF high-injection | A | ∞ | 0.1 | ❌ Missing |

#### Temperature Parameters

| Priority | Parameter | Description | Unit | Default | Example | Status |
|----------|-----------|-------------|------|---------|---------|--------|
| **P2** | `EG` | Activation energy | eV | 1.11 | 1.11 | ❌ Missing |
| **P2** | `XTB` | Beta temperature exponent | - | 0 | 1.5 | ❌ Missing |
| **P2** | `XTI` | IS temperature exponent | - | 3.0 | 3.0 | ❌ Missing |

### Implementation Priority

**Phase 1 (Critical - P0):**
- [ ] Rename `beta` → `bf` for ngspice compatibility
- [ ] Add `BR` (reverse beta) - essential for symmetric operation
- [ ] Add `RB`, `RE`, `RC` (ohmic resistances) - critical for power circuits
- [ ] Add `IKF`, `IKR` (beta roll-off) - important for large-signal behavior

**Phase 2 (Essential - P1):**
- [x] Add leakage currents (`ISE`, `ISC`, `NE`, `NC`)
- [x] Add junction capacitances (`CJE`, `CJC`, `VJE`, `VJC`, `MJE`, `MJC`) -
  landed 2026-12-29 on both BJT models (Bjt1 via serde)
- [ ] Add transit times (`TF`, `TR`) - `TF` landed (diffusion capacitance
  on both models); `TR` still stored-only
- [ ] Implement full Gummel-Poon integral charge control

**Phase 3 (Advanced - P2):**
- [ ] Add temperature modeling (`EG`, `XTB`, `XTI`)
- [ ] Add bias-dependent transit time (`XTF`, `VTF`, `ITF`)
- [ ] Add substrate junction (`CJS`)

---

## 3. MOSFET Models

### Current Implementation (`Mos0Options`)
```rust
pub struct Mos0Options {
    pub vt0: Numeric,  // Threshold voltage
    pub kp: Numeric,   // Transconductance
}
```

### ngspice MOSFET Parameters by Level

#### LEVEL=1 (Shichman-Hodges) - 12 parameters

| Priority | Parameter | Description | Unit | Default | Example | Status |
|----------|-----------|-------------|------|---------|---------|--------|
| **P0** | `VTO` | Threshold voltage | V | 0.0 | 0.43 | ✅ (as `vt0`) |
| **P0** | `KP` | Transconductance parameter | A/V² | 2e-5 | 118e-6 | ✅ Implemented |
| **P0** | `LAMBDA` | Channel-length modulation | 1/V | 0.0 | 0.02 | ❌ Missing |
| **P1** | `CGSO` | Gate-source overlap cap/m | F/m | 0.0 | 4e-11 | ❌ Missing |
| **P1** | `CGDO` | Gate-drain overlap cap/m | F/m | 0.0 | 4e-11 | ❌ Missing |
| **P1** | `CGBO` | Gate-bulk overlap cap/m | F/m | 0.0 | 0 | ❌ Missing |
| **P1** | `CBD` | B-D zero-bias depletion cap | F | 0.0 | 1e-12 | ❌ Missing |
| **P1** | `CBS` | B-S zero-bias depletion cap | F | 0.0 | 1e-12 | ❌ Missing |
| **P2** | `PB` | Bulk junction potential | V | 0.8 | 0.8 | ❌ Missing |
| **P2** | `MJ` | Bulk junction grading coeff | - | 0.5 | 0.5 | ❌ Missing |
| **P2** | `IS` | Bulk junction saturation current | A | 1e-14 | 1e-14 | ❌ Missing |

#### LEVEL=2 (Grove-Frohman) - Additional 15 parameters

| Priority | Parameter | Description | Unit | Default | Example | Status |
|----------|-----------|-------------|------|---------|---------|--------|
| **P1** | `GAMMA` | Bulk threshold parameter | V^½ | 0.0 | 0.4 | ❌ Missing |
| **P1** | `PHI` | Surface inversion potential | V | 0.6 | 0.7 | ❌ Missing |
| **P1** | `TOX` | Gate oxide thickness | m | 1e-7 | 4.1e-9 | ❌ Missing |
| **P2** | `NSUB` | Substrate doping | 1/cm³ | 0 | 1e16 | ❌ Missing |
| **P2** | `UO` | Surface mobility | cm²/V·s | 600 | 670 | ❌ Missing |
| **P2** | `LD` | Lateral diffusion | m | 0.0 | 0.01e-6 | ❌ Missing |

#### LEVEL=3 (Semi-empirical, short-channel) - Additional 10 parameters

| Priority | Parameter | Description | Unit | Default | Example | Status |
|----------|-----------|-------------|------|---------|---------|--------|
| **P1** | `THETA` | Mobility modulation | 1/V | 0.0 | 0.1 | ❌ Missing |
| **P2** | `DELTA` | Depletion width factor | - | 0.0 | 0.03 | ❌ Missing |
| **P2** | `RDS` | Drain/source resistance | Ω | 0.0 | 1.0 | ❌ Missing |

#### LEVEL=4/6 (BSIM1/BSIM2) - 50+ parameters
- Not prioritized for initial implementation
- Requires dedicated BSIM implementation

### Implementation Priority

**Phase 1 (Critical - P0):**
- [ ] Add `LAMBDA` (channel-length modulation) - essential for output resistance
- [ ] Rename `vt0` → `vto` for ngspice compatibility

**Phase 2 (Essential - P1):**
- [ ] Add `GAMMA`, `PHI` (body effect) - critical for bulk-driven circuits
- [ ] Add overlap capacitances (`CGSO`, `CGDO`, `CGBO`)
- [ ] Add junction capacitances (`CBD`, `CBS`, `PB`, `MJ`)
- [ ] Support LEVEL parameter (1, 2, 3)

**Phase 3 (Advanced - P2):**
- [ ] Add short-channel effects (`THETA`, `DELTA`)
- [ ] Add temperature modeling
- [ ] Add process parameters (`TOX`, `NSUB`, `UO`)

---

## 4. Model Registry Implementation

### Current State
```rust
pub struct ModelParams {
    pub is: Numeric,
    pub n: Numeric,
    pub extra: HashMap<String, Numeric>,
}
```

**Issues:**
- Only supports diode parameters
- `extra` HashMap loses type safety
- No support for BJT/MOSFET models
- No parsing of `.model` directive parameters

### Required Changes

**Step 1: Enum-based Model Types**
```rust
pub enum ModelType {
    Diode(DiodeModelParams),
    NPN(BjtModelParams),
    PNP(BjtModelParams),
    NMOS(MosfetModelParams),
    PMOS(MosfetModelParams),
}
```

**Step 2: Parse .model Directive**
```spice
.model BC546 NPN (IS=50.7F NF=1 BF=318 VAF=145 IKF=.3)
.model D1N4148 D (IS=4.352e-9 N=1.906 BV=110 IBV=1e-4)
.model 2N7000 NMOS (VTO=2.1 KP=120u LAMBDA=0.02 CGSO=4e-11)
```

**Step 3: Model Resolution**
```rust
impl DiodeBundle {
    pub fn resolve_model(&mut self, registry: &ModelRegistry) {
        if let Some(model) = registry.get(&self.model_name) {
            if let ModelType::Diode(params) = model {
                self.value.is = params.is;
                self.value.n = params.n;
                self.value.rs = params.rs;
                // ... apply all parameters
            }
        }
    }
}
```

---

## 5. Example Vendor Model Compatibility

### Diode: 1N4148
```spice
.model 1N4148 D (
    IS=2.495e-9
    RS=0.4755
    N=1.679
    TT=3.03e-9
    CJO=1.7e-12
    VJ=1.0
    M=0.1959
    BV=100
    IBV=1e-4
)
```
**Splice Coverage:** 3/9 parameters (33%)

### BJT: BC546
```spice
.model BC546 NPN (
    IS=50.7F
    NF=1
    BF=318
    VAF=145
    IKF=0.3
    ISE=15.9P
    NE=2
    BR=4
    NR=1
    VAR=24
    IKR=0.45
    RE=1.54
    RB=6.17
    RC=0.617
    CJE=20.8P
    CJC=8.33P
    TF=611P
    TR=138N
)
```
**Splice Coverage:** 4/18 parameters (22%)

### MOSFET: 2N7000
```spice
.model 2N7000 NMOS (
    VTO=2.1
    KP=120u
    LAMBDA=0.02
    CGSO=4e-11
    CGDO=1e-11
    CBD=20p
    CBS=20p
    IS=1e-12
)
```
**Splice Coverage:** 2/8 parameters (25%)

---

## 6. Implementation Roadmap

### Phase 1: Critical Parameters (Weeks 1-3)
**Goal:** Support basic vendor models with DC accuracy

**Diode:**
- [ ] Add `BV`, `IBV` breakdown modeling
- [ ] Implement reverse breakdown equation

**BJT:**
- [ ] Add `BR`, `RB`, `RE`, `RC`
- [ ] Add `IKF`, `IKR` (beta roll-off)
- [ ] Rename `beta` → `bf` for compatibility

**MOSFET:**
- [ ] Add `LAMBDA` (channel modulation)
- [ ] Rename `vt0` → `vto`

**Infrastructure:**
- [ ] Refactor `ModelParams` to enum-based type safety
- [ ] Implement `.model` directive parser for all device types
- [ ] Update `resolve_model()` for BJT/MOSFET

---

### Phase 2: Essential Parameters (Weeks 4-6)
**Goal:** Support dynamic behavior and capacitance

**Diode:**
- [x] `CJO`, `VJ`, `M` (junction capacitance) - landed
- [x] `TT` (diffusion capacitance) - landed

**BJT:**
- [x] `ISE`, `ISC`, `NE`, `NC` (leakage) - landed
- [x] `CJE`, `CJC`, `VJE`, `VJC`, `MJE`, `MJC` - landed on both BJT models
  (2026-12-29 for Bjt1)
- [x] `TF` (transit time) - landed on both (drives the diffusion
  capacitance); `TR` still stored-only

**MOSFET:**
- [ ] Add `GAMMA`, `PHI` (body effect)
- [ ] Add `CGSO`, `CGDO`, `CGBO` (overlap caps)
- [ ] Add `CBD`, `CBS`, `PB`, `MJ` (junction caps)
- [ ] Support LEVEL=1,2,3 selection

---

### Phase 3: Advanced Features (Weeks 7-9)
**Goal:** Temperature, noise, and high-fidelity modeling

**All Devices:**
- [ ] Temperature modeling (`EG`, `XTI`, `XTB`)
- [ ] High-injection effects
- [ ] Noise modeling (`KF`, `AF`)

**BJT:**
- [ ] Bias-dependent transit time (`XTF`, `VTF`, `ITF`)

**MOSFET:**
- [ ] Short-channel effects (`THETA`, `DELTA`)
- [ ] Process parameters (`TOX`, `NSUB`, `UO`)

---

## 7. Testing Strategy

### Unit Tests
- [ ] Test each parameter individually against ngspice equations
- [ ] Verify default values match ngspice defaults

### Integration Tests
- [ ] Load vendor model files (1N4148, BC546, 2N7000)
- [ ] Compare DC sweeps with ngspice
- [ ] Compare transient response with ngspice

### Acceptance Criteria
- [ ] Simulate 1N4148 diode circuit with <5% error vs ngspice
- [ ] Simulate BC546 amplifier with <5% error vs ngspice
- [ ] Simulate 2N7000 switch with <5% error vs ngspice

---

## 8. References

- **ngspice Manual**: https://ngspice.sourceforge.io/docs/ngspice-manual.pdf
- **BJT Models**: https://nmg.gitlab.io/ngspice-manual/bjts/bjtmodels_npn_pnp/gummel-poonbjtparameters_incl_modelextensions.html
- **MOSFET Models**: https://nmg.gitlab.io/ngspice-manual/mosfets/mosfetmodels_nmos_pmos/ngspicelevel1,2,3and6parameters.html
- **Model Parameters**: https://ngspice.sourceforge.io/modelparams.html
- **Vendor Libraries**: https://www.diodes.com/design/tools/spice-models/

---

## 9. Related TODOs

See `todo.md` section **"🔌 MCP Integration"** for related work on validation infrastructure.

**Dependencies:**
- `.model` directive parsing (currently diode-only)
- Temperature analysis support
- AC analysis for capacitance validation
- Noise analysis for noise parameters

**Impact on Other Features:**
- MCP Server tools will need model parameter validation
- ngspice comparison scripts need model parity first
- Analytical solutions need parameter extraction
