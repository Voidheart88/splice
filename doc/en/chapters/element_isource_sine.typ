= Element: Isource_sine

The ISourceSin Module. This module encapsulates everything regarding a sinusoidal current source bundle.

== Public API

### `new()`

Creates a new `ISourceSinBundle` object.
*Arguments:*
* `name` - The name of the sinusoidal current source.
- `node0` - The first node.
- `node1` - The second node.
- `dc_offset` - The DC offset of the sinusoidal current source.
- `amplitude` - The amplitude of the sinusoidal current source.
- `frequency` - The frequency of the sinusoidal current source.
- `phase` - The phase of the sinusoidal current source.
- `ac_value` - The AC value of the sinusoidal current source.
*Returns:*
A new `ISourceSinBundle` object.

### `name()`

Returns the name of the sinusoidal current source.

[Example]
```
pub fn name(&self) -> Arc<str> {
```

### `pairs()`

Returns the pairs representing the current source contributions to the vector b. For DC/OP analysis, uses the DC offset value.

[Example]
```
pub fn pairs(&self) -> Pairs<Numeric, 2> {
```

### `ac_pairs()`

Returns the AC pairs for AC analysis. Uses the AC value if provided, otherwise uses amplitude with phase.

[Example]
```
pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
```

### `pairs_at_time()`

Returns the pairs representing the current source contributions to the vector b. For transient analysis, uses the sinusoidal current at the given time.

[Example]
```
pub fn pairs_at_time(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
```

