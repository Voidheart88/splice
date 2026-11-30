= Element: Vsource_pulse

The VSourcePulse Module. This module encapsulates everything regarding a pulse voltage source bundle.

== Public API

### `new()`

Creates a new `VSourcePulseBundle` object.
*Arguments:*
* `name` - The name of the pulse voltage source.
- `branch` - The branch variable for MNA.
- `node0` - The first node.
- `node1` - The second node.
- `initial_value` - The initial voltage value (before pulse).
- `pulsed_value` - The voltage value during the pulse.
- `delay_time` - The time before the pulse starts.
- `rise_time` - The time to rise from initial to pulsed value.
- `fall_time` - The time to fall from pulsed to initial value.
- `pulse_width` - The duration of the pulse at pulsed_value.
- `period` - The total period of the pulse (0 for single pulse).
- `ac_value` - The AC value for small-signal analysis.
*Returns:*
A new `VSourcePulseBundle` object.

### `name()`

Returns the name of the pulse voltage source.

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

### `voltage_at_time()`

Returns the voltage value at a given time for transient analysis. The pulse waveform: - t < delay_time: initial_value - delay_time <= t < delay_time + rise_time: linear rise to pulsed_value - delay_time + rise_time <= t < delay_time + rise_time + pulse_width: pulsed_value - delay_time + rise_time + pulse_width <= t < delay_time + rise_time + pulse_width + fall_time: linear fall to initial_value - t >= delay_time + rise_time + pulse_width + fall_time: initial_value (or repeats if period > 0)

[Example]
```
pub fn voltage_at_time(&self, time: Numeric) -> Numeric {
```

### `ac_value()`

Returns the AC value for small-signal analysis.

[Example]
```
pub fn ac_value(&self) -> Option<Numeric> {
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

### `ac_triples()`

Returns the AC triples.

[Example]
```
pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
```

### `ac_pairs()`

Returns the AC pairs.

[Example]
```
pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
```

