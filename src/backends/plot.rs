use super::{Backend, OutputData, db_scale, to_plot_f64};
use crate::backends::BackendError;
use crate::backends::pipeline::Metadata;
use crate::backends::pipeline::OutputVariable;
use crate::spot::Numeric;
use plotters::coord::Shift;
use plotters::prelude::*;
use std::path::Path;

// Note: plotters requires f64 for all coordinate and data types.
// The Numeric data is converted at this boundary with `to_plot_f64`
// (a generic conversion, not an assumption that Numeric is f64).

/// Width and height of the generated plots in pixels.
const PLOT_SIZE: (u32, u32) = (800, 600);

/// A backend for generating visual plots of simulation results.
///
/// # Supported Analysis Types
/// - **OP**: Bar chart of operating point values
/// - **DC**: Line plot vs sweep parameter
/// - **AC**: Bode plot (magnitude vs frequency)
/// - **TRAN**: Time series plot
///
/// # Output Format
/// SVG files in specified output directory; [`PlotBackend::render_png`]
/// renders the same plot into PNG bytes for the MCP image output.
///
/// # Example
/// ```ignore
/// use splice::backends::PlotBackend;
/// use splice::backends::OutputData;
///
/// let backend = PlotBackend::new("plots".into(), "circuit1".into());
/// // backend.output_data(data)?; // Requires actual OutputData
/// ```
pub struct PlotBackend {
    output_dir: String,
    prefix: String,
}

impl Backend for PlotBackend {
    /// Output prepared data as a plot
    fn output_data(&self, data: OutputData) -> Result<(), BackendError> {
        match data.analysis_type.as_str() {
            "op" => self.plot_op_data(&data),
            "dc" => self.plot_dc_data(&data),
            "ac" => self.plot_ac_data(&data),
            "tran" => self.plot_tran_data(&data),
            "noise" => self.plot_noise_data(&data),
            other => Err(BackendError::ValidationError(format!(
                "Unknown analysis type: {}",
                other
            ))),
        }
    }
}

impl PlotBackend {
    /// Creates a new `PlotBackend` instance.
    ///
    /// # Parameters
    ///
    /// - `output_dir`: Directory to save plot files
    /// - `prefix`: Prefix for output filenames
    ///
    /// # Returns
    ///
    /// A new `PlotBackend` instance.
    // Cannot be const: takes ownership of String parameters (not const in stable Rust)
    pub const fn new(output_dir: String, prefix: String) -> Self {
        Self { output_dir, prefix }
    }

    /// Render the plot of `data` as PNG bytes (in memory).
    ///
    /// Uses the same drawing code as the SVG output, drawn onto a bitmap
    /// buffer and encoded as PNG for the MCP image content.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::ValidationError`] for unknown analysis types
    /// and [`BackendError::PlotError`] when drawing or encoding fails.
    pub fn render_png(&self, data: &OutputData) -> Result<Vec<u8>, BackendError> {
        let (width, height) = PLOT_SIZE;
        let mut buffer = vec![0u8; (width * height * 3) as usize];
        {
            let root = BitMapBackend::with_buffer(&mut buffer, PLOT_SIZE).into_drawing_area();
            match data.analysis_type.as_str() {
                "op" => Self::draw_op(&root, data)?,
                "dc" => Self::draw_dc(&root, data)?,
                "ac" => Self::draw_ac(&root, data)?,
                "tran" => Self::draw_tran(&root, data)?,
                "noise" => Self::draw_noise(&root, data)?,
                other => return Err(unknown_analysis_type(other)),
            }
            root.present().map_err(draw_error)?;
        }
        encode_png(&buffer)
    }

    /// SVG drawing area for one analysis file.
    fn svg_area<'a>(
        &self,
        filename: &'a str,
    ) -> Result<DrawingArea<SVGBackend<'a>, Shift>, BackendError> {
        if let Some(parent) = Path::new(filename).parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(SVGBackend::new(filename, PLOT_SIZE).into_drawing_area())
    }

    /// Plot operating point data as a bar chart
    ///
    /// X-axis: variable names
    /// Y-axis: values
    /// Uses different colors for voltage (V) vs current (I)
    fn plot_op_data(&self, data: &OutputData) -> Result<(), BackendError> {
        let filename = format!("{}/{}_op.svg", self.output_dir, self.prefix);
        let root = self.svg_area(&filename)?;
        Self::draw_op(&root, data)
    }

    /// Plot DC sweep data as a line plot
    fn plot_dc_data(&self, data: &OutputData) -> Result<(), BackendError> {
        let filename = format!("{}/{}_dc.svg", self.output_dir, self.prefix);
        let root = self.svg_area(&filename)?;
        Self::draw_dc(&root, data)
    }

    /// Plot AC analysis data as a Bode plot
    fn plot_ac_data(&self, data: &OutputData) -> Result<(), BackendError> {
        let filename = format!("{}/{}_ac.svg", self.output_dir, self.prefix);
        let root = self.svg_area(&filename)?;
        Self::draw_ac(&root, data)
    }

    /// Plot noise analysis data
    fn plot_noise_data(&self, data: &OutputData) -> Result<(), BackendError> {
        let filename = format!("{}/{}_noise.svg", self.output_dir, self.prefix);
        let root = self.svg_area(&filename)?;
        Self::draw_noise(&root, data)
    }

    /// Plot transient analysis data as a time series
    fn plot_tran_data(&self, data: &OutputData) -> Result<(), BackendError> {
        let filename = format!("{}/{}_tran.svg", self.output_dir, self.prefix);
        let root = self.svg_area(&filename)?;
        Self::draw_tran(&root, data)
    }

    /// Draw the operating-point bar chart on any backend.
    fn draw_op<DB: DrawingBackend>(
        root: &DrawingArea<DB, Shift>,
        data: &OutputData,
    ) -> Result<(), BackendError>
    where
        DB::ErrorType: std::fmt::Debug,
    {
        if data.data.is_empty() || data.variables.is_empty() {
            return Ok(());
        }
        root.fill(&WHITE).map_err(draw_error)?;

        let y_max = max_value(&data.data[0]);
        let mut chart = ChartBuilder::on(root)
            .caption("Operating Point Analysis", ("sans-serif", 30).into_font())
            .x_label_area_size(80)
            .y_label_area_size(60)
            .build_cartesian_2d(0..data.variables.len(), 0.0..y_max)
            .map_err(draw_error)?;
        chart.configure_mesh().draw().map_err(draw_error)?;

        let values = &data.data[0];
        data.variables
            .iter()
            .zip(values.iter())
            .enumerate()
            .try_for_each(|(i, (var, value))| -> Result<(), BackendError> {
                let color = op_color(var);
                // Draw a vertical line from 0 to value
                let points = vec![(i, 0.0), (i, to_plot_f64(*value))];
                let line = LineSeries::new(points, color.stroke_width(3));
                chart.draw_series(line).map_err(draw_error)?;
                // Draw a point at the top
                let top = Circle::new((i, to_plot_f64(*value)), 5, color.filled());
                let marker = std::iter::once(top);
                chart.draw_series(marker).map_err(draw_error)?;
                Ok(())
            })?;

        Ok(())
    }

    /// Draw the DC sweep line plot on any backend.
    fn draw_dc<DB: DrawingBackend>(
        root: &DrawingArea<DB, Shift>,
        data: &OutputData,
    ) -> Result<(), BackendError>
    where
        DB::ErrorType: std::fmt::Debug,
    {
        if data.data.is_empty() || data.variables.is_empty() {
            return Ok(());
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

        // A nested sweep has more points than outer sweep values: plot against
        // the point index instead so no data points are silently dropped.
        let (caption, x_values): (String, Vec<f64>) = match (second_parameter, second_values) {
            (Some(second), Some(_)) => (
                format!("DC Sweep (nested): {parameter} x {second}"),
                (0..data.data.len()).map(|i| i as f64).collect(),
            ),
            _ => (
                format!("DC Sweep: {parameter}"),
                values.iter().copied().map(to_plot_f64).collect(),
            ),
        };

        root.fill(&WHITE).map_err(draw_error)?;

        let (x_min, x_max) = find_min_max(&x_values);
        let y_max = max_value_for_all_vars(&data.data);

        let mut chart = ChartBuilder::on(root)
            .caption(caption.as_str(), ("sans-serif", 30).into_font())
            .x_label_area_size(50)
            .y_label_area_size(60)
            .build_cartesian_2d(x_min..x_max, 0.0..y_max)
            .map_err(draw_error)?;

        chart.configure_mesh().draw().map_err(draw_error)?;

        // Draw lines for each variable
        data.variables.iter().enumerate().try_for_each(
            |(var_idx, var)| -> Result<(), BackendError> {
                // Plotters requires f64 for coordinate types - this is the crate boundary
                let points = dc_points(&x_values, &data.data, var_idx);
                let color = series_color(var_idx);
                let legend = move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], color);
                let line = LineSeries::new(points, color.stroke_width(2));
                let series = chart.draw_series(line).map_err(draw_error)?;
                series.label(var.name.clone()).legend(legend);
                Ok(())
            },
        )?;

        chart
            .configure_series_labels()
            .position(SeriesLabelPosition::UpperRight)
            .draw()
            .map_err(draw_error)?;

        Ok(())
    }

    /// Draw the AC Bode plot on any backend.
    fn draw_ac<DB: DrawingBackend>(
        root: &DrawingArea<DB, Shift>,
        data: &OutputData,
    ) -> Result<(), BackendError>
    where
        DB::ErrorType: std::fmt::Debug,
    {
        if data.data.is_empty() || data.variables.is_empty() {
            return Ok(());
        }

        let Some(Metadata::Ac { frequencies }) = &data.metadata else {
            return Err(BackendError::ValidationError(
                "AC analysis requires Ac metadata".into(),
            ));
        };

        root.fill(&WHITE).map_err(draw_error)?;

        // Convert to log scale for x-axis
        // Plotters uses f64 internally - these are crate boundary conversions
        let (freq_min, freq_max) = find_min_max(frequencies);

        // Convert magnitude to dB - plotters data format requires f64
        let data_db: Vec<Vec<f64>> = data
            .data
            .iter()
            .map(|row| row.iter().map(|v| to_plot_f64(db_scale(*v))).collect())
            .collect();

        let db_max = max_value_for_all_vars(&data_db);
        let db_min = -100.0;

        let mut chart = ChartBuilder::on(root)
            .caption("AC Analysis (Bode Plot)", ("sans-serif", 30).into_font())
            .x_label_area_size(50)
            .y_label_area_size(60)
            .build_cartesian_2d(
                (freq_min.log10()..freq_max.log10()).log_scale(),
                db_min..db_max,
            )
            .map_err(draw_error)?;

        chart.configure_mesh().draw().map_err(draw_error)?;

        // Draw lines for each variable
        data.variables.iter().enumerate().try_for_each(
            |(var_idx, var)| -> Result<(), BackendError> {
                // Plotters requires f64 for coordinate types - crate boundary
                let points = ac_points(frequencies, &data_db, var_idx);
                let color = series_color(var_idx);
                let legend = move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], color);
                let line = LineSeries::new(points, color.stroke_width(2));
                let series = chart.draw_series(line).map_err(draw_error)?;
                series.label(var.name.clone()).legend(legend);
                Ok(())
            },
        )?;

        chart
            .configure_series_labels()
            .position(SeriesLabelPosition::UpperRight)
            .draw()
            .map_err(draw_error)?;

        Ok(())
    }

    /// Draw noise spectra on any backend.
    fn draw_noise<DB: DrawingBackend>(
        root: &DrawingArea<DB, Shift>,
        data: &OutputData,
    ) -> Result<(), BackendError>
    where
        DB::ErrorType: std::fmt::Debug,
    {
        if data.data.is_empty() || data.variables.is_empty() {
            return Ok(());
        }

        let Some(Metadata::Noise { frequencies, .. }) = &data.metadata else {
            return Err(BackendError::ValidationError(
                "NOISE analysis requires Noise metadata".into(),
            ));
        };

        root.fill(&WHITE).map_err(draw_error)?;
        let (freq_min, freq_max) = find_min_max(frequencies);
        let data_db: Vec<Vec<f64>> = data
            .data
            .iter()
            .map(|row| row.iter().map(|v| noise_db(*v)).collect())
            .collect();
        let db_max = max_value_for_all_vars(&data_db);
        let db_min = -240.0;

        let mut chart = ChartBuilder::on(root)
            .caption("Noise Analysis", ("sans-serif", 30).into_font())
            .x_label_area_size(50)
            .y_label_area_size(60)
            .build_cartesian_2d(
                (freq_min.log10()..freq_max.log10()).log_scale(),
                db_min..db_max,
            )
            .map_err(draw_error)?;
        chart.configure_mesh().draw().map_err(draw_error)?;

        data.variables.iter().enumerate().try_for_each(
            |(var_idx, var)| -> Result<(), BackendError> {
                let points = ac_points(frequencies, &data_db, var_idx);
                let color = series_color(var_idx);
                let legend = move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], color);
                let line = LineSeries::new(points, color.stroke_width(2));
                let series = chart.draw_series(line).map_err(draw_error)?;
                series.label(var.name.clone()).legend(legend);
                Ok(())
            },
        )?;

        chart
            .configure_series_labels()
            .position(SeriesLabelPosition::UpperRight)
            .draw()
            .map_err(draw_error)?;
        Ok(())
    }

    /// Draw the transient time series on any backend.
    fn draw_tran<DB: DrawingBackend>(
        root: &DrawingArea<DB, Shift>,
        data: &OutputData,
    ) -> Result<(), BackendError>
    where
        DB::ErrorType: std::fmt::Debug,
    {
        if data.data.is_empty() || data.variables.is_empty() {
            return Ok(());
        }

        let Some(Metadata::Tran { time_points }) = &data.metadata else {
            return Err(BackendError::ValidationError(
                "TRAN analysis requires Tran metadata".into(),
            ));
        };

        root.fill(&WHITE).map_err(draw_error)?;

        let (time_min, time_max) = find_min_max(time_points);
        let y_max = max_value_for_all_vars(&data.data);

        let mut chart = ChartBuilder::on(root)
            .caption("Transient Analysis", ("sans-serif", 30).into_font())
            .x_label_area_size(50)
            .y_label_area_size(60)
            .build_cartesian_2d(time_min..time_max, 0.0..y_max)
            .map_err(draw_error)?;

        chart.configure_mesh().draw().map_err(draw_error)?;

        // Draw lines for each variable
        data.variables.iter().enumerate().try_for_each(
            |(var_idx, var)| -> Result<(), BackendError> {
                let points = tran_points(time_points, &data.data, var_idx);
                let color = series_color(var_idx);
                let legend = move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], color);
                let line = LineSeries::new(points, color.stroke_width(2));
                let series = chart.draw_series(line).map_err(draw_error)?;
                series.label(var.name.clone()).legend(legend);
                Ok(())
            },
        )?;

        chart
            .configure_series_labels()
            .position(SeriesLabelPosition::UpperRight)
            .draw()
            .map_err(draw_error)?;

        Ok(())
    }
}

impl Default for PlotBackend {
    fn default() -> Self {
        Self::new("plots".into(), "output".into())
    }
}

/// Map a backend drawing error into a plot error.
fn draw_error<E: std::error::Error + Send + Sync>(error: DrawingAreaErrorKind<E>) -> BackendError {
    BackendError::PlotError(error.to_string())
}

/// Error for an analysis type without a plot.
fn unknown_analysis_type(analysis_type: &str) -> BackendError {
    BackendError::ValidationError(format!("Unknown analysis type: {analysis_type}"))
}

/// Encode an RGB pixel buffer as PNG.
fn encode_png(buffer: &[u8]) -> Result<Vec<u8>, BackendError> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, PLOT_SIZE.0, PLOT_SIZE.1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|error| BackendError::PlotError(format!("PNG encoding failed: {error}")))?;
        writer
            .write_image_data(buffer)
            .map_err(|error| BackendError::PlotError(format!("PNG encoding failed: {error}")))?;
    }
    Ok(bytes)
}

/// Color cycle for multi-variable plots
const fn series_color(var_idx: usize) -> RGBColor {
    match var_idx % 5 {
        0 => BLUE,
        1 => RED,
        2 => GREEN,
        3 => CYAN,
        _ => MAGENTA,
    }
}

/// Operating-point bar color based on variable kind
fn op_color(var: &OutputVariable) -> RGBColor {
    if var.name.starts_with('V') || var.unit == "V" {
        BLUE
    } else {
        RED
    }
}

/// Build DC sweep points for one variable
fn dc_points(sweep_values: &[f64], data: &[Vec<Numeric>], var_idx: usize) -> Vec<(f64, f64)> {
    sweep_values
        .iter()
        .enumerate()
        .map(|(i, x)| (*x, to_plot_f64(data[i][var_idx])))
        .collect()
}

/// Build AC points (log-frequency, dB) for one variable
fn noise_db(value: Numeric) -> f64 {
    to_plot_f64(db_scale(value.max(1e-30).sqrt()))
}

fn ac_points(frequencies: &[Numeric], data_db: &[Vec<f64>], var_idx: usize) -> Vec<(f64, f64)> {
    frequencies
        .iter()
        .enumerate()
        .map(|(i, freq)| (to_plot_f64(*freq).log10(), data_db[i][var_idx]))
        .collect()
}

/// Build transient points for one variable
fn tran_points(time_points: &[Numeric], data: &[Vec<Numeric>], var_idx: usize) -> Vec<(f64, f64)> {
    time_points
        .iter()
        .enumerate()
        .map(|(i, time)| (to_plot_f64(*time), to_plot_f64(data[i][var_idx])))
        .collect()
}

/// Find min and max values in a slice
fn find_min_max(values: &[Numeric]) -> (f64, f64) {
    let min = values
        .iter()
        .copied()
        .reduce(|m, v| if v < m { v } else { m })
        .unwrap_or_default();
    let max = values
        .iter()
        .copied()
        .reduce(|m, v| if v > m { v } else { m })
        .unwrap_or_default();
    (to_plot_f64(min), to_plot_f64(max))
}

/// Get maximum value from a data row
fn max_value(values: &[Numeric]) -> f64 {
    let max = values
        .iter()
        .copied()
        .reduce(|m, v| if v > m { v } else { m })
        .unwrap_or_default();
    to_plot_f64(max).max(1.0)
}

/// Get maximum value across all variables and data points
fn max_value_for_all_vars<T: Copy + PartialOrd + Default>(data: &[Vec<T>]) -> T {
    data.iter()
        .flat_map(|row| row.iter())
        .copied()
        .reduce(|m, v| if v > m { v } else { m })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
