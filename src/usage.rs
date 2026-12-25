//! How full your limits are. The programs of the AIs tell it themselves: no AI is asked anything for this, so
//! looking costs nothing of what it shows.

use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Id, Layout, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};
use serde_json::{Value, json};

use crate::ai::{Ai, Link, Model, text as string};
use crate::app::Velora;
use crate::look::{Icon, bold, icon_button, mix, now, text};

/// One limit: "Current session, 24% used, resets in 3 h".
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Window {
    pub name: String,
    pub used: f32,           // 0 to 100
    pub resets: Option<i64>, // in seconds since 1970
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Usage {
    pub plan: String,
    pub windows: Vec<Window>,
    pub parts: Vec<(String, f32)>, // what used your week, and how much of it
    pub extra: Option<String>,
    pub problem: Option<String>,
    pub checked: Option<Instant>,
}

/// What the threads that look things up tell the window.
pub enum News {
    Usage(String, Usage),
    Shared(Result<crate::share::Shared, String>), // a file from somebody else
    Models(String, Vec<Model>),
    Folder(u64, std::path::PathBuf), // you picked one
    Images(u64, Vec<std::path::PathBuf>),
    Screen(u64, String, Result<std::path::PathBuf, String>),
    Vault(std::path::PathBuf),
    Team(std::path::PathBuf), // the folder for a new team
    Found(crate::addons::Found),
    Help(crate::help::HelpNews),
    Door(String, crate::you::Door),
    Face(std::path::PathBuf),
    Wall(std::path::PathBuf),
    Old(Vec<crate::chats::Old>),
    Versions(Result<Vec<crate::update::New>, String>),
    Loaded(Result<std::path::PathBuf, String>),
}

/// The channel to the threads, and when they last started.
pub struct Desk {
    pub send: Sender<News>,
    pub news: Receiver<News>,
    pub asked: Option<Instant>,
}

impl Default for Desk {
    fn default() -> Self {
        let (send, news) = channel();
        Desk { send, news, asked: None }
    }
}

const SESSION: &str = "Current session";
const WEEK: &str = "This week";

fn moment(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| chrono::DateTime::parse_from_rfc3339(value.as_str()?).ok().map(|time| time.timestamp()))
}

/// The answer of Claude Code to "get_usage".
pub fn read_claude(answer: &Value) -> Usage {
    let limits = &answer["rate_limits"];
    let one = |limit: &Value, name: &str| {
        let used = limit["utilization_precise"].as_f64().or(limit["utilization"].as_f64()).or(limit["percent"].as_f64())?;
        Some(Window { name: name.into(), used: used as f32, resets: moment(&limit["resets_at"]) })
    };
    let mut windows: Vec<Window> = [("five_hour", SESSION), ("seven_day", WEEK), ("seven_day_opus", "This week, Opus"), ("seven_day_sonnet", "This week, Sonnet")].iter().filter_map(|(key, name)| one(&limits[key], name)).collect();
    for scoped in limits["model_scoped"].as_array().into_iter().flatten() {
        if let Some(name) = scoped["display_name"].as_str() {
            windows.extend(one(scoped, &format!("This week, {name}")));
        }
    }
    let parts = limits["seven_day_breakdown"]["rows"].as_array().into_iter().flatten().filter_map(|row| Some((row["display_name"].as_str()?.to_string(), row["percent"].as_f64()? as f32))).filter(|(_, percent)| *percent >= 0.5).collect();
    let extra = &limits["extra_usage"];
    let extra = extra["is_enabled"].as_bool().map(|on| match extra["utilization"].as_f64() {
        Some(used) if on => format!("Extra usage is on, {used:.0}% of its limit used"),
        _ if on => "Extra usage is on".into(),
        _ => "Extra usage is off".into(),
    });
    let mut plan = string(&answer["subscription_type"]);
    if let Some(first) = plan.get(..1).map(str::to_uppercase) {
        plan.replace_range(..1, &first);
    }
    let problem = windows.is_empty().then(|| if answer["rate_limits_available"] == false { "This sign-in has no plan limits".into() } else { "Claude Code didn't say".to_string() });
    Usage { plan, windows, parts, extra, problem, checked: Some(Instant::now()) }
}

/// The small message Claude Code sends while it answers.
pub fn read_claude_event(info: &Value) -> Vec<Window> {
    [("five_hour", SESSION), ("seven_day", WEEK)]
        .iter()
        .filter_map(|(key, name)| {
            let window = &info["unifiedWindows"][key];
            Some(Window { name: name.to_string(), used: window["utilization"].as_f64()? as f32 * 100.0, resets: moment(&window["resetsAt"]).or(moment(&window["resets_at"])) })
        })
        .collect()
}

pub fn read_codex(limits: &Value) -> Vec<Window> {
    let one = |limit: &Value| {
        let used = limit["usedPercent"].as_f64()? as f32;
        let name = match limit["windowDurationMins"].as_u64()? {
            10080 => WEEK.into(),
            40320..=44640 => "This month".into(),
            300 => SESSION.into(),
            minutes if minutes >= 1440 => format!("{} days", minutes / 1440),
            minutes => format!("{} hours", minutes.div_ceil(60)),
        };
        Some(Window { name, used, resets: moment(&limit["resetsAt"]) })
    };
    [&limits["primary"], &limits["secondary"]].into_iter().filter_map(one).collect()
}

/// Asks Claude Code itself (not Claude) for your limits. No message goes to an AI.
fn look_claude(ai: &Ai) -> Result<(Vec<Model>, Usage), String> {
    let mut command = Command::new(ai.program().ok_or("Claude Code isn't installed")?);
    command.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--strict-mcp-config", "--no-session-persistence"]);
    command.args(["--settings", &json!({"disableAllHooks": true}).to_string()]).current_dir(std::env::temp_dir());
    let mut link = Link::open(command, || {}).map_err(|error| error.to_string())?;
    for (id, request) in [("1", json!({"subtype": "initialize"})), ("2", json!({"subtype": "get_usage", "skip_behaviors": true}))] {
        link.send(&json!({"type": "control_request", "request_id": id, "request": request}).to_string());
    }
    let start = Instant::now();
    let mut models = Vec::new();
    let answer = loop {
        let (lines, ended) = link.read();
        let mut answers = lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).map(|mut line| line["response"].take());
        if let Some(answer) = answers.find(|answer| {
            if answer["request_id"] == "1" {
                models = crate::claude::read_models(&answer["response"]);
            }
            answer["request_id"] == "2"
        }) {
            break if answer["subtype"] == "success" { Ok(read_claude(&answer["response"])) } else { Err("Sign in to Claude Code to see this".into()) };
        }
        if ended || start.elapsed() > Duration::from_secs(25) {
            break Err("Claude Code gave no answer".into());
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    link.stop();
    answer.map(|usage| (models, usage))
}

/// "Resets in 3 h 12 min", or the day when it is further away.
fn resets(at: i64, now: i64) -> String {
    let left = at - now;
    match left {
        ..=0 => "Resets now".into(),
        1..=3599 => format!("Resets in {} min", left / 60 + 1),
        3600..=86399 => format!("Resets in {} h {} min", left / 3600, left % 3600 / 60),
        _ => chrono::DateTime::from_timestamp(at, 0).map(|time| time.with_timezone(&chrono::Local).format("Resets %a %-d %b, %H:%M").to_string()).unwrap_or_default(),
    }
}

/// The colours of Claude's own usage page: blue, yellow when a limit gets full, red when almost nothing is left.
pub fn color(used: f32) -> Color32 {
    match used {
        90.0.. => Color32::from_rgb(0xE0, 0x4F, 0x4F),
        75.0.. => Color32::from_rgb(0xE5, 0xB1, 0x3A),
        _ => Color32::from_rgb(0x2C, 0x84, 0xDB),
    }
}

impl Usage {
    /// The limit that is in your way first: the 5 hours, or the week when more of that is used.
    pub fn fuller(&self) -> Option<&Window> {
        self.windows.iter().take(2).reduce(|first, other| if other.used > first.used { other } else { first })
    }
}

#[test]
fn the_ring_shows_the_fuller_limit() {
    let window = |name: &str, used| Window { name: name.into(), used, resets: None };
    let name = |five, week| Usage { windows: vec![window("5 hours", five), window("Week", week)], ..Default::default() }.fuller().unwrap().name.clone();
    assert_eq!([name(4.0, 95.0), name(60.0, 20.0), name(30.0, 30.0)], ["Week", "5 hours", "5 hours"]);
    assert!(Usage::default().fuller().is_none());
}

/// How full it is, in words: gray like on Claude's page, until it gets full.
/// A ring that is as full as your limit.
pub fn ring(ui: &Ui, middle: egui::Pos2, radius: f32, thick: f32, used: f32, color: Color32) {
    ui.painter().circle_stroke(middle, radius, egui::Stroke::new(thick, mix(now().side, now().text, 0.16)));
    let steps = (used.clamp(0.0, 100.0) / 100.0 * 60.0).ceil() as usize;
    if steps > 0 {
        let end = used.clamp(0.0, 100.0) / 100.0 * std::f32::consts::TAU;
        let points = (0..=steps).map(|i| end * i as f32 / steps as f32 - std::f32::consts::FRAC_PI_2).map(|at| middle + egui::Vec2::angled(at) * radius).collect();
        ui.painter().add(egui::Shape::line(points, egui::Stroke::new(thick, color)));
    }
}

fn words_color(used: f32) -> Color32 {
    if used >= 75.0 { color(used) } else { now().dim }
}

pub fn bar(ui: &Ui, rect: Rect, used: f32, color: Color32) {
    let look = now();
    let round = rect.height() / 2.0;
    ui.painter().rect_filled(rect, round, mix(look.raised, look.text, 0.1));
    if used > 0.0 {
        let wide = (rect.width() * used.min(100.0) / 100.0).max(rect.height());
        ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(wide, rect.height())), round, color);
    }
}

impl Velora {
    /// Looks again how full your limits are, without making the window wait.
    pub fn check_usage(&mut self, ctx: &egui::Context) {
        if cfg!(test) {
            return;
        }
        self.desk.asked = Some(Instant::now());
        self.find_old();
        self.check_update(ctx);
        for ai in self.ais.iter().filter(|ai| self.here.contains(&ai.key) && ["claude", "codex"].contains(&ai.key.as_str())).cloned() {
            let (send, ctx) = (self.desk.send.clone(), ctx.clone());
            std::thread::spawn(move || {
                let found = if ai.key == "claude" {
                    look_claude(&ai).map(|(models, usage)| {
                        if !models.is_empty() {
                            let _ = send.send(News::Models(ai.key.clone(), models));
                        }
                        usage
                    })
                } else {
                    crate::codex::look(&ai).map(|(models, usage)| {
                        let _ = send.send(News::Models(ai.key.clone(), models));
                        usage
                    })
                };
                let usage = found.unwrap_or_else(|problem| Usage { problem: Some(problem), checked: Some(Instant::now()), ..Default::default() });
                let _ = send.send(News::Usage(ai.key, usage));
                ctx.request_repaint();
            });
        }
    }

    pub fn read_news(&mut self, ctx: &egui::Context) {
        while let Ok(news) = self.desk.news.try_recv() {
            match news {
                News::Usage(key, new) => match self.limits.iter_mut().find(|(other, _)| *other == key) {
                    // When looking fails once, the old numbers stay.
                    Some((_, old)) if new.problem.is_some() && !old.windows.is_empty() => {}
                    Some((_, old)) => *old = new,
                    None => {
                        self.limits.push((key, new));
                        self.limits.sort_by_key(|(key, _)| self.ais.iter().position(|ai| ai.key == *key));
                    }
                },
                News::Folder(id, folder) => self.new_folder(id, folder),
                News::Screen(id, ask, picture) => self.screen_is_ready(id, &ask, picture),
                News::Vault(folder) => {
                    self.saved.vault = Some(folder);
                    self.pages.note = None;
                    self.fresh_page();
                }
                News::Team(folder) => _ = self.team.as_mut().map(|team| team.folder = folder),
                News::Found(found) => {
                    self.found_news(found);
                    self.fresh_page();
                }
                News::Help(news) => self.help_news(news),
                News::Old(mut old) => {
                    // Chats that are in Velora already stand in the list above.
                    let here: Vec<&String> = self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).filter_map(|card| card.session.as_ref()).collect();
                    old.retain(|old| !here.contains(&&old.session));
                    self.old = old;
                }
                News::Wall(file) => self.use_wall(file),
                News::Shared(new) => self.share = Some(crate::share::Open::In(new)),
                News::Versions(found) => self.found_versions(found),
                News::Loaded(file) => self.loaded_new(file, ctx),
                News::Door(ai, door) => self.came(&ai, door),
                News::Face(picture) => {
                    // A copy, so that your picture stays when you move or delete the file.
                    let kind = picture.extension().map_or("png".into(), |kind| kind.to_string_lossy().to_lowercase());
                    let own = crate::space::data_dir().join(format!("face-{}.{kind}", chrono::Utc::now().timestamp()));
                    let copied = std::fs::copy(&picture, &own).is_ok();
                    self.saved.face = Some(if copied { own } else { picture });
                    self.save();
                }
                News::Images(id, files) => self.card(id).into_iter().for_each(|card| card.live.images.extend(files.iter().cloned())),
                News::Models(key, models) => {
                    for card in self.saved.canvases.iter_mut().flat_map(|canvas| &mut canvas.cards).filter(|card| card.ai == key) {
                        card.live.models = models.clone();
                        // The same model with a longer name, like with its day at the end.
                        if !card.model.is_empty() && !models.iter().any(|model| model.id == card.model) && let Some(same) = models.iter().find(|model| model.id.starts_with(&format!("{}-20", card.model))) {
                            card.model = same.id.clone();
                        }
                    }
                    self.models.insert(key, models);
                }
            }
        }
        // Every five minutes, while you use the window.
        if self.desk.asked.is_some_and(|asked| asked.elapsed() > Duration::from_secs(300)) && ctx.input(|input| input.focused) {
            self.check_usage(ctx);
        }
    }

    /// New numbers that came with an answer.
    pub fn new_windows(&mut self, key: &str, windows: Vec<Window>) {
        let Some((_, usage)) = self.limits.iter_mut().find(|(other, _)| other == key) else {
            self.limits.push((key.into(), Usage { windows, checked: Some(Instant::now()), ..Default::default() }));
            return;
        };
        for new in windows {
            match usage.windows.iter_mut().find(|old| old.name == new.name) {
                Some(old) => *old = Window { resets: new.resets.or(old.resets), ..new },
                None => usage.windows.push(new),
            }
        }
        (usage.checked, usage.problem) = (Some(Instant::now()), None);
    }

    /// Every AI that is on this computer, and the plan you have there.
    fn plans(&self) -> Vec<(&crate::ai::Ai, String)> {
        let plan = |key: &str| self.limits.iter().find(|(other, _)| other == key).map(|(_, usage)| usage.plan.clone()).filter(|plan| !plan.is_empty());
        self.ais.iter().filter(|ai| self.here.contains(&ai.key)).map(|ai| (ai, plan(&ai.key).map_or("Connected".into(), |plan| format!("{plan} plan")))).collect()
    }

    /// Claude's limits one by one, and all your plans.
    /// The small window above the bar shows the short version, Settings all of it.
    pub fn usage_page(&mut self, ui: &mut Ui, all: bool) {
        let look = now();
        let mut again = false;
        ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
        let usage = self.limits.iter().find(|(key, _)| key == "claude").map(|(_, usage)| usage.clone());
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            crate::look::ai_mark(ui.painter(), dot.center(), 17.0, "claude");
            ui.label(RichText::new("Claude").font(bold(if all { 16.0 } else { 14.0 })).color(look.text));
            if let Some(plan) = usage.as_ref().map(|usage| &usage.plan).filter(|plan| !plan.is_empty()) {
                let at = ui.cursor().left_center();
                let wide = pill(ui, at, &format!("{plan} plan"));
                ui.allocate_space(vec2(wide, 1.0));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                again = icon_button(ui, Icon::Again, 26.0, "Look again").clicked();
                let words = match usage.as_ref().and_then(|usage| usage.checked).map(|at| at.elapsed().as_secs() / 60) {
                    None => String::new(),
                    Some(0) => "Updated just now".into(),
                    Some(minutes) => format!("Updated {minutes} min ago"),
                };
                if all {
                    ui.label(RichText::new(words).font(text(12.0)).color(look.faint));
                }
            });
        });
        let time = chrono::Utc::now().timestamp();
        match &usage {
            None if self.here.iter().any(|key| key == "claude") => _ = ui.label(RichText::new("Asking Claude Code...").font(text(13.0)).color(look.dim)),
            None => _ = ui.label(RichText::new("Claude Code isn't on this computer yet.").font(text(13.0)).color(look.dim)),
            Some(usage) => {
                if let Some(problem) = &usage.problem {
                    ui.label(RichText::new(problem).font(text(13.0)).color(look.dim));
                }
                for window in &usage.windows {
                    ui.add_space(if all { 8.0 } else { 4.0 });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&window.name).font(text(13.5)).color(look.text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(format!("{:.0}% used", window.used)).font(text(13.0)).color(words_color(window.used))));
                    });
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), if all { 8.0 } else { 5.0 }), Sense::hover());
                    bar(ui, rect, window.used, color(window.used));
                    if let Some(at) = window.resets {
                        ui.label(RichText::new(resets(at, time)).font(text(12.0)).color(look.faint));
                    }
                }
                if !usage.parts.is_empty() {
                    ui.add_space(12.0);
                    ui.label(RichText::new("What used your week").font(text(12.0)).color(look.faint));
                    for (name, percent) in &usage.parts {
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), Sense::hover());
                        let middle = rect.center().y;
                        ui.painter().text(pos2(rect.left(), middle), egui::Align2::LEFT_CENTER, name, text(12.5), look.dim);
                        ui.painter().text(pos2(rect.right(), middle), egui::Align2::RIGHT_CENTER, format!("{percent:.0}%"), text(12.5), look.dim);
                        bar(ui, Rect::from_min_max(pos2(rect.right() - if all { 170.0 } else { 122.0 }, middle - 2.0), pos2(rect.right() - 42.0, middle + 2.0)), *percent, mix(look.raised, look.text, 0.42));
                    }
                }
                if let Some(extra) = usage.extra.as_ref().filter(|_| all) {
                    ui.add_space(6.0);
                    ui.label(RichText::new(extra).font(text(12.0)).color(look.faint));
                }
            }
        }
        ui.add_space(if all { 14.0 } else { 8.0 });
        ui.label(RichText::new("Your plans").font(bold(13.5)).color(look.text));
        ui.add_space(2.0);
        for (ai, plan) in self.plans() {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), if all { 26.0 } else { 22.0 }), Sense::hover());
            crate::look::ai_mark(ui.painter(), pos2(rect.left() + 8.0, rect.center().y), 14.0, &ai.key);
            ui.painter().text(pos2(rect.left() + 23.0, rect.center().y), egui::Align2::LEFT_CENTER, &ai.name, text(13.5), look.text);
            ui.painter().text(rect.right_center(), egui::Align2::RIGHT_CENTER, plan, text(13.0), look.dim);
        }
        if all {
            ui.add_space(8.0);
            ui.label(RichText::new("Looking at this uses none of your limits.").font(text(11.5)).color(look.faint));
        }
        if again {
            self.check_usage(ui.ctx());
        }
    }
}

/// The name of a plan on soft gray. Returns how wide it is.
fn pill(ui: &Ui, left: egui::Pos2, words: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(words.into(), bold(11.0), now().dim);
    let rect = Rect::from_min_size(left - vec2(0.0, 9.0), vec2(galley.size().x + 14.0, 18.0));
    ui.painter().rect_filled(rect, 9.0, mix(now().side, now().text, 0.12));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, now().dim);
    rect.width()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_claude_code_says() {
        let usage = read_claude(&json!({"subscription_type": "pro", "rate_limits_available": true, "rate_limits": {
            "five_hour": {"utilization": 6, "utilization_precise": 5.3, "resets_at": "2026-12-24T07:10:00+00:00"},
            "seven_day": {"utilization": 41, "resets_at": "2026-12-31T01:00:00+00:00"}, "seven_day_opus": null,
            "extra_usage": {"is_enabled": false}, "model_scoped": [],
            "seven_day_breakdown": {"rows": [{"display_name": "Claude Code", "percent": 88}, {"display_name": "Other", "percent": 0}]}}}));
        assert_eq!((usage.plan.as_str(), usage.windows.len(), usage.windows[0].used), ("Pro", 2, 5.3));
        assert_eq!(usage.windows[1], Window { name: WEEK.into(), used: 41.0, resets: Some(1_798_678_800) });
        assert_eq!(usage.parts, [("Claude Code".to_string(), 88.0)]);
        assert_eq!(usage.extra.as_deref(), Some("Extra usage is off"));
        // A sign-in with a key has no limits, and nothing at all must not break it.
        assert!(read_claude(&json!({"rate_limits_available": false})).problem.is_some());
        assert!(read_claude(&Value::Null).problem.is_some());
    }

    #[test]
    fn reads_codex_and_times() {
        let windows = read_codex(&json!({"primary": {"usedPercent": 12.4, "windowDurationMins": 300, "resetsAt": 1000}, "secondary": null}));
        assert_eq!(windows, [Window { name: SESSION.into(), used: 12.4, resets: Some(1000) }]);
        assert_eq!(resets(1000 + 3 * 3600 + 120, 1000), "Resets in 3 h 2 min");
        assert_eq!((resets(1090, 1000), resets(900, 1000)), ("Resets in 2 min".into(), "Resets now".into()));
    }

    #[test]
    fn numbers_from_an_answer_keep_the_rest() {
        let ctx = egui::Context::default();
        let mut app = Velora::new(&ctx, crate::space::data_dir().join("usage-test-that-does-not-exist.json"));
        app.limits = vec![("claude".into(), Usage { plan: "Pro".into(), windows: vec![Window { name: WEEK.into(), used: 4.0, resets: Some(5) }], ..Default::default() })];
        app.new_windows("claude", read_claude_event(&json!({"unifiedWindows": {"seven_day": {"utilization": 0.5}}})));
        let usage = &app.limits[0].1;
        assert_eq!((usage.plan.as_str(), usage.windows.clone()), ("Pro", vec![Window { name: WEEK.into(), used: 50.0, resets: Some(5) }]));
    }

    #[test]
    #[ignore = "starts the real Claude Code; asks no AI, so it uses no limits"]
    fn the_real_claude_code_answers() {
        let ai = crate::ai::all().into_iter().find(|ai| ai.key == "claude").unwrap();
        let start = Instant::now();
        let (_, usage) = look_claude(&ai).unwrap();
        println!("{} windows, {} parts, plan known: {}, {:.1?}", usage.windows.len(), usage.parts.len(), !usage.plan.is_empty(), start.elapsed());
        assert!(usage.problem.is_none() && usage.windows.iter().all(|window| window.resets.is_some()));
    }
}
