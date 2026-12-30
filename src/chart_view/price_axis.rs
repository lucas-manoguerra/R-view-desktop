//! Price-axis layout helpers shared by chart painting and pointer handling.
//!
//! The chart engine owns scale semantics and price transforms. This module
//! calculates the desktop adapter's axis slots, label width and hit regions;
//! it does not mutate chart state or paint CPUI widgets.

use rview_charts::{ChartLayout, PriceFormat, PriceScale, PriceScalePosition};

/// Counts the maximum number of visible left and right axes in any pane.
///
/// The plot area must reserve the same gutter widths for every pane so their
/// horizontal plot bounds remain aligned.
pub(super) fn visible_axis_counts(chart: &rview_charts::Chart) -> (usize, usize) {
    let mut max_left = 0_usize;
    let mut max_right = 0_usize;
    for pane_id in chart.pane_ids() {
        if !chart
            .pane(pane_id)
            .is_some_and(|pane| pane.options().visible)
        {
            continue;
        }
        let mut left = 0_usize;
        let mut right = 0_usize;
        for scale_id in chart.price_scale_ids_in_pane(pane_id) {
            match chart.price_scale_position(pane_id, &scale_id) {
                Some(PriceScalePosition::Left) => left += 1,
                Some(PriceScalePosition::Right) => right += 1,
                Some(PriceScalePosition::None) | None => {}
            }
        }
        max_left = max_left.max(left);
        max_right = max_right.max(right);
    }
    (max_left, max_right)
}

/// Resolves a bounded common axis slot width from the widest measured label.
pub(super) fn axis_width_for_label(widest_label: f32) -> f64 {
    if !widest_label.is_finite() {
        return 48.0;
    }
    (f64::from(widest_label.max(0.0)) + 12.0).clamp(48.0, 160.0)
}

/// Converts a pane-relative pointer coordinate into its formatted price label.
pub(super) fn crosshair_price_label(
    scale: &PriceScale,
    pane_relative_y: f64,
    format: PriceFormat,
) -> Option<String> {
    scale
        .coordinate_to_price(pane_relative_y)
        .map(|value| scale.format_price(value, format, 2))
}

/// Chooses a bounded target number of price ticks from the pane's pixel height.
pub(super) fn axis_tick_target(height: f64) -> usize {
    if !height.is_finite() || height <= 0.0 {
        return 2;
    }
    ((height / 24.0).floor() as usize).clamp(2, 10)
}

/// Returns the horizontal origin of a named scale's axis slot in a chart layout.
pub(super) fn price_axis_slot_x(
    chart: &rview_charts::Chart,
    pane_id: rview_charts::PaneId,
    target_scale_id: &str,
    layout: &ChartLayout,
    axis_width: f64,
) -> Option<f64> {
    let mut left_slot = 0_usize;
    let mut right_slot = 0_usize;
    for scale_id in chart.price_scale_ids_in_pane(pane_id) {
        let position = chart.price_scale_position(pane_id, &scale_id)?;
        let x = match position {
            PriceScalePosition::Left => {
                let x = layout.left_price_axis.x + left_slot as f64 * axis_width;
                left_slot += 1;
                x
            }
            PriceScalePosition::Right => {
                let x = layout.price_axis.x + right_slot as f64 * axis_width;
                right_slot += 1;
                x
            }
            PriceScalePosition::None => continue,
        };
        if scale_id == target_scale_id {
            return Some(x);
        }
    }
    None
}

/// Tests whether a horizontal coordinate belongs to one axis slot.
///
/// Slots use a half-open interval so a pointer exactly on a shared boundary
/// cannot activate two adjacent scales. Invalid coordinates and widths are
/// rejected rather than treated as hits.
pub(super) fn axis_slot_contains_x(x: f64, slot_x: f64, slot_width: f64) -> bool {
    let slot_right = slot_x + slot_width;
    x.is_finite()
        && slot_x.is_finite()
        && slot_width.is_finite()
        && slot_width > 0.0
        && slot_right.is_finite()
        && x >= slot_x
        && x < slot_right
}

/// Tests whether a canvas pointer lies inside a visible price-axis gutter.
pub(super) fn is_price_axis_hit(
    position: (f32, f32),
    canvas_width: f32,
    left_axis_count: usize,
    right_axis_count: usize,
    axis_width: f64,
) -> bool {
    let (x, y) = position;
    if !x.is_finite() || !y.is_finite() || !canvas_width.is_finite() || canvas_width <= 0.0 {
        return false;
    }
    let left_width = left_axis_count as f64 * axis_width;
    let right_width = right_axis_count as f64 * axis_width;
    (left_axis_count > 0 && f64::from(x) >= 0.0 && f64::from(x) <= left_width)
        || (right_axis_count > 0
            && f64::from(x) >= f64::from(canvas_width) - right_width
            && f64::from(x) <= f64::from(canvas_width))
}
