# Splice v2 Syntax (settled)

## 1) Defaults / scope
- **Splice parser** is the default parser (this syntax).
- **ngspice parser** is separate, with its own pest syntax, selected explicitly at invocation.
- No `*`/`;` comments, no `end` keyword in Splice syntax.

## 2) Lexical
- Case-sensitive everywhere (identifiers, nodes, ports, params, options, models, enums, refs).
- Comments: `// ...` only.
- Identifiers: `[A-Za-z_][A-Za-z0-9_]*`.
- Nodes: identifiers or numeric nets; `0` is global reference.
  - `dom: e` => `0` is 0V ground.
  - `dom: t` => `0` is 0K thermal ground (absolute Kelvin); ambient must be explicit.
- Literals: numbers (`10`, `0.004`, `1e-6`), strings `"..."`, bools `true|false`, enum idents (e.g. `e`, `t`, `dec`, `lin`, `oct`).
- Suffixes (case-sensitive, fixed): `f p n u m k meg g t` (`m`=milli, `meg`=mega). `M`/`MEG` => error.
- Expressions (const-evaluable only): literal | identifier | unary `+/-` | binary `+ - * /` | parentheses. No functions. Identifiers resolve to in-scope `option`/`param` consts.

## 3) Statements
```text
option <key> = <expr>
param <name> = <expr>                        // only inside subckt body
model <name> <kind> { <params> }
subckt <name> ( <ports> ) { <body> }
<Name> ( <ports> ) { <params> }              // device/instance
<Name> { <params> }                          // allowed when port list is empty/omittable (e.g. K)
sim <analysis> { <params> }
sim op                                       // block optional when no params
step param <target> { <params> }
ic { <node>: <expr>, ... }                   // top-level only
```

## 4) Ports (Python-style binding)
- Canonical short port names per family:
  - `V/I`: `(p, n)`
  - `R/C/L`: `(p, n, *, th)` (`th` keyword-only, optional)
  - `D`: `(a, c, *, th)`
  - `Q`: `(c, b, e, *, s, th)`
  - `M`: `(d, g, s, b, *, th)`
  - `J`: `(d, g, s, *, th)`
- Binding rules: positional first; no positional after named; no duplicate binding; missing required port => error.
- Optional ports are keyword-only (never positional). `th` is keyword-only.
- `th` is supported now for `R`; reserved but rejected until implemented for other kinds.
- Empty port list `()` is allowed; for devices with no ports (e.g. `K`) the port list may be omitted.

## 5) Params / values
- `{ key: value, ... }` named params (comma/newline separated).
- Single leading positional primary value allowed (sugar), then named params; no positional after named.
  - `R -> r`
  - `C -> c`
  - `L -> l`
  - `V (dom:e) -> dc`
  - `V (dom:t) -> temp`
  - `I (dom:e) -> dc`
  - `I (dom:t) -> p` (power, watts)
  - `D/Q/M/J` no primary sugar
- Unknown/conflicting/duplicate keys => error.

## 6) Domain (explicit)
- `dom: e | t` (enum ident). Default `dom: e`.
- `e` = electrical (V, A, Ohm, F, H). `t` = thermal (Kelvin, K/W, J/K, W).
- Domain selected explicitly (no node-name inference). Mixed-domain connections => error.
- `dom:t` forbidden for `L` and `K`.
- Thermal coupling port `th` reads junction temperature and injects `P_diss` same Newton step (full Jacobian); absent => no thermal unknowns/stamps.

## 7) Options / temperature (Kelvin)
```text
option temp = 300.15
option abstol = 1e-12
option reltol = 1e-3
option gmin = 1e-12
option itl1 = 100
option itl4 = 25
option method = "trap"   // e.g. "be" | "trap" | "gear2"
```
- Single temperature reference: `temp` (Kelvin). Used as simulation temperature and default device reference (`tnom`/`tref`) for temperature coefficients.

## 8) Devices / models (reuse kinds)
```text
V1(in, 0) { 10 }                                // electrical V, dc=10
Vamb(tamb, 0) { temp, dom: t }                  // thermal temp source (K)
Rload(in, 0, th: tj) { r: 10, tc1: 0.004 }      // electrical R + thermal port
Rth(tj, tamb) { 50, dom: t }                    // thermal resistance (K/W)
Cth(tj, tamb) { 10m, dom: t }                   // thermal capacitance (J/K)
Ihp(tj, 0) { 2, dom: t }                        // thermal power/heat source (W)

model r_th resistor { r: 1k, tc1: 0.004, tc2: 0, tnom: 300.15 }
R3(in, 0, th: tj) { model: r_th }
R4(in, 0) { model: r_th, r: 2k }                // instance override
```
- V source: electrical keys `dc/ac/tran/...`; thermal key `temp` (with `dom: t`). Mutually exclusive.
- R: `r, tc1, tc2, tnom, kf, af, model`
- C: `c, ic`; L: `l, ic`
- D/Q/M/J: `model` + supported instance overrides.

### Model statement
```text
model <name> <kind> { <params> }
```
Canonical kinds (supported set follows implementation): `resistor, capacitor, inductor, vsource, isource, diode, npn, pnp, nmos, pmos, njf, pjf, vswitch, iswitch`.
- Instance may be inline-only, model-only, or model+overrides.
- Overrides apply to that instance only.
- `model` must resolve to existing compatible model.
- `dom` is on instances only (not on models).

## 9) Controlled sources
```text
E1(p, n, cp, cn) { gain: 10 }        // VCVS
G1(p, n, cp, cn) { gm: 1m }          // VCCS
F1(p, n) { ctrl: Vsense, gain: 2 }  // CCCS
H1(p, n) { ctrl: Vsense, gain: 1k } // CCVS
```
Expression/value-form extensions may be added later.

## 10) Coupling (K, no ports)
```text
L1(p, n) { 1m }
L2(p, n) { 1m }
K1 { l1: L1, l2: L2, k: 0.99 }   // port list omitted (or K1() {...})
```
- `l1`, `l2` are inductor instance names; `k` is coupling coefficient.

## 11) Waveforms (named args)
```text
V2(in, 0) { tran: pulse(v1: 0, v2: 5, td: 0, tr: 1n, tf: 1n, pw: 1u, per: 2u) }
V3(in, 0) { tran: sin(offset: 0, amplitude: 1, freq: 1k, delay: 0, damping: 0, phase: 0) }
V4(in, 0) { tran: pwl(pairs: [0, 0, 1m, 5, 2m, 0]) }
```

## 12) Analyses
```text
sim op
sim dc { src: V1, start: 0, stop: 5, step: 1 }
sim dc { src: V1, start: 0, stop: 5, step: 1, src2: V2, start2: 0, stop2: 3, step2: 1 }
sim tran { tstep: 100m, tstop: 10, tstart: 0, uic: false, maxstep: 1m }
sim ac { mode: dec, points: 10, fstart: 1, fstop: 1meg }
sim noise { out: out, ref: 0, src: V1, mode: dec, points: 10, fstart: 1, fstop: 1meg }
```
- `ac/noise` mode enum: `dec|lin|oct`.
- Noise `out/ref` are node identifiers (node IDs).
- `dc` supports one or two source sweeps (flat form: `src/start/stop/step` and optional `src2/start2/stop2/step2`).
- Thermal active in `ac/noise` => warning, thermal contribution omitted.

## 13) Step (separate command)
```text
step param R1.r { start: 1k, stop: 10k, step: 1k }
step param temp { list: [273.15, 300.15, 373.15] }
```
- Top-level command (not inside `sim`).
- Target is a typed ref: device param (`R1.r`, `V1.dc`) or option (`temp`).
- Scope: global sweep spec (applies to simulation runs like ngspice `.step`).

## 14) Initial conditions (top-level only)
```text
ic { out: 0, tj: 300.15 }
sim tran { tstep: 1u, tstop: 1m, uic: true }
```
- Keys are node names; values are const expressions (V for electrical, K for thermal).
- Device-level `ic:` params are not used; initial conditions are top-level only.

## 15) Subcircuits
```text
subckt divider(p, n, out) {
  param r1 = 1k
  param r2 = 2k
  R1(p, out) { r: r1 }
  R2(out, n) { r: r2 }
}

X1(in, 0, vout) { subckt: divider, r1: 2k, r2: 2k }
```
- `subckt <name> ( <ports> ) { <body> }`; ports use normal binding rules.
- Body may contain `param`, `model`, devices, instances, nested `subckt` definitions.
- `param <name> = <expr>` declares local const param/default.
- Instance: `X... (ports) { subckt: <name>, <param overrides...> }`.
- Nested subckt definitions allowed.
- Body can reference global models; local models allowed (scoped).
- `0` is global and can be referenced inside subcircuits.
- `subckt` is distinct from `model`.

## 16) Namespaces / resolution
- Separate namespaces: nodes, devices, models, subckts, options/params.
- Case-sensitive in all namespaces.
- `0` is reserved global reference node.

## 17) Validation (must error)
- Unknown key/port/option/model/device/subckt; duplicate binding; positional after named.
- Mixed-domain connection; conflicting domain/param keys (e.g. `temp` with `dom:e`, `dc` with `dom:t`).
- `dom:t` on `L`/`K`.
- `th` used on unsupported device kind (reserved, rejected until implemented).
- Optional port passed positionally.
- Bad/unresolved const expression or unresolved identifier/ref.
- Using `M`/`MEG` suffix.

## 18) Canonical electro-thermal example
```text
// Kommentar
option temp = 300.15

V1(in, 0) { 10 }
Rload(in, 0, th: tj) { r: 10, tc1: 0.004 }
Vamb(tamb, 0) { temp, dom: t }
Rth(tj, tamb) { 50, dom: t }
Cth(tj, tamb) { 10m, dom: t }

sim tran { tstep: 100m, tstop: 10 }
```
Expected steady state: `Tj = 550.15K`.
