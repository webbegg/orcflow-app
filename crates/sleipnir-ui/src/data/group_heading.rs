//! GroupHeading: the faint label over a group of rows ("Today", "Pinned"), and
//! [`relative_day`], the label of a day group.
//!
//! ```ignore
//! GroupHeading::new("today", relative_day(day, today).text()).first(true).build(t)
//! ```
//!
//! The heading is [`TextRole::Group`] in its faint ink, a level 3 heading (below a page's
//! title and its sections' labels), keyed `<key>`. The first group of a list sits close under
//! what is above it (`.first(true)`); the rest leave a section's room above them.
//!
//! [`relative_day`] names a day as people say it, from where they are: today, yesterday, the
//! weekday within the past week, and otherwise the date, with the year only when it is not this
//! one. Days are counted from 1970-01-01 in whatever calendar the app keeps (its local days,
//! usually), so the library needs no clock or time zone: the app passes today's number.

use rune::El;

use crate::foundations::{SPACE, TextRole, Theme};

/// Above the first group, close under what is above it.
const FIRST_TOP: f32 = SPACE.xs;
/// Above every later group: room between groups.
const TOP: f32 = SPACE.lg;
/// Between the heading and its first row.
const BOTTOM: f32 = SPACE.xs + SPACE.xxs;

/// `GroupHeading::new(key, label).first(true).build(t)`.
pub struct GroupHeading {
    key: String,
    label: String,
    first: bool,
}

impl GroupHeading {
    /// The heading keyed `key`, reading `label`.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self { key: key.into(), label: label.into(), first: false }
    }

    /// Whether this is the list's first group, which sits close under what is above it.
    pub fn first(mut self, first: bool) -> Self {
        self.first = first;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let top = if self.first { FIRST_TOP } else { TOP };
        t.typeset(TextRole::Group, self.label).key(self.key).role("heading").level(3).pt(top).pb(BOTTOM)
    }
}

/// How a day group is named, from [`relative_day`]; [`DayLabel::text`] says it in the app's
/// language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayLabel {
    Today,
    Yesterday,
    /// A day within the past week: Monday is 1, Sunday 7 (ISO 8601).
    Weekday(u8),
    /// Any other day: its day of the month, its month (1 to 12), and its year when it is not
    /// this one.
    Date {
        day: u8,
        month: u8,
        year: Option<i64>,
    },
}

/// Days in the past week that go by their weekday: the five before yesterday.
const WEEK: i64 = 6;

/// How the day numbered `day` is named on the day numbered `today` (both days since
/// 1970-01-01). A day after today is named by its date.
pub fn relative_day(day: i64, today: i64) -> DayLabel {
    match today - day {
        0 => DayLabel::Today,
        1 => DayLabel::Yesterday,
        2..=WEEK => DayLabel::Weekday(weekday(day)),
        _ => {
            let (year, month, date) = civil(day);
            let (this_year, _, _) = civil(today);
            DayLabel::Date { day: date, month, year: (year != this_year).then_some(year) }
        }
    }
}

impl DayLabel {
    /// The label in the app's language.
    pub fn text(self) -> String {
        match self {
            DayLabel::Today => sleipnir_i18n::t!("data.today").to_owned(),
            DayLabel::Yesterday => sleipnir_i18n::t!("data.yesterday").to_owned(),
            DayLabel::Weekday(n) => weekday_name(n).to_owned(),
            DayLabel::Date { day, month, year: None } => sleipnir_i18n::t!("data.date", month = month_name(month), day = day),
            DayLabel::Date { day, month, year: Some(year) } => {
                sleipnir_i18n::t!("data.date_year", month = month_name(month), day = day, year = year)
            }
        }
    }
}

/// 1970-01-01 was a Thursday, the fourth day of an ISO week.
const EPOCH_WEEKDAY: i64 = 3;
const DAYS_PER_WEEK: i64 = 7;

/// The ISO weekday of `day`: Monday 1 to Sunday 7.
fn weekday(day: i64) -> u8 {
    // Within 1..=7, so the cast keeps it.
    ((day + EPOCH_WEEKDAY).rem_euclid(DAYS_PER_WEEK) + 1) as u8
}

/// Days from 0000-03-01 to 1970-01-01, in the proleptic Gregorian calendar.
const EPOCH_FROM_MARCH_ZERO: i64 = 719_468;
/// Days in 400 years, an era after which the calendar repeats.
const DAYS_PER_ERA: i64 = 146_097;
const YEARS_PER_ERA: i64 = 400;
const DAYS_PER_YEAR: i64 = 365;
/// A leap year every four, but not every hundred (unless every four hundred: the era).
const LEAP_EVERY: i64 = 4;
const CENTURY: i64 = 100;
/// Days in four years, and in a century: the leap days they skip are what the era counts.
const DAYS_PER_FOUR_YEARS: i64 = DAYS_PER_YEAR * LEAP_EVERY;
const DAYS_PER_CENTURY: i64 = DAYS_PER_YEAR * CENTURY + CENTURY / LEAP_EVERY - 1;
/// From March, the months' lengths repeat in runs of five months of 153 days (31, 30, 31, 30,
/// 31); `MONTH_ROUND` rounds a day into its month within a run.
const RUN_MONTHS: i64 = 5;
const RUN_DAYS: i64 = 153;
const MONTH_ROUND: i64 = 2;
/// Months counted from March: March to December are 0 to 9, January and February 10 and 11.
const MARCH: i64 = 3;
const FROM_MARCH_TO_JANUARY: i64 = 10;
const MONTHS_PER_YEAR: i64 = 12;
/// January and February close a year counted from March, so they count to the next one.
const FEBRUARY: u8 = 2;

/// The (year, month, day) of the day numbered `day`: Howard Hinnant's `civil_from_days`,
/// with years starting in March so the leap day falls last.
fn civil(day: i64) -> (i64, u8, u8) {
    let z = day + EPOCH_FROM_MARCH_ZERO;
    let era = z.div_euclid(DAYS_PER_ERA);
    let doe = z - era * DAYS_PER_ERA;
    let yoe = (doe - doe / DAYS_PER_FOUR_YEARS + doe / DAYS_PER_CENTURY - doe / (DAYS_PER_ERA - 1)) / DAYS_PER_YEAR;
    let doy = doe - (DAYS_PER_YEAR * yoe + yoe / LEAP_EVERY - yoe / CENTURY);
    let mp = (RUN_MONTHS * doy + MONTH_ROUND) / RUN_DAYS;
    // Within 1..=31 and 1..=12, so the casts keep them.
    let date = (doy - (RUN_DAYS * mp + MONTH_ROUND) / RUN_MONTHS + 1) as u8;
    let month = if mp < FROM_MARCH_TO_JANUARY { mp + MARCH } else { mp + MARCH - MONTHS_PER_YEAR } as u8;
    let year = yoe + era * YEARS_PER_ERA + i64::from(month <= FEBRUARY);
    (year, month, date)
}

fn weekday_name(n: u8) -> &'static str {
    match n {
        1 => sleipnir_i18n::t!("data.weekday.monday"),
        2 => sleipnir_i18n::t!("data.weekday.tuesday"),
        3 => sleipnir_i18n::t!("data.weekday.wednesday"),
        4 => sleipnir_i18n::t!("data.weekday.thursday"),
        5 => sleipnir_i18n::t!("data.weekday.friday"),
        6 => sleipnir_i18n::t!("data.weekday.saturday"),
        _ => sleipnir_i18n::t!("data.weekday.sunday"),
    }
}

fn month_name(n: u8) -> &'static str {
    match n {
        1 => sleipnir_i18n::t!("data.month.january"),
        2 => sleipnir_i18n::t!("data.month.february"),
        3 => sleipnir_i18n::t!("data.month.march"),
        4 => sleipnir_i18n::t!("data.month.april"),
        5 => sleipnir_i18n::t!("data.month.may"),
        6 => sleipnir_i18n::t!("data.month.june"),
        7 => sleipnir_i18n::t!("data.month.july"),
        8 => sleipnir_i18n::t!("data.month.august"),
        9 => sleipnir_i18n::t!("data.month.september"),
        10 => sleipnir_i18n::t!("data.month.october"),
        11 => sleipnir_i18n::t!("data.month.november"),
        _ => sleipnir_i18n::t!("data.month.december"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, mount};

    /// 2026-12-06, a Sunday.
    const SUNDAY: i64 = 20_793;

    #[test]
    fn data_civil_dates_match_the_calendar() {
        for (day, ymd) in [
            (0, (1970, 1, 1)),
            (-1, (1969, 12, 31)),
            (59, (1970, 3, 1)),
            (11_016, (2000, 2, 29)),
            (11_017, (2000, 3, 1)),
            (19_782, (2024, 2, 29)),
            (SUNDAY, (2026, 12, 6)),
            (-719_468, (0, 3, 1)),
        ] {
            assert_eq!(civil(day), ymd, "{day}");
        }
        assert_eq!((weekday(0), weekday(SUNDAY), weekday(SUNDAY + 1), weekday(-1)), (4, 7, 1, 3));
    }

    #[test]
    fn data_relative_day_names_a_day_as_people_say_it() {
        for (day, label) in [
            (SUNDAY, DayLabel::Today),
            (SUNDAY - 1, DayLabel::Yesterday),
            (SUNDAY - 2, DayLabel::Weekday(5)),
            (SUNDAY - 6, DayLabel::Weekday(1)),
            (SUNDAY - 7, DayLabel::Date { day: 29, month: 11, year: None }),
            (SUNDAY + 1, DayLabel::Date { day: 7, month: 12, year: None }),
            (SUNDAY - 340, DayLabel::Date { day: 31, month: 12, year: Some(2025) }),
            (SUNDAY - 339, DayLabel::Date { day: 1, month: 1, year: None }),
        ] {
            assert_eq!(relative_day(day, SUNDAY), label, "{}", SUNDAY - day);
        }
    }

    #[test]
    fn data_relative_day_reads_in_english_by_default() {
        let text = |day| relative_day(day, SUNDAY).text();
        assert_eq!(
            [text(SUNDAY), text(SUNDAY - 1), text(SUNDAY - 2), text(SUNDAY - 7), text(SUNDAY - 340)],
            ["Today", "Yesterday", "Friday", "Nov 29", "Dec 31, 2025"]
        );
    }

    #[test]
    fn data_group_heading_is_a_faint_level_three_heading_closer_when_first() {
        for t in both() {
            let rt = mount(t, |t| {
                rune::col().child(GroupHeading::new("a", "Today").first(true).build(t)).child(GroupHeading::new("b", "Yesterday").build(t))
            });
            let node = a11y(&rt, "a").unwrap_or_default();
            assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("heading"), Some("Today")), "{node}");
            assert_eq!(info(&rt, "b").rect[3] - info(&rt, "a").rect[3], TOP - FIRST_TOP, "only the room above differs");
        }
    }
}
