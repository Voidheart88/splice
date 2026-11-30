= Element: Capacitor

The Capacitor Module. As every module this module encapsulates everything regarding this bundle This includes parsing from various formats as well as the conductance-behaviour.

== Structure

`CapacitorBundle` - Previous voltage across the capacitor for transient simulation This stores the voltage from the last time step for proper integration History of voltages for multi-step integration methods (BDF) history[0] = most recent, history[1] = previous, etc.

== Public API

### `new()`

Creates a new `CapacitorBundle` object.
*Arguments:*
* `name` - The name of the capacitor bundle.
- `node0` - The name of the first node.
- `node1` - The name of the second node.
- `node0_idx` - The index of the first node.
- `node1_idx` - The index of the second node.
- `value` - The value of the capacitor.
*Returns:*
A new `CapacitorBundle` object.

### `name()`

Returns the name of the capacitor bundle.

[Example]
```
pub fn name(&self) -> Arc<str> {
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

### `previous_voltage()`

Returns the previous voltage across the capacitor

[Example]
```
pub fn previous_voltage(&self) -> Numeric {
```

### `voltage_history()`

Returns the voltage history for multi-step methods (BDF) history[0] = most recent, history[1] = previous, etc.

[Example]
```
pub fn voltage_history(&self) -> &[Numeric] {
```

### `update_previous_voltage()`

Updates the previous voltage for transient simulation This should be called after each time step with the current voltage

[Example]
```
pub fn update_previous_voltage(&mut self, voltage: Numeric) {
```

### `triples()`

Returns a reference to the triples representing matrix A.

[Example]
```
pub fn triples(&self, delta_t: Option<&Numeric>) -> Triples<Numeric, 4> {
```

### `ac_triples()`

Returns a reference to the triples representing matrix A.

[Example]
```
pub fn ac_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 4> {
```

### `pairs()`

Returns the pairs representing the right-hand side (RHS) for transient simulation This implements the backward Euler integration: i = C
- (v_current - v_prev) / Δt Which rearranges to: (C/Δt)*v_current - (C/Δt)*v_prev = i In MNA, this becomes part of the RHS vector as: b = (C/Δt)
- v_prev

[Example]
```
pub fn pairs(&self, delta_t: &Numeric) -> Pairs<Numeric, 2> {
```

### `pairs_trapezoidal()`

Returns the pairs representing the right-hand side (RHS) for transient simulation using trapezoidal integration This implements the trapezoidal rule: i = C
- (v_current - v_prev) / (Δt/2) Which rearranges to: (2C/Δt)*v_current - (2C/Δt)*v_prev = i In MNA, this becomes part of the RHS vector as: b = (2C/Δt)
- v_prev

[Example]
```
pub fn pairs_trapezoidal(&self, delta_t: &Numeric) -> Pairs<Numeric, 2> {
```

### `pairs_bdf()`

Returns the pairs representing the right-hand side (RHS) for BDF multi-step integration This implements the BDF method's history contribution to the RHS vector. For BDF, the history contribution is: b_hist = (G_eq)
- sum(-alpha[i]/alpha[0]
- V[i]) where G_eq = (alpha[0]
- C) / delta_t and alpha are the BDF coefficients.

[Example]
```
pub fn pairs_bdf(&self, delta_t: &Numeric) -> Pairs<Numeric, 2> {
```

== Usage in Netlists

**KiCad/SPICE Prefix:** `C`

Example: `C1 1 2 1k` - capacitor named C1 with value 1k between nodes 1 and 2

