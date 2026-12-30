//! Presentation helpers for chart overlays.
//!
//! Overlay descriptors and interaction state remain owned by the chart engine
//! and ChartViewState. This module contains only reusable visual style and
//! label-placement policy; CPUI painting stays in the adapter.

use rview_charts::{Color, LineStyle, PriceLinePattern, PriceLineStyle};

/// Maps a semantic line style to the renderer's price-line pattern.
pub(super) fn price_line_pattern(style: LineStyle) -> PriceLinePattern {
    match style {
        LineStyle::Solid => PriceLinePattern::Solid,
        LineStyle::Dashed => PriceLinePattern::Dashed,
        LineStyle::Dotted => PriceLinePattern::Dotted,
    }
}

/// Resolves the visual style of a price line, including selection highlighting.
///
/// Highlighting uses the chart-view accent color and increases stroke width
/// without mutating the engine-owned line options.
pub(super) fn resolved_price_line_style(
    style: LineStyle,
    color: Color,
    width: f64,
    highlighted: bool,
) -> PriceLineStyle {
    PriceLineStyle {
        color: if highlighted {
            Color::rgb(255, 190, 70)
        } else {
            color
        },
        width: width + if highlighted { 1.25 } else { 0.0 },
        pattern: price_line_pattern(style),
    }
}

/// Resolves a non-overlapping vertical origin for a price label.
///
/// The preferred origin is centered on `absolute_y`. If occupied, candidates
/// are tested above and below it in increments of the label height plus gap.
/// All returned rectangles remain fully inside the pane. `placed` contains
/// previously accepted label origins for the same visual region.
pub(super) fn place_price_label_y(
    absolute_y: f64,
    pane_top: f64,
    pane_bottom: f64,
    label_height: f64,
    gap: f64,
    placed: &[f64],
) -> Option<f64> {
    if !absolute_y.is_finite()
        || !pane_top.is_finite()
        || !pane_bottom.is_finite()
        || !label_height.is_finite()
        || !gap.is_finite()
        || pane_bottom <= pane_top
        || label_height <= 0.0
        || gap < 0.0
        || pane_bottom - pane_top < label_height
    {
        return None;
    }

    let max_y = pane_bottom - label_height;
    let preferred = (absolute_y - label_height * 0.5).clamp(pane_top, max_y);
    let mut candidates = vec![pane_top, max_y, preferred];

    // Every free interval begins at a pane edge or immediately after an
    // occupied label. Its nearest feasible point is therefore one of these
    // boundaries, not necessarily a fixed-height offset from preferred.
    for previous in placed.iter().copied().filter(|y| y.is_finite()) {
        candidates.push(previous - label_height - gap);
        candidates.push(previous + label_height + gap);
    }

    candidates
        .into_iter()
        .filter(|candidate| {
            *candidate >= pane_top
                && *candidate <= max_y
                && placed.iter().filter(|y| y.is_finite()).all(|previous| {
                    *candidate + label_height + gap <= *previous
                        || *previous + label_height + gap <= *candidate
                })
        })
        .min_by(|left, right| {
            (left - preferred)
                .abs()
                .total_cmp(&(right - preferred).abs())
                // Prefer the upper position when both are equally close.
                .then_with(|| left.total_cmp(right))
        })
}

/// Places a 12 px axis tick label fully inside its pane.
pub(super) fn price_tick_label_y(absolute_y: f64, pane_top: f64, pane_bottom: f64) -> Option<f64> {
    const LABEL_HEIGHT: f64 = 12.0;
    if !absolute_y.is_finite()
        || !pane_top.is_finite()
        || !pane_bottom.is_finite()
        || pane_bottom <= pane_top
        || pane_bottom - pane_top < LABEL_HEIGHT
    {
        return None;
    }
    Some((absolute_y - LABEL_HEIGHT * 0.5).clamp(pane_top, pane_bottom - LABEL_HEIGHT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_style_and_highlight_are_resolved_without_mutating_options() {
        let color = Color::rgb(10, 20, 30);
        let normal = resolved_price_line_style(LineStyle::Dashed, color, 2.0, false);
        assert_eq!(normal.color, color);
        assert_eq!(normal.width, 2.0);
        assert_eq!(normal.pattern, PriceLinePattern::Dashed);

        let highlighted = resolved_price_line_style(LineStyle::Dotted, color, 2.0, true);
        assert_eq!(highlighted.color, Color::rgb(255, 190, 70));
        assert_eq!(highlighted.width, 3.25);
        assert_eq!(highlighted.pattern, PriceLinePattern::Dotted);
    }

    #[test]
    fn price_label_placement_stays_inside_pane_and_resolves_collisions() {
        let first = place_price_label_y(50.0, 20.0, 100.0, 16.0, 1.0, &[]).unwrap();
        assert_eq!(first, 42.0);

        let second = place_price_label_y(50.0, 20.0, 100.0, 16.0, 1.0, &[first]).unwrap();
        assert_eq!(second, 25.0);
        assert!(second + 17.0 <= first || first + 17.0 <= second);

        // A free interval can be closer than the next fixed-height offset.
        // The resolver must choose its actual nearest boundary.
        assert_eq!(
            place_price_label_y(50.0, 0.0, 100.0, 10.0, 2.0, &[40.0, 65.0]),
            Some(52.0)
        );

        assert_eq!(
            place_price_label_y(10.0, 20.0, 100.0, 16.0, 1.0, &[]),
            Some(20.0)
        );
        assert_eq!(place_price_label_y(50.0, 20.0, 30.0, 16.0, 1.0, &[]), None);
        assert_eq!(
            place_price_label_y(f64::NAN, 20.0, 100.0, 16.0, 1.0, &[]),
            None
        );
    }

    #[test]
    fn price_tick_labels_stay_inside_pane_edges_and_reject_short_panes() {
        assert_eq!(price_tick_label_y(10.0, 20.0, 100.0), Some(20.0));
        assert_eq!(price_tick_label_y(95.0, 20.0, 100.0), Some(88.0));
        assert_eq!(price_tick_label_y(50.0, 20.0, 31.0), None);
        assert_eq!(price_tick_label_y(f64::INFINITY, 20.0, 100.0), None);
    }
}
