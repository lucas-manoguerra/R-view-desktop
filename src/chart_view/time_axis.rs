//! Time-axis label layout for the CPUI chart adapter.
//!
//! The chart engine owns calendar tick selection and semantic formatting.
//! This module owns pixel-space placement and collision policy, independent
//! from CPUI painting and chart state.

/// Resolves a time-label origin within the axis and avoids collisions.
///
/// Labels remain centered on their tick when possible and are shifted inward
/// at viewport edges. Candidates are evaluated in chronological order; a
/// later label is omitted when edge clamping would make it overlap the previous
/// accepted label. Returns None when dimensions are invalid, the label cannot
/// fit, or it collides with the preceding visible label.
///
/// # Parameters
/// - center_x: horizontal center of the semantic tick in axis-local pixels.
/// - label_width: measured width of the formatted label.
/// - axis_width: available horizontal space for time labels.
/// - previous_label_right: right edge of the last accepted label, if any.
///
/// # Returns
/// The axis-local left coordinate, or None when the label must be omitted.
///
/// # Example
/// ```
/// use r_view_desktop::chart_view::time_axis::time_label_x;
///
/// let first = time_label_x(40.0, 30.0, 200.0, None).unwrap();
/// assert_eq!(first, 25.0);
/// assert_eq!(time_label_x(60.0, 30.0, 200.0, Some(55.0)), None);
/// ```
///
/// # Good practices
/// Measure labels with the same font used to paint them. Keep calendar tick
/// selection and semantic text generation in the chart engine.
pub(super) fn time_label_x(
    center_x: f32,
    label_width: f32,
    axis_width: f32,
    previous_label_right: Option<f32>,
) -> Option<f32> {
    if !center_x.is_finite()
        || !label_width.is_finite()
        || label_width <= 0.0
        || !axis_width.is_finite()
        || axis_width <= 0.0
        || label_width > axis_width
    {
        return None;
    }

    let left = (center_x - label_width * 0.5).clamp(0.0, axis_width - label_width);
    if previous_label_right
        .is_some_and(|previous| !previous.is_finite() || left < previous + TIME_LABEL_GAP)
    {
        return None;
    }

    Some(left)
}

/// Selects non-overlapping labels, giving calendar boundaries precedence.
///
/// Candidate tuples contain semantic kind, tick center and measured label width.
/// The returned tuples contain original candidate indices and resolved left edges,
/// sorted from left to right for painting.
pub(super) fn select_time_labels(
    candidates: &[(rview_charts::TimeTickKind, f32, f32)],
    axis_width: f32,
) -> Vec<(usize, f32)> {
    let mut priority_order: Vec<_> = (0..candidates.len()).collect();
    priority_order.sort_by(|&left, &right| {
        let priority = |kind| match kind {
            rview_charts::TimeTickKind::CalendarBoundary => 0,
            rview_charts::TimeTickKind::SessionStart => 1,
            rview_charts::TimeTickKind::ViewportFallback => 2,
        };
        priority(candidates[left].0)
            .cmp(&priority(candidates[right].0))
            .then_with(|| candidates[left].1.total_cmp(&candidates[right].1))
    });

    let mut selected: Vec<(usize, f32, f32)> = Vec::new();
    for index in priority_order {
        let (_, center_x, label_width) = candidates[index];
        let Some(left) = time_label_x(center_x, label_width, axis_width, None) else {
            continue;
        };
        let right = left + label_width;
        let collides = selected.iter().any(|(_, selected_left, selected_right)| {
            left < *selected_right + TIME_LABEL_GAP && *selected_left < right + TIME_LABEL_GAP
        });
        if !collides {
            selected.push((index, left, right));
        }
    }

    selected.sort_by(|left, right| left.1.total_cmp(&right.1));
    selected
        .into_iter()
        .map(|(index, left, _)| (index, left))
        .collect()
}

/// Snaps a pointer's horizontal position to the center of its nearest logical bar.
///
/// The returned coordinate is absolute canvas x; plot_x is the plot's canvas origin.
/// Fractional pointer positions are resolved to the nearest logical index before
/// converting back to pixels, keeping the guide and time-axis tag on one bar center.
pub(super) fn crosshair_x(
    pointer_x: f64,
    plot_x: f64,
    time_scale: rview_charts::TimeScale,
) -> Option<f64> {
    if !pointer_x.is_finite() || !plot_x.is_finite() {
        return None;
    }
    let logical = time_scale
        .coordinate_to_logical(pointer_x - plot_x)?
        .round();
    time_scale
        .logical_to_coordinate(logical)
        .map(|local_x| plot_x + local_x)
}

/// Minimum horizontal spacing between adjacent time-axis labels, in pixels.
const TIME_LABEL_GAP: f32 = 8.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crosshair_snaps_to_the_nearest_logical_bar_center() {
        let scale = rview_charts::TimeScale::new(
            rview_charts::LogicalRange::new(-0.5, 9.5).unwrap(),
            100.0,
        )
        .unwrap();
        assert_eq!(crosshair_x(76.0, 20.0, scale), Some(75.0));
        assert_eq!(crosshair_x(66.0, 20.0, scale), Some(65.0));
        assert_eq!(crosshair_x(f64::NAN, 20.0, scale), None);
    }

    #[test]
    fn centers_labels_and_clamps_edge_labels_inside_axis_bounds() {
        assert_eq!(time_label_x(40.0, 30.0, 200.0, None), Some(25.0));
        assert_eq!(time_label_x(10.0, 30.0, 200.0, None), Some(0.0));
        assert_eq!(time_label_x(195.0, 30.0, 200.0, None), Some(170.0));
    }

    #[test]
    fn rejects_labels_that_collide_with_previous_label() {
        assert_eq!(time_label_x(60.0, 30.0, 200.0, Some(55.0)), None);
        assert_eq!(time_label_x(73.0, 30.0, 200.0, Some(50.0)), Some(58.0));
        assert_eq!(time_label_x(10.0, 30.0, 200.0, Some(-5.0)), None);

        // A tick near the right edge is clamped inward. If that shift causes
        // overlap, omit the later label rather than paint colliding text.
        assert_eq!(time_label_x(198.0, 40.0, 200.0, Some(155.0)), None);
        assert_eq!(time_label_x(198.0, 40.0, 200.0, Some(152.0)), Some(160.0));
    }

    #[test]
    fn calendar_labels_take_precedence_over_colliding_session_labels() {
        use rview_charts::TimeTickKind::{CalendarBoundary, SessionStart};

        // The session label is earlier in chronological order, but the
        // calendar boundary wins because both cannot fit without collision.
        let selected = select_time_labels(
            &[(SessionStart, 80.0, 50.0), (CalendarBoundary, 100.0, 50.0)],
            200.0,
        );

        assert_eq!(selected, vec![(1, 75.0)]);
    }

    #[test]
    fn session_labels_remain_visible_when_they_do_not_collide() {
        use rview_charts::TimeTickKind::{CalendarBoundary, SessionStart};

        let selected = select_time_labels(
            &[(SessionStart, 40.0, 30.0), (CalendarBoundary, 150.0, 30.0)],
            200.0,
        );

        assert_eq!(selected, vec![(0, 25.0), (1, 135.0)]);
    }

    #[test]
    fn rejects_invalid_or_unmeasurable_geometry() {
        assert_eq!(time_label_x(f32::NAN, 10.0, 100.0, None), None);
        assert_eq!(time_label_x(50.0, f32::INFINITY, 100.0, None), None);
        assert_eq!(time_label_x(50.0, 0.0, 100.0, None), None);
        assert_eq!(time_label_x(50.0, 101.0, 100.0, None), None);
        assert_eq!(time_label_x(50.0, 10.0, f32::NAN, None), None);
    }
}
