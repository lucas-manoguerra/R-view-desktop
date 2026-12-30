//! Chart plot and axis layout calculation.

use super::geometry::Rect;

/// Fixed logical-pixel reservations around the plot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutOptions {
    /// Width reserved for the left price axis.
    pub left_price_axis_width: f64,
    /// Width reserved for the right price axis.
    pub right_price_axis_width: f64,
    /// Height reserved for the bottom time axis.
    pub time_axis_height: f64,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            left_price_axis_width: 0.0,
            right_price_axis_width: 64.0,
            time_axis_height: 28.0,
        }
    }
}

/// Calculated plot and axis rectangles for one chart viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartLayout {
    /// Full chart bounds.
    pub bounds: Rect,
    /// Main data plotting area.
    pub plot: Rect,
    /// Left-side price axis area.
    pub left_price_axis: Rect,
    /// Right-side price axis area.
    pub price_axis: Rect,
    /// Bottom time axis area.
    pub time_axis: Rect,
}

impl ChartLayout {
    /// Calculates non-overlapping plot and axis rectangles.
    ///
    /// # Parameters
    /// - width, height: Full viewport dimensions in logical pixels.
    /// - options: Axis reservation sizes; each must be finite and non-negative.
    ///
    /// # Process
    /// Reserves the configured right and bottom axis regions and assigns the
    /// remaining area to the plot. Rejects dimensions too small for the axes.
    ///
    /// # Returns
    /// Some layout when all dimensions are valid, otherwise None.
    ///
    /// # Example
    ///     use rview_charts::{ChartLayout, LayoutOptions};
    ///     let layout = ChartLayout::new(800.0, 500.0, LayoutOptions::default()).unwrap();
    ///     assert_eq!(layout.plot.width, 736.0);
    pub fn new(width: f64, height: f64, options: LayoutOptions) -> Option<Self> {
        if !width.is_finite()
            || !height.is_finite()
            || !options.left_price_axis_width.is_finite()
            || !options.right_price_axis_width.is_finite()
            || !options.time_axis_height.is_finite()
            || width <= options.left_price_axis_width + options.right_price_axis_width
            || height <= options.time_axis_height
            || options.left_price_axis_width < 0.0
            || options.right_price_axis_width < 0.0
            || options.time_axis_height < 0.0
        {
            return None;
        }
        let bounds = Rect::new(0.0, 0.0, width, height)?;
        let plot = Rect::new(
            options.left_price_axis_width,
            0.0,
            width - options.left_price_axis_width - options.right_price_axis_width,
            height - options.time_axis_height,
        )?;
        let left_price_axis = Rect::new(0.0, 0.0, options.left_price_axis_width, plot.height)?;
        let price_axis = Rect::new(
            plot.right(),
            0.0,
            options.right_price_axis_width,
            plot.height,
        )?;
        let time_axis = Rect::new(plot.x, plot.bottom(), plot.width, options.time_axis_height)?;
        Some(Self {
            bounds,
            plot,
            left_price_axis,
            price_axis,
            time_axis,
        })
    }
}
/// Relative layout input for one pane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneLayoutSpec {
    /// Relative height weight.
    pub stretch_factor: f64,
    /// Whether this pane participates in layout.
    pub visible: bool,
}

/// Divides a plot vertically among visible panes using weighted heights.
///
/// The returned vector preserves input order; hidden panes map to None.
/// Separators are reserved between visible panes only.
pub fn layout_panes(
    plot: Rect,
    panes: &[PaneLayoutSpec],
    separator_height: f64,
) -> Option<Vec<Option<Rect>>> {
    if !separator_height.is_finite()
        || separator_height < 0.0
        || panes
            .iter()
            .any(|pane| !pane.stretch_factor.is_finite() || pane.stretch_factor <= 0.0)
    {
        return None;
    }
    let visible_count = panes.iter().filter(|pane| pane.visible).count();
    if visible_count == 0 {
        return Some(vec![None; panes.len()]);
    }
    let separators = separator_height * visible_count.saturating_sub(1) as f64;
    let available = plot.height - separators;
    if !available.is_finite() || available <= 0.0 {
        return None;
    }
    let total_weight: f64 = panes
        .iter()
        .filter(|pane| pane.visible)
        .map(|pane| pane.stretch_factor)
        .sum();
    if !total_weight.is_finite() || total_weight <= 0.0 {
        return None;
    }
    let mut y = plot.y;
    let mut result = Vec::with_capacity(panes.len());
    let mut visible_index = 0;
    for pane in panes {
        if !pane.visible {
            result.push(None);
            continue;
        }
        let height = available * pane.stretch_factor / total_weight;
        result.push(Some(Rect::new(plot.x, y, plot.width, height)?));
        y += height;
        visible_index += 1;
        if visible_index < visible_count {
            y += separator_height;
        }
    }
    Some(result)
}

#[cfg(test)]
mod pane_layout_tests {
    use super::*;
    #[test]
    fn reserves_independent_left_and_right_price_axes() {
        let layout = ChartLayout::new(
            800.0,
            500.0,
            LayoutOptions {
                left_price_axis_width: 48.0,
                right_price_axis_width: 72.0,
                ..LayoutOptions::default()
            },
        )
        .unwrap();
        assert_eq!(
            layout.left_price_axis,
            Rect::new(0.0, 0.0, 48.0, 472.0).unwrap()
        );
        assert_eq!(layout.plot, Rect::new(48.0, 0.0, 680.0, 472.0).unwrap());
        assert_eq!(
            layout.price_axis,
            Rect::new(728.0, 0.0, 72.0, 472.0).unwrap()
        );
        assert_eq!(layout.time_axis.x, layout.plot.x);
        assert_eq!(layout.time_axis.width, layout.plot.width);
    }

    #[test]
    fn rejects_axis_widths_that_leave_no_plot() {
        let options = LayoutOptions {
            left_price_axis_width: 50.0,
            right_price_axis_width: 50.0,
            ..LayoutOptions::default()
        };
        assert!(ChartLayout::new(100.0, 300.0, options).is_none());
    }

    #[test]
    fn lays_out_visible_panes_by_stretch_factor_and_keeps_order() {
        let plot = Rect::new(0.0, 10.0, 400.0, 310.0).unwrap();
        let panes = [
            PaneLayoutSpec {
                stretch_factor: 1.0,
                visible: true,
            },
            PaneLayoutSpec {
                stretch_factor: 3.0,
                visible: true,
            },
        ];
        let layout = layout_panes(plot, &panes, 10.0).unwrap();
        assert_eq!(layout[0], Some(Rect::new(0.0, 10.0, 400.0, 75.0).unwrap()));
        assert_eq!(layout[1], Some(Rect::new(0.0, 95.0, 400.0, 225.0).unwrap()));
    }
    #[test]
    fn hidden_panes_do_not_consume_height() {
        let plot = Rect::new(0.0, 0.0, 100.0, 100.0).unwrap();
        let panes = [
            PaneLayoutSpec {
                stretch_factor: 1.0,
                visible: true,
            },
            PaneLayoutSpec {
                stretch_factor: 9.0,
                visible: false,
            },
        ];
        let layout = layout_panes(plot, &panes, 4.0).unwrap();
        assert_eq!(layout[0], Some(plot));
        assert_eq!(layout[1], None);
    }
    #[test]
    fn rejects_invalid_pane_layout_inputs() {
        let plot = Rect::new(0.0, 0.0, 100.0, 10.0).unwrap();
        let panes = [PaneLayoutSpec {
            stretch_factor: 1.0,
            visible: true,
        }; 2];
        assert!(layout_panes(plot, &panes, 10.0).is_none());
        assert!(layout_panes(plot, &panes, f64::NAN).is_none());
    }
}
