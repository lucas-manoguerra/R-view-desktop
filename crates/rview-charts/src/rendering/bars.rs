//! OHLC bar geometry generation.

use super::geometry::{Color, DrawCommand, Point};
use crate::{BarData, PriceScale, TimeScale};

/// Visual configuration for open-high-low-close bars.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarStyle {
    /// Color when close is greater than or equal to open.
    pub rising: Color,
    /// Color when close is below open.
    pub falling: Color,
    /// Horizontal extent of open and close ticks in logical pixels.
    pub tick_width: f64,
}

impl Default for BarStyle {
    fn default() -> Self {
        Self {
            rising: Color::rgb(38, 166, 154),
            falling: Color::rgb(239, 83, 80),
            tick_width: 4.0,
        }
    }
}

/// Generates the vertical high-low stem and left-open/right-close ticks.
pub fn render_bars(
    data: &[BarData],
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: BarStyle,
) -> Vec<DrawCommand> {
    render_bars_at_indices(
        data,
        None,
        first_logical_index,
        time_scale,
        price_scale,
        style,
    )
}

pub(super) fn render_bars_at_indices(
    data: &[BarData],
    logical_indices: Option<&[usize]>,
    first_logical_index: f64,
    time_scale: TimeScale,
    price_scale: PriceScale,
    style: BarStyle,
) -> Vec<DrawCommand> {
    if logical_indices.is_some_and(|indices| indices.len() != data.len())
        || !first_logical_index.is_finite()
        || !style.tick_width.is_finite()
        || style.tick_width <= 0.0
    {
        return Vec::new();
    }
    let mut commands = Vec::with_capacity(data.len().saturating_mul(3));
    for (index, bar) in data.iter().enumerate() {
        if bar.validate().is_err() {
            continue;
        }
        let logical_index = logical_indices
            .and_then(|indices| indices.get(index))
            .map_or(first_logical_index + index as f64, |value| *value as f64);
        let Some(x) = time_scale.logical_to_coordinate(logical_index) else {
            continue;
        };
        if x < -style.tick_width || x > time_scale.width() + style.tick_width {
            continue;
        }
        let (Some(high), Some(low), Some(open), Some(close)) = (
            price_scale.price_to_coordinate(bar.high),
            price_scale.price_to_coordinate(bar.low),
            price_scale.price_to_coordinate(bar.open),
            price_scale.price_to_coordinate(bar.close),
        ) else {
            continue;
        };
        let color = if bar.close >= bar.open {
            style.rising
        } else {
            style.falling
        };
        let half_tick = style.tick_width / 2.0;
        commands.push(DrawCommand::Line {
            from: Point { x, y: high },
            to: Point { x, y: low },
            color,
            width: 1.0,
        });
        commands.push(DrawCommand::Line {
            from: Point {
                x: x - half_tick,
                y: open,
            },
            to: Point { x, y: open },
            color,
            width: 1.0,
        });
        commands.push(DrawCommand::Line {
            from: Point { x, y: close },
            to: Point {
                x: x + half_tick,
                y: close,
            },
            color,
            width: 1.0,
        });
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LogicalRange, PriceRange, Time};

    fn sample(open: f64, high: f64, low: f64, close: f64) -> BarData {
        BarData {
            time: Time::UtcTimestamp(1),
            open,
            high,
            low,
            close,
        }
    }

    #[test]
    fn renders_high_low_stem_and_directional_open_close_ticks() {
        let time = TimeScale::new(LogicalRange::new(0.0, 2.0).unwrap(), 200.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let style = BarStyle::default();
        let commands = render_bars(&[sample(3.0, 8.0, 1.0, 6.0)], 0.0, time, price, style);
        assert_eq!(commands.len(), 3);
        let DrawCommand::Line {
            from: stem_from,
            to: stem_to,
            ..
        } = &commands[0]
        else {
            panic!("expected high-low stem");
        };
        assert_eq!(stem_from.y, 20.0);
        assert_eq!(stem_to.y, 90.0);
        let DrawCommand::Line {
            from: open_from,
            to: open_to,
            ..
        } = &commands[1]
        else {
            panic!("expected open tick");
        };
        assert!(open_from.x < open_to.x);
        let DrawCommand::Line {
            from: close_from,
            to: close_to,
            ..
        } = &commands[2]
        else {
            panic!("expected close tick");
        };
        assert!(close_from.x < close_to.x);
        assert!(matches!(commands[0], DrawCommand::Line { color, .. } if color == style.rising));
    }

    #[test]
    fn renders_falling_bars_with_falling_color_and_skips_invalid_data() {
        let time = TimeScale::new(LogicalRange::new(0.0, 2.0).unwrap(), 200.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let style = BarStyle::default();
        let commands = render_bars(
            &[sample(7.0, 9.0, 2.0, 4.0), sample(10.0, 5.0, 1.0, 3.0)],
            0.0,
            time,
            price,
            style,
        );
        assert_eq!(commands.len(), 3);
        assert!(matches!(commands[0], DrawCommand::Line { color, .. } if color == style.falling));
    }

    #[test]
    fn rejects_invalid_tick_width() {
        let time = TimeScale::new(LogicalRange::new(0.0, 2.0).unwrap(), 200.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        assert!(
            render_bars(
                &[sample(3.0, 8.0, 1.0, 6.0)],
                0.0,
                time,
                price,
                BarStyle {
                    tick_width: 0.0,
                    ..BarStyle::default()
                }
            )
            .is_empty()
        );
    }
}
