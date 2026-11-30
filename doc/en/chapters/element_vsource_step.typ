= Element: Vsource_step

The VSourceStep Module. This module encapsulates everything regarding a step voltage source bundle.

== Public API

### `new()`

Creates a new `VSourceStepBundle` object.
*Arguments:*
* `name` - The name of the step voltage source.
- `branch` - The branch variable.
- `node0` - The first node.
- `node1` - The second node.
- `initial_value` - The initial voltage value before the step.
- `final_value` - The final voltage value after the step.
- `step_time` - The time at which the step occurs.
- `ac_value` - The AC value of the step voltage source.
*Returns:*
A new `VSourceStepBundle` object.

### `name()`

Returns the name of the step voltage source.

[Example]
```
pub fn name(&self) -> Arc<str> {
```

### `branch_idx()`

Returns the index of the branch.

[Example]
```
pub fn branch_idx(&self) -> usize {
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

### `triples()`

Returns the triples representing matrix A.

[Example]
```
pub fn triples(&self) -> Triples<Numeric, 4> {
```

### `triple_idx()`

Returns the triples indices.

[Example]
```
pub fn triple_idx(&self) -> Option<TripleIdx<4>> {
```

### `pairs()`

Returns the pairs representing vector b.

[Example]
```
pub fn pairs(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
```

### `ac_pairs()`

Returns the AC pairs representing vector b.

[Example]
```
pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
```

### `set_voltage()`

Sets the voltage of the step voltage source.

[Example]
```
pub fn set_voltage(&mut self, voltage: Numeric) {
```

