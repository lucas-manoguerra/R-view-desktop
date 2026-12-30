//! Time values and conversions used by chart series and horizontal scales.

use std::fmt;

/// A UTC Unix timestamp expressed in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcTimestamp(i64);

impl UtcTimestamp {
    /// Creates a timestamp from Unix seconds.
    ///
    /// # Parameters
    /// - seconds: Seconds elapsed since 1970-01-01 00:00:00 UTC.
    ///
    /// # Returns
    /// A strongly typed UTC timestamp. Milliseconds must be converted explicitly.
    ///
    /// # Example
    ///     use rview_charts::UtcTimestamp;
    ///     let time = UtcTimestamp::from_seconds(1_735_689_600);
    ///     assert_eq!(time.as_seconds(), 1_735_689_600);
    #[must_use]
    pub const fn from_seconds(seconds: i64) -> Self {
        Self(seconds)
    }

    /// Returns the Unix timestamp in seconds.
    #[must_use]
    pub const fn as_seconds(self) -> i64 {
        self.0
    }

    /// Converts Unix milliseconds to whole Unix seconds using floor division.
    ///
    /// Euclidean division rounds toward negative infinity, so `-1` millisecond
    /// becomes `-1` second rather than zero. This keeps pre-epoch timestamps
    /// within their correct UTC second.
    ///
    /// # Parameters
    /// - `milliseconds`: Unix timestamp in milliseconds.
    ///
    /// # Returns
    /// Timestamp rounded down to the containing whole Unix second.
    ///
    /// # Example
    ///     use rview_charts::UtcTimestamp;
    ///     assert_eq!(UtcTimestamp::from_milliseconds(1_999).as_seconds(), 1);
    ///     assert_eq!(UtcTimestamp::from_milliseconds(-1).as_seconds(), -1);
    #[must_use]
    pub const fn from_milliseconds(milliseconds: i64) -> Self {
        Self(milliseconds.div_euclid(1_000))
    }
}

/// A Gregorian calendar date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusinessDay {
    /// Four-digit Gregorian year.
    pub year: u16,
    /// Month in the range 1 through 12.
    pub month: u8,
    /// Valid day of month.
    pub day: u8,
}

impl BusinessDay {
    /// Creates a validated Gregorian calendar date.
    ///
    /// # Parameters
    /// - year: Gregorian year.
    /// - month: Month, 1 through 12.
    /// - day: Day of month, accounting for leap years.
    ///
    /// # Returns
    /// Some date when valid, otherwise None.
    ///
    /// # Example
    ///     use rview_charts::BusinessDay;
    ///     assert!(BusinessDay::new(2024, 2, 29).is_some());
    ///     assert!(BusinessDay::new(2023, 2, 29).is_none());
    #[must_use]
    pub const fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        if month == 0 || month > 12 || day == 0 {
            return None;
        }
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if day > days {
            return None;
        }
        Some(Self { year, month, day })
    }
}

/// Time value supported by the horizontal scale.
///
/// A single series should use one consistent representation. Timestamps use
/// Unix seconds, never milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Time {
    /// UTC Unix timestamp in seconds.
    UtcTimestamp(i64),
    /// Gregorian calendar date without time of day.
    BusinessDay(BusinessDay),
    /// ISO date string in YYYY-MM-DD format.
    String(String),
}

impl Time {
    /// Converts this time key to UTC Unix seconds for chronological indexing.
    ///
    /// Calendar dates map to midnight UTC. ISO strings must use the exact
    /// `YYYY-MM-DD` form and represent a valid Gregorian date.
    pub(crate) fn unix_seconds(&self) -> Option<i64> {
        match self {
            Self::UtcTimestamp(seconds) => Some(*seconds),
            Self::BusinessDay(day) => days_from_civil(
                i64::from(day.year),
                u32::from(day.month),
                u32::from(day.day),
            )?
            .checked_mul(86_400),
            Self::String(value) => {
                let bytes = value.as_bytes();
                if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
                    return None;
                }
                let year = value[0..4].parse::<i64>().ok()?;
                let month = value[5..7].parse::<u32>().ok()?;
                let day = value[8..10].parse::<u32>().ok()?;
                days_from_civil(year, month, day)?.checked_mul(86_400)
            }
        }
    }

    /// Returns whether this key contains a valid timestamp or calendar date.
    pub(crate) fn is_valid(&self) -> bool {
        self.unix_seconds().is_some()
    }

    /// Returns whether another time key uses the same representation variant.
    pub(crate) fn same_representation(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    /// Creates a UTC time value from Unix seconds.
    #[must_use]
    pub const fn utc_seconds(seconds: i64) -> Self {
        Self::UtcTimestamp(seconds)
    }

    /// Creates a time value from a validated calendar date.
    #[must_use]
    pub const fn business_day(day: BusinessDay) -> Self {
        Self::BusinessDay(day)
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> Option<i64> {
    if !(1..=12).contains(&month) || day == 0 {
        return None;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day > days_in_month {
        return None;
    }
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let adjusted_month = i64::from(month) + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * adjusted_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    Some(era * 146_097 + day_of_era - 719_468)
}

impl From<UtcTimestamp> for Time {
    fn from(value: UtcTimestamp) -> Self {
        Self::UtcTimestamp(value.as_seconds())
    }
}

impl From<BusinessDay> for Time {
    fn from(value: BusinessDay) -> Self {
        Self::BusinessDay(value)
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UtcTimestamp(seconds) => write!(f, "{seconds}"),
            Self::BusinessDay(day) => write!(f, "{:04}-{:02}-{:02}", day.year, day.month, day.day),
            Self::String(value) => f.write_str(value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_leap_years_and_month_lengths() {
        assert!(BusinessDay::new(2000, 2, 29).is_some());
        assert!(BusinessDay::new(1900, 2, 29).is_none());
        assert!(BusinessDay::new(2025, 4, 31).is_none());
    }

    #[test]
    fn converts_milliseconds_to_seconds() {
        assert_eq!(
            UtcTimestamp::from_milliseconds(1_735_689_600_999).as_seconds(),
            1_735_689_600
        );
    }

    #[test]
    fn millisecond_conversion_uses_floor_for_pre_epoch_timestamps() {
        assert_eq!(UtcTimestamp::from_milliseconds(1_999).as_seconds(), 1);
        assert_eq!(UtcTimestamp::from_milliseconds(999).as_seconds(), 0);
        assert_eq!(UtcTimestamp::from_milliseconds(0).as_seconds(), 0);
        assert_eq!(UtcTimestamp::from_milliseconds(-1).as_seconds(), -1);
        assert_eq!(UtcTimestamp::from_milliseconds(-1_000).as_seconds(), -1);
        assert_eq!(UtcTimestamp::from_milliseconds(-1_001).as_seconds(), -2);
    }

    #[test]
    fn normalizes_calendar_keys_and_rejects_non_iso_dates() {
        let day = Time::BusinessDay(BusinessDay::new(2024, 2, 29).unwrap());
        let string = Time::String("2024-02-29".to_owned());
        assert_eq!(day.unix_seconds(), string.unix_seconds());
        assert_eq!(Time::String("2024-2-29".to_owned()).unix_seconds(), None);
        assert_eq!(Time::String("2023-02-29".to_owned()).unix_seconds(), None);
    }
}
