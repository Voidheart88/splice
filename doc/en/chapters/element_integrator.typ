= Element: Integrator

The Integrator Module. This module encapsulates everything regarding an integrator block.

== Public API

### `new()`

Creates a new `IntegratorBundle` object.
*Arguments:*
* `name` - The name of the integrator block.
- `input` - The input variable.
- `output` - The output variable.
- `gain` - The integration gain (default 1.0).
- `initial_condition` - The initial output value at t=0.
*Returns:*
A new `IntegratorBundle` object.

### `name()`

Returns the name of the integrator block.

[Example]
```
pub fn name(&self) -> Arc<str> {
```

### `input_idx()`

Returns the index of the input variable.

[Example]
```
pub fn input_idx(&self) -> Option<usize> {
```

### `output_idx()`

Returns the index of the output variable.

[Example]
```
pub fn output_idx(&self) -> Option<usize> {
```

### `triple_idx()`

Returns the indices for the triples in matrix A.

[Example]
```
pub fn triple_idx(&self) -> Option<TripleIdx<4>> {
```

### `triples()`

Returns the triples representing the matrix A for the integrator. For backward Euler integration: output[n] - dt
- gain
- input[n] = output[n-1] Matrix form: [output_idx, output_idx] = 1 [output_idx, input_idx] = -dt
- gain

[Example]
```
pub fn triples(&self, delta_t: Option<&Numeric>) -> Triples<Numeric, 4> {
```

### `pairs()`

Returns the pairs representing the vector b (RHS) for the integrator. The RHS contains the history term: output[n-1]

[Example]
```
pub fn pairs(&self, _x_vec: &[Numeric]) -> Pairs<Numeric, 2> {
```

### `ac_triples()`

Returns the AC triples for small-signal analysis. In the frequency domain, an integrator has transfer function H(s) = gain/s. For AC analysis at frequency f, s = j*2*pi*f. This is handled by the simulator, so we return a simple gain relationship.

[Example]
```
pub fn ac_triples(&self, _freq: Numeric) -> Triples<ComplexNumeric, 4> {
```

### `update_previous_output()`

Updates the previous output value for the next time step.
*Arguments:*
* `x_vec` - The current solution vector.

[Example]
```
pub fn update_previous_output(&mut self, x_vec: &[Numeric]) {
```

### `reset()`

Resets the integrator to its initial condition.

[Example]
```
pub fn reset(&mut self) {
```

### `gain()`

Returns the current gain value.

[Example]
```
pub fn gain(&self) -> Numeric {
```

### `initial_condition()`

Returns the initial condition.

[Example]
```
pub fn initial_condition(&self) -> Numeric {
```

### `previous_output()`

Returns the previous output value (history term).

[Example]
```
pub fn previous_output(&self) -> Numeric {
```

