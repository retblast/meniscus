//! Month-grid calendar widget, locale lookup and agenda adapter.
//!
//! Meniscus owns the month grid, day cells, locale model/parser, locale
//! shelling, month shifting, agenda presentation and the default `khal`
//! agenda reader. Applications supply the current clock and host surface;
//! they can use [`AgendaState::read_khal`] or supply their own
//! [`AgendaState`] from another provider.
//!
//! `CalendarLocale::parse` parses the output of the POSIX `locale`
//! `first_weekday`, `week-1stday`, `abday` and `mon` queries.
//! `AgendaState::read_khal` / [`read_khal_agenda`] read upcoming events from
//! `khal list --json`, with a bounded command lifetime.
use std::io::Read;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use chrono::{Datelike, Months, Weekday};
use gpui::{App, FontWeight, Role, Stateful, Window, div, prelude::*, px};

pub use chrono::NaiveDate;

use crate::theme::{Tokens, controls, materials, pebble};

/// Callback invoked when a day cell is chosen.
type DaySelectHandler = Rc<dyn Fn(NaiveDate, &mut Window, &mut App)>;

/// Localized weekday and month names plus the first weekday column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarLocale {
    /// First weekday as days from Sunday: 0 = Sunday, 1 = Monday, ..., 6 = Saturday.
    pub first_weekday: u32,
    /// Seven abbreviated weekday names starting at Sunday.
    pub weekdays: Vec<String>,
    /// Twelve month names starting at January.
    pub months: Vec<String>,
}

impl Default for CalendarLocale {
    fn default() -> Self {
        Self {
            first_weekday: Weekday::Mon.num_days_from_sunday(),
            weekdays: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            months: [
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
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        }
    }
}

impl CalendarLocale {
    /// Read the current locale's weekday and month names through the POSIX
    /// `locale` command. Returns `None` when the command is unavailable or
    /// its output is malformed; callers fall back to [`CalendarLocale::default`].
    pub fn read() -> Option<Self> {
        let output = run_bounded(
            "locale",
            &["first_weekday", "week-1stday", "abday", "mon"],
            Duration::from_secs(1),
        )
        .ok()?;
        Self::parse(&output)
    }

    /// Parse `first_weekday`, `week-1stday`, `abday` and `mon` from one
    /// `locale` invocation. Returns `None` for malformed output.
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let weekday: u32 = lines.next()?.trim().parse().ok()?;
        let base = match lines.next()?.trim() {
            "19971130" => Weekday::Sun,
            "19971201" => Weekday::Mon,
            _ => return None,
        };
        if !(1..=7).contains(&weekday) {
            return None;
        }
        let weekdays: Vec<_> = lines.next()?.split(';').map(str::to_owned).collect();
        let months: Vec<_> = lines.next()?.split(';').map(str::to_owned).collect();
        if weekdays.len() != 7 || months.len() != 12 {
            return None;
        }
        Some(Self {
            first_weekday: (base.num_days_from_sunday() + weekday - 1) % 7,
            weekdays,
            months,
        })
    }

    /// The weekday label for grid column `column`.
    pub fn weekday(&self, column: usize) -> &str {
        let index = ((self.first_weekday + column as u32) % 7) as usize;
        self.weekdays.get(index).map_or("", String::as_str)
    }

    /// The month name for `month0` (`0..=11`).
    pub fn month_name(&self, month0: u32) -> &str {
        self.months.get(month0 as usize).map_or("", String::as_str)
    }
}

/// One agenda entry supplied by the application.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CalendarEvent {
    pub title: String,
    pub uid: String,
    pub start: String,
    pub all_day: bool,
}

impl CalendarEvent {
    /// The readable time line shown under the title.
    pub fn time_label(&self) -> String {
        if self.all_day {
            format!("{} · All day", self.start)
        } else {
            self.start.clone()
        }
    }
}

/// Agenda read state supplied by the application.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum AgendaState {
    #[default]
    Loading,
    Unavailable,
    Ready(Vec<CalendarEvent>),
}

/// The maximum time the `khal` agenda read may take.
pub const KHAL_AGENDA_TIMEOUT: Duration = Duration::from_secs(2);

impl AgendaState {
    /// Read the default `khal` agenda. Missing tools, timeouts and parse
    /// failures become [`AgendaState::Unavailable`].
    pub fn read_khal() -> Self {
        match read_khal_agenda() {
            Ok(events) => Self::Ready(events),
            Err(_) => Self::Unavailable,
        }
    }
}

/// Parse one `khal list --json` output stream into unique upcoming events,
/// capped at 12 entries. Repeated occurrences of a recurring event stay
/// distinct because both `uid` and `start` are part of the dedupe key.
pub fn parse_khal_agenda(output: &str) -> meniscus_core::Result<Vec<CalendarEvent>> {
    let mut events: Vec<CalendarEvent> = Vec::new();
    let arrays = serde_json::Deserializer::from_str(output).into_iter::<serde_json::Value>();
    for array in arrays {
        let array = array.map_err(|error| {
            meniscus_core::Error::custom(format!("invalid khal agenda JSON: {error}"))
        })?;
        let Some(items) = array.as_array() else {
            continue;
        };
        for item in items {
            let uid = item
                .get("uid")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let start = item
                .get("start-long")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            if events
                .iter()
                .any(|event| event.uid == uid && event.start == start)
            {
                continue;
            }
            let title = item
                .get("title")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let all_day = match item.get("all-day") {
                Some(serde_json::Value::Bool(value)) => *value,
                Some(serde_json::Value::String(value)) => value.eq_ignore_ascii_case("true"),
                _ => false,
            };
            events.push(CalendarEvent {
                title,
                uid: uid.to_owned(),
                start: start.to_owned(),
                all_day,
            });
            if events.len() == 12 {
                return Ok(events);
            }
        }
    }
    Ok(events)
}

/// Run `khal list --json` and parse the events for today and the next
/// seven days.
pub fn read_khal_agenda() -> meniscus_core::Result<Vec<CalendarEvent>> {
    let output = run_bounded(
        "khal",
        &[
            "list",
            "--json",
            "title",
            "--json",
            "uid",
            "--json",
            "start-long",
            "--json",
            "all-day",
            "today",
            "7d",
        ],
        KHAL_AGENDA_TIMEOUT,
    )?;
    parse_khal_agenda(&output)
}

/// Run a child process with a bounded lifetime and capture stdout.
fn run_bounded(program: &str, args: &[&str], timeout: Duration) -> meniscus_core::Result<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| meniscus_core::Error::custom(format!("cannot run {program}: {error}")))?;
    let out = read_pipe("meniscus-calendar-stdout".into(), child.stdout.take());
    let err = read_pipe("meniscus-calendar-stderr".into(), child.stderr.take());
    let (out, err) = match (out, err) {
        (Ok(out), Ok(err)) => (out, err),
        (out, err) => {
            let _ = child.kill();
            let _ = child.wait();
            let error = match (out, err) {
                (Err(error), Ok(err)) => {
                    let _ = join_pipe(err);
                    error
                }
                (Ok(out), Err(error)) => {
                    let _ = join_pipe(out);
                    error
                }
                (Err(error), Err(_)) => error,
                (Ok(_), Ok(_)) => unreachable!(),
            };
            return Err(error.into());
        }
    };
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(Some(status)),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Ok(None);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(error);
            }
        }
    };
    let out_bytes = join_pipe(out);
    let err_bytes = join_pipe(err);
    match status {
        Ok(Some(status)) if status.success() => {
            Ok(String::from_utf8_lossy(&out_bytes).into_owned())
        }
        Ok(Some(_)) => Err(meniscus_core::Error::custom(
            String::from_utf8_lossy(&err_bytes).into_owned(),
        )),
        Ok(None) => Err(meniscus_core::Error::custom(format!("{program} timed out"))),
        Err(error) => Err(error.into()),
    }
}

fn join_pipe(handle: Option<std::thread::JoinHandle<Vec<u8>>>) -> Vec<u8> {
    handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default()
}

fn read_pipe(
    name: String,
    pipe: Option<impl Read + Send + 'static>,
) -> std::io::Result<Option<std::thread::JoinHandle<Vec<u8>>>> {
    pipe.map(|pipe| {
        std::thread::Builder::new().name(name).spawn(move || {
            let mut buffer = Vec::new();
            let mut reader = std::io::BufReader::new(pipe);
            let _ = reader.read_to_end(&mut buffer);
            buffer
        })
    })
    .transpose()
}

/// Month selection, locale and scroll state for one calendar view.
#[derive(Default)]
pub struct CalendarState {
    month: Option<NaiveDate>,
    selected: Option<NaiveDate>,
    pub locale: CalendarLocale,
    pub scroll: controls::PageScroll,
}

impl CalendarState {
    /// The month being shown, defaulting to the current day's month.
    pub fn shown(&self, today: NaiveDate) -> NaiveDate {
        self.month.unwrap_or(today)
    }

    /// Move the shown month by `months`. Zero returns to `today`'s month.
    pub fn move_month(&mut self, months: i8, today: NaiveDate) {
        if months == 0 {
            self.month = None;
        } else {
            self.month = shift_month(self.shown(today), months);
        }
    }

    /// The chosen day, defaulting to `today`.
    pub fn selected(&self, today: NaiveDate) -> NaiveDate {
        self.selected.unwrap_or(today)
    }

    /// Choose a day from the month grid.
    pub fn select(&mut self, date: NaiveDate) {
        self.selected = Some(date);
    }

    /// Replace the locale, for example after a background `locale` read.
    pub fn set_locale(&mut self, locale: CalendarLocale) {
        self.locale = locale;
    }

    /// Reset to the current month.
    pub fn reset_month(&mut self) {
        self.month = None;
    }
}

/// Shift `date` to the first day of the month `months` away.
pub fn shift_month(date: NaiveDate, months: i8) -> Option<NaiveDate> {
    let first = date.with_day(1)?;
    let offset = Months::new(u32::from(months.unsigned_abs()));
    if months < 0 {
        first.checked_sub_months(offset)
    } else {
        first.checked_add_months(offset)
    }
}

/// The 42 cells of a six-week month grid, starting at `first_weekday`.
pub fn month_cells(date: NaiveDate, first_weekday: u32) -> [Option<NaiveDate>; 42] {
    let Some(first) = date.with_day(1) else {
        return [None; 42];
    };
    let offset = (7 + first.weekday().num_days_from_sunday() - first_weekday) % 7;
    std::array::from_fn(|cell| {
        let day = u32::try_from(cell).ok()?.checked_sub(offset)? + 1;
        first.with_day(day)
    })
}

/// Render the month grid for `shown`, highlighting `today`.
pub fn month_grid(
    today: NaiveDate,
    shown: NaiveDate,
    locale: &CalendarLocale,
    tokens: &Tokens,
) -> gpui::Stateful<gpui::Div> {
    month_grid_interactive(today, today, shown, locale, tokens, None)
}

fn month_grid_interactive(
    today: NaiveDate,
    selected: NaiveDate,
    shown: NaiveDate,
    locale: &CalendarLocale,
    tokens: &Tokens,
    on_select: Option<DaySelectHandler>,
) -> gpui::Stateful<gpui::Div> {
    let (_, _, secondary) = materials::frost_palette(tokens);
    let today_ink = materials::to_rgba(tokens.accent_ink);
    let month_name = locale.month_name(shown.month0());
    let mut days = div()
        .id("calendar-month")
        .role(Role::Grid)
        .aria_label(format!("{month_name} {}", shown.year()))
        .flex()
        .flex_col()
        .gap_1();
    days = days.child(div().flex().gap_1().children((0..7).map(|column| {
        div()
            .flex_1()
            .min_w(px(0.))
            .text_center()
            .truncate()
            .text_color(secondary)
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(locale.weekday(column).to_owned())
    })));
    let cells = month_cells(shown, locale.first_weekday);
    for (row_number, row) in cells.as_chunks::<7>().0.iter().enumerate() {
        days = days.child(
            div()
                .id(("calendar-week", row_number))
                .role(Role::Row)
                .flex_shrink_0()
                .text_size(px(13.))
                .flex()
                .gap_1()
                .children(row.iter().map(|day| {
                    let cell = div()
                        .flex_1()
                        .min_w(px(0.))
                        .min_h(px(tokens.controls.target))
                        .flex()
                        .items_center()
                        .justify_center();
                    if let Some(day) = day {
                        let is_today = *day == today;
                        let is_selected = *day == selected;
                        let today_label = if is_today { ", today" } else { "" };
                        let selected_label = if is_selected { ", selected" } else { "" };
                        let label = format!(
                            "{month_name} {}, {}{today_label}{selected_label}",
                            day.day(),
                            day.year()
                        );
                        let radius = tokens.inset_radius();
                        let number = div()
                            .when(is_selected || is_today, |number| {
                                number
                                    .text_color(today_ink)
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .child(day.day().to_string());
                        let column = div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(1.))
                            .child(number)
                            .when(is_today, |column| {
                                column.child(div().size(px(4.)).rounded_full().bg(today_ink))
                            });
                        let style = if is_today && !is_selected {
                            pebble::Style::default().raised(tokens)
                        } else {
                            pebble::Style::default()
                        };
                        let mut button = pebble::control_with_face(
                            format!("calendar-day-{}", day.day()),
                            label,
                            column,
                            None,
                            Some(is_selected),
                            true,
                            style,
                            Role::GridCell,
                            radius,
                            px(0.),
                            tokens,
                        )
                        .w(px(tokens.controls.target))
                        .aria_selected(is_selected);
                        if let Some(on_select) = on_select.clone() {
                            let date = *day;
                            button =
                                button.on_click(move |_, window, cx| on_select(date, window, cx));
                        } else {
                            button = button.tab_index(-1);
                        }
                        cell.child(button)
                    } else {
                        cell
                    }
                })),
        );
    }
    days
}

/// Render the application-supplied agenda list.
pub fn agenda_list(agenda: &AgendaState) -> Stateful<gpui::Div> {
    let list = div()
        .id("calendar-agenda")
        .role(Role::List)
        .aria_label("Upcoming events")
        .flex()
        .flex_col()
        .gap_1();
    match agenda {
        AgendaState::Loading => list.child("Reading agenda…"),
        AgendaState::Unavailable => list.child("Agenda unavailable"),
        AgendaState::Ready(events) if events.is_empty() => list.child("No upcoming events"),
        AgendaState::Ready(events) => {
            list.children(events.iter().enumerate().map(|(index, event)| {
                let time = event.time_label();
                div()
                    .id(("agenda-event", index))
                    .role(Role::ListItem)
                    .aria_label(format!("{}, {time}", event.title))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(event.title.clone()),
                    )
                    .child(time)
            }))
        }
    }
}

/// Render the calendar page: month header, previous/today/next controls,
/// month grid and the application-supplied agenda list.
///
/// `on_move` receives `-1` for previous month, `0` for today and `1` for next
/// month. The application updates [`CalendarState`] in its own state and
/// renders again.
pub fn calendar_page(
    calendar: &CalendarState,
    today: NaiveDate,
    agenda: &AgendaState,
    tokens: &Tokens,
    on_move: impl Fn(i8, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    calendar_page_with_selection(calendar, today, agenda, tokens, on_move, |_, _, _| {})
}

/// Render the calendar page with a callback when a day cell is chosen.
pub fn calendar_page_with_selection(
    calendar: &CalendarState,
    today: NaiveDate,
    agenda: &AgendaState,
    tokens: &Tokens,
    on_move: impl Fn(i8, &mut Window, &mut App) + 'static,
    on_select: impl Fn(NaiveDate, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let shown = calendar.shown(today);
    let selected = calendar.selected(today);
    let on_select: DaySelectHandler = Rc::new(on_select);
    let month_name = calendar.locale.month_name(shown.month0());
    let on_move = Rc::new(on_move);
    let move_controls = div().flex().justify_between().gap_2().children(
        [(-1, "Previous month"), (0, "Today"), (1, "Next month")]
            .into_iter()
            .map(|(months, label)| {
                let on_move = on_move.clone();
                pebble::button(
                    label,
                    label,
                    label,
                    None,
                    true,
                    tokens,
                    move |_, window, cx| on_move(months, window, cx),
                )
            }),
    );
    let body = div()
        .id("calendar-page")
        .flex_1()
        .min_h(px(0.))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{month_name} {}", shown.year())),
        )
        .child(move_controls)
        .child(month_grid_interactive(
            today,
            selected,
            shown,
            &calendar.locale,
            tokens,
            Some(on_select),
        ))
        .child("Next seven days")
        .child(agenda_list(agenda));
    let body = controls::ring_room(body, controls::FocusShape::Rectangle, tokens);
    let body = controls::reveal_focus(body, &calendar.scroll, tokens);
    div()
        .id("calendar-page-shell")
        .relative()
        .flex()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .child(body)
        .child(crate::scrollbar::scrollbar_for_page(
            "calendar-scrollbar",
            &calendar.scroll,
            crate::scrollbar::ScrollbarAxis::Vertical,
            crate::scrollbar::ScrollbarStyle::from_tokens(tokens),
            tokens,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_calendar_month_cells_handles_leap_day_and_week_start() -> Result<(), String> {
        let february = NaiveDate::from_ymd_opt(2024, 2, 29).ok_or("Should have a leap day")?;
        let march = NaiveDate::from_ymd_opt(2024, 3, 1).ok_or("Should have March")?;
        let monday = month_cells(february, 1);
        let sunday = month_cells(february, 0);
        assert_eq!(monday[3].map(|date| date.day()), Some(1));
        assert_eq!(sunday[4].map(|date| date.day()), Some(1));
        assert_eq!(monday[31], Some(february));
        assert!(monday[32].is_none());
        assert_eq!(shift_month(february, 1), Some(march));
        assert_eq!(
            shift_month(march, -3).map(|date| (date.year(), date.month())),
            Some((2023, 12))
        );
        Ok(())
    }

    #[test]
    fn test_ui_calendar_locale_parse_and_weekday_order() -> Result<(), String> {
        let locale = CalendarLocale::parse("2\n19971130\nSun;Mon;Tue;Wed;Thu;Fri;Sat\nJan;Feb;Mar;Apr;May;Jun;Jul;Aug;Sep;Oct;Nov;Dec")
            .ok_or("Should parse locale")?;
        assert_eq!(locale.first_weekday, 1);
        assert_eq!(locale.weekday(0), "Mon");
        assert_eq!(locale.weekday(6), "Sun");
        assert_eq!(locale.month_name(1), "Feb");
        assert!(CalendarLocale::parse("bad").is_none());
        Ok(())
    }

    #[test]
    fn test_ui_calendar_state_moves_and_resets_month() -> Result<(), String> {
        let today = NaiveDate::from_ymd_opt(2024, 2, 29).ok_or("date")?;
        let mut calendar = CalendarState::default();
        calendar.move_month(1, today);
        assert_eq!(
            calendar.shown(today),
            NaiveDate::from_ymd_opt(2024, 3, 1).ok_or("date")?
        );
        let chosen = NaiveDate::from_ymd_opt(2024, 3, 12).ok_or("date")?;
        calendar.select(chosen);
        assert_eq!(calendar.selected(today), chosen);
        calendar.reset_month();
        assert_eq!(calendar.shown(today), today);
        assert_eq!(calendar.selected(today), chosen);
        Ok(())
    }

    #[test]
    fn test_ui_calendar_khal_parse_keeps_repeat_occurrences() -> Result<(), String> {
        let events = parse_khal_agenda(
            r#"
            [{"uid":"holiday","title":"Holiday","start-long":"2024-02-28","all-day":"True"}]
            [{"uid":"holiday","title":"Holiday","start-long":"2024-02-28","all-day":"True"},
             {"uid":"lesson","title":"Lesson","start-long":"2024-02-29 09:00","all-day":"False"}]
            [{"uid":"lesson","title":"Lesson","start-long":"2024-03-01 09:00","all-day":"False"}]
            "#,
        )
        .map_err(|error| error.to_string())?;
        assert_eq!(events.len(), 3);
        assert!(events[0].all_day);
        assert_eq!(events[1].uid, events[2].uid);
        assert_ne!(events[1].start, events[2].start);
        Ok(())
    }

    #[test]
    fn test_ui_calendar_event_time_label() {
        let event = CalendarEvent {
            title: "Holiday".into(),
            uid: "holiday".into(),
            start: "2024-02-28".into(),
            all_day: true,
        };
        assert_eq!(event.time_label(), "2024-02-28 · All day");
    }
}
