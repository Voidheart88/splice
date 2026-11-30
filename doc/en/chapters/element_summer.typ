= Element: Summer

The Summer Module. This module encapsulates everything regarding a summing block.

== Public API

### `new()`

Creates a new `SummerBundle` object.
*Arguments:*
* `name` - The name of the summer block.
- `inputs` - The input variables.
- `output` - The output variable.
- `gains` - The gain for each input (default 1.0 if not specified).
*Returns:*
A new `SummerBundle` object.

### `name()`

Returns the name of the summer block.

[Example]
```
pub fn name(&self) -> Arc<str> {
```

### `num_inputs()`

Returns the number of inputs.

[Example]
```
pub fn num_inputs(&self) -> usize {
```

### `input_indices()`

Returns the indices of the input variables.

[Example]
```
pub fn input_indices(&self) -> Vec<usize> {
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

Returns the triples representing the matrix A for the summer. For a summer: output - sum(gain[i]
- input[i]) = 0 Matrix form: [output_idx, output_idx] = 1 [output_idx, input_idx[i]] = -gain[i] for each input

[Example]
```
pub fn triples(&self) -> Triples<Numeric, 4> {
```

### `pairs()`

Returns the pairs representing the vector b (RHS) for the summer. For a pure summer, there is no constant term, so b is zero.

[Example]
```
pub fn pairs(&self, _x_vec: &[Numeric]) -> Pairs<Numeric, 0> {
```

### `ac_triples()`

Returns the AC triples for small-signal analysis. The summer is linear and time-invariant, so AC triples are the same as DC triples.

[Example]
```
pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
```

### `gains()`

Returns the gains for each input.

[Example]
```
pub fn gains(&self) -> &[Numeric] {
```

### `inputs()`

Returns the inputs.

[Example]
```
pub fn inputs(&self) -> &[Variable] {
```

### `add_input()`

Adds an input with a specified gain.

[Example]
```
pub fn add_input(&mut self, input: Variable, gain: Numeric) {
```

### `add_input_unit_gain()`

Adds an input with unit gain (1.0).

[Example]
```
pub fn add_input_unit_gain(&mut self, input: Variable) {
```

