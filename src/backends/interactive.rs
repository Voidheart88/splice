//! Interactive HTML plots for the report backend.
//!
//! Builds [Plotly](https://plotly.com/javascript/) figures from the
//! backend-agnostic [`OutputData`] and renders them as inline HTML fragments.
//! The figures are interactive: drag or scroll to zoom, double click to reset,
//! and hovering shows trace markers with the values under the cursor
//! (unified per x position). The Plotly.js library itself is embedded by
//! [`plotly_js`], so the generated report works without a network connection.
//!
//! Plotly expects `f64` coordinates - the `Numeric` values of [`OutputData`]
//! are `f64`, so no conversion is needed at this boundary.

use super::BackendError;
use super::db_scale;
use super::pipeline::{Metadata, OutputData};
use plotly::common::{Line, Mode, Title};
use plotly::layout::{Axis, AxisType};
use plotly::{Bar, Configuration, Layout, Plot, Scatter};
use serde_json::{Value, json};

/// Height of the embedded plot, in pixels.
const PLOT_HEIGHT: u32 = 600;

/// Client-side zoom limit: keeps every axis inside its initial extent.
///
/// The initial view is the maximum zoom-out, so zooming or panning cannot
/// show empty space beyond the data. Plotly's native `minallowed`/`maxallowed`
/// constraints cannot do this for the logarithmic AC axis (they mix data and
/// log coordinates), so the report clamps the event ranges itself; the
/// snippet lives in `zoom_lock.js` next to this module.
const ZOOM_LOCK_JS: &str = include_str!("interactive/zoom_lock.js");

/// Inline `<script>` tags with the Plotly.js sources.
///
/// The library is embedded from the crate resources (no CDN), so the report
/// stays self-contained and offline-capable.
pub fn plotly_js() -> String {
    Plot::offline_js_sources()
}

/// Render one analysis result as an interactive plot fragment.
///
/// Returns a `<div>` plus the script that draws the figure into it. The
/// fragment assumes the sources from [`plotly_js`] are present on the page.
///
/// # Errors
///
/// Returns [`BackendError::ValidationError`] for an unknown analysis type or
/// for AC/DC/TRAN data without its metadata, and [`BackendError::PlotError`]
/// when the figure cannot be serialized.
pub fn plot_html(data: &OutputData, div_id: &str) -> Result<String, BackendError> {
    let mut plot = build_plot(data)?;
    plot.set_configuration(Configuration::new().responsive(true).scroll_zoom(true));
    render_figure(&plot, div_id)
}

/// Dispatch to the builder of the analysis type.
fn build_plot(data: &OutputData) -> Result<Plot, BackendError> {
    match data.analysis_type.as_str() {
        "op" => Ok(op_plot(data)),
        "dc" => dc_plot(data),
        "ac" => ac_plot(data),
        "tran" => tran_plot(data),
        "noise" => noise_plot(data),
        other => Err(BackendError::ValidationError(format!(
            "Unknown analysis type: {other}"
        ))),
    }
}

/// Whether there is nothing to draw for this output.
const fn is_empty(data: &OutputData) -> bool {
    data.data.is_empty() || data.variables.is_empty()
}

/// A plot with only a caption, used for empty results.
fn titled_plot(caption: &str) -> Plot {
    let mut plot = Plot::new();
    plot.set_layout(Layout::new().title(Title::from(caption)));
    plot
}

/// Add one line trace per output variable to `plot`.
///
/// `transform` maps each stored value to its displayed value (identity for
/// DC/TRAN, decibels for AC).
fn add_line_traces(
    plot: &mut Plot,
    x_values: &[f64],
    data: &OutputData,
    transform: fn(f64) -> f64,
) {
    data.variables
        .iter()
        .enumerate()
        .for_each(|(var_idx, var)| {
            let y_values: Vec<f64> = data
                .data
                .iter()
                .map(|row| transform(row.get(var_idx).copied().unwrap_or_default()))
                .collect();
            let trace = Scatter::new(x_values.to_vec(), y_values)
                .name(var.name.clone())
                .mode(Mode::Lines)
                .line(Line::new().width(2.0));
            plot.add_trace(trace);
        });
}

/// Build the operating-point bar chart over the variable names.
fn op_plot(data: &OutputData) -> Plot {
    if is_empty(data) {
        return titled_plot("Operating Point Analysis");
    }
    let names: Vec<String> = data.variables.iter().map(|var| var.name.clone()).collect();
    let values = data.data[0].clone();
    let mut plot = Plot::new();
    plot.add_trace(Bar::new(names, values).name("Operating point"));
    plot.set_layout(
        Layout::new()
            .title(Title::from("Operating Point Analysis"))
            .x_axis(Axis::new().title(Title::from("Variable")))
            .y_axis(Axis::new().title(Title::from("Value"))),
    );
    plot
}

/// Build the DC sweep plot over the sweep parameter values.
fn dc_plot(data: &OutputData) -> Result<Plot, BackendError> {
    if is_empty(data) {
        return Ok(titled_plot("DC Sweep"));
    }
    let Some(Metadata::Dc {
        parameter,
        values,
        second_parameter,
        second_values,
    }) = &data.metadata
    else {
        return Err(BackendError::ValidationError(
            "DC analysis requires Dc metadata".into(),
        ));
    };
    // A nested sweep has more points than outer values: plot against the
    // point index so no data point is silently dropped.
    let (caption, x_values) = match (second_parameter, second_values) {
        (Some(second), Some(_)) => (
            format!("DC Sweep (nested): {parameter} x {second}"),
            (0..data.data.len()).map(|index| index as f64).collect(),
        ),
        _ => (format!("DC Sweep: {parameter}"), values.clone()),
    };
    let mut plot = Plot::new();
    add_line_traces(&mut plot, &x_values, data, std::convert::identity);
    plot.set_layout(
        Layout::new()
            .title(Title::from(caption))
            .x_axis(Axis::new().title(Title::from(parameter.as_str())))
            .y_axis(Axis::new().title(Title::from("Value"))),
    );
    Ok(plot)
}

/// Build the Bode plot: log-frequency x axis, magnitude in dB per variable.
fn ac_plot(data: &OutputData) -> Result<Plot, BackendError> {
    if is_empty(data) {
        return Ok(titled_plot("AC Analysis (Bode Plot)"));
    }
    let Some(Metadata::Ac { frequencies }) = &data.metadata else {
        return Err(BackendError::ValidationError(
            "AC analysis requires Ac metadata".into(),
        ));
    };
    let mut plot = Plot::new();
    add_line_traces(&mut plot, frequencies, data, db_scale);
    let frequency_axis = Axis::new()
        .title(Title::from("Frequency (Hz)"))
        .type_(AxisType::Log);
    plot.set_layout(
        Layout::new()
            .title(Title::from("AC Analysis (Bode Plot)"))
            .x_axis(frequency_axis)
            .y_axis(Axis::new().title(Title::from("Magnitude (dB)"))),
    );
    Ok(plot)
}

/// Build the noise spectrum plot: log-frequency x axis, noise density (V^2/Hz) in dB.
fn noise_plot(data: &OutputData) -> Result<Plot, BackendError> {
    if is_empty(data) {
        return Ok(titled_plot("Noise Analysis"));
    }
    let Some(Metadata::Noise { frequencies, .. }) = &data.metadata else {
        return Err(BackendError::ValidationError(
            "NOISE analysis requires Noise metadata".into(),
        ));
    };
    let mut plot = Plot::new();
    add_line_traces(&mut plot, frequencies, data, |v| {
        10.0 * v.max(1e-30).log10()
    });
    let frequency_axis = Axis::new()
        .title(Title::from("Frequency (Hz)"))
        .type_(AxisType::Log);
    plot.set_layout(
        Layout::new()
            .title(Title::from("Noise Analysis"))
            .x_axis(frequency_axis)
            .y_axis(Axis::new().title(Title::from("Noise density (dB V^2/Hz)"))),
    );
    Ok(plot)
}

/// Build the transient plot over the time points.
fn tran_plot(data: &OutputData) -> Result<Plot, BackendError> {
    if is_empty(data) {
        return Ok(titled_plot("Transient Analysis"));
    }
    let Some(Metadata::Tran { time_points }) = &data.metadata else {
        return Err(BackendError::ValidationError(
            "TRAN analysis requires Tran metadata".into(),
        ));
    };
    let mut plot = Plot::new();
    add_line_traces(&mut plot, time_points, data, std::convert::identity);
    plot.set_layout(
        Layout::new()
            .title(Title::from("Transient Analysis"))
            .x_axis(Axis::new().title(Title::from("Time (s)")))
            .y_axis(Axis::new().title(Title::from("Value"))),
    );
    Ok(plot)
}

/// Serialize `plot` and wrap it into a `<div>` plus draw script.
///
/// The layout gets `hovermode: "x unified"` injected, which renders one
/// tooltip with a colored marker per trace at the hovered x position. After
/// the first draw the zoom limit ([`ZOOM_LOCK_JS`]) is attached.
fn render_figure(plot: &Plot, div_id: &str) -> Result<String, BackendError> {
    let mut figure = serde_json::to_value(plot).map_err(|error| {
        BackendError::PlotError(format!("Cannot serialize interactive plot: {error}"))
    })?;
    let layout = figure
        .get_mut("layout")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| BackendError::PlotError("Serialized plot has no layout".into()))?;
    layout.insert("hovermode".into(), json!("x unified"));
    let zoom_lock = ZOOM_LOCK_JS.replace("__DIV_ID__", div_id);
    Ok(format!(
        r#"<div id="{div_id}" style="width: 100%; height: {}px;"></div>
    <script>
        Plotly.newPlot("{div_id}", {figure}).then(function () {{
            {zoom_lock}
        }});
    </script>"#,
        PLOT_HEIGHT
    ))
}

#[cfg(test)]
mod tests;
