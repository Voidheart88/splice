use super::*;
use crate::backends::pipeline::{Metadata, OutputData, OutputVariable};
use tempfile::tempdir;

/// One output variable with a volt unit.
fn variable(name: &str) -> OutputVariable {
    OutputVariable {
        name: name.into(),
        unit: "V".into(),
    }
}

/// Test HtmlBackend creation with custom parameters
///
/// **Given** custom output directory and title strings
/// **When** HtmlBackend::new() is called with these parameters
/// **Then** the backend should store them correctly
///
/// **Characterization**
/// - Catches constructor fields being dropped or swapped; exact string
///   equality on both stored values.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_html_backend_creation() {
    // Given: custom output directory and title strings
    // When: HtmlBackend::new() is called with these parameters
    let backend = HtmlBackend::new("reports".into(), "Test Report".into());
    // Then: the backend should store them correctly
    assert_eq!(backend.output_dir, "reports");
    assert_eq!(backend.title, "Test Report");
}

/// Test HtmlBackend default initialization
///
/// **Given** no explicit parameters
/// **When** HtmlBackend::default() is called
/// **Then** default values should be used
///
/// **Characterization**
/// - Catches changed defaults; exact equality on both fields.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_html_backend_default() {
    // Given: no explicit parameters
    // When: HtmlBackend::default() is called
    let backend = HtmlBackend::default();
    // Then: default values should be used
    assert_eq!(backend.output_dir, "reports");
    assert_eq!(backend.title, "Simulation Report");
}

/// Test HtmlBackend with empty output data
///
/// **Given** an HtmlBackend writing to a temporary directory and empty data
/// **When** output_data() is called
/// **Then** it succeeds and writes a report with the plot script
///
/// **Characterization**
/// - Catches an empty-data write failure or a missing plot script; oracle
///   is a substring of the produced file.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_html_backend_empty_data() {
    // Given: an HtmlBackend writing to a temporary directory and empty data
    let dir = tempdir().unwrap();
    let backend = HtmlBackend::new(dir.path().to_string_lossy().into_owned(), "Test".into());
    let data = OutputData::new("op".into(), vec![], vec![], None);
    // When: output_data() is called
    let result = backend.output_data(data);
    // Then: it succeeds and writes a report with the plot script
    assert!(result.is_ok());
    let html = std::fs::read_to_string(dir.path().join("op_report.html")).unwrap();
    assert!(html.contains("Plotly.newPlot"), "plot script present");
}

/// Test the report embeds the interactive plot and the data table
///
/// **Given** an HtmlBackend and AC output data with one variable
/// **When** output_data() is called
/// **Then** the report has the plotly figure, unified hover and the table row
///
/// **Characterization**
/// - Catches a non-interactive report or a lost table row; the oracle is
///   a set of exact substrings, so it is coupled to the HTML formatting.
///
/// Tags: [contract,backend,numerical]
#[test]
fn test_html_report_is_interactive() {
    // Given: an HtmlBackend and AC output data with one variable
    let dir = tempdir().unwrap();
    let backend = HtmlBackend::new(dir.path().to_string_lossy().into_owned(), "AC".into());
    let data = OutputData::new(
        "ac".into(),
        vec![variable("V(1)")],
        vec![vec![0.5]],
        Some(Metadata::Ac {
            frequencies: vec![100.0],
        }),
    );
    // When: output_data() is called
    backend.output_data(data).unwrap();
    // Then: the report has the plotly figure, unified hover and the table row
    let html = std::fs::read_to_string(dir.path().join("ac_report.html")).unwrap();
    assert!(html.contains(r#"id="splice-plot""#), "plot div");
    assert!(html.contains(r#""hovermode":"x unified""#), "hover mode");
    assert!(html.contains("<th>V(1) (V)</th>"), "table header");
    assert!(html.contains("<td>0.500000</td>"), "table value");
    assert!(!html.contains("<img"), "no static image");
}

/// Test table row formatting keeps six decimals
///
/// **Given** output data with one point of three values
/// **When** table_rows() is called
/// **Then** each value is a cell with six decimals
///
/// **Characterization**
/// - Catches wrong rounding or column order; exact full-row string with
///   six decimals.
///
/// Tags: [contract,backend,numerical]
#[test]
fn test_table_rows_formatting() {
    // Given: output data with one point of three values
    let data = OutputData::new(
        "op".into(),
        vec![variable("V(1)"), variable("V(2)"), variable("I(V1)")],
        vec![vec![1.234_567_89, -0.5, 1e-7]],
        None,
    );
    // When: table_rows() is called
    let rows = table_rows(&data);
    // Then: each value is a cell with six decimals
    assert_eq!(
        rows,
        "<tr><td>1.234568</td><td>-0.500000</td><td>0.000000</td></tr>"
    );
}

/// Test the report path names the file after the analysis type
///
/// **Given** an HtmlBackend with the reports directory
/// **When** report_path() is called for AC data
/// **Then** it points at reports/ac_report.html
///
/// **Characterization**
/// - Catches a wrong report filename; exact path equality.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_report_path() {
    // Given: an HtmlBackend with the reports directory
    let backend = HtmlBackend::new("reports".into(), "Test".into());
    let data = OutputData::new("ac".into(), vec![], vec![], None);
    // When: report_path() is called for AC data
    let path = backend.report_path(&data);
    // Then: it points at reports/ac_report.html
    assert_eq!(path, "reports/ac_report.html");
}
