use super::{Backend, OutputData};
use crate::backends::BackendError;
use crate::backends::pipeline::Metadata;
use plotters::prelude::*;
use std::path::Path;

// Note: This file uses f64 for plotters crate compatibility.
// The plotters crate requires f64 for all coordinate and data types,
// so conversions happen at this backend boundary. Numeric type from
// crate::spot is used internally and converted to f64 for plotting.

/// A backend for generating visual plots of simulation results.
///
/// # Supported Analysis Types
/// - **OP**: Bar chart of operating point values
/// - **DC**: Line plot vs sweep parameter
/// - **AC**: Bode plot (magnitude vs frequency)
/// - **TRAN**: Time series plot
///
/// # Output Format
/// SVG files in specified output directory
///
/// # Example
/// ```no_run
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
    pub fn new(output_dir: String, prefix: String) -> Self {
        Self { output_dir, prefix }
    }

    /// Plot operating point data as a bar chart
    ///
    /// X-axis: variable names
    /// Y-axis: values
    /// Uses different colors for voltage (V) vs current (I)
    fn plot_op_data(&self, data: &OutputData) -> Result<(), BackendError> {
        if data.data.is_empty() || data.variables.is_empty() {
            return Ok(());
        }

        let filename = format!("{}/{}_op.svg", self.output_dir, self.prefix);

        // Ensure output directory exists
        if let Some(parent) = Path::new(&filename).parent() {
            std::fs::create_dir_all(parent)?;
        }

        let root = SVGBackend::new(&filename, (800, 600)).into_drawing_area();
        root.fill(&WHITE)?;

        let y_max = self.get_max_value(&data.data[0]);
        let mut chart = ChartBuilder::on(&root)
            .caption("Operating Point Analysis", ("sans-serif", 30).into_font())
            .x_label_area_size(80)
            .y_label_area_size(60)
            .build_cartesian_2d(0..data.variables.len(), 0.0..y_max)?;

        chart.configure_mesh().draw()?;

        let values = &data.data[0];

        // Draw bars using vertical lines for each variable
        data.variables
            .iter()
            .zip(values.iter())
            .enumerate()
            .try_for_each(|(i, (var, value))| -> Result<(), BackendError> {
                let color = Self::op_color(var);
                // Draw a vertical line from 0 to value
                let points = vec![(i, 0.0), (i, *value)];
                chart.draw_series(LineSeries::new(points, color.stroke_width(3)))?;
                // Draw a point at the top
                let top = Circle::new((i, *value), 5, color.filled());
                chart.draw_series(std::iter::once(top))?;
                Ok(())
            })?;

        Ok(())
    }

    /// Plot DC sweep data as a line plot
    ///
    /// X-axis: sweep parameter values
    /// Y-axis: output variables
    /// Multiple lines for multiple variables
    fn plot_dc_data(&self, data: &OutputData) -> Result<(), BackendError> {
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
            _ => (format!("DC Sweep: {parameter}"), values.clone()),
        };

        let filename = format!("{}/{}_dc.svg", self.output_dir, self.prefix);

        // Ensure output directory exists
        if let Some(parent) = Path::new(&filename).parent() {
            std::fs::create_dir_all(parent)?;
        }

        let root = SVGBackend::new(&filename, (800, 600)).into_drawing_area();
        root.fill(&WHITE)?;

        let (x_min, x_max) = self.find_min_max(&x_values);
        let y_max = self.get_max_value_for_all_vars(&data.data);

        let mut chart = ChartBuilder::on(&root)
            .caption(caption.as_str(), ("sans-serif", 30).into_font())
            .x_label_area_size(50)
            .y_label_area_size(60)
            .build_cartesian_2d(x_min..x_max, 0.0..y_max)?;

        chart.configure_mesh().draw()?;

        // Draw lines for each variable
        data.variables.iter().enumerate().try_for_each(
            |(var_idx, var)| -> Result<(), BackendError> {
                // Plotters requires f64 for coordinate types - this is the crate boundary
                let points = Self::dc_points(&x_values, &data.data, var_idx);
                let color = Self::series_color(var_idx);
                let legend = move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], color);
                let series = chart.draw_series(LineSeries::new(points, color.stroke_width(2)))?;
                series.label(var.name.clone()).legend(legend);
                Ok(())
            },
        )?;

        chart
            .configure_series_labels()
            .position(SeriesLabelPosition::UpperRight)
            .draw()?;

        Ok(())
    }

    /// Plot AC analysis data as a Bode plot
    ///
    /// X-axis: frequency (log scale)
    /// Y-axis: magnitude (dB)
    fn plot_ac_data(&self, data: &OutputData) -> Result<(), BackendError> {
        if data.data.is_empty() || data.variables.is_empty() {
            return Ok(());
        }

        let Some(Metadata::Ac { frequencies }) = &data.metadata else {
            return Err(BackendError::ValidationError(
                "AC analysis requires Ac metadata".into(),
            ));
        };

        let filename = format!("{}/{}_ac.svg", self.output_dir, self.prefix);

        // Ensure output directory exists
        if let Some(parent) = Path::new(&filename).parent() {
            std::fs::create_dir_all(parent)?;
        }

        let root = SVGBackend::new(&filename, (800, 600)).into_drawing_area();
        root.fill(&WHITE)?;

        // Convert to log scale for x-axis
        // Plotters uses f64 internally - these are crate boundary conversions
        let freq_min = frequencies.iter().cloned().fold(f64::INFINITY, f64::min);
        let freq_max = frequencies
            .iter()
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max);

        // Convert magnitude to dB - plotters data format requires f64
        let data_db: Vec<Vec<f64>> = data
            .data
            .iter()
            .map(|row| row.iter().map(|v| Self::db_scale(*v)).collect())
            .collect();

        let db_max = self.get_max_value_for_all_vars(&data_db);
        let db_min = -100.0;

        let mut chart = ChartBuilder::on(&root)
            .caption("AC Analysis (Bode Plot)", ("sans-serif", 30).into_font())
            .x_label_area_size(50)
            .y_label_area_size(60)
            .build_cartesian_2d(
                (freq_min.log10()..freq_max.log10()).log_scale(),
                db_min..db_max,
            )?;

        chart.configure_mesh().draw()?;

        // Draw lines for each variable
        data.variables.iter().enumerate().try_for_each(
            |(var_idx, var)| -> Result<(), BackendError> {
                // Plotters requires f64 for coordinate types - crate boundary
                let points = Self::ac_points(frequencies, &data_db, var_idx);
                let color = Self::series_color(var_idx);
                let legend = move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], color);
                let series = chart.draw_series(LineSeries::new(points, color.stroke_width(2)))?;
                series.label(var.name.clone()).legend(legend);
                Ok(())
            },
        )?;

        chart
            .configure_series_labels()
            .position(SeriesLabelPosition::UpperRight)
            .draw()?;

        Ok(())
    }

    /// Plot transient analysis data as a time series
    ///
    /// X-axis: time
    /// Y-axis: variables
    /// Multiple lines for different nodes/signals
    fn plot_tran_data(&self, data: &OutputData) -> Result<(), BackendError> {
        if data.data.is_empty() || data.variables.is_empty() {
            return Ok(());
        }

        let Some(Metadata::Tran { time_points }) = &data.metadata else {
            return Err(BackendError::ValidationError(
                "TRAN analysis requires Tran metadata".into(),
            ));
        };

        let filename = format!("{}/{}_tran.svg", self.output_dir, self.prefix);

        // Ensure output directory exists
        if let Some(parent) = Path::new(&filename).parent() {
            std::fs::create_dir_all(parent)?;
        }

        let root = SVGBackend::new(&filename, (800, 600)).into_drawing_area();
        root.fill(&WHITE)?;

        let (time_min, time_max) = self.find_min_max(time_points);
        let y_max = self.get_max_value_for_all_vars(&data.data);

        let mut chart = ChartBuilder::on(&root)
            .caption("Transient Analysis", ("sans-serif", 30).into_font())
            .x_label_area_size(50)
            .y_label_area_size(60)
            .build_cartesian_2d(time_min..time_max, 0.0..y_max)?;

        chart.configure_mesh().draw()?;

        // Draw lines for each variable
        data.variables.iter().enumerate().try_for_each(
            |(var_idx, var)| -> Result<(), BackendError> {
                let points = Self::tran_points(time_points, &data.data, var_idx);
                let color = Self::series_color(var_idx);
                let legend = move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], color);
                let series = chart.draw_series(LineSeries::new(points, color.stroke_width(2)))?;
                series.label(var.name.clone()).legend(legend);
                Ok(())
            },
        )?;

        chart
            .configure_series_labels()
            .position(SeriesLabelPosition::UpperRight)
            .draw()?;

        Ok(())
    }

    /// Helper: color cycle for multi-variable plots
    fn series_color(var_idx: usize) -> RGBColor {
        match var_idx % 5 {
            0 => BLUE,
            1 => RED,
            2 => GREEN,
            3 => CYAN,
            _ => MAGENTA,
        }
    }

    /// Helper: choose the operating-point bar color based on variable kind
    fn op_color(var: &crate::backends::pipeline::OutputVariable) -> RGBColor {
        if var.name.starts_with('V') || var.unit == "V" {
            BLUE
        } else {
            RED
        }
    }

    /// Helper: convert a magnitude to decibels for plotting
    fn db_scale(value: f64) -> f64 {
        if value > 0.0 {
            20.0 * value.log10()
        } else {
            -100.0
        }
    }

    /// Helper: build DC sweep points for one variable
    fn dc_points(sweep_values: &[f64], data: &[Vec<f64>], var_idx: usize) -> Vec<(f64, f64)> {
        sweep_values
            .iter()
            .enumerate()
            .map(|(i, x)| (*x, data[i][var_idx]))
            .collect()
    }

    /// Helper: build AC points (log-frequency, dB) for one variable
    fn ac_points(frequencies: &[f64], data_db: &[Vec<f64>], var_idx: usize) -> Vec<(f64, f64)> {
        frequencies
            .iter()
            .enumerate()
            .map(|(i, freq)| (freq.log10(), data_db[i][var_idx]))
            .collect()
    }

    /// Helper: build transient points for one variable
    fn tran_points(time_points: &[f64], data: &[Vec<f64>], var_idx: usize) -> Vec<(f64, f64)> {
        time_points
            .iter()
            .enumerate()
            .map(|(i, time)| (*time, data[i][var_idx]))
            .collect()
    }

    /// Helper: Find min and max values in a slice
    fn find_min_max(&self, values: &[f64]) -> (f64, f64) {
        let min = values.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        (min, max)
    }

    /// Helper: Get maximum value from a data row
    fn get_max_value(&self, values: &[f64]) -> f64 {
        values
            .iter()
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max)
            .max(1.0)
    }

    /// Helper: Get maximum value across all variables and data points
    fn get_max_value_for_all_vars(&self, data: &[Vec<f64>]) -> f64 {
        data.iter()
            .flat_map(|row| row.iter())
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max)
            .max(1.0)
    }
}

impl Default for PlotBackend {
    fn default() -> Self {
        Self::new("plots".into(), "output".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::pipeline::{OutputData, OutputVariable};

    /// Test PlotBackend creation with custom parameters
    ///
    /// **Given** custom output directory and prefix strings
    /// **When** PlotBackend::new() is called with these parameters
    /// **Then** the backend should store them correctly
    #[test]
    fn test_plot_backend_creation() {
        // Given: custom output directory and prefix strings
        // When: PlotBackend::new() is called with these parameters
        let backend = PlotBackend::new("plots".into(), "test".into());
        // Then: the backend should store them correctly
        assert_eq!(backend.output_dir, "plots");
        assert_eq!(backend.prefix, "test");
    }

    /// Test PlotBackend default initialization
    ///
    /// **Given** no explicit parameters
    /// **When** PlotBackend::default() is called
    /// **Then** default values should be used
    #[test]
    fn test_plot_backend_default() {
        // Given: no explicit parameters
        // When: PlotBackend::default() is called
        let backend = PlotBackend::default();
        // Then: default values should be used
        assert_eq!(backend.output_dir, "plots");
        assert_eq!(backend.prefix, "output");
    }

    /// Test PlotBackend with empty OP data
    ///
    /// **Given** a PlotBackend and empty OP OutputData
    /// **When** output_data() is called with empty data
    /// **Then** it should succeed (no-op for empty data)
    #[test]
    fn test_op_data_empty() {
        // Given: a PlotBackend and empty OP OutputData
        let backend = PlotBackend::new("plots".into(), "test".into());
        let data = OutputData::new("op".into(), vec![], vec![], None);
        // When: output_data() is called with empty data
        let result = backend.output_data(data);
        // Then: it should succeed (no-op for empty data)
        assert!(result.is_ok());
    }

    /// Test PlotBackend DC analysis with missing metadata
    ///
    /// **Given** a PlotBackend and DC OutputData without metadata
    /// **When** output_data() is called
    /// **Then** it should return an error
    #[test]
    fn test_dc_data_missing_metadata() {
        // Given: a PlotBackend and DC OutputData without metadata
        let backend = PlotBackend::new("plots".into(), "test".into());
        let variables = vec![OutputVariable {
            name: "V(1)".into(),
            unit: "V".into(),
        }];
        let data = OutputData::new("dc".into(), variables, vec![vec![1.0, 2.0]], None);
        // When: output_data() is called
        let result = backend.output_data(data);
        // Then: it should return an error
        assert!(result.is_err());
    }

    /// Test PlotBackend AC analysis with missing metadata
    ///
    /// **Given** a PlotBackend and AC OutputData without metadata
    /// **When** output_data() is called
    /// **Then** it should return an error
    #[test]
    fn test_ac_data_missing_metadata() {
        // Given: a PlotBackend and AC OutputData without metadata
        let backend = PlotBackend::new("plots".into(), "test".into());
        let variables = vec![OutputVariable {
            name: "V(1)".into(),
            unit: "V".into(),
        }];
        let data = OutputData::new("ac".into(), variables, vec![vec![1.0, 2.0]], None);
        // When: output_data() is called
        let result = backend.output_data(data);
        // Then: it should return an error
        assert!(result.is_err());
    }

    /// Test PlotBackend TRAN analysis with missing metadata
    ///
    /// **Given** a PlotBackend and TRAN OutputData without metadata
    /// **When** output_data() is called
    /// **Then** it should return an error
    #[test]
    fn test_tran_data_missing_metadata() {
        // Given: a PlotBackend and TRAN OutputData without metadata
        let backend = PlotBackend::new("plots".into(), "test".into());
        let variables = vec![OutputVariable {
            name: "V(1)".into(),
            unit: "V".into(),
        }];
        let data = OutputData::new("tran".into(), variables, vec![vec![1.0, 2.0]], None);
        // When: output_data() is called
        let result = backend.output_data(data);
        // Then: it should return an error
        assert!(result.is_err());
    }

    /// Test PlotBackend with unknown analysis type
    ///
    /// **Given** a PlotBackend and OutputData with unknown analysis type
    /// **When** output_data() is called
    /// **Then** it should return an error
    #[test]
    fn test_unknown_analysis_type() {
        // Given: a PlotBackend and OutputData with unknown analysis type
        let backend = PlotBackend::new("plots".into(), "test".into());
        let data = OutputData::new("unknown".into(), vec![], vec![], None);
        // When: output_data() is called
        let result = backend.output_data(data);
        // Then: it should return an error
        assert!(result.is_err());
    }
}
