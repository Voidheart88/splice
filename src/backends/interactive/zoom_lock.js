// Zoom limit for the interactive report plot.
//
// The initial view is the maximum zoom-out: zooming or panning cannot show
// empty space beyond the data. Plotly's native `minallowed`/`maxallowed`
// constraints cannot do this for the logarithmic AC axis (they mix data and
// log coordinates), so the ranges are clamped on the `plotly_relayout` event.
//
// `__DIV_ID__` is replaced with the plot's div id before the snippet is
// embedded into the report.
var el = document.getElementById("__DIV_ID__");
var axes = ["xaxis", "yaxis"];
var home = {};
var busy = false;
axes.forEach(function (axis) {
    var ax = el._fullLayout[axis];
    if (ax && ax.range) home[axis] = ax.range.slice();
});
// Swallow wheel zoom-out while an axis is already at its full extent: the
// clamp below would only snap the view back after the gesture, which feels
// like rubber-banding.
el.addEventListener("wheel", function (event) {
    if (event.deltaY <= 0) return;
    var locked = axes.some(function (axis) {
        var ax = el._fullLayout[axis];
        var bound = home[axis];
        if (!ax || !ax.range || !bound) return false;
        var eps = Math.abs(bound[1] - bound[0]) * 1e-9;
        return ax.range[0] <= bound[0] + eps && ax.range[1] >= bound[1] - eps;
    });
    if (!locked) return;
    event.preventDefault();
    event.stopImmediatePropagation();
}, { capture: true, passive: false });
el.on("plotly_relayout", function (event) {
    if (busy) return;
    var update = {};
    axes.forEach(function (axis) {
        var bound = home[axis];
        if (!bound) return;
        var pair = event[axis + ".range"];
        var low = pair ? pair[0] : event[axis + ".range[0]"];
        var high = pair ? pair[1] : event[axis + ".range[1]"];
        var wanted = event[axis + ".autorange"] === true ? bound
            : (low !== undefined && high !== undefined ? [low, high] : null);
        if (!wanted) return;
        var clamped = [
            Math.max(bound[0], Math.min(wanted[0], bound[1])),
            Math.max(bound[0], Math.min(wanted[1], bound[1]))
        ];
        if (clamped[0] !== wanted[0] || clamped[1] !== wanted[1]) {
            update[axis + ".range"] = clamped;
        }
    });
    if (Object.keys(update).length === 0) return;
    busy = true;
    Plotly.relayout(el, update).then(function () { busy = false; });
});
