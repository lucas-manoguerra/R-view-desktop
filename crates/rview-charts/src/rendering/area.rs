//! Area-series geometry generation.

use super::geometry::{Color, DrawCommand, Point};
use crate::{PriceScale, TimeScale};

/// Visual configuration for an area series.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AreaStyle {
    /// Value at which the filled area closes.
    pub baseline: f64,
    /// Outline color.
    pub line_color: Color,
    /// Fill color for values above the baseline, including alpha.
    pub top_color: Color,
    /// Fill color for values below the baseline, including alpha.
    pub bottom_color: Color,
    /// Outline width in logical pixels.
    pub line_width: f64,
}

#[derive(Debug, Clone, Copy)]
struct AreaPoint {
    point: Point,
    value: f64,
}

impl AreaPoint {
    fn baseline_point(self, baseline_y: f64) -> Point {
        Point {
            x: self.point.x,
            y: baseline_y,
        }
    }

    fn fill_color(self, baseline: f64, style: AreaStyle) -> Color {
        if self.value >= baseline {
            style.top_color
        } else {
            style.bottom_color
        }
    }
}

/// Generates a filled area and its outline for scalar values.
///
/// Every adjacent pair is filled independently against the baseline. A pair
/// crossing the baseline is split at the exact linearly interpolated crossing,
/// so top and bottom colors never bleed across the baseline. Non-finite or
/// off-screen samples split the series into independent runs.
pub fn render_area(
    values: &[f64],
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: AreaStyle,
) -> Vec<DrawCommand> {
    render_area_at_indices(
        values,
        None,
        first_logical_index,
        time_scale,
        price_scale,
        style,
    )
}

pub(super) fn render_area_at_indices(
    values: &[f64],
    logical_indices: Option<&[usize]>,
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: AreaStyle,
) -> Vec<DrawCommand> {
    if logical_indices.is_some_and(|indices| indices.len() != values.len())
        || !first_logical_index.is_finite()
        || !style.baseline.is_finite()
        || !style.line_width.is_finite()
        || style.line_width <= 0.0
    {
        return Vec::new();
    }
    let Some(baseline_y) = price_scale.price_to_coordinate(style.baseline) else {
        return Vec::new();
    };

    let mut commands = Vec::new();
    let mut run = Vec::<AreaPoint>::new();
    let flush = |run: &mut Vec<AreaPoint>, commands: &mut Vec<DrawCommand>| {
        for pair in run.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let a_above = a.value >= style.baseline;
            let b_above = b.value >= style.baseline;

            let crosses_baseline = (a.value < style.baseline && b.value > style.baseline)
                || (a.value > style.baseline && b.value < style.baseline);
            if crosses_baseline {
                // Normalize first so interpolation remains finite even when
                // subtracting opposite, very large finite values would overflow.
                let magnitude = a.value.abs().max(b.value.abs()).max(style.baseline.abs());
                let a_normalized = a.value / magnitude;
                let b_normalized = b.value / magnitude;
                let baseline_normalized = style.baseline / magnitude;
                let t = (baseline_normalized - a_normalized) / (b_normalized - a_normalized);
                if t.is_finite() && (0.0..=1.0).contains(&t) {
                    let crossing = Point {
                        x: a.point.x + (b.point.x - a.point.x) * t,
                        y: baseline_y,
                    };
                    commands.push(DrawCommand::FillPolygon {
                        points: vec![a.point, crossing, a.baseline_point(baseline_y)],
                        color: if a_above {
                            style.top_color
                        } else {
                            style.bottom_color
                        },
                    });
                    commands.push(DrawCommand::FillPolygon {
                        points: vec![crossing, b.point, b.baseline_point(baseline_y)],
                        color: if b_above {
                            style.top_color
                        } else {
                            style.bottom_color
                        },
                    });
                }
            } else if a.value != style.baseline || b.value != style.baseline {
                let color = if a.value != style.baseline {
                    a.fill_color(style.baseline, style)
                } else {
                    b.fill_color(style.baseline, style)
                };
                commands.push(DrawCommand::FillPolygon {
                    points: vec![
                        a.point,
                        b.point,
                        b.baseline_point(baseline_y),
                        a.baseline_point(baseline_y),
                    ],
                    color,
                });
            }

            commands.push(DrawCommand::Line {
                from: a.point,
                to: b.point,
                color: style.line_color,
                width: style.line_width,
            });
        }
        run.clear();
    };

    for (index, value) in values.iter().copied().enumerate() {
        if !value.is_finite() {
            flush(&mut run, &mut commands);
            continue;
        }
        let logical = logical_indices
            .and_then(|indices| indices.get(index))
            .map_or(first_logical_index + index as f64, |value| *value as f64);
        let point = time_scale
            .logical_to_coordinate(logical)
            .zip(price_scale.price_to_coordinate(value));
        if let Some((x, y)) = point.filter(|(x, y)| x.is_finite() && y.is_finite()) {
            if x >= -time_scale.bar_spacing() && x <= time_scale.width() + time_scale.bar_spacing()
            {
                run.push(AreaPoint {
                    point: Point { x, y },
                    value,
                });
            } else {
                flush(&mut run, &mut commands);
            }
        } else {
            flush(&mut run, &mut commands);
        }
    }
    flush(&mut run, &mut commands);
    commands
}
