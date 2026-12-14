use super::*;
use crate::backends::pipeline::OutputData;

/// Test HtmlBackend creation with custom parameters
///
/// **Given** custom output directory and title strings
/// **When** HtmlBackend::new() is called with these parameters
/// **Then** the backend should store them correctly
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
/// **Given** an HtmlBackend and empty OutputData
/// **When** output_data() is called with empty data
/// **Then** it should succeed (creates empty report)
#[test]
fn test_html_backend_empty_data() {
    // Given: an HtmlBackend and empty OutputData
    let backend = HtmlBackend::new("reports".into(), "Test Report".into());
    let data = OutputData::new("op".into(), vec![], vec![], None);
    // When: output_data() is called with empty data
    let result = backend.output_data(data);
    // Then: it should succeed (creates empty report)
    assert!(result.is_ok());
}
