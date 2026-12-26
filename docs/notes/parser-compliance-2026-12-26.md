# Parser Compliance Audit (2026-12-26)

Audit of the two netlist frontends against classic SPICE (Berkeley SPICE2/3)
and ngspice syntax. Probe harness: `reports/parser_audit/probe.py`
(gitignored, re-runnable) - ~45 decks run through both frontends with
`target/debug/splice.exe`.

## Architecture

The two frontends are **layered**, not parallel:

- `SpiceFrontend` (`spice.pest`; `.cir`/`.lib`, `-f spice`) parses the core
  deck language: elements, models, subcircuits, dot directives.
- `NgspiceFrontend` (`ngspice.pest` + `ngspice.rs`; `.sp`/`.net`,
  `-f ngspice`) is a **preprocessor** - title line, `*`/`;`/`$` comments,
  `+` continuations, `.control` blocks, `.param`, `.options` - that
  normalizes the deck and delegates every element/model to the spice
  grammar.

ngspice compliance = ngspice layer ∩ spice grammar.

## 1. Spice parser vs classic SPICE

### Compliant

| Category | Details |
|---|---|
| Elements | R, C, L, K, D, Q (3/4 nodes), M, J, V, I, E, G, F, H, S, W, X-subcircuits (deferred instantiation, named pins) |
| Waveforms | Space-separated `PULSE`/`SIN`/`STEP` with SI suffixes; `DC`/`AC` keywords; pure-AC sources |
| Numbers | SI suffixes incl. `T/G/MEG/K/m/u/n/p/f/mil/µ`, `MEG`≠`m` correct, trailing units (`10kOhm`, `5V`) |
| Models | `.model` with paren param lists for D, NPN/PNP, NMOS/PMOS, NJF/PJF, SW, CSW |
| Directives | `.op`, `.dc`, `.ac`, `.tran`, `.options gmin/rshunt/autotune`, `.include` (path-resolving, tested), `.end` optional |
| Structure | Title optional - deliberate deviation, documented decision 2026-12-18 |

### Gaps (probed, ordered by impact)

| # | Gap | Probe | Severity |
|---|---|---|---|
| 1 | **Parenthesized waveform forms** `PULSE(...)`, `SIN(...)`, `EXP(...)`, `PWL(...)`, `SFFM(...)` rejected - the canonical form in ngspice/vendor decks (space-separated is the looser LTspice style) | S04-S08 | High |
| 2 | **`+` continuation lines** rejected in the spice frontend (the ngspice layer handles them; classic decks routinely continue long M/`.model` lines) | S26 | High for standalone `.cir` |
| 3 | **Instance parameters** rejected: M `W=`/`L=`, D/Q/J area factor, `R1 1 2 RMOD 1k` (element + model name), C/L `IC=` | S13-S17 | High |
| 4 | **Missing elements**: `B` behavioral, `E/G` `POLY(n)` and `VALUE={...}` behavioral forms, `T`/`O` transmission lines | S20-S24 | Medium (features) |
| 5 | **Missing directives**: `.ic`, `.nodeset`, `.lib`, `.param`, `.func`, `.four`, `.print/.plot`, `.tf`, `.noise`, `.pz`, `.sens`, `.measure`, `.temp`, `.global`; `.options` beyond gmin/rshunt/autotune (reltol/abstol/temp/maxiter/method exist only in the ngspice layer) | S30-S42 | Medium |
| 6 | **`.5` leading-dot numbers** rejected (`VALUE` requires a digit before the dot) | S12 | Low, trivial fix |
| 7 | **`gnd` ground alias** not recognized - becomes an ordinary node, singular matrix | S29 | Low, trivial fix |

## 2. ngspice frontend vs ngspice

### Compliant

| Feature | Status |
|---|---|
| Title line always consumed (warns when the first line starts with `.`) | yes |
| `*` comments, `;`/`$` inline comments (quote-aware) | yes |
| `+` continuation lines joined to the previous statement | yes |
| `.control` blocks: `op`/`tran`/`ac`/`dc`/`option`/`run`/`quit`/`exit` | yes |
| `.param name=value` + `{name}` substitution (sequential, param-on-param) | yes |
| `.options` gmin/rshunt/reltol/abstol/temp/maxiter/method(trap/gear/be)/autotune | yes |
| **AC sweep semantics**: `dec`/`oct` rescaled to per-decade/octave; Splice-native decks keep whole-sweep semantics (`rescale_ac_sweep`) | yes |
| `.include` with path resolution, `.end` stops the deck, unknown dot directives silently ignored | yes |

### Gaps

| # | Gap | Probe | Severity |
|---|---|---|---|
| 1 | **`{expr}` not evaluated** - only literal `{name}` substitution; `{rv*2}`, `{1/sqrt(2)}` hard-error (tracked in the todo's Next Steps) | N09 | High |
| 2 | **`.temp` ignored** while `.options temp=` works - vendor decks commonly carry `.temp` | N11 | Medium |
| 3 | **`.control` command language**: only 5 commands mapped; `let/plot/print/meas/set/foreach/while/...` silently ignored (no output manipulation) | N06 | Medium (by design, but silent) |
| 4 | `.step`, `.measure/.meas`, `.four`, `.func`, `.global`, `.if/.else`, `.save` accepted silently without effect | N15/N16 | Medium (silent) |
| 5 | **`${name}` substitution is dead code** - the `$` inline-comment stripper removes `${name}` before substitution; the doc comment claims support, the tests only cover `{name}` | N08 | Low |
| 6 | `gnd` alias not mapped to ground (inherited from the spice grammar) | N13 | Low, trivial fix |

### Cross-cutting find (both frontends)

- **`.model ... CSW (it=... ih=...)` rejected**: the grammar `MODEL_PARAMS`
  allowlist has `ION/IOFF` but not `IT/IH` - which is what
  `CswBundle::resolve_model` reads. The current-controlled switch threshold
  cannot be set from a netlist at all (the resolve maps `vt`/`vh` instead).

## Verdict

- **Spice parser**: solid on the core deck language (all element letters it
  targets, models, subcircuits, analyses), but not a drop-in classic-SPICE
  parser: parenthesized waveforms, continuations, instance parameters and
  the IC/initial-condition directives are missing. It parses the tight,
  single-line, space-separated dialect.
- **ngspice parser**: the dialect layer is a good match, but full ngspice
  decks break on the inherited spice-grammar gaps plus expression
  evaluation.

## Recommended follow-up order

1. Parenthesized waveform forms (highest impact; careful grammar change -
   the pest `Rule`-change lesson applies)
2. CSW `IT`/`IH` allowlist fix (tiny)
3. `gnd` ground alias (tiny)
4. `.5` leading-dot numbers (tiny)
5. `.temp` + `.options` parity between the frontends
6. Instance parameters / `IC=` (medium)
