//! Candlestick geometry generation.

use super::geometry::{Color, DrawCommand, Point, Rect};
use crate::{CandlestickData, PriceScale, TimeScale};

/// Colors used for rising and falling candles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CandlestickStyle {
    /// Candle whose close is greater than or equal to its open.
    pub rising: Color,
    /// Candle whose close is below its open.
    pub falling: Color,
    /// Candle body width in logical pixels; clamped to bar spacing.
    pub body_width: f64,
    /// Whether the high-low wick is drawn.
    pub wick_visible: bool,
    /// Whether the candle body outline is drawn.
    pub border_visible: bool,
    /// Wick color for rising candles.
    pub wick_rising: Color,
    /// Wick color for falling candles.
    pub wick_falling: Color,
    /// Body border color for rising candles.
    pub border_rising: Color,
    /// Body border color for falling candles.
    pub border_falling: Color,
}

impl Default for CandlestickStyle {
    fn default() -> Self {
        Self {
            rising: Color::rgb(38, 166, 154),
            falling: Color::rgb(239, 83, 80),
            body_width: 8.0,
            wick_visible: true,
            border_visible: true,
            wick_rising: Color::rgb(38, 166, 154),
            wick_falling: Color::rgb(239, 83, 80),
            border_rising: Color::rgb(38, 166, 154),
            border_falling: Color::rgb(239, 83, 80),
        }
    }
}

/// Generates wick and body commands for visible candlesticks.
///
/// # Parameters
/// - data: Candles in ascending time order; logical index is their slice index.
/// - first_logical_index: Logical index assigned to the first data point.
/// - time_scale: Horizontal logical-index transform.
/// - price_scale: Vertical price transform.
/// - style: Rising/falling colors and desired body width.
///
/// # Process
/// Maps each candle's OHLC values into plot coordinates, clips candles outside
/// the horizontal viewport, and emits one wick and one filled body per candle.
///
/// # Returns
/// Drawing commands in data order. Invalid style widths produce an empty list.
///
/// # Example
///     use rview_charts::{CandlestickData, CandlestickStyle, Color, LogicalRange, PriceRange, PriceScale, Time, TimeScale, render_candlesticks};
///     let data = [CandlestickData { time: Time::UtcTimestamp(1), open: 10.0, high: 12.0, low: 9.0, close: 11.0 }];
///     let x = TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), 100.0).unwrap();
///     let y = PriceScale::new(PriceRange::new(0.0, 20.0).unwrap(), 100.0).unwrap();
///     let commands = render_candlesticks(&data, 0.0, x, y, CandlestickStyle { rising: Color::rgb(0, 255, 0), falling: Color::rgb(255, 0, 0), body_width: 6.0, ..CandlestickStyle::default() });
///     assert_eq!(commands.len(), 3);
#[must_use]
pub fn render_candlesticks(
    data: &[CandlestickData],
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: CandlestickStyle,
) -> Vec<DrawCommand> {
    render_candlesticks_with_pixel_ratio(
        data,
        first_logical_index,
        time_scale,
        price_scale,
        style,
        1.0,
    )
}

/// Generates candlestick commands using the backend's horizontal pixel ratio.
///
/// Width is calculated in bitmap pixels and capped to one logical bar slot,
/// preserving non-overlap between consecutive candle bodies. The adapter is
/// responsible for aligning the resulting rectangles to the absolute canvas grid.
pub(super) fn render_candlesticks_with_pixel_ratio(
    data: &[CandlestickData],
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: CandlestickStyle,
    pixel_ratio: f64,
) -> Vec<DrawCommand> {
    render_candlesticks_at_indices(
        data,
        None,
        first_logical_index,
        time_scale,
        price_scale,
        style,
        pixel_ratio,
    )
}

pub(super) fn render_candlesticks_at_indices(
    data: &[CandlestickData],
    logical_indices: Option<&[usize]>,
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: CandlestickStyle,
    pixel_ratio: f64,
) -> Vec<DrawCommand> {
    if logical_indices.is_some_and(|indices| indices.len() != data.len())
        || !first_logical_index.is_finite()
        || !style.body_width.is_finite()
        || style.body_width <= 0.0
        || !pixel_ratio.is_finite()
        || pixel_ratio <= 0.0
    {
        return Vec::new();
    }
    let slot_width = (time_scale.bar_spacing() * pixel_ratio).floor().max(1.0);
    let desired_width = (style.body_width * pixel_ratio).floor().max(1.0);
    let mut body_width_pixels = desired_width.min(slot_width) as u64;
    let wick_width_pixels = (pixel_ratio.floor() as u64).max(1);
    if body_width_pixels >= 2 && body_width_pixels % 2 != wick_width_pixels % 2 {
        body_width_pixels -= 1;
    }
    let body_width = body_width_pixels.max(1) as f64 / pixel_ratio;
    let mut commands = Vec::with_capacity(data.len().saturating_mul(3));
    for (index, candle) in data.iter().enumerate() {
        let logical = logical_indices
            .and_then(|indices| indices.get(index))
            .map_or(first_logical_index + index as f64, |value| *value as f64);
        let Some(x) = time_scale.logical_to_coordinate(logical) else {
            continue;
        };
        if x < -body_width || x > time_scale.width() + body_width {
            continue;
        }
        let high = price_scale.price_to_coordinate(candle.high);
        let low = price_scale.price_to_coordinate(candle.low);
        let open = price_scale.price_to_coordinate(candle.open);
        let close = price_scale.price_to_coordinate(candle.close);
        let (Some(high), Some(low), Some(open), Some(close)) = (high, low, open, close) else {
            continue;
        };
        let color = if candle.close >= candle.open {
            style.rising
        } else {
            style.falling
        };
        let rising = candle.close >= candle.open;
        if style.wick_visible {
            commands.push(DrawCommand::Line {
                from: Point { x, y: high },
                to: Point { x, y: low },
                color: if rising {
                    style.wick_rising
                } else {
                    style.wick_falling
                },
                width: 1.0,
            });
        }
        let top = open.min(close);
        let height = (close - open).abs().max(1.0);
        if let Some(rect) = Rect::new(x - body_width / 2.0, top, body_width, height) {
            commands.push(DrawCommand::FillRect { rect, color });
            if style.border_visible {
                commands.push(DrawCommand::StrokeRect {
                    rect,
                    color: if rising {
                        style.border_rising
                    } else {
                        style.border_falling
                    },
                    width: 1.0,
                });
            }
        }
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LogicalRange, PriceRange};

    #[test]
    fn candle_widths_align_to_physical_pixels_without_exceeding_the_slot() {
        for (spacing, ratio) in [
            (2.5, 1.0),
            (3.0, 1.25),
            (6.5, 1.5),
            (12.0, 2.0),
            (24.0, 3.0),
        ] {
            let time =
                TimeScale::new(LogicalRange::new(-0.5, 1.5).unwrap(), spacing * 2.0).unwrap();
            let price = PriceScale::new(PriceRange::new(0.0, 20.0).unwrap(), 100.0).unwrap();
            let candle = CandlestickData {
                time: crate::Time::UtcTimestamp(1),
                open: 5.0,
                high: 8.0,
                low: 4.0,
                close: 7.0,
            };
            let commands = render_candlesticks_with_pixel_ratio(
                &[candle],
                0.0,
                time,
                price,
                CandlestickStyle::default(),
                ratio,
            );
            let body = commands
                .iter()
                .find_map(|command| match command {
                    DrawCommand::FillRect { rect, .. } => Some(*rect),
                    _ => None,
                })
                .unwrap();
            let bitmap_width = body.width * ratio;
            assert!((bitmap_width - bitmap_width.round()).abs() < 1e-9);
            assert!(bitmap_width <= (spacing * ratio).floor() + f64::EPSILON);
        }
    }

    #[test]
    fn adjacent_candle_bodies_never_overlap_their_logical_slots() {
        let time = TimeScale::new(LogicalRange::new(-0.5, 3.5).unwrap(), 16.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 20.0).unwrap(), 100.0).unwrap();
        let candles = [
            CandlestickData {
                time: crate::Time::UtcTimestamp(1),
                open: 5.0,
                high: 8.0,
                low: 4.0,
                close: 7.0,
            },
            CandlestickData {
                time: crate::Time::UtcTimestamp(2),
                open: 7.0,
                high: 9.0,
                low: 6.0,
                close: 6.0,
            },
            CandlestickData {
                time: crate::Time::UtcTimestamp(3),
                open: 6.0,
                high: 10.0,
                low: 5.0,
                close: 9.0,
            },
        ];
        let commands = render_candlesticks(&candles, 0.0, time, price, CandlestickStyle::default());
        let bodies: Vec<_> = commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::FillRect { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect();
        assert_eq!(bodies.len(), candles.len());
        assert!(
            bodies
                .windows(2)
                .all(|pair| pair[0].right() <= pair[1].x + f64::EPSILON)
        );
    }
}
