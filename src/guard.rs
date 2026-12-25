//! The crash guard. When this computer stays very full, new answers wait in a line and start later by themselves.
//! What runs already is never stopped.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Id, RichText, Stroke, vec2};

use crate::app::Velora;
use crate::look::{self, bold, now, text};
use crate::space::Part;

const MEMORY: f32 = 88.0; // percent
const PROCESSOR: f32 = 93.0;
const LONG: Duration = Duration::from_secs(5);

pub struct Wait {
    pub id: u64,
    words: String,
    images: Vec<PathBuf>,
}

#[derive(Default)]
pub struct Guard {
    pub waiting: Vec<Wait>,
    pub full: bool,
    memory: f32,
    processor: f32,
    since: Option<Instant>,
    looked: Option<Instant>,
    started: Option<Instant>,
    #[cfg(windows)]
    times: (u64, u64),
}

impl Guard {
    /// One new look at the numbers. Full only counts when it stays that way.
    fn count(&mut self, memory: f32, processor: f32, at: Instant) {
        (self.memory, self.processor) = (memory, processor);
        if memory < MEMORY && processor < PROCESSOR {
            (self.since, self.full) = (None, false);
        } else {
            self.full = at.duration_since(*self.since.get_or_insert(at)) >= LONG;
        }
    }

    #[cfg(windows)]
    fn measure(&mut self) -> Option<(f32, f32)> {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::{SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX}, Threading::GetSystemTimes};
        let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        // SAFETY: all of them point to values of the right type that live until the calls are over.
        if unsafe { GlobalMemoryStatusEx(&mut memory) == 0 || GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 } {
            return None;
        }
        let long = |time: FILETIME| (time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64;
        // (The time of the kernel has the idle time in it.)
        let (idle, all) = (long(idle), long(kernel) + long(user));
        let (old_idle, old_all) = std::mem::replace(&mut self.times, (idle, all));
        let part = all.saturating_sub(old_all);
        let busy = if old_all == 0 || part == 0 { 0.0 } else { 100.0 - idle.saturating_sub(old_idle) as f32 * 100.0 / part as f32 };
        Some((memory.dwMemoryLoad as f32, busy))
    }

    #[cfg(not(windows))]
    fn measure(&mut self) -> Option<(f32, f32)> {
        let words = std::fs::read_to_string("/proc/meminfo").ok()?;
        let number = |name: &str| words.lines().find(|line| line.starts_with(name))?.split_whitespace().nth(1)?.parse::<f32>().ok();
        Some((100.0 - number("MemAvailable:")? * 100.0 / number("MemTotal:")?, 0.0))
    }
}

impl Velora {
    /// Should this answer wait? With nothing else at work it always starts, so nothing waits forever.
    pub fn must_wait(&self, id: u64) -> bool {
        self.guard.full && !self.saved.no_guard && self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).any(|card| card.id != id && card.live.since.is_some())
    }

    pub fn wait_in_line(&mut self, id: u64, words: String, images: Vec<PathBuf>) {
        if let Some(card) = self.card(id) {
            card.live.waits = true;
            card.parts.push(Part::Note("Your computer is very full right now. This starts by itself as soon as there is room.".into()));
            card.live.new_message = true;
        }
        self.guard.waiting.push(Wait { id, words, images });
    }

    fn start_waiting(&mut self, at: usize, ctx: &egui::Context) {
        let next = self.guard.waiting.remove(at);
        let more = self.guard.waiting.iter().any(|wait| wait.id == next.id);
        let Some(card) = self.card(next.id) else { return };
        card.live.waits = more;
        self.guard.started = Some(Instant::now());
        self.start(next.id, next.words, next.images, false, ctx);
    }

    /// Looks once a second while AIs work or wait, and starts the next one when there is room.
    pub fn watch_guard(&mut self, ctx: &egui::Context) {
        let all: Vec<(u64, bool)> = self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).map(|card| (card.id, card.live.since.is_some())).collect();
        self.guard.waiting.retain(|wait| all.iter().any(|(id, _)| *id == wait.id));
        if self.guard.waiting.is_empty() && !all.iter().any(|(_, busy)| *busy) {
            (self.guard.full, self.guard.since) = (false, None);
            return;
        }
        if self.guard.looked.is_none_or(|at| at.elapsed() > Duration::from_secs(1)) {
            self.guard.looked = Some(Instant::now());
            if !cfg!(test) && let Some((memory, processor)) = self.guard.measure() {
                self.guard.count(memory, processor, Instant::now());
            }
        }
        if !self.guard.waiting.is_empty() {
            ctx.request_repaint_after_secs(1.0);
        }
        // One after another, with a moment between them: each one needs room too.
        if self.guard.started.is_none_or(|at| at.elapsed() > Duration::from_secs(3)) {
            let free = self.guard.waiting.iter().position(|wait| !all.contains(&(wait.id, true)) && !self.must_wait(wait.id));
            if let Some(at) = free {
                self.start_waiting(at, ctx);
            }
        }
    }

    /// How many wait and why, at the bottom of the window.
    pub fn guard_pill(&mut self, ctx: &egui::Context) {
        if self.guard.waiting.is_empty() {
            return;
        }
        let look = now();
        let names: Vec<String> = self.guard.waiting.iter().map(|wait| wait.id).collect::<Vec<_>>().into_iter().filter_map(|id| self.card(id).map(|card| card.name.clone())).collect();
        let why = if self.guard.memory >= MEMORY || self.guard.processor < PROCESSOR { format!("memory {:.0}%", self.guard.memory) } else { format!("processor {:.0}%", self.guard.processor) };
        let mut go = false;
        egui::Area::new(Id::unique("guard")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -18.0)).show(ctx, |ui| {
            egui::Frame::new().fill(look.raised).stroke(Stroke::new(1.0, look.line)).corner_radius(18.0).inner_margin(egui::Margin::symmetric(14, 7)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} waiting", names.len())).font(bold(13.0)).color(look.text)).on_hover_text(names.join(", "));
                    ui.label(RichText::new(why).font(text(12.5)).color(look.dim));
                    go = look::button(ui, "Start now", false, 0.9).on_hover_text("Starts the next one although your computer is full").clicked();
                });
            });
        });
        if go {
            self.start_waiting(0, ctx);
        }
    }
}

#[cfg(test)]
impl Guard {
    pub fn test_full(&mut self) {
        (self.full, self.memory) = (true, 91.0);
    }
}

#[test]
fn full_only_counts_when_it_stays() {
    let (mut guard, start) = (Guard::default(), Instant::now());
    guard.count(95.0, 10.0, start);
    assert!(!guard.full);
    guard.count(95.0, 10.0, start + Duration::from_secs(6));
    assert!(guard.full);
    guard.count(60.0, 10.0, start + Duration::from_secs(7));
    assert!(!guard.full && guard.since.is_none());
}

#[test]
fn a_full_computer_lets_new_answers_wait() {
    use crate::space::Kind;
    let path = crate::space::data_dir().join("guard-test.json");
    let _ = std::fs::remove_file(&path);
    let ctx = egui::Context::default();
    let mut app = Velora::new(&ctx, path);
    let ids = [0.0, 600.0].map(|x| app.add(Kind::Chat, "claude", egui::pos2(x, 0.0)));
    ids.iter().for_each(|id| app.card(*id).unwrap().folder = "/not/there".into());
    app.guard.full = true;
    assert!(!app.must_wait(ids[1]), "nothing else works, so it starts");
    app.card(ids[0]).unwrap().live.since = Some(Instant::now());
    app.begin(ids[1], "Hi".into(), Vec::new(), true, &ctx);
    assert!(app.guard.waiting.len() == 1 && app.card(ids[1]).unwrap().live.waits);
    app.watch_guard(&ctx);
    assert_eq!(app.guard.waiting.len(), 1, "still full");
    app.guard.full = false;
    app.watch_guard(&ctx);
    assert!(app.guard.waiting.is_empty() && !app.card(ids[1]).unwrap().live.waits, "room again: it starts by itself");
}
