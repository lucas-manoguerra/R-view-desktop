//! Histogram column geometry generation.

use super::geometry::{Color, DrawCommand, Rect};
use crate::{PriceScale, TimeScale};

/// Visual configuration for histogram columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistogramStyle {
    /// Value from which each column grows.
    pub baseline: f64,
    /// Color for values at or above the baseline.
    pub positive: Color,
    /// Color for values below the baseline.
    pub negative: Color,
    /// Desired column width in logical pixels.
    pub column_width: f64,
}

impl Default for HistogramStyle {
    fn default() -> Self {
        Self {
            baseline: 0.0,
            positive: Color::rgb(38, 166, 154),
            negative: Color::rgb(239, 83, 80),
            column_width: 24.0,
        }
    }
}

/// Generates vertical histogram columns from values to a configurable baseline.
/// Non-finite values and columns outside the horizontal viewport are skipped.
pub fn render_histogram(
    values: &[f64],
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: HistogramStyle,
) -> Vec<DrawCommand> {
    render_histogram_with_colors(
        values,
        &[],
        first_logical_index,
        time_scale,
        price_scale,
        style,
    )
}

/// Generates histogram columns with optional index-aligned per-point colors.
/// Missing color entries use the series-level positive/negative colors.
pub fn render_histogram_with_colors(
    values: &[f64],
    colors: &[Option<Color>],
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: HistogramStyle,
) -> Vec<DrawCommand> {
    render_histogram_with_colors_and_pixel_ratio(
        values,
        colors,
        first_logical_index,
        time_scale,
        price_scale,
        style,
        1.0,
    )
}

pub(super) struct HistogramPositions<'a> {
    pub first_logical_index: f64,
    pub logical_indices: Option<&'a [usize]>,
}

pub(super) fn render_histogram_with_colors_and_pixel_ratio(
    values: &[f64],
    colors: &[Option<Color>],
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: HistogramStyle,
    pixel_ratio: f64,
) -> Vec<DrawCommand> {
    render_histogram_with_colors_and_pixel_ratio_at_indices(
        values,
        colors,
        HistogramPositions {
            first_logical_index,
            logical_indices: None,
        },
        time_scale,
        price_scale,
        style,
        pixel_ratio,
    )
}

pub(super) fn render_histogram_with_colors_and_pixel_ratio_at_indices(
    values: &[f64],
    colors: &[Option<Color>],
    positions: HistogramPositions<'_>,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: HistogramStyle,
    pixel_ratio: f64,
) -> Vec<DrawCommand> {
    if positions
        .logical_indices
        .is_some_and(|indices| indices.len() != values.len())
    {
        return Vec::new();
    }
    if !positions.first_logical_index.is_finite()
        || !style.baseline.is_finite()
        || !style.column_width.is_finite()
        || style.column_width <= 0.0
        || !pixel_ratio.is_finite()
        || pixel_ratio <= 0.0
    {
        return Vec::new();
    }
    let Some(base_y) = price_scale.price_to_coordinate(style.baseline) else {
        return Vec::new();
    };
    let bar_spacing = time_scale.bar_spacing();
    // Histogram gaps and widths are calculated in physical bitmap pixels.
    let slot_width = (bar_spacing * pixel_ratio).round();
    let gap = if (bar_spacing * pixel_ratio).ceil() <= 1.0 {
        0.0
    } else {
        pixel_ratio.floor().max(1.0)
    };
    let native_width = (slot_width - gap).max(1.0);
    let width_pixels = (style.column_width * pixel_ratio)
        .floor()
        .min(native_width)
        .max(1.0) as u64;
    let width = width_pixels as f64 / pixel_ratio;
    let half_width = if width_pixels % 2 == 0 {
        width / 2.0
    } else {
        (width - 1.0 / pixel_ratio) / 2.0
    };
    let mut commands = Vec::with_capacity(values.len());
    for (index, value) in values.iter().copied().enumerate() {
        if !value.is_finite() {
            continue;
        }
        let logical_index = positions
            .logical_indices
            .and_then(|indices| indices.get(index))
            .map_or(positions.first_logical_index + index as f64, |value| {
                *value as f64
            });
        let Some(x) = time_scale.logical_to_coordinate(logical_index) else {
            continue;
        };
        if x < -width || x > time_scale.width() + width {
            continue;
        }
        let Some(y) = price_scale.price_to_coordinate(value) else {
            continue;
        };
        let top = y.min(base_y);
        let height = (base_y - y).abs().max(1.0);
        // Snap the center to the logical pixel grid and reproduce the
        // renderer's even/odd column alignment around that center.
        let center = x.round();
        let left = center - half_width;
        if let Some(rect) = Rect::new(left, top, width, height) {
            commands.push(DrawCommand::FillRect {
                rect,
                color: colors
                    .get(index)
                    .copied()
                    .flatten()
                    .unwrap_or(if value >= style.baseline {
                        style.positive
                    } else {
                        style.negative
                    }),
            });
        }
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LogicalRange, PriceRange};

    #[test]
    fn custom_baseline_colors_and_width_are_applied_and_width_is_capped() {
        let time = TimeScale::new(LogicalRange::new(0.0, 2.0).unwrap(), 200.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 20.0).unwrap(), 100.0).unwrap();
        let positive = Color::rgb(1, 2, 3);
        let negative = Color::rgb(4, 5, 6);
        let commands = render_histogram(
            &[15.0, 5.0],
            0.0,
            time,
            price,
            HistogramStyle {
                baseline: 10.0,
                positive,
                negative,
                column_width: 500.0,
            },
        );
        assert_eq!(commands.len(), 2);
        let DrawCommand::FillRect {
            rect: first,
            color: first_color,
        } = commands[0]
        else {
            panic!("expected histogram column");
        };
        let DrawCommand::FillRect {
            rect: second,
            color: second_color,
        } = commands[1]
        else {
            panic!("expected histogram column");
        };
        assert_eq!(first_color, positive);
        assert_eq!(second_color, negative);
        assert!((first.width - (time.bar_spacing().round() - 1.0)).abs() < 1e-9);
        assert!((second.width - (time.bar_spacing().round() - 1.0)).abs() < 1e-9);
        assert!(first.height > 0.0 && second.height > 0.0);
    }

    #[test]
    fn native_width_tracks_rounded_bar_spacing_and_keeps_a_one_pixel_gap() {
        for (spacing, expected_width) in [(6.0, 5.0), (6.5, 6.0), (24.0, 23.0), (1.0, 1.0)] {
            let time = TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), spacing).unwrap();
            let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
            let commands = render_histogram(&[5.0], 0.0, time, price, HistogramStyle::default());
            let DrawCommand::FillRect { rect, .. } = commands[0] else {
                panic!("expected histogram column");
            };
            assert_eq!(rect.width, expected_width, "bar spacing {spacing}");
        }
    }

    #[test]
    fn histogram_widths_and_gaps_scale_with_physical_pixel_ratio() {
        for (spacing, ratio) in [
            (2.5, 1.0),
            (3.0, 1.25),
            (6.5, 1.5),
            (12.0, 2.0),
            (24.0, 3.0),
        ] {
            let time = TimeScale::new(crate::LogicalRange::new(-0.5, 1.5).unwrap(), spacing * 2.0)
                .unwrap();
            let price = PriceScale::new(crate::PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
            let commands = render_histogram_with_colors_and_pixel_ratio(
                &[2.0, 3.0],
                &[],
                0.0,
                time,
                price,
                HistogramStyle::default(),
                ratio,
            );
            let columns: Vec<_> = commands
                .iter()
                .filter_map(|command| match command {
                    DrawCommand::FillRect { rect, .. } => Some(*rect),
                    _ => None,
                })
                .collect();
            assert_eq!(columns.len(), 2);
            for column in &columns {
                let bitmap_width = column.width * ratio;
                assert!((bitmap_width - bitmap_width.round()).abs() < 1e-9);
                assert!(bitmap_width <= (spacing * ratio).round() + f64::EPSILON);
            }
        }
    }

    #[test]
    fn adjacent_histogram_columns_do_not_overlap_at_fractional_bar_spacing() {
        for spacing in [2.1, 2.5, 2.9, 6.0] {
            let time = TimeScale::new(crate::LogicalRange::new(-0.5, 3.5).unwrap(), spacing * 4.0)
                .unwrap();
            let price = PriceScale::new(crate::PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
            let commands = render_histogram(
                &[2.0, 3.0, 4.0, 5.0],
                0.0,
                time,
                price,
                HistogramStyle::default(),
            );
            let columns: Vec<_> = commands
                .iter()
                .filter_map(|command| match command {
                    DrawCommand::FillRect { rect, .. } => Some(*rect),
                    _ => None,
                })
                .collect();
            assert_eq!(columns.len(), 4);
            assert!(
                columns
                    .windows(2)
                    .all(|pair| pair[0].right() <= pair[1].x + f64::EPSILON)
            );
        }
    }

    #[test]
    fn rejects_non_positive_or_non_finite_column_width() {
        let time = TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), 100.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        for column_width in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let commands = render_histogram(
                &[5.0],
                0.0,
                time,
                price,
                HistogramStyle {
                    column_width,
                    ..HistogramStyle::default()
                },
            );
            assert!(commands.is_empty());
        }
    }

    #[test]
    fn per_point_colors_override_directional_series_colors() {
        let time = TimeScale::new(LogicalRange::new(0.0, 2.0).unwrap(), 200.0).unwrap();
        let price = PriceScale::new(PriceRange::new(-10.0, 10.0).unwrap(), 100.0).unwrap();
        let override_color = Color::rgb(100, 110, 120);
        let style = HistogramStyle {
            baseline: 0.0,
            positive: Color::rgb(1, 2, 3),
            negative: Color::rgb(4, 5, 6),
            ..HistogramStyle::default()
        };
        let commands = render_histogram_with_colors(
            &[5.0, -5.0],
            &[Some(override_color), None],
            0.0,
            time,
            price,
            style,
        );
        assert!(
            matches!(commands[0], DrawCommand::FillRect { color, .. } if color == override_color)
        );
        assert!(
            matches!(commands[1], DrawCommand::FillRect { color, .. } if color == style.negative)
        );
    }

    #[test]
    fn emits_columns_on_both_sides_of_baseline_and_skips_nan() {
        let time = TimeScale::new(LogicalRange::new(0.0, 3.0).unwrap(), 300.0).unwrap();
        let price = PriceScale::new(PriceRange::new(-10.0, 10.0).unwrap(), 100.0).unwrap();
        let style = HistogramStyle {
            baseline: 0.0,
            ..HistogramStyle::default()
        };
        let commands = render_histogram(&[5.0, -5.0, f64::NAN], 0.0, time, price, style);
        assert_eq!(commands.len(), 2);
        assert!(
            matches!(commands[0], DrawCommand::FillRect { color, .. } if color == style.positive)
        );
        assert!(
            matches!(commands[1], DrawCommand::FillRect { color, .. } if color == style.negative)
        );
    }
}
