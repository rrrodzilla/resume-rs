//! Months, lengths of time and periods. All arithmetic is in whole months.

use std::fmt;

const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A calendar month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Month(u32);

impl Month {
    /// The month `month` (1 to 12) of `year` (1900 to 2199), if it exists.
    #[must_use]
    pub const fn new(year: u32, month: u32) -> Option<Self> {
        if year < 1900 || year > 2199 || month < 1 || month > 12 {
            return None;
        }
        Some(Self(year * 12 + month - 1))
    }

    /// The month with the given ordinal, the inverse of [`Month::ordinal`].
    #[must_use]
    pub const fn from_ordinal(ordinal: u32) -> Self {
        Self(ordinal)
    }

    /// Months since year zero.
    #[must_use]
    pub const fn ordinal(self) -> u32 {
        self.0
    }

    /// The following month.
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0 + 1)
    }

    /// The preceding month.
    #[must_use]
    pub const fn previous(self) -> Self {
        Self(self.0.saturating_sub(1))
    }

    /// The month as `YYYY-MM`.
    #[must_use]
    pub fn iso(self) -> String {
        format!("{}-{:02}", self.0 / 12, self.0 % 12 + 1)
    }
}

impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = MONTH_NAMES
            .iter()
            .zip(0u32..)
            .find_map(|(name, index)| (index == self.0 % 12).then_some(*name))
            .unwrap_or_default();
        write!(f, "{name} {}", self.0 / 12)
    }
}

/// A length of time in whole months.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Tenure(u32);

impl Tenure {
    /// A length of `months` months.
    #[must_use]
    pub const fn from_months(months: u32) -> Self {
        Self(months)
    }

    /// A length of `years` years, unless that overflows.
    #[must_use]
    pub const fn from_years(years: u32) -> Option<Self> {
        match years.checked_mul(12) {
            Some(months) => Some(Self(months)),
            None => None,
        }
    }

    /// The length in months.
    #[must_use]
    pub const fn months(self) -> u32 {
        self.0
    }

    /// Whole years, rounded down.
    #[must_use]
    pub const fn whole_years(self) -> u32 {
        self.0 / 12
    }
}

impl fmt::Display for Tenure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = |n: u32, name: &str| format!("{n} {name}{}", if n == 1 { "" } else { "s" });
        match (self.0 / 12, self.0 % 12) {
            (0, months) => f.write_str(&unit(months, "month")),
            (years, 0) => f.write_str(&unit(years, "year")),
            (years, months) => {
                write!(f, "{} {}", unit(years, "year"), unit(months, "month"))
            }
        }
    }
}

/// A half-open run of months, from `start` up to but excluding `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Interval {
    /// First month included.
    pub start: Month,
    /// First month excluded.
    pub end: Month,
}

impl Interval {
    /// Whether no month is included.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }

    /// The number of months included.
    #[must_use]
    pub fn tenure(self) -> Tenure {
        Tenure(self.end.0.saturating_sub(self.start.0))
    }

    /// The months in both intervals.
    #[must_use]
    pub fn intersection(self, other: Self) -> Self {
        Self {
            start: self.start.max(other.start),
            end: self.end.min(other.end),
        }
    }

    /// Whether the intervals share a month.
    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        !self.intersection(other).is_empty()
    }

    /// Whether every month of `other` is in this interval.
    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.start <= other.start && other.end <= self.end
    }
}

impl fmt::Display for Interval {
    /// First and last included months, as in "Sep 2020 to Jul 2021".
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let last = self.end.previous();
        if last <= self.start {
            write!(f, "{}", self.start)
        } else {
            write!(f, "{} to {last}", self.start)
        }
    }
}

/// When something happened, and whether it is still happening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Period {
    /// The months covered, for arithmetic.
    pub interval: Interval,
    /// The end month as written, for readers. Someone who left in August writes
    /// `..2021-08`: August is not counted, but it is when they left.
    pub until: Month,
    /// Whether the source said `present`.
    pub ongoing: bool,
}

impl fmt::Display for Period {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ongoing {
            write!(f, "{} to Present", self.interval.start)
        } else {
            write!(f, "{}", self.interval.start)?;
            if self.until > self.interval.start {
                write!(f, " to {}", self.until)?;
            }
            Ok(())
        }
    }
}
