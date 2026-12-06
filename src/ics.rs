use std::collections::HashMap;
use std::fmt::Write as _;

use chrono::Utc;

use crate::models::{Topic, TrainingDay};

/// Build a complete iCalendar feed for every training day.
pub fn generate_ics(days: &[TrainingDay], topics: &HashMap<String, Topic>) -> String {
    let mut out = String::new();
    push_line(&mut out, "BEGIN:VCALENDAR");
    push_line(&mut out, "VERSION:2.0");
    push_line(&mut out, "PRODID:-//Placement Training Hub//EN");
    push_line(&mut out, "CALSCALE:GREGORIAN");
    push_line(&mut out, "METHOD:PUBLISH");
    push_line(&mut out, "X-WR-CALNAME:Placement Training Hub");
    push_line(&mut out, "X-WR-TIMEZONE:Asia/Kolkata");
    push_line(
        &mut out,
        "X-WR-CALDESC:Placement training sessions for December 2026",
    );

    push_line(&mut out, "BEGIN:VTIMEZONE");
    push_line(&mut out, "TZID:Asia/Kolkata");
    push_line(&mut out, "BEGIN:STANDARD");
    push_line(&mut out, "DTSTART:19700101T000000");
    push_line(&mut out, "TZOFFSETFROM:+0530");
    push_line(&mut out, "TZOFFSETTO:+0530");
    push_line(&mut out, "TZNAME:IST");
    push_line(&mut out, "END:STANDARD");
    push_line(&mut out, "END:VTIMEZONE");

    let dtstamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();

    for day in days {
        let topic_title = topics
            .get(&day.topic)
            .map(|topic| topic.title.as_str())
            .unwrap_or(&day.topic);

        push_line(&mut out, "BEGIN:VEVENT");
        push_line(
            &mut out,
            &format!(
                "UID:{}-{}@placement-training-hub",
                day.date_iso(),
                day.day_number
            ),
        );
        push_line(&mut out, &format!("DTSTAMP:{dtstamp}"));
        push_line(
            &mut out,
            &format!("DTSTART;TZID=Asia/Kolkata:{}", day.start_ics()),
        );
        push_line(
            &mut out,
            &format!("DTEND;TZID=Asia/Kolkata:{}", day.end_ics()),
        );
        push_line(
            &mut out,
            &format!(
                "SUMMARY:{}",
                escape_ics_text(&format!("{} · Day {}", topic_title, day.day_number))
            ),
        );
        push_line(
            &mut out,
            &format!(
                "DESCRIPTION:{}",
                escape_ics_text(&description(day, topic_title))
            ),
        );
        push_line(
            &mut out,
            &format!(
                "LOCATION:{}",
                escape_ics_text(&format!("{} ({})", day.venue, day.mode.label()))
            ),
        );
        push_line(
            &mut out,
            &format!("CATEGORIES:{}", escape_ics_text(topic_title)),
        );
        push_line(&mut out, "STATUS:CONFIRMED");
        push_line(&mut out, "END:VEVENT");
    }

    push_line(&mut out, "END:VCALENDAR");
    out
}

fn description(day: &TrainingDay, topic_title: &str) -> String {
    let mut text = format!(
        "Day {} · {}\nTrainer: {}\nTime: {}\nMode: {} · {}",
        day.day_number,
        topic_title,
        day.trainer,
        day.time_range(),
        day.mode.label(),
        day.venue
    );
    if !day.subtopics.is_empty() {
        let _ = write!(text, "\nTopics: {}", day.subtopics.join(", "));
    }
    if !day.tasks.is_empty() {
        let _ = write!(text, "\nTasks: {}", day.tasks.join("; "));
    }
    if !day.notes.is_empty() {
        let _ = write!(text, "\nNotes: {}", day.notes);
    }
    text
}

/// Escape text values as required by RFC 5545.
pub fn escape_ics_text(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            ';' => escaped.push_str("\\;"),
            ',' => escaped.push_str("\\,"),
            '\n' => escaped.push_str("\\n"),
            '\r' => {}
            other => escaped.push(other),
        }
    }
    escaped
}

/// Fold long content lines at 75 octets, as required by RFC 5545.
pub fn fold_line(line: &str) -> String {
    let mut out = String::new();
    let mut bytes = 0usize;
    for ch in line.chars() {
        let len = ch.len_utf8();
        if bytes + len > 75 {
            out.push_str("\r\n ");
            bytes = 1;
        }
        out.push(ch);
        bytes += len;
    }
    out
}

fn push_line(out: &mut String, line: &str) {
    out.push_str(&fold_line(line));
    out.push_str("\r\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Resource, SessionMode, SessionStatus, SyllabusSection};
    use chrono::{NaiveDate, NaiveTime};

    fn sample_day(date: &str, number: u32) -> TrainingDay {
        TrainingDay {
            date: NaiveDate::parse_from_str(date, "%Y-%m-%d").expect("valid test date"),
            day_number: number,
            topic: "core-java".to_string(),
            subtopics: vec!["JVM basics".to_string(), "OOP".to_string()],
            start: NaiveTime::from_hms_opt(9, 0, 0).expect("valid time"),
            end: NaiveTime::from_hms_opt(12, 0, 0).expect("valid time"),
            trainer: "Priya Raman".to_string(),
            mode: SessionMode::Offline,
            venue: "Seminar Hall A".to_string(),
            status: SessionStatus::Upcoming,
            prerequisites: Vec::new(),
            tasks: vec!["Run Hello World".to_string()],
            notes: "Bring a laptop, charger; install the JDK.".to_string(),
        }
    }

    fn sample_topic() -> Topic {
        Topic {
            slug: "core-java".to_string(),
            title: "Core Java Programming".to_string(),
            short_title: "Java".to_string(),
            color: "#e76f51".to_string(),
            icon: "J".to_string(),
            overview: "Java fundamentals.".to_string(),
            learning_outcomes: Vec::new(),
            syllabus: Vec::<SyllabusSection>::new(),
            subtopics: Vec::new(),
            concepts: Vec::new(),
            practice_problems: Vec::new(),
            resources: Vec::<Resource>::new(),
            tips: Vec::new(),
        }
    }

    #[test]
    fn generates_one_event_per_training_day() {
        let days = vec![sample_day("2026-12-01", 1), sample_day("2026-12-02", 2)];
        let mut topics = HashMap::new();
        topics.insert("core-java".to_string(), sample_topic());
        let ics = generate_ics(&days, &topics);

        assert!(ics.starts_with("BEGIN:VCALENDAR\r\n"));
        assert!(ics.ends_with("END:VCALENDAR\r\n"));
        assert_eq!(ics.matches("BEGIN:VEVENT").count(), 2);
        assert_eq!(ics.matches("END:VEVENT").count(), 2);
        assert!(ics.contains("SUMMARY:Core Java Programming · Day 1"));
        assert!(ics.contains("DTSTART;TZID=Asia/Kolkata:20261201T090000"));
        assert!(ics.contains("DTEND;TZID=Asia/Kolkata:20261201T120000"));
    }

    #[test]
    fn escapes_special_characters() {
        assert_eq!(
            escape_ics_text("Java, DSA; projects\\review\nnext"),
            "Java\\, DSA\\; projects\\\\review\\nnext"
        );
        let mut day = sample_day("2026-12-01", 1);
        day.notes = "Bring laptop, charger; install JDK.".to_string();
        let days = vec![day];
        let mut topics = HashMap::new();
        topics.insert("core-java".to_string(), sample_topic());
        let ics = generate_ics(&days, &topics);
        assert!(ics.contains("Notes: Bring laptop\\, charger\\; install JDK."));
    }

    #[test]
    fn folds_lines_longer_than_75_octets() {
        let long = "A".repeat(100);
        let folded = fold_line(&long);
        let lines: Vec<&str> = folded.split("\r\n").collect();
        assert_eq!(lines[0].len(), 75);
        assert!(lines[1].starts_with(' '));
        assert!(lines.iter().all(|line| line.len() <= 75));
    }
}
