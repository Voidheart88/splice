= Element: Resistor

The Resistor Module. As every module this module encapsulates exerything regarding a resistor bundle This includes parsing from various formats as well as the conductance-behaviour.

== Public API

### `new()`

Creates a new `ResistorBundle` object.
*Arguments:*
* `name` - The name of the resistor bundle.
- `node0` - The name of the first node.
- `node1` - The name of the second node.
- `value` - The value of the resistor.
*Returns:*
A new `ResistorBundle` object.

### `name()`

Returns the name of the resistor bundle.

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

### `value()`

Returns the value of the resistor.

[Example]
```
pub fn value(&self) -> Numeric {
```

### `triples()`

Returns triples representing this elements contribution to the a matrix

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

Returns triples representing this elements contribution to the a matrix

[Example]
```
pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
```

== Usage in Netlists

**KiCad/SPICE Prefix:** `R`

Example: `R1 1 2 1k` - resistor named R1 with value 1k between nodes 1 and 2

