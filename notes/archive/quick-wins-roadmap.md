# Quick Wins Implementation Roadmap

## Target: JFET + Switches (1-2 weeks)

These devices are **simple, high-value additions** with minimal complexity.

---

## 1️⃣ **JFET (Junction Field-Effect Transistor)**

### **Why JFET First?**
- ✅ Simple Shichman-Hodges model (~400 LOC)
- ✅ Only 12 parameters (vs 150+ for BSIM3)
- ✅ Similar structure to MOSFET (reuse patterns)
- ✅ High utility: analog switches, amplifiers, current sources
- ✅ NJF/PJF polarity support (like NMOS/PMOS)

### **SPICE Syntax**
```spice
* N-channel JFET
J1 drain gate source NJF_MODEL
.model NJF_MODEL NJF (BETA=1e-3 VTO=-2.0 LAMBDA=0.01)

* P-channel JFET
J2 drain gate source PJF_MODEL
.model PJF_MODEL PJF (BETA=5e-4 VTO=2.0 LAMBDA=0.02)
```

### **Key Equations** (Shichman-Hodges)

**Triode Region** (V_DS < V_GS - V_TO):
```
I_DS = BETA * [(V_GS - V_TO) * V_DS - V_DS²/2] * (1 + LAMBDA * V_DS)
```

**Saturation Region** (V_DS ≥ V_GS - V_TO):
```
I_DS = BETA/2 * (V_GS - V_TO)² * (1 + LAMBDA * V_DS)
```

**Cutoff** (V_GS < V_TO for NJF, V_GS > V_TO for PJF):
```
I_DS = 0
```

### **Parameters** (12 total)
| Name | Description | Default | Unit |
|------|-------------|---------|------|
| `BETA` | Transconductance parameter | 1e-4 | A/V² |
| `VTO` | Threshold voltage | -2.0 (NJF), 2.0 (PJF) | V |
| `LAMBDA` | Channel-length modulation | 0.0 | 1/V |
| `IS` | Gate junction saturation current | 1e-14 | A |
| `N` | Gate junction emission coefficient | 1.0 | - |
| `PB` | Gate junction built-in potential | 0.8 | V |
| `CGD` | Gate-drain capacitance | 0.0 | F |
| `CGS` | Gate-source capacitance | 0.0 | F |
| `FC` | Forward bias depletion capacitance coeff | 0.5 | - |
| `IKF` | Corner current for beta knee | ∞ | A |
| `NR` | Emission coefficient (reverse) | 1.0 | - |
| `BR` | Reverse beta | 0.1 | - |

### **Implementation Plan**

#### **Step 1: Grammar Extension** (30 min)
```pest
// src/frontends/pest/spice.pest
JFET = { 
    ^"J" ~ identifier ~ identifier ~ identifier ~ identifier ~ identifier 
}

MODEL_TYPE = { ^"D" | ^"NPN" | ^"PNP" | ^"NMOS" | ^"PMOS" | ^"NJF" | ^"PJF" }
```

#### **Step 2: JFET Struct** (1 hour)
```rust
// src/models/jfet/mod.rs
#[derive(Debug, Clone)]
pub struct JfetOptions {
    pub beta: Numeric,
    pub vto: Numeric,
    pub lambda: Numeric,
    pub is: Numeric,
    pub n: Numeric,
    pub pb: Numeric,
    pub cgd: Numeric,
    pub cgs: Numeric,
    pub fc: Numeric,
    pub ikf: Numeric,
    pub nr: Numeric,
    pub br: Numeric,
}

pub enum ChannelType {
    NChannel,  // NJF
    PChannel,  // PJF
}
```

#### **Step 3: DC Current Model** (2 hours)
```rust
// src/models/jfet/jfet0.rs
impl Jfet0Bundle {
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 4> {
        let v_gs = v_gate - v_source;
        let v_ds = v_drain - v_source;
        let sign = self.options.channel_type.sign();  // +1 NJF, -1 PJF
        
        let i_ds = if cutoff(v_gs, vto) {
            0.0
        } else if triode(v_ds, v_gs, vto) {
            beta * ((v_gs - vto) * v_ds - v_ds.powi(2) / 2.0)
        } else {
            beta / 2.0 * (v_gs - vto).powi(2)
        } * (1.0 + lambda * v_ds) * sign;
        
        // Stamp currents...
    }
}
```

#### **Step 4: Capacitance Stamping** (1 hour)
```rust
// Gate junction capacitances (similar to MOSFET)
pub fn capacitances(&self, v_gd: Numeric, v_gs: Numeric) -> (Numeric, Numeric) {
    let c_gd = junction_capacitance(v_gd, self.options.cgdo, self.options.pb, self.options.fc);
    let c_gs = junction_capacitance(v_gs, self.options.cgso, self.options.pb, self.options.fc);
    (c_gd, c_gs)
}
```

#### **Step 5: Tests** (1 hour)
- [ ] NJF saturation current
- [ ] PJF saturation current (polarity check)
- [ ] Triode region
- [ ] Cutoff region
- [ ] Capacitance stamping
- [ ] KCL verification

**Total Effort: ~6-8 hours**

---

## 2️⃣ **Voltage-Controlled Switch (SW)**

### **Why Switches?**
- ✅ Extremely simple (~150 LOC)
- ✅ Only 4 parameters
- ✅ High utility: digital logic, relays, multiplexers
- ✅ Linear resistance model (no complex equations)

### **SPICE Syntax**
```spice
* Voltage-controlled switch
S1 node1 node2 ctrl+ ctrl- SW_MODEL
.model SW_MODEL SW(RON=1 ROFF=1e6 VON=0.5 VOFF=0.0)
```

### **Parameters** (4 total)
| Name | Description | Default | Unit |
|------|-------------|---------|------|
| `RON` | On resistance | 1.0 | Ω |
| `ROFF` | Off resistance | 1e6 | Ω |
| `VON` | Control voltage to turn on | 0.0 | V |
| `VOFF` | Control voltage to turn off | 0.0 | V |

### **Implementation**

#### **Step 1: Grammar** (15 min)
```pest
SWITCH = {
    ^"S" ~ identifier ~ identifier ~ identifier ~ identifier ~ identifier
}

MODEL_TYPE = { ^"SW" | ^"CSW" }
```

#### **Step 2: Switch Model** (45 min)
```rust
// src/models/switch/mod.rs
#[derive(Debug, Clone)]
pub struct SwitchOptions {
    pub ron: Numeric,
    pub roff: Numeric,
    pub von: Numeric,
    pub voff: Numeric,
}

pub struct SwitchBundle {
    pub name: Arc<str>,
    pub node1: usize,
    pub node2: usize,
    pub ctrl_pos: usize,
    pub ctrl_neg: usize,
    pub options: SwitchOptions,
}

impl SwitchBundle {
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
        let v_ctrl = x_vec[self.ctrl_pos] - x_vec[self.ctrl_neg];
        
        // Smooth transition between RON and ROFF
        let r = if v_ctrl >= self.options.von {
            self.options.ron
        } else if v_ctrl <= self.options.voff {
            self.options.roff
        } else {
            // Linear interpolation in transition region
            let ratio = (v_ctrl - self.options.voff) / (self.options.von - self.options.voff);
            self.options.roff - ratio * (self.options.roff - self.options.ron)
        };
        
        let g = 1.0 / r;
        
        // Stamp conductance matrix
        Triples::new(&[
            (self.node1, self.node1, g),
            (self.node2, self.node2, g),
            (self.node1, self.node2, -g),
            (self.node2, self.node1, -g),
        ])
    }
}
```

#### **Step 3: Tests** (30 min)
- [ ] Switch ON (low resistance)
- [ ] Switch OFF (high resistance)
- [ ] Transition region
- [ ] KCL verification

**Total Effort: ~1.5 hours**

---

## 3️⃣ **Current-Controlled Switch (CSW)**

### **Why CSW?**
- ✅ Same complexity as SW
- ✅ Completes switch family
- ✅ Useful for current-sensing applications

### **SPICE Syntax**
```spice
* Current-controlled switch
W1 node1 node2 VSENSE CSW_MODEL
.model CSW_MODEL CSW(RON=1 ROFF=1e6 ION=1mA IOFF=0mA)
```

### **Implementation**
- Identical to SW, but control signal is current through voltage source
- Reuse 90% of SW code

**Total Effort: ~1 hour**

---

## 📊 **Summary**

| Device | LOC | Parameters | Effort | Priority |
|--------|-----|------------|--------|----------|
| **JFET (NJF/PJF)** | ~400 | 12 | 6-8h | P1 |
| **SW** | ~150 | 4 | 1.5h | P1 |
| **CSW** | ~50 | 4 | 1h | P2 |
| **Total** | ~600 | - | **8-10h** | - |

---

## 🎯 **Implementation Order**

### **Day 1: JFET Core (4 hours)**
1. Grammar extension (30 min)
2. JFET struct + ChannelType (1h)
3. DC current equations (2h)
4. Basic tests (30 min)

### **Day 2: JFET Complete (4 hours)**
1. Capacitance stamping (1h)
2. Full test suite (2h)
3. Documentation (30 min)
4. Code cleanup (30 min)

### **Day 3: Switches (2.5 hours)**
1. SW implementation (1.5h)
2. CSW implementation (1h)
3. Tests + cleanup (30 min)

---

## ✅ **Acceptance Criteria**

- [ ] All existing 796 tests still pass
- [ ] JFET: 10+ tests (NJF/PJF, triode/saturation/cutoff)
- [ ] SW: 5+ tests (on/off/transition)
- [ ] CSW: 3+ tests (on/off/transition)
- [ ] ci.py compliance (0 for-loops, 0 deep indents)
- [ ] Documentation in notes/
- [ ] SPICE netlist examples

---

## 🚀 **After Quick Wins**

Once JFET + switches are done, you'll have:
- ✅ **15 device types** (up from 12)
- ✅ **Complete analog switch support** (JFET + SW + CSW)
- ✅ **Foundation for advanced FETs** (MESFET, HFET patterns)
- ✅ **~850 new lines** of well-tested code

**Next phase**: BSIM3 (industry standard MOSFET) or VDMOS (power electronics)

---

**Ready to start?** I recommend beginning with **JFET** - it's the most valuable quick win!
