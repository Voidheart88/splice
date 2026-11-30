= Element: Isource_pulse

The ISourcePulse Module. This module encapsulates everything regarding a pulse current source bundle.

== Public API

### `new()`

Creates a new `ISourcePulseBundle` object.
*Arguments:*
* `name` - The name of the pulse current source.
- `node0` - The first node.
- `node1` - The second node.
- `initial_value` - The initial current value (before pulse).
- `pulsed_value` - The current value during the pulse.
- `delay_time` - The time before the pulse starts.
- `rise_time` - The time to rise from initial to pulsed value.
- `fall_time` - The time to fall from pulsed to initial value.
- `pulse_width` - The duration of the pulse at pulsed_value.
- `period` - The total period of the pulse (0 for single pulse).
*Returns:*
A new `ISourcePulseBundle` object.

### `name()`

Returns the name of the pulse current source.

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

### `pairs_at_time()`

Returns the pairs representing the current source contributions to the vector b. For transient analysis, uses the current value at the given time.

[Example]
```
pub fn pairs_at_time(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
```

### `current_at_time()`

Returns the current value at a given time for transient analysis. The pulse waveform: - t < delay_time: initial_value - delay_time <= t < delay_time + rise_time: linear rise to pulsed_value - delay_time + rise_time <= t < delay_time + rise_time + pulse_width: pulsed_value - delay_time + rise_time + pulse_width <= t < delay_time + rise_time + pulse_width + fall_time: linear fall to initial_value - t >= delay_time + rise_time + pulse_width + fall_time: initial_value (or repeats if period > 0)

[Example]
```
pub fn current_at_time(&self, time: Numeric) -> Numeric {
```

