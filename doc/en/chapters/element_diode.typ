= Element: Diode

The Diode Module. As every module this module encapsulates exerything regarding a resistor bundle This includes parsing from various formats as well as the conductance-behaviour.

== Public API

### `new()`

Creates a new `DiodeBundle` object.
*Arguments:*
* `name` - The name of the diode bundle.
- `node0` - The name of the first node.
- `node1` - The name of the second node.
- `a` - The triples representing matrix A.
- `b` - The pairs representing vector b.
- `value` - The value of the diode.
*Returns:*
A new `DiodeBundle` object.

### `name()`

Returns the name of the diode bundle.

[Example]
```
pub fn name(&self) -> Arc<str> {
```

### `triples()`

Returns a reference to the triples representing matrix A.

[Example]
```
pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
```

### `triple_idx()`

Returns a reference to the triples representing matrix A.

[Example]
```
pub fn triple_idx(&self) -> Option<TripleIdx<4>> {
```

### `pairs()`

Returns a reference to the pairs representing vector b.

[Example]
```
pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 2> {
```

== Usage in Netlists

**KiCad/SPICE Prefix:** `D`

Example: `D1 1 2 1k` - diode named D1 with value 1k between nodes 1 and 2

