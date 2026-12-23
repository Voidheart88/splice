use super::*;
use crate::backends::pipeline::OutputVariable;

/// Build one output variable with a volt unit.
fn variable(name: &str) -> OutputVariable {
    OutputVariable {
        name: name.into(),
        unit: "V".into(),
    }
}

/// Build AC output data over two frequencies.
fn ac_data() -> OutputData {
    OutputData::new(
        "ac".into(),
        vec![variable("V(1)")],
        vec![vec![1.0], vec![10.0]],
        Some(Metadata::Ac {
            frequencies: vec![10.0, 100.0],
        }),
    )
}

/// Test the AC figure: log x axis, dB values and unified hover
///
/// **Given** AC output data with two frequencies and magnitudes 1 and 10
/// **When** plot_html() is called
/// **Then** the figure uses a log x axis, decibel y values and unified hover
///
/// **Characterization**
/// - Checks log axis, dB values computed as 20log10 (1->0, 10->20), hover and trace name; independent dB oracle.
///
/// Tags: [contract,backend,numerical]
#[test]
fn test_ac_plot_log_axis_and_db() {
    // Given: AC output data with two frequencies and magnitudes 1 and 10
    // When: plot_html() is called
    let html = plot_html(&ac_data(), "plot").unwrap();
    // Then: the figure uses a log x axis, decibel y values and unified hover
    assert!(html.contains(r#""type":"log""#), "log x axis: {html}");
    assert!(html.contains(r#""y":[0.0,20.0]"#), "dB values: {html}");
    assert!(html.contains(r#""hovermode":"x unified""#), "hover: {html}");
    assert!(html.contains(r#""name":"V(1)""#), "trace name: {html}");
}

/// Test the DC figure uses the sweep values on the x axis
///
/// **Given** DC output data with sweep values 0, 1, 2
/// **When** plot_html() is called
/// **Then** the x axis carries the sweep values and the parameter caption
///
/// **Characterization**
/// - Asserts the x values equal the DC sweep values and the parameter caption appears.
///
/// Tags: [contract,backend]
#[test]
fn test_dc_plot_uses_sweep_values() {
    // Given: DC output data with sweep values 0, 1, 2
    let data = OutputData::new(
        "dc".into(),
        vec![variable("V(1)")],
        vec![vec![0.0], vec![1.0], vec![2.0]],
        Some(Metadata::Dc {
            parameter: "V1".into(),
            values: vec![0.0, 1.0, 2.0],
            second_parameter: None,
            second_values: None,
        }),
    );
    // When: plot_html() is called
    let html = plot_html(&data, "plot").unwrap();
    // Then: the x axis carries the sweep values and the parameter caption
    assert!(html.contains(r#""x":[0.0,1.0,2.0]"#), "sweep x: {html}");
    assert!(html.contains("DC Sweep: V1"), "caption: {html}");
}

/// Test a nested DC sweep plots against the point index
///
/// **Given** nested DC output data with four points
/// **When** plot_html() is called
/// **Then** the x axis is the point index so no point is dropped
///
/// **Characterization**
/// - Nested DC sweep must fall back to point indices so no point is dropped; checks the caption too.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_dc_nested_uses_point_index() {
    // Given: nested DC output data with four points
    let data = OutputData::new(
        "dc".into(),
        vec![variable("V(1)")],
        vec![vec![0.0], vec![1.0], vec![2.0], vec![3.0]],
        Some(Metadata::Dc {
            parameter: "V1".into(),
            values: vec![0.0, 1.0],
            second_parameter: Some("V2".into()),
            second_values: Some(vec![0.0, 1.0]),
        }),
    );
    // When: plot_html() is called
    let html = plot_html(&data, "plot").unwrap();
    // Then: the x axis is the point index so no point is dropped
    assert!(html.contains(r#""x":[0.0,1.0,2.0,3.0]"#), "index x: {html}");
    assert!(html.contains("nested"), "caption: {html}");
}

/// Test the transient figure uses the time points on the x axis
///
/// **Given** transient output data with time points 0 and 1 ms
/// **When** plot_html() is called
/// **Then** the x axis carries the time points
///
/// **Characterization**
/// - Asserts the x axis carries the transient time points.
///
/// Tags: [contract,backend]
#[test]
fn test_tran_plot_uses_time_points() {
    // Given: transient output data with time points 0 and 1 ms
    let data = OutputData::new(
        "tran".into(),
        vec![variable("V(1)")],
        vec![vec![1.0], vec![0.5]],
        Some(Metadata::Tran {
            time_points: vec![0.0, 1e-3],
        }),
    );
    // When: plot_html() is called
    let html = plot_html(&data, "plot").unwrap();
    // Then: the x axis carries the time points
    assert!(html.contains(r#""x":[0.0,0.001]"#), "time x: {html}");
}

/// Test the operating point figure is a bar chart over the variable names
///
/// **Given** operating point data for V(1) and I(V1)
/// **When** plot_html() is called
/// **Then** a single bar trace carries the names and values
///
/// **Characterization**
/// - Asserts a bar trace with the variable names and their OP values.
///
/// Tags: [contract,backend]
#[test]
fn test_op_plot_bar_trace() {
    // Given: operating point data for V(1) and I(V1)
    let data = OutputData::new(
        "op".into(),
        vec![variable("V(1)"), variable("I(V1)")],
        vec![vec![1.5, -0.5]],
        None,
    );
    // When: plot_html() is called
    let html = plot_html(&data, "plot").unwrap();
    // Then: a single bar trace carries the names and values
    assert!(html.contains(r#""type":"bar""#), "bar trace: {html}");
    assert!(html.contains(r#""x":["V(1)","I(V1)"]"#), "names: {html}");
    assert!(html.contains(r#""y":[1.5,-0.5]"#), "values: {html}");
}

/// Test empty output data still renders a figure
///
/// **Given** empty operating point data
/// **When** plot_html() is called
/// **Then** it succeeds with a titled but trace-less figure
///
/// **Characterization**
/// - Empty data must still yield a titled figure with a plot script; boundary case for the renderer.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_empty_data_renders_empty_plot() {
    // Given: empty operating point data
    let data = OutputData::new("op".into(), vec![], vec![], None);
    // When: plot_html() is called
    let html = plot_html(&data, "plot").unwrap();
    // Then: it succeeds with a titled but trace-less figure
    assert!(html.contains("Operating Point Analysis"), "title: {html}");
    assert!(html.contains("Plotly.newPlot"), "script: {html}");
}

/// Test AC data without metadata is rejected
///
/// **Given** AC output data without AC metadata
/// **When** plot_html() is called
/// **Then** it returns a validation error
///
/// **Characterization**
/// - AC data without frequencies must be rejected; checks the error rule, not the message.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_ac_missing_metadata_errors() {
    // Given: AC output data without AC metadata
    let data = OutputData::new("ac".into(), vec![variable("V(1)")], vec![vec![1.0]], None);
    // When: plot_html() is called
    let result = plot_html(&data, "plot");
    // Then: it returns a validation error
    assert!(result.is_err());
}

/// Test DC data without metadata is rejected
///
/// **Given** DC output data without DC metadata
/// **When** plot_html() is called
/// **Then** it returns a validation error
///
/// **Characterization**
/// - DC data without sweep metadata must be rejected; checks the error rule only.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_dc_missing_metadata_errors() {
    // Given: DC output data without DC metadata
    let data = OutputData::new("dc".into(), vec![variable("V(1)")], vec![vec![1.0]], None);
    // When: plot_html() is called
    let result = plot_html(&data, "plot");
    // Then: it returns a validation error
    assert!(result.is_err());
}

/// Test TRAN data without metadata is rejected
///
/// **Given** transient output data without TRAN metadata
/// **When** plot_html() is called
/// **Then** it returns a validation error
///
/// **Characterization**
/// - TRAN data without time metadata must be rejected; checks the error rule only.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_tran_missing_metadata_errors() {
    // Given: transient output data without TRAN metadata
    let data = OutputData::new("tran".into(), vec![variable("V(1)")], vec![vec![1.0]], None);
    // When: plot_html() is called
    let result = plot_html(&data, "plot");
    // Then: it returns a validation error
    assert!(result.is_err());
}

/// Test an unknown analysis type is rejected
///
/// **Given** output data with an unknown analysis type
/// **When** plot_html() is called
/// **Then** it returns a validation error
///
/// **Characterization**
/// - Unknown analysis type must be rejected rather than rendered.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_unknown_analysis_type_errors() {
    // Given: output data with an unknown analysis type
    let data = OutputData::new(
        "noise".into(),
        vec![variable("V(1)")],
        vec![vec![1.0]],
        None,
    );
    // When: plot_html() is called
    let result = plot_html(&data, "plot");
    // Then: it returns a validation error
    assert!(result.is_err());
}

/// Test the Plotly.js sources are inline script tags
///
/// **Given** the plotly_js() helper
/// **When** it is called
/// **Then** it returns script tags containing Plotly (no CDN reference)
///
/// **Characterization**
/// - Requires an inline Plotly script over 1 MB, i.e. no CDN stub; a size check stands in for content verification.
///
/// Tags: [contract,backend,resource]
#[test]
fn test_plotly_js_is_inline() {
    // Given: the plotly_js() helper
    // When: it is called
    let js = plotly_js();
    // Then: it returns script tags containing Plotly (no CDN reference)
    assert!(js.starts_with("<script"), "script tags: {}", &js[..20]);
    assert!(js.contains("Plotly"), "plotly library embedded");
    assert!(js.len() > 1_000_000, "full library embedded, not a stub");
}

/// Test the zoom lock is attached to the figure
///
/// **Given** AC output data
/// **When** plot_html() is called with a div id
/// **Then** the fragment clamps relayout events for that div
///
/// **Characterization**
/// - Checks the div id is substituted and the relayout clamp is attached; placeholder must be gone.
///
/// Tags: [contract,backend]
#[test]
fn test_zoom_lock_script() {
    // Given: AC output data
    // When: plot_html() is called with a div id
    let html = plot_html(&ac_data(), "plot").unwrap();
    // Then: the fragment clamps relayout events for that div
    assert!(
        html.contains(r#"getElementById("plot")"#),
        "div id substituted: {html}"
    );
    assert!(html.contains("plotly_relayout"), "clamp attached");
    assert!(!html.contains("__DIV_ID__"), "placeholder replaced");
}
