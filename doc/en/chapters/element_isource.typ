= Element: Isource

The Isource Module. As every module this module encapsulates exerything regarding this bundle This includes parsing from various formats as well as the conductance-behaviour.

== Public API

### `new()`

Creates a new `CurrentSourceBundle` object.
*Arguments:*
* `name` - The name of the current source bundle.
- `node0` - The first node of the current source.
- `node1` - The second node of the current source.
- `value` - The value of the current source.
*Returns:*
A new `CurrentSourceBundle` object.

### `name()`

Returns the name of the current source bundle.

[Example]
```
pub fn name(&self) -> Arc<str> {
```

### `pairs()`

Returns the pair representing the current source contributions to the vector b.

[Example]
```
pub fn pairs(&self) -> Pairs<Numeric, 2> {
```

== Usage in Netlists

**KiCad/SPICE Prefix:** `I`

Example: `I1 1 2 1k` - isource named I1 with value 1k between nodes 1 and 2

