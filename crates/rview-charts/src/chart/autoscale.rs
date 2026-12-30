//! Visible-data range calculation for chart price scales.

use super::*;

impl Chart {
    /// values. A small margin is added to avoid pinning extrema to plot edges.
    #[must_use]
    pub fn autoscale_price_range(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
    ) -> Option<PriceRange> {
        let pane = self.panes.get(&pane_id)?;
        if price_scale_id.trim().is_empty() {
            return None;
        }

        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut found = false;

        for series_id in &pane.series_ids {
            let Some(series) = self.series.get(series_id) else {
                continue;
            };
            if !series.options.visible || series.options.price_scale_id != price_scale_id {
                continue;
            }
            if series
                .data
                .iter()
                .any(|point| !matches!(point, SeriesData::Whitespace(_)))
            {
                let baseline = match series.kind {
                    SeriesKind::Area => Some(series.options.area.base_value),
                    SeriesKind::Histogram => Some(series.options.histogram.base_value),
                    _ => None,
                };
                if let Some(baseline) = baseline {
                    min = min.min(baseline);
                    max = max.max(baseline);
                    found = true;
                }
            }
            for point in &series.data {
                if matches!(point, SeriesData::Whitespace(_)) {
                    continue;
                }
                let (low, high) = match point {
                    SeriesData::Candlestick(value) => (value.low, value.high),
                    SeriesData::Bar(value) => (value.low, value.high),
                    SeriesData::Line(value) | SeriesData::Area(value) => (value.value, value.value),
                    SeriesData::Histogram(value) => (value.value, value.value),
                    SeriesData::Whitespace(_) => continue,
                };
                min = min.min(low);
                max = max.max(high);
                found = true;
            }
        }

        if !found || !min.is_finite() || !max.is_finite() {
            return None;
        }

        let margins = self
            .price_scale_options(pane_id, price_scale_id)
            .map_or_else(AutoScaleMargins::default, |options| {
                options.auto_scale_margins
            });
        autoscaled_range(min, max, margins)
    }

    /// Calculates a price range using only points intersecting a logical viewport.
    ///
    /// Logical indices are resolved against the chart-wide sorted union of
    /// time points, so sparse series and series with different timestamps stay
    /// aligned to the same horizontal scale. Fractional viewport bounds include
    /// intersecting edge points; viewports outside available history return None.
    #[must_use]
    pub fn autoscale_price_range_in_range(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
        visible_range: LogicalRange,
    ) -> Option<PriceRange> {
        if !visible_range.from.is_finite()
            || !visible_range.to.is_finite()
            || visible_range.to <= visible_range.from
            || price_scale_id.trim().is_empty()
        {
            return None;
        }
        let pane = self.panes.get(&pane_id)?;
        if self.time_points.is_empty()
            || visible_range.to < 0.0
            || visible_range.from > (self.time_points.len() - 1) as f64
        {
            return None;
        }
        let first = visible_range.from.floor().max(0.0) as usize;
        let last = (visible_range.to.ceil().max(0.0) as usize).min(self.time_points.len() - 1);
        let visible_times = &self.time_points[first..=last];

        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut found = false;
        for series_id in &pane.series_ids {
            let Some(series) = self.series.get(series_id) else {
                continue;
            };
            if !series.options.visible || series.options.price_scale_id != price_scale_id {
                continue;
            }
            let has_visible_baseline_point =
                matches!(series.kind, SeriesKind::Area | SeriesKind::Histogram)
                    && series.data.iter().any(|point| {
                        !matches!(point, SeriesData::Whitespace(_))
                            && visible_times.binary_search(point.time()).is_ok()
                    });
            if has_visible_baseline_point {
                let baseline = match series.kind {
                    SeriesKind::Area => series.options.area.base_value,
                    SeriesKind::Histogram => series.options.histogram.base_value,
                    _ => unreachable!(),
                };
                min = min.min(baseline);
                max = max.max(baseline);
                found = true;
            }
            for point in &series.data {
                if visible_times.binary_search(point.time()).is_err() {
                    continue;
                }
                let (low, high) = match point {
                    SeriesData::Candlestick(value) => (value.low, value.high),
                    SeriesData::Bar(value) => (value.low, value.high),
                    SeriesData::Line(value) | SeriesData::Area(value) => (value.value, value.value),
                    SeriesData::Histogram(value) => (value.value, value.value),
                    SeriesData::Whitespace(_) => continue,
                };
                min = min.min(low);
                max = max.max(high);
                found = true;
            }
        }
        if !found || !min.is_finite() || !max.is_finite() {
            return None;
        }
        let margins = self
            .price_scale_options(pane_id, price_scale_id)
            .map_or_else(AutoScaleMargins::default, |options| {
                options.auto_scale_margins
            });
        autoscaled_range(min, max, margins)
    }
}
