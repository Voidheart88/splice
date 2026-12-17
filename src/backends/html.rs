use super::{Backend, OutputData, interactive};
use crate::BackendError;

/// A backend for generating interactive HTML reports.
///
/// # Features
/// - One interactive Plotly figure per analysis: drag or scroll to zoom,
///   double click to reset, and hovering shows trace markers with the
///   values under the cursor
/// - Embedded Plotly.js sources (no CDN), so the report works offline
/// - Data table with the numerical values
///
/// The static SVG plot is still available through the plot backend
/// (`--backend plot`).
///
/// # Output Format
/// One `<analysis>_report.html` per output in the configured directory.
///
/// # Example
/// ```ignore
/// use splice::backends::HtmlBackend;
/// use splice::backends::OutputData;
///
/// let backend = HtmlBackend::new("reports".into(), "Circuit Analysis".into());
/// // backend.output_data(data)?; // Requires actual OutputData
/// ```
pub struct HtmlBackend {
    output_dir: String,
    title: String,
}

impl Backend for HtmlBackend {
    /// Output prepared data as an interactive HTML report
    fn output_data(&self, data: OutputData) -> Result<(), BackendError> {
        self.generate_html(&data)
    }
}

impl HtmlBackend {
    /// Creates a new `HtmlBackend` instance.
    ///
    /// # Parameters
    ///
    /// - `output_dir`: Directory to save HTML report files
    /// - `title`: Title for the HTML report
    ///
    /// # Returns
    ///
    /// A new `HtmlBackend` instance.
    // Cannot be const: takes ownership of String parameters (not const in stable Rust)
    pub const fn new(output_dir: String, title: String) -> Self {
        Self { output_dir, title }
    }

    /// Write the report for one analysis result: interactive plot and table.
    ///
    /// Side effect: writes the report file and prints its path to stdout.
    fn generate_html(&self, data: &OutputData) -> Result<(), BackendError> {
        std::fs::create_dir_all(&self.output_dir)?;

        let plot = interactive::plot_html(data, "splice-plot")?;
        let html = format!(
            r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8" />
    <title>{title}</title>
    {plotly_js}
    <style>
        body {{ font-family: Arial, sans-serif; margin: 40px; }}
        h1 {{ color: #333; }}
        h2 {{ color: #555; }}
        h3 {{ color: #666; }}
        table {{ border-collapse: collapse; width: 100%; margin-top: 20px; }}
        th, td {{ border: 1px solid #ddd; padding: 8px; text-align: right; }}
        th {{ background-color: #4CAF50; color: white; }}
        tr:nth-child(even) {{ background-color: #f2f2f2; }}
        tr:hover {{ background-color: #ddd; }}
    </style>
</head>
<body>
    <h1>{title}</h1>
    <h2>Analysis Type: {analysis}</h2>
    {plot}
    <h3>Data Table</h3>
    <table>
        <tr>
            {header}
        </tr>
        {rows}
    </table>
</body>
</html>
"#,
            title = self.title,
            plotly_js = interactive::plotly_js(),
            analysis = data.analysis_type,
            header = table_header(data),
            rows = table_rows(data),
        );

        let filename = self.report_path(data);
        std::fs::write(&filename, html)?;
        println!("HTML report written to {filename}");

        Ok(())
    }

    /// Path of the report file for one analysis result.
    fn report_path(&self, data: &OutputData) -> String {
        format!("{}/{}_report.html", self.output_dir, data.analysis_type)
    }
}

/// Header row of the data table, one cell per output variable.
fn table_header(data: &OutputData) -> String {
    data.variables
        .iter()
        .map(|var| format!("<th>{} ({})</th>", var.name, var.unit))
        .collect::<Vec<_>>()
        .join("\n            ")
}

/// Data rows of the table, one row per output point.
fn table_rows(data: &OutputData) -> String {
    data.data
        .iter()
        .map(|row| {
            let cells: Vec<_> = row
                .iter()
                .map(|value| format!("<td>{value:.6}</td>"))
                .collect();
            format!("<tr>{}</tr>", cells.join(""))
        })
        .collect::<Vec<_>>()
        .join("\n        ")
}

impl Default for HtmlBackend {
    fn default() -> Self {
        Self::new("reports".into(), "Simulation Report".into())
    }
}

#[cfg(test)]
mod tests;
