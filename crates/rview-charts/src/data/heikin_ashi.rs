//! Heikin Ashi candle transformation.

use super::CandlestickData;
use crate::error::DataError;

/// Converts standard OHLC candles into Heikin Ashi candles.
///
/// The input must be in ascending time order and contain valid OHLC values.
/// The first synthetic open is the midpoint of the source open and close;
/// subsequent opens are the midpoint of the previous synthetic open/close.
/// Invalid input is rejected without returning a partial series.
pub fn to_heikin_ashi(data: &[CandlestickData]) -> Result<Vec<CandlestickData>, DataError> {
    let mut output = Vec::with_capacity(data.len());
    let mut previous_open = None;
    let mut previous_close = None;
    for candle in data {
        candle.validate()?;
        let close = (candle.open + candle.high + candle.low + candle.close) / 4.0;
        let open = match (previous_open, previous_close) {
            (Some(open), Some(close)) => (open + close) / 2.0,
            _ => (candle.open + candle.close) / 2.0,
        };
        let high = candle.high.max(open).max(close);
        let low = candle.low.min(open).min(close);
        let transformed = CandlestickData {
            time: candle.time.clone(),
            open,
            high,
            low,
            close,
        };
        transformed.validate()?;
        previous_open = Some(open);
        previous_close = Some(close);
        output.push(transformed);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Time;

    #[test]
    fn converts_ohlc_using_previous_synthetic_candle() {
        let input = [
            CandlestickData {
                time: Time::UtcTimestamp(1),
                open: 10.0,
                high: 14.0,
                low: 8.0,
                close: 12.0,
            },
            CandlestickData {
                time: Time::UtcTimestamp(2),
                open: 12.0,
                high: 16.0,
                low: 10.0,
                close: 14.0,
            },
        ];
        let result = to_heikin_ashi(&input).unwrap();
        assert_eq!((result[0].open, result[0].close), (11.0, 11.0));
        assert_eq!(result[1].open, 11.0);
        assert_eq!(result[1].close, 13.0);
        assert_eq!(result[1].high, 16.0);
        assert_eq!(result[1].low, 10.0);
    }

    #[test]
    fn rejects_invalid_source_candle() {
        let input = [CandlestickData {
            time: Time::UtcTimestamp(1),
            open: 10.0,
            high: 9.0,
            low: 8.0,
            close: 11.0,
        }];
        assert!(to_heikin_ashi(&input).is_err());
    }
}
