# KiCad Frontend Guide

This document describes the KiCad schematic frontend for the Splice circuit simulator.

## Overview

The KiCad frontend (`.kicad_sch` files) allows you to simulate circuits designed in KiCad. The frontend parses KiCad schematic files and converts them into simulation-ready data structures.

## Supported Components

### Passive Components

| Prefix | Component | KiCad Pins | Notes |
|--------|-----------|------------|-------|
| R | Resistor | 1=+, 2=- | Value in ohms (e.g., "1k", "100") |
| C | Capacitor | 1=+, 2=- | Value in farads (e.g., "1u", "100n") |
| L | Inductor | 1=+, 2=- | Value in henries (e.g., "10m", "100u") |

### Active Components

| Prefix | Component | KiCad Pins | Notes |
|--------|-----------|------------|-------|
| V | Voltage Source | 1=+, 2=- | DC value in volts. Creates branch variable for MNA |
| I | Current Source | 1=+, 2=- | DC value in amperes |
| Q | BJT Transistor | 1=Collector, 2=Base, 3=Emitter | Supports model parameters |
| M | MOSFET | 1=Drain, 2=Gate, 3=Source | Supports model parameters |

### Controlled Sources

| Prefix | Type | KiCad Pins | Notes |
|--------|------|------------|-------|
| E | VCVS (Voltage-Controlled Voltage Source) | 1=Out+, 2=Out-, 3=Ctrl+, 4=Ctrl- | Gain from value field |
| G | VCCS (Voltage-Controlled Current Source) | 1=Out+, 2=Out-, 3=Ctrl+, 4=Ctrl- | Transconductance from value |
| F | CCCS (Current-Controlled Current Source) | 1=Out+, 2=Out-, 3=CtrlRef | Gain from value. Pin 3 references controlling voltage source |
| H | CCVS (Current-Controlled Voltage Source) | 1=Out+, 2=Out-, 3=CtrlRef | Transresistance from value. Pin 3 references controlling voltage source |

### Current-Controlled Sources (CCCS/CCVS)

CCCS and CCVS require sensing current through another element. In SPICE, this is done by inserting a 0V voltage source in series with the controlling branch.

**KiCad Implementation:**
- Place a 0V voltage source (e.g., `V2`) in series with the controlling branch
- Connect pin 3 of the CCCS/CCVS to the net containing the controlling source reference
- The branch variable is automatically constructed as `{source_ref}#branch`

**Example:**
```
# Controlling branch: current through V2
V2 (0V source) in series with R1
F1 CCCS with pin 3 connected to net "V2"
# The controlling branch variable becomes "V2#branch"
```

## Power Symbols and No-Connect Markers

### Power Symbols

Power symbols (references starting with `#PWR`) represent power/net ties in KiCad schematics. They are used to indicate global power connections like VCC, GND, +3.3V, etc.

**KiCad Format:**
```kicad
(symbol (lib_id "power:VCC") (at 0 50)
  (property "Reference" "#PWR01")
  (property "Value" "VCC")
  (pin "1" (net "VCC"))
)
(power_flag (at 0 50) (label "VCC") (uuid ...))
```

**Behavior:**
- Power symbols are recognized and logged during parsing
- They are NOT converted to simulation elements (treated as net connection points)
- Nets connected to power symbols are treated as regular nets for simulation
- Power flags (`power_flag`) are parsed and stored but don't affect simulation behavior

**Example:**
```kicad
# VCC power rail
(symbol (lib_id "power:VCC") (at 0 50)
  (property "Reference" "#PWR01")
  (property "Value" "VCC")
  (pin "1" (net "VCC"))
)
# GND power rail
(symbol (lib_id "power:GND") (at 100 50)
  (property "Reference" "#PWR02")
  (property "Value" "GND")
  (pin "1" (net "GND"))
)
```

### No-Connect Markers

No-connect markers (`no_connect`) indicate pins that are intentionally left unconnected. They prevent warnings about unconnected pins during simulation.

**KiCad Format:**
```kicad
(no_connect (at 50 125) (pin (ref "C1") (pin "2")) (uuid ...))
```

**Behavior:**
- No-connect markers are parsed and stored
- Pins marked as no-connect are recognized during component processing
- Components with all pins marked as no-connect are skipped
- Components with some no-connect pins are still processed (useful for transistors with unused pins)

**Example:**
```kicad
# Capacitor with pin 2 intentionally unconnected
(symbol (lib_id "Device:C") (at 50 100)
  (property "Reference" "C1")
  (property "Value" "100n")
  (pin "1" (net "OUT"))
  (pin "2" (net "NC_NET"))
)
(no_connect (at 50 125) (pin (ref "C1") (pin "2")) (uuid ...))

# BJT with emitter intentionally unconnected
(symbol (lib_id "Device:Q_NPN_BJT") (at 150 50)
  (property "Reference" "Q1")
  (property "Value" "Q2N2222")
  (pin "1" (net "OUT"))
  (pin "2" (net "BASE_CTRL"))
  (pin "3" (net "GND"))
)
(no_connect (at 150 75) (pin (ref "Q1") (pin "3")) (uuid ...))
```

## Value Format

Component values support standard SPICE suffixes:

| Suffix | Multiplier | Example |
|--------|------------|---------|
| T | 1e12 | 1T = 1,000,000,000,000 |
| G | 1e9 | 1G = 1,000,000,000 |
| meg | 1e6 | 1meg = 1,000,000 |
| k | 1e3 | 1k = 1,000 |
| (none) | 1 | 100 = 100 |
| m | 1e-3 | 1m = 0.001 |
| u / µ | 1e-6 | 1u = 0.000001 |
| n | 1e-9 | 1n = 0.000000001 |
| p | 1e-12 | 1p = 0.000000000001 |
| f | 1e-15 | 1f = 0.000000000000001 |

## SPICE Directives

KiCad allows embedding SPICE directives in schematics. The following simulation commands are supported:

### Operating Point Analysis
```spice
.op
```
No parameters required.

### Transient Analysis
```spice
.tran <tstep> <tstop> [tstart]
```
- `tstep`: Time step for printing/plotting
- `tstop`: Stop time
- `tstart`: Start time (optional, default: 0)

**Example:** `.tran 1n 100n`

### DC Sweep
```spice
.dc <src> <start> <stop> <step>
```
- `src`: Source name to sweep (e.g., V1)
- `start`: Start value
- `stop`: Stop value
- `step`: Step size

**Example:** `.dc V1 0 5 0.1`

### AC Analysis
```spice
.ac <type> <npoints> <fstart> <fstop>
```
- `type`: Frequency sweep type (`lin`, `dec`, `oct`)
- `npoints`: Number of points
- `fstart`: Start frequency
- `fstop`: Stop frequency

**Example:** `.ac dec 10 1 1Meg`

## Usage

### Creating a KiCad Schematic for Simulation

1. **Place components** using standard KiCad symbols
2. **Set component values** in the Value field (use SPICE suffixes)
3. **Add simulation directives** using a text field or SPICE directive symbol
4. **Connect nets** as usual in KiCad
5. **Save** with `.kicad_sch` extension

### Example Circuit: Voltage Divider

```kicad
(kicad_sch (version 20221101) (generator eeschema)
  (symbol (lib_id "Device:R") (at 25 50)
    (property "Reference" "R1")
    (property "Value" "1k")
    (pin "1" (net "N-001"))
    (pin "2" (net "OUT"))
  )
  (symbol (lib_id "Device:R") (at 25 100)
    (property "Reference" "R2")
    (property "Value" "2k")
    (pin "1" (net "OUT"))
    (pin "2" (net "GND"))
  )
  (symbol (lib_id "Device:V") (at 0 50)
    (property "Reference" "V1")
    (property "Value" "5")
    (pin "1" (net "N-001"))
    (pin "2" (net "GND"))
  )
  (net (name "N-001") (node (ref "V1") (pin "1")) (node (ref "R1") (pin "1")))
  (net (name "OUT") (node (ref "R1") (pin "2")) (node (ref "R2") (pin "1")))
  (net (name "GND") (node (ref "V1") (pin "2")) (node (ref "R2") (pin "2")))
)
```

### Example: CCCS with Current Sensing

```kicad
# Sensing current through R1
(symbol (lib_id "Device:V") (at 50 100)
  (property "Reference" "V_sense")
  (property "Value" "0")  ; 0V for current sensing
  (pin "1" (net "N-001"))
  (pin "2" (net "N-002"))
)
(symbol (lib_id "Device:F") (at 125 50)
  (property "Reference" "F1")
  (property "Value" "2")  ; Gain = 2
  (pin "1" (net "OUT+"))
  (pin "2" (net "OUT-"))
  (pin "3" (net "V_sense"))  ; References V_sense for current
)
```

## Global Labels and Hierarchical Sheets

### Global Labels

Global labels connect nets across all sheets in a design. All global labels with the same name are electrically connected, regardless of which sheet they appear on.

**KiCad Format:**
```kicad
(global_label "PWR"
  (shape input)  ; input, output, bidirectional, tri_state, passive
  (at 100 50 0)
  (effects (font (size 1.27 1.27)))
  (uuid "unique-id")
)
```

**Usage:**
- Use global labels for power nets (VCC, GND, +3.3V, etc.)
- Use for signals that need to connect across multiple sheets
- All global labels with the same name share the same net

**Example:**
```kicad
(global_label "GND"
  (shape passive)
  (at 50 100 0)
)
(global_label "VCC"
  (shape input)
  (at 50 80 0)
)
```

### Hierarchical Sheets

Hierarchical sheets allow you to organize complex designs into multiple levels. The frontend provides basic support for parsing hierarchical sheet structures.

**KiCad Format:**
```kicad
(sheet
  (at 300 50)
  (size 100 100)
  (uuid "sheet-uuid")
  (property "Sheetname" "ChildSheet"
    (at 300 49 0)
    (effects (font (size 1.27 1.27)) (justify left bottom))
  )
  (property "Sheetfile" "child_sheet.kicad_sch"
    (at 300 151 0)
    (effects (font (size 1.27 1.27)) (justify left top))
  )
  (pin "INPUT" input
    (at 300 75 180)
    (effects (font (size 1.27 1.27)) (justify right))
    (uuid "pin-uuid")
  )
  (pin "OUTPUT" output
    (at 300 100 180)
    (effects (font (size 1.27 1.27)) (justify right))
    (uuid "pin-uuid")
  )
)
```

**Hierarchical Labels:**
```kicad
(hierarchical_label "SIGNAL_OUT"
  (shape output)
  (at 150 75 0)
  (effects (font (size 1.27 1.27)))
)
```

**Notes:**
- Sheet pins define the interface between parent and child sheets
- Hierarchical labels in child sheets must match sheet pin names in parent
- Current implementation parses sheet structure but does not recursively load child sheets
- For full simulation, use global labels to connect across sheets

### Power Flags

Power flags indicate power/net tie connections:
```kicad
(power_flag
  (at 100 50)
  (label "VCC")
)
```

## Limitations and Unsupported Features

### Currently Unsupported
- Subcircuits (`.subckt`)
- Model libraries (`.lib`, `.include`)
- Temperature analysis (`.temp`)
- Noise analysis (`.noise`)
- Distortion analysis (`.disto`)
- Parameter sweeps (`.step`)
- Full hierarchical sheet recursion (child sheets not automatically loaded)

### Component Limitations
- Diodes: Basic support only
- Transistors: Simplified models (BJT0, MOS0)
- Controlled sources: Require explicit controlling elements

### Error Messages

When encountering unsupported features, the frontend will:
1. Log a trace message with the component reference
2. Skip the unsupported component
3. Continue parsing remaining components

For critical errors (invalid values, missing files), parsing will fail with a descriptive error message.

## Testing

Test files are located in `src/frontends/tests/kicad_files/`:

### Basic Components
- `test_resistor.kicad_sch` - Basic resistor
- `test_voltage_divider.kicad_sch` - Voltage divider with source
- `test_rc_circuit.kicad_sch` - RC filter
- `test_rlc_circuit.kicad_sch` - RLC circuit
- `test_bjt_amplifier.kicad_sch` - BJT amplifier
- `test_mosfet_switch.kicad_sch` - MOSFET switch

### Controlled Sources
- `vcvs_test.kicad_sch` - VCVS example
- `vccs_test.kicad_sch` - VCCS example
- `cccs_test.kicad_sch` - CCCS example
- `ccvs_test.kicad_sch` - CCVS example

### Advanced Features
- `power_symbols_test.kicad_sch` - Power symbols (#PWR) and power flags
- `no_connect_test.kicad_sch` - No-connect markers for unconnected pins
- `global_labels_test.kicad_sch` - Global labels for cross-sheet connections
- `hierarchical_sheet_test.kicad_sch` - Hierarchical sheet references

Run tests with:
```bash
cargo test --lib kicad
```

## Implementation Notes

### Net Mapping
The frontend builds a net map connecting component pins to net names. This allows flexible component placement while maintaining correct connectivity.

### Branch Variables
Voltage sources (V, H) and current-controlled sources (F, H) require branch variables for Modified Nodal Analysis (MNA). These are automatically created with the naming pattern `{ref}#branch`.

### Variable Creation
Nodes are created on-demand with lazy initialization. The first reference to a net name creates the corresponding voltage variable.

## Troubleshooting

### "Component skipped" in logs
- Check component reference prefix (R, C, L, V, I, Q, M, E, G, F, H)
- Ensure component has valid pins connected to nets

### "Invalid value" error
- Check value format (no spaces, valid suffix)
- Use decimal point for fractions (e.g., "4.7k" not "4k7")

### CCCS/CCVS not working
- Ensure controlling voltage source exists
- Verify pin 3 is connected to the net containing the source reference
- Check that controlling source has a branch variable (all V sources do)

## References

- KiCad Schematic File Format: https://dev-docs.kicad.org/en/file-formats/
- SPICE Device Models: https://ngspice.sourceforge.io/docs/ngspice-manual.pdf
