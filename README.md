# Placement Training Hub

A data-driven placement training website for December 2026, built with **Rust + Axum + Askama**. It has a dashboard, month calendar/timeline schedule, per-day and per-topic pages, a localStorage progress tracker, interview prep, search, dark mode, print styles and an iCalendar export.

## Quick start

Requirements: Rust stable. From this directory:

```powershell
cargo run
```

Then open <http://localhost:3000>.

Useful variants:

```powershell
# Choose another port locally
$env:PTH_PORT = "8080"; cargo run

# Read data from another directory
$env:PTH_DATA_DIR = "C:\path\to\my-data"; cargo run

# Quality checks
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
```

The server logs requests and loaded data counts. `GET /healthz` returns `ok`. When a hosting platform sets `PORT` (Render does), it takes precedence over `PTH_PORT`.

## Editing the timetable

All content is in `data/` and is loaded and validated at startup. If a file is malformed, the app exits with a message naming the file and the problem.

### `data/schedule.toml`

```toml
[[day]]
date = "2026-12-08"          # YYYY-MM-DD, unique
day_number = 8              # unique, greater than zero
topic = "dsa"               # must match a topic slug in topics.toml
subtopics = ["Graphs", "BFS"]
start = "09:00"             # HH:MM, must be before end
end = "12:00"
trainer = "Arun Menon"
mode = "offline"            # online | offline
venue = "Lab 2"
status = "upcoming"         # upcoming | done
prerequisites = ["Laptop"]
tasks = ["Finish the BFS worksheet"]
notes = "Bring a charger."
```

The file currently contains a realistic placeholder timetable marked **TODO: replace with real timetable**. Delete or edit the `[[day]]` entries freely. Dates are sorted automatically.

### `data/topics.toml`

Each `[[topic]]` needs:

- `slug`, `title`, `short_title`, `color` (`#RRGGBB`), `icon`
- `overview`, `learning_outcomes`, `subtopics`, `concepts`
- `practice_problems`, `tips`
- `[[topic.syllabus]]` sections and `[[topic.resources]]` links

The same file also contains the interview question bank (`[[interview_question]]`) and the resume/GitHub/portfolio checklists (`[[checklist]]`).

After editing, restart the server (or let a dev reloader restart it). No Rust changes are needed.

## Routes

| Route | Description |
|---|---|
| `/` | Dashboard: today, next session, countdown, progress, topic cards |
| `/schedule` | Calendar + timeline, topic/status filters, jump-to-date |
| `/day/{date}` | Day plan, timings, trainer, venue, tasks, notes, prev/next |
| `/topic/{slug}` | Full topic details and its training dates |
| `/progress` | Subtopic and daily-task checkboxes saved in localStorage |
| `/interview` | Question bank with collapsible answers and application checklist |
| `/search` | Instant client-side search across topics, subtopics and dates |
| `/schedule.ics` | Calendar export for Google Calendar / Apple Calendar |
| `/healthz` | Health check |

## Project structure

```
Cargo.toml
data/
  schedule.toml
  topics.toml
src/
  main.rs       # startup, configuration, logging, graceful shutdown
  models.rs     # TOML models, validation, date helpers, tests
  routes.rs     # Axum handlers, view models and Askama templates
  ics.rs        # iCalendar generation and tests
templates/      # Askama templates (compiled into the binary)
static/
  css/style.css
  js/app.js
```

## Notes

- “Today” is detected in **Asia/Kolkata**, matching the training timezone.
- Progress is stored per browser under `pth-progress-v1`; interview checklist state uses `pth-prep-v1`. Nothing is sent to the server.
- The calendar export uses `TZID=Asia/Kolkata` with an embedded `VTIMEZONE`.
- No Node.js or frontend build step is required.

## Docker

```powershell
docker build -t placement-training-hub .
docker run --rm -p 3000:3000 placement-training-hub
```

## Deploying for free

### Fly.io

1. Install `flyctl` and sign in: `fly auth signup` (or `fly auth login`).
2. From this directory: `fly launch --no-deploy` and accept a small shared machine.
3. Set the internal port to `3000` and keep the Dockerfile.
4. Deploy: `fly deploy`.
5. Open the generated URL. `fly logs` shows request logs.

The app binds to `0.0.0.0:$PTH_PORT`, which is exactly what a container platform needs. Data is read-only at runtime, so edits to `data/` require a redeploy.

### Shuttle

Shuttle is Rust-native and a good fit if you prefer `cargo shuttle deploy`. It expects a Shuttle runtime entry point, so you would wrap the Axum router in a Shuttle service (see Shuttle's Axum examples) or deploy the existing binary as a Docker service. The Docker/Fly.io path above needs no code changes.

### Render / Railway

Both can build the included Dockerfile directly. Expose port `3000`, set `PTH_PORT=3000`, and deploy. Free tiers may sleep when idle.

## Tests

`cargo test` covers date lookup, month arithmetic, ICS event generation, ICS escaping and line folding.
