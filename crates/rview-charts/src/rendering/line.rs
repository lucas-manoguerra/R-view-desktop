//! Scalar line-series geometry generation.

use super::geometry::{Color, DrawCommand, Point};
use crate::{LineStyle, PriceScale, TimeScale};

pub(super) struct LinePositions<'a> {
    pub logical_indices: Option<&'a [usize]>,
    pub first_logical_index: f64,
}

/// Generates connected line segments for scalar values.
///
/// # Parameters
/// - values: Scalar values in ascending time order.
/// - first_logical_index: Logical index assigned to the first value.
/// - time_scale: Horizontal logical-index transform.
/// - price_scale: Vertical value transform.
/// - color: Line color.
/// - width: Stroke width in logical pixels.
///
/// # Returns
/// One line command per adjacent visible pair. Invalid width returns no commands.
pub fn render_line(
    values: &[f64],
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    color: Color,
    width: f64,
) -> Vec<DrawCommand> {
    render_line_styled(
        values,
        first_logical_index,
        time_scale,
        price_scale,
        color,
        width,
        LineStyle::Solid,
    )
}

/// Generates connected scalar line segments with a configurable stroke pattern.
#[must_use]
pub fn render_line_styled(
    values: &[f64],
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    color: Color,
    width: f64,
    style: LineStyle,
) -> Vec<DrawCommand> {
    render_line_styled_at_indices(
        values,
        LinePositions {
            logical_indices: None,
            first_logical_index,
        },
        time_scale,
        price_scale,
        color,
        width,
        style,
    )
}

pub(super) fn render_line_styled_at_indices(
    values: &[f64],
    positions: LinePositions<'_>,
    time_scale: TimeScale,
    price_scale: PriceScale,
    color: Color,
    width: f64,
    style: LineStyle,
) -> Vec<DrawCommand> {
    if positions
        .logical_indices
        .is_some_and(|indices| indices.len() != values.len())
        || !positions.first_logical_index.is_finite()
        || !width.is_finite()
        || width <= 0.0
    {
        return Vec::new();
    }
    let mut commands = Vec::with_capacity(values.len().saturating_sub(1));
    for index in 1..values.len() {
        let (previous, current) = (values[index - 1], values[index]);
        if !previous.is_finite() || !current.is_finite() {
            continue;
        }
        let logical1 = positions
            .logical_indices
            .and_then(|indices| indices.get(index - 1))
            .map_or(
                positions.first_logical_index + (index - 1) as f64,
                |value| *value as f64,
            );
        let logical2 = positions
            .logical_indices
            .and_then(|indices| indices.get(index))
            .map_or(positions.first_logical_index + index as f64, |value| {
                *value as f64
            });
        let x1 = time_scale.logical_to_coordinate(logical1);
        let x2 = time_scale.logical_to_coordinate(logical2);
        let y1 = price_scale.price_to_coordinate(previous);
        let y2 = price_scale.price_to_coordinate(current);
        if let (Some(x1), Some(x2), Some(y1), Some(y2)) = (x1, x2, y1, y2) {
            if x1 < -time_scale.bar_spacing() || x2 > time_scale.width() + time_scale.bar_spacing()
            {
                continue;
            }
            let from = Point { x: x1, y: y1 };
            let to = Point { x: x2, y: y2 };
            match style {
                LineStyle::Solid => commands.push(DrawCommand::Line {
                    from,
                    to,
                    color,
                    width,
                }),
                LineStyle::Dashed | LineStyle::Dotted => {
                    let dx = x2 - x1;
                    let dy = y2 - y1;
                    let length = dx.hypot(dy);
                    let (dash, gap) = if style == LineStyle::Dashed {
                        (8.0, 5.0)
                    } else {
                        (1.5, 3.0)
                    };
                    let mut offset = 0.0;
                    while offset < length {
                        let end = (offset + dash).min(length);
                        let point = |distance: f64| Point {
                            x: x1 + dx * distance / length,
                            y: y1 + dy * distance / length,
                        };
                        commands.push(DrawCommand::Line {
                            from: point(offset),
                            to: point(end),
                            color,
                            width,
                        });
                        offset += dash + gap;
                    }
                }
            }
        }
    }
    commands
}
