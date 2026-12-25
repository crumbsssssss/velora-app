//! The window: the sidebar, the canvas with its cards, the tools on the right, and the pages next to it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::emath::TSTransform;
use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Id, LayerId, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::ai::Ai;
use crate::card::{self, Act, Pictures, Rename, Shown};
use crate::look::{self, Icon, RED, Sign, bold, icon, menu_row, mix, now, text};
use crate::space::{Canvas, Card, Kind, Saved};

pub struct Velora {
    pub saved: Saved,
    pub ais: Vec<Ai>,
    pub here: Vec<String>, // the AIs whose programs are on this computer
    pub pictures: Pictures,
    pub side: bool, // the page with tasks and approvals
    pub rename: Option<Rename>,
    pub deleting: Option<u64>, // the chat or canvas you are asked about
    pub focus: Option<u64>,  // a card that is shown big
    pub picked: Option<u64>, // the card you used last
    pub limits: Vec<(String, crate::usage::Usage)>, // how full your limits are, for each AI
    pub models: std::collections::HashMap<String, Vec<crate::ai::Model>>,
    pub desk: crate::usage::Desk,
    pub usage_open: bool,
    pub talk: crate::talk::Talk,
    pub ctx: egui::Context,
    pub pages: crate::pages::Pages,
    pub store: crate::addons::Store,
    pub help: crate::help::Help,
    pub last_post: Instant,
    pub mail: bool, // letters came, and nobody was woken for them yet
    pub last_save: Instant,
    pub search: String,
    pub splash: Option<f32>, // the loading screen: how far it is, from 0 to 1
    started: Instant,
    pub lock: crate::start::Lock,
    pub wall_picked: bool,
    shared: (String, HashMap<(usize, u64), Vec<Pos2>>), // the ways of the wires that many chats share
    pub wire_menu: Option<(crate::wires::Wire, Pos2)>, // a right click on a wire
    pub point_menu: Option<(u64, Pos2)>, // and one on a checkpoint
    pub choose: Option<(u64, u64, Pos2)>, // you dropped a wire on a chat: talk, or a flow?
    pub flow_mail: Vec<(u64, String, String)>, // answers on their way: to whom, from whom, the words
    pub notice: Option<(u64, String, String, Instant)>, // the note in the corner: the checkpoint, its name, what it says
    pub share: Option<crate::share::Open>,
    pub guard: crate::guard::Guard,
    pub inboxes: crate::flow::Inboxes, // what came to the checkpoints
    pub everyone: Option<crate::everyone::Everyone>, // the window for one message to many
    pub team: Option<crate::team::Team>, // the window to start a team
    pub away: crate::away::Away,
    pub pen: Option<crate::draw::Pen>, // you are drawing
    pub changing: Option<(u64, crate::change::To)>, // another AI or model, and Velora asks if you are sure
    pub offer: Option<crate::change::Offer>,
    pub tour: Option<usize>, // the step of the tour you see
    pub offered: Vec<(String, String, i64)>, // the limits you were told about
    pub see_all: bool,                                // move the view so that everything is in it
    wheel: Wheel,
    sparks: Sparks,
    zoomed: (f32, f64), // the last zoom, and since when it is that
    pulled: Option<(u64, u64, Pos2)>, // the wire you pull at, and where you took it
    pub update: crate::update::Update,
    pub finder: Option<crate::search::Search>, // the window to search all chats
    pub menu: Option<crate::menu::Menu>, // of the chat you clicked with the right button
    pub boxes: crate::boxes::Boxes,
    pub save_team: Option<crate::team::SaveTeam>,
    pub updated: bool, // the first start of a new version
    pub old: Vec<crate::chats::Old>, // your chats with Claude Code
    pub chats: Vec<(u64, String, String)>, // your chats in Velora with the key of their AI, the last ones first
    pub door: crate::you::Door,
    pub accounts: crate::accounts::Accounts,
    pub typed_name: String,
    pub past: Vec<u64>, // the canvases you came from
    pub ahead: Vec<u64>, // and those you went back from
    ways: ((Vec<(u64, Rect)>, Vec<(u64, u64)>), std::collections::HashMap<(u64, u64), Vec<Pos2>>), // where the cards were, and how the lines go between them
    settled: Option<(u64, Places)>, // how the open canvas looked when your mouse was last up
    steps: Vec<Places>,
    undone: Vec<Places>,
    pub home: bool, // an empty tab is open
    pub icon: std::sync::Arc<egui::IconData>,
    pub others: Vec<(String, String, Color32)>, // the AIs that are here: key, name and colour
    #[cfg(test)]
    pub only_settings: bool, // for pictures: the settings instead of the big window
    #[cfg(test)]
    seen: (Pos2, Pos2), // the middle of the canvas on the screen, and what is there
    drawn_zoom: f32, // the zoom the letters are made for; while zooming, they are only stretched
    fly: Option<(Pos2, f32)>,
    linking: Option<(u64, bool)>, // the chat you pull a line from, and whether from its left side
    pub wants_typing: Option<u64>, // a new chat: you can type at once
    pub tools: Vec<Rect>, // where the tools on the canvas are
    pub add_at: Option<(Pos2, Pos2)>, // the menu to add a card: where on the screen, and on the canvas
    pub path: PathBuf,
}

const ZOOMS: (f32, f32) = (0.05, 2.0);
/// Two cards, and what joins them: 0 a wire, 1 a part of a shared wire (its number and a card), 3 an arrow.
type Joined = (u64, u64, u8);

/// Wires that were just connected: they shoot from one chat to the other, as glowing currents.
#[derive(Default)]
struct Sparks {
    canvas: u64,
    known: Vec<Joined>,
    new: Vec<(Joined, f64)>,
    show: Vec<Surge>,
}

/// A new wire that gets its power right now.
struct Surge {
    points: Vec<Pos2>,
    age: f32,
    colors: (Color32, Color32),
    both: bool, // two currents, one each way
    time: f32,
}

const GROWS: f32 = 0.28; // seconds until a new wire arrives
const SPARKS: f32 = 0.55; // and until all is calm

impl Sparks {
    /// What you see when you open a canvas is not new, only what comes later.
    fn look(&mut self, canvas: &Canvas, time: f64) {
        let shared = canvas.joints.iter().enumerate().flat_map(|(at, (.., cards))| cards.iter().map(move |card| (at as u64, *card, 1)));
        let now: Vec<Joined> = canvas.links.iter().map(|(a, b)| (*a, *b, 0)).chain(canvas.flows.iter().map(|flow| (flow.from, flow.to, 3))).chain(shared).collect();
        self.new.retain(|(wire, since)| time - since < SPARKS as f64 && now.contains(wire));
        if self.canvas == canvas.id {
            self.new.extend(now.iter().filter(|wire| !self.known.contains(wire)).map(|wire| (*wire, time)));
        } else {
            self.new.clear();
        }
        (self.canvas, self.known) = (canvas.id, now);
    }

    fn age(&self, wire: Joined, time: f64) -> Option<f32> {
        self.new.iter().find(|(new, _)| *new == wire).map(|(_, since)| (time - since) as f32)
    }
}

/// The part of a new wire that is there already.
fn grown(points: &[Pos2], age: Option<f32>) -> &[Pos2] {
    let part = egui::emath::easing::cubic_out((age.unwrap_or(GROWS) / GROWS).clamp(0.0, 1.0));
    &points[..((points.len() as f32 * part) as usize).clamp(6.min(points.len()), points.len())]
}

/// A new wire gets its power: the current of each chat shoots over to the other one, and then calms down.
fn surge(painter: &egui::Painter, new: &Surge, k: f32) {
    let Surge { points, age, colors: (from, to), both, time } = new;
    let last = points.len() - 1;
    let long = points.windows(2).map(|pair| pair[0].distance(pair[1])).sum::<f32>() / k;
    // How far it is, and how strong.
    let head = egui::emath::easing::quadratic_out((age / GROWS).min(1.0));
    let power = 1.0 - ((age - GROWS) / (SPARKS - GROWS)).clamp(0.0, 1.0).powi(2);
    for (color, back) in [(*from, false), (*to, true)].into_iter().filter(|(_, back)| *both || !back) {
        let line = strand(points, back, *both, *time, k);
        // Behind its head all is under power, before it there is nothing yet.
        let light = |at: usize, soft: f32| {
            let part = at as f32 / last as f32;
            let behind = (head - if back { 1.0 - part } else { part }) * long;
            if behind < 0.0 && head < 1.0 { (0.0, 0.0) } else { (power * if head < 1.0 { (behind / (soft * 1.3 + 3.0)).clamp(0.0, 1.0).powf(0.8) } else { 1.0 }, (-behind.max(0.0) / 45.0).exp() * (1.0 - head).min(0.2) * 5.0) }
        };
        for (half, soft, strong, white) in [(0.0, 16.0, 0.14, 0.0), (0.3, 6.0, 0.28, 0.0), (1.1, 1.0, 1.0, 0.12)] {
            strip(painter, &line, |at| {
                let (light, front) = light(at, soft);
                ((half * (0.5 + 0.5 * light) * (1.0 + front)) * k, (soft * (1.0 + 0.5 * front)).max(0.8) * k, mix(color, Color32::WHITE, white).gamma_multiply(strong * light))
            });
        }
    }
}

/// What the wheel does: one turn either zooms or moves words, from its start to its end.
#[derive(Default)]
struct Wheel {
    over: Option<u64>, // the card in which you turned it
    words: bool,
    command: bool,
    last: f64,
}

const REST: f64 = 0.28; // how long the zoom has to be still before the letters are made again

/// Where every card is, how big and in which colour, and what is connected. This is what undo brings back.
#[derive(Clone, PartialEq, Debug)]
struct Places {
    cards: Vec<(u64, [f32; 6], usize)>,
    links: Vec<(u64, u64)>,
    boxes: Vec<crate::boxes::Group>,
    marks: Vec<crate::draw::Mark>,
}

impl Places {
    fn of(canvas: &Canvas) -> Places {
        let mut cards: Vec<_> = canvas.cards.iter().map(|card| (card.id, [card.x, card.y, card.w, card.h, card.thin, card.size], card.tint)).collect();
        cards.sort_by_key(|card| card.0);
        Places { cards, links: canvas.links.clone(), boxes: canvas.boxes.clone(), marks: canvas.marks.clone() }
    }

    fn bring_back(&self, canvas: &mut Canvas) {
        for (id, [x, y, w, h, thin, size], tint) in &self.cards {
            if let Some(card) = canvas.card_mut(*id) {
                (card.x, card.y, card.w, card.h, card.thin, card.size, card.tint) = (*x, *y, *w, *h, *thin, *size, *tint);
            }
        }
        canvas.boxes = self.boxes.clone();
        canvas.marks = self.marks.clone();
        canvas.links = self.links.iter().copied().filter(|(a, b)| canvas.card(*a).is_some() && canvas.card(*b).is_some()).collect();
    }
}

impl Velora {
    pub fn new(ctx: &egui::Context, path: PathBuf) -> Velora {
        Velora::with(ctx, crate::accounts::Accounts::load(&path))
    }

    /// With the account that is open there.
    pub fn with(ctx: &egui::Context, mut accounts: crate::accounts::Accounts) -> Velora {
        look::fonts(ctx);
        crate::accounts::use_files(accounts.open);
        let path = accounts.path();
        let mut saved = Saved::load(&path);
        accounts.note(&saved.you, &saved.face);
        let lock = crate::start::Lock { locked: !saved.password.is_empty(), ..Default::default() };
        let updated = saved.agreed && saved.version != env!("CARGO_PKG_VERSION") && !cfg!(test);
        saved.version = env!("CARGO_PKG_VERSION").into();
        // Claude's models are known; Codex tells its own a moment later.
        for card in saved.canvases.iter_mut().flat_map(|canvas| &mut canvas.cards).filter(|card| card.ai == "claude") {
            card.live.models = crate::claude::models();
        }
        look::mix_theme(saved.theme_own);
        look::wear(saved.coat, saved.coat_own);
        look::use_fabric(ctx, saved.fabric);
        if saved.letters != 1.0 {
            ctx.set_zoom_factor(saved.letters);
        }
        let mut ais = crate::ai::all();
        let used = |key: &str| saved.canvases.iter().flat_map(|canvas| &canvas.cards).any(|card| card.ai == key);
        ais.retain(|ai| !crate::ai::QUIET.contains(&ai.key.as_str()) || used(&ai.key) || ai.program().is_some());
        let here = ais.iter().filter(|ai| ai.program().is_some()).map(|ai| ai.key.clone()).collect();
        let zoom = saved.canvases[saved.open].zoom;
        Velora { accounts, tour: None, saved, ais, here, pictures: Pictures::default(), side: false, rename: None, deleting: None, focus: None, picked: None, limits: Vec::new(), models: Default::default(), desk: Default::default(), usage_open: false, talk: crate::talk::Talk::new(), ctx: ctx.clone(), pages: Default::default(), store: Default::default(), help: Default::default(), last_post: Instant::now(), mail: false, last_save: Instant::now(), search: String::new(), splash: (!cfg!(test)).then_some(0.0), started: Instant::now(), lock, wall_picked: false, notice: None, share: None, guard: Default::default(), inboxes: Default::default(), everyone: None, team: None, away: Default::default(), pen: None, changing: None, offer: None, offered: Vec::new(), see_all: false, wheel: Default::default(), sparks: Default::default(), zoomed: (zoom, 0.0), choose: None, wire_menu: None, point_menu: None, flow_mail: Vec::new(), shared: Default::default(), pulled: None, finder: None, menu: None, boxes: Default::default(), save_team: None, update: Default::default(), updated, old: Vec::new(), chats: Vec::new(), door: Default::default(), typed_name: String::new(), past: Vec::new(), ahead: Vec::new(), ways: Default::default(), settled: None, steps: Vec::new(), undone: Vec::new(), home: false, icon: std::sync::Arc::new(look::window_icon()), others: Vec::new(), #[cfg(test)] only_settings: false, #[cfg(test)] seen: Default::default(), drawn_zoom: zoom, fly: None, linking: None, wants_typing: None, tools: Vec::new(), add_at: None, path }
    }

    pub fn canvas(&mut self) -> &mut Canvas {
        let open = self.saved.open.min(self.saved.canvases.len() - 1);
        &mut self.saved.canvases[open]
    }

    pub fn ai(&self, key: &str) -> Option<Ai> {
        self.ais.iter().find(|ai| ai.key == key).cloned()
    }

    pub fn number(&mut self) -> u64 {
        self.saved.next += 1;
        self.saved.next
    }

    /// Puts a new card on the canvas.
    pub fn add(&mut self, kind: Kind, ai: &str, at: Pos2) -> u64 {
        let id = self.number();
        let name = match kind {
            Kind::Chat | Kind::Agent => self.ai(ai).map_or("AI".into(), |ai| ai.name),
            Kind::Command => "Terminal".into(),
            Kind::Note => "Note".into(),
            Kind::Point => "Checkpoint".into(),
            Kind::Widget if ai == crate::free::KEY => crate::free::NAME.into(),
            Kind::Widget if ai == crate::preview::KEY => crate::preview::NAME.into(),
            Kind::Widget if ai == crate::media::KEY => crate::media::NAME.into(),
            Kind::Widget => crate::widget::WIDGETS.iter().find(|widget| widget.0 == ai).map_or("Widget", |widget| widget.1).into(),
        };
        let (w, h) = match kind {
            Kind::Chat => (460.0, 580.0),
            Kind::Agent => (360.0, 320.0),
            Kind::Command => (480.0, 340.0),
            Kind::Note => (280.0, 220.0),
            Kind::Point => (150.0, 34.0),
            Kind::Widget if ai == crate::free::KEY => crate::free::SIZE,
            Kind::Widget if ai == crate::preview::KEY => crate::preview::SIZE,
            Kind::Widget if ai == crate::media::KEY => crate::media::SIZE,
            Kind::Widget => crate::widget::WIDGETS.iter().find(|widget| widget.0 == ai).map_or((260.0, 200.0), |widget| widget.2),
        };
        let (model, effort) = self.saved.models.get(ai).cloned().unwrap_or_default();
        let folder = self.canvas().cards.iter().rev().find(|card| !card.folder.as_os_str().is_empty()).map_or_else(crate::ai::home, |card| card.folder.clone());
        let models = self.models.get(ai).cloned().unwrap_or_default();
        let canvas = self.canvas();
        let at = canvas.free_place(at - vec2(w, h) / 2.0, w, h);
        let name = canvas.free_name(&name);
        let mut card = Card { id, kind, name, ai: ai.into(), x: at.x, y: at.y, w, h, model, effort, folder, ..Default::default() };
        card.live.born = Some(Instant::now());
        card.live.point_new = kind == Kind::Point;
        card.live.models = models;
        if ai == "claude" {
            if card.live.models.is_empty() {
                card.live.models = crate::claude::models();
            }
            if card.model.is_empty() {
                card.model = crate::claude::USUAL.into();
            }
        }
        canvas.cards.push(card);
        self.picked = Some(id);
        id
    }

    /// Moves the view so a card is in the middle.
    pub fn go_to(&mut self, id: u64) {
        if let Some(card) = self.canvas().card(id) {
            self.fly = Some((card.rect().center(), 1.0));
            self.picked = Some(id);
        }
    }

    fn fit(&mut self, view: Rect) {
        if let Some(all) = self.canvas().bounds() {
            let all = all.expand(60.0);
            let zoom = (view.width() / all.width()).min(view.height() / all.height()).clamp(ZOOMS.0, 1.0);
            self.fly = Some((all.center(), zoom));
        }
    }

    /// Remembers every move once your mouse is up.
    fn remember(&mut self, ctx: &egui::Context) {
        if ctx.input(|input| input.pointer.any_down()) {
            return;
        }
        let new = Places::of(self.canvas());
        let id = self.canvas().id;
        match self.settled.take() {
            Some((canvas, old)) if canvas == id => {
                // A card that came or went is not a move.
                let same = old.cards.iter().map(|card| card.0).eq(new.cards.iter().map(|card| card.0));
                if same && old != new {
                    self.steps.push(old);
                    self.undone.clear();
                    if self.steps.len() > 80 {
                        self.steps.remove(0);
                    }
                }
            }
            _ => (self.steps, self.undone) = (Vec::new(), Vec::new()),
        }
        self.settled = Some((id, new));
    }

    pub fn undo_move(&mut self, back: bool) {
        let Some(to) = (if back { self.steps.pop() } else { self.undone.pop() }) else { return };
        let old = Places::of(self.canvas());
        if back { self.undone.push(old) } else { self.steps.push(old) }
        to.bring_back(self.canvas());
        self.settled = Some((self.canvas().id, Places::of(self.canvas())));
    }

    pub fn save(&mut self) {
        let _ = self.saved.save(&self.path);
        self.accounts.note(&self.saved.you, &self.saved.face);
        self.last_save = Instant::now();
    }

    /// Another canvas is open: nothing of the old one goes on.
    pub fn rest(&mut self) {
        self.drawn_zoom = self.canvas().zoom.clamp(ZOOMS.0, ZOOMS.1);
        (self.fly, self.focus, self.linking, self.add_at, self.pen) = (None, None, None, None, None);
    }

    pub fn color(&self, card: &Card) -> Color32 {
        card::color_of(card, self.ais.iter().find(|ai| ai.key == card.ai))
    }

    fn draw_canvas(&mut self, ui: &mut Ui, view: Rect) {
        let look = now();
        let ctx = ui.ctx().clone();
        self.remember(&ctx);
        let back = ui.interact(view, Id::unique("canvas"), Sense::click_and_drag());
        let (mut center, mut zoom) = { let canvas = self.canvas(); (pos2(canvas.center.0, canvas.center.1), canvas.zoom.clamp(ZOOMS.0, ZOOMS.1)) };
        // Moving around: drag the canvas, or hold Space, or use the middle button anywhere.
        let (space, middle, moved) = ctx.input(|input| (input.key_down(egui::Key::Space), input.pointer.middle_down(), input.pointer.delta()));
        let typing = ctx.memory(|memory| memory.focused().is_some());
        let mouse = ctx.input(|input| input.pointer.hover_pos()).filter(|pos| view.contains(*pos) && !self.tools.iter().any(|tool| tool.contains(*pos)) && ctx.layer_id_at(*pos).is_none_or(|layer| layer.order <= egui::Order::Middle));
        let to_canvas = |pos: Pos2, center: Pos2, zoom: f32| center + (pos - view.center()) / zoom;
        let drag_all = mouse.is_some() && (middle || (space && !typing && ctx.input(|input| input.pointer.primary_down())));
        // With Shift, or after "Group box" in the menu, a drag draws a box.
        if back.drag_started_by(egui::PointerButton::Primary) && !space && (self.boxes.next || ctx.input(|input| input.modifiers.shift)) {
            self.boxes.from = ctx.input(|input| input.pointer.press_origin()).map(|pos| to_canvas(pos, center, zoom));
        }
        if self.boxes.from.is_none() && (back.dragged() || drag_all) {
            center -= moved / zoom;
            self.fly = None;
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
        // (While you draw, the cards under the pen are left alone.)
        let over = mouse.filter(|_| self.pen.is_none()).map(|pos| to_canvas(pos, center, zoom)).and_then(|pos| self.canvas().cards.iter().rev().find(|card| card.rect().contains(pos)).map(|card| card.id));
        // The wheel zooms. Over a chat with words in it the wheel moves the words, unless they are too small to read.
        // It is decided once for each turn, so the canvas and a chat never move both. The wheel glides on for a moment:
        // that rest belongs to the card where you turned it, and to nothing else.
        let (turns, command, clock) = ctx.input(|input| (input.events.iter().any(|event| matches!(event, egui::Event::MouseWheel { .. })), input.modifiers.command, input.time));
        if turns {
            if over != self.wheel.over || command != self.wheel.command || clock - self.wheel.last > 0.3 {
                let words = !command && zoom > 0.5 && over.and_then(|id| self.canvas().card(id)).is_some_and(|card| card.kind == Kind::Note || ["list", "work", "buttons", "git", "calendar", crate::live::KEY, crate::free::KEY, crate::preview::KEY, crate::media::KEY].contains(&card.ai.as_str()) || !card.parts.is_empty() || matches!(&card.live.term, Some(Ok(term)) if !term.ended()));
                self.wheel = Wheel { over, words, command, last: clock };
            }
            self.wheel.last = clock;
        } else if over != self.wheel.over {
            ctx.input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
        }
        let reads = self.wheel.words;
        let zooms = !reads && clock - self.wheel.last < 0.3;
        if let Some(pos) = mouse {
            let (pinch, wheel) = ctx.input(|input| (input.zoom_delta(), input.smooth_scroll_delta));
            let factor = if pinch != 1.0 { pinch } else if reads { 1.0 } else { (wheel.y * 0.003).exp() };
            if !reads || pinch != 1.0 {
                ctx.input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
            }
            if factor != 1.0 {
                let under = to_canvas(pos, center, zoom);
                zoom = (zoom * factor).clamp(ZOOMS.0, ZOOMS.1);
                center = under - (pos - view.center()) / zoom;
                self.fly = None;
                ctx.request_repaint();
            }
            // Shift and the wheel, or two fingers sideways.
            if !reads && !command && wheel.x != 0.0 {
                center.x -= wheel.x / zoom;
            }
        }
        if let Some((goal, goal_zoom)) = self.fly {
            let step = 1.0 - (-ctx.input(|input| input.stable_dt).min(0.05) * 11.0).exp();
            center += (goal - center) * step;
            zoom += (goal_zoom - zoom) * step;
            if (goal - center).length() * zoom < 0.4 && (goal_zoom - zoom).abs() < 0.002 {
                (center, zoom) = (goal, goal_zoom);
                self.fly = None;
            }
            ctx.request_repaint();
        }
        // While the zoom changes the letters are stretched; when it rests they are made again, sharp.
        // (Only at the start of a picture: when it is drawn a second time, the letters have to stay as they are.)
        if self.zoomed.0 != zoom {
            self.zoomed = (zoom, clock);
            ctx.request_repaint_after_secs(REST as f32);
        }
        if self.drawn_zoom != zoom && ctx.current_pass_index() == 0 {
            // Far away from the size they were made for, letters get blurry.
            if clock - self.zoomed.1 >= REST || !(0.45..=2.2).contains(&(zoom / self.drawn_zoom)) { self.drawn_zoom = zoom } else { ctx.request_repaint_after_secs(0.05) }
        }
        {
            let canvas = self.canvas();
            (canvas.center, canvas.zoom) = ((center.x, center.y), zoom);
        }

        ui.painter().rect_filled(view, 0.0, look.back);
        let calm = self.wallpaper(ui, view);
        if !calm || std::path::Path::new(&self.saved.wall).is_absolute() {
            points(ui, view, center, zoom);
        }

        let k = self.drawn_zoom;
        let stretch = TSTransform::from_translation(view.center().to_vec2()) * TSTransform::from_scaling(zoom / k) * TSTransform::from_translation(-view.center().to_vec2());
        // Things that rest lie exactly on the pixels. While the zoom moves that would make each of them tremble on its own.
        let still = zoom == k;
        ctx.tessellation_options_mut(|options| (options.round_text_to_pixels, options.round_line_segments_to_pixels, options.round_rects_to_pixels) = (still, still, still));
        let layer = LayerId::new(ui.layer_id().order, Id::unique("cards"));
        ctx.set_sublayer(ui.layer_id(), layer);
        ctx.set_transform_layer(layer, stretch);
        let mut inside = ui.new_child(UiBuilder::new().layer_id(layer).max_rect(view));
        let clip = stretch.inverse() * view;
        inside.set_clip_rect(clip);
        #[cfg(test)]
        {
            self.seen = (view.center(), center);
        }
        let place = |rect: Rect| {
            let min = view.center() + (rect.min - center) * k;
            if still { Rect::from_min_size(pos2(min.x.round(), min.y.round()), (rect.size() * k).round()) } else { Rect::from_min_size(min, rect.size() * k) }
        };
        let pointer = ctx.input(|input| input.pointer.latest_pos()).filter(|_| mouse.is_some() || self.boxes.from.is_some()).map(|pos| to_canvas(pos, center, zoom));
        self.draw_boxes(&inside, &place, pointer, k);
        self.threads(&inside, &|spot: Pos2| view.center() + (spot - center) * k, k);

        self.point_words();
        let mut acts: Vec<(u64, Act)> = Vec::new();
        let mut top = None;
        let ids: Vec<u64> = self.canvas().cards.iter().map(|card| card.id).collect();
        for id in ids {
            let open = self.saved.open;
            let thing = self.saved.canvases[open].is_thing(id);
            // A usage widget with a wire shows only the AIs it is wired to.
            let wired = if thing { self.saved.canvases[open].ais_at(id) } else { Vec::new() };
            let only: Option<Vec<_>> = (!wired.is_empty()).then(|| self.limits.iter().filter(|(key, _)| wired.contains(key)).cloned().collect());
            let Some(at) = self.saved.canvases[open].cards.iter().position(|card| card.id == id) else { continue };
            let rect = place(self.saved.canvases[open].cards[at].rect());
            if !clip.expand(60.0).intersects(rect) {
                continue;
            }
            let card = &mut self.saved.canvases[open].cards[at];
            let ai = self.ais.iter().find(|ai| ai.key == card.ai);
            let color = card::color_of(card, ai);
            let mut ui = inside.new_child(UiBuilder::new().scope_id(Id::unique(("card", id))).max_rect(rect));
            let grab = ui.interact(rect, Id::unique(("grab", id)), Sense::click_and_drag());
            if grab.is_pointer_button_down_on() || (ctx.input(|input| input.pointer.any_pressed()) && over == Some(id)) {
                top = Some(id);
            }
            let point = card.kind == Kind::Point;
            if point && grab.contains_pointer() && ctx.input(|input| input.pointer.secondary_clicked()) && let Some(pos) = ctx.input(|input| input.pointer.interact_pos()) {
                (self.point_menu, self.wire_menu, self.add_at) = (Some((id, pos)), None, None);
            }
            if !point {
                card::frame(&ui, rect, card, self.picked == Some(id), k);
            }
            ui.set_clip_rect(clip.intersect(rect));
            // A new card fades in.
            if let Some(born) = card.live.born {
                let age = born.elapsed().as_secs_f32() / 0.22;
                if age < 1.0 {
                    ui.set_opacity(age);
                    ctx.request_repaint();
                }
            }
            // From far away you see the short version. The two fade into each other while you zoom.
            let far = if point { 0.0 } else { ((0.46 - zoom) / 0.08).clamp(0.0, 1.0) };
            if point {
                ui.set_clip_rect(clip);
                acts.extend(crate::flow::pill(&mut ui, card, rect, self.picked == Some(id), k).map(|act| (id, act)));
            } else if far > 0.0 {
                let mut ui = ui.new_child(UiBuilder::new().id_salt("far").max_rect(rect));
                ui.multiply_opacity(far);
                far_away(&ui, rect, card, color, zoom / k);
            }
            if far < 1.0 && !point {
                let mut ui = ui.new_child(UiBuilder::new().id_salt("near").max_rect(rect));
                ui.multiply_opacity(1.0 - far);
                let head = Rect::from_min_size(rect.min, vec2(rect.width(), 42.0 * k * card.letters()));
                let k = k * card.letters();
                let mut shown = Shown { you: &self.saved.you, me: card.name.clone(), ai, others: &self.others, all: &self.ais, chats: &self.chats, old: &self.old, limits: only.as_deref().unwrap_or(&self.limits), usage: self.limits.iter().find(|(key, _)| *key == card.ai || (card.kind == Kind::Widget && key == "claude")).map(|(_, usage)| usage), pictures: &mut self.pictures, k, scrolls: over == Some(id) && !zooms, alone: false, solo: false, pane: false, rename: &mut self.rename };
                acts.extend(card::header(&mut ui, card, &mut shown, head).into_iter().map(|act| (id, act)));
                let inner = Rect::from_min_max(pos2(rect.left() + 12.0 * k, head.bottom()), rect.max - Vec2::splat(12.0 * k));
                let mut inner = ui.new_child(UiBuilder::new().id_salt("body").max_rect(inner));
                inner.set_clip_rect(clip.intersect(rect));
                acts.extend(card::body(&mut inner, card, &mut shown).into_iter().map(|act| (id, act)));
            }
            if grab.dragged_by(egui::PointerButton::Primary) && !drag_all {
                let by = grab.drag_delta() / k;
                (card.x, card.y) = (card.x + by.x, card.y + by.y);
            }
            // The sides and the lower corners make it bigger or smaller.
            let thick = 9.0 * k;
            let sides = [
                (Rect::from_min_max(pos2(rect.left() - thick / 2.0, rect.top() + 42.0 * k), pos2(rect.left() + thick / 2.0, rect.bottom() - 14.0 * k)), -1.0, 0.0, CursorIcon::ResizeHorizontal),
                (Rect::from_min_max(pos2(rect.right() - thick / 2.0, rect.top() + 42.0 * k), pos2(rect.right() + thick / 2.0, rect.bottom() - 14.0 * k)), 1.0, 0.0, CursorIcon::ResizeHorizontal),
                (Rect::from_min_max(pos2(rect.left() + 14.0 * k, rect.bottom() - thick / 2.0), pos2(rect.right() - 14.0 * k, rect.bottom() + thick / 2.0)), 0.0, 1.0, CursorIcon::ResizeVertical),
                (Rect::from_center_size(rect.left_bottom() + vec2(4.0, -4.0) * k, Vec2::splat(20.0 * k)), -1.0, 1.0, CursorIcon::ResizeNeSw),
                (Rect::from_center_size(rect.max - Vec2::splat(4.0 * k), Vec2::splat(20.0 * k)), 1.0, 1.0, CursorIcon::ResizeNwSe),
            ];
            for (at, (spot, x, y, cursor)) in sides.into_iter().enumerate().filter(|_| !point) {
                let size = ui.interact(spot, Id::unique(("size", id, at)), Sense::drag()).on_hover_cursor(cursor);
                if size.dragged() {
                    pull(card, vec2(x, y), size.drag_delta() / k);
                }
            }
            // The knobs on the left and the right edge: drag one to another card, and the two can talk.
            if thing || [Kind::Chat, Kind::Point].contains(&card.kind) {
                let hint = if card.ai == crate::media::KEY { "Drag to a chat, and its results come here" } else if thing { "Drag to a chat, and its AI knows what is on this" } else { "Drag to another chat, to a widget, or to an empty spot for a checkpoint. You can pull as many wires as you like" };
                for (knob, left) in [(rect.left_center(), true), (rect.right_center(), false)] {
                    let hit = inside.interact(Rect::from_center_size(knob, Vec2::splat(26.0 * k)), Id::unique(("knob", id, left)), Sense::drag()).on_hover_text(hint);
                    let near = ctx.animate_bool_with_time(hit.id.with("near"), over == Some(id) || hit.hovered() || hit.dragged(), 0.15);
                    if near > 0.0 {
                        let hot = ctx.animate_bool_with_time(hit.id.with("hot"), hit.hovered() || hit.dragged(), 0.15);
                        inside.painter().circle(knob, (4.5 * near + 2.5 * hot) * k, mix(look.raised, look.text, hot), Stroke::new(k, mix(look.faint, look.text, hot)));
                    }
                    if hit.drag_started() {
                        self.linking = Some((id, left));
                    }
                }
            }
        }
        if let Some(id) = top {
            // The card you touch comes to the top.
            let cards = &mut self.canvas().cards;
            if let Some(at) = cards.iter().position(|card| card.id == id) {
                let card = cards.remove(at);
                cards.push(card);
            }
            self.picked = Some(id);
        }
        for new in std::mem::take(&mut self.sparks.show) {
            surge(inside.painter(), &new, k);
        }
        if let Some((from, left)) = self.linking {
            let start = self.canvas().card(from).map(|card| place(card.rect())).map(|rect| if left { (rect.left_center(), vec2(-1.0, 0.0)) } else { (rect.right_center(), vec2(1.0, 0.0)) });
            if let (Some(start), Some(pos)) = (start, mouse) {
                let mut points = crate::route::curve(start, (stretch.inverse() * pos, Vec2::ZERO));
                let rope = Rope { ui: &inside, origin: place(Rect::from_min_size(Pos2::ZERO, Vec2::ZERO)).min, scale: k };
                rope.swing((from, 0, 2), &mut points, 0.22);
                inside.painter().add(Shape::line(points, Stroke::new(1.4 * k, look.text)));
            }
            let started = ctx.input(|input| input.pointer.press_origin()).is_some_and(|pos| self.tools.iter().any(|tool| tool.contains(pos)));
            if ctx.input(|input| input.pointer.any_released()) && !started {
                self.linking = None;
                let pulled = self.pulled.take();
                let is_thing = |app: &mut Velora, id: u64| app.canvas().is_thing(id);
                let is_point = |app: &mut Velora, id: u64| app.canvas().card(id).is_some_and(|card| card.kind == Kind::Point);
                if let Some(to) = over.filter(|to| *to != from && self.canvas().fits(from, *to)) {
                    // A new wire can be two things. One that you only put somewhere else stays what it was.
                    match (pulled, mouse) {
                        (None, Some(pos)) if ![from, to].iter().any(|id| is_point(self, *id) || is_thing(self, *id)) => self.choose = Some((from, to, pos)),
                        _ => {
                            self.canvas().wire(from, to);
                            self.wired_note(from, to);
                        }
                    }
                } else if let Some((spot, on)) = mouse.filter(|_| !is_point(self, from) && !is_thing(self, from)).map(|pos| to_canvas(pos, center, zoom)).and_then(|spot| Some((spot, self.wire_at(spot, from, 16.0 / zoom)?))) {
                    // Dropped on another wire: they share it now.
                    match on {
                        Ok(link) => self.canvas().join(from, link, spot),
                        Err(joint) => self.canvas().join_at(from, joint),
                    }
                } else if let (Some((a, b, start)), Some(pos)) = (pulled, mouse) {
                    if b != 0 && (stretch.inverse() * pos).distance(start) < 30.0 * k {
                        // You only touched it: it stays.
                        self.canvas().wire(a, b);
                    } else {
                        let free = to_canvas(pos, center, zoom);
                        self.canvas().loose.push((from, free.x, free.y));
                    }
                } else if let Some(pos) = mouse.filter(|pos| over.is_none() && !is_thing(self, from) && start.is_some_and(|(knob, _)| (stretch.inverse() * *pos).distance(knob) > 50.0 * k)) {
                    // Dropped in the middle of nowhere: a checkpoint, where you type what has to be done.
                    let point = self.add(Kind::Point, "", to_canvas(pos, center, zoom));
                    self.canvas().wire(from, point);
                }
            }
        }
        self.draw_marks(&inside, &|spot: Pos2| view.center() + (spot - center) * k, mouse.map(|pos| to_canvas(pos, center, zoom)), k, drag_all);
        for (id, act) in acts {
            self.act(id, act, &ctx);
        }

        if self.canvas().cards.is_empty() && self.pen.is_none() && self.canvas().marks.is_empty() {
            let mut hint = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(view.center(), vec2(420.0, 170.0))).layout(Layout::top_down(Align::Center)));
            let (spot, _) = hint.allocate_exact_size(Vec2::splat(76.0), Sense::hover());
            look::mascot(&hint, spot, look::Mood::Calm);
            hint.add_space(4.0);
            hint.label(RichText::new("Double-click for a new chat").font(look::title(22.0)).color(look.text));
            hint.label(RichText::new("Right-click for more, scroll to zoom").font(text(13.5)).color(look.faint));
            hint.add_space(6.0);
            if look::button(&mut hint, "Start a team", false, 1.0).clicked() {
                self.open_team();
            }
        }
        let on_wire = self.wire_menu.is_some_and(|(_, place)| Some(place) == ctx.input(|input| input.pointer.interact_pos()));
        if back.clicked() {
            self.picked = None;
        }
        if let Some(pos) = back.interact_pointer_pos() {
            if back.double_clicked() {
                let usual = self.usual();
                let id = self.add(Kind::Chat, &usual, to_canvas(pos, center, zoom));
                self.wants_typing = Some(id);
            } else if back.secondary_clicked() && !on_wire && self.boxes.menu.is_none() {
                self.add_at = Some((pos, to_canvas(pos, center, zoom)));
            }
        }
        self.add_menu(&ctx);
        self.choose_wire(&ctx);
        self.wire_window(&ctx);
        self.point_window(&ctx);
        self.box_menu(&ctx);
        self.everyone_window(&ctx, view);
        self.best_window(&ctx, view);
        self.team_window(&ctx, view);
        self.save_team_window(&ctx, view);
        if std::mem::take(&mut self.see_all) {
            self.fit(view.shrink2(vec2(56.0, 0.0))); // (the tools at the right need some room)
        }
        // The tools lie on top of the cards.
        let area = egui::Area::new(Id::unique("tools")).order(egui::Order::Middle).fixed_pos(view.min).constrain(false);
        area.show(&ctx, |ui| self.rail(ui, view, center));
        self.draw_tools(&ctx, view);
    }

    /// The wire at this place of the canvas that doesn't go to `from`: a usual one, or the number of a shared one.
    fn wire_at(&mut self, spot: Pos2, from: u64, near: f32) -> Option<Result<(u64, u64), usize>> {
        let canvas = &self.saved.canvases[self.saved.open];
        if let Some(at) = canvas.joints.iter().position(|(x, y, cards)| !cards.contains(&from) && pos2(*x, *y).distance(spot) < near * 1.6) {
            return Some(Err(at));
        }
        canvas.links.iter().filter(|(a, b)| !canvas.is_thing(*a) && !canvas.is_thing(*b)).find(|(a, b)| *a != from && *b != from && self.ways.1.get(&(*a, *b)).is_some_and(|way| way.iter().any(|point| point.distance(spot) < near))).map(|link| Ok(*link))
    }

    /// The lines between cards.
    fn threads(&mut self, ui: &Ui, place: &impl Fn(Pos2) -> Pos2, k: f32) {
        let look = now();
        let time = ui.input(|input| input.time) as f32;
        let mut pull = None;
        // A right click on a wire opens its menu.
        let right = ui.input(|input| input.pointer.secondary_clicked()).then(|| ui.input(|input| input.pointer.interact_pos())).flatten();
        let mut asked: Option<crate::wires::Wire> = None;
        let clock = ui.input(|input| input.time);
        self.sparks.look(&self.saved.canvases[self.saved.open], clock);
        if !self.sparks.new.is_empty() {
            ui.ctx().request_repaint();
        }
        let mut bursts: Vec<Surge> = Vec::new();
        let canvas = &self.saved.canvases[self.saved.open];
        let layer = ui.ctx().layer_transform_to_global(ui.layer_id()).unwrap_or_default().inverse();
        // (While you pull, the place where you took it counts: a fast hand is already somewhere else.)
        if !ui.input(|input| input.pointer.primary_down()) {
            ui.data_mut(|data| data.insert_temp(Id::unique("held wire"), None::<Held>));
        }
        let bends = held(ui);
        if bends.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            ui.ctx().request_repaint();
        }
        let mouse = ui.input(|input| input.pointer.press_origin().filter(|_| input.pointer.primary_down()).or(input.pointer.hover_pos())).map(|pos| layer * pos).filter(|pos| !canvas.cards.iter().any(|card| Rect::from_two_pos(place(card.rect().min), place(card.rect().max)).contains(*pos)));
        let mouse = mouse.filter(|_| bends.is_none());
        // The ways are only looked for again when a card moved.
        let mut all: Vec<(u64, Rect)> = canvas.cards.iter().map(|card| (card.id, card.rect())).collect();
        all.sort_by_key(|card| card.0);
        let links = canvas.links.iter().map(|(a, b)| (*a, *b, false));
        let agents = canvas.cards.iter().filter(|card| card.kind == Kind::Agent).map(|card| (card.parent, card.id, true));
        let lines: Vec<(u64, u64, bool)> = links.chain(agents).collect();
        let ends = lines.iter().map(|(a, b, _)| (*a, *b)).collect();
        if self.ways.0 != (all.clone(), Vec::clone(&ends)) {
            self.ways = ((all.clone(), ends), Default::default());
            let rect = |id: u64| all.iter().find(|(other, _)| *other == id).map(|(_, rect)| *rect);
            let known: Vec<(u64, u64, Rect, Rect)> = lines.iter().filter_map(|(a, b, _)| Some((*a, *b, rect(*a)?, rect(*b)?))).collect();
            for ((from, to, a, b), (start, end)) in known.iter().zip(spread(&known)) {
                let others: Vec<Rect> = all.iter().filter(|(id, _)| id != from && id != to).map(|(_, rect)| *rect).collect();
                self.ways.1.insert((*from, *to), crate::route::way(start, end, [*a, *b], &others));
            }
        }
        let key = if canvas.joints.is_empty() { String::new() } else { format!("{all:?}{:?}", canvas.joints) };
        if self.shared.0 != key {
            self.shared = (key, HashMap::new());
            for (at, (x, y, cards)) in canvas.joints.iter().enumerate() {
                let middle = Rect::from_center_size(pos2(*x, *y), Vec2::splat(2.0));
                for (id, rect) in all.iter().filter(|(id, _)| cards.contains(id)) {
                    let others: Vec<Rect> = all.iter().filter(|(other, _)| other != id).map(|(_, rect)| *rect).collect();
                    let (start, end) = nearest(*rect, middle);
                    self.shared.1.insert((at, *id), crate::route::way(start, (middle.center(), end.1), [*rect, middle], &others));
                }
            }
        }
        let rope = Rope { ui, origin: place(Pos2::ZERO), scale: place(pos2(1.0, 0.0)).x - place(Pos2::ZERO).x };
        for (from, to, agent) in lines {
            let (Some(a), Some(b), Some(way)) = (canvas.card(from), canvas.card(to), self.ways.1.get(&(from, to))) else { continue };
            let mut points: Vec<Pos2> = way.iter().map(|spot| place(*spot)).collect();
            rope.swing((from, to, 0), &mut points, 0.0);
            let own = if agent { Default::default() } else { canvas.wire_look(from, to) };
            let (ca, cb) = own.colors((self.color(a), self.color(b)));
            let live = a.busy() && b.busy() || (agent && b.busy());
            let age = self.sparks.age((from, to, 0), clock);
            if let Some(age) = age {
                bursts.push(Surge { points: points.to_vec(), age, colors: (ca, cb), both: !agent, time: if live { time } else { 0.0 } });
            }
            // (Until its currents have arrived, there is no wire yet.)
            if age.is_none_or(|age| age >= GROWS) {
                ribbon(ui.painter(), &points, (ca, cb), live.then(|| (time, went(ui, (from, to, 0), &points, k))), !agent, own.wide(), k);
                crate::wires::label(ui, &points, &own.name, ca, 0.0, k);
            }
            if !agent {
                // Near an end you pull that end off. The middle only bends.
                let near = |mouse: &Pos2| points.iter().any(|spot| spot.distance(*mouse) < 13.0 * k);
                if let Some(spot) = mouse.filter(|mouse| near(mouse)) {
                    let grip = ui.interact(Rect::from_center_size(spot, Vec2::splat(22.0 * k)), Id::unique(("pull", from, to)), Sense::drag()).on_hover_cursor(CursorIcon::Grab).on_hover_text("Drag to bend it. Pull near an end to take that end off, right-click to change it");
                    if right.is_some() && grip.contains_pointer() {
                        asked = Some(crate::wires::Wire::Talk(from, to));
                    }
                    let end = end_at(&points, spot, k);
                    let last = points.len() - 1;
                    // (The end that you pull comes off, the other one stays.)
                    let (stays, end_, next, off) = if end == Some(true) { (to, points[last], points[last - 1], points[0]) } else { (from, points[0], points[1], points[last]) };
                    if end.is_some() {
                        ui.painter().circle(off, 6.0 * k, look.text, Stroke::new(k, look.text));
                    }
                    let drags = grip.is_pointer_button_down_on() && ui.input(|input| input.pointer.is_decidedly_dragging());
                    if drags && end.is_none() {
                        hold(ui, (from, to, 0), &points, spot);
                    } else if drags {
                        pull = Some((from, to, stays, next.x < end_.x, spot));
                    }
                }
            }
        }
        // Flows: arrows with Start and Stop.
        let (mut did, mut cut) = (None, None);
        for flow in &canvas.flows {
            let (Some(a), Some(b)) = (canvas.card(flow.from), canvas.card(flow.to)) else { continue };
            let box_ = |rect: Rect| Rect::from_two_pos(place(rect.min), place(rect.max));
            let (start, end) = nearest(box_(a.rect()), box_(b.rect()));
            let mut points = crate::route::curve(start, end);
            // It takes a small bow, so it never lies on a wire between the same chats, or on the arrow back.
            let bow = (end.0 - start.0).normalized();
            let last = (points.len() - 1) as f32;
            points.iter_mut().enumerate().for_each(|(at, point)| *point += vec2(-bow.y, bow.x) * -34.0 * k * (at as f32 / last * std::f32::consts::PI).sin());
            rope.swing((flow.from, flow.to, 3), &mut points, 0.0);
            let works = flow.on && (a.busy() || b.busy());
            let at_point = a.kind == Kind::Point || b.kind == Kind::Point;
            let own = canvas.wire_look(flow.from, flow.to);
            let color = own.colors((self.color(a), self.color(b))).0;
            if let Some(spot) = mouse.filter(|mouse| points.iter().any(|spot| spot.distance(*mouse) < 13.0 * k)) {
                let grip = ui.interact(Rect::from_center_size(spot, Vec2::splat(22.0 * k)), Id::unique(("flow pull", flow.from, flow.to)), Sense::drag()).on_hover_cursor(CursorIcon::Grab);
                if right.is_some() && grip.contains_pointer() {
                    asked = Some(crate::wires::Wire::Flow(flow.from, flow.to));
                }
                let grip = grip.on_hover_text(if at_point { "Drag to bend it. Pull near an end to take that end off, right-click to change it" } else { "Drag to bend it, right-click to change it" });
                let drags = grip.is_pointer_button_down_on() && ui.input(|input| input.pointer.is_decidedly_dragging());
                let end = end_at(&points, spot, k).filter(|_| at_point);
                if drags && end.is_none() {
                    hold(ui, (flow.from, flow.to, 3), &points, spot);
                } else if drags {
                    cut = Some((flow.from, flow.to, points[1].x < points[0].x, spot));
                }
            }
            let age = self.sparks.age((flow.from, flow.to, 3), clock);
            if let Some(age) = age {
                bursts.push(Surge { points: points.to_vec(), age, colors: own.colors((self.color(a), self.color(b))), both: false, time: 0.0 });
            }
            if let Some(what) = crate::flow::arrow(ui, flow, grown(&points, age), color, own.wide(), works, !at_point && age.is_none_or(|age| age >= GROWS), k) {
                did = Some((flow.from, flow.to, what));
            }
            if age.is_none_or(|age| age >= GROWS) {
                crate::wires::label(ui, &points, &own.name, color, if at_point { 0.0 } else { 27.0 }, k);
            }
        }
        // One wire for many chats: it splits at a point that you can move.
        let (mut moved, mut left_it) = (None, None);
        for (at, (x, y, cards)) in canvas.joints.iter().enumerate() {
            let middle = place(pos2(*x, *y));
            for id in cards {
                let Some(card) = canvas.card(*id) else { continue };
                let Some(way) = self.shared.1.get(&(at, *id)) else { continue };
                let left = *x < card.rect().center().x;
                let color = self.color(card);
                let mut points: Vec<Pos2> = way.iter().map(|spot| place(*spot)).collect();
                rope.swing((at as u64, *id, 1), &mut points, 0.0);
                let age = self.sparks.age((at as u64, *id, 1), clock);
                if let Some(age) = age {
                    bursts.push(Surge { points: points.to_vec(), age, colors: (color, color), both: false, time: 0.0 });
                }
                ui.painter().add(Shape::line(grown(&points, age).to_vec(), Stroke::new(1.6 * k, color.gamma_multiply(0.85))));
                if card.busy() {
                    // A light runs from the chat that works to the others.
                    let at = (went(ui, (at as u64, *id, 1), &points, k) * (points.len() - 1) as f32) as usize;
                    ui.painter().circle_filled(points[at], 2.6 * k, look.text);
                    ui.ctx().request_repaint_after_secs(1.0 / 30.0);
                }
                if let Some(spot) = mouse.filter(|mouse| mouse.distance(middle) > 16.0 * k && points.iter().any(|spot| spot.distance(*mouse) < 13.0 * k)) {
                    let grip = ui.interact(Rect::from_center_size(spot, Vec2::splat(22.0 * k)), Id::unique(("joint pull", at, id)), Sense::drag()).on_hover_cursor(CursorIcon::Grab).on_hover_text("Drag to bend it. Pull near an end to take this chat off, right-click for more");
                    if right.is_some() && grip.contains_pointer() {
                        asked = Some(crate::wires::Wire::Shared(at, *id));
                    }
                    let drags = grip.is_pointer_button_down_on() && ui.input(|input| input.pointer.is_decidedly_dragging());
                    if drags && end_at(&points, spot, k).is_none() {
                        hold(ui, (at as u64, *id, 1), &points, spot);
                    } else if drags {
                        left_it = Some((at, *id, left, spot));
                    }
                }
            }
            let hit = ui.interact(Rect::from_center_size(middle, Vec2::splat(28.0 * k)), Id::unique(("joint", at)), Sense::drag()).on_hover_cursor(CursorIcon::Grab).on_hover_text("These chats share one wire. Drag to move it");
            ui.painter().circle(middle, if hit.hovered() { 7.0 } else { 5.5 } * k, if hit.hovered() { look.text } else { look.raised }, Stroke::new(1.4 * k, look.text));
            if hit.dragged() {
                let step = hit.drag_delta() / (place(pos2(1.0, 0.0)).x - place(Pos2::ZERO).x);
                moved = Some((at, step));
            }
        }
        self.sparks.show = bursts;
        if let (Some(wire), Some(place)) = (asked, right) {
            (self.wire_menu, self.choose, self.add_at) = (Some((wire, place)), None, None);
        }
        // Wires that hang loose: one end is still in its card, the other waits for you.
        let mut taken = None;
        for (at, (id, x, y)) in canvas.loose.iter().enumerate() {
            let Some(card) = canvas.card(*id) else { continue };
            let (rect, free) = (card.rect(), pos2(*x, *y));
            let left = free.x < rect.center().x;
            let start = if left { (place(rect.left_center()), vec2(-1.0, 0.0)) } else { (place(rect.right_center()), vec2(1.0, 0.0)) };
            let free = place(free);
            let color = self.color(card);
            let mut points = crate::route::curve(start, (free, Vec2::ZERO));
            rope.swing((*id, 0, 2), &mut points, 0.22);
            ui.painter().add(Shape::line(points.clone(), Stroke::new(1.4 * k, color.gamma_multiply(0.7))));
            let hit = ui.interact(Rect::from_center_size(free, Vec2::splat(30.0 * k)), Id::unique(("loose", id, at)), Sense::drag()).on_hover_cursor(CursorIcon::Grab).on_hover_text("Pull this end to a chat to connect it");
            ui.painter().circle(free, if hit.hovered() { 7.0 } else { 5.5 } * k, if hit.hovered() { look.text } else { look.raised }, Stroke::new(1.4 * k, color));
            // The end in the card can come off too: then the wire is gone.
            let other = mouse.filter(|mouse| !hit.hovered() && points.iter().any(|spot| spot.distance(*mouse) < 13.0 * k)).map(|spot| ui.interact(Rect::from_center_size(spot, Vec2::splat(22.0 * k)), Id::unique(("loose pull", id, at)), Sense::drag()).on_hover_cursor(CursorIcon::Grab).on_hover_text("Pull to take this end off too: then the wire is gone"));
            let moves = ui.input(|input| input.pointer.is_decidedly_dragging());
            if moves && hit.is_pointer_button_down_on() {
                taken = Some((at, Some((*id, left, free))));
            } else if moves && other.is_some_and(|other| other.is_pointer_button_down_on()) {
                if mouse.is_some_and(|spot| end_at(&points, spot, k) == Some(true)) {
                    taken = Some((at, None));
                } else if let Some(spot) = mouse {
                    hold(ui, (*id, 0, 2), &points, spot);
                }
            }
        }
        if let Some((from, to, what)) = did {
            self.flow_did(from, to, what);
        }
        if let Some((from, to, left, spot)) = cut {
            self.flow_did(from, to, crate::flow::Did::Remove);
            (self.linking, self.pulled) = (Some((from, left)), Some((from, to, spot)));
        }
        if let Some((at, step)) = moved {
            let joint = &mut self.canvas().joints[at];
            (joint.0, joint.1) = (joint.0 + step.x, joint.1 + step.y);
        }
        if let Some((at, id, left, spot)) = left_it {
            self.canvas().leave(id, Some(at));
            (self.linking, self.pulled) = (Some((id, left)), Some((id, 0, spot)));
        }
        if let Some((at, again)) = taken {
            self.canvas().loose.remove(at);
            if let Some((id, left, free)) = again {
                (self.linking, self.pulled) = (Some((id, left)), Some((id, 0, free)));
            }
        }
        if let Some((from, to, stays, left, spot)) = pull {
            self.canvas().links.retain(|link| *link != (from, to));
            (self.linking, self.pulled) = (Some((stays, left)), Some((from, to, spot)));
        }
    }

    /// Where a wire is on the screen, for the pictures.
    #[cfg(test)]
    pub fn way_of(&mut self, from: u64, to: u64) -> Vec<Pos2> {
        let ((screen, center), zoom) = (self.seen, self.canvas().zoom);
        self.ways.1.get(&(from, to)).unwrap().iter().map(|spot| screen + (*spot - center) * zoom).collect()
    }

    #[cfg(test)]
    pub fn pretend_pull(&mut self, id: u64) {
        self.linking = Some((id, true));
    }

    #[cfg(test)]
    pub fn on_screen(&mut self, spot: Pos2) -> Pos2 {
        self.seen.0 + (spot - self.seen.1) * self.canvas().zoom
    }

    /// The menu to put something new on the canvas.
    fn add_menu(&mut self, ctx: &egui::Context) {
        let Some((screen, place)) = self.add_at else { return };
        let mut pick: Option<(Kind, String)> = None;
        let (mut tidy, mut team, mut draw, mut pen) = (false, false, false, false);
        let mut sides = Vec::new(); // the rows of the category that is open
        let area = egui::Area::new(Id::unique("add")).kind(egui::UiKind::Menu).order(egui::Order::Foreground).fixed_pos(screen).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(210.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                    let (ready, other): (Vec<_>, Vec<_>) = self.ais.iter().partition(|ai| self.here.contains(&ai.key));
                    for ai in ready {
                        if menu_row(ui, look::ai_sign(&ai.key), &ai.name, "", false).clicked() {
                            pick = Some((Kind::Chat, ai.key.clone()));
                        }
                    }
                    if !other.is_empty() {
                        sides.push(crate::widget::category(ui, Icon::More, "More AIs", |ui| {
                            for ai in &other {
                                if menu_row(ui, look::ai_sign(&ai.key), &ai.name, "Get it", false).clicked() {
                                    crate::chat::open_web(&ai.site);
                                }
                            }
                        }));
                    }
                    ui.separator();
                    sides.push(crate::widget::category(ui, Icon::Cards, "Cards", |ui| {
                        let cards = [(Icon::Note, "Note", "", Kind::Note, ""), (Icon::Command, "Terminal", "", Kind::Command, ""), (Icon::Forward, "Checkpoint", "A box for what has to be done. Any number of chats can go in and out", Kind::Point, ""), (Icon::Play, "Live preview", "A website or game on this computer, running on the canvas", Kind::Widget, crate::preview::KEY), (Icon::Image, crate::media::NAME, "What your chats answered, did and made", Kind::Widget, crate::media::KEY)];
                        for (sign, name, hint, kind, key) in cards {
                            let mut row = menu_row(ui, Sign::Icon(sign), name, "", false);
                            if !hint.is_empty() {
                                row = row.on_hover_text(hint);
                            }
                            if row.clicked() {
                                pick = Some((kind, key.into()));
                            }
                        }
                        draw = menu_row(ui, Sign::Icon(Icon::Square), "Group box", "Shift+drag", false).on_hover_text("Then drag on the canvas, around the chats that belong together").clicked();
                    }));
                    sides.push(crate::widget::category(ui, Icon::Widgets, "Widgets", |ui| {
                        if let Some(key) = crate::widget::rows(ui) {
                            pick = Some((Kind::Widget, key.into()));
                        }
                    }));
                    ui.separator();
                    team = menu_row(ui, Sign::Icon(Icon::Team), "A team of AIs", "", false).clicked();
                    pen = menu_row(ui, Sign::Icon(Icon::Pencil), "Draw", "", false).clicked();
                    if self.saved.canvases[self.saved.open].cards.len() > 1 {
                        tidy = menu_row(ui, Sign::Icon(Icon::Tidy), "Tidy up the canvas", "", false).clicked();
                    }
                });
            });
        });
        if tidy {
            self.canvas().tidy();
            self.add_at = None;
        }
        if team {
            self.open_team();
            self.add_at = None;
        }
        if pen {
            self.pen = Some(Default::default());
            self.add_at = None;
        }
        if draw {
            self.boxes.next = true;
            self.add_at = None;
        }
        if let Some((kind, ai)) = pick {
            self.add(kind, &ai, place);
            self.add_at = None;
        } else if ctx.input(|input| input.key_pressed(egui::Key::Escape) || (input.pointer.any_pressed() && !std::iter::once(area.response.rect).chain(sides.iter().flatten().copied()).any(|rect| rect.expand(4.0).contains(input.pointer.interact_pos().unwrap_or_default())))) {
            self.add_at = None;
        }
    }

    /// The tools at the right, and the bar above the card you picked.
    fn rail(&mut self, ui: &mut Ui, view: Rect, center: Pos2) {
        let look = now();
        let zoom = self.canvas().zoom;
        let goal = self.fly.map_or(zoom, |(_, zoom)| zoom);
        self.tools.clear();
        let box_ = |ui: &Ui, rect: Rect| {
            ui.painter().rect(rect, 9.0, mix(look.back, look.raised, 0.55), Stroke::new(1.0, look.line), StrokeKind::Inside);
        };
        // The name of the canvas has a row of its own above the tools.
        let room = Rect::from_min_max(view.min + vec2(0.0, 40.0), view.max);
        let head = self.canvas_head(ui, view);
        self.tools.extend(head);
        let mut y = room.top() + 6.0;
        let mut hit = None;
        for tools in [&[(Icon::Chat, "Add a chat, a terminal or a note"), (Icon::Team, "Start a team of AIs"), (Icon::Send, "Send one message to everyone"), (Icon::Pencil, "Draw"), (Icon::Layers, "Skills and plugins")][..], &[(Icon::Plus, "Zoom in (scroll up)"), (Icon::Minus, "Zoom out (scroll down)")], &[(Icon::Undo, "Undo the last move (Ctrl+Z)"), (Icon::Redo, "Do it again (Ctrl+Y)")], &[(Icon::Fit, "See everything (Ctrl+0)"), (Icon::Tidy, "Tidy up"), (Icon::Help, "Help")]] {
            let group = Rect::from_min_size(pos2(view.right() - 48.0, y), vec2(34.0, 34.0 * tools.len() as f32));
            box_(ui, group);
            self.tools.push(group);
            for (at, (what, hint)) in tools.iter().enumerate() {
                let spot = Rect::from_min_size(pos2(group.left(), group.top() + 34.0 * at as f32), Vec2::splat(34.0));
                if at > 0 {
                    ui.painter().hline(spot.shrink(1.0).x_range(), spot.top(), Stroke::new(1.0, look.line));
                }
                let off = (*what == Icon::Undo && self.steps.is_empty()) || (*what == Icon::Redo && self.undone.is_empty());
                let response = ui.interact(spot, Id::unique(("tool", *hint)), Sense::click());
                if off {
                    icon(ui.painter(), spot.center(), 15.7, *what, mix(look.back, look.faint, 0.45));
                } else {
                    look::paint_button(ui, spot.shrink(3.0), &response, *what, hint);
                }
                if response.on_hover_text(*hint).clicked() {
                    hit = Some((*what, spot));
                }
            }
            y = group.bottom() + 8.0;
        }
        match hit {
            Some((Icon::Chat, spot)) => self.add_at = Some((pos2(spot.left() - 222.0, spot.top()), center)),
            Some((Icon::Send, _)) => self.open_everyone(),
            Some((Icon::Team, _)) => self.open_team(),
            Some((Icon::Pencil, _)) => self.pen = if self.pen.is_some() { None } else { Some(Default::default()) },
            Some((Icon::Layers, _)) => self.toggle_store(),
            Some((Icon::Plus, _)) => self.fly = Some((center, (goal * 1.25).clamp(ZOOMS.0, ZOOMS.1))),
            Some((Icon::Minus, _)) => self.fly = Some((center, (goal / 1.25).clamp(ZOOMS.0, ZOOMS.1))),
            Some((Icon::Undo, _)) => self.undo_move(true),
            Some((Icon::Redo, _)) => self.undo_move(false),
            Some((Icon::Fit, _)) => self.fit(room),
            Some((Icon::Tidy, _)) => {
                self.canvas().tidy();
                self.fit(room);
            }
            Some((Icon::Help, _)) => self.open_page(crate::pages::Page::Help, 0),
            _ => {}
        }
        let percent = Rect::from_min_size(view.right_bottom() - vec2(90.0, 42.0), vec2(76.0, 28.0));
        self.tools.push(percent);
        box_(ui, percent);
        let response = ui.interact(percent, Id::unique("zoom menu"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Zoom"));
        let color = if response.hovered() { look.text } else { look.dim };
        ui.painter().text(percent.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, format!("{:.0}%", zoom * 100.0), text(12.5), color);
        icon(ui.painter(), percent.right_center() - vec2(14.0, 0.0), 11.0, Icon::Up, look.faint);
        egui::Popup::menu(&response).show(|ui| {
            ui.set_width(170.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            for size in [0.25, 0.5, 0.75, 1.0, 1.5] {
                if look::menu_row(ui, look::Sign::None, &format!("{:.0}%", size * 100.0), "", (zoom - size).abs() < 0.005).clicked() {
                    self.fly = Some((center, size));
                    ui.close();
                }
            }
            ui.separator();
            if look::menu_row(ui, look::Sign::None, "See everything", "Ctrl+0", false).clicked() {
                self.fit(room);
                ui.close();
            }
        });
        if self.saved.map && self.canvas().cards.len() > 1 {
            self.map(ui, view, center, zoom);
        }
        self.card_bar(ui, view, center, zoom);
    }

    /// What you can do with the card you picked, in a small bar above it.
    fn card_bar(&mut self, ui: &mut Ui, view: Rect, center: Pos2, zoom: f32) {
        let look = now();
        let Some(id) = self.picked else { return };
        let Some(card) = self.canvas().card(id).filter(|card| card.kind != Kind::Point) else { return };
        let chat = matches!(card.kind, Kind::Chat | Kind::Command);
        let rect = Rect::from_min_size(view.center() + (card.rect().min - center) * zoom, card.rect().size() * zoom);
        let wide = if chat { 428.0 } else { 370.0 };
        if !view.intersects(rect) {
            return;
        }
        let left = (rect.center().x - wide / 2.0).clamp(view.left() + 8.0, (view.right() - wide - 60.0).max(view.left() + 8.0));
        let bar = Rect::from_min_size(pos2(left, bar_top(rect, Rect::from_min_max(view.min + vec2(0.0, 40.0), view.max))), vec2(wide, 35.0));
        self.tools.push(bar);
        let shadow = egui::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(90) };
        ui.painter().add(shadow.as_shape(bar, 9.0));
        ui.painter().rect(bar, 9.0, mix(look.back, look.raised, 0.8), Stroke::new(1.0, mix(look.line, look.text, 0.08)), StrokeKind::Inside);
        ui.interact(bar, Id::unique("card bar"), Sense::click_and_drag());
        let mut x = bar.left() + 5.0;
        let mut acts = Vec::new();
        let button = |ui: &mut Ui, x: &mut f32, what: Icon, hint: &str| {
            let spot = Rect::from_center_size(pos2(*x + 14.0, bar.center().y), Vec2::splat(27.0));
            *x += 29.0;
            let response = ui.interact(spot, Id::unique(("card bar", hint)), Sense::click());
            look::paint_button(ui, spot, &response, what, hint);
            response.on_hover_text(hint)
        };
        let split = |ui: &Ui, x: &mut f32| {
            ui.painter().vline(*x + 4.0, egui::Rangef::new(bar.top() + 9.0, bar.bottom() - 9.0), Stroke::new(1.0, mix(look.line, look.text, 0.08)));
            *x += 9.0;
        };
        if button(ui, &mut x, Icon::Grow, "Open big").clicked() {
            acts.push(Act::Grow);
        }
        if button(ui, &mut x, Icon::Pencil, "Rename").clicked() {
            acts.push(Act::Rename);
        }
        if chat {
            if button(ui, &mut x, Icon::Folder, "Pick the folder it works in").clicked() {
                acts.push(Act::PickFolder);
            }
            if button(ui, &mut x, Icon::Link, "Connect: click the chat it may talk to").clicked() {
                self.linking = Some((id, false));
            }
        }
        split(ui, &mut x);
        let trash = button(ui, &mut x, Icon::Trash, "Delete");
        if trash.clicked() {
            acts.push(Act::Close);
        }
        split(ui, &mut x);
        // How big its letters are.
        let size = self.canvas().card(id).map_or(1.0, Card::letters);
        let less = button(ui, &mut x, Icon::Minus, "Smaller letters").clicked();
        ui.painter().text(pos2(x + 23.0, bar.center().y), Align2::CENTER_CENTER, format!("{:.0}%", size * 100.0), text(12.0), look.dim);
        x += 46.0;
        let more = button(ui, &mut x, Icon::Plus, "Bigger letters").clicked();
        if (less || more) && let Some(card) = self.canvas().card_mut(id) {
            card.size = ((size + if more { 0.1 } else { -0.1 }) * 10.0).round().clamp(6.0, 18.0) / 10.0;
        }
        split(ui, &mut x);
        // How much of the canvas you see through it.
        icon(ui.painter(), pos2(x + 9.0, bar.center().y), 14.0, Icon::Half, look.dim);
        x += 22.0;
        let color = self.canvas().card(id).filter(|card| card.tint > 0).map_or(look.text, |card| look::TINTS[(card.tint - 1) % look::TINTS.len()]);
        let slide = Rect::from_min_size(pos2(x, bar.top()), vec2(70.0, bar.height()));
        let drag = ui.interact(slide, Id::unique("see-through"), Sense::click_and_drag()).on_hover_text("See-through");
        x += 80.0;
        if let (Some(pos), Some(card)) = (drag.interact_pointer_pos(), self.canvas().card_mut(id)) {
            card.thin = ((1.0 - (pos.x - slide.left()) / slide.width()) * 0.8).clamp(0.0, 0.8);
            if card.thin < 0.03 {
                card.thin = 0.0;
            }
        }
        let full = 1.0 - self.canvas().card(id).map_or(0.0, |card| card.thin) / 0.8;
        let track = Rect::from_center_size(slide.center(), vec2(slide.width(), 5.0));
        let knob = pos2(track.left() + track.width() * full, track.center().y);
        ui.painter().rect_filled(track, 2.5, mix(look.raised, look.text, 0.14));
        ui.painter().rect_filled(Rect::from_min_max(track.min, pos2(knob.x, track.bottom())), 2.5, color);
        ui.painter().circle_filled(knob, 6.5, color);
        split(ui, &mut x);
        // Its colour.
        let spot = Rect::from_center_size(pos2(x + 14.0, bar.center().y), Vec2::splat(27.0));
        let response = ui.interact(spot, Id::unique("card colour"), Sense::click()).on_hover_text("Colour");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Colour"));
        ui.painter().circle(spot.center(), 6.5 + 1.6 * look::warm(ui, &response), color, Stroke::new(1.5, mix(color, look.text, 0.5)));
        egui::Popup::menu(&response).show(|ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let own = look.text;
                for (at, color) in std::iter::once(own).chain(look::TINTS).enumerate() {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                    let hint = if at == 0 { "Its own colour".to_string() } else { format!("Colour {at}") };
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hint));
                    ui.painter().circle_filled(rect.center(), 8.5 + 2.0 * look::warm(ui, &response), color);
                    if response.clicked() {
                        if let Some(card) = self.canvas().card_mut(id) {
                            card.tint = at;
                        }
                        ui.close();
                    }
                }
            });
        });
        let ctx = ui.ctx().clone();
        acts.into_iter().for_each(|act| self.act(id, act, &ctx));
    }

    fn map(&mut self, ui: &Ui, view: Rect, center: Pos2, zoom: f32) {
        let look = now();
        let rect = Rect::from_min_size(view.right_bottom() - vec2(186.0, 172.0), vec2(172.0, 116.0));
        self.tools.push(rect);
        ui.painter().rect_filled(rect, 9.0, look.raised);
        let seen = Rect::from_center_size(center, view.size() / zoom);
        let all = self.canvas().bounds().unwrap_or(seen).union(seen);
        let inner = rect.shrink(8.0);
        let scale = (inner.width() / all.width()).min(inner.height() / all.height());
        let place = |area: Rect| Rect::from_min_size(inner.center() + (area.min - all.center()) * scale, area.size() * scale);
        let canvas = &self.saved.canvases[self.saved.open];
        for card in &canvas.cards {
            let color = if card.needs_you() { look.text } else { mix(look.raised, look.text, if card.busy() { 0.45 } else { 0.22 }) };
            ui.painter().rect_filled(place(card.rect()), 1.5, color);
        }
        ui.painter().rect_stroke(place(seen).intersect(rect), 2.0, Stroke::new(1.0, look.dim), StrokeKind::Inside);
        let hit = ui.interact(rect, Id::unique("map"), Sense::click_and_drag());
        if let Some(pos) = hit.interact_pointer_pos().filter(|_| hit.clicked() || hit.dragged()) {
            let goal = all.center() + (pos - inner.center()) / scale;
            self.canvas().center = (goal.x, goal.y);
        }
    }

    pub fn act(&mut self, id: u64, act: Act, ctx: &egui::Context) {
        match act {
            Act::Grow => self.focus = if self.focus == Some(id) { None } else { Some(id) },
            // Something with words in it is asked about first.
            Act::Close if self.card(id).is_some_and(|card| card.kind != Kind::Agent && (!card.parts.is_empty() || ((card.kind == Kind::Note || card.ai == "list") && !card.text.trim().is_empty()) || matches!(&card.live.term, Some(Ok(term)) if !term.ended()))) => self.deleting = Some(id),
            Act::Close => _ = self.canvas().remove(id),
            Act::ChangeTo(other) => self.change_to(id, other),
            Act::TakeOld(session) => self.take_old(id, &session),
            Act::Plans => self.open_page(crate::pages::Page::Usage, 0),
            Act::MoreAis => self.open_page(crate::pages::Page::Ais, 0),
            Act::CutAll => {
                self.canvas().links.retain(|(a, b)| *a != id && *b != id);
                self.canvas().loose.retain(|(card, ..)| *card != id);
                self.canvas().leave(id, None);
                self.canvas().flows.retain(|flow| flow.from != id && flow.to != id);
            }
            Act::Rename => self.start_rename(id, false),
            Act::Menu(at) => (self.menu, self.add_at) = (Some(crate::menu::Menu { id, at, move_open: false }), None),
            Act::Renamed(name) => self.set_name(id, name),
            Act::Open(place) if place.starts_with("https://") || place.starts_with("http://") => crate::chat::open_web(&place),
            act => self.chat_act(id, act, ctx),
        }
    }
}

impl eframe::App for Velora {
    /// This also runs while the window is hidden, so the AIs can go on with their work.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.read_news(ctx);
        self.poll(ctx);
        let active = ctx.input(|input| input.focused && !input.events.is_empty());
        self.watch_away(chrono::Utc::now().timestamp(), active);
        self.send_due(chrono::Utc::now().timestamp(), ctx);
        if self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).any(|card| card.live.link.is_some() && card.live.since.is_some()) {
            ctx.request_repaint_after_secs(0.25);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let look = now();
        self.others = self.ais.iter().filter(|ai| self.here.contains(&ai.key)).map(|ai| (ai.key.clone(), ai.name.clone(), ai.color)).collect();
        self.chats = self.chat_list();
        self.fill_results();
        self.run_widgets(ui.ctx());
        #[cfg(test)]
        if self.only_settings {
            return self.settings_inside(ui, true);
        }
        if let Some(part) = self.splash {
            if !cfg!(test) {
                // (A slow picture at the start doesn't swallow half of it.)
                let part = part + ui.input(|input| input.unstable_dt).min(0.04) / crate::start::SPLASH;
                self.splash = (part < 1.0).then_some(part);
                ui.ctx().request_repaint();
            }
            if part < crate::start::FADES {
                crate::start::splash(ui, part);
                return crate::shell::edges(ui);
            }
            // At its end it lies over Velora and gets clear.
            egui::Area::new(Id::unique("splash")).order(egui::Order::Tooltip).fixed_pos(Pos2::ZERO).interactable(false).fade_in(false).show(ui.ctx(), |ui| crate::start::splash(ui, part));
        }
        if self.saved.you.is_empty() || self.accounts.out {
            self.welcome(ui);
            self.settings_window(&ui.ctx().clone());
            return crate::shell::edges(ui);
        }
        if self.lock.locked {
            self.lock_page(ui);
            return crate::shell::edges(ui);
        }
        if !self.saved.wall_done {
            self.wall_page(ui);
            return crate::shell::edges(ui);
        }
        if self.tour.is_none() {
            self.keys(ui.ctx());
        }
        // Pictures you drop on the window go to the chat you are in.
        let dropped: Vec<PathBuf> = ui.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).filter(|file| file.extension().is_none_or(|end| end != "velora")).collect());
        if !dropped.is_empty() {
            if let Some(card) = self.in_chat().and_then(|id| self.card(id)) {
                card.live.images.extend(dropped);
            }
        }
        if self.saved.sidebar {
            egui::Panel::left("sidebar").resizable(true).show_separator_line(false).default_size(248.0).size_range(200.0..=380.0).frame(egui::Frame::new().fill(look.side).inner_margin(egui::Margin { left: 6, right: 6, top: 8, bottom: 8 })).show(ui, |ui| {
                self.sidebar(ui);
                let edge = ui.max_rect().expand(6.0);
                ui.painter().with_clip_rect(edge.expand(4.0)).vline(edge.right() - 0.5, edge.expand(4.0).y_range(), Stroke::new(1.0, look.line));
            });
        }
        egui::Panel::top("top").exact_size(42.0).show_separator_line(false).frame(egui::Frame::NONE).show(ui, |ui| self.top_bar(ui));
        if self.side {
            egui::Panel::right("side").resizable(true).show_separator_line(false).default_size(320.0).size_range(260.0..=620.0).frame(egui::Frame::new().fill(look.side).inner_margin(egui::Margin::symmetric(16, 10))).show(ui, |ui| self.side_page(ui));
        }
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let view = ui.max_rect();
            if self.home {
                return self.home_page(ui, view);
            }
            if self.canvas().solo || self.focus.is_some() { self.big(ui, view) } else { self.draw_canvas(ui, view) }
        });
        self.chat_menu(&ui.ctx().clone());
        self.search_window(&ui.ctx().clone(), ui.ctx().content_rect());
        self.ask_delete(&ui.ctx().clone());
        self.update_note(&ui.ctx().clone());
        self.notice_note(&ui.ctx().clone());
        self.offer_note(&ui.ctx().clone());
        self.change_window(&ui.ctx().clone());
        self.away_card(&ui.ctx().clone(), ui.ctx().content_rect());
        self.guard_pill(&ui.ctx().clone());
        self.share_window(&ui.ctx().clone(), ui.ctx().content_rect());
        self.store_panel(&ui.ctx().clone(), ui.ctx().content_rect());
        self.settings_window(&ui.ctx().clone());
        self.tour_window(&ui.ctx().clone());
        crate::shell::edges(ui);
        if let Some(id) = self.wants_typing.take() {
            ui.ctx().memory_mut(|memory| memory.request_focus(Id::unique(("input", id))));
        }
        // Things that breathe need new pictures, but not sixty a second.
        if self.saved.canvases[self.saved.open].cards.iter().any(Card::busy) {
            ui.ctx().request_repaint_after_secs(1.0 / 30.0);
        }
    }

    fn on_exit(&mut self) {
        // What you tried in the settings and never saved doesn't stay.
        let ctx = self.ctx.clone();
        self.take_back(&ctx);
        self.save();
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

impl Velora {
    fn keys(&mut self, ctx: &egui::Context) {
        // While you type in a terminal, the keys belong to it.
        let focused = ctx.memory(|memory| memory.focused());
        let terminal = |card: &Card| matches!(&card.live.term, Some(Ok(term)) if !term.ended()) && focused == Some(Id::unique(("input", card.id)));
        if focused.is_some() && self.saved.canvases[self.saved.open].cards.iter().any(terminal) {
            return;
        }
        self.copy_and_paste(ctx);
        // Back and forward, like in a browser; and undo for moves, when you aren't typing.
        for (key, back) in [(egui::Key::ArrowLeft, true), (egui::Key::ArrowRight, false)] {
            if ctx.input_mut(|input| input.consume_key(egui::Modifiers::ALT, key)) {
                self.go(back);
            }
        }
        if !self.home && !self.canvas().solo && self.focus.is_none() && ctx.memory(|memory| memory.focused().is_none()) {
            let hit = |shift: bool, key| ctx.input_mut(|input| input.consume_key(if shift { egui::Modifiers::COMMAND | egui::Modifiers::SHIFT } else { egui::Modifiers::COMMAND }, key));
            if hit(true, egui::Key::Z) || hit(false, egui::Key::Y) {
                self.undo_move(false);
            } else if hit(false, egui::Key::Z) {
                self.undo_move(true);
            }
        }
        let pressed = |key| ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, key));
        if pressed(egui::Key::B) {
            self.saved.sidebar = !self.saved.sidebar;
        }
        if pressed(egui::Key::Comma) {
            self.open_page(crate::pages::Page::General, 0);
        }
        if pressed(egui::Key::T) {
            self.home = true;
        }
        if self.rename.is_none() && self.finder.is_none() && self.menu.is_none() && self.boxes.menu.is_none() && self.boxes.from.is_none() && !self.boxes.next && self.save_team.is_none() && !self.usage_open && self.deleting.is_none() && self.changing.is_none() && self.pen.is_none() && self.away.open.is_none() && !self.saved.best.as_ref().is_some_and(|best| best.open) && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            if self.home { self.home = false } else { self.escape() }
        }
        if pressed(egui::Key::W) {
            let id = self.canvas().id;
            self.close_tab(id);
        }
        if pressed(egui::Key::N) {
            let ai = self.usual();
            self.home = false;
            self.new_chat(&ai, None, ctx);
        }
        if pressed(egui::Key::F) {
            self.open_search(String::new());
        }
        if pressed(egui::Key::K) {
            self.saved.sidebar = true;
            ctx.memory_mut(|memory| memory.request_focus(Id::unique("search")));
        }
        if pressed(egui::Key::Num0) {
            self.fit(ctx.content_rect());
        }
    }
}

/// Where the bar of a picked card goes: above it, below it when there is no room, and else at the top of the window.
fn bar_top(card: Rect, view: Rect) -> f32 {
    let (above, below) = (card.top() - 44.0, card.bottom() + 9.0);
    if above >= view.top() + 8.0 {
        above
    } else if below + 43.0 <= view.bottom() {
        below
    } else {
        view.top() + 8.0
    }
}

#[test]
fn undo_brings_a_move_back() {
    let mut canvas = Canvas { cards: vec![Card { id: 1, x: 5.0, ..Default::default() }, Card { id: 2, ..Default::default() }], links: vec![(1, 2)], ..Default::default() };
    let before = Places::of(&canvas);
    canvas.cards[0].x = 90.0;
    canvas.cards[0].size = 1.3;
    canvas.links.clear();
    canvas.cards.swap(0, 1);
    before.bring_back(&mut canvas);
    assert_eq!(Places::of(&canvas), before);
    // A card that is gone stays gone, and so does its line.
    canvas.cards.retain(|card| card.id != 2);
    before.bring_back(&mut canvas);
    assert!(canvas.cards.len() == 1 && canvas.links.is_empty());
}

#[test]
fn many_lines_at_one_side() {
    let card = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(400.0, 400.0));
    let (one, two, three) = (card(0.0, 0.0), card(900.0, 200.0), card(900.0, -200.0));
    let all = spread(&[(1, 2, one, two), (1, 3, one, three)]);
    // Both start at the right side of the first card; the one that goes up is above the other.
    assert!(all[0].0.0.x == 400.0 && all[1].0.0.x == 400.0 && all[0].0.0.y - all[1].0.0.y > 20.0);
    assert_eq!(spread(&[(1, 2, one, two)])[0].0.0.y, 200.0);
}

#[test]
fn the_bar_never_covers_a_name_when_there_is_room() {
    let view = Rect::from_min_max(pos2(0.0, 40.0), pos2(1000.0, 1000.0));
    let card = |top: f32, bottom: f32| Rect::from_min_max(pos2(100.0, top), pos2(500.0, bottom));
    assert_eq!(bar_top(card(200.0, 700.0), view), 156.0);
    assert_eq!(bar_top(card(60.0, 600.0), view), 609.0);
    assert_eq!(bar_top(card(0.0, 990.0), view), 48.0);
}

/// The canvas itself: one calm colour, and small points to see how far you went.
fn points(ui: &Ui, view: Rect, center: Pos2, zoom: f32) {
    let look = now();
    let painter = ui.painter_at(view);
    // Round points, 26 apart. Far away every second one is left out, so it never gets crowded.
    let mut gap = 26.0 * zoom;
    while gap < 18.0 {
        gap *= 2.0;
    }
    let start = view.center() - center.to_vec2() * zoom;
    let first = pos2(view.left() + (start.x - view.left()).rem_euclid(gap), view.top() + (start.y - view.top()).rem_euclid(gap));
    let color = mix(look.back, look.text, 0.13);
    let size = zoom.clamp(0.75, 1.5);
    let mut y = first.y;
    while y < view.bottom() {
        let mut x = first.x;
        while x < view.right() {
            painter.circle_filled(pos2(x, y), size, color);
            x += gap;
        }
        y += gap;
    }
}

/// Where a line between two cards starts and ends: on the sides that look at each other.
fn nearest(a: Rect, b: Rect) -> ((Pos2, Vec2), (Pos2, Vec2)) {
    let away = b.center() - a.center();
    if away.x.abs() * (a.height() + b.height()) > away.y.abs() * (a.width() + b.width()) {
        let x = away.x.signum();
        ((pos2(if x > 0.0 { a.right() } else { a.left() }, a.center().y), vec2(x, 0.0)), (pos2(if x > 0.0 { b.left() } else { b.right() }, b.center().y), vec2(-x, 0.0)))
    } else {
        let y = away.y.signum();
        ((pos2(a.center().x, if y > 0.0 { a.bottom() } else { a.top() }), vec2(0.0, y)), (pos2(b.center().x, if y > 0.0 { b.top() } else { b.bottom() }), vec2(0.0, -y)))
    }
}

/// Where all lines start and end. Several at the same side of a card lie next to each other, in the order of where they go.
fn spread(lines: &[(u64, u64, Rect, Rect)]) -> Vec<(crate::route::End, crate::route::End)> {
    let mut all: Vec<_> = lines.iter().map(|(_, _, a, b)| nearest(*a, *b)).collect();
    // Each end: its card, its side, where the line goes, which line, and which end of it.
    let mut ends = Vec::new();
    for (at, (from, to, a, b)) in lines.iter().enumerate() {
        let (start, end) = all[at];
        for (card, own, far, way, first) in [(from, a, b, start.1, true), (to, b, a, end.1, false)] {
            let upright = way.x != 0.0;
            let goes = if upright { far.center().y } else { far.center().x };
            ends.push(((*card, way.x as i32, way.y as i32), goes, at, first, if upright { own.height() } else { own.width() }));
        }
    }
    ends.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for side in ends.chunk_by(|a, b| a.0 == b.0) {
        let gap = (side[0].4 * 0.7 / side.len() as f32).min(38.0);
        for (i, (_, _, at, first, _)) in side.iter().enumerate() {
            let by = (i as f32 - (side.len() - 1) as f32 / 2.0) * gap;
            let end = if *first { &mut all[*at].0 } else { &mut all[*at].1 };
            end.0 += if end.1.x != 0.0 { vec2(0.0, by) } else { vec2(by, 0.0) };
        }
    }
    all
}

/// The wire you bend with the mouse: which one, and at which of its pieces.
#[derive(Clone, Copy, PartialEq)]
struct Held((u64, u64, u8), usize);

fn held(ui: &Ui) -> Option<Held> {
    ui.data(|data| data.get_temp::<Option<Held>>(Id::unique("held wire"))).flatten()
}

/// Which end of a wire comes off when you pull at `spot`. None: it is the middle, and that only bends.
fn end_at(points: &[Pos2], spot: Pos2, k: f32) -> Option<bool> {
    let at = points.iter().enumerate().min_by(|a, b| a.1.distance(spot).total_cmp(&b.1.distance(spot))).map_or(0, |(at, _)| at);
    let long = |points: &[Pos2]| points.windows(2).map(|pair| pair[0].distance(pair[1])).sum::<f32>();
    let (before, after) = (long(&points[..=at]), long(&points[at..]));
    (before.min(after) < (70.0 * k).min((before + after) * 0.3)).then_some(before < after)
}

/// Takes a wire in its middle.
fn hold(ui: &Ui, which: (u64, u64, u8), points: &[Pos2], spot: Pos2) {
    let at = points.iter().enumerate().min_by(|a, b| a.1.distance(spot).total_cmp(&b.1.distance(spot))).map_or(0, |(at, _)| at);
    let piece = (at as f32 / (points.len() - 1) as f32 * (PIECES - 1) as f32).round() as usize;
    ui.data_mut(|data| data.insert_temp(Id::unique("held wire"), Some(Held(which, piece.clamp(1, PIECES - 2)))));
}

/// Makes wires behave like ropes: they lag behind when something moves, swing, and come to rest.
struct Rope<'a> {
    ui: &'a Ui,
    origin: Pos2, // where the canvas has its zero, and how much bigger it is drawn: zooming must not swing them
    scale: f32,
}

impl Rope<'_> {
    /// Bends the points of a wire. `heavy`: how far it hangs down, as a part of its length.
    fn swing(&self, which: (u64, u64, u8), points: &mut [Pos2], heavy: f32) {
        let id = Id::unique(("rope", which));
        let (time, step) = self.ui.input(|input| (input.time, input.stable_dt.min(0.05)));
        let all = (points.len() - 1) as f32;
        let down = vec2(0.0, (points[0].distance(points[points.len() - 1]) * heavy).min(90.0 * self.scale));
        for (at, point) in points.iter_mut().enumerate() {
            *point += down * (at as f32 / all * std::f32::consts::PI).sin();
        }
        // Where its pieces want to be, on the canvas.
        let rest: [Vec2; PIECES] = std::array::from_fn(|i| (points[(i as f32 / (PIECES - 1) as f32 * all).round() as usize] - self.origin) / self.scale);
        let (mut cord, seen) = self.ui.data(|data| data.get_temp::<(Cord, f64)>(id)).unwrap_or((Cord { at: rest, speed: [Vec2::ZERO; PIECES] }, time));
        // (After a jump, or when it was out of sight for a while, it just hangs there.)
        let middle = PIECES / 2;
        if time - seen >= 0.5 && (rest[middle] - cord.at[middle]).length() > 200.0 {
            cord = Cord { at: rest, speed: [Vec2::ZERO; PIECES] };
        } else if time != seen {
            // The mouse holds one piece. The further you pull, the harder it gets, like with a real rope.
            let hand = held(self.ui).filter(|held| held.0 == which).and_then(|Held(_, i)| {
                let layer = self.ui.ctx().layer_transform_to_global(self.ui.layer_id()).unwrap_or_default().inverse();
                let away = (layer * self.ui.input(|input| input.pointer.latest_pos())? - self.origin) / self.scale - rest[i];
                Some((i, rest[i] + away.normalized() * (165.0 * (1.0 - (-away.length() / 165.0).exp()))))
            });
            cord.go_on(&rest, step, hand);
        }
        let off: [Vec2; PIECES] = std::array::from_fn(|i| cord.at[i] - rest[i]);
        self.ui.data_mut(|data| data.insert_temp(id, (cord, time)));
        if off.iter().all(|off| *off == Vec2::ZERO) {
            return;
        }
        self.ui.ctx().request_repaint();
        for (at, point) in points.iter_mut().enumerate() {
            // A soft line through the pieces.
            let part = at as f32 / all * (PIECES - 1) as f32;
            let i = (part as usize).min(PIECES - 2);
            let t = part - i as f32;
            let [a, b, c, d] = [i.saturating_sub(1), i, i + 1, (i + 2).min(PIECES - 1)].map(|i| off[i]);
            *point += (b + ((c - a) + ((a * 2.0 - b * 5.0 + c * 4.0 - d) + ((b - c) * 3.0 + d - a) * t) * t) * (t * 0.5)) * self.scale;
        }
    }
}

/// How fast the middle of a wire moves right now.
#[cfg(test)]
pub fn swings(ctx: &egui::Context, which: (u64, u64, u8)) -> Vec2 {
    ctx.data(|data| data.get_temp::<(Cord, f64)>(Id::unique(("rope", which)))).map_or(Vec2::ZERO, |(cord, _)| cord.speed[PIECES / 2])
}

const PIECES: usize = 24;

/// A wire is a row of small pieces. Each one is pulled to its place and by its two neighbours, so a tug at one end
/// runs along the wire, and it swings before it rests.
#[derive(Clone, Copy)]
struct Cord {
    at: [Vec2; PIECES],
    speed: [Vec2; PIECES],
}

impl Cord {
    fn go_on(&mut self, rest: &[Vec2; PIECES], step: f32, hand: Option<(usize, Vec2)>) {
        let steps = (step * 240.0).ceil().max(1.0);
        let part = step / steps;
        for i in 0..PIECES {
            // It never gets further away than this.
            let off = self.at[i] - rest[i];
            self.at[i] = rest[i] + if off.length() > 170.0 { off.normalized() * 170.0 } else { off };
        }
        (self.at[0], self.at[PIECES - 1]) = (rest[0], rest[PIECES - 1]);
        for _ in 0..steps as usize {
            let off: [Vec2; PIECES] = std::array::from_fn(|i| self.at[i] - rest[i]);
            for i in 1..PIECES - 1 {
                // (In your hand it bends as a whole, so it gets no sharp corner.)
                let pull = off[i] * if hand.is_some() { -5.0 } else { -75.0 } + (off[i - 1] + off[i + 1] - off[i] * 2.0) * 1500.0 - self.speed[i] * 5.2;
                self.speed[i] += pull * part;
                self.at[i] += self.speed[i] * part;
            }
            if let Some((i, spot)) = hand {
                (self.at[i], self.speed[i]) = (spot, Vec2::ZERO);
            }
        }
        if (0..PIECES).all(|i| (self.at[i] - rest[i]).length() < 0.2 && self.speed[i].length() < 3.0) {
            *self = Cord { at: *rest, speed: [Vec2::ZERO; PIECES] };
        }
    }
}

#[test]
fn only_new_wires_spark() {
    let mut canvas = Canvas { id: 7, links: vec![(1, 2)], ..Default::default() };
    let mut sparks = Sparks::default();
    sparks.look(&canvas, 1.0);
    assert!(sparks.new.is_empty(), "nothing is new when you open a canvas");
    canvas.links.push((2, 3));
    sparks.look(&canvas, 2.0);
    assert_eq!((sparks.age((1, 2, 0), 2.1), sparks.age((2, 3, 0), 2.0)), (None, Some(0.0)));
    let points: Vec<Pos2> = (0..97).map(|x| pos2(x as f32, 0.0)).collect();
    assert!(grown(&points, Some(0.0)).len() == 6 && grown(&points, Some(0.2)).len() < 97);
    assert!(grown(&points, Some(0.5)).len() == 97 && grown(&points, None).len() == 97);
    sparks.look(&canvas, 4.5);
    assert!(sparks.new.is_empty(), "and it ends");
}

#[test]
fn a_wire_swings_and_rests() {
    let line = |end: f32| -> [Vec2; PIECES] { std::array::from_fn(|i| vec2(i as f32 * 20.0, end * i as f32 / (PIECES - 1) as f32)) };
    let mut cord = Cord { at: line(0.0), speed: [Vec2::ZERO; PIECES] };
    // Its right end jumps down: that end is there at once, the middle comes later, swings past its place, and rests.
    let rest = line(160.0);
    cord.go_on(&rest, 1.0 / 60.0, None);
    assert_eq!(cord.at[PIECES - 1], rest[PIECES - 1]);
    assert!(cord.at[12].y < rest[12].y - 60.0, "the middle lags behind");
    let mut past = false;
    for _ in 0..300 {
        cord.go_on(&rest, 1.0 / 60.0, None);
        past |= cord.at[12].y > rest[12].y + 8.0;
        assert!(cord.at.iter().zip(&rest).all(|(at, rest)| (*at - *rest).length() < 171.0));
    }
    assert!(past, "it swings through");
    assert_eq!(cord.at, rest, "and rests");
    // Slow pictures don't make it go wild.
    let mut cord = Cord { at: line(0.0), speed: [Vec2::ZERO; PIECES] };
    (0..200).for_each(|_| cord.go_on(&rest, 0.05, None));
    assert_eq!(cord.at, rest);
}

/// The way of one of the two strands: one turn for every 110 points. At the cards they come together.
fn strand(points: &[Pos2], back: bool, both: bool, time: f32, k: f32) -> Vec<Pos2> {
    let last = points.len() - 1;
    let long = points.windows(2).map(|pair| pair[0].distance(pair[1])).sum::<f32>() / k;
    let turns = (long / 110.0).round().clamp(1.0, 12.0);
    let side = if !both { 0.0 } else if back { -1.0 } else { 1.0 };
    let place = |at: usize| {
        let part = at as f32 / last as f32;
        let wave = (part * turns * std::f32::consts::TAU + time * 0.9).sin();
        points[at] + across(points, at) * (side * 5.5 * k * wave * (part * std::f32::consts::PI).sin().max(0.0).sqrt())
    };
    (0..=last).map(place).collect()
}

/// The line between two cards that belong together. Two that talk are joined by two strands that wind around each
/// other, one in the colour of each. While they work, light runs along them: on one strand there, on the other back.
fn ribbon(painter: &egui::Painter, points: &[Pos2], (from, to): (Color32, Color32), time: Option<(f32, f32)>, both: bool, wide: f32, k: f32) {
    let last = points.len() - 1;
    let long = points.windows(2).map(|pair| pair[0].distance(pair[1])).sum::<f32>() / k;
    let along = |at: usize| at as f32 / last as f32;
    for (color, back) in [(from, false), (to, true)].into_iter().filter(|(_, back)| both || !back) {
        let strand = strand(points, back, both, time.map_or(0.0, |(time, _)| time), k);
        // How bright each place is: a head with a long tail behind it.
        let light = |at: usize| {
            let Some((_, went)) = time else { return 0.0 };
            let way = if back { 1.0 - along(at) } else { along(at) } * long;
            let (gap, tail) = (gap(long), (long * 0.5).clamp(60.0, 260.0));
            let behind = ((went + if back { 0.4 } else { 0.0 }) * gap - way).rem_euclid(gap);
            (1.0 - behind / tail).max(0.0).powf(1.6)
        };
        let calm = if time.is_some() { 0.62 } else { 0.42 };
        strip(painter, &strand, |at| (0.0, (4.0 + 5.0 * light(at)) * wide.max(1.0) * k, color.gamma_multiply(0.10 + 0.32 * light(at))));
        strip(painter, &strand, |at| ((0.55 + 0.75 * light(at)) * wide * k, 0.8, mix(mix(now().back, color, calm), mix(color, Color32::WHITE, 0.6), light(at))));
    }
    // A small plug at both ends.
    for (at, color) in [(points[0], from), (points[last], to)] {
        painter.circle(at, 4.4 * k, now().back, Stroke::new(1.5 * k, mix(now().back, color, 0.8)));
        painter.circle_filled(at, 1.9 * k, color);
    }
}

/// How far the light on a wire has gone, in turns. The longer the wire, the faster it runs.
pub fn went(ui: &Ui, wire: (u64, u64, u8), points: &[Pos2], k: f32) -> f32 {
    let long = points.windows(2).map(|pair| pair[0].distance(pair[1])).sum::<f32>() / k;
    let step = if ui.ctx().current_pass_index() == 0 { ui.input(|input| input.stable_dt.min(0.05)) } else { 0.0 };
    let id = Id::unique(("wire light", wire));
    // (Added up step by step, so nothing jumps when you move a card and the wire gets longer.)
    let all = (ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0) + step * speed(long) / gap(long)).fract();
    ui.data_mut(|data| data.insert_temp(id, all));
    all
}

/// Points in a second for a wire this long: 120 for a short one, and more than 1000 for one across the canvas.
pub fn speed(long: f32) -> f32 {
    120.0 * (long / 200.0).clamp(1.0, 12.0).powf(1.2)
}

/// From one light on a wire to the next.
fn gap(long: f32) -> f32 {
    long.max(260.0) + 90.0
}

#[test]
fn the_light_on_a_long_wire_is_faster() {
    let speeds = [100.0, 300.0, 800.0, 2000.0].map(speed);
    assert!(speeds.windows(2).all(|pair| pair[1] > pair[0] * 1.3), "{speeds:?}");
    // It also gets to the other side sooner than one that only keeps up.
    assert!(gap(2000.0) / speed(2000.0) < gap(500.0) / speed(500.0));
}

/// Makes a card bigger or smaller by pulling at a side (`way` says which). The other side stays where it is.
fn pull(card: &mut Card, way: Vec2, by: Vec2) {
    let old = card.w;
    card.w = (card.w + by.x * way.x).clamp(240.0, 1400.0);
    card.h = (card.h + by.y * way.y).clamp(160.0, 1600.0);
    if way.x < 0.0 {
        card.x += old - card.w;
    }
}

#[test]
fn a_card_can_be_pulled_at_both_sides() {
    let mut card = Card { x: 100.0, w: 400.0, h: 300.0, ..Default::default() };
    pull(&mut card, vec2(-1.0, 0.0), vec2(-50.0, 9.0));
    assert_eq!((card.x, card.w, card.h), (50.0, 450.0, 300.0));
    pull(&mut card, vec2(-1.0, 1.0), vec2(900.0, 10.0));
    assert_eq!((card.x + card.w, card.w, card.h), (500.0, 240.0, 310.0));
    pull(&mut card, vec2(1.0, 0.0), vec2(60.0, 0.0));
    assert_eq!((card.x, card.w), (260.0, 300.0));
}

/// To the side of a curve at one of its points.
fn across(points: &[Pos2], at: usize) -> Vec2 {
    (points[(at + 1).min(points.len() - 1)] - points[at.saturating_sub(1)]).normalized().rot90()
}

/// A soft line whose width and colour change along the way: half its solid width, how far it fades out, and its colour.
fn strip(painter: &egui::Painter, points: &[Pos2], look: impl Fn(usize) -> (f32, f32, Color32)) {
    let mut mesh = egui::Mesh::default();
    for (at, point) in points.iter().enumerate() {
        let (solid, soft, color) = look(at);
        let side = across(points, at);
        for (far, color) in [(-solid - soft, Color32::TRANSPARENT), (-solid, color), (solid, color), (solid + soft, Color32::TRANSPARENT)] {
            mesh.colored_vertex(*point + side * far, color);
        }
        if at > 0 {
            let new = at as u32 * 4;
            for one in 0..3 {
                mesh.add_triangle(new - 4 + one, new - 3 + one, new + one);
                mesh.add_triangle(new - 3 + one, new + one, new + 1 + one);
            }
        }
    }
    painter.add(mesh);
}

/// A card you see from far away: only who it is and what it does, big enough to read.
fn far_away(ui: &Ui, rect: Rect, card: &Card, color: Color32, stretch: f32) {
    let look = now();
    let size = (13.5 / stretch).min(rect.width() / 7.0);
    let (word, state) = card::state(card, color);
    let left = rect.left() + size * 0.9;
    // Its logo or its icon, without colours.
    let sign = pos2(left + size * 0.35, rect.top() + size * 1.5);
    match card.kind {
        Kind::Chat | Kind::Agent => look::ai_mark(ui.painter(), sign, size * 1.05, &card.ai),
        Kind::Command => icon(ui.painter(), sign, size, Icon::Command, look.dim),
        Kind::Note => icon(ui.painter(), sign, size, Icon::Note, look.dim),
        Kind::Widget => icon(ui.painter(), sign, size, crate::widget::sign(&card.ai), look.dim),
        Kind::Point => icon(ui.painter(), sign, size, Icon::Forward, look.dim),
    }
    let state = if word == "Working" { look.text } else { state };
    let word = if word == "Ready" && !matches!(card.kind, Kind::Chat | Kind::Agent) { "" } else { word };
    let name = ui.painter().layout_job(card::cut_job(&card.name, bold(size), look.text, rect.width() - size * 2.8));
    ui.painter().galley(pos2(left + size * 1.25, rect.top() + size * 1.5 - name.size().y / 2.0), name, look.text);
    ui.painter().text(pos2(left, rect.top() + size * 3.0), Align2::LEFT_CENTER, word, text(size * 0.86), state);
    // What it said last, as grey lines.
    let mut y = rect.top() + size * 4.4;
    let mut i = 0;
    while y < rect.bottom() - size && i < 24 && !card.parts.is_empty() {
        let wide = [0.9, 0.75, 0.86, 0.5, 0.8, 0.92, 0.35][i % 7];
        ui.painter().rect_filled(Rect::from_min_size(pos2(left, y), vec2((rect.width() - size * 1.8) * wide, size * 0.26)), size * 0.13, look.raised);
        (y, i) = (y + size * 0.85, i + 1);
    }
}

#[cfg(test)]
impl Velora {
    fn seen(&self) -> (f32, Rect) {
        self.ctx.data(|data| data.get_temp(Id::unique("seen bar"))).unwrap_or((0.0, Rect::ZERO))
    }

    pub fn seen_offset(&self) -> f32 {
        self.seen().0
    }

    /// The zoom the letters are made for.
    pub fn letters(&self) -> f32 {
        self.drawn_zoom
    }

    /// How far it is to the newest words.
    pub fn seen_left(&self) -> f32 {
        self.ctx.data(|data| data.get_temp(egui::Id::unique("seen left"))).unwrap_or(f32::NAN)
    }

    /// Right edge, top and bottom of the words of the chat that was drawn last.
    pub fn seen_bar(&self) -> (f32, f32, f32) {
        let rect = self.seen().1;
        (rect.right(), rect.top(), rect.bottom())
    }
}
