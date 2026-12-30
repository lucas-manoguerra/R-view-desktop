//! Backend-specific painting for backend-neutral chart geometry.
//!
//! This module is the only chart-view layer that translates engine draw
//! commands into CPUI painter calls. It also clips translated geometry to the
//! pane plot rectangle so series cannot paint over axes or neighboring panes.

use cpui::Painter;
use rview_charts::{Point, PriceScale};

/// Paints a clipped-to-segment dashed guide in canvas coordinates.
pub(super) fn draw_dashed_line(
    painter: &mut Painter<'_>,
    from: Point,
    to: Point,
    color: cpui::Color,
    width: f32,
    dash_length: f64,
    gap_length: f64,
) {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let length = dx.hypot(dy);
    if !length.is_finite()
        || length <= 0.0
        || !dash_length.is_finite()
        || dash_length <= 0.0
        || !gap_length.is_finite()
        || gap_length < 0.0
    {
        return;
    }

    let mut start = 0.0;
    while start < length {
        let end = (start + dash_length).min(length);
        let point = |distance: f64| {
            let ratio = distance / length;
            (from.x + dx * ratio, from.y + dy * ratio)
        };
        let (start_x, start_y) = point(start);
        let (end_x, end_y) = point(end);
        painter.line(
            (start_x as f32, start_y as f32),
            (end_x as f32, end_y as f32),
            width,
            color,
        );
        start = end + gap_length;
    }
}

/// Converts an engine color into the CPUI color representation.
pub(super) fn chart_color(color: rview_charts::Color) -> cpui::Color {
    cpui::Color::hex(((color.r as u32) << 16) | ((color.g as u32) << 8) | color.b as u32)
        .alpha(color.a as f32 / 255.0)
}

/// Clips a line segment to an axis-aligned rectangle using the Liang-Barsky algorithm.
///
/// Returns the visible segment, or None when it lies entirely outside bounds.
pub(super) fn clip_chart_line(
    mut from: rview_charts::Point,
    mut to: rview_charts::Point,
    bounds: rview_charts::Rect,
) -> Option<(rview_charts::Point, rview_charts::Point)> {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let mut low: f64 = 0.0;
    let mut high: f64 = 1.0;
    for (p, q) in [
        (-dx, from.x - bounds.x),
        (dx, bounds.right() - from.x),
        (-dy, from.y - bounds.y),
        (dy, bounds.bottom() - from.y),
    ] {
        if p.abs() <= f64::EPSILON {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let ratio = q / p;
        if p < 0.0 {
            low = low.max(ratio);
        } else {
            high = high.min(ratio);
        }
        if low > high {
            return None;
        }
    }
    to = rview_charts::Point {
        x: from.x + high * dx,
        y: from.y + high * dy,
    };
    from = rview_charts::Point {
        x: from.x + low * dx,
        y: from.y + low * dy,
    };
    Some((from, to))
}

/// Intersects a rectangle with plot bounds, excluding zero-area results.
pub(super) fn clip_chart_rect(
    rect: rview_charts::Rect,
    bounds: rview_charts::Rect,
) -> Option<rview_charts::Rect> {
    let left = rect.x.max(bounds.x);
    let top = rect.y.max(bounds.y);
    let right = rect.right().min(bounds.right());
    let bottom = rect.bottom().min(bounds.bottom());
    (right > left && bottom > top)
        .then(|| rview_charts::Rect::new(left, top, right - left, bottom - top))
        .flatten()
}

/// Clips a polygon against all four edges of an axis-aligned plot rectangle.
pub(super) fn clip_chart_polygon(
    points: &[rview_charts::Point],
    bounds: rview_charts::Rect,
) -> Vec<rview_charts::Point> {
    let mut polygon = points.to_vec();
    for edge_index in 0..4 {
        if polygon.is_empty() {
            break;
        }
        let input = std::mem::take(&mut polygon);
        let mut previous = *input.last().unwrap();
        for current in input {
            let inside = |point: rview_charts::Point| match edge_index {
                0 => point.x >= bounds.x,
                1 => point.x <= bounds.right(),
                2 => point.y >= bounds.y,
                _ => point.y <= bounds.bottom(),
            };
            let prev_inside = inside(previous);
            let curr_inside = inside(current);
            if prev_inside != curr_inside {
                let (axis, edge) = match edge_index {
                    0 => (0, bounds.x),
                    1 => (0, bounds.right()),
                    2 => (1, bounds.y),
                    _ => (1, bounds.bottom()),
                };
                let delta = if axis == 0 {
                    current.x - previous.x
                } else {
                    current.y - previous.y
                };
                if delta.abs() > f64::EPSILON {
                    let start = if axis == 0 { previous.x } else { previous.y };
                    let t = (edge - start) / delta;
                    polygon.push(rview_charts::Point {
                        x: previous.x + t * (current.x - previous.x),
                        y: previous.y + t * (current.y - previous.y),
                    });
                }
            }
            if curr_inside {
                polygon.push(current);
            }
            previous = current;
        }
    }
    polygon
}

/// Aligns a centered bar rectangle to the absolute physical-pixel grid.
fn align_bar_rect(rect: rview_charts::Rect, pixel_ratio: f64) -> Option<rview_charts::Rect> {
    if !pixel_ratio.is_finite() || pixel_ratio <= 0.0 {
        return None;
    }
    let width_pixels = (rect.width * pixel_ratio).round().max(1.0);
    let center_pixels = (rect.x + rect.width * 0.5) * pixel_ratio;
    let center = center_pixels.round();
    let left = if width_pixels as u64 % 2 == 0 {
        center - width_pixels * 0.5
    } else {
        center - (width_pixels - 1.0) * 0.5
    };
    let top = (rect.y * pixel_ratio).round();
    let bottom = (rect.bottom() * pixel_ratio).round().max(top + 1.0);
    rview_charts::Rect::new(
        left / pixel_ratio,
        top / pixel_ratio,
        width_pixels / pixel_ratio,
        (bottom - top) / pixel_ratio,
    )
}

/// Translates and paints one engine draw command inside the supplied clip.
///
/// offset_x and offset_y move plot-local geometry into canvas coordinates.
/// Lines, rectangle edges and polygon fills are clipped after translation.
pub(super) fn draw_chart_command(
    painter: &mut Painter<'_>,
    command: rview_charts::DrawCommand,
    clip: rview_charts::Rect,
    offset_x: f64,
    offset_y: f64,
    pixel_ratio: f64,
) {
    use rview_charts::{DrawCommand, Point, Rect};
    match command {
        DrawCommand::Line {
            from,
            to,
            color,
            width,
        } => {
            let from = Point {
                x: from.x + offset_x,
                y: from.y + offset_y,
            };
            let to = Point {
                x: to.x + offset_x,
                y: to.y + offset_y,
            };
            let inset = width.max(0.0) * 0.5;
            let stroke_clip = Rect::new(
                clip.x + inset,
                clip.y + inset,
                (clip.width - inset * 2.0).max(0.0),
                (clip.height - inset * 2.0).max(0.0),
            )
            .unwrap_or(clip);
            if let Some((from, to)) = clip_chart_line(from, to, stroke_clip) {
                painter.line(
                    (from.x as f32, from.y as f32),
                    (to.x as f32, to.y as f32),
                    width as f32,
                    chart_color(color),
                );
            }
        }
        DrawCommand::FillRect { rect, color } => {
            let translated = Rect {
                x: rect.x + offset_x,
                y: rect.y + offset_y,
                ..rect
            };
            let Some(rect) = align_bar_rect(translated, pixel_ratio)
                .and_then(|aligned| clip_chart_rect(aligned, clip))
            else {
                return;
            };
            painter.rect(
                cpui::Rect::new(
                    rect.x as f32,
                    rect.y as f32,
                    rect.width as f32,
                    rect.height as f32,
                ),
                chart_color(color),
            );
        }
        DrawCommand::StrokeRect { rect, color, width } => {
            let rect = Rect {
                x: rect.x + offset_x,
                y: rect.y + offset_y,
                ..rect
            };
            let Some(rect) = align_bar_rect(rect, pixel_ratio) else {
                return;
            };
            for (from, to) in [
                (
                    Point {
                        x: rect.x,
                        y: rect.y,
                    },
                    Point {
                        x: rect.right(),
                        y: rect.y,
                    },
                ),
                (
                    Point {
                        x: rect.right(),
                        y: rect.y,
                    },
                    Point {
                        x: rect.right(),
                        y: rect.bottom(),
                    },
                ),
                (
                    Point {
                        x: rect.right(),
                        y: rect.bottom(),
                    },
                    Point {
                        x: rect.x,
                        y: rect.bottom(),
                    },
                ),
                (
                    Point {
                        x: rect.x,
                        y: rect.bottom(),
                    },
                    Point {
                        x: rect.x,
                        y: rect.y,
                    },
                ),
            ] {
                if let Some((a, b)) = clip_chart_line(from, to, clip) {
                    painter.line(
                        (a.x as f32, a.y as f32),
                        (b.x as f32, b.y as f32),
                        width as f32,
                        chart_color(color),
                    );
                }
            }
        }
        DrawCommand::FillPolygon { points, color } => {
            let translated: Vec<_> = points
                .into_iter()
                .map(|point| Point {
                    x: point.x + offset_x,
                    y: point.y + offset_y,
                })
                .collect();
            let points = clip_chart_polygon(&translated, clip);
            if points.len() >= 3 {
                let mut path = cpui::Path::new();
                path.move_to(points[0].x as f32, points[0].y as f32);
                for point in &points[1..] {
                    path.line_to(point.x as f32, point.y as f32);
                }
                path.close();
                painter.fill_path(&path, cpui::FillRule::NonZero, chart_color(color));
            }
        }
    }
}

use super::overlays::price_line_pattern;

/// Converts an engine-owned baseline descriptor into plot-local draw commands.
///
/// The engine supplies the semantic reference value and series style. This
/// function applies the supplied price-scale transform but does not decide
/// visibility, scale ownership or drawing order.
pub(super) fn baseline_commands(
    baselines: &[rview_charts::BaseLineDescriptor],
    pane_id: rview_charts::PaneId,
    series_id: rview_charts::SeriesId,
    plot: rview_charts::Rect,
    scale: PriceScale,
) -> Vec<rview_charts::DrawCommand> {
    let Some(line) = baselines
        .iter()
        .find(|line| line.pane_id == pane_id && line.series_id == series_id)
    else {
        return Vec::new();
    };
    rview_charts::render_price_line(
        line.value,
        plot,
        scale,
        rview_charts::PriceLineStyle {
            color: line.color,
            width: line.width,
            pattern: price_line_pattern(line.style),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_and_rect_clipping_stay_inside_plot_bounds() {
        let bounds = rview_charts::Rect::new(10.0, 20.0, 100.0, 80.0).unwrap();
        let (from, to) = clip_chart_line(
            rview_charts::Point { x: -20.0, y: 60.0 },
            rview_charts::Point { x: 140.0, y: 60.0 },
            bounds,
        )
        .unwrap();
        assert_eq!(from.x, bounds.x);
        assert_eq!(to.x, bounds.right());
        assert_eq!(from.y, 60.0);
        assert_eq!(to.y, 60.0);

        let clipped = clip_chart_rect(
            rview_charts::Rect::new(0.0, 10.0, 30.0, 30.0).unwrap(),
            bounds,
        )
        .unwrap();
        assert_eq!(
            clipped,
            rview_charts::Rect::new(10.0, 20.0, 20.0, 20.0).unwrap()
        );
    }

    #[test]
    fn bar_rectangles_snap_to_absolute_bitmap_pixels_and_keep_their_gap() {
        let ratio = 1.5;
        let first = align_bar_rect(
            rview_charts::Rect::new(0.0, 10.0, 4.0 / ratio, 5.0).unwrap(),
            ratio,
        )
        .unwrap();
        let second = align_bar_rect(
            rview_charts::Rect::new(2.5, 10.0, 4.0 / ratio, 5.0).unwrap(),
            ratio,
        )
        .unwrap();
        assert!((first.x * ratio - (first.x * ratio).round()).abs() < 1e-9);
        assert!((first.width * ratio - 4.0).abs() < 1e-9);
        assert!(first.right() <= second.x);
        assert!((second.x * ratio - (second.x * ratio).round()).abs() < 1e-9);
    }

    #[test]
    fn polygon_clipping_keeps_vertices_inside_plot_bounds() {
        let bounds = rview_charts::Rect::new(10.0, 20.0, 100.0, 80.0).unwrap();
        let polygon = clip_chart_polygon(
            &[
                rview_charts::Point { x: 0.0, y: 0.0 },
                rview_charts::Point { x: 80.0, y: 0.0 },
                rview_charts::Point { x: 80.0, y: 60.0 },
                rview_charts::Point { x: 0.0, y: 60.0 },
            ],
            bounds,
        );
        assert!(polygon.len() >= 4);
        assert!(polygon.iter().all(|point| bounds.contains(*point)));
    }
}
