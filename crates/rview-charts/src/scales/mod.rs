//! Coordinate transforms for horizontal time and vertical price axes.
//!
//! Scale types are deterministic and independent of rendering. They operate in
//! logical pixels; a host renderer is responsible for device-pixel scaling.

mod price;
mod time;

pub use price::{
    AutoScaleMargins, NumberFormat, PriceFormat, PriceFormatKind, PriceFormatterFn, PriceRange,
    PriceScale, PriceScaleMode, PriceScaleOptions, PriceScalePosition, PriceTick, ScaleMargins,
    TickmarksPriceFormatterFn,
};
pub use time::{LogicalRange, TimeScale, TimeScaleOptions};
