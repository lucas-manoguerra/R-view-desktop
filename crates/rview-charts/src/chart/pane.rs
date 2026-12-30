//! Pane identity and layout configuration.

/// Stable identifier assigned to a pane within one chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PaneId(u64);

impl PaneId {
    /// Returns the opaque numeric identifier for diagnostics and adapters.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }

    pub(crate) const fn new(value: u64) -> Self {
        Self(value)
    }
}

/// Layout options for a pane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneOptions {
    /// Relative height weight among visible panes. Must be finite and positive.
    pub stretch_factor: f64,
    /// Whether the pane participates in layout and rendering.
    pub visible: bool,
}

impl Default for PaneOptions {
    fn default() -> Self {
        Self {
            stretch_factor: 1.0,
            visible: true,
        }
    }
}

impl PaneOptions {
    /// Returns whether all options satisfy pane layout constraints.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.stretch_factor.is_finite() && self.stretch_factor > 0.0
    }
}

/// A pane in the chart, including its ordered series membership.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartPane {
    id: PaneId,
    pub(super) options: PaneOptions,
    pub(super) series_ids: Vec<crate::SeriesId>,
}

impl ChartPane {
    pub(crate) fn new(id: PaneId, options: PaneOptions) -> Self {
        Self {
            id,
            options,
            series_ids: Vec::new(),
        }
    }

    /// Returns this pane's stable identifier.
    #[must_use]
    pub const fn id(&self) -> PaneId {
        self.id
    }

    /// Returns this pane's layout options.
    #[must_use]
    pub const fn options(&self) -> PaneOptions {
        self.options
    }

    /// Returns series identifiers in their insertion order.
    #[must_use]
    pub fn series_ids(&self) -> &[crate::SeriesId] {
        &self.series_ids
    }
}
