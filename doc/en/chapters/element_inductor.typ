= Element: Inductor

The Resistor Module. As every module this module encapsulates exerything regarding a resistor bundle This includes parsing from various formats as well as the conductance-behaviour.

== Structure

`InductorBundle` - Previous current through the inductor for transient simulation This stores the current from the last time step for proper integration History of currents for multi-step integration methods (BDF) history[0] = most recent, history[1] = previous, etc.

== Public API

### `new()`

Creates a new `InductorBundle` object.
*Arguments:*
* `name` - The name of the inductor bundle.
- `node0` - The first node of the inductor.
- `node1` - The second node of the inductor.
- `value` - The value of the inductor.
*Returns:*
A new `InductorBundle` object.

### `name()`

Returns the name of the inductor bundle.

[Example]
```
pub fn name(&self) -> Arc<str> {
```

### `previous_current()`

Returns the previous current through the inductor

[Example]
```
pub fn previous_current(&self) -> Numeric {
```

### `current_history()`

Returns the current history for multi-step methods (BDF) history[0] = most recent, history[1] = previous, etc.

[Example]
```
pub fn current_history(&self) -> &[Numeric] {
```

### `update_previous_current()`

Updates the previous current for transient simulation This should be called after each time step with the current current

[Example]
```
pub fn update_previous_current(&mut self, current: Numeric) {
```

### `triples()`

Returns the triples representing the inductor's contribution to matrix A. If `delta_t` is provided, the transient resistance is calculated using Euler integration.
*Arguments:*
* `delta_t` - Optional time step for transient simulation.

[Example]
```
pub fn triples(&self, delta_t: Option<&Numeric>) -> Triples<Numeric, 4> {
```

### `triple_idx()`

Returns the triples indices.

[Example]
```
pub fn triple_idx(&self) -> Option<TripleIdx<4>> {
```

### `node0_idx()`

Returns the index of node0 if it exists.

[Example]
```
pub fn node0_idx(&self) -> Option<usize> {
```

### `node1_idx()`

Returns the index of node1 if it exists.

[Example]
```
pub fn node1_idx(&self) -> Option<usize> {
```

### `pairs()`

Returns the pairs representing the right-hand side (RHS) for transient simulation This implements the backward Euler integration: v = L
- (i_current - i_prev) / Δt Which rearranges to: (L/Δt)*i_current - (L/Δt)*i_prev = v In MNA, this becomes part of the RHS vector as: b = (L/Δt)
- i_prev

[Example]
```
pub fn pairs(&self, delta_t: &Numeric) -> Pairs<Numeric, 2> {
```

### `pairs_trapezoidal()`

Returns the pairs representing the right-hand side (RHS) for transient simulation using trapezoidal integration This implements the trapezoidal rule: v = L
- (i_current - i_prev) / (Δt/2) Which rearranges to: (2L/Δt)*i_current - (2L/Δt)*i_prev = v In MNA, this becomes part of the RHS vector as: b = (2L/Δt)
- i_prev

[Example]
```
pub fn pairs_trapezoidal(&self, delta_t: &Numeric) -> Pairs<Numeric, 2> {
```

### `pairs_bdf()`

Returns the pairs representing the right-hand side (RHS) for BDF multi-step integration This implements the BDF method's history contribution to the RHS vector. For BDF, the history contribution is: b_hist = (G_eq)
- sum(-alpha[i]/alpha[0]
- I[i]) where G_eq = (alpha[0]
- delta_t) / L and alpha are the BDF coefficients.

[Example]
```
pub fn pairs_bdf(&self, delta_t: &Numeric) -> Pairs<Numeric, 2> {
```

### `ac_triples()`

Returns the triples representing the inductor's contribution to matrix A.

[Example]
```
pub fn ac_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 4> {
```

== Usage in Netlists

**KiCad/SPICE Prefix:** `L`

Example: `L1 1 2 1k` - inductor named L1 with value 1k between nodes 1 and 2

