//! Pure input-gesture math shared by the CPUI chart adapter.
//!
//! This module deliberately knows nothing about CPUI events or chart state.
//! It converts normalized wheel and pixel deltas into scale-independent values;
//! the adapter remains responsible for deciding which pane or scale receives them.

use rview_charts::{ChartPaneLayout, Point};

/// Returns the visible pane whose plot bounds contain the pointer.
///
/// Pane order is preserved, so shared boundary coordinates resolve to the
/// first pane, matching the adapter's previous ordered hit-testing behavior.
/// This helper resolves geometry only; callers retain ownership of scale and
/// gesture selection.
///
/// # Parameters
/// - `panes`: visible pane layouts in chart order.
/// - `pointer`: pointer coordinate in chart-local logical pixels.
///
/// # Returns
/// The first pane containing the pointer, or `None` when it is outside every pane.
///
/// # Examples
/// ```
/// use r_view_desktop::chart_view::interactions::pane_at_position;
/// use rview_charts::{Chart, ChartOptions, Point, Rect};
///
/// let chart = Chart::new(ChartOptions::default());
/// let panes = chart.pane_layouts(Rect::new(0.0, 0.0, 200.0, 100.0).unwrap(), 0.0).unwrap();
/// assert!(pane_at_position(&panes, Point { x: 20.0, y: 20.0 }).is_some());
/// assert!(pane_at_position(&panes, Point { x: 250.0, y: 20.0 }).is_none());
/// ```
pub(crate) fn pane_at_position(
    panes: &[ChartPaneLayout],
    pointer: Point,
) -> Option<&ChartPaneLayout> {
    if !pointer.x.is_finite() || !pointer.y.is_finite() {
        return None;
    }
    panes.iter().find(|pane| pane.bounds.contains(pointer))
}

/// Converts a vertical wheel delta into an exponential zoom multiplier.
///
/// Positive deltas zoom in and negative deltas zoom out. The exponential
/// mapping keeps reciprocal wheel movements approximately symmetric.
///
/// # Parameters
/// - `delta`: normalized vertical wheel delta supplied by the host.
///
/// # Returns
/// A finite positive multiplier, or `None` for zero or non-finite input.
///
/// # Examples
/// ```
/// use r_view_desktop::chart_view::interactions::wheel_zoom_factor;
///
/// assert!(wheel_zoom_factor(120.0).unwrap() > 1.0);
/// assert!(wheel_zoom_factor(-120.0).unwrap() < 1.0);
/// assert_eq!(wheel_zoom_factor(0.0), None);
/// ```
pub(crate) fn wheel_zoom_factor(delta: f32) -> Option<f64> {
    if !delta.is_finite() || delta.abs() <= f32::EPSILON {
        return None;
    }

    let factor = (f64::from(delta) * 0.002).exp();
    (factor.is_finite() && factor > 0.0).then_some(factor)
}

/// Converts a horizontal pixel movement into a logical-range displacement.
///
/// The sign is preserved so callers can express drag and scroll conventions
/// without embedding coordinate normalization in event-handling code.
///
/// # Parameters
/// - `pixel_delta`: horizontal movement in logical pixels.
/// - `plot_width`: width of the drawable plot, excluding axis gutters.
/// - `range_length`: number of logical bars currently visible.
///
/// # Returns
/// A finite logical displacement, or `None` when the geometry or input is invalid.
///
/// # Examples
/// ```
/// use r_view_desktop::chart_view::interactions::logical_pan_delta;
///
/// assert_eq!(logical_pan_delta(10.0, 100.0, 20.0), Some(2.0));
/// assert_eq!(logical_pan_delta(-10.0, 100.0, 20.0), Some(-2.0));
/// assert_eq!(logical_pan_delta(10.0, 0.0, 20.0), None);
/// ```
pub(crate) fn logical_pan_delta(
    pixel_delta: f64,
    plot_width: f64,
    range_length: f64,
) -> Option<f64> {
    if !pixel_delta.is_finite()
        || !plot_width.is_finite()
        || !range_length.is_finite()
        || plot_width <= 0.0
        || range_length <= 0.0
    {
        return None;
    }

    let displacement = pixel_delta / plot_width * range_length;
    displacement.is_finite().then_some(displacement)
}

/// Resolves the normalized price-scale zoom anchor from pane-local geometry.
///
/// The returned fraction is measured from the bottom because price ranges
/// increase upward while screen coordinates increase downward. The pointer is
/// clamped to the pane bounds, but invalid or zero-height geometry is rejected.
///
/// # Parameters
/// - `pointer_y`: pointer's absolute vertical coordinate.
/// - `pane_top`: absolute top coordinate of the target pane.
/// - `pane_height`: drawable height of the target pane.
///
/// # Returns
/// An anchor fraction in the inclusive range [0, 1], or `None` for invalid geometry.
///
/// # Examples
/// ```
/// use r_view_desktop::chart_view::interactions::price_zoom_anchor;
///
/// assert_eq!(price_zoom_anchor(125.0, 100.0, 100.0), Some(0.75));
/// assert_eq!(price_zoom_anchor(50.0, 100.0, 100.0), Some(1.0));
/// ```
pub(crate) fn price_zoom_anchor(pointer_y: f64, pane_top: f64, pane_height: f64) -> Option<f64> {
    if !pointer_y.is_finite()
        || !pane_top.is_finite()
        || !pane_height.is_finite()
        || pane_height <= 0.0
    {
        return None;
    }

    Some(1.0 - ((pointer_y - pane_top) / pane_height).clamp(0.0, 1.0))
}

/// Converts an absolute pointer Y coordinate into pane-local coordinates.
///
/// The pane's vertical bounds are treated as inclusive at both ends, matching
/// pointer hit-testing at its edges. This helper performs no hit-test in X.
///
/// # Parameters
/// - `pointer_y`: absolute pointer coordinate.
/// - `pane_top`: absolute pane top.
/// - `pane_height`: drawable pane height.
///
/// # Returns
/// A coordinate in [0, pane_height], or `None` for invalid geometry or a
/// pointer outside the pane.
///
/// # Examples
/// ```
/// use r_view_desktop::chart_view::interactions::pane_local_y;
///
/// assert_eq!(pane_local_y(125.0, 100.0, 80.0), Some(25.0));
/// assert_eq!(pane_local_y(90.0, 100.0, 80.0), None);
/// ```
pub(crate) fn pane_local_y(pointer_y: f64, pane_top: f64, pane_height: f64) -> Option<f64> {
    if !pointer_y.is_finite()
        || !pane_top.is_finite()
        || !pane_height.is_finite()
        || pane_height <= 0.0
    {
        return None;
    }

    let local_y = pointer_y - pane_top;
    (local_y.is_finite() && (0.0..=pane_height).contains(&local_y)).then_some(local_y)
}

/// Converts vertical pointer movement into a price-range displacement.
///
/// A positive screen-space movement produces a positive range shift. Callers
/// remain responsible for deciding whether the gesture targets this scale and
/// for applying the returned displacement to its current range.
///
/// # Parameters
/// - `pixel_delta`: vertical pointer movement in logical pixels.
/// - `pane_height`: drawable height of the target pane.
/// - `range_span`: current price range span.
///
/// # Returns
/// A finite price displacement, or `None` for invalid geometry or overflow.
///
/// # Examples
/// ```
/// use r_view_desktop::chart_view::interactions::logical_price_pan_delta;
///
/// assert_eq!(logical_price_pan_delta(10.0, 100.0, 50.0), Some(5.0));
/// assert_eq!(logical_price_pan_delta(-10.0, 100.0, 50.0), Some(-5.0));
/// ```
pub(crate) fn logical_price_pan_delta(
    pixel_delta: f64,
    pane_height: f64,
    range_span: f64,
) -> Option<f64> {
    if !pixel_delta.is_finite()
        || !pane_height.is_finite()
        || !range_span.is_finite()
        || pane_height <= 0.0
        || range_span <= 0.0
    {
        return None;
    }

    let displacement = pixel_delta / pane_height * range_span;
    displacement.is_finite().then_some(displacement)
}

/// Applies wheel zoom and vertical pointer movement to one price range.
///
/// The caller decides whether the pointer targets this scale and whether a
/// drag is active. Zoom is applied before panning, matching the adapter's
/// interaction order. A range is returned only when at least one operation
/// changes it.
///
/// # Parameters
/// - `range`: current visible price range.
/// - `wheel_delta`: host wheel delta; zero or invalid values are ignored.
/// - `pointer_y`: absolute pointer Y coordinate used as the zoom anchor.
/// - `pan_delta_y`: vertical pointer movement; pass `None` when not dragging.
/// - `pane_top`: absolute top coordinate of the target pane.
/// - `pane_height`: drawable height of the target pane.
///
/// # Returns
/// The transformed range, or `None` when no valid operation changed it.
///
/// # Examples
/// ```
/// use r_view_desktop::chart_view::interactions::transform_price_range;
/// use rview_charts::PriceRange;
///
/// let range = PriceRange::new(10.0, 20.0).unwrap();
/// let zoomed = transform_price_range(range, 120.0, Some(50.0), None, 0.0, 100.0);
/// assert!(zoomed.is_some_and(|next| next.span() < range.span()));
/// ```
pub(crate) fn transform_price_range(
    range: rview_charts::PriceRange,
    wheel_delta: f32,
    pointer_y: Option<f64>,
    pan_delta_y: Option<f64>,
    pane_top: f64,
    pane_height: f64,
) -> Option<rview_charts::PriceRange> {
    let mut transformed = range;
    let mut changed = false;

    if let (Some(pointer_y), Some(factor)) = (pointer_y, wheel_zoom_factor(wheel_delta))
        && let Some(anchor) = price_zoom_anchor(pointer_y, pane_top, pane_height)
        && let Some(zoomed) = transformed.zoomed(factor, anchor)
    {
        transformed = zoomed;
        changed = true;
    }

    if let Some(pixel_delta) = pan_delta_y
        && let Some(delta) = logical_price_pan_delta(pixel_delta, pane_height, transformed.span())
        && let Some(shifted) = transformed.shifted(delta)
    {
        transformed = shifted;
        changed = true;
    }

    changed.then_some(transformed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_range_gesture_applies_zoom_and_pan_to_the_same_scale() {
        let range = rview_charts::PriceRange::new(10.0, 20.0).unwrap();
        let zoomed = transform_price_range(range, 120.0, Some(50.0), None, 0.0, 100.0)
            .expect("wheel input should zoom the range");
        assert!(zoomed.span() > range.span());

        let panned = transform_price_range(range, 0.0, None, Some(10.0), 0.0, 100.0)
            .expect("pointer movement should pan the range");
        assert_ne!(panned, range);

        let combined = transform_price_range(range, 120.0, Some(50.0), Some(10.0), 0.0, 100.0)
            .expect("both inputs should be applied");
        assert_ne!(combined, zoomed);
        assert_ne!(combined, panned);
    }

    #[test]
    fn price_range_gesture_ignores_missing_or_invalid_inputs() {
        let range = rview_charts::PriceRange::new(10.0, 20.0).unwrap();
        assert_eq!(
            transform_price_range(range, 0.0, None, None, 0.0, 100.0),
            None
        );
        assert_eq!(
            transform_price_range(range, 120.0, Some(50.0), None, 0.0, 0.0),
            None
        );
        assert_eq!(
            transform_price_range(range, f32::NAN, None, Some(10.0), 0.0, 0.0),
            None
        );
    }

    #[test]
    fn pane_hit_testing_resolves_inside_outside_and_invalid_points() {
        let chart = rview_charts::Chart::new(rview_charts::ChartOptions::default());
        let plot = rview_charts::Rect::new(10.0, 20.0, 200.0, 100.0).unwrap();
        let panes = chart.pane_layouts(plot, 0.0).unwrap();

        assert_eq!(
            pane_at_position(&panes, Point { x: 20.0, y: 30.0 }).map(|pane| pane.pane_id),
            Some(panes[0].pane_id)
        );
        assert!(pane_at_position(&panes, Point { x: 9.0, y: 30.0 }).is_none());
        assert!(
            pane_at_position(
                &panes,
                Point {
                    x: f64::NAN,
                    y: 30.0
                }
            )
            .is_none()
        );
    }

    #[test]
    fn wheel_zoom_is_exponential_and_rejects_invalid_deltas() {
        let inward = wheel_zoom_factor(120.0).unwrap();
        let outward = wheel_zoom_factor(-120.0).unwrap();

        assert!(inward > 1.0);
        assert!(outward < 1.0);
        assert!((inward * outward - 1.0).abs() < 1e-12);
        assert_eq!(wheel_zoom_factor(0.0), None);
        assert_eq!(wheel_zoom_factor(f32::NAN), None);
        assert_eq!(wheel_zoom_factor(f32::INFINITY), None);
    }

    #[test]
    fn logical_pan_normalizes_pixels_and_preserves_direction() {
        assert_eq!(logical_pan_delta(10.0, 100.0, 20.0), Some(2.0));
        assert_eq!(logical_pan_delta(-10.0, 100.0, 20.0), Some(-2.0));
    }

    #[test]
    fn logical_pan_rejects_invalid_geometry_and_overflow() {
        assert_eq!(logical_pan_delta(10.0, 0.0, 20.0), None);
        assert_eq!(logical_pan_delta(10.0, f64::NAN, 20.0), None);
        assert_eq!(logical_pan_delta(10.0, 100.0, -1.0), None);
        assert_eq!(logical_pan_delta(f64::MAX, f64::MIN_POSITIVE, 2.0), None);
    }

    #[test]
    fn price_zoom_anchor_uses_pane_local_coordinates() {
        assert_eq!(price_zoom_anchor(125.0, 100.0, 100.0), Some(0.75));
        assert_eq!(price_zoom_anchor(100.0, 100.0, 100.0), Some(1.0));
        assert_eq!(price_zoom_anchor(200.0, 100.0, 100.0), Some(0.0));
        assert_eq!(price_zoom_anchor(50.0, 100.0, 100.0), Some(1.0));
    }

    #[test]
    fn price_zoom_anchor_rejects_invalid_geometry() {
        assert_eq!(price_zoom_anchor(1.0, 0.0, 0.0), None);
        assert_eq!(price_zoom_anchor(f64::NAN, 0.0, 10.0), None);
        assert_eq!(price_zoom_anchor(1.0, f64::INFINITY, 10.0), None);
    }

    #[test]
    fn logical_price_pan_normalizes_pixels_and_preserves_direction() {
        assert_eq!(logical_price_pan_delta(10.0, 100.0, 50.0), Some(5.0));
        assert_eq!(logical_price_pan_delta(-10.0, 100.0, 50.0), Some(-5.0));
    }

    #[test]
    fn pane_local_y_normalizes_coordinates_and_includes_edges() {
        assert_eq!(pane_local_y(125.0, 100.0, 80.0), Some(25.0));
        assert_eq!(pane_local_y(100.0, 100.0, 80.0), Some(0.0));
        assert_eq!(pane_local_y(180.0, 100.0, 80.0), Some(80.0));
        assert_eq!(pane_local_y(99.0, 100.0, 80.0), None);
        assert_eq!(pane_local_y(181.0, 100.0, 80.0), None);
    }

    #[test]
    fn pane_local_y_rejects_invalid_geometry_and_overflow() {
        assert_eq!(pane_local_y(1.0, 0.0, 0.0), None);
        assert_eq!(pane_local_y(f64::NAN, 0.0, 10.0), None);
        assert_eq!(pane_local_y(1.0, f64::INFINITY, 10.0), None);
        assert_eq!(pane_local_y(f64::MAX, -f64::MAX, 10.0), None);
    }

    #[test]
    fn logical_price_pan_rejects_invalid_geometry_and_overflow() {
        assert_eq!(logical_price_pan_delta(10.0, 0.0, 50.0), None);
        assert_eq!(logical_price_pan_delta(10.0, 100.0, -1.0), None);
        assert_eq!(
            logical_price_pan_delta(f64::MAX, f64::MIN_POSITIVE, 2.0),
            None
        );
    }
}
