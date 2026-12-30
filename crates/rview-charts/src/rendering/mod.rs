//! Backend-neutral chart layout and geometry generation.
//!
//! The module emits logical-pixel drawing commands. UI adapters translate
//! these commands to CPUI Painter or another rendering backend.

mod area;
mod bars;
mod candles;
mod geometry;
mod histogram;
mod layout;
mod line;
mod overlays;

pub use area::{AreaStyle, render_area};
pub use bars::{BarStyle, render_bars};
pub use candles::{CandlestickStyle, render_candlesticks};
pub use geometry::{Color, DrawCommand, Point, Rect, render_crosshair};
pub use histogram::{HistogramStyle, render_histogram, render_histogram_with_colors};
pub use layout::{ChartLayout, LayoutOptions, PaneLayoutSpec, layout_panes};
pub use line::{render_line, render_line_styled};
pub use overlays::{
    MarkerShape, PriceLinePattern, PriceLineStyle, SeriesMarker, render_markers, render_price_line,
};

use crate::{ChartSeries, SeriesData, SeriesKind};

/// Renders one visible chart series using its assigned price scale.
///
/// The caller supplies the shared time scale and the price scale resolved for
/// this series' `price_scale_id`. Hidden series deliberately emit no commands.
#[must_use]
pub fn render_series(
    series: &ChartSeries,
    first_logical_index: f64,
    time_scale: crate::TimeScale,
    price_scale: crate::PriceScale,
) -> Vec<DrawCommand> {
    render_series_with_pixel_ratio(series, first_logical_index, time_scale, price_scale, 1.0)
}

/// Renders a series with geometry sized for the target horizontal pixel ratio.
///
/// This contiguous-data entry point is retained for callers whose data points
/// occupy consecutive logical slots. Use `render_series_with_logical_indices`
/// when the chart-wide timeline contains timestamps absent from this series.
#[must_use]
pub fn render_series_with_pixel_ratio(
    series: &ChartSeries,
    first_logical_index: f64,
    time_scale: crate::TimeScale,
    price_scale: crate::PriceScale,
    pixel_ratio: f64,
) -> Vec<DrawCommand> {
    render_series_impl(
        series,
        None,
        first_logical_index,
        time_scale,
        price_scale,
        pixel_ratio,
    )
}

/// Renders a series while preserving its positions in the shared chart timeline.
///
/// # Parameters
/// - series: Series and its rendering options.
/// - logical_indices: One chart-wide logical index for each data point, in data order.
/// - time_scale: Shared horizontal coordinate transform.
/// - price_scale: Price transform assigned to this series.
/// - pixel_ratio: Physical pixels per logical horizontal pixel.
///
/// # Process
/// Uses explicit logical positions for every point. Candles and bars remain
/// anchored to their own slots; line and area renderers connect adjacent data
/// points across temporal gaps without compressing their horizontal distance.
///
/// # Returns
/// Backend-neutral draw commands; mismatched index counts or invalid ratios emit no commands.
#[must_use]
pub fn render_series_with_logical_indices(
    series: &ChartSeries,
    logical_indices: &[usize],
    time_scale: crate::TimeScale,
    price_scale: crate::PriceScale,
    pixel_ratio: f64,
) -> Vec<DrawCommand> {
    if logical_indices.len() != series.data().len() {
        return Vec::new();
    }
    render_series_impl(
        series,
        Some(logical_indices),
        0.0,
        time_scale,
        price_scale,
        pixel_ratio,
    )
}

fn render_series_impl(
    series: &ChartSeries,
    logical_indices: Option<&[usize]>,
    first_logical_index: f64,
    time_scale: crate::TimeScale,
    price_scale: crate::PriceScale,
    pixel_ratio: f64,
) -> Vec<DrawCommand> {
    if !pixel_ratio.is_finite() || pixel_ratio <= 0.0 {
        return Vec::new();
    }
    if !series.options().visible {
        return Vec::new();
    }
    match series.kind() {
        SeriesKind::Candlestick => {
            let mut data = Vec::new();
            let mut indices = Vec::new();
            for (index, point) in series.data().iter().enumerate() {
                if let SeriesData::Candlestick(value) = point {
                    data.push(value.clone());
                    if let Some(source_indices) = logical_indices {
                        indices.push(source_indices[index]);
                    } else if series
                        .data()
                        .iter()
                        .any(|item| matches!(item, SeriesData::Whitespace(_)))
                    {
                        indices.push(first_logical_index.max(0.0) as usize + index);
                    }
                }
            }
            let has_whitespace = series
                .data()
                .iter()
                .any(|item| matches!(item, SeriesData::Whitespace(_)));
            let resolved_indices = if logical_indices.is_some() || has_whitespace {
                Some(indices.as_slice())
            } else {
                None
            };
            candles::render_candlesticks_at_indices(
                &data,
                resolved_indices,
                first_logical_index,
                time_scale,
                price_scale,
                CandlestickStyle {
                    rising: series.options().up_color,
                    falling: series.options().down_color,
                    wick_visible: series.options().wick_visible,
                    border_visible: series.options().border_visible,
                    wick_rising: series
                        .options()
                        .wick_up_color
                        .unwrap_or(series.options().up_color),
                    wick_falling: series
                        .options()
                        .wick_down_color
                        .unwrap_or(series.options().down_color),
                    border_rising: series
                        .options()
                        .border_up_color
                        .unwrap_or(series.options().up_color),
                    border_falling: series
                        .options()
                        .border_down_color
                        .unwrap_or(series.options().down_color),
                    ..CandlestickStyle::default()
                },
                pixel_ratio,
            )
        }
        SeriesKind::Bar => {
            let mut data = Vec::new();
            let mut indices = Vec::new();
            for (index, point) in series.data().iter().enumerate() {
                if let SeriesData::Bar(value) = point {
                    data.push(value.clone());
                    if let Some(source_indices) = logical_indices {
                        indices.push(source_indices[index]);
                    } else if series
                        .data()
                        .iter()
                        .any(|item| matches!(item, SeriesData::Whitespace(_)))
                    {
                        indices.push(first_logical_index.max(0.0) as usize + index);
                    }
                }
            }
            let has_whitespace = series
                .data()
                .iter()
                .any(|item| matches!(item, SeriesData::Whitespace(_)));
            let resolved_indices = if logical_indices.is_some() || has_whitespace {
                Some(indices.as_slice())
            } else {
                None
            };
            bars::render_bars_at_indices(
                &data,
                resolved_indices,
                first_logical_index,
                time_scale,
                price_scale,
                BarStyle {
                    rising: series.options().up_color,
                    falling: series.options().down_color,
                    ..BarStyle::default()
                },
            )
        }
        SeriesKind::Line => {
            let values: Vec<f64> = series
                .data()
                .iter()
                .map(|point| match point {
                    SeriesData::Line(value) => value.value,
                    SeriesData::Whitespace(_) => f64::NAN,
                    _ => f64::NAN,
                })
                .collect();
            line::render_line_styled_at_indices(
                &values,
                line::LinePositions {
                    logical_indices,
                    first_logical_index,
                },
                time_scale,
                price_scale,
                series.options().color,
                series.options().line_width,
                series.options().line_style,
            )
        }
        SeriesKind::Area => {
            let values: Vec<f64> = series
                .data()
                .iter()
                .map(|point| match point {
                    SeriesData::Area(value) => value.value,
                    SeriesData::Whitespace(_) => f64::NAN,
                    _ => f64::NAN,
                })
                .collect();
            area::render_area_at_indices(
                &values,
                logical_indices,
                first_logical_index,
                time_scale,
                price_scale,
                AreaStyle {
                    baseline: series.options().area.base_value,
                    line_color: series
                        .options()
                        .area
                        .line_color
                        .unwrap_or(series.options().color),
                    top_color: series.options().area.top_color,
                    bottom_color: series.options().area.bottom_color,
                    line_width: series.options().line_width,
                },
            )
        }
        SeriesKind::Histogram => {
            let values: Vec<f64> = series
                .data()
                .iter()
                .map(|point| match point {
                    SeriesData::Histogram(value) => value.value,
                    _ => f64::NAN,
                })
                .collect();
            let colors: Vec<Option<crate::rendering::Color>> = series
                .data()
                .iter()
                .map(|point| match point {
                    SeriesData::Histogram(value) => value.color,
                    _ => None,
                })
                .collect();
            histogram::render_histogram_with_colors_and_pixel_ratio_at_indices(
                &values,
                &colors,
                histogram::HistogramPositions {
                    first_logical_index,
                    logical_indices,
                },
                time_scale,
                price_scale,
                HistogramStyle {
                    baseline: series.options().histogram.base_value,
                    positive: series
                        .options()
                        .histogram
                        .positive_color
                        .unwrap_or(series.options().up_color),
                    negative: series
                        .options()
                        .histogram
                        .negative_color
                        .unwrap_or(series.options().down_color),
                    column_width: series.options().histogram.column_width,
                },
                pixel_ratio,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CandlestickData, LineStyle, LogicalRange, PriceRange, PriceScale, Time, TimeScale,
    };

    #[test]
    fn series_dispatch_uses_series_kind_and_respects_visibility() {
        use crate::{Chart, ChartOptions, LineData, SeriesData, SeriesKind, SeriesOptions};

        let mut chart = Chart::new(ChartOptions::default());
        let line_id = chart.add_series(SeriesKind::Line);
        chart
            .apply_series_options(
                line_id,
                SeriesOptions {
                    color: Color::rgb(7, 8, 9),
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        chart
            .set_data(
                line_id,
                vec![
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(1),
                        value: 2.0,
                    }),
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(2),
                        value: 4.0,
                    }),
                ],
            )
            .unwrap();
        let time = TimeScale::new(LogicalRange::new(0.0, 2.0).unwrap(), 200.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let line = chart.series(line_id).unwrap();
        let commands = render_series(line, 0.0, time, price);
        assert_eq!(commands.len(), 1);
        assert!(
            matches!(commands[0], DrawCommand::Line { color, .. } if color == Color::rgb(7, 8, 9))
        );

        chart
            .apply_series_options(
                line_id,
                SeriesOptions {
                    visible: false,
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        assert!(render_series(chart.series(line_id).unwrap(), 0.0, time, price).is_empty());
    }

    #[test]
    fn area_series_is_a_first_class_rendered_series() {
        use crate::{Chart, ChartOptions, LineData, SeriesData, SeriesKind};

        let mut chart = Chart::new(ChartOptions::default());
        let id = chart.add_series(SeriesKind::Area);
        chart
            .set_data(
                id,
                vec![
                    SeriesData::Area(LineData {
                        time: Time::UtcTimestamp(1),
                        value: 4.0,
                    }),
                    SeriesData::Area(LineData {
                        time: Time::UtcTimestamp(2),
                        value: 7.0,
                    }),
                ],
            )
            .unwrap();
        let pane_id = chart.pane_ids()[0];
        assert!(chart.autoscale_price_range(pane_id, "right").is_some());
        assert_eq!(chart.last_value_labels().len(), 1);
        assert_eq!(chart.last_price_lines().len(), 1);
        let time = TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), 100.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let commands = render_series(chart.series(id).unwrap(), 0.0, time, price);

        assert!(
            commands
                .iter()
                .any(|command| matches!(command, DrawCommand::FillPolygon { .. }))
        );
        assert!(
            commands
                .iter()
                .any(|command| matches!(command, DrawCommand::Line { .. }))
        );
    }

    #[test]
    fn histogram_series_dispatch_uses_its_specific_options() {
        use crate::{
            Chart, ChartOptions, HistogramData, HistogramSeriesOptions, SeriesData, SeriesKind,
            SeriesOptions,
        };

        let mut chart = Chart::new(ChartOptions::default());
        let id = chart.add_series(SeriesKind::Histogram);
        let positive = Color::rgb(10, 20, 30);
        let negative = Color::rgb(40, 50, 60);
        chart
            .apply_series_options(
                id,
                SeriesOptions {
                    histogram: HistogramSeriesOptions {
                        base_value: 5.0,
                        positive_color: Some(positive),
                        negative_color: Some(negative),
                        column_width: 3.0,
                    },
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        chart
            .set_data(
                id,
                vec![
                    SeriesData::Histogram(HistogramData {
                        time: Time::UtcTimestamp(1),
                        value: 8.0,
                        color: Some(Color::rgb(90, 80, 70)),
                    }),
                    SeriesData::Histogram(HistogramData {
                        time: Time::UtcTimestamp(2),
                        value: 2.0,
                        color: None,
                    }),
                ],
            )
            .unwrap();
        let time = TimeScale::new(LogicalRange::new(0.0, 2.0).unwrap(), 200.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let commands = render_series(chart.series(id).unwrap(), 0.0, time, price);
        assert_eq!(commands.len(), 2);
        assert!(matches!(
            commands[0],
            DrawCommand::FillRect { color, rect }
                if color == Color::rgb(90, 80, 70) && (rect.width - 3.0).abs() < 1e-9
        ));
        assert!(matches!(
            commands[1],
            DrawCommand::FillRect { color, rect }
                if color == negative && (rect.width - 3.0).abs() < 1e-9
        ));
    }

    #[test]
    fn sparse_histogram_preserves_chart_wide_timestamp_slots() {
        use crate::{Chart, ChartOptions, HistogramData, LineData, SeriesData, SeriesKind};

        let mut chart = Chart::new(ChartOptions::default());
        let histogram_id = chart.add_series(SeriesKind::Histogram);
        chart
            .set_data(
                histogram_id,
                vec![
                    SeriesData::Histogram(HistogramData {
                        time: Time::UtcTimestamp(10),
                        value: 2.0,
                        color: None,
                    }),
                    SeriesData::Histogram(HistogramData {
                        time: Time::UtcTimestamp(30),
                        value: 4.0,
                        color: None,
                    }),
                ],
            )
            .unwrap();
        let line_id = chart.add_series(SeriesKind::Line);
        chart
            .set_data(
                line_id,
                vec![SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(20),
                    value: 3.0,
                })],
            )
            .unwrap();

        let indices = chart.logical_indices_for_series(histogram_id).unwrap();
        assert_eq!(indices, vec![0, 2]);
        let time = TimeScale::new(LogicalRange::new(-0.5, 2.5).unwrap(), 300.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let commands = render_series_with_logical_indices(
            chart.series(histogram_id).unwrap(),
            &indices,
            time,
            price,
            1.0,
        );
        let columns: Vec<_> = commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::FillRect { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect();
        assert_eq!(columns.len(), 2);
        let expected_distance = time.bar_spacing() * 2.0;
        let actual_distance = columns[1].x - columns[0].x;
        assert!((actual_distance - expected_distance).abs() < 1e-9);
    }

    #[test]
    fn sparse_ohlc_and_scalar_renderers_keep_chart_wide_logical_positions() {
        use crate::{BarData, Chart, ChartOptions, LineData, SeriesData, SeriesKind};

        let mut chart = Chart::new(ChartOptions::default());
        let candle_id = chart.add_series(SeriesKind::Candlestick);
        chart
            .set_data(
                candle_id,
                vec![
                    SeriesData::Candlestick(CandlestickData {
                        time: Time::UtcTimestamp(10),
                        open: 2.0,
                        high: 4.0,
                        low: 1.0,
                        close: 3.0,
                    }),
                    SeriesData::Candlestick(CandlestickData {
                        time: Time::UtcTimestamp(30),
                        open: 3.0,
                        high: 5.0,
                        low: 2.0,
                        close: 4.0,
                    }),
                ],
            )
            .unwrap();

        let bar_id = chart.add_series(SeriesKind::Bar);
        chart
            .set_data(
                bar_id,
                vec![
                    SeriesData::Bar(BarData {
                        time: Time::UtcTimestamp(10),
                        open: 2.0,
                        high: 4.0,
                        low: 1.0,
                        close: 3.0,
                    }),
                    SeriesData::Bar(BarData {
                        time: Time::UtcTimestamp(30),
                        open: 3.0,
                        high: 5.0,
                        low: 2.0,
                        close: 4.0,
                    }),
                ],
            )
            .unwrap();

        let line_id = chart.add_series(SeriesKind::Line);
        chart
            .set_data(
                line_id,
                vec![
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(10),
                        value: 2.0,
                    }),
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(30),
                        value: 4.0,
                    }),
                ],
            )
            .unwrap();

        let area_id = chart.add_series(SeriesKind::Area);
        chart
            .set_data(
                area_id,
                vec![
                    SeriesData::Area(LineData {
                        time: Time::UtcTimestamp(10),
                        value: 2.0,
                    }),
                    SeriesData::Area(LineData {
                        time: Time::UtcTimestamp(30),
                        value: 4.0,
                    }),
                ],
            )
            .unwrap();

        let gap_id = chart.add_series(SeriesKind::Histogram);
        chart
            .set_data(
                gap_id,
                vec![SeriesData::Histogram(crate::HistogramData {
                    time: Time::UtcTimestamp(20),
                    value: 1.0,
                    color: None,
                })],
            )
            .unwrap();

        let time = TimeScale::new(LogicalRange::new(-0.5, 2.5).unwrap(), 300.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let spacing = time.bar_spacing();
        let expected_distance = spacing * 2.0;

        let indices = chart.logical_indices_for_series(candle_id).unwrap();
        assert_eq!(indices, vec![0, 2]);
        let candles = render_series_with_logical_indices(
            chart.series(candle_id).unwrap(),
            &indices,
            time,
            price,
            1.0,
        );
        let candle_centers: Vec<_> = candles
            .iter()
            .filter_map(|command| match command {
                DrawCommand::FillRect { rect, .. } => Some(rect.x + rect.width / 2.0),
                _ => None,
            })
            .collect();
        assert_eq!(candle_centers.len(), 2);
        assert!(((candle_centers[1] - candle_centers[0]) - expected_distance).abs() < 1e-9);

        let indices = chart.logical_indices_for_series(bar_id).unwrap();
        let bars = render_series_with_logical_indices(
            chart.series(bar_id).unwrap(),
            &indices,
            time,
            price,
            1.0,
        );
        let bar_centers: Vec<_> = bars
            .iter()
            .step_by(3)
            .filter_map(|command| match command {
                DrawCommand::Line { from, .. } => Some(from.x),
                _ => None,
            })
            .collect();
        assert_eq!(bar_centers.len(), 2);
        assert!(((bar_centers[1] - bar_centers[0]) - expected_distance).abs() < 1e-9);

        for series_id in [line_id, area_id] {
            let indices = chart.logical_indices_for_series(series_id).unwrap();
            let commands = render_series_with_logical_indices(
                chart.series(series_id).unwrap(),
                &indices,
                time,
                price,
                1.0,
            );
            let segment = commands
                .iter()
                .find_map(|command| match command {
                    DrawCommand::Line { from, to, .. } => Some((from.x, to.x)),
                    _ => None,
                })
                .unwrap();
            assert!(((segment.1 - segment.0) - expected_distance).abs() < 1e-9);
        }
    }

    #[test]
    fn whitespace_preserves_time_slots_and_breaks_line_and_area_runs() {
        use crate::{Chart, ChartOptions, LineData, SeriesData, SeriesKind};

        let mut chart = Chart::new(ChartOptions::default());
        let line_id = chart.add_series(SeriesKind::Line);
        chart
            .set_data(
                line_id,
                vec![
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(10),
                        value: 2.0,
                    }),
                    SeriesData::Whitespace(Time::UtcTimestamp(20)),
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(30),
                        value: 4.0,
                    }),
                ],
            )
            .unwrap();

        let area_id = chart.add_series(SeriesKind::Area);
        chart
            .set_data(
                area_id,
                vec![
                    SeriesData::Area(LineData {
                        time: Time::UtcTimestamp(10),
                        value: 2.0,
                    }),
                    SeriesData::Whitespace(Time::UtcTimestamp(20)),
                    SeriesData::Area(LineData {
                        time: Time::UtcTimestamp(30),
                        value: 4.0,
                    }),
                ],
            )
            .unwrap();

        let time = TimeScale::new(LogicalRange::new(-0.5, 2.5).unwrap(), 300.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();

        for series_id in [line_id, area_id] {
            let indices = chart.logical_indices_for_series(series_id).unwrap();
            assert_eq!(indices, vec![0, 1, 2]);
            let commands = render_series_with_logical_indices(
                chart.series(series_id).unwrap(),
                &indices,
                time,
                price,
                1.0,
            );
            assert!(
                !commands
                    .iter()
                    .any(|command| matches!(command, DrawCommand::Line { .. }))
            );
            assert!(
                !commands
                    .iter()
                    .any(|command| matches!(command, DrawCommand::FillPolygon { .. }))
            );
        }
    }

    #[test]
    fn whitespace_keeps_ohlc_and_histogram_points_in_their_original_slots() {
        use crate::{
            BarData, CandlestickData, Chart, ChartOptions, HistogramData, SeriesData, SeriesKind,
        };

        let mut chart = Chart::new(ChartOptions::default());
        let candle_id = chart.add_series(SeriesKind::Candlestick);
        let bar_id = chart.add_series(SeriesKind::Bar);
        let histogram_id = chart.add_series(SeriesKind::Histogram);

        let candle = |time| {
            SeriesData::Candlestick(CandlestickData {
                time: Time::UtcTimestamp(time),
                open: 4.0,
                high: 6.0,
                low: 3.0,
                close: 5.0,
            })
        };
        let bar = |time| {
            SeriesData::Bar(BarData {
                time: Time::UtcTimestamp(time),
                open: 4.0,
                high: 6.0,
                low: 3.0,
                close: 5.0,
            })
        };
        let histogram = |time| {
            SeriesData::Histogram(HistogramData {
                time: Time::UtcTimestamp(time),
                value: 2.0,
                color: None,
            })
        };

        for (id, data) in [
            (
                candle_id,
                vec![
                    candle(10),
                    SeriesData::Whitespace(Time::UtcTimestamp(20)),
                    candle(30),
                ],
            ),
            (
                bar_id,
                vec![
                    bar(10),
                    SeriesData::Whitespace(Time::UtcTimestamp(20)),
                    bar(30),
                ],
            ),
            (
                histogram_id,
                vec![
                    histogram(10),
                    SeriesData::Whitespace(Time::UtcTimestamp(20)),
                    histogram(30),
                ],
            ),
        ] {
            chart.set_data(id, data).unwrap();
        }

        let time = TimeScale::new(LogicalRange::new(-0.5, 2.5).unwrap(), 300.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let expected_distance = time.bar_spacing() * 2.0;

        let candles = render_series_with_logical_indices(
            chart.series(candle_id).unwrap(),
            &[0, 1, 2],
            time,
            price,
            1.0,
        );
        let candle_centers: Vec<_> = candles
            .iter()
            .filter_map(|command| match command {
                DrawCommand::FillRect { rect, .. } => Some(rect.x + rect.width / 2.0),
                _ => None,
            })
            .collect();
        assert_eq!(candle_centers.len(), 2);
        assert!(((candle_centers[1] - candle_centers[0]) - expected_distance).abs() < 1e-9);

        let bars = render_series_with_logical_indices(
            chart.series(bar_id).unwrap(),
            &[0, 1, 2],
            time,
            price,
            1.0,
        );
        let bar_centers: Vec<_> = bars
            .iter()
            .step_by(3)
            .filter_map(|command| match command {
                DrawCommand::Line { from, .. } => Some(from.x),
                _ => None,
            })
            .collect();
        assert_eq!(bar_centers.len(), 2);
        assert!(((bar_centers[1] - bar_centers[0]) - expected_distance).abs() < 1e-9);

        let histogram = render_series_with_logical_indices(
            chart.series(histogram_id).unwrap(),
            &[0, 1, 2],
            time,
            price,
            1.0,
        );
        let histogram_centers: Vec<_> = histogram
            .iter()
            .filter_map(|command| match command {
                DrawCommand::FillRect { rect, .. } => Some(rect.x + rect.width / 2.0),
                _ => None,
            })
            .collect();
        assert_eq!(histogram_centers.len(), 2);
        assert!(((histogram_centers[1] - histogram_centers[0]) - expected_distance).abs() < 1e-9);
    }

    #[test]
    fn layout_reserves_axis_regions_without_overlap() {
        let layout = ChartLayout::new(800.0, 500.0, LayoutOptions::default()).unwrap();
        assert_eq!(layout.plot.width, 736.0);
        assert_eq!(layout.plot.height, 472.0);
        assert_eq!(layout.price_axis.x, layout.plot.right());
        assert_eq!(layout.time_axis.y, layout.plot.bottom());
    }

    #[test]
    fn layout_rejects_invalid_dimensions() {
        assert!(ChartLayout::new(20.0, 100.0, LayoutOptions::default()).is_none());
        assert!(ChartLayout::new(f64::NAN, 100.0, LayoutOptions::default()).is_none());
    }

    #[test]
    fn candle_renderer_emits_wick_and_body() {
        let data = [CandlestickData {
            time: Time::UtcTimestamp(1),
            open: 10.0,
            high: 12.0,
            low: 8.0,
            close: 11.0,
        }];
        let time = TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), 100.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 20.0).unwrap(), 100.0).unwrap();
        let commands = render_candlesticks(&data, 0.0, time, price, CandlestickStyle::default());
        assert_eq!(commands.len(), 3);
        assert!(matches!(commands[0], DrawCommand::Line { .. }));
        assert!(matches!(commands[1], DrawCommand::FillRect { .. }));
        assert!(matches!(commands[2], DrawCommand::StrokeRect { .. }));
    }

    #[test]
    fn candle_renderer_independently_controls_wicks_borders_and_their_colors() {
        let data = [CandlestickData {
            time: Time::UtcTimestamp(1),
            open: 10.0,
            high: 12.0,
            low: 8.0,
            close: 11.0,
        }];
        let time = TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), 100.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 20.0).unwrap(), 100.0).unwrap();
        let wick = Color::rgb(1, 2, 3);
        let border = Color::rgb(4, 5, 6);
        let commands = render_candlesticks(
            &data,
            0.0,
            time,
            price,
            CandlestickStyle {
                wick_rising: wick,
                border_rising: border,
                ..CandlestickStyle::default()
            },
        );
        assert!(matches!(commands[0], DrawCommand::Line { color, .. } if color == wick));
        assert!(matches!(commands[2], DrawCommand::StrokeRect { color, .. } if color == border));
        let commands = render_candlesticks(
            &data,
            0.0,
            time,
            price,
            CandlestickStyle {
                wick_visible: false,
                border_visible: false,
                ..CandlestickStyle::default()
            },
        );
        assert_eq!(commands.len(), 1);
        assert!(matches!(commands[0], DrawCommand::FillRect { .. }));
    }

    #[test]
    fn candle_renderer_skips_invalid_style() {
        let time = TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), 100.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 20.0).unwrap(), 100.0).unwrap();
        assert!(
            render_candlesticks(
                &[],
                0.0,
                time,
                price,
                CandlestickStyle {
                    body_width: f64::NAN,
                    ..CandlestickStyle::default()
                }
            )
            .is_empty()
        );
    }

    #[test]
    fn crosshair_is_clipped_to_plot() {
        let plot = Rect::new(0.0, 0.0, 100.0, 80.0).unwrap();
        let commands = render_crosshair(Point { x: 25.0, y: 40.0 }, plot, Color::rgb(1, 2, 3));
        assert_eq!(commands.len(), 2);
        assert!(
            render_crosshair(Point { x: 101.0, y: 40.0 }, plot, Color::rgb(1, 2, 3)).is_empty()
        );
    }

    #[test]
    fn area_renderer_closes_fill_to_baseline_and_draws_outline() {
        let time = TimeScale::new(LogicalRange::new(0.0, 2.0).unwrap(), 200.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let commands = render_area(
            &[2.0, 5.0, 8.0],
            0.0,
            time,
            price,
            AreaStyle {
                baseline: 0.0,
                line_color: Color::rgb(1, 2, 3),
                top_color: Color {
                    r: 1,
                    g: 2,
                    b: 3,
                    a: 64,
                },
                bottom_color: Color {
                    r: 4,
                    g: 5,
                    b: 6,
                    a: 64,
                },
                line_width: 2.0,
            },
        );
        assert_eq!(commands.len(), 4);
        let DrawCommand::FillPolygon { points, color } = &commands[0] else {
            panic!("first command must fill an area segment");
        };
        assert_eq!(points.len(), 4);
        assert_eq!(color.a, 64);
        assert_eq!(
            commands
                .iter()
                .filter(|command| matches!(command, DrawCommand::Line { .. }))
                .count(),
            2
        );
    }

    #[test]
    fn area_renderer_splits_ascending_and_descending_baseline_crossings() {
        let time = TimeScale::new(LogicalRange::new(0.0, 3.0).unwrap(), 300.0).unwrap();
        let price = PriceScale::new(PriceRange::new(-5.0, 5.0).unwrap(), 100.0).unwrap();
        let top = Color::rgb(10, 20, 30);
        let bottom = Color::rgb(40, 50, 60);
        let commands = render_area(
            &[2.0, -2.0, 2.0, -2.0],
            0.0,
            time,
            price,
            AreaStyle {
                baseline: 0.0,
                line_color: Color::rgb(1, 2, 3),
                top_color: top,
                bottom_color: bottom,
                line_width: 1.0,
            },
        );
        let fills: Vec<_> = commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::FillPolygon { points, color } => Some((points, color)),
                _ => None,
            })
            .collect();
        assert_eq!(fills.len(), 6);
        assert_eq!(*fills[0].1, top);
        assert_eq!(*fills[1].1, bottom);
        assert_eq!(*fills[2].1, bottom);
        assert_eq!(*fills[3].1, top);
        assert_eq!(*fills[4].1, top);
        assert_eq!(*fills[5].1, bottom);
        for (points, _) in fills {
            assert_eq!(points.len(), 3);
            assert!(points.iter().any(|point| (point.y - 50.0).abs() < 1e-9));
        }
        assert_eq!(
            commands
                .iter()
                .filter(|command| matches!(command, DrawCommand::Line { .. }))
                .count(),
            3
        );
    }

    #[test]
    fn area_renderer_handles_baseline_samples_without_degenerate_fills() {
        let time = TimeScale::new(LogicalRange::new(0.0, 3.0).unwrap(), 300.0).unwrap();
        let price = PriceScale::new(PriceRange::new(-5.0, 5.0).unwrap(), 100.0).unwrap();
        let top = Color::rgb(10, 20, 30);
        let bottom = Color::rgb(40, 50, 60);
        let commands = render_area(
            &[0.0, 2.0, 0.0, -2.0],
            0.0,
            time,
            price,
            AreaStyle {
                baseline: 0.0,
                line_color: Color::rgb(1, 2, 3),
                top_color: top,
                bottom_color: bottom,
                line_width: 1.0,
            },
        );
        let fills: Vec<_> = commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::FillPolygon { points, color } => Some((points, color)),
                _ => None,
            })
            .collect();
        assert_eq!(fills.len(), 3);
        assert_eq!(*fills[0].1, top);
        assert_eq!(*fills[1].1, top);
        assert_eq!(*fills[2].1, bottom);
        assert!(fills.iter().all(|(points, _)| points.len() == 4));
    }

    #[test]
    fn area_renderer_does_not_bridge_non_finite_gaps() {
        let time = TimeScale::new(LogicalRange::new(0.0, 4.0).unwrap(), 400.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let commands = render_area(
            &[2.0, 3.0, f64::NAN, 7.0, 8.0],
            0.0,
            time,
            price,
            AreaStyle {
                baseline: 0.0,
                line_color: Color::rgb(1, 2, 3),
                top_color: Color::rgb(4, 5, 6),
                bottom_color: Color::rgb(7, 8, 9),
                line_width: 1.0,
            },
        );
        assert_eq!(
            commands
                .iter()
                .filter(|command| matches!(command, DrawCommand::FillPolygon { .. }))
                .count(),
            2
        );
        assert_eq!(
            commands
                .iter()
                .filter(|command| matches!(command, DrawCommand::Line { .. }))
                .count(),
            2
        );
    }

    #[test]
    fn area_renderer_rejects_invalid_baseline_and_width() {
        let time = TimeScale::new(LogicalRange::new(0.0, 2.0).unwrap(), 200.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let invalid_baseline = AreaStyle {
            baseline: f64::NAN,
            line_color: Color::rgb(0, 0, 0),
            top_color: Color::rgb(0, 0, 0),
            bottom_color: Color::rgb(0, 0, 0),
            line_width: 1.0,
        };
        let invalid_width = AreaStyle {
            baseline: 0.0,
            line_color: Color::rgb(0, 0, 0),
            top_color: Color::rgb(0, 0, 0),
            bottom_color: Color::rgb(0, 0, 0),
            line_width: 0.0,
        };
        assert!(render_area(&[1.0, 2.0], 0.0, time, price, invalid_baseline).is_empty());
        assert!(render_area(&[1.0, 2.0], 0.0, time, price, invalid_width).is_empty());
    }

    #[test]
    fn line_renderer_emits_segments_and_skips_non_finite_points() {
        let time = TimeScale::new(LogicalRange::new(0.0, 3.0).unwrap(), 300.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let commands = render_line(
            &[2.0, 4.0, f64::NAN, 8.0],
            0.0,
            time,
            price,
            Color::rgb(10, 20, 30),
            2.0,
        );
        assert_eq!(commands.len(), 1);
        assert!(matches!(commands[0], DrawCommand::Line { .. }));
    }

    #[test]
    fn styled_line_renderer_applies_width_and_dash_pattern() {
        let time = TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), 100.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let commands = render_line_styled(
            &[2.0, 8.0],
            0.0,
            time,
            price,
            Color::rgb(9, 8, 7),
            3.0,
            LineStyle::Dashed,
        );
        assert!(commands.len() > 1);
        assert!(commands.iter().all(|command| matches!(
            command, DrawCommand::Line { color, width: 3.0, .. } if *color == Color::rgb(9, 8, 7)
        )));
        let solid = render_line_styled(
            &[2.0, 8.0],
            0.0,
            time,
            price,
            Color::rgb(9, 8, 7),
            4.0,
            LineStyle::Solid,
        );
        assert_eq!(solid.len(), 1);
        assert!(matches!(solid[0], DrawCommand::Line { width: 4.0, .. }));
    }
}
