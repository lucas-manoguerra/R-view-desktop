//! Calendar-aware semantic ticks for a chart's shared time axis.

use crate::{scales::LogicalRange, time::Time};

/// Semantic origin of a time-axis tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeTickKind {
    /// The timestamp crosses a selected calendar interval boundary.
    CalendarBoundary,
    /// The timestamp is the first available point after a large data gap.
    SessionStart,
    /// A single reference inserted for a viewport narrower than one bar.
    ViewportFallback,
}

/// A semantic time-axis tick, independent of any rendering backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeTick {
    /// Position on the chart-wide logical time scale.
    pub logical_index: usize,
    /// Time represented by this tick.
    pub time: Time,
    /// Context-aware label suitable for display.
    pub label: String,
    /// Semantic origin, allowing renderers to prioritize colliding labels.
    pub kind: TimeTickKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Interval {
    Seconds(i64),
    Days(i64),
    Weeks(i64),
    Months(i64),
    Years(i64),
}

impl Interval {
    fn tick_mark_type(self) -> super::TimeTickMarkType {
        match self {
            Self::Seconds(value) if value < 60 => super::TimeTickMarkType::TimeWithSeconds,
            Self::Seconds(_) => super::TimeTickMarkType::Time,
            Self::Days(_) | Self::Weeks(_) => super::TimeTickMarkType::DayOfMonth,
            Self::Months(_) => super::TimeTickMarkType::Month,
            Self::Years(_) => super::TimeTickMarkType::Year,
        }
    }

    fn approximate_seconds(self) -> f64 {
        match self {
            Self::Seconds(value) => value as f64,
            Self::Days(value) => value as f64 * 86_400.0,
            Self::Weeks(value) => value as f64 * 604_800.0,
            Self::Months(value) => value as f64 * 2_629_746.0,
            Self::Years(value) => value as f64 * 31_556_952.0,
        }
    }

    fn bucket(self, timestamp: i64) -> i64 {
        let days = timestamp.div_euclid(86_400);
        let (year, month, _) = civil_date_from_days(days);
        match self {
            Self::Seconds(value) => timestamp.div_euclid(value),
            Self::Days(value) => days.div_euclid(value),
            Self::Weeks(value) => (days + 3).div_euclid(7 * value),
            Self::Months(value) => (year * 12 + i64::from(month) - 1).div_euclid(value),
            Self::Years(value) => year.div_euclid(value),
        }
    }

    fn starts_bucket(self, timestamp: i64) -> bool {
        timestamp
            .checked_sub(1)
            .is_some_and(|previous| self.bucket(previous) != self.bucket(timestamp))
    }
}

fn choose_interval(target_seconds: f64) -> Interval {
    const CANDIDATES: &[Interval] = &[
        Interval::Seconds(1),
        Interval::Seconds(2),
        Interval::Seconds(5),
        Interval::Seconds(10),
        Interval::Seconds(15),
        Interval::Seconds(20),
        Interval::Seconds(30),
        Interval::Seconds(60),
        Interval::Seconds(120),
        Interval::Seconds(300),
        Interval::Seconds(900),
        Interval::Seconds(1_800),
        Interval::Seconds(3_600),
        Interval::Seconds(7_200),
        Interval::Seconds(14_400),
        Interval::Seconds(21_600),
        Interval::Seconds(43_200),
        Interval::Days(1),
        Interval::Days(2),
        Interval::Weeks(1),
        Interval::Weeks(2),
        Interval::Months(1),
        Interval::Months(3),
        Interval::Months(6),
        Interval::Years(1),
        Interval::Years(2),
        Interval::Years(5),
        Interval::Years(10),
        Interval::Years(20),
        Interval::Years(50),
        Interval::Years(100),
    ];
    let target_seconds = target_seconds.max(1.0);
    CANDIDATES
        .iter()
        .copied()
        .find(|interval| interval.approximate_seconds() >= target_seconds)
        .unwrap_or(Interval::Years(100))
}

fn time_to_seconds(time: &Time) -> Option<i64> {
    time.unix_seconds()
}

fn follows_session_gap(previous: &Time, current: &Time, typical_interval: f64) -> bool {
    let Some((previous, current)) = time_to_seconds(previous).zip(time_to_seconds(current)) else {
        return false;
    };
    let elapsed = i128::from(current) - i128::from(previous);
    elapsed > 0 && elapsed as f64 >= typical_interval * 3.0
}

fn time_tick_kind(
    points: &[Time],
    index: usize,
    interval: Interval,
    typical_interval: f64,
) -> Option<TimeTickKind> {
    let point = points.get(index)?;
    let timestamp = time_to_seconds(point)?;
    let previous = index.checked_sub(1).and_then(|i| points.get(i));
    let crossed_boundary = previous
        .and_then(time_to_seconds)
        .is_some_and(|value| interval.bucket(value) != interval.bucket(timestamp));
    let starts_first_bucket = index == 0 && interval.starts_bucket(timestamp);
    if crossed_boundary || starts_first_bucket {
        return Some(TimeTickKind::CalendarBoundary);
    }

    previous
        .is_some_and(|previous| follows_session_gap(previous, point, typical_interval))
        .then_some(TimeTickKind::SessionStart)
}

fn sample_tick_kind(
    points: &[Time],
    first: usize,
    last: usize,
    interval: Interval,
    typical_interval: f64,
    kind: TimeTickKind,
    limit: usize,
) -> Vec<usize> {
    if limit == 0 {
        return Vec::new();
    }

    let candidate_count = (first..=last)
        .filter(|&index| time_tick_kind(points, index, interval, typical_interval) == Some(kind))
        .count();
    if candidate_count <= limit {
        return (first..=last)
            .filter(|&index| {
                time_tick_kind(points, index, interval, typical_interval) == Some(kind)
            })
            .collect();
    }
    if limit == 1 {
        let target_ordinal = (candidate_count - 1) / 2;
        let mut candidate_ordinal = 0;
        return (first..=last)
            .find(|&index| {
                if time_tick_kind(points, index, interval, typical_interval) != Some(kind) {
                    return false;
                }
                let selected = candidate_ordinal == target_ordinal;
                candidate_ordinal += 1;
                selected
            })
            .into_iter()
            .collect();
    }

    // Sample candidate ordinals uniformly, retaining the first and last
    // candidate of this semantic priority.
    let mut selected = Vec::with_capacity(limit);
    let mut next_slot = 0;
    let mut candidate_ordinal = 0;
    for index in first..=last {
        if time_tick_kind(points, index, interval, typical_interval) != Some(kind) {
            continue;
        }
        let target_ordinal =
            (next_slot as u128 * (candidate_count - 1) as u128 / (limit - 1) as u128) as usize;
        if candidate_ordinal == target_ordinal {
            selected.push(index);
            next_slot += 1;
            if next_slot == limit {
                break;
            }
        }
        candidate_ordinal += 1;
    }
    selected
}

fn sampled_time_tick_indices(
    points: &[Time],
    first: usize,
    last: usize,
    interval: Interval,
    typical_interval: f64,
) -> Vec<usize> {
    const MAX_TICKS: usize = 256;

    let calendar_count = (first..=last)
        .filter(|&index| {
            time_tick_kind(points, index, interval, typical_interval)
                == Some(TimeTickKind::CalendarBoundary)
        })
        .count();

    // Calendar boundaries are the primary time-axis landmarks. Preserve all
    // of them when they fit; session starts use only the remaining budget.
    let calendar_limit = calendar_count.min(MAX_TICKS);
    let mut selected = sample_tick_kind(
        points,
        first,
        last,
        interval,
        typical_interval,
        TimeTickKind::CalendarBoundary,
        calendar_limit,
    );
    if selected.len() < MAX_TICKS {
        let remaining = MAX_TICKS - selected.len();
        selected.extend(sample_tick_kind(
            points,
            first,
            last,
            interval,
            typical_interval,
            TimeTickKind::SessionStart,
            remaining,
        ));
    }
    selected.sort_unstable();
    selected
}

fn median_seconds_per_point(points: &[Time], first: usize, last: usize) -> Option<f64> {
    if last <= first || last >= points.len() {
        return None;
    }

    let mut intervals: Vec<f64> = points[first..=last]
        .windows(2)
        .filter_map(|pair| {
            let first = i128::from(time_to_seconds(&pair[0])?);
            let last = i128::from(time_to_seconds(&pair[1])?);
            let elapsed = (last - first).unsigned_abs() as f64;
            (elapsed.is_finite() && elapsed > 0.0).then_some(elapsed)
        })
        .collect();
    if intervals.is_empty() {
        return None;
    }

    intervals.sort_by(f64::total_cmp);
    // Prefer the lower middle interval for even-sized samples. Averaging
    // both middle values lets one long session gap inflate the estimate when
    // the viewport contains only a few logical points.
    Some(intervals[(intervals.len() - 1) / 2])
}

fn format_time_with_seconds(time: &Time) -> String {
    let Some(timestamp) = time_to_seconds(time) else {
        return format_time_label(time, true);
    };
    let seconds = timestamp.rem_euclid(86_400);
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3_600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn civil_date_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let days = days_since_epoch + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month as u32, day as u32)
}

fn month_name(month: u32, locale: super::ChartLocale) -> &'static str {
    let names = match locale {
        super::ChartLocale::EnUs => [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ],
        super::ChartLocale::EsAr => [
            "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
        ],
        super::ChartLocale::DeDe => [
            "Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez",
        ],
        super::ChartLocale::FrFr => [
            "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
            "nov.", "déc.",
        ],
    };
    names[month.saturating_sub(1) as usize]
}

fn full_month_name(month: u32, locale: super::ChartLocale) -> &'static str {
    let names = match locale {
        super::ChartLocale::EnUs => [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        super::ChartLocale::EsAr => [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ],
        super::ChartLocale::DeDe => [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ],
        super::ChartLocale::FrFr => [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ],
    };
    names[month.saturating_sub(1) as usize]
}

fn format_date(
    year: i64,
    month: u32,
    day: u32,
    locale: super::ChartLocale,
    pattern: Option<&str>,
) -> String {
    let Some(pattern) = pattern else {
        return match locale {
            super::ChartLocale::EnUs => format!("{month:02}/{day:02}/{year:04}"),
            super::ChartLocale::EsAr | super::ChartLocale::FrFr => {
                format!("{day:02}/{month:02}/{year:04}")
            }
            super::ChartLocale::DeDe => format!("{day:02}.{month:02}.{year:04}"),
        };
    };

    let mut output = String::with_capacity(pattern.len() + 8);
    let mut remaining = pattern;
    while !remaining.is_empty() {
        let (token, replacement) = if remaining.starts_with("yyyy") {
            ("yyyy", format!("{year:04}"))
        } else if remaining.starts_with("MMMM") {
            ("MMMM", full_month_name(month, locale).to_owned())
        } else if remaining.starts_with("MMM") {
            ("MMM", month_name(month, locale).to_owned())
        } else if remaining.starts_with("yy") {
            ("yy", format!("{:02}", year.rem_euclid(100)))
        } else if remaining.starts_with("MM") {
            ("MM", format!("{month:02}"))
        } else if remaining.starts_with("dd") {
            ("dd", format!("{day:02}"))
        } else {
            let character = remaining.chars().next().expect("non-empty pattern");
            output.push(character);
            remaining = &remaining[character.len_utf8()..];
            continue;
        };
        output.push_str(&replacement);
        remaining = &remaining[token.len()..];
    }
    output
}

pub(super) fn format_time_label_for_locale(
    time: &Time,
    intraday: bool,
    locale: super::ChartLocale,
    date_format: Option<&str>,
) -> String {
    if let Some(timestamp) = time_to_seconds(time) {
        if intraday {
            let minutes = timestamp.div_euclid(60).rem_euclid(1_440);
            return format!("{:02}:{:02}", minutes / 60, minutes % 60);
        }
        let (year, month, day) = civil_date_from_days(timestamp.div_euclid(86_400));
        return format_date(year, month, day, locale, date_format);
    }
    format_time_label(time, intraday)
}

/// Formats a time value for a crosshair label in UTC.
#[must_use]
pub fn format_time_label(time: &Time, intraday: bool) -> String {
    match time {
        Time::UtcTimestamp(timestamp) if intraday => {
            let minutes = timestamp.div_euclid(60).rem_euclid(1_440);
            format!("{:02}:{:02}", minutes / 60, minutes % 60)
        }
        Time::UtcTimestamp(timestamp) => {
            let (year, month, day) = civil_date_from_days(timestamp.div_euclid(86_400));
            format!("{year:04}-{month:02}-{day:02}")
        }
        Time::BusinessDay(day) => format!("{:04}-{:02}-{:02}", day.year, day.month, day.day),
        Time::String(value) => value.clone(),
    }
}

fn hierarchical_label(
    current: &Time,
    previous: Option<&Time>,
    intraday: bool,
    locale: super::ChartLocale,
    date_format: Option<&str>,
) -> String {
    let Some(timestamp) = time_to_seconds(current) else {
        return format_time_label_for_locale(current, intraday, locale, date_format);
    };
    let (year, month, day) = civil_date_from_days(timestamp.div_euclid(86_400));
    if !intraday && date_format.is_some() {
        return format_date(year, month, day, locale, date_format);
    }
    let previous_date = previous
        .and_then(time_to_seconds)
        .map(|value| civil_date_from_days(value.div_euclid(86_400)));
    let changed_year = previous_date.is_none_or(|date| date.0 != year);
    let changed_month = previous_date.is_none_or(|date| date.0 != year || date.1 != month);
    if intraday {
        if changed_year {
            return year.to_string();
        }
        if changed_month {
            return month_name(month, locale).to_owned();
        }
        if previous_date.is_none_or(|date| date.2 != day) {
            return match locale {
                super::ChartLocale::EnUs => format!("{} {:02}", month_name(month, locale), day),
                _ => format!("{:02} {}", day, month_name(month, locale)),
            };
        }
        return format_time_label_for_locale(current, true, locale, None);
    }
    if changed_year {
        year.to_string()
    } else if changed_month {
        month_name(month, locale).to_owned()
    } else {
        day.to_string()
    }
}

fn hierarchical_label_with_seconds(
    current: &Time,
    previous: Option<&Time>,
    locale: super::ChartLocale,
) -> String {
    let same_day = time_to_seconds(current)
        .zip(previous.and_then(time_to_seconds))
        .is_some_and(|(current, previous)| {
            current.div_euclid(86_400) == previous.div_euclid(86_400)
        });
    if same_day {
        format_time_with_seconds(current)
    } else {
        hierarchical_label(current, previous, true, locale, None)
    }
}

impl super::Chart {
    /// Generates calendar-aware ticks using an 80-pixel target spacing.
    ///
    /// The engine chooses temporal intervals and contextual labels. The host
    /// remains responsible for pixel placement, text measurement and collisions.
    ///
    /// # Parameters
    /// - range: visible logical time range.
    /// - bar_spacing: horizontal distance between adjacent logical points, in pixels.
    /// - intraday: whether labels should use intraday calendar context.
    ///
    /// # Returns
    /// Semantic ticks in chronological order, without host-specific coordinates.
    ///
    /// # Example
    /// ```
    /// use rview_charts::{Chart, ChartOptions, LogicalRange};
    ///
    /// let chart = Chart::new(ChartOptions::default());
    /// let ticks = chart.time_ticks(LogicalRange::new(0.0, 1.0).unwrap(), 6.0, false);
    /// assert!(ticks.is_empty());
    /// ```
    ///
    /// # Good practices
    /// Use this convenience method when the host does not need to adapt density
    /// to measured label widths. Use time_ticks_with_spacing when it does.
    #[must_use]
    pub fn time_ticks(
        &self,
        range: LogicalRange,
        bar_spacing: f64,
        intraday: bool,
    ) -> Vec<TimeTick> {
        self.time_ticks_with_spacing(range, bar_spacing, 80.0, intraday)
    }

    /// Generates calendar-aware ticks for a host-provided minimum pixel spacing.
    ///
    /// The engine converts the requested pixel spacing into a temporal interval
    /// using the median elapsed time between visible logical points. The host
    /// still owns text measurement, coordinate mapping and final collision checks.
    ///
    /// # Parameters
    /// - range: visible logical time range.
    /// - bar_spacing: horizontal distance between adjacent logical points, in pixels.
    /// - minimum_tick_spacing: desired minimum distance between neighboring ticks, in pixels.
    /// - intraday: whether labels should use intraday calendar context.
    ///
    /// # Returns
    /// Semantic ticks in chronological order. Invalid dimensions or ranges yield
    /// an empty vector.
    ///
    /// # Example
    /// ```
    /// use rview_charts::{Chart, ChartOptions, LogicalRange};
    ///
    /// let chart = Chart::new(ChartOptions::default());
    /// let ticks = chart.time_ticks_with_spacing(
    ///     LogicalRange::new(0.0, 1.0).unwrap(),
    ///     6.0,
    ///     110.0,
    ///     false,
    /// );
    /// assert!(ticks.is_empty());
    /// ```
    ///
    /// # Good practices
    /// Pass a spacing derived from the widest measured candidate label plus the
    /// desired visual gap. Keep actual text measurement in the rendering host.
    #[must_use]
    pub fn time_ticks_with_spacing(
        &self,
        range: LogicalRange,
        bar_spacing: f64,
        minimum_tick_spacing: f64,
        intraday: bool,
    ) -> Vec<TimeTick> {
        let points = &self.time_points;
        if points.len() < 2
            || !range.from.is_finite()
            || !range.to.is_finite()
            || range.to <= range.from
            || !bar_spacing.is_finite()
            || bar_spacing <= 0.0
            || !minimum_tick_spacing.is_finite()
            || minimum_tick_spacing <= 0.0
        {
            return Vec::new();
        }
        let first = (range.from.floor().max(0.0) as usize).min(points.len() - 1);
        let last = (range.to.ceil().max(0.0) as usize).min(points.len() - 1);
        if last <= first {
            return Vec::new();
        }
        let Some(median_seconds_per_point) = median_seconds_per_point(points, first, last) else {
            return Vec::new();
        };
        let desired_points = (minimum_tick_spacing / bar_spacing).max(1.0);
        let interval = choose_interval(median_seconds_per_point * desired_points);
        let tick_indices =
            sampled_time_tick_indices(points, first, last, interval, median_seconds_per_point);
        let mut ticks = Vec::with_capacity(tick_indices.len());
        for index in tick_indices {
            let point = &points[index];
            let kind = time_tick_kind(points, index, interval, median_seconds_per_point)
                .expect("sampled time tick indices must remain valid candidates");
            let previous = index.checked_sub(1).and_then(|i| points.get(i));
            let label = self
                .options
                .time_tick_formatter
                .and_then(|formatter| {
                    formatter(point, interval.tick_mark_type(), self.options.locale)
                })
                .unwrap_or_else(|| {
                    if interval.tick_mark_type() == super::TimeTickMarkType::TimeWithSeconds {
                        hierarchical_label_with_seconds(point, previous, self.options.locale)
                    } else {
                        hierarchical_label(
                            point,
                            previous,
                            intraday,
                            self.options.locale,
                            self.options.date_format.as_deref(),
                        )
                    }
                });
            ticks.push(TimeTick {
                logical_index: index,
                time: point.clone(),
                label,
                kind,
            });
        }

        // A viewport narrower than one logical bar may contain no calendar
        // boundary at all. Keep one useful temporal reference instead of
        // leaving the axis blank; wider viewports remain boundary-driven.
        if ticks.is_empty() && range.to - range.from <= 1.0 {
            let index = (((range.from + range.to) * 0.5).round() as usize).clamp(first, last);
            let point = &points[index];
            let mark_type = interval.tick_mark_type();
            let label = self
                .options
                .time_tick_formatter
                .and_then(|formatter| formatter(point, mark_type, self.options.locale))
                .unwrap_or_else(|| {
                    if mark_type == super::TimeTickMarkType::TimeWithSeconds {
                        format_time_with_seconds(point)
                    } else {
                        format_time_label_for_locale(
                            point,
                            intraday,
                            self.options.locale,
                            self.options.date_format.as_deref(),
                        )
                    }
                });
            ticks.push(TimeTick {
                logical_index: index,
                time: point.clone(),
                label,
                kind: TimeTickKind::ViewportFallback,
            });
        }
        ticks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChartOptions, LineData, SeriesData, SeriesKind};

    #[test]
    fn calendar_intervals_align_to_iso_weeks_and_calendar_months() {
        let sunday = Time::String("1970-01-04".into()).unix_seconds().unwrap();
        let monday = Time::String("1970-01-05".into()).unix_seconds().unwrap();
        let next_monday = Time::String("1970-01-12".into()).unix_seconds().unwrap();

        assert_eq!(
            Interval::Weeks(1).bucket(sunday),
            Interval::Weeks(1).bucket(monday) - 1
        );
        assert_eq!(
            Interval::Weeks(2).bucket(sunday),
            Interval::Weeks(2).bucket(monday)
        );
        assert_ne!(
            Interval::Weeks(2).bucket(monday),
            Interval::Weeks(2).bucket(next_monday)
        );

        let january_1 = Time::String("2024-01-01".into()).unix_seconds().unwrap();
        let march_31 = Time::String("2024-03-31".into()).unix_seconds().unwrap();
        let april_1 = Time::String("2024-04-01".into()).unix_seconds().unwrap();
        assert_eq!(
            Interval::Months(3).bucket(january_1),
            Interval::Months(3).bucket(march_31)
        );
        assert_ne!(
            Interval::Months(3).bucket(march_31),
            Interval::Months(3).bucket(april_1)
        );
    }

    #[test]
    fn two_week_buckets_keep_their_epoch_anchor_across_calendar_years() {
        let dates = [
            ("2024-12-23", "2024-12-30"),
            ("2024-12-30", "2025-01-06"),
            ("2025-01-06", "2025-01-13"),
        ];

        for (previous_date, current_date) in dates {
            let previous = Time::String(previous_date.into()).unix_seconds().unwrap();
            let current = Time::String(current_date.into()).unix_seconds().unwrap();
            assert_eq!(current - previous, 7 * 86_400);
            assert_eq!(
                Interval::Weeks(1).bucket(current) - Interval::Weeks(1).bucket(previous),
                1
            );
        }

        let dec_23 = Time::String("2024-12-23".into()).unix_seconds().unwrap();
        let dec_30 = Time::String("2024-12-30".into()).unix_seconds().unwrap();
        let jan_6 = Time::String("2025-01-06".into()).unix_seconds().unwrap();
        let jan_13 = Time::String("2025-01-13".into()).unix_seconds().unwrap();

        assert_ne!(
            Interval::Weeks(2).bucket(dec_23),
            Interval::Weeks(2).bucket(dec_30)
        );
        assert_eq!(
            Interval::Weeks(2).bucket(dec_30),
            Interval::Weeks(2).bucket(jan_6)
        );
        assert_ne!(
            Interval::Weeks(2).bucket(jan_6),
            Interval::Weeks(2).bucket(jan_13)
        );
        assert!(Interval::Weeks(2).starts_bucket(dec_30));
        assert!(!Interval::Weeks(2).starts_bucket(jan_6));
        assert!(Interval::Weeks(2).starts_bucket(jan_13));
    }

    #[test]
    fn sparse_points_receive_the_first_available_tick_after_weekly_boundaries() {
        let cases = [
            (Interval::Weeks(1), "2024-12-24", "2024-12-30"),
            (Interval::Weeks(2), "2025-01-06", "2025-01-20"),
        ];

        for (interval, previous_date, current_date) in cases {
            let points = [
                Time::String(previous_date.into()),
                Time::String(current_date.into()),
            ];
            assert_eq!(
                time_tick_kind(&points, 0, interval, 86_400.0),
                None,
                "the initial point is not necessarily a calendar boundary"
            );
            assert_eq!(
                time_tick_kind(&points, 1, interval, 86_400.0),
                Some(TimeTickKind::CalendarBoundary),
                "the first available point after a long gap must retain the crossed boundary"
            );
        }

        let first_inside_bucket = [Time::String("2025-01-07".into())];
        assert_eq!(
            time_tick_kind(&first_inside_bucket, 0, Interval::Weeks(2), 86_400.0),
            None,
            "a series beginning inside a two-week bucket must not invent its boundary"
        );
    }

    #[test]
    fn first_mid_period_point_is_not_mislabeled_as_a_calendar_boundary() {
        let cases = [
            (Interval::Weeks(1), "2024-01-03", "2024-01-08"),
            (Interval::Months(1), "2024-01-15", "2024-02-01"),
            (Interval::Months(3), "2024-02-15", "2024-04-01"),
            (Interval::Years(1), "2024-06-15", "2025-01-01"),
        ];

        for (interval, first_date, boundary_date) in cases {
            let first = Time::String(first_date.into());
            let boundary = Time::String(boundary_date.into());
            let points = [first.clone(), boundary.clone()];
            assert_eq!(
                time_tick_kind(&points, 0, interval, 86_400.0),
                None,
                "the first point inside {interval:?} must not invent a boundary"
            );
            assert_eq!(
                time_tick_kind(&points, 1, interval, 86_400.0),
                Some(TimeTickKind::CalendarBoundary),
                "the first available point in the next {interval:?} must carry the boundary"
            );
        }
    }

    #[test]
    fn sparse_monthly_and_quarterly_histories_keep_calendar_boundaries() {
        let cases = [
            (Interval::Months(1), "2024-01-15", "2024-05-15"),
            (Interval::Months(3), "2024-02-15", "2024-05-15"),
            (Interval::Months(3), "2024-12-15", "2025-04-15"),
        ];

        for (interval, previous_date, current_date) in cases {
            let points = [
                Time::String(previous_date.into()),
                Time::String(current_date.into()),
            ];
            assert_eq!(
                time_tick_kind(&points, 0, interval, 86_400.0),
                None,
                "the initial mid-period point must not invent a {interval:?} boundary"
            );
            assert_eq!(
                time_tick_kind(&points, 1, interval, 86_400.0),
                Some(TimeTickKind::CalendarBoundary),
                "the first available point after a long gap must retain the {interval:?} boundary"
            );
        }

        let first_inside_month = [Time::String("2025-05-15".into())];
        assert_eq!(
            time_tick_kind(&first_inside_month, 0, Interval::Months(1), 86_400.0),
            None
        );

        let first_inside_quarter = [Time::String("2025-05-15".into())];
        assert_eq!(
            time_tick_kind(&first_inside_quarter, 0, Interval::Months(3), 86_400.0),
            None
        );

        let first_day_of_quarter = [Time::String("2025-04-01".into())];
        assert_eq!(
            time_tick_kind(&first_day_of_quarter, 0, Interval::Months(3), 86_400.0),
            Some(TimeTickKind::CalendarBoundary)
        );
    }

    #[test]
    fn sparse_half_year_and_yearly_histories_keep_calendar_boundaries() {
        let cases = [
            (Interval::Months(6), "2024-03-15", "2024-10-15"),
            (Interval::Months(6), "2024-10-15", "2025-04-15"),
            (Interval::Years(1), "2024-06-15", "2025-06-15"),
            (Interval::Years(1), "2024-06-15", "2025-02-15"),
            (Interval::Years(2), "2022-06-15", "2024-06-15"),
        ];

        for (interval, previous_date, current_date) in cases {
            let points = [
                Time::String(previous_date.into()),
                Time::String(current_date.into()),
            ];
            assert_eq!(
                time_tick_kind(&points, 0, interval, 86_400.0),
                None,
                "the initial mid-period point must not invent a {interval:?} boundary"
            );
            assert_eq!(
                time_tick_kind(&points, 1, interval, 86_400.0),
                Some(TimeTickKind::CalendarBoundary),
                "the first available point after a long gap must retain the {interval:?} boundary"
            );
        }

        for (interval, date) in [
            (Interval::Months(6), "2025-07-01"),
            (Interval::Years(1), "2025-01-01"),
            (Interval::Years(2), "2026-01-01"),
        ] {
            let first_boundary = [Time::String(date.into())];
            assert_eq!(
                time_tick_kind(&first_boundary, 0, interval, 86_400.0),
                Some(TimeTickKind::CalendarBoundary),
                "an initial point exactly at {interval:?} boundary must be marked"
            );
        }

        for (interval, date) in [
            (Interval::Months(6), "2025-05-15"),
            (Interval::Years(1), "2025-06-15"),
            (Interval::Years(2), "2025-06-15"),
        ] {
            let first_inside_period = [Time::String(date.into())];
            assert_eq!(
                time_tick_kind(&first_inside_period, 0, interval, 86_400.0),
                None,
                "an initial point inside {interval:?} must not invent its boundary"
            );
        }
    }

    #[test]
    fn multi_year_buckets_keep_calendar_anchors_across_decades_and_centuries() {
        let cases = [
            (Interval::Years(5), "2024-06-15", "2025-06-15", "2025-01-01"),
            (
                Interval::Years(10),
                "1999-06-15",
                "2001-06-15",
                "2000-01-01",
            ),
            (
                Interval::Years(20),
                "1985-06-15",
                "2001-06-15",
                "2000-01-01",
            ),
            (
                Interval::Years(50),
                "1975-06-15",
                "2001-06-15",
                "2000-01-01",
            ),
            (
                Interval::Years(100),
                "1975-06-15",
                "2001-06-15",
                "2000-01-01",
            ),
        ];

        for (interval, previous_date, current_date, boundary_date) in cases {
            let previous = Time::String(previous_date.into()).unix_seconds().unwrap();
            let current = Time::String(current_date.into()).unix_seconds().unwrap();
            let boundary = Time::String(boundary_date.into()).unix_seconds().unwrap();

            assert_ne!(
                interval.bucket(previous),
                interval.bucket(current),
                "{interval:?} must advance when crossing its calendar anchor"
            );
            assert!(interval.starts_bucket(boundary));

            let points = [
                Time::String(previous_date.into()),
                Time::String(current_date.into()),
            ];
            assert_eq!(
                time_tick_kind(&points, 0, interval, 86_400.0),
                None,
                "the initial point inside {interval:?} must not invent a boundary"
            );
            assert_eq!(
                time_tick_kind(&points, 1, interval, 86_400.0),
                Some(TimeTickKind::CalendarBoundary),
                "the first available point after a multi-year gap must retain the boundary"
            );

            let label = hierarchical_label(
                &Time::String(boundary_date.into()),
                Some(&Time::String(previous_date.into())),
                false,
                super::super::ChartLocale::EnUs,
                None,
            );
            assert_eq!(label, boundary_date[..4]);
        }

        let leap_day_before_decade = Time::String("1996-02-29".into()).unix_seconds().unwrap();
        let year_boundary = Time::String("2000-01-01".into()).unix_seconds().unwrap();
        assert_eq!(
            Interval::Years(10).bucket(leap_day_before_decade),
            Interval::Years(10).bucket(year_boundary) - 1
        );
        assert!(Interval::Years(10).starts_bucket(year_boundary));
    }

    #[test]
    fn long_histories_select_calendar_intervals_up_to_one_hundred_years() {
        const YEAR: f64 = 31_556_952.0;

        let cases = [
            (50.0 * YEAR, Interval::Years(50)),
            (50.0 * YEAR + 1.0, Interval::Years(100)),
            (100.0 * YEAR, Interval::Years(100)),
            (100.0 * YEAR + 1.0, Interval::Years(100)),
            (200.0 * YEAR, Interval::Years(100)),
            (10_000.0 * YEAR, Interval::Years(100)),
        ];

        for (target_seconds, expected) in cases {
            assert_eq!(choose_interval(target_seconds), expected);
        }
    }

    #[test]
    fn weekly_ticks_attach_to_the_first_available_point_after_weekends() {
        assert_eq!(choose_interval(7.0 * 86_400.0), Interval::Weeks(1));

        let mut chart = super::super::Chart::new(ChartOptions::default());
        let series = chart.add_series(SeriesKind::Line);
        let data = (2..=50)
            .filter(|day| day % 7 < 5)
            .map(|day| {
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(1_704_067_200 + day * 86_400),
                    value: day as f64,
                })
            })
            .collect();
        chart.set_data(series, data).unwrap();

        let range = LogicalRange::new(0.0, chart.time_points.len() as f64 - 1.0).unwrap();
        let ticks = chart.time_ticks(range, 80.0 / 6.99, false);
        assert!(!ticks.is_empty());
        assert_eq!(ticks[0].logical_index, 3);
        for tick in ticks {
            let timestamp = time_to_seconds(&tick.time).unwrap();
            let days = timestamp.div_euclid(86_400);
            assert_eq!((days + 3).rem_euclid(7), 0);
        }
    }

    #[test]
    fn wider_measured_label_spacing_selects_a_coarser_time_interval() {
        let mut chart = super::super::Chart::new(ChartOptions::default());
        let series = chart.add_series(SeriesKind::Line);
        chart
            .set_data(
                series,
                (0..=1_000)
                    .map(|second| {
                        SeriesData::Line(LineData {
                            time: Time::UtcTimestamp(second),
                            value: second as f64,
                        })
                    })
                    .collect(),
            )
            .unwrap();

        let range = LogicalRange::new(0.0, 1_000.0).unwrap();
        let default_ticks = chart.time_ticks(range, 5.0, true);
        let spaced_ticks = chart.time_ticks_with_spacing(range, 5.0, 160.0, true);

        assert!(spaced_ticks.len() < default_ticks.len());
        assert!(
            spaced_ticks
                .windows(2)
                .all(|pair| pair[1].logical_index - pair[0].logical_index >= 30)
        );
        assert!(
            chart
                .time_ticks_with_spacing(range, 5.0, 0.0, true)
                .is_empty()
        );
    }

    #[test]
    fn median_interval_ignores_large_gaps_in_sparse_histories() {
        let points: Vec<_> = [0, 1, 2, 3, 4, 5, 86_405]
            .into_iter()
            .map(Time::UtcTimestamp)
            .collect();

        assert_eq!(median_seconds_per_point(&points, 0, 6), Some(1.0));

        // With only two intervals, averaging the middle pair would turn this
        // one-second cadence plus a full-day gap into a 12-hour estimate.
        let short_history: Vec<_> = [0, 1, 86_401].into_iter().map(Time::UtcTimestamp).collect();
        assert_eq!(median_seconds_per_point(&short_history, 0, 2), Some(1.0));
        assert_eq!(choose_interval(16.0), Interval::Seconds(20));
    }

    #[test]
    fn tick_limit_samples_the_entire_viewport_and_preserves_both_ends() {
        let points: Vec<_> = (0..1_000).map(Time::UtcTimestamp).collect();
        let indices = sampled_time_tick_indices(&points, 0, 999, Interval::Seconds(1), 1.0);

        assert_eq!(indices.len(), 256);
        assert_eq!(indices.first(), Some(&0));
        assert_eq!(indices.last(), Some(&999));
        assert!(indices.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(indices.windows(2).all(|pair| {
            let distance = pair[1] - pair[0];
            (3..=4).contains(&distance)
        }));
    }

    #[test]
    fn single_remaining_tick_is_sampled_from_the_middle_of_its_priority() {
        let points: Vec<_> = [0, 60, 120, 360, 420, 660, 720, 960, 1_020]
            .into_iter()
            .map(Time::UtcTimestamp)
            .collect();

        let selected = sample_tick_kind(
            &points,
            0,
            points.len() - 1,
            Interval::Seconds(3_600),
            60.0,
            TimeTickKind::SessionStart,
            1,
        );

        assert_eq!(selected, vec![5]);
    }

    #[test]
    fn tick_sampling_preserves_calendar_boundaries_before_session_starts() {
        let mut timestamp = 0_i64;
        let points: Vec<_> = (0..2_500)
            .map(|index| {
                if index > 0 {
                    timestamp += 60;
                    if index % 7 == 0 {
                        timestamp += 600;
                    }
                }
                Time::UtcTimestamp(timestamp)
            })
            .collect();

        let interval = Interval::Seconds(3_600);
        let indices = sampled_time_tick_indices(&points, 0, 2_499, interval, 60.0);
        let calendar_indices: Vec<_> = (0..2_500)
            .filter(|&index| {
                time_tick_kind(&points, index, interval, 60.0)
                    == Some(TimeTickKind::CalendarBoundary)
            })
            .collect();
        let session_indices: Vec<_> = indices
            .iter()
            .copied()
            .filter(|&index| {
                time_tick_kind(&points, index, interval, 60.0) == Some(TimeTickKind::SessionStart)
            })
            .collect();

        assert!(!calendar_indices.is_empty());
        assert!(calendar_indices.len() < 256);
        assert!(calendar_indices.iter().all(|index| indices.contains(index)));
        assert_eq!(indices.len(), 256);
        assert_eq!(session_indices.len(), 256 - calendar_indices.len());
        assert!(indices.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn session_gaps_receive_ticks_even_without_a_calendar_boundary() {
        let mut chart = super::super::Chart::new(ChartOptions::default());
        let series = chart.add_series(SeriesKind::Line);
        chart
            .set_data(
                series,
                [0, 60, 120, 360, 420]
                    .into_iter()
                    .map(|timestamp| {
                        SeriesData::Line(LineData {
                            time: Time::UtcTimestamp(timestamp),
                            value: timestamp as f64,
                        })
                    })
                    .collect(),
            )
            .unwrap();

        let ticks = chart.time_ticks(LogicalRange::new(0.0, 4.0).unwrap(), 10.0, true);
        assert!(ticks.iter().any(|tick| tick.logical_index == 0));
        let session_start = ticks
            .iter()
            .find(|tick| tick.logical_index == 3)
            .expect("the first point after the session gap should be marked");
        assert_eq!(session_start.label, "00:06");
        assert_eq!(session_start.kind, TimeTickKind::SessionStart);
    }

    #[test]
    fn intraday_ticks_use_second_granularity_for_dense_data() {
        assert_eq!(choose_interval(1.0), Interval::Seconds(1));
        assert_eq!(choose_interval(4.0), Interval::Seconds(5));
        assert_eq!(choose_interval(16.0), Interval::Seconds(20));
        assert_eq!(
            Interval::Seconds(15).tick_mark_type(),
            super::super::TimeTickMarkType::TimeWithSeconds
        );
        assert_eq!(
            Interval::Seconds(60).tick_mark_type(),
            super::super::TimeTickMarkType::Time
        );

        let mut chart = super::super::Chart::new(ChartOptions::default());
        let series = chart.add_series(SeriesKind::Line);
        chart
            .set_data(
                series,
                (0..121)
                    .map(|second| {
                        SeriesData::Line(LineData {
                            time: Time::UtcTimestamp(1_704_067_200 + second),
                            value: second as f64,
                        })
                    })
                    .collect(),
            )
            .unwrap();

        let ticks = chart.time_ticks(LogicalRange::new(0.0, 120.0).unwrap(), 5.0, true);
        assert!(!ticks.is_empty());
        assert_eq!(ticks.first().map(|tick| tick.label.as_str()), Some("2024"));
        assert!(ticks.iter().skip(1).all(|tick| tick.label.len() == 8));
        assert!(ticks.iter().any(|tick| tick.label.ends_with(":20")));
    }

    #[test]
    fn first_timeline_point_is_ticked_only_when_it_starts_an_interval() {
        let build_chart = |offset: i64| {
            let mut chart = super::super::Chart::new(ChartOptions::default());
            let series = chart.add_series(SeriesKind::Line);
            chart
                .set_data(
                    series,
                    (0..121)
                        .map(|second| {
                            SeriesData::Line(LineData {
                                time: Time::UtcTimestamp(offset + second),
                                value: second as f64,
                            })
                        })
                        .collect(),
                )
                .unwrap();
            chart
        };

        let boundary_chart = build_chart(0);
        let boundary_ticks =
            boundary_chart.time_ticks(LogicalRange::new(0.0, 120.0).unwrap(), 5.0, true);
        assert_eq!(
            boundary_ticks.first().map(|tick| tick.logical_index),
            Some(0)
        );
        assert_eq!(
            boundary_ticks.first().map(|tick| tick.label.as_str()),
            Some("1970")
        );

        let offset_chart = build_chart(3);
        let offset_ticks =
            offset_chart.time_ticks(LogicalRange::new(0.0, 120.0).unwrap(), 5.0, true);
        assert!(offset_ticks.iter().all(|tick| tick.logical_index != 0));
        assert!(offset_ticks.iter().any(|tick| tick.logical_index == 17));
    }

    #[test]
    fn second_granularity_ticks_restore_date_context_after_session_gaps() {
        let mut chart = super::super::Chart::new(ChartOptions::default());
        let series = chart.add_series(SeriesKind::Line);
        let timestamps = (0..=60).chain(86_400..=86_460);
        let data = timestamps
            .map(|second| {
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(1_704_067_200 + second),
                    value: second as f64,
                })
            })
            .collect();
        chart.set_data(series, data).unwrap();

        let ticks = chart.time_ticks(LogicalRange::new(0.0, 121.0).unwrap(), 5.0, true);
        let next_session_tick = ticks
            .iter()
            .find(|tick| tick.logical_index == 61)
            .expect("the first point after the session gap should receive a tick");
        assert_eq!(next_session_tick.label, "Jan 02");
        assert_eq!(next_session_tick.kind, TimeTickKind::CalendarBoundary);

        let next_intraday_tick = ticks
            .iter()
            .find(|tick| tick.logical_index == 81)
            .expect("the next intraday bucket should receive a tick");
        assert_eq!(next_intraday_tick.label, "00:00:20");
    }

    #[test]
    fn narrow_viewport_keeps_one_temporal_reference_without_a_calendar_boundary() {
        let mut chart = super::super::Chart::new(ChartOptions::default());
        let series = chart.add_series(SeriesKind::Line);
        chart
            .set_data(
                series,
                (10..13)
                    .map(|day| {
                        SeriesData::Line(LineData {
                            time: Time::String(format!("2024-01-{day:02}")),
                            value: day as f64,
                        })
                    })
                    .collect(),
            )
            .unwrap();

        let narrow_ticks = chart.time_ticks(LogicalRange::new(0.1, 0.9).unwrap(), 10.0, false);
        assert_eq!(narrow_ticks.len(), 1);
        assert_eq!(narrow_ticks[0].logical_index, 1);
        assert_eq!(narrow_ticks[0].label, "01/11/2024");
        assert_eq!(narrow_ticks[0].kind, TimeTickKind::ViewportFallback);

        // The fallback is deliberately limited to sub-bar viewports.
        assert!(
            chart
                .time_ticks(LogicalRange::new(0.1, 1.9).unwrap(), 10.0, false)
                .is_empty()
        );
    }

    #[test]
    fn narrow_viewport_fallback_respects_custom_tick_formatter() {
        let mut chart = super::super::Chart::new(ChartOptions {
            locale: super::super::ChartLocale::EsAr,
            time_tick_formatter: Some(custom_tick_formatter),
            ..ChartOptions::default()
        });
        let series = chart.add_series(SeriesKind::Line);
        chart
            .set_data(
                series,
                (10..13)
                    .map(|day| {
                        SeriesData::Line(LineData {
                            time: Time::String(format!("2024-01-{day:02}")),
                            value: day as f64,
                        })
                    })
                    .collect(),
            )
            .unwrap();

        let ticks = chart.time_ticks(LogicalRange::new(0.1, 0.9).unwrap(), 10.0, false);
        assert_eq!(ticks.len(), 1);
        assert_eq!(ticks[0].label, "EsAr:DayOfMonth");
    }

    #[test]
    fn ticks_follow_calendar_boundaries_and_sparse_points() {
        let mut chart = super::super::Chart::new(ChartOptions::default());
        let id = chart.add_series(SeriesKind::Line);
        let points = (0..181)
            .map(|day| {
                let timestamp = 1_704_067_200 + day * 86_400;
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(timestamp),
                    value: day as f64,
                })
            })
            .collect();
        chart.set_data(id, points).unwrap();
        let ticks = chart.time_ticks(LogicalRange::new(0.0, 180.0).unwrap(), 2.0, false);
        assert!(!ticks.is_empty());
        for tick in &ticks {
            assert!(tick.logical_index < 181);
            assert!(!tick.label.is_empty());
            let Time::UtcTimestamp(timestamp) = &tick.time else {
                panic!("expected UTC timestamp");
            };
            let (year, month, day) = civil_date_from_days(timestamp.div_euclid(86_400));
            assert_eq!(day, 1);
            assert_eq!((month - 1) % 3, 0);
            assert!((2024..=2025).contains(&year));
        }
    }

    fn custom_crosshair_time_formatter(_: &Time) -> String {
        String::from("crosshair-only")
    }

    fn custom_tick_formatter(
        _: &Time,
        mark_type: super::super::TimeTickMarkType,
        locale: super::super::ChartLocale,
    ) -> Option<String> {
        Some(format!("{locale:?}:{mark_type:?}"))
    }

    fn fallback_tick_formatter(
        _: &Time,
        _: super::super::TimeTickMarkType,
        _: super::super::ChartLocale,
    ) -> Option<String> {
        None
    }

    #[test]
    fn custom_tick_formatter_receives_granularity_and_can_fall_back() {
        let mut custom_chart = super::super::Chart::new(ChartOptions {
            locale: super::super::ChartLocale::EsAr,
            time_tick_formatter: Some(custom_tick_formatter),
            ..ChartOptions::default()
        });
        let mut fallback_chart = super::super::Chart::new(ChartOptions {
            time_tick_formatter: Some(fallback_tick_formatter),
            ..ChartOptions::default()
        });
        let custom_series = custom_chart.add_series(SeriesKind::Line);
        let fallback_series = fallback_chart.add_series(SeriesKind::Line);
        let points: Vec<_> = (0..181)
            .map(|day| {
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(1_704_067_200 + day * 86_400),
                    value: day as f64,
                })
            })
            .collect();
        custom_chart
            .set_data(custom_series, points.clone())
            .unwrap();
        fallback_chart.set_data(fallback_series, points).unwrap();

        let range = LogicalRange::new(0.0, 180.0).unwrap();
        let custom_ticks = custom_chart.time_ticks(range, 2.0, false);
        let fallback_ticks = fallback_chart.time_ticks(range, 2.0, false);

        assert!(!custom_ticks.is_empty());
        assert!(custom_ticks.iter().all(|tick| tick.label == "EsAr:Month"));
        assert_eq!(fallback_ticks, {
            let mut default_chart = super::super::Chart::new(ChartOptions::default());
            let series = default_chart.add_series(SeriesKind::Line);
            default_chart
                .set_data(
                    series,
                    (0..181)
                        .map(|day| {
                            SeriesData::Line(LineData {
                                time: Time::UtcTimestamp(1_704_067_200 + day * 86_400),
                                value: day as f64,
                            })
                        })
                        .collect(),
                )
                .unwrap();
            default_chart.time_ticks(range, 2.0, false)
        });
    }

    #[test]
    fn configured_date_pattern_formats_axis_ticks_without_overriding_crosshair_scope() {
        let mut chart = super::super::Chart::new(ChartOptions {
            locale: super::super::ChartLocale::EsAr,
            date_format: Some(String::from("MMMM yyyy")),
            time_formatter: Some(custom_crosshair_time_formatter),
            ..ChartOptions::default()
        });
        let series = chart.add_series(SeriesKind::Line);
        let points = (0..181)
            .map(|day| {
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(1_704_067_200 + day * 86_400),
                    value: day as f64,
                })
            })
            .collect();
        chart.set_data(series, points).unwrap();

        let ticks = chart.time_ticks(LogicalRange::new(0.0, 180.0).unwrap(), 2.0, false);
        assert!(!ticks.is_empty());
        assert!(
            ticks
                .iter()
                .all(|tick| tick.label.contains("2024") || tick.label.contains("2025"))
        );
        assert!(ticks.iter().any(|tick| tick.label.contains("abril")));
        assert!(ticks.iter().all(|tick| tick.label != "crosshair-only"));
        assert_eq!(
            chart.format_time_label(&Time::UtcTimestamp(1_704_067_200), false),
            "crosshair-only"
        );
    }

    #[test]
    fn calendar_buckets_remain_ordered_at_signed_timestamp_extremes() {
        let intervals = [
            Interval::Seconds(1),
            Interval::Days(2),
            Interval::Weeks(2),
            Interval::Months(3),
            Interval::Years(5),
        ];

        let minimum_days = i64::MIN.div_euclid(86_400);
        let maximum_days = i64::MAX.div_euclid(86_400);
        let minimum_date = civil_date_from_days(minimum_days);
        let maximum_date = civil_date_from_days(maximum_days);
        assert!(minimum_date < maximum_date);

        for interval in intervals {
            assert!(interval.bucket(i64::MIN) < interval.bucket(i64::MAX));
            assert!(!interval.starts_bucket(i64::MIN));
            assert_eq!(
                interval.starts_bucket(i64::MAX),
                interval.bucket(i64::MAX - 1) != interval.bucket(i64::MAX)
            );
        }
    }

    #[test]
    fn time_ticks_handle_the_full_signed_timestamp_range_without_overflow() {
        let mut chart = super::super::Chart::new(ChartOptions::default());
        let series = chart.add_series(SeriesKind::Line);
        chart
            .set_data(
                series,
                [i64::MIN, i64::MAX]
                    .into_iter()
                    .map(|timestamp| {
                        SeriesData::Line(LineData {
                            time: Time::UtcTimestamp(timestamp),
                            value: 1.0,
                        })
                    })
                    .collect(),
            )
            .unwrap();

        let ticks = chart.time_ticks(LogicalRange::new(0.0, 1.0).unwrap(), 2.0, false);
        assert!(ticks.len() <= 256);
    }

    #[test]
    fn crosshair_formatting_handles_epoch_leap_days_and_intraday_values() {
        assert_eq!(
            format_time_label(&Time::UtcTimestamp(0), false),
            "1970-01-01"
        );
        assert_eq!(
            format_time_label(&Time::UtcTimestamp(-1), false),
            "1969-12-31"
        );
        assert_eq!(
            format_time_label(&Time::UtcTimestamp(1_709_164_800), false),
            "2024-02-29"
        );
        assert_eq!(
            format_time_label(&Time::UtcTimestamp(1_735_689_600), true),
            "00:00"
        );
        assert_eq!(
            format_time_label(
                &Time::BusinessDay(crate::time::BusinessDay::new(2024, 2, 29).unwrap()),
                false
            ),
            "2024-02-29"
        );
        assert_eq!(
            format_time_label(&Time::String("2024-12-31".into()), false),
            "2024-12-31"
        );
    }

    #[test]
    fn hierarchical_labels_add_month_and_year_context() {
        let jan_31 = Time::UtcTimestamp(1_706_659_200);
        let feb_1 = Time::UtcTimestamp(1_706_745_600);
        let feb_1_later = Time::UtcTimestamp(1_706_749_200);
        assert_eq!(
            hierarchical_label(&jan_31, None, true, super::super::ChartLocale::EnUs, None),
            "2024"
        );
        assert_eq!(
            hierarchical_label(
                &feb_1,
                Some(&jan_31),
                true,
                super::super::ChartLocale::EnUs,
                None
            ),
            "Feb"
        );
        assert_eq!(
            hierarchical_label(
                &feb_1_later,
                Some(&feb_1),
                true,
                super::super::ChartLocale::EnUs,
                None
            ),
            "01:00"
        );
        assert_eq!(
            format_time_label_for_locale(
                &Time::UtcTimestamp(1_709_164_800),
                false,
                super::super::ChartLocale::EsAr,
                None
            ),
            "29/02/2024"
        );
        assert_eq!(
            hierarchical_label(
                &feb_1,
                Some(&jan_31),
                false,
                super::super::ChartLocale::EsAr,
                Some("dd MMMM yyyy")
            ),
            "01 febrero 2024"
        );
        assert_eq!(
            format_time_label_for_locale(
                &Time::UtcTimestamp(1_709_164_800),
                false,
                super::super::ChartLocale::EnUs,
                None
            ),
            "02/29/2024"
        );
    }

    #[test]
    fn hierarchical_labels_restore_year_context_across_sparse_calendar_intervals() {
        let cases = [
            // A two-week boundary can cross the calendar year even though the
            // preceding available point is more than one week earlier.
            ("2024-12-23", "2025-01-06"),
            // Quarter and half-year boundaries must still expose the new year.
            ("2024-12-31", "2025-01-01"),
            // Sparse multi-decade and century-scale histories retain the
            // calendar year of the first available point in the new bucket.
            ("1975-06-15", "2001-06-15"),
            ("1949-06-15", "1950-06-15"),
            ("1899-06-15", "1900-06-15"),
        ];

        for (previous_date, current_date) in cases {
            let previous = Time::String(previous_date.into());
            let current = Time::String(current_date.into());
            assert_eq!(
                hierarchical_label(
                    &current,
                    Some(&previous),
                    false,
                    super::super::ChartLocale::EnUs,
                    None,
                ),
                &current_date[..4],
                "year context must be restored for {previous_date} -> {current_date}"
            );
            assert_eq!(
                hierarchical_label(
                    &current,
                    Some(&previous),
                    true,
                    super::super::ChartLocale::EsAr,
                    None,
                ),
                &current_date[..4],
                "intraday labels must restore year context for {previous_date} -> {current_date}"
            );
        }

        let previous = Time::String("2024-06-30".into());
        let current = Time::String("2024-07-01".into());
        assert_eq!(
            hierarchical_label(
                &current,
                Some(&previous),
                false,
                super::super::ChartLocale::EsAr,
                None,
            ),
            "jul",
            "a half-year boundary inside the same year should retain month context"
        );
    }

    #[test]
    fn weekly_labels_follow_calendar_year_not_iso_week_year() {
        let cases = [
            // 2024-12-30 belongs to ISO week-year 2025, but remains a
            // December 2024 calendar date.
            ("2024-12-23", "2024-12-30", "30"),
            // 2021-01-01 belongs to ISO week-year 2020, but is calendar 2021.
            ("2020-12-28", "2021-01-01", "2021"),
            // The next Monday remains in calendar year 2021.
            ("2021-01-01", "2021-01-04", "4"),
            // The first Monday of 2025 belongs to ISO week-year 2025 too.
            ("2024-12-30", "2025-01-06", "2025"),
        ];

        for (previous_date, current_date, expected) in cases {
            let previous = Time::String(previous_date.into());
            let current = Time::String(current_date.into());
            assert_eq!(
                hierarchical_label(
                    &current,
                    Some(&previous),
                    false,
                    super::super::ChartLocale::EnUs,
                    None,
                ),
                expected,
                "calendar label for {previous_date} -> {current_date}"
            );
        }
    }

    #[test]
    fn invalid_calendar_strings_are_not_converted() {
        assert_eq!(time_to_seconds(&Time::String("2024-02-30".into())), None);
    }
}
