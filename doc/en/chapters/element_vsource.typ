= Element: Vsource

The Vsource Module. As every module this module encapsulates exerything regarding a Vsource bundle This includes parsing from various formats as well as the conductance-behaviour.

== Public API

### `new()`

Creates a new `VSourceBundle` object.
*Arguments:*
* `name` - The name of the voltage source bundle.
- `branch` - The name of the branch.
- `node0` - The name of the first node.
- `node1` - The name of the second node.
- `a` - The triples representing matrix A.
- `b` - The pairs representing vector b.
- `value` - The value of the voltage source.
*Returns:*
A new `VSourceBundle` object.

### `name()`

Returns the name of the voltage source bundle.

[Example]
```
pub fn name(&self) -> Arc<str> {
```

### `branch_idx()`

Returns the index of node0 if it exists.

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

### `value()`

Returns the value of the voltage source.

[Example]
```
pub fn value(&self) -> Numeric {
```

### `triples()`

Returns a reference to the triples representing matrix A.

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

### `ac_triples()`

Returns a reference to the triples representing matrix A.

[Example]
```
pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
```

### `pairs()`

Returns a reference to the pair representing vector b.

[Example]
```
pub fn pairs(&self) -> Pairs<Numeric, 2> {
```

### `ac_pairs()`

Returns a reference to the pair representing vector b.

[Example]
```
pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
```

== Usage in Netlists

**KiCad/SPICE Prefix:** `V`

Example: `V1 1 2 1k` - vsource named V1 with value 1k between nodes 1 and 2

