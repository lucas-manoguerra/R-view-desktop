//! Price-line and series-marker geometry generation.

use super::geometry::{Color, DrawCommand, Point, Rect};
use crate::{PriceScale, TimeScale};

/// Horizontal price-line dash pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PriceLinePattern {
    /// Continuous horizontal line.
    #[default]
    Solid,
    /// Repeating long and short strokes.
    Dashed,
    /// Repeating short strokes.
    Dotted,
}

/// Visual configuration for a horizontal price line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceLineStyle {
    /// Line color.
    pub color: Color,
    /// Stroke width in logical pixels.
    pub width: f64,
    /// Dash pattern.
    pub pattern: PriceLinePattern,
}

impl Default for PriceLineStyle {
    fn default() -> Self {
        Self {
            color: Color::rgb(255, 193, 7),
            width: 1.0,
            pattern: PriceLinePattern::Solid,
        }
    }
}

/// Generates a horizontal price line clipped to the plot rectangle.
///
/// Prices outside the visible vertical range are omitted.
#[must_use]
pub fn render_price_line(
    price: f64,
    plot: Rect,
    price_scale: PriceScale,
    style: PriceLineStyle,
) -> Vec<DrawCommand> {
    if !style.width.is_finite() || style.width <= 0.0 || !price.is_finite() {
        return Vec::new();
    }
    let Some(y) = price_scale.price_to_coordinate(price) else {
        return Vec::new();
    };
    if y < 0.0 || y > plot.height {
        return Vec::new();
    }
    let from = Point {
        x: plot.x,
        y: plot.y + y,
    };
    let to = Point {
        x: plot.right(),
        y: plot.y + y,
    };
    match style.pattern {
        PriceLinePattern::Solid => vec![DrawCommand::Line {
            from,
            to,
            color: style.color,
            width: style.width,
        }],
        pattern => {
            let (dash, gap) = if pattern == PriceLinePattern::Dashed {
                (8.0, 5.0)
            } else {
                (1.5, 3.0)
            };
            let mut commands = Vec::new();
            let mut x = plot.x;
            while x < plot.right() {
                let end = (x + dash).min(plot.right());
                commands.push(DrawCommand::Line {
                    from: Point { x, y: from.y },
                    to: Point { x: end, y: from.y },
                    color: style.color,
                    width: style.width,
                });
                x += dash + gap;
            }
            commands
        }
    }
}

/// Marker geometry supported by the backend-neutral renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerShape {
    /// Circular marker approximated by a twelve-sided polygon.
    Circle,
    /// Square marker.
    Square,
    /// Upward-pointing triangle.
    TriangleUp,
    /// Downward-pointing triangle.
    TriangleDown,
    /// Diamond marker.
    Diamond,
    /// Upward-pointing arrow marker.
    ArrowUp,
    /// Downward-pointing arrow marker.
    ArrowDown,
}

/// A marker anchored to a logical bar index and raw price.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeriesMarker {
    /// Logical index of the associated data point.
    pub logical_index: f64,
    /// Raw price used as the marker anchor.
    pub price: f64,
    /// Marker shape.
    pub shape: MarkerShape,
    /// Marker fill color.
    pub color: Color,
    /// Marker width and height in logical pixels.
    pub size: f64,
}

/// Generates visible marker polygons around their logical-index/price anchors.
#[must_use]
pub fn render_markers(
    markers: &[SeriesMarker],
    time_scale: TimeScale,
    price_scale: PriceScale,
) -> Vec<DrawCommand> {
    let mut commands = Vec::with_capacity(markers.len());
    let plot_height = price_scale
        .price_to_coordinate(price_scale.visible_range().min)
        .unwrap_or(0.0);
    for marker in markers {
        if !marker.size.is_finite() || marker.size <= 0.0 {
            continue;
        }
        let (Some(x), Some(y)) = (
            time_scale.logical_to_coordinate(marker.logical_index),
            price_scale.price_to_coordinate(marker.price),
        ) else {
            continue;
        };
        let half = marker.size / 2.0;
        if x < 0.0 || x > time_scale.width() || y < 0.0 || y > plot_height {
            continue;
        }
        let points = match marker.shape {
            MarkerShape::Circle => (0..12)
                .map(|step| {
                    let angle = f64::from(step) * std::f64::consts::TAU / 12.0;
                    Point {
                        x: x + half * angle.cos(),
                        y: y + half * angle.sin(),
                    }
                })
                .collect(),
            MarkerShape::Square => vec![
                Point {
                    x: x - half,
                    y: y - half,
                },
                Point {
                    x: x + half,
                    y: y - half,
                },
                Point {
                    x: x + half,
                    y: y + half,
                },
                Point {
                    x: x - half,
                    y: y + half,
                },
            ],
            MarkerShape::TriangleUp => vec![
                Point { x, y: y - half },
                Point {
                    x: x + half,
                    y: y + half,
                },
                Point {
                    x: x - half,
                    y: y + half,
                },
            ],
            MarkerShape::TriangleDown => vec![
                Point {
                    x: x - half,
                    y: y - half,
                },
                Point {
                    x: x + half,
                    y: y - half,
                },
                Point { x, y: y + half },
            ],
            MarkerShape::Diamond => vec![
                Point { x, y: y - half },
                Point { x: x + half, y },
                Point { x, y: y + half },
                Point { x: x - half, y },
            ],
            MarkerShape::ArrowUp => vec![
                Point { x, y: y - half },
                Point { x: x + half, y },
                Point {
                    x: x + half * 0.35,
                    y,
                },
                Point {
                    x: x + half * 0.35,
                    y: y + half,
                },
                Point {
                    x: x - half * 0.35,
                    y: y + half,
                },
                Point {
                    x: x - half * 0.35,
                    y,
                },
                Point { x: x - half, y },
            ],
            MarkerShape::ArrowDown => vec![
                Point { x: x - half, y },
                Point {
                    x: x - half * 0.35,
                    y,
                },
                Point {
                    x: x - half * 0.35,
                    y: y - half,
                },
                Point {
                    x: x + half * 0.35,
                    y: y - half,
                },
                Point {
                    x: x + half * 0.35,
                    y,
                },
                Point { x: x + half, y },
                Point { x, y: y + half },
            ],
        };
        commands.push(DrawCommand::FillPolygon {
            points,
            color: marker.color,
        });
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LogicalRange, PriceRange};

    fn scales() -> (TimeScale, PriceScale, Rect) {
        let time = TimeScale::new(LogicalRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 100.0).unwrap(), 200.0).unwrap();
        (time, price, Rect::new(0.0, 0.0, 100.0, 200.0).unwrap())
    }

    #[test]
    fn solid_price_line_spans_plot_at_transformed_price() {
        let (_, price, plot) = scales();
        let commands = render_price_line(25.0, plot, price, PriceLineStyle::default());
        assert_eq!(commands.len(), 1);
        assert!(matches!(
            commands[0],
            DrawCommand::Line {
                from: Point { x: 0.0, y: 150.0 },
                to: Point { x: 100.0, y: 150.0 },
                ..
            }
        ));
    }

    #[test]
    fn dashed_and_dotted_price_lines_are_segmented() {
        let (_, price, plot) = scales();
        let dashed = render_price_line(
            50.0,
            plot,
            price,
            PriceLineStyle {
                pattern: PriceLinePattern::Dashed,
                ..PriceLineStyle::default()
            },
        );
        let dotted = render_price_line(
            50.0,
            plot,
            price,
            PriceLineStyle {
                pattern: PriceLinePattern::Dotted,
                ..PriceLineStyle::default()
            },
        );
        assert!(dashed.len() > 1);
        assert!(dotted.len() > dashed.len());
    }

    #[test]
    fn price_line_omits_invalid_or_offscreen_values() {
        let (_, price, plot) = scales();
        assert!(render_price_line(f64::NAN, plot, price, PriceLineStyle::default()).is_empty());
        assert!(render_price_line(101.0, plot, price, PriceLineStyle::default()).is_empty());
        assert!(
            render_price_line(
                50.0,
                plot,
                price,
                PriceLineStyle {
                    width: 0.0,
                    ..PriceLineStyle::default()
                }
            )
            .is_empty()
        );
    }

    #[test]
    fn markers_map_to_polygons_and_skip_invalid_or_offscreen_points() {
        let (time, price, _) = scales();
        let markers = [
            SeriesMarker {
                logical_index: 5.0,
                price: 50.0,
                shape: MarkerShape::Diamond,
                color: Color::rgb(1, 2, 3),
                size: 8.0,
            },
            SeriesMarker {
                logical_index: 50.0,
                price: 50.0,
                shape: MarkerShape::Square,
                color: Color::rgb(1, 2, 3),
                size: 8.0,
            },
            SeriesMarker {
                logical_index: 4.0,
                price: 50.0,
                shape: MarkerShape::Square,
                color: Color::rgb(1, 2, 3),
                size: f64::NAN,
            },
            SeriesMarker {
                logical_index: 5.0,
                price: 101.0,
                shape: MarkerShape::TriangleUp,
                color: Color::rgb(1, 2, 3),
                size: 8.0,
            },
        ];
        let commands = render_markers(&markers, time, price);
        assert_eq!(commands.len(), 1);
        let DrawCommand::FillPolygon { points, .. } = &commands[0] else {
            panic!("polygon expected")
        };
        assert_eq!(points.len(), 4);
        assert_eq!(points[0], Point { x: 50.0, y: 96.0 });
    }

    #[test]
    fn circle_and_arrow_markers_have_expected_polygon_geometry() {
        let (time, price, _) = scales();
        let markers = [
            MarkerShape::Circle,
            MarkerShape::ArrowUp,
            MarkerShape::ArrowDown,
        ]
        .map(|shape| SeriesMarker {
            logical_index: 5.0,
            price: 50.0,
            shape,
            color: Color::rgb(1, 2, 3),
            size: 12.0,
        });

        let commands = render_markers(&markers, time, price);
        assert_eq!(commands.len(), 3);

        let polygon_points = commands
            .iter()
            .map(|command| match command {
                DrawCommand::FillPolygon { points, .. } => points,
                _ => panic!("marker must render as a filled polygon"),
            })
            .collect::<Vec<_>>();

        assert_eq!(polygon_points[0].len(), 12);
        assert_eq!(polygon_points[1].len(), 7);
        assert_eq!(polygon_points[2].len(), 7);

        for points in polygon_points {
            assert!(
                points
                    .iter()
                    .all(|point| point.x.is_finite() && point.y.is_finite())
            );
            assert!(points.iter().all(|point| (point.x - 50.0).abs() <= 6.0));
            assert!(points.iter().all(|point| (point.y - 100.0).abs() <= 6.0));
        }
    }
}
