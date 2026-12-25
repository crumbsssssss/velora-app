//! More widgets: who is working, a focus timer, quick buttons, the pet, git, GitHub, your PC, a calendar, the
//! weather, music and GIFs. What takes long is done beside the drawing, and never while nobody sees the widget.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use chrono::{Datelike, Local, NaiveDate};
use eframe::egui::{self, Align, Align2, Id, Layout, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};

use crate::look::{self, Icon, icon_button, mix, now, text, title};
use crate::space::{Card, Kind, Part};
use crate::widget::field;

type Words = Result<String, String>;

/// One chat, for the widget that shows who is working and for the pet.
#[derive(Clone, PartialEq)]
struct Row {
    id: u64,
    canvas: u64,
    ai: String,
    name: String,
    state: State,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Needs,
    Works,
    Done,
    Quiet,
}

/// What a widget asks the app to do.
#[derive(Clone)]
enum Ask {
    GoTo(u64, u64),
    Send(u64, String),
}

fn ask(ui: &Ui, what: Ask) {
    ui.data_mut(|data| data.get_temp_mut_or_default::<Vec<Ask>>(Id::unique("widget asks")).push(what));
    ui.ctx().request_repaint();
}

impl crate::app::Velora {
    /// Once for each picture: tells the widgets about the chats, and does what they ask.
    pub fn run_widgets(&mut self, ctx: &egui::Context) {
        let mut rows = Vec::new();
        for canvas in &self.saved.canvases {
            for card in canvas.cards.iter().filter(|card| card.kind == Kind::Chat && (!card.parts.is_empty() || card.busy())) {
                let state = if card.needs_you() { State::Needs } else if card.busy() { State::Works } else if matches!(card.parts.last(), Some(Part::Done { .. })) { State::Done } else { State::Quiet };
                rows.push(Row { id: card.id, canvas: canvas.id, ai: card.ai.clone(), name: card.name.clone(), state });
            }
        }
        rows.sort_by_key(|row| row.state);
        let asks = ctx.data_mut(|data| {
            data.insert_temp(Id::unique("widget rows"), Arc::new(rows));
            std::mem::take(data.get_temp_mut_or_default::<Vec<Ask>>(Id::unique("widget asks")))
        });
        // Git looks at the folder of the chat it is wired to.
        let canvas = self.canvas();
        let wired: Vec<(u64, Vec<u64>)> = canvas.cards.iter().filter(|card| ["git", "buttons"].contains(&card.ai.as_str())).map(|card| (card.id, canvas.chats_at(card.id))).collect();
        for (id, chats) in wired {
            let folder = chats.first().and_then(|chat| canvas.card(*chat)).map(|chat| chat.folder.clone());
            let Some(card) = canvas.card_mut(id) else { continue };
            card.live.wired = chats.len();
            if let Some(folder) = folder.filter(|_| card.ai == "git") {
                card.folder = folder;
            }
        }
        for what in asks {
            match what {
                Ask::GoTo(canvas, id) => {
                    if self.canvas().id != canvas {
                        self.open_tab(canvas);
                    }
                    self.go_to(id);
                }
                Ask::Send(widget, words) => {
                    for chat in self.canvas().chats_at(widget) {
                        self.you_say(chat, words.clone(), Vec::new(), ctx);
                    }
                }
            }
        }
    }
}

/// Something that takes a while, done again after some time.
#[derive(Clone, Default)]
struct Job(Arc<Mutex<Work>>);

#[derive(Default)]
struct Work {
    started: Option<Instant>,
    busy: bool,
    got: Option<Words>,
}

fn job_at(ctx: &egui::Context, name: &str, about: &str) -> Job {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<Job>(Id::unique(("widget job", name, about))).clone())
}

fn job(ui: &Ui, name: &str, about: &str, every: u64, work: impl FnOnce() -> Words + Send + 'static) -> Option<Words> {
    let ctx = ui.ctx();
    let job = job_at(ctx, name, about);
    let mut inside = job.0.lock().unwrap();
    // (What went wrong is tried again sooner.)
    let every = if matches!(inside.got, Some(Err(_))) { every.min(60) } else { every };
    if !cfg!(test) && !inside.busy && inside.started.is_none_or(|at| at.elapsed().as_secs() >= every) {
        (inside.started, inside.busy) = (Some(Instant::now()), true);
        let (job, ctx) = (job.clone(), ctx.clone());
        std::thread::spawn(move || {
            let got = work();
            let mut inside = job.0.lock().unwrap();
            (inside.busy, inside.got) = (false, Some(got));
            ctx.request_repaint();
        });
    }
    ctx.request_repaint_after_secs(every as f32);
    inside.got.clone()
}

/// A made-up answer, for the pictures of the tests.
#[cfg(test)]
pub fn put(ctx: &egui::Context, name: &str, about: &str, words: &str) {
    job_at(ctx, name, about).0.lock().unwrap().got = Some(Ok(words.into()));
}

pub fn show(ui: &mut Ui, card: &mut Card, k: f32) {
    ui.spacing_mut().interact_size = vec2(40.0, 18.0) * k;
    match card.ai.as_str() {
        "work" => who(ui, card, k),
        "focus" => focus(ui, card, k),
        "buttons" => buttons(ui, card, k),
        "pet" => pet(ui, k),
        "git" => git(ui, card, k),
        "github" => github(ui, card, k),
        "pc" => computer(ui, card, k),
        "calendar" => calendar(ui, card, k),
        "weather" => weather(ui, card, k),
        "music" => music(ui, card, k),
        _ => gif(ui, card, k),
    }
}

/// What an AI reads about it.
pub fn about(card: &Card) -> String {
    let name = crate::widget::WIDGETS.iter().find(|widget| widget.0 == card.ai).map_or("widget", |widget| widget.1);
    let seen = match card.ai.as_str() {
        "calendar" | "buttons" => card.text.as_str(),
        "focus" | "pet" | "gif" => "",
        _ => card.live.seen.as_str(),
    };
    if seen.trim().is_empty() { format!("The user's widget \"{name}\". Nothing to read on it now.") } else { format!("The user's widget \"{name}\":\n{}", seen.chars().take(3000).collect::<String>()) }
}

fn say(ui: &mut Ui, words: &str, size: f32, color: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(words).font(text(size)).color(color)).wrap());
}

fn cut(ui: &mut Ui, words: &str, font: egui::FontId, color: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(words).font(font).color(color)).truncate());
}

/// The answer of a job, or a word about why there is none.
fn got(ui: &mut Ui, answer: Option<Words>, k: f32) -> Option<String> {
    match answer {
        Some(Ok(words)) => return Some(words),
        Some(Err(why)) => say(ui, &why, 12.5 * k, now().dim),
        None => say(ui, "One moment...", 12.5 * k, now().faint),
    }
    None
}

fn who(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let rows: Arc<Vec<Row>> = ui.data(|data| data.get_temp(Id::unique("widget rows"))).unwrap_or_default();
    let word = |state| match state {
        State::Needs => "Needs you",
        State::Works => "Working",
        State::Done => "Done",
        State::Quiet => "Quiet",
    };
    card.live.seen = rows.iter().take(40).map(|row| format!("{}: {}", row.name, word(row.state))).collect::<Vec<_>>().join("\n");
    if rows.is_empty() {
        return say(ui, "Your chats show up here when you talk to them.", 12.5 * k, look.faint);
    }
    crate::card::scroll(ui, card.live.wheel, k, "who", egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0 * k;
        for row in rows.iter() {
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0 * k, 28.0 * k), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}, {}", row.name, word(row.state))));
            let warm = look::warm(ui, &response);
            ui.painter().rect_filled(rect, 7.0 * k, mix(look.raised, look.text, 0.06).gamma_multiply(warm));
            look::ai_mark(ui.painter(), pos2(rect.left() + 13.0 * k, rect.center().y), 14.0 * k, &row.ai);
            let loud = row.state <= State::Works;
            let right = ui.painter().text(pos2(rect.right() - 8.0 * k, rect.center().y), Align2::RIGHT_CENTER, word(row.state), text(11.5 * k), if loud { look.text } else { look.faint });
            let mut job = egui::text::LayoutJob::simple_singleline(row.name.clone(), text(13.0 * k), look.text);
            job.wrap = egui::text::TextWrapping::truncate_at_width((right.left() - rect.left() - 34.0 * k).max(10.0));
            let galley = ui.painter().layout_job(job);
            ui.painter().galley(pos2(rect.left() + 26.0 * k, rect.center().y - galley.size().y / 2.0), galley, look.text);
            if row.state == State::Works {
                // A thin line runs along while it works.
                let part = (ui.input(|input| input.time) * 0.6).fract() as f32;
                let (left, wide) = (rect.left() + 26.0 * k, rect.width() - 34.0 * k);
                ui.painter().hline(egui::Rangef::new(left + wide * (part - 0.25).max(0.0), left + wide * part), rect.bottom() - 1.0, egui::Stroke::new(1.2 * k, look.dim));
                ui.ctx().request_repaint_after_secs(1.0 / 30.0);
            }
            if response.on_hover_text("Go to this chat").clicked() {
                ask(ui, Ask::GoTo(row.canvas, row.id));
            }
        }
    });
}

/// Where the timer is: 0 waits, 1 works, 2 rests. Then when that ends, and how many rounds are done.
fn round(state: (u8, i64, u32), rest: i64, time: i64) -> (u8, i64, u32) {
    match state {
        (1, end, rounds) if time >= end + rest => (0, 0, rounds + 1),
        (1, end, rounds) if time >= end => (2, end + rest, rounds + 1),
        (2, end, rounds) if time >= end => (0, 0, rounds),
        same => same,
    }
}

/// "50 10" or "50/10": minutes of work and of rest.
fn two(words: &str) -> Option<(i64, i64)> {
    let all: Vec<i64> = words.split(|c: char| !c.is_ascii_digit()).filter(|part| !part.is_empty()).filter_map(|part| part.parse().ok()).collect();
    match all[..] {
        [work, rest] if (1..=600).contains(&work) && (1..=600).contains(&rest) => Some((work, rest)),
        _ => None,
    }
}

fn focus(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let time = Local::now().timestamp();
    let (work, rest) = two(&card.text).unwrap_or((25, 5));
    let mut parts = card.task.split(' ').map(|part| part.parse::<i64>().unwrap_or(0));
    let mut next = || parts.next().unwrap_or(0);
    let old = (next() as u8, next(), next() as u32);
    let (mut phase, mut end, mut rounds) = round(old, rest * 60, time);
    let whole = if phase == 2 { rest } else { work } * 60;
    let left = if phase == 0 { whole } else { (end - time).max(0) };
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(["Ready", "Focus", "Take a break"][phase.min(2) as usize]).font(text(12.5 * k)).color(look.dim));
        ui.label(RichText::new(format!("{:02}:{:02}", left / 60, left % 60)).font(title(42.0 * k)).color(look.text));
    });
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0 * k), Sense::hover());
    ui.painter().rect_filled(bar, 2.0 * k, look.raised);
    let done = 1.0 - left as f32 / whole as f32;
    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * done, bar.height())), 2.0 * k, look.text);
    ui.horizontal(|ui| {
        if phase == 0 {
            if look::button(ui, "Start", true, 0.9 * k).clicked() {
                (phase, end) = (1, time + work * 60);
            }
            for (work, rest) in [(25, 5), (50, 10)] {
                if look::button(ui, &format!("{work} / {rest}"), false, 0.9 * k).on_hover_text("Minutes of work / minutes of break").clicked() {
                    card.text = format!("{work} {rest}");
                }
            }
        } else if look::button(ui, "Stop", false, 0.9 * k).clicked() {
            (phase, end) = (0, 0);
        }
        if rounds > 0 {
            cut(ui, &if rounds == 1 { "1 round".into() } else { format!("{rounds} rounds") }, text(11.5 * k), look.faint);
        }
    });
    if phase == 0 {
        if let Some((work, rest)) = field(ui, card.id, "Your own: 40 / 8", k).and_then(|typed| two(&typed)) {
            (card.text, rounds) = (format!("{work} {rest}"), 0);
        }
    } else {
        ui.ctx().request_repaint_after_secs(1.0);
    }
    if (phase, end, rounds) != old {
        card.task = format!("{phase} {end} {rounds}");
    }
}

fn buttons(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let mut lines: Vec<String> = card.text.lines().map(String::from).collect();
    let mut gone = None;
    if card.live.wired == 0 {
        say(ui, "Pull a wire from a chat to here. Then one click sends a message to it.", 12.0 * k, look.faint);
    }
    let area = egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((ui.available_height() - 38.0 * k).max(20.0));
    crate::card::scroll(ui, card.live.wheel, k, "buttons", area, |ui| {
        for (at, line) in lines.iter().enumerate() {
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0 * k, 30.0 * k), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, line));
            let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
            ui.painter().rect_filled(rect.shrink(pressed), 8.0 * k, mix(look.raised, look.text, 0.07 * warm));
            look::lively(ui.painter(), pos2(rect.left() + 15.0 * k, rect.center().y), 13.0 * k, Icon::Bolt, mix(look.dim, look.text, warm), warm, pressed);
            let mut job = egui::text::LayoutJob::simple_singleline(line.clone(), text(13.0 * k), look.text);
            job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 58.0 * k);
            let galley = ui.painter().layout_job(job);
            ui.painter().galley(pos2(rect.left() + 28.0 * k, rect.center().y - galley.size().y / 2.0), galley, look.text);
            let off = Rect::from_center_size(pos2(rect.right() - 14.0 * k, rect.center().y), Vec2::splat(18.0 * k));
            let away = ui.interact(off, ui.id().with(("button off", at)), Sense::click());
            look::paint_button(ui, off, &away, Icon::Close, "Remove this button");
            if away.clicked() {
                gone = Some(at);
            } else if response.on_hover_text(line).clicked() && card.live.wired > 0 {
                ask(ui, Ask::Send(card.id, line.clone()));
            }
        }
    });
    if let Some(at) = gone {
        lines.remove(at);
    }
    lines.extend(field(ui, card.id, "A message, like: check my code", k));
    card.text = lines.join("\n");
}

fn pet(ui: &mut Ui, k: f32) {
    let rows: Arc<Vec<Row>> = ui.data(|data| data.get_temp(Id::unique("widget rows"))).unwrap_or_default();
    let works = rows.iter().filter(|row| row.state == State::Works).count();
    // It is happy for a moment when one gets done.
    let id = ui.id().with("pet");
    let time = ui.input(|input| input.time);
    let (before, mut glad): (usize, f64) = ui.data(|data| data.get_temp(id)).unwrap_or((0, -99.0));
    if works < before {
        glad = time;
    }
    ui.data_mut(|data| data.insert_temp(id, (works, glad)));
    let happy = time - glad < 6.0;
    let mood = if happy { look::Mood::Happy } else if works > 0 { look::Mood::Busy } else { look::Mood::Calm };
    let all = ui.available_rect_before_wrap();
    let size = (all.height() - 22.0 * k).min(all.width()).max(20.0);
    look::mascot(ui, Rect::from_center_size(pos2(all.center().x, all.top() + size / 2.0), Vec2::splat(size * 0.9)), mood);
    let words = if happy { "All done!".into() } else { match works { 0 => "Pet me".into(), 1 => "1 AI is working".into(), many => format!("{many} AIs are working") } };
    ui.painter().text(pos2(all.center().x, all.bottom() - 9.0 * k), Align2::CENTER_CENTER, words, text(12.0 * k), now().dim);
    if happy {
        ui.ctx().request_repaint_after_secs(1.0);
    }
}

fn git_words(folder: &Path) -> Words {
    let run = |args: &[&str]| {
        let mut command = std::process::Command::new("git");
        // (A folder can't make git start a program of its own here.)
        command.args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false"]).args(args).current_dir(folder).env("GIT_OPTIONAL_LOCKS", "0");
        let out = crate::ai::quiet(&mut command).stdin(std::process::Stdio::null()).output().map_err(|_| "Git is not on this computer.".to_string())?;
        if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).to_string()) } else { Err("This folder has no Git.".to_string()) }
    };
    let state = run(&["status", "--porcelain", "-b"])?;
    let last = run(&["log", "-1", "--format=%s (%cr)"]).unwrap_or_default();
    Ok(format!("{}\n{state}", last.trim()))
}

fn git(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    if let Some(folder) = card.live.media_pick.lock().unwrap().pop() {
        card.folder = folder;
    }
    if card.folder.as_os_str().is_empty() || (card.live.wired == 0 && card.folder == crate::ai::home()) {
        say(ui, "Pull a wire from a chat to here, or pick the folder of your project.", 12.5 * k, look.dim);
        if look::button(ui, "Pick a folder", false, 0.95 * k).clicked() {
            pick(card, ui.ctx(), true);
        }
        return;
    }
    let folder = card.folder.clone();
    let Some(words) = got(ui, job(ui, "git", &folder.display().to_string(), 5, move || git_words(&folder)), k) else {
        if card.live.wired == 0 && look::button(ui, "Another folder", false, 0.95 * k).clicked() {
            card.folder = Default::default();
        }
        return;
    };
    let mut lines = words.lines();
    let last = lines.next().unwrap_or_default();
    let branch = lines.next().unwrap_or_default().trim_start_matches("## ").trim_start_matches("No commits yet on ").split("...").next().unwrap_or_default();
    let files: Vec<&str> = lines.collect();
    ui.horizontal(|ui| {
        cut(ui, branch, look::bold(13.5 * k), look.text);
        cut(ui, &match files.len() { 0 => "all saved".into(), 1 => "1 file changed".into(), many => format!("{many} files changed") }, text(12.0 * k), look.dim);
    });
    if !last.is_empty() {
        cut(ui, &format!("Last: {last}"), text(12.0 * k), look.faint);
    }
    crate::card::scroll(ui, card.live.wheel, k, "git", egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
        ui.spacing_mut().item_spacing.y = 3.0 * k;
        for file in files.iter().take(200) {
            let Some((mark, name)) = file.split_at_checked(2) else { continue };
            let what = if mark.contains(['A', '?']) { "new" } else if mark.contains('D') { "gone" } else { "changed" };
            ui.horizontal(|ui| {
                ui.add_sized(vec2(52.0 * k, 16.0 * k), egui::Label::new(RichText::new(what).font(text(11.0 * k)).color(look.faint)));
                cut(ui, name.trim().trim_matches('"'), text(12.5 * k), look.text);
            });
        }
    });
    card.live.seen = words;
}

/// "owner/name", also from the address of its page.
fn project(words: &str) -> Option<String> {
    let words = words.trim().trim_start_matches("https://").trim_start_matches("github.com/");
    let mut parts = words.split('/');
    let (owner, name) = (parts.next()?, parts.next()?.trim_end_matches(".git"));
    let fine = |part: &str| !part.is_empty() && !part.starts_with('.') && part.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (fine(owner) && fine(name)).then(|| format!("{owner}/{name}"))
}

fn short(number: u64) -> String {
    match number {
        0..10_000 => number.to_string(),
        10_000..1_000_000 => format!("{:.1}k", number as f64 / 1e3),
        _ => format!("{:.1}M", number as f64 / 1e6),
    }
}

fn github(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let Some(name) = project(&card.text) else {
        say(ui, "Which project on GitHub?", 12.5 * k, look.dim);
        if let Some(new) = field(ui, card.id, "owner/project", k).and_then(|typed| project(&typed)) {
            card.text = new;
        }
        return;
    };
    let about = name.clone();
    let answer = job(ui, "github", &name, 600, move || {
        let page = crate::addons::json(&format!("https://api.github.com/repos/{about}"))?;
        let all = crate::addons::json(&format!("https://api.github.com/repos/{about}/releases?per_page=100"))?;
        let loads: u64 = all.as_array().into_iter().flatten().filter_map(|one| one["assets"].as_array()).flatten().filter_map(|file| file["download_count"].as_u64()).sum();
        Ok(format!("{} {} {loads}", page["stargazers_count"].as_u64().unwrap_or(0), page["forks_count"].as_u64().unwrap_or(0)))
    });
    title_row(ui, card, &name, k);
    let Some(words) = got(ui, answer, k) else { return };
    let numbers: Vec<u64> = words.split(' ').filter_map(|part| part.parse().ok()).collect();
    ui.columns(3, |columns| {
        for (at, name) in ["Stars", "Forks", "Downloads"].into_iter().enumerate() {
            columns[at].label(RichText::new(short(numbers.get(at).copied().unwrap_or(0))).font(title(24.0 * k)).color(look.text));
            columns[at].label(RichText::new(name).font(text(11.5 * k)).color(look.dim));
        }
    });
    card.live.seen = format!("{name}: stars, forks, downloads: {words}");
}

/// A name with a pencil next to it, to pick another one.
fn title_row(ui: &mut Ui, card: &mut Card, name: &str, k: f32) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Pencil, 20.0 * k, "Change it").clicked() {
                card.text.clear();
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| cut(ui, name, look::bold(13.0 * k), now().text));
        });
    });
}

/// How busy it is in percent, the memory in use and all of it, the free storage and all of it, in GB.
#[cfg(windows)]
fn computer_words() -> Words {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let times = || {
        let mut all = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 3];
        let [idle, kernel, user] = &mut all;
        unsafe { GetSystemTimes(idle, kernel, user) };
        all.map(|time| (time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64)
    };
    let from = times();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let to = times();
    let [idle, kernel, user] = std::array::from_fn(|at| to[at].saturating_sub(from[at]) as f64);
    // (The time of the kernel has the idle time in it.)
    let busy = (100.0 * (1.0 - idle / (kernel + user).max(1.0))).clamp(0.0, 100.0);
    let mut memory: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    memory.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    let (mut free, mut all) = (0u64, 0u64);
    let home: Vec<u16> = crate::ai::home().as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    unsafe {
        GlobalMemoryStatusEx(&mut memory);
        GetDiskFreeSpaceExW(home.as_ptr(), &mut free, &mut all, std::ptr::null_mut());
    }
    let big = |bytes: u64| bytes as f64 / 1_073_741_824.0;
    Ok(format!("{busy:.0} {:.1} {:.1} {:.0} {:.0}", big(memory.ullTotalPhys - memory.ullAvailPhys), big(memory.ullTotalPhys), big(free), big(all)))
}

#[cfg(not(windows))]
fn computer_words() -> Words {
    Err("This widget works on Windows only for now.".into())
}

fn computer(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let Some(words) = got(ui, job(ui, "pc", "", 3, computer_words), k) else { return };
    let part: Vec<f32> = words.split(' ').filter_map(|part| part.parse().ok()).collect();
    let [busy, used, memory, free, disk] = part[..] else { return };
    let rows = [("Processor", format!("{busy:.0}%"), busy), ("Memory", format!("{used:.1} of {memory:.0} GB"), used / memory.max(0.1) * 100.0), ("Storage", format!("{free:.0} GB free"), (1.0 - free / disk.max(1.0)) * 100.0)];
    for (at, (name, value, full)) in rows.iter().enumerate() {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0 * k), Sense::hover());
        ui.painter().text(rect.left_top() + vec2(0.0, 8.0 * k), Align2::LEFT_CENTER, name, text(12.5 * k), look.dim);
        ui.painter().text(rect.right_top() + vec2(0.0, 8.0 * k), Align2::RIGHT_CENTER, value, text(12.5 * k), look.text);
        // The bar glides to its new length.
        let shown = ui.ctx().animate_value_with_time(response.id.with(at), *full, 0.6);
        crate::usage::bar(ui, Rect::from_min_size(rect.left_top() + vec2(0.0, 18.0 * k), vec2(rect.width(), 4.0 * k)), shown as _, look.text);
    }
    card.live.seen = rows.iter().map(|(name, value, _)| format!("{name}: {value}")).collect::<Vec<_>>().join("\n");
}

fn calendar(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let today = Local::now().date_naive();
    let id = ui.id().with("calendar");
    let (mut away, mut day): (i32, NaiveDate) = ui.data(|data| data.get_temp(id)).unwrap_or((0, today));
    let month = today.year() * 12 + today.month0() as i32 + away;
    let Some(first) = NaiveDate::from_ymd_opt(month.div_euclid(12), month.rem_euclid(12) as u32 + 1, 1) else { return };
    ui.horizontal(|ui| {
        ui.label(RichText::new(first.format("%B %Y").to_string()).font(look::bold(13.5 * k)).color(look.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Right, 22.0 * k, "Next month").clicked() {
                away = (away + 1).min(1200);
            }
            if icon_button(ui, Icon::Back, 22.0 * k, "Month before").clicked() {
                away = (away - 1).max(-1200);
            }
            if away != 0 && look::button(ui, "Today", false, 0.8 * k).clicked() {
                (away, day) = (0, today);
            }
        });
    });
    let mut lines: Vec<String> = card.text.lines().map(String::from).collect();
    let (wide, high) = (ui.available_width() / 7.0, 27.0 * k);
    let (names, _) = ui.allocate_exact_size(vec2(wide * 7.0, 15.0 * k), Sense::hover());
    for (at, name) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
        ui.painter().text(pos2(names.left() + wide * (at as f32 + 0.5), names.center().y), Align2::CENTER_CENTER, name, text(10.5 * k), look.faint);
    }
    let before = first.weekday().num_days_from_monday() as i64;
    let days = first.iter_days().take_while(|day| day.month() == first.month()).count() as i64;
    let (grid, _) = ui.allocate_exact_size(vec2(wide * 7.0, high * ((before + days + 6) / 7) as f32), Sense::hover());
    for (at, one) in first.iter_days().take(days as usize).enumerate() {
        let place = at as i64 + before;
        let spot = Rect::from_min_size(grid.min + vec2(wide * (place % 7) as f32, high * (place / 7) as f32), vec2(wide, high));
        let response = ui.interact(spot, id.with(at), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, one.format("%-d %B").to_string()));
        let (warm, middle) = (look::warm(ui, &response), spot.center() - vec2(0.0, 1.5 * k));
        let fill = if one == today { look.text } else { mix(look.card, look.raised, if one == day { 1.0 } else { warm }) };
        ui.painter().circle_filled(middle, 11.0 * k, fill);
        ui.painter().text(middle, Align2::CENTER_CENTER, one.day(), text(12.0 * k), if one == today { look.back } else { look.text });
        if one == day {
            ui.painter().circle_stroke(middle, 11.5 * k, egui::Stroke::new(k, look.dim));
        }
        if lines.iter().any(|line| line.starts_with(&one.to_string())) {
            ui.painter().circle_filled(pos2(middle.x, spot.bottom() - 1.0 * k), 1.6 * k, look.dim);
        }
        if response.clicked() {
            day = one;
        }
    }
    let mut gone = None;
    let area = egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((ui.available_height() - 38.0 * k).max(16.0));
    crate::card::scroll(ui, card.live.wheel, k, "day", area, |ui| {
        for (at, line) in lines.iter().enumerate().filter(|(_, line)| line.starts_with(&day.to_string())) {
            ui.horizontal(|ui| {
                if icon_button(ui, Icon::Close, 17.0 * k, "Remove").clicked() {
                    gone = Some(at);
                }
                cut(ui, line.get(11..).unwrap_or_default(), text(12.5 * k), look.text);
            });
        }
    });
    if let Some(at) = gone {
        lines.remove(at);
    }
    if let Some(new) = field(ui, card.id, &format!("Something on {}", day.format("%-d %B")), k) {
        lines.push(format!("{day} {new}"));
    }
    card.text = lines.join("\n");
    ui.data_mut(|data| data.insert_temp(id, (away, day)));
}

fn sky(code: u64) -> &'static str {
    match code {
        0 => "Clear sky",
        1 | 2 => "Some clouds",
        3 => "Cloudy",
        45 | 48 => "Fog",
        51..=57 => "Light rain",
        61..=67 | 80..=82 => "Rain",
        71..=77 | 85 | 86 => "Snow",
        95..=99 => "Thunder",
        _ => "Weather",
    }
}

fn weather_words(city: &str) -> Words {
    let ask = |url: String| crate::addons::json(&url).map_err(|_| "No weather right now. Velora tries again in a minute.".to_string());
    let safe: String = city.bytes().map(|byte| if byte.is_ascii_alphanumeric() { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect();
    let found = ask(format!("https://geocoding-api.open-meteo.com/v1/search?count=1&language=en&name={safe}"))?;
    let place = &found["results"][0];
    let (Some(north), Some(east)) = (place["latitude"].as_f64(), place["longitude"].as_f64()) else { return Err("I can't find that city.".into()) };
    let all = ask(format!("https://api.open-meteo.com/v1/forecast?latitude={north}&longitude={east}&current=temperature_2m,weather_code,wind_speed_10m&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1"))?;
    let (day, number) = (&all["current"], |value: &serde_json::Value| value.as_f64().unwrap_or(0.0));
    Ok(format!("{}\n{:.0}\n{}\n{:.0}\n{:.0}\n{:.0}", place["name"].as_str().unwrap_or(city), number(&day["temperature_2m"]), sky(day["weather_code"].as_u64().unwrap_or(999)), number(&all["daily"]["temperature_2m_max"][0]), number(&all["daily"]["temperature_2m_min"][0]), number(&day["wind_speed_10m"])))
}

fn weather(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let city = card.text.trim().to_string();
    if city.is_empty() {
        say(ui, "Which city?", 12.5 * k, look.dim);
        if let Some(new) = field(ui, card.id, "Your city", k) {
            card.text = new.chars().take(60).collect();
        }
        return say(ui, "Only the name of the city goes to open-meteo.com.", 11.0 * k, look.faint);
    }
    let about = city.clone();
    let answer = job(ui, "weather", &city, 900, move || weather_words(&about));
    let lines: Vec<String> = answer.iter().flatten().flat_map(|words| words.lines()).map(String::from).collect();
    title_row(ui, card, lines.first().unwrap_or(&city), k);
    let Some(words) = got(ui, answer, k) else { return };
    let [_, warm, sky, most, least, wind] = &lines[..] else { return };
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{warm}°")).font(title(38.0 * k)).color(look.text));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0 * k;
            cut(ui, sky, text(13.0 * k), look.text);
            cut(ui, &format!("{least}° to {most}°, wind {wind} km/h"), text(11.5 * k), look.dim);
            cut(ui, "Open-Meteo.com", text(10.0 * k), look.faint);
        });
    });
    card.live.seen = words;
}

/// What plays on this computer, from Windows itself: every player with buttons on the lock screen works.
#[cfg(windows)]
fn player(what: &str) -> Words {
    use windows::Media::Control::{GlobalSystemMediaTransportControlsSessionManager as Players, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};
    let work = || -> windows::core::Result<String> {
        let one = Players::RequestAsync()?.join()?.GetCurrentSession()?;
        match what {
            "play" => _ = one.TryTogglePlayPauseAsync()?.join()?,
            "next" => _ = one.TrySkipNextAsync()?.join()?,
            "back" => _ = one.TrySkipPreviousAsync()?.join()?,
            _ => {}
        }
        if !what.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
        let song = one.TryGetMediaPropertiesAsync()?.join()?;
        let on = one.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
        let line = |words: windows::core::HSTRING| words.to_string().replace('\n', " ");
        Ok(format!("{}\n{}\n{}", if on { "on" } else { "off" }, line(song.Title()?), line(song.Artist()?)))
    };
    // (No player is open: that is an error for Windows.)
    Ok(work().unwrap_or_default())
}

#[cfg(not(windows))]
fn player(_what: &str) -> Words {
    Err("This widget works on Windows only for now.".into())
}

fn music(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let Some(words) = got(ui, job(ui, "music", "", 3, || player("")), k) else { return };
    let mut lines = words.lines();
    let (on, song, by) = (lines.next() == Some("on"), lines.next().unwrap_or_default(), lines.next().unwrap_or_default());
    if song.is_empty() {
        return say(ui, "Nothing is playing. Start a song in Spotify, your browser or another player.", 12.5 * k, look.faint);
    }
    ui.horizontal(|ui| {
        // Small bars that dance while it plays.
        let (rect, _) = ui.allocate_exact_size(vec2(26.0, 34.0) * k, Sense::hover());
        let time = ui.input(|input| input.time) as f32;
        for at in 0..4 {
            let high = if on { 0.35 + 0.6 * ((time * (3.1 + at as f32 * 0.9) + at as f32).sin() * 0.5 + 0.5) } else { 0.15 };
            let left = rect.left() + (1.0 + 6.0 * at as f32) * k;
            ui.painter().rect_filled(Rect::from_min_max(pos2(left, rect.bottom() - rect.height() * high), pos2(left + 3.5 * k, rect.bottom())), 1.5 * k, look.text);
        }
        if on {
            ui.ctx().request_repaint_after_secs(1.0 / 30.0);
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0 * k;
            cut(ui, song, look::bold(13.5 * k), look.text);
            cut(ui, by, text(12.0 * k), look.dim);
        });
    });
    let mut press = None;
    ui.horizontal(|ui| {
        ui.add_space((ui.available_width() / 2.0 - 50.0 * k).max(0.0));
        for (what, sign, hint) in [("back", Icon::Before, "The song before"), ("play", if on { Icon::Pause } else { Icon::Play }, if on { "Pause" } else { "Play" }), ("next", Icon::After, "Next song")] {
            if icon_button(ui, sign, 28.0 * k, hint).clicked() {
                press = Some(what);
            }
        }
    });
    card.live.seen = if on { format!("Playing: {song}, {by}") } else { format!("Paused: {song}, {by}") };
    if let Some(what) = press.filter(|_| !cfg!(test)) {
        let (job, ctx) = (job_at(ui.ctx(), "music", ""), ui.ctx().clone());
        std::thread::spawn(move || {
            let got = player(what);
            job.0.lock().unwrap().got = Some(got);
            ctx.request_repaint();
        });
    }
}

fn pick(card: &Card, ctx: &egui::Context, folder: bool) {
    if cfg!(test) {
        return;
    }
    let (found, ctx) = (card.live.media_pick.clone(), ctx.clone());
    let ask = move || {
        let window = rfd::FileDialog::new();
        found.lock().unwrap().extend(if folder { window.pick_folder() } else { window.add_filter("GIFs and pictures", &["gif", "png", "jpg", "jpeg", "webp"]).pick_file() });
        ctx.request_repaint();
    };
    if cfg!(target_os = "macos") { ask() } else { _ = std::thread::spawn(ask) }
}

type Film = Vec<(egui::TextureHandle, f64)>; // each picture, and when it ends

/// The address of the file, also for a page of Giphy.
fn gif_link(link: &str) -> Option<String> {
    let link = link.trim();
    let rest = link.strip_prefix("https://")?;
    if let Some(page) = rest.trim_start_matches("www.").strip_prefix("giphy.com/gifs/") {
        let id: String = page.split(['?', '/', '#']).next()?.rsplit('-').next()?.into();
        return (!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric())).then(|| format!("https://media.giphy.com/media/{id}/giphy.gif"));
    }
    Some(link.into())
}

fn film(ctx: &egui::Context, from: &str) -> Result<Film, String> {
    use image::{AnimationDecoder, ImageDecoder};
    const MOST: u64 = 40_000_000;
    let wrong = || "That is not a GIF or a picture. On the GIF, right-click and copy the address of the picture.".to_string();
    let file = match gif_link(from) {
        Some(link) => crate::addons::get(&link, MOST).map_err(|_| "I can't load that link. Is the internet on?".to_string())?,
        None if std::fs::metadata(from).is_ok_and(|about| about.len() > MOST) => return Err("That file is too big.".into()),
        None => std::fs::read(from).map_err(|_| "That file isn't there any more.".to_string())?,
    };
    // Big ones are made smaller, so they don't fill the memory.
    let load = |picture: image::RgbaImage| {
        let part = (360.0 / picture.width().max(picture.height()) as f32).min(1.0);
        let size = [picture.width(), picture.height()].map(|side| ((side as f32 * part) as u32).max(1));
        let small = if part < 1.0 { image::imageops::resize(&picture, size[0], size[1], image::imageops::FilterType::Triangle) } else { picture };
        ctx.load_texture("gif", egui::ColorImage::from_rgba_unmultiplied(size.map(|side| side as usize), small.as_raw()), Default::default())
    };
    if !file.starts_with(b"GIF") {
        return Ok(vec![(load(image::load_from_memory(&file).map_err(|_| wrong())?.to_rgba8()), 0.0)]);
    }
    let film = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(&file)).map_err(|_| wrong())?;
    if film.dimensions().0.max(film.dimensions().1) > 4000 {
        return Err("That GIF is too big.".into());
    }
    let (mut all, mut end) = (Film::new(), 0.0);
    for frame in film.into_frames().take(240).map_while(Result::ok) {
        let (over, under) = frame.delay().numer_denom_ms();
        let long = over as f64 / under.max(1) as f64 / 1000.0;
        end += if long < 0.02 { 0.1 } else { long };
        all.push((load(frame.into_buffer()), end));
    }
    if all.is_empty() { Err(wrong()) } else { Ok(all) }
}

#[derive(Clone, Default)]
struct Reel(Arc<Mutex<(bool, Option<Result<Film, String>>)>>);

fn gif(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    if let Some(file) = card.live.media_pick.lock().unwrap().pop() {
        card.text = file.display().to_string();
    }
    if card.text.is_empty() {
        say(ui, "Pick a GIF from your computer, or paste a link to one, also from Giphy.", 12.5 * k, look.dim);
        if look::button(ui, "Pick a GIF", true, 0.95 * k).clicked() {
            pick(card, ui.ctx(), false);
        }
        if let Some(link) = field(ui, card.id, "https://...", k).filter(|link| link.starts_with("https://")) {
            card.text = link;
        }
        return;
    }
    let id = Id::unique(("gif", card.text.clone()));
    let reel: Reel = ui.data_mut(|data| data.get_temp_mut_or_default::<Reel>(id).clone());
    let mut inside = reel.0.lock().unwrap();
    if !inside.0 {
        inside.0 = true;
        let (reel, ctx, from) = (reel.clone(), ui.ctx().clone(), card.text.clone());
        std::thread::spawn(move || {
            let film = film(&ctx, &from);
            reel.0.lock().unwrap().1 = Some(film);
            ctx.request_repaint();
        });
    }
    let all = ui.available_rect_before_wrap();
    match &inside.1 {
        None => say(ui, "Loading...", 12.5 * k, look.faint),
        Some(Err(why)) => say(ui, why, 12.5 * k, look.dim),
        Some(Ok(film)) => {
            let long = film.last().map_or(0.0, |last| last.1);
            let at = if long > 0.0 { ui.input(|input| input.time).rem_euclid(long) } else { 0.0 };
            let one = film.iter().position(|(_, end)| at < *end).unwrap_or(0);
            let size = film[one].0.size_vec2();
            let size = size * (all.width() / size.x).min(all.height() / size.y);
            egui::Image::new(&film[one].0).corner_radius(8.0 * k).paint_at(ui, Rect::from_center_size(all.center(), size));
            if film.len() > 1 {
                ui.ctx().request_repaint_after_secs((film[one].1 - at).max(0.01) as f32);
            }
        }
    }
    drop(inside);
    if ui.rect_contains_pointer(all) {
        let spot = Rect::from_min_size(all.right_top() + vec2(-30.0, 4.0) * k, Vec2::splat(26.0 * k));
        let change = ui.interact(spot, id.with("change"), Sense::click());
        ui.painter().rect_filled(spot, 7.0 * k, look.card.gamma_multiply(0.85));
        look::paint_button(ui, spot, &change, Icon::Pencil, "Another GIF");
        if change.clicked() {
            card.text.clear();
            ui.data_mut(|data| data.remove::<Reel>(id));
        }
    }
}

#[test]
fn the_small_things_of_the_widgets() {
    assert_eq!(["50 / 10", "25 5", "25", "0/5", ""].map(two), [Some((50, 10)), Some((25, 5)), None, None, None]);
    // Work, then a break by itself, then it waits. After a night it waits too.
    assert_eq!([90, 100, 399, 400].map(|time| round((1, 100, 2), 300, time)), [(1, 100, 2), (2, 400, 3), (2, 400, 3), (0, 0, 3)]);
    assert_eq!(round((2, 400, 3), 300, 400), (0, 0, 3));
    assert_eq!(project(" https://github.com/some/thing.git "), Some("some/thing".into()));
    assert_eq!([project("some"), project("a/b c"), project("../x")], [None, None, None]);
    assert_eq!(gif_link("https://giphy.com/gifs/happy-cat-AbC123?x=1").unwrap(), "https://media.giphy.com/media/AbC123/giphy.gif");
    assert_eq!((gif_link("C:\\a.gif"), gif_link("http://a.b/c.gif")), (None, None));
    assert_eq!([999, 12_345, 2_500_000].map(short), ["999", "12.3k", "2.5M"]);
}

/// This one asks the computer for real, but nothing on the internet.
#[test]
#[cfg(windows)]
fn the_computer_and_a_gif_can_be_read() {
    let part: Vec<f32> = computer_words().unwrap().split(' ').map(|part| part.parse().unwrap()).collect();
    assert!(part.len() == 5 && part[1] > 0.0 && part[1] <= part[2] && part[3] <= part[4]);
    let path = crate::space::data_dir().join("test.gif");
    let file = std::fs::File::create(&path).unwrap();
    let mut maker = image::codecs::gif::GifEncoder::new(file);
    for color in [40, 200] {
        maker.encode_frame(image::Frame::from_parts(image::RgbaImage::from_pixel(8, 4, image::Rgba([color, 90, 60, 255])), 0, 0, image::Delay::from_numer_denom_ms(50, 1))).unwrap();
    }
    drop(maker);
    let film = film(&egui::Context::default(), &path.display().to_string()).unwrap();
    assert_eq!((film.len(), film[0].0.size()), (2, [8, 4]));
}

/// Asks the real services: only by hand.
#[test]
#[ignore = "needs the internet"]
fn real_answers_for_the_widgets() {
    let weather = weather_words("Paris").unwrap();
    println!("weather: {weather:?}");
    assert_eq!(weather.lines().count(), 6);
    let page = crate::addons::json("https://api.github.com/repos/rust-lang/rust").unwrap();
    assert!(page["stargazers_count"].as_u64().unwrap() > 1000 && page["forks_count"].is_u64());
    let song = player("").unwrap();
    println!("music: {} lines", song.lines().count());
    assert!(git_words(Path::new(".")).unwrap().contains("## "));
}
