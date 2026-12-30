//! Pane layout and series membership queries for the chart model.

use super::*;

impl Chart {
    /// Calculates visible pane bounds using each pane's stretch factor.
    ///
    /// The result follows pane creation order and omits hidden panes. Returns
    /// None when the plot cannot accommodate the requested separators.
    pub fn pane_layouts(&self, plot: Rect, separator_height: f64) -> Option<Vec<ChartPaneLayout>> {
        let ids = self.pane_ids();
        let specs: Vec<_> = ids
            .iter()
            .filter_map(|id| self.panes.get(id))
            .map(|pane| PaneLayoutSpec {
                stretch_factor: pane.options.stretch_factor,
                visible: pane.options.visible,
            })
            .collect();
        let bounds = layout_panes(plot, &specs, separator_height)?;
        Some(
            ids.into_iter()
                .zip(bounds)
                .filter_map(|(pane_id, bounds)| {
                    bounds.map(|bounds| ChartPaneLayout { pane_id, bounds })
                })
                .collect(),
        )
    }

    /// Returns the pane's series in rendering order, excluding hidden panes.
    ///
    /// Series visibility is intentionally not filtered here: callers can use
    /// the full ordered membership for legends while skipping hidden series
    /// during rendering. Unknown and hidden panes return an empty iterator.
    pub fn series_in_pane(&self, pane_id: PaneId) -> impl Iterator<Item = &ChartSeries> {
        self.panes
            .get(&pane_id)
            .filter(|pane| pane.options.visible)
            .into_iter()
            .flat_map(|pane| pane.series_ids.iter())
            .filter_map(|series_id| self.series.get(series_id))
    }

    /// Returns distinct visible price-scale identifiers in pane series order.
    ///
    /// Hidden series do not create axes. The first occurrence determines the
    /// order, which keeps axis placement stable as data changes.
    #[must_use]
    pub fn price_scale_ids_in_pane(&self, pane_id: PaneId) -> Vec<String> {
        let mut ids = Vec::new();
        for series in self.series_in_pane(pane_id) {
            let scale_id = &series.options.price_scale_id;
            let scale_visible = self
                .price_scale_options(pane_id, scale_id)
                .is_some_and(|options| options.visible);
            if series.options.visible && scale_visible && !ids.contains(scale_id) {
                ids.push(scale_id.clone());
            }
        }
        ids
    }
    /// Creates an empty pane with validated layout options.
    ///
    /// # Parameters
    /// - `options`: Relative layout weight and visibility.
    ///
    /// # Process
    /// Validates the layout configuration, reserves a monotonically increasing
    /// pane identifier, and only then inserts the pane. Exhaustion leaves the
    /// chart unchanged.
    ///
    /// # Returns
    /// The new pane identifier, or an invalid-options / identifier-exhaustion
    /// error.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, PaneOptions};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     let pane = chart.create_pane(PaneOptions::default()).expect("valid pane");
    ///     assert!(chart.pane(pane).is_some());
    ///
    /// # Usage and guidance
    /// Panes are created empty. Move existing series explicitly after creation
    /// so series identity and historical data remain stable.
    pub fn create_pane(&mut self, options: PaneOptions) -> Result<PaneId, ChartError> {
        if !options.is_valid() {
            return Err(ChartError::InvalidPaneOptions);
        }
        let next_pane_id = self
            .next_pane_id
            .checked_add(1)
            .ok_or(ChartError::PaneIdExhausted)?;
        let id = PaneId::new(self.next_pane_id);
        self.panes.insert(id, ChartPane::new(id, options));
        self.next_pane_id = next_pane_id;
        Ok(id)
    }

    /// Replaces pane layout options and returns the previous options.
    pub fn apply_pane_options(
        &mut self,
        id: PaneId,
        options: PaneOptions,
    ) -> Result<PaneOptions, ChartError> {
        if !options.is_valid() {
            return Err(ChartError::InvalidPaneOptions);
        }
        let pane = self.panes.get_mut(&id).ok_or(ChartError::UnknownPane)?;
        Ok(std::mem::replace(&mut pane.options, options))
    }

    /// Removes an empty pane. A chart must retain at least one pane.
    pub fn remove_pane(&mut self, id: PaneId) -> Result<ChartPane, ChartError> {
        let pane = self.panes.get(&id).ok_or(ChartError::UnknownPane)?;
        if !pane.series_ids.is_empty() {
            return Err(ChartError::PaneNotEmpty);
        }
        if self.panes.len() == 1 {
            return Err(ChartError::LastPane);
        }
        let removed = self.panes.remove(&id).ok_or(ChartError::UnknownPane)?;
        self.price_scales.retain(|(pane_id, _), _| *pane_id != id);
        Ok(removed)
    }

    /// Moves a series to another pane without changing its identity or data.
    pub fn move_series_to_pane(
        &mut self,
        series_id: SeriesId,
        pane_id: PaneId,
    ) -> Result<(), ChartError> {
        if !self.series.contains_key(&series_id) {
            return Err(ChartError::UnknownSeries);
        }
        if !self.panes.contains_key(&pane_id) {
            return Err(ChartError::UnknownPane);
        }
        let current = self
            .panes
            .iter()
            .find_map(|(id, pane)| pane.series_ids.contains(&series_id).then_some(*id));
        if current == Some(pane_id) {
            return Ok(());
        }
        if let Some(current_id) = current
            && let Some(pane) = self.panes.get_mut(&current_id)
        {
            pane.series_ids.retain(|id| *id != series_id);
        }
        self.panes
            .get_mut(&pane_id)
            .ok_or(ChartError::UnknownPane)?
            .series_ids
            .push(series_id);
        Ok(())
    }
}
