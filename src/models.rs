use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::Path;

use chrono::{NaiveDate, NaiveTime, Utc};
use chrono_tz::Asia::Kolkata;
use serde::de::{self, Deserializer};
use serde::Deserialize;

/// The data is intentionally loaded once at startup and shared read-only.
#[derive(Debug)]
pub struct AppData {
    pub meta: ScheduleMeta,
    pub days: Vec<TrainingDay>,
    pub topics: Vec<Topic>,
    pub topics_by_slug: HashMap<String, Topic>,
    pub interview_questions: Vec<InterviewQuestion>,
    pub checklists: Vec<Checklist>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScheduleMeta {
    pub title: String,
    pub timezone: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ScheduleFile {
    meta: ScheduleMeta,
    #[serde(rename = "day", default)]
    days: Vec<TrainingDay>,
}

#[derive(Debug, Clone, Deserialize)]
struct TopicsFile {
    #[serde(rename = "topic", default)]
    topics: Vec<Topic>,
    #[serde(rename = "interview_question", default)]
    interview_questions: Vec<InterviewQuestion>,
    #[serde(rename = "checklist", default)]
    checklists: Vec<Checklist>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TrainingDay {
    #[serde(deserialize_with = "deserialize_date")]
    pub date: NaiveDate,
    pub day_number: u32,
    pub topic: String,
    #[serde(default)]
    pub subtopics: Vec<String>,
    #[serde(deserialize_with = "deserialize_time")]
    pub start: NaiveTime,
    #[serde(deserialize_with = "deserialize_time")]
    pub end: NaiveTime,
    pub trainer: String,
    pub mode: SessionMode,
    pub venue: String,
    pub status: SessionStatus,
    #[serde(default)]
    pub prerequisites: Vec<String>,
    #[serde(default)]
    pub tasks: Vec<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionMode {
    Online,
    Offline,
}

impl SessionMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Online => "Online",
            Self::Offline => "Offline",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Online => "◉",
            Self::Offline => "⌖",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionStatus {
    Upcoming,
    Done,
}

impl SessionStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Upcoming => "Upcoming",
            Self::Done => "Done",
        }
    }

    pub fn class(self) -> &'static str {
        match self {
            Self::Upcoming => "status-upcoming",
            Self::Done => "status-done",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Topic {
    pub slug: String,
    pub title: String,
    pub short_title: String,
    pub color: String,
    pub icon: String,
    pub overview: String,
    #[serde(default)]
    pub learning_outcomes: Vec<String>,
    #[serde(default)]
    pub syllabus: Vec<SyllabusSection>,
    #[serde(default)]
    pub subtopics: Vec<String>,
    #[serde(default)]
    pub concepts: Vec<String>,
    #[serde(default)]
    pub practice_problems: Vec<String>,
    #[serde(default)]
    pub resources: Vec<Resource>,
    #[serde(default)]
    pub tips: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SyllabusSection {
    pub title: String,
    #[serde(default)]
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Resource {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InterviewQuestion {
    pub category: String,
    pub question: String,
    pub answer: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Checklist {
    pub title: String,
    #[serde(default)]
    pub items: Vec<String>,
}

impl AppData {
    pub fn load(data_dir: &Path) -> Result<Self, String> {
        let schedule_path = data_dir.join("schedule.toml");
        let topics_path = data_dir.join("topics.toml");

        let schedule_text = std::fs::read_to_string(&schedule_path)
            .map_err(|err| format!("Could not read {}: {err}", schedule_path.display()))?;
        let topics_text = std::fs::read_to_string(&topics_path)
            .map_err(|err| format!("Could not read {}: {err}", topics_path.display()))?;

        let schedule: ScheduleFile = toml::from_str(&schedule_text)
            .map_err(|err| format!("Invalid TOML in {}:\n{err}", schedule_path.display()))?;
        let topics: TopicsFile = toml::from_str(&topics_text)
            .map_err(|err| format!("Invalid TOML in {}:\n{err}", topics_path.display()))?;

        Self::from_parts(schedule, topics)
    }

    fn from_parts(schedule: ScheduleFile, topics_file: TopicsFile) -> Result<Self, String> {
        if schedule.meta.timezone != "Asia/Kolkata" {
            return Err(format!(
                "schedule.toml: meta.timezone must be \"Asia/Kolkata\" (found \"{}\")",
                schedule.meta.timezone
            ));
        }
        if schedule.days.is_empty() {
            return Err("schedule.toml: at least one [[day]] entry is required".to_string());
        }
        if topics_file.topics.is_empty() {
            return Err("topics.toml: at least one [[topic]] entry is required".to_string());
        }

        let mut topics_by_slug = HashMap::new();
        for topic in topics_file.topics {
            validate_topic(&topic)?;
            if topics_by_slug
                .insert(topic.slug.clone(), topic.clone())
                .is_some()
            {
                return Err(format!(
                    "topics.toml: duplicate topic slug \"{}\"",
                    topic.slug
                ));
            }
        }

        let mut days = schedule.days;
        let mut seen_dates = HashSet::new();
        let mut seen_numbers = HashSet::new();
        for day in &days {
            if !seen_dates.insert(day.date) {
                return Err(format!(
                    "schedule.toml: duplicate training date {}",
                    day.date
                ));
            }
            if !seen_numbers.insert(day.day_number) {
                return Err(format!(
                    "schedule.toml: duplicate day_number {}",
                    day.day_number
                ));
            }
            if day.day_number == 0 {
                return Err("schedule.toml: day_number must be greater than zero".to_string());
            }
            if day.end <= day.start {
                return Err(format!(
                    "schedule.toml: {} ends before it starts ({}–{})",
                    day.date, day.start, day.end
                ));
            }
            if !topics_by_slug.contains_key(&day.topic) {
                return Err(format!(
                    "schedule.toml: {} references unknown topic slug \"{}\"",
                    day.date, day.topic
                ));
            }
        }
        days.sort_by_key(|day| day.date);

        Ok(Self {
            meta: schedule.meta,
            days,
            topics: topics_by_slug.values().cloned().collect(),
            topics_by_slug,
            interview_questions: topics_file.interview_questions,
            checklists: topics_file.checklists,
        })
    }

    pub fn topic(&self, slug: &str) -> Option<&Topic> {
        self.topics_by_slug.get(slug)
    }

    pub fn day_on(&self, date: NaiveDate) -> Option<&TrainingDay> {
        find_day(&self.days, date)
    }

    pub fn next_session(&self, today: NaiveDate, has_today: bool) -> Option<&TrainingDay> {
        if has_today {
            self.days
                .iter()
                .find(|day| day.date > today && day.status == SessionStatus::Upcoming)
        } else {
            self.days
                .iter()
                .find(|day| day.date >= today && day.status == SessionStatus::Upcoming)
        }
    }

    pub fn done_days(&self) -> usize {
        self.days
            .iter()
            .filter(|day| day.status == SessionStatus::Done)
            .count()
    }

    pub fn sorted_topics(&self) -> Vec<Topic> {
        let mut topics: Vec<Topic> = self.topics.clone();
        topics.sort_by_key(|topic| {
            let first = self
                .days
                .iter()
                .filter(|day| day.topic == topic.slug)
                .map(|day| day.date)
                .min();
            (first, topic.title.clone())
        });
        topics
    }
}

fn validate_topic(topic: &Topic) -> Result<(), String> {
    if topic.slug.is_empty()
        || !topic
            .slug
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
    {
        return Err(format!(
            "topics.toml: invalid slug \"{}\" (use lowercase letters, digits and hyphens)",
            topic.slug
        ));
    }
    if topic.title.trim().is_empty() {
        return Err(format!(
            "topics.toml: topic \"{}\" needs a title",
            topic.slug
        ));
    }
    let valid_color = topic.color.len() == 7
        && topic.color.starts_with('#')
        && topic.color[1..].chars().all(|ch| ch.is_ascii_hexdigit());
    if !valid_color {
        return Err(format!(
            "topics.toml: topic \"{}\" has invalid color \"{}\" (expected #RRGGBB)",
            topic.slug, topic.color
        ));
    }
    Ok(())
}

pub fn find_day(days: &[TrainingDay], date: NaiveDate) -> Option<&TrainingDay> {
    days.iter().find(|day| day.date == date)
}

pub fn today_kolkata() -> NaiveDate {
    Utc::now().with_timezone(&Kolkata).date_naive()
}

impl TrainingDay {
    pub fn date_iso(&self) -> String {
        self.date.format("%Y-%m-%d").to_string()
    }

    pub fn date_short(&self) -> String {
        self.date.format("%d %b %Y").to_string()
    }

    pub fn date_long(&self) -> String {
        self.date.format("%A, %d %B %Y").to_string()
    }

    pub fn weekday_short(&self) -> String {
        self.date.format("%a").to_string()
    }

    pub fn time_range(&self) -> String {
        format!(
            "{} – {}",
            self.start.format("%H:%M"),
            self.end.format("%H:%M")
        )
    }

    pub fn start_iso(&self) -> String {
        format!(
            "{}T{}+05:30",
            self.date_iso(),
            self.start.format("%H:%M:%S")
        )
    }

    pub fn start_ics(&self) -> String {
        format!(
            "{}{}",
            self.date.format("%Y%m%d"),
            self.start.format("T%H%M%S")
        )
    }

    pub fn end_ics(&self) -> String {
        format!(
            "{}{}",
            self.date.format("%Y%m%d"),
            self.end.format("T%H%M%S")
        )
    }

    pub fn duration_minutes(&self) -> i64 {
        (self.end - self.start).num_minutes()
    }
}

impl fmt::Display for TrainingDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Day {} · {}", self.day_number, self.date)
    }
}

pub fn month_name(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

pub fn month_label(year: i32, month: u32) -> String {
    format!("{} {}", month_name(month), year)
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let first = NaiveDate::from_ymd_opt(year, month, 1);
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    match (first, next) {
        (Some(first), Some(next)) => (next - first).num_days() as u32,
        _ => 30,
    }
}

pub fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let zero_based = year * 12 + (month as i32 - 1) + delta;
    (
        zero_based.div_euclid(12),
        (zero_based.rem_euclid(12) + 1) as u32,
    )
}

fn deserialize_date<'de, D>(deserializer: D) -> Result<NaiveDate, D::Error>
where
    D: Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    NaiveDate::parse_from_str(&value, "%Y-%m-%d")
        .map_err(|_| de::Error::custom(format!("invalid date \"{value}\" (expected YYYY-MM-DD)")))
}

fn deserialize_time<'de, D>(deserializer: D) -> Result<NaiveTime, D::Error>
where
    D: Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    NaiveTime::parse_from_str(&value, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(&value, "%H:%M:%S"))
        .map_err(|_| de::Error::custom(format!("invalid time \"{value}\" (expected HH:MM)")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(date: &str, number: u32, status: SessionStatus) -> TrainingDay {
        TrainingDay {
            date: NaiveDate::parse_from_str(date, "%Y-%m-%d").expect("valid test date"),
            day_number: number,
            topic: "core-java".to_string(),
            subtopics: vec!["OOP".to_string()],
            start: NaiveTime::from_hms_opt(9, 0, 0).expect("valid time"),
            end: NaiveTime::from_hms_opt(12, 0, 0).expect("valid time"),
            trainer: "Trainer".to_string(),
            mode: SessionMode::Offline,
            venue: "Hall A".to_string(),
            status,
            prerequisites: Vec::new(),
            tasks: Vec::new(),
            notes: String::new(),
        }
    }

    #[test]
    fn finds_the_day_for_a_date() {
        let days = vec![
            day("2026-12-01", 1, SessionStatus::Done),
            day("2026-12-06", 2, SessionStatus::Upcoming),
            day("2026-12-08", 3, SessionStatus::Upcoming),
        ];
        let target = NaiveDate::from_ymd_opt(2026, 12, 6).expect("valid date");
        let found = find_day(&days, target).expect("day should exist");
        assert_eq!(found.day_number, 2);
        assert!(find_day(
            &days,
            NaiveDate::from_ymd_opt(2026, 12, 7).expect("valid date")
        )
        .is_none());
    }

    #[test]
    fn next_session_skips_today_when_today_is_already_shown() {
        let days = vec![
            day("2026-12-06", 1, SessionStatus::Upcoming),
            day("2026-12-08", 2, SessionStatus::Upcoming),
        ];
        let today = NaiveDate::from_ymd_opt(2026, 12, 6).expect("valid date");
        assert_eq!(find_day(&days, today).map(|day| day.day_number), Some(1));
        let next = days
            .iter()
            .find(|entry| entry.date > today && entry.status == SessionStatus::Upcoming)
            .expect("next session");
        assert_eq!(next.day_number, 2);
    }

    #[test]
    fn month_shifting_handles_year_boundaries() {
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2024, 2), 29);
    }
}
