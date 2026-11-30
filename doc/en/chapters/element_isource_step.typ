= Element: Isource_step

The ISourceStep Module. This module encapsulates everything regarding a step current source bundle.

== Public API

### `new()`

Creates a new `ISourceStepBundle` object.
*Arguments:*
* `name` - The name of the step current source.
- `node0` - The first node.
- `node1` - The second node.
- `initial_value` - The initial current value (before delay_time).
- `final_value` - The final current value (after delay_time).
- `delay_time` - The time at which the step occurs.
*Returns:*
A new `ISourceStepBundle` object.

### `name()`

Returns the name of the step current source.

[Example]
```
pub fn name(&self) -> Arc<str> {
```

### `pairs()`

Returns the pairs representing the current source contributions to the vector b. For DC/OP analysis, uses the initial_value.

[Example]
```
pub fn pairs(&self) -> Pairs<Numeric, 2> {
```

### `current_at_time()`

Returns the current value at a given time. For transient analysis, returns initial_value before delay_time, final_value after.

[Example]
```
pub fn current_at_time(&self, time: Numeric) -> Numeric {
```

### `pairs_at_time()`

Returns the pairs representing the current source contributions to the vector b. For transient analysis, uses the current value at the given time.

[Example]
```
pub fn pairs_at_time(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
```

