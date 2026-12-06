use std::sync::Arc;

use askama::Template;
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Router,
};
use chrono::{Datelike, Duration, NaiveDate};
use serde::Deserialize;
use tower_http::{services::ServeDir, trace::TraceLayer};

use crate::ics::generate_ics;
use crate::models::{
    days_in_month, month_label, shift_month, today_kolkata, AppData, Checklist, InterviewQuestion,
    Resource, SessionStatus, Topic, TrainingDay,
};

pub fn app(data: Arc<AppData>) -> Router {
    Router::new()
        .route("/", get(home))
        .route("/schedule", get(schedule))
        .route("/schedule.ics", get(schedule_ics))
        .route("/day/{date}", get(day_detail))
        .route("/topic/{slug}", get(topic_detail))
        .route("/progress", get(progress))
        .route("/interview", get(interview))
        .route("/search", get(search))
        .route("/healthz", get(healthz))
        .nest_service("/static", ServeDir::new("static"))
        .fallback(not_found)
        .with_state(data)
        .layer(TraceLayer::new_for_http())
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

pub struct AppError {
    status: StatusCode,
    message: String,
}

impl AppError {
    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    fn internal(error: impl std::fmt::Display) -> Self {
        tracing::error!(error = %error, "request failed");
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: "Something went wrong while rendering this page.".to_string(),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let message = self.message;
        if self.status == StatusCode::NOT_FOUND {
            let template = NotFoundTemplate {
                active: "",
                page_title: "Page not found",
                message: message.clone(),
            };
            if let Ok(html) = template.render() {
                return (self.status, Html(html)).into_response();
            }
        }
        (
            self.status,
            Html(format!(
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Error</title></head><body><h1>{}</h1><p>{}</p><p><a href=\"/\">Back to the dashboard</a></p></body></html>",
                self.status.as_u16(),
                escape_html(&message)
            )),
        )
            .into_response()
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn render<T: Template>(template: T) -> Result<Html<String>, AppError> {
    template.render().map(Html).map_err(AppError::internal)
}

fn percent(done: usize, total: usize) -> u32 {
    if total == 0 {
        0
    } else {
        ((done as f64 / total as f64) * 100.0).round() as u32
    }
}

// ---------------------------------------------------------------------------
// Shared page pieces
// ---------------------------------------------------------------------------

#[derive(Default)]
struct SessionCard {
    date_long: String,
    day_number: u32,
    topic_title: String,
    topic_color: String,
    topic_icon: String,
    subtopics: Vec<String>,
    time_range: String,
    trainer: String,
    venue: String,
    mode_label: String,
    status_label: String,
    status_class: String,
    href: String,
    start_iso: String,
}

impl SessionCard {
    fn from_day(data: &AppData, day: &TrainingDay) -> Self {
        let topic = data.topic(&day.topic);
        Self {
            date_long: day.date_long(),
            day_number: day.day_number,
            topic_title: topic
                .map(|topic| topic.title.clone())
                .unwrap_or_else(|| day.topic.clone()),
            topic_color: topic
                .map(|topic| topic.color.clone())
                .unwrap_or_else(|| "#64748b".to_string()),
            topic_icon: topic
                .map(|topic| topic.icon.clone())
                .unwrap_or_else(|| "•".to_string()),
            subtopics: day.subtopics.clone(),
            time_range: day.time_range(),
            trainer: day.trainer.clone(),
            venue: day.venue.clone(),
            mode_label: day.mode.label().to_string(),
            status_label: day.status.label().to_string(),
            status_class: day.status.class().to_string(),
            href: format!("/day/{}", day.date_iso()),
            start_iso: day.start_iso(),
        }
    }
}

#[derive(Default)]
struct NavCard {
    has: bool,
    href: String,
    date_short: String,
    topic_title: String,
}

struct TopicCard {
    slug: String,
    title: String,
    color: String,
    icon: String,
    overview: String,
    session_count: usize,
    next_date: String,
}

struct TopicFilter {
    value: String,
    label: String,
    selected: bool,
}

#[derive(Clone)]
struct CalendarCell {
    date_iso: String,
    day_number: u32,
    in_month: bool,
    is_today: bool,
    has_session: bool,
    topic_title: String,
    topic_short: String,
    topic_color: String,
    href: String,
    time_range: String,
}

struct DayListItem {
    date_short: String,
    weekday: String,
    day_number: u32,
    topic_title: String,
    topic_color: String,
    status_label: String,
    status_class: String,
    time_range: String,
    trainer: String,
    mode_label: String,
    venue: String,
    subtopics_summary: String,
    href: String,
}

struct TopicSession {
    date_short: String,
    weekday: String,
    time_range: String,
    trainer: String,
    mode_label: String,
    venue: String,
    status_label: String,
    status_class: String,
    href: String,
}

struct CheckItem {
    id: String,
    label: String,
    topic_slug: String,
}

struct ProgressTopic {
    slug: String,
    title: String,
    short_title: String,
    color: String,
    icon: String,
    subtopics: Vec<CheckItem>,
    total_checks: usize,
}

struct ProgressDay {
    date_long: String,
    topic_title: String,
    topic_color: String,
    href: String,
    tasks: Vec<CheckItem>,
}

struct InterviewCategory {
    name: String,
    questions: Vec<InterviewQuestion>,
}

struct ChecklistView {
    title: String,
    items: Vec<CheckItem>,
}

struct SearchItem {
    kind: String,
    kind_class: String,
    title: String,
    subtitle: String,
    url: String,
    haystack: String,
}

// ---------------------------------------------------------------------------
// Home
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "home.html")]
struct HomeTemplate {
    active: &'static str,
    page_title: &'static str,
    today_label: String,
    has_today: bool,
    today: SessionCard,
    has_next: bool,
    next: SessionCard,
    progress_percent: u32,
    done_days: usize,
    total_days: usize,
    topics: Vec<TopicCard>,
}

async fn home(State(data): State<Arc<AppData>>) -> Result<Html<String>, AppError> {
    let today = today_kolkata();
    let today_day = data.day_on(today);
    let next_day = data.next_session(today, today_day.is_some());

    let topics = data
        .sorted_topics()
        .into_iter()
        .map(|topic| {
            let session_count = data
                .days
                .iter()
                .filter(|day| day.topic == topic.slug)
                .count();
            let next_date = data
                .days
                .iter()
                .find(|day| day.topic == topic.slug && day.date >= today)
                .map(|day| day.date_short())
                .unwrap_or_else(|| "No sessions scheduled".to_string());
            TopicCard {
                slug: topic.slug,
                title: topic.title,
                color: topic.color,
                icon: topic.icon,
                overview: topic.overview,
                session_count,
                next_date,
            }
        })
        .collect();

    let template = HomeTemplate {
        active: "home",
        page_title: "Placement Training Hub",
        today_label: today.format("%A, %d %B %Y").to_string(),
        has_today: today_day.is_some(),
        today: today_day
            .map(|day| SessionCard::from_day(&data, day))
            .unwrap_or_default(),
        has_next: next_day.is_some(),
        next: next_day
            .map(|day| SessionCard::from_day(&data, day))
            .unwrap_or_default(),
        progress_percent: percent(data.done_days(), data.days.len()),
        done_days: data.done_days(),
        total_days: data.days.len(),
        topics,
    };
    render(template)
}

// ---------------------------------------------------------------------------
// Schedule
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
struct ScheduleQuery {
    month: Option<String>,
    topic: Option<String>,
    status: Option<String>,
}

#[derive(Template)]
#[template(path = "schedule.html")]
struct ScheduleTemplate {
    active: &'static str,
    page_title: &'static str,
    month_label: String,
    month_value: String,
    prev_month_url: String,
    next_month_url: String,
    weeks: Vec<Vec<CalendarCell>>,
    days: Vec<DayListItem>,
    topic_options: Vec<TopicFilter>,
    selected_topic: String,
    selected_status: String,
    today_iso: String,
    shown_count: usize,
    total_count: usize,
    has_filters: bool,
    schedule_note: String,
}

fn parse_month(value: &str) -> Option<(i32, u32)> {
    let mut parts = value.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) {
        return None;
    }
    NaiveDate::from_ymd_opt(year, month, 1)?;
    Some((year, month))
}

fn schedule_url(year: i32, month: u32, topic: &str, status: &str) -> String {
    let mut url = format!("/schedule?month={year:04}-{month:02}");
    if topic != "all" {
        url.push_str("&topic=");
        url.push_str(topic);
    }
    if status != "all" {
        url.push_str("&status=");
        url.push_str(status);
    }
    url
}

async fn schedule(
    State(data): State<Arc<AppData>>,
    Query(query): Query<ScheduleQuery>,
) -> Result<Html<String>, AppError> {
    let today = today_kolkata();
    let (year, month) = query
        .month
        .as_deref()
        .and_then(parse_month)
        .unwrap_or((today.year(), today.month()));

    let has_filters = query_filter_present(&query);
    let selected_topic = query
        .topic
        .filter(|slug| data.topic(slug).is_some())
        .unwrap_or_else(|| "all".to_string());
    let selected_status = match query.status.as_deref() {
        Some("upcoming") => "upcoming",
        Some("done") => "done",
        _ => "all",
    }
    .to_string();

    let matches_filters = |day: &&TrainingDay| {
        (selected_topic == "all" || day.topic == selected_topic)
            && (selected_status == "all" || status_value(day.status) == selected_status)
    };

    let filtered: Vec<&TrainingDay> = data.days.iter().filter(matches_filters).collect();

    let first = NaiveDate::from_ymd_opt(year, month, 1)
        .ok_or_else(|| AppError::not_found("That month does not exist."))?;
    let offset = first.weekday().num_days_from_monday() as i64;
    let grid_start = first - Duration::days(offset);
    let cell_count = {
        let needed = offset as u32 + days_in_month(year, month);
        needed.div_ceil(7) * 7
    };

    let mut cells = Vec::with_capacity(cell_count as usize);
    for index in 0..cell_count {
        let date = grid_start + Duration::days(index as i64);
        let in_month = date.year() == year && date.month() == month;
        let session = if in_month {
            filtered.iter().copied().find(|day| day.date == date)
        } else {
            None
        };
        let topic = session.and_then(|day| data.topic(&day.topic));
        cells.push(CalendarCell {
            date_iso: date.format("%Y-%m-%d").to_string(),
            day_number: date.day(),
            in_month,
            is_today: date == today,
            has_session: session.is_some(),
            topic_title: topic.map(|topic| topic.title.clone()).unwrap_or_default(),
            topic_short: topic
                .map(|topic| topic.short_title.clone())
                .unwrap_or_default(),
            topic_color: topic.map(|topic| topic.color.clone()).unwrap_or_default(),
            href: session
                .map(|day| format!("/day/{}", day.date_iso()))
                .unwrap_or_default(),
            time_range: session.map(|day| day.time_range()).unwrap_or_default(),
        });
    }
    let weeks: Vec<Vec<CalendarCell>> = cells.chunks(7).map(|chunk| chunk.to_vec()).collect();

    let days = filtered
        .iter()
        .map(|day| {
            let topic = data.topic(&day.topic);
            DayListItem {
                date_short: day.date_short(),
                weekday: day.weekday_short(),
                day_number: day.day_number,
                topic_title: topic
                    .map(|topic| topic.title.clone())
                    .unwrap_or_else(|| day.topic.clone()),
                topic_color: topic
                    .map(|topic| topic.color.clone())
                    .unwrap_or_else(|| "#64748b".to_string()),
                status_label: day.status.label().to_string(),
                status_class: day.status.class().to_string(),
                time_range: day.time_range(),
                trainer: day.trainer.clone(),
                mode_label: day.mode.label().to_string(),
                venue: day.venue.clone(),
                subtopics_summary: day.subtopics.join(" · "),
                href: format!("/day/{}", day.date_iso()),
            }
        })
        .collect();

    let (prev_year, prev_month) = shift_month(year, month, -1);
    let (next_year, next_month) = shift_month(year, month, 1);

    let topic_options = data
        .sorted_topics()
        .into_iter()
        .map(|topic| TopicFilter {
            selected: topic.slug == selected_topic,
            value: topic.slug,
            label: topic.title,
        })
        .collect();

    let template = ScheduleTemplate {
        active: "schedule",
        page_title: "Schedule",
        month_label: month_label(year, month),
        month_value: format!("{year:04}-{month:02}"),
        prev_month_url: schedule_url(prev_year, prev_month, &selected_topic, &selected_status),
        next_month_url: schedule_url(next_year, next_month, &selected_topic, &selected_status),
        weeks,
        days,
        topic_options,
        selected_topic,
        selected_status,
        today_iso: today.format("%Y-%m-%d").to_string(),
        shown_count: filtered.len(),
        total_count: data.days.len(),
        has_filters,
        schedule_note: data.meta.note.clone(),
    };
    render(template)
}

fn query_filter_present(query: &ScheduleQuery) -> bool {
    query.topic.as_deref().is_some_and(|value| value != "all")
        || query.status.as_deref().is_some_and(|value| value != "all")
}

async fn schedule_ics(State(data): State<Arc<AppData>>) -> Response {
    let body = generate_ics(&data.days, &data.topics_by_slug);
    (
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"placement-training-hub.ics\"",
            ),
        ],
        body,
    )
        .into_response()
}

// ---------------------------------------------------------------------------
// Day detail
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "day.html")]
struct DayTemplate {
    active: &'static str,
    page_title: String,
    date_long: String,
    weekday: String,
    day_number: u32,
    time_range: String,
    duration_minutes: i64,
    topic_title: String,
    topic_short: String,
    topic_slug: String,
    topic_color: String,
    topic_icon: String,
    topic_overview: String,
    trainer: String,
    mode_label: String,
    mode_icon: String,
    venue: String,
    status_label: String,
    status_class: String,
    subtopics: Vec<String>,
    prerequisites: Vec<String>,
    tasks: Vec<String>,
    notes: String,
    resources: Vec<Resource>,
    prev: NavCard,
    next: NavCard,
}

async fn day_detail(
    State(data): State<Arc<AppData>>,
    Path(date): Path<String>,
) -> Result<Html<String>, AppError> {
    let parsed = NaiveDate::parse_from_str(&date, "%Y-%m-%d")
        .map_err(|_| AppError::not_found(format!("\"{date}\" is not a valid date.")))?;
    let day = data.day_on(parsed).ok_or_else(|| {
        AppError::not_found(format!(
            "No training session is scheduled for {}.",
            parsed.format("%d %B %Y")
        ))
    })?;
    let topic = data
        .topic(&day.topic)
        .ok_or_else(|| AppError::internal("schedule references a missing topic"))?;

    let position = data.days.iter().position(|entry| entry.date == parsed);
    let prev = position
        .and_then(|index| index.checked_sub(1))
        .and_then(|index| data.days.get(index))
        .map(|entry| nav_card(&data, entry))
        .unwrap_or_default();
    let next = position
        .and_then(|index| data.days.get(index + 1))
        .map(|entry| nav_card(&data, entry))
        .unwrap_or_default();

    let template = DayTemplate {
        active: "schedule",
        page_title: format!("Day {} · {}", day.day_number, topic.title),
        date_long: day.date_long(),
        weekday: day.date.format("%A").to_string(),
        day_number: day.day_number,
        time_range: day.time_range(),
        duration_minutes: day.duration_minutes(),
        topic_title: topic.title.clone(),
        topic_short: topic.short_title.clone(),
        topic_slug: topic.slug.clone(),
        topic_color: topic.color.clone(),
        topic_icon: topic.icon.clone(),
        topic_overview: topic.overview.clone(),
        trainer: day.trainer.clone(),
        mode_label: day.mode.label().to_string(),
        mode_icon: day.mode.icon().to_string(),
        venue: day.venue.clone(),
        status_label: day.status.label().to_string(),
        status_class: day.status.class().to_string(),
        subtopics: day.subtopics.clone(),
        prerequisites: day.prerequisites.clone(),
        tasks: day.tasks.clone(),
        notes: day.notes.clone(),
        resources: topic.resources.clone(),
        prev,
        next,
    };
    render(template)
}

fn nav_card(data: &AppData, day: &TrainingDay) -> NavCard {
    NavCard {
        has: true,
        href: format!("/day/{}", day.date_iso()),
        date_short: day.date_short(),
        topic_title: data
            .topic(&day.topic)
            .map(|topic| topic.title.clone())
            .unwrap_or_else(|| day.topic.clone()),
    }
}

// ---------------------------------------------------------------------------
// Topic detail
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "topic.html")]
struct TopicTemplate {
    active: &'static str,
    page_title: String,
    topic: Topic,
    sessions: Vec<TopicSession>,
    has_sessions: bool,
}

async fn topic_detail(
    State(data): State<Arc<AppData>>,
    Path(slug): Path<String>,
) -> Result<Html<String>, AppError> {
    let topic = data
        .topic(&slug)
        .ok_or_else(|| AppError::not_found(format!("There is no topic called \"{slug}\".")))?
        .clone();

    let sessions = data
        .days
        .iter()
        .filter(|day| day.topic == topic.slug)
        .map(|day| TopicSession {
            date_short: day.date_short(),
            weekday: day.weekday_short(),
            time_range: day.time_range(),
            trainer: day.trainer.clone(),
            mode_label: day.mode.label().to_string(),
            venue: day.venue.clone(),
            status_label: day.status.label().to_string(),
            status_class: day.status.class().to_string(),
            href: format!("/day/{}", day.date_iso()),
        })
        .collect::<Vec<_>>();

    let template = TopicTemplate {
        active: "topics",
        page_title: topic.title.clone(),
        has_sessions: !sessions.is_empty(),
        topic,
        sessions,
    };
    render(template)
}

// ---------------------------------------------------------------------------
// Progress
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "progress.html")]
struct ProgressTemplate {
    active: &'static str,
    page_title: &'static str,
    topics: Vec<ProgressTopic>,
    days: Vec<ProgressDay>,
    total_checks: usize,
}

async fn progress(State(data): State<Arc<AppData>>) -> Result<Html<String>, AppError> {
    let mut topics = Vec::new();
    for topic in data.sorted_topics() {
        let subtopics = topic
            .subtopics
            .iter()
            .enumerate()
            .map(|(index, label)| CheckItem {
                id: format!("sub:{}:{index}", topic.slug),
                label: label.clone(),
                topic_slug: topic.slug.clone(),
            })
            .collect::<Vec<_>>();
        let task_count = data
            .days
            .iter()
            .filter(|day| day.topic == topic.slug)
            .map(|day| day.tasks.len())
            .sum::<usize>();
        topics.push(ProgressTopic {
            slug: topic.slug,
            title: topic.title,
            short_title: topic.short_title,
            color: topic.color,
            icon: topic.icon,
            total_checks: subtopics.len() + task_count,
            subtopics,
        });
    }

    let days = data
        .days
        .iter()
        .filter(|day| !day.tasks.is_empty())
        .map(|day| {
            let topic = data.topic(&day.topic);
            ProgressDay {
                date_long: day.date_long(),
                topic_title: topic
                    .map(|topic| topic.title.clone())
                    .unwrap_or_else(|| day.topic.clone()),
                topic_color: topic
                    .map(|topic| topic.color.clone())
                    .unwrap_or_else(|| "#64748b".to_string()),
                href: format!("/day/{}", day.date_iso()),
                tasks: day
                    .tasks
                    .iter()
                    .enumerate()
                    .map(|(index, label)| CheckItem {
                        id: format!("task:{}:{index}", day.date_iso()),
                        label: label.clone(),
                        topic_slug: day.topic.clone(),
                    })
                    .collect(),
            }
        })
        .collect::<Vec<_>>();

    let total_checks = topics.iter().map(|topic| topic.total_checks).sum::<usize>();
    let template = ProgressTemplate {
        active: "progress",
        page_title: "Progress tracker",
        topics,
        days,
        total_checks,
    };
    render(template)
}

// ---------------------------------------------------------------------------
// Interview prep
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "interview.html")]
struct InterviewTemplate {
    active: &'static str,
    page_title: &'static str,
    categories: Vec<InterviewCategory>,
    checklists: Vec<ChecklistView>,
    checklist_total: usize,
}

async fn interview(State(data): State<Arc<AppData>>) -> Result<Html<String>, AppError> {
    let mut categories: Vec<InterviewCategory> = Vec::new();
    for question in &data.interview_questions {
        if let Some(category) = categories
            .iter_mut()
            .find(|category| category.name == question.category)
        {
            category.questions.push(question.clone());
        } else {
            categories.push(InterviewCategory {
                name: question.category.clone(),
                questions: vec![question.clone()],
            });
        }
    }

    let checklists = data
        .checklists
        .iter()
        .enumerate()
        .map(|(checklist_index, checklist)| checklist_view(checklist, checklist_index))
        .collect::<Vec<_>>();
    let checklist_total = checklists
        .iter()
        .map(|checklist| checklist.items.len())
        .sum();

    let template = InterviewTemplate {
        active: "interview",
        page_title: "Interview prep",
        categories,
        checklists,
        checklist_total,
    };
    render(template)
}

fn checklist_view(checklist: &Checklist, checklist_index: usize) -> ChecklistView {
    ChecklistView {
        title: checklist.title.clone(),
        items: checklist
            .items
            .iter()
            .enumerate()
            .map(|(item_index, label)| CheckItem {
                id: format!("prep:{checklist_index}:{item_index}"),
                label: label.clone(),
                topic_slug: String::new(),
            })
            .collect(),
    }
}

// ---------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "search.html")]
struct SearchTemplate {
    active: &'static str,
    page_title: &'static str,
    items: Vec<SearchItem>,
}

async fn search(State(data): State<Arc<AppData>>) -> Result<Html<String>, AppError> {
    let mut items = Vec::new();

    for topic in &data.topics {
        let mut text = format!("{} {}", topic.title, topic.overview);
        text.push(' ');
        text.push_str(&topic.subtopics.join(" "));
        text.push(' ');
        text.push_str(&topic.concepts.join(" "));
        text.push(' ');
        text.push_str(&topic.practice_problems.join(" "));
        text.push(' ');
        text.push_str(
            &topic
                .resources
                .iter()
                .map(|resource| resource.title.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        );
        items.push(SearchItem {
            kind: "Topic".to_string(),
            kind_class: "kind-topic".to_string(),
            title: topic.title.clone(),
            subtitle: topic.short_title.clone(),
            url: format!("/topic/{}", topic.slug),
            haystack: text,
        });

        for subtopic in &topic.subtopics {
            items.push(SearchItem {
                kind: "Subtopic".to_string(),
                kind_class: "kind-subtopic".to_string(),
                title: subtopic.clone(),
                subtitle: topic.title.clone(),
                url: format!("/topic/{}#subtopics", topic.slug),
                haystack: format!("{} {} {}", topic.title, subtopic, topic.overview),
            });
        }
    }

    for day in &data.days {
        let topic_title = data
            .topic(&day.topic)
            .map(|topic| topic.title.as_str())
            .unwrap_or(day.topic.as_str());
        let mut text = format!(
            "{} {} {} {} {} {} {}",
            day.date_iso(),
            day.date_long(),
            topic_title,
            day.trainer,
            day.venue,
            day.subtopics.join(" "),
            day.tasks.join(" ")
        );
        if !day.notes.is_empty() {
            text.push(' ');
            text.push_str(&day.notes);
        }
        items.push(SearchItem {
            kind: "Date".to_string(),
            kind_class: "kind-date".to_string(),
            title: format!("{} · {}", day.date_short(), topic_title),
            subtitle: format!("Day {} · {}", day.day_number, day.time_range()),
            url: format!("/day/{}", day.date_iso()),
            haystack: text,
        });
    }

    items.sort_by_key(|item| item.title.to_lowercase());
    let template = SearchTemplate {
        active: "search",
        page_title: "Search",
        items,
    };
    render(template)
}

// ---------------------------------------------------------------------------
// Health + fallback
// ---------------------------------------------------------------------------

async fn healthz() -> &'static str {
    "ok"
}

#[derive(Template)]
#[template(path = "404.html")]
struct NotFoundTemplate {
    active: &'static str,
    page_title: &'static str,
    message: String,
}

async fn not_found() -> impl IntoResponse {
    let template = NotFoundTemplate {
        active: "",
        page_title: "Page not found",
        message: "The page you requested does not exist.".to_string(),
    };
    match template.render() {
        Ok(html) => (StatusCode::NOT_FOUND, Html(html)).into_response(),
        Err(error) => {
            tracing::error!(error = %error, "could not render 404 page");
            (StatusCode::NOT_FOUND, "Page not found").into_response()
        }
    }
}

fn status_value(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Upcoming => "upcoming",
        SessionStatus::Done => "done",
    }
}
