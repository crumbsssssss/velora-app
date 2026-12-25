//! What Velora remembers: your canvases, the cards on them and what was said. All of it is one file on this
//! computer, ~/.velora-canvas/canvases.json.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui::{Pos2, Rect, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::ai::{Approval, Brain, Link, Model, Question, Step, Task};
use crate::undo::Undo;

/// One thing in a chat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Part {
    You {
        text: String,
        images: Vec<PathBuf>,
        #[serde(default)]
        at: i64, // when you wrote it, in seconds since 1970 (0: not known)
    },
    Said(String),
    Thought(String),
    Tool { id: String, title: String, detail: String, output: String, step: Step },
    Letter { from: String, to: String, text: String },
    Image { path: PathBuf, caption: String },
    Note(String),
    Error(String),
    Output(String), // of a command you ran
    /// An answer is ready: how long it took, when (in seconds since 1970), and how many files it changed.
    Done {
        seconds: u64,
        at: i64,
        #[serde(default)]
        files: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Chat,
    Agent,
    Command, // a small terminal
    Note,
    Point,  // a checkpoint: what has to be done between two chats
    Widget, // a clock, a list ...; which one stands in `ai`
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    pub id: u64,
    pub kind: Kind,
    pub name: String,
    pub ai: String, // which AI: Ai::key
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub parts: Vec<Part>,
    pub model: String,
    pub effort: String,
    pub ultra: bool, // Ultracode, only for Claude
    pub rights: crate::rights::Rights, // what it may do without asking
    pub folder: PathBuf,
    pub more_folders: Vec<PathBuf>, // others it asked for and you allowed
    pub session: Option<String>,    // the AI's own name for this chat, to carry on with it
    pub made: Vec<PathBuf>, // the files its answers changed, oldest first
    pub reads_first: bool,          // this AI is new here: it gets the old talk with your next message
    pub copy: bool,                 // that chat belongs to Claude Code: go on with a copy of it
    pub tasks: Vec<Task>,
    pub tokens: u64,
    // For an agent:
    pub parent: u64,
    pub agent: String, // the AI's own name for it
    pub task: String,
    pub step: Step,
    pub tint: usize,  // 0: the colour of its AI, else one of look::TINTS
    pub thin: f32,    // how much of the canvas you see through it: 0 to 0.8
    pub size: f32,    // how big its letters are; 0 is the usual size
    pub later: Vec<crate::later::Later>, // messages that go out later
    pub text: String, // a note's text, or what you typed and didn't send
    #[serde(skip)]
    pub live: Live,
}

/// The part of a card that isn't saved: what is going on right now.
#[derive(Default)]
pub struct Live {
    pub cards: Vec<String>, // the live cards it made
    pub seek: Option<crate::search::Seek>, // the message you looked for
    pub waits: bool,       // the crash guard holds its next answer back
    pub page: Option<String>, // the last answer made this page: it can run in a preview
    pub runs: bool, // for a preview
    pub view: Option<crate::preview::View>,
    pub wired: usize, // how many chats are wired to this widget
    pub seen: String, // what it showed last, for the AI
    pub wheel: bool, // the mouse wheel belongs to this card now
    pub media_at: usize, // which photo or video you see
    pub got: (Vec<(u64, usize, usize, usize, bool, bool, String)>, Vec<crate::media::Got>), // for a results card: how its chats were, and what they have to show
    pub media_pick: std::sync::Arc<std::sync::Mutex<Vec<PathBuf>>>,
    pub photos: crate::card::Pictures,
    pub page_pick: std::sync::Arc<std::sync::Mutex<Option<PathBuf>>>, // the file you picked for a preview
    pub next_ai: Option<String>, // it changes to this one after the answer
    pub works_for: String, // the name of that chat, also after the report
    pub helps: Option<u64>, // the chat that started this one as its helper
    pub point_on: bool, // for a checkpoint: does it run, what it says below, and was it just made
    pub point_words: String,
    pub point_round: String,
    pub point_new: bool,
    pub point_fresh: bool, // results you haven't seen
    pub point_show: bool,
    pub link: Option<Link>,
    pub brain: Option<Box<dyn Brain>>,
    pub since: Option<Instant>, // when this answer started; None: not busy
    pub queue: VecDeque<(String, Vec<PathBuf>)>,
    pub approvals: VecDeque<Approval>,
    pub questions: VecDeque<Question>,
    pub yes_to_all: bool, // for this answer only
    pub images: Vec<PathBuf>, // to send with your next message
    pub undo: Undo,
    pub models: Vec<Model>,
    pub commands: Vec<(String, String)>,
    pub esc: Option<Instant>,
    pub stopping: Option<Instant>,
    pub started: String, // what the program that is open was told about its neighbours
    pub open: HashSet<usize>, // the folded parts you opened
    pub doing: String,
    pub new_message: bool,
    pub born: Option<Instant>,
    pub term: Option<Result<crate::term::Term, String>>, // the terminal in this card, or why it didn't start
    pub heights: std::collections::HashMap<usize, (u64, f32)>,
}

impl Card {
    /// What you wrote last.
    pub fn last_words(&self) -> Option<String> {
        self.parts.iter().rev().find_map(|part| if let Part::You { text, .. } = part { Some(text.clone()).filter(|text| !text.is_empty()) } else { None })
    }

    /// The talk itself as text, to save it as a file.
    pub fn as_text(&self) -> String {
        let mut all = format!("# {}\n", self.name);
        for part in &self.parts {
            match part {
                Part::You { text, .. } => all += &format!("\n**You:** {}\n", text.trim()),
                Part::Said(text) => all += &format!("\n**{}:** {}\n", self.name, text.trim()),
                Part::Letter { from, to, text } => all += &format!("\n**{from} to {to}:** {}\n", text.trim()),
                _ => {}
            }
        }
        all
    }

    pub fn rect(&self) -> Rect {
        Rect::from_min_size(pos2(self.x, self.y), vec2(self.w, self.h))
    }

    /// The effort you picked. Without a pick it is medium, when the model has that.
    pub fn effort(&self) -> String {
        let model = self.live.models.iter().find(|model| model.id == self.model).or(self.live.models.first());
        let medium = model.is_some_and(|model| model.efforts.iter().any(|effort| effort == "medium"));
        if self.effort.is_empty() && medium { "medium".into() } else { self.effort.clone() }
    }

    pub fn busy(&self) -> bool {
        self.live.since.is_some() || (self.kind == Kind::Agent && self.step == Step::Doing)
    }

    pub fn letters(&self) -> f32 {
        if self.size == 0.0 { 1.0 } else { self.size.clamp(0.5, 2.0) }
    }

    /// Does it wait for a yes, a no or an answer of yours?
    pub fn needs_you(&self) -> bool {
        !self.live.approvals.is_empty() || !self.live.questions.is_empty()
    }

    /// Adds text to the last message, or starts a new one.
    pub fn say(&mut self, text: &str) {
        let new = std::mem::take(&mut self.live.new_message);
        match self.parts.last_mut() {
            Some(Part::Said(said)) if !new => said.push_str(text),
            _ if text.is_empty() => {}
            _ => self.parts.push(Part::Said(text.to_string())),
        }
    }

    pub fn think(&mut self, text: &str) {
        match self.parts.last_mut() {
            Some(Part::Thought(thought)) => thought.push_str(text),
            _ if text.is_empty() => {}
            _ => self.parts.push(Part::Thought(text.to_string())),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Canvas {
    pub id: u64,
    pub name: String,
    pub cards: Vec<Card>, // the last one is on top
    pub links: Vec<(u64, u64)>,
    pub flows: Vec<crate::flow::Flow>, // arrows: an answer goes on to the next chat
    pub joints: Vec<(f32, f32, Vec<u64>)>, // one wire for many chats: where it splits, and the cards it goes to
    pub looks: Vec<crate::wires::WireLook>, // names and colours you gave to wires
    pub marks: Vec<crate::draw::Mark>, // what you drew
    pub boxes: Vec<crate::boxes::Group>, // frames around some cards
    pub loose: Vec<(u64, f32, f32)>, // wires with one end pulled off: the card at the other end, and where the free end lies
    pub center: (f32, f32),
    pub zoom: f32,
    pub solo: bool,          // one chat that fills the window
    pub folder: Option<u64>, // the folder it is in
    pub used: i64,           // when something last happened here, in seconds since 1970
}

/// A folder in the sidebar, to sort your chats and canvases.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub id: u64,
    pub name: String,
    pub open: bool,
    pub parent: Option<u64>,
}

impl Canvas {
    /// A chat that fills the window is called like the chat.
    pub fn title(&self) -> &str {
        match self.cards.iter().find(|card| card.kind != Kind::Agent) {
            Some(card) if self.solo => &card.name,
            _ => &self.name,
        }
    }

    /// What it is: the kind of the card that fills it, or None for a canvas with many.
    pub fn only(&self) -> Option<Kind> {
        self.cards.iter().find(|card| card.kind != Kind::Agent).filter(|_| self.solo).map(|card| card.kind).or(self.solo.then_some(Kind::Chat))
    }

    pub fn card(&self, id: u64) -> Option<&Card> {
        self.cards.iter().find(|card| card.id == id)
    }

    pub fn card_mut(&mut self, id: u64) -> Option<&mut Card> {
        self.cards.iter_mut().find(|card| card.id == id)
    }

    /// The cards this one is connected to.
    pub fn neighbours(&self, id: u64) -> Vec<u64> {
        let shared = self.joints.iter().filter(|(.., cards)| cards.contains(&id)).flat_map(|(.., cards)| cards.iter().copied().filter(|card| *card != id && !self.links.contains(&(*card, id)) && !self.links.contains(&(id, *card))));
        self.links.iter().filter_map(|(a, b)| if *a == id { Some(*b) } else if *b == id { Some(*a) } else { None }).chain(shared).filter(|other| !self.is_thing(*other)).collect()
    }

    pub fn connect(&mut self, a: u64, b: u64) {
        if a != b && !self.neighbours(a).contains(&b) && !self.links.contains(&(a, b)) && !self.links.contains(&(b, a)) {
            self.links.push((a, b));
        }
    }

    /// Puts the end of a wire on another wire: now all of these chats share one.
    pub fn join(&mut self, id: u64, link: (u64, u64), at: Pos2) {
        self.links.retain(|other| *other != link);
        self.joints.push((at.x, at.y, vec![link.0, link.1]));
        let last = self.joints.len() - 1;
        self.join_at(id, last);
    }

    pub fn join_at(&mut self, id: u64, joint: usize) {
        if let Some((.., cards)) = self.joints.get_mut(joint).filter(|(.., cards)| !cards.contains(&id)) {
            cards.push(id);
        }
        self.even_out();
    }

    /// Takes a card off the wires it shares (all of them, or one).
    pub fn leave(&mut self, id: u64, joint: Option<usize>) {
        for (at, (.., cards)) in self.joints.iter_mut().enumerate() {
            if joint.is_none_or(|joint| joint == at) {
                cards.retain(|card| *card != id);
            }
        }
        self.even_out();
    }

    /// A shared wire with only two ends left is a usual wire again.
    fn even_out(&mut self) {
        let (keep, small): (Vec<_>, Vec<_>) = std::mem::take(&mut self.joints).into_iter().partition(|(.., cards)| cards.len() > 2);
        self.joints = keep;
        for (.., cards) in small {
            if let [a, b] = cards[..] {
                self.connect(a, b);
            }
        }
    }

    pub fn remove(&mut self, id: u64) -> Option<Card> {
        let at = self.cards.iter().position(|card| card.id == id)?;
        self.links.retain(|(a, b)| *a != id && *b != id);
        self.loose.retain(|(card, ..)| *card != id);
        self.looks.retain(|look| look.ends.0 != id && look.ends.1 != id);
        self.leave(id, None);
        self.flows.retain(|flow| flow.from != id && flow.to != id);
        Some(self.cards.remove(at))
    }

    /// Everything on it. None: it is empty.
    pub fn bounds(&self) -> Option<Rect> {
        self.cards.iter().map(Card::rect).chain(self.boxes.iter().map(crate::boxes::Group::rect)).chain(self.marks.iter().map(crate::draw::Mark::rect)).reduce(|a, b| a.union(b))
    }

    /// A free place of this size, as near to `from` as it gets.
    pub fn free_place(&self, from: Pos2, w: f32, h: f32) -> Pos2 {
        const GAP: f32 = 48.0;
        let free = |at: Pos2| {
            let place = Rect::from_min_size(at, vec2(w, h)).expand(GAP / 2.0);
            self.cards.iter().all(|card| !card.rect().expand(GAP / 2.0 - 1.0).intersects(place))
        };
        for ring in 0..60 {
            let mut best: Option<Pos2> = None;
            for x in -ring..=ring {
                for y in -ring..=ring {
                    if i32::max(x, -x).max(i32::max(y, -y)) != ring {
                        continue;
                    }
                    let at = from + vec2(x as f32 * (w + GAP) / 2.0, y as f32 * (h + GAP) / 2.0);
                    if free(at) && best.is_none_or(|best| at.distance(from) < best.distance(from)) {
                        best = Some(at);
                    }
                }
            }
            if let Some(best) = best {
                return best;
            }
        }
        from
    }

    /// A name nobody else on this canvas has: "Claude", then "Claude 2".
    pub fn free_name(&self, name: &str) -> String {
        let taken = |name: &str| self.cards.iter().any(|card| card.name.eq_ignore_ascii_case(name));
        (1..).map(|n| if n == 1 { name.to_string() } else { format!("{name} {n}") }).find(|name| !taken(name)).unwrap_or_default()
    }
}

/// A tool server you added.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    pub server: crate::ai::Server,
    pub on: bool,
}

/// Files with keys and passwords.
pub const CLOSED: [&str; 8] = [".env", ".env.*", "*.pem", "*.key", "id_rsa*", "id_ed25519*", ".ssh/**", "auth.json"];

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub canvases: Vec<Canvas>,
    pub folders: Vec<Folder>,
    pub tabs: Vec<u64>, // the canvases and chats that are open at the top
    pub open: usize,
    pub next: u64,
    pub fabric: usize,
    pub coat: usize, // the colours of the mascot: look::COATS
    pub coat_own: [[u8; 3]; 2], // your own two
    pub theme_own: [[u8; 3]; 3], // background, buttons and outline
    pub still: bool, // wallpapers don't move
    pub wall_before: Option<String>, // the wallpaper you had before a theme brought its own
    pub sidebar: bool,
    pub toured: bool, // you saw the tour, or skipped it
    pub no_guard: bool, // new answers never wait for room
    pub no_offer: bool, // never offer another AI when a limit is almost full
    pub wishes: BTreeMap<String, String>, // your own instructions: for one AI, or for all ("")
    pub best: Option<crate::best::Best>, // the answers you compare
    pub map: bool,
    pub agreed: bool, // to the terms
    pub no_updates: bool,
    pub left: String, // the newest version when you went back to an older one
    pub side_widgets: Vec<Card>,  // at the left side
    pub start_widgets: Vec<Card>, // on the page of an empty tab
    pub password: String, // only its hash; empty: there is none
    pub wall: String,     // the wallpaper: a name of Velora's own, or the place of your picture
    pub wall_done: bool,  // you picked one at the first start
    pub version: String, // the Velora that was open last
    pub news: Vec<crate::news::Note>, // what happened while you looked elsewhere
    pub username: String, // without the @; empty: made from the display name
    pub you: String,  // your display name; empty: not signed in to Velora
    pub face: Option<PathBuf>, // a picture of you
    pub less: bool,   // "Continue" in the sidebar is folded
    pub models: std::collections::BTreeMap<String, (String, String)>, // the model and effort you last picked, for each AI
    pub vault: Option<PathBuf>, // None: Velora's own folder
    pub vault_on: bool,
    pub memory_on: bool,
    pub reads_all: bool,
    pub closed: Vec<String>, // files no AI may read
    pub letters: f32,        // how big everything is
    pub skills_off: Vec<String>,
    pub servers: Vec<Connection>,
    pub teams: Vec<crate::team::Own>, // teams you saved
}

impl Default for Saved {
    fn default() -> Self {
        let first = Canvas { id: 1, name: "First canvas".into(), zoom: 1.0, ..Default::default() };
        Saved { toured: false, wishes: BTreeMap::new(), theme_own: [[30, 28, 38], [214, 200, 250], [139, 92, 246]], coat: 0, coat_own: [[255, 214, 92], [214, 40, 70]], still: false, wall_before: None, news: Vec::new(), username: String::new(), no_updates: false, left: String::new(), no_guard: false, side_widgets: Vec::new(), start_widgets: Vec::new(), password: String::new(), wall: String::new(), wall_done: false, version: String::new(), teams: Vec::new(), canvases: vec![first], folders: Vec::new(), tabs: vec![1], open: 0, next: 2, fabric: 0, sidebar: true, no_offer: false, best: None, map: false, agreed: false, you: String::new(), face: None, less: false, models: Default::default(), vault: None, vault_on: true, memory_on: true, reads_all: false, closed: CLOSED.map(String::from).to_vec(), letters: 1.0, skills_off: Vec::new(), servers: Vec::new() }
    }
}

pub fn data_dir() -> PathBuf {
    let folder = if cfg!(test) { std::env::temp_dir().join("velora-canvas-test") } else { crate::ai::home().join(".velora-canvas") };
    let _ = std::fs::create_dir_all(&folder);
    folder
}

impl Saved {
    pub fn load(path: &Path) -> Saved {
        let Ok(text) = std::fs::read_to_string(path) else { return Saved::default() };
        let mut saved: Saved = serde_json::from_str(&text).unwrap_or_else(|_| {
            // Never write over a file that can't be read: keep it, and start new.
            let _ = std::fs::rename(path, path.with_extension("broken.json"));
            Saved::default()
        });
        if saved.canvases.is_empty() {
            saved.canvases = Saved::default().canvases;
        }
        saved.open = saved.open.min(saved.canvases.len() - 1);
        let Saved { canvases, tabs, open, .. } = &mut saved;
        tabs.retain(|tab| canvases.iter().any(|canvas| canvas.id == *tab));
        if !tabs.contains(&canvases[*open].id) {
            tabs.push(canvases[*open].id);
        }
        for canvas in &mut saved.canvases {
            // It never opens so far away that you can't read anything.
            if canvas.zoom < 0.55
                && let Some(all) = canvas.bounds()
            {
                (canvas.zoom, canvas.center) = (0.8, (all.center().x, all.center().y));
            }
        }
        for card in saved.canvases.iter_mut().flat_map(|canvas| &mut canvas.cards) {
            crate::later::missed(card, chrono::Utc::now().timestamp());
            // Nothing works any more after Velora was closed.
            if card.step == Step::Doing {
                card.step = Step::Failed;
            }
            for part in &mut card.parts {
                if let Part::Tool { step, .. } = part
                    && *step == Step::Doing
                {
                    *step = Step::Failed;
                }
            }
        }
        saved
    }

    /// Is folder `a` the folder `b`, or somewhere in it?
    pub fn inside(&self, a: Option<u64>, b: u64) -> bool {
        let mut at = a;
        for _ in 0..=self.folders.len() {
            match at {
                Some(id) if id == b => return true,
                Some(id) => at = self.folders.iter().find(|folder| folder.id == id).and_then(|folder| folder.parent),
                None => return false,
            }
        }
        false
    }

    /// Puts a chat, a canvas or a folder into a folder, or out of all of them.
    pub fn move_to(&mut self, id: u64, folder: Option<u64>) {
        if let Some(canvas) = self.canvases.iter_mut().find(|canvas| canvas.id == id) {
            canvas.folder = folder;
        } else if !self.inside(folder, id)
            && let Some(moved) = self.folders.iter_mut().find(|other| other.id == id)
        {
            moved.parent = folder;
        }
    }

    /// Takes a folder away. What was in it moves to where the folder was.
    pub fn remove_folder(&mut self, id: u64) {
        let Some(at) = self.folders.iter().position(|folder| folder.id == id) else { return };
        let up = self.folders.remove(at).parent;
        self.folders.iter_mut().filter(|folder| folder.parent == Some(id)).for_each(|folder| folder.parent = up);
        self.canvases.iter_mut().filter(|canvas| canvas.folder == Some(id)).for_each(|canvas| canvas.folder = up);
    }

    /// Writes a new file first, so a crash in the middle never costs you the old one.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let new = path.with_extension("new");
        std::fs::write(&new, serde_json::to_string(self)?)?;
        std::fs::rename(new, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads() {
        let path = data_dir().join("save-test.json");
        let mut saved = Saved::default();
        saved.canvases[0].cards.push(Card { id: 5, name: "Claude".into(), parts: vec![Part::Said("hi".into())], step: Step::Doing, ..Default::default() });
        saved.save(&path).unwrap();
        let back = Saved::load(&path);
        assert_eq!(back.canvases[0].cards[0].parts, [Part::Said("hi".into())]);
        assert_eq!(back.canvases[0].cards[0].step, Step::Failed);
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(Saved::load(&path).canvases.len(), 1);
        assert_eq!(std::fs::read_to_string(path.with_extension("broken.json")).unwrap(), "not json");
    }

    #[test]
    fn folders_never_lose_a_chat() {
        let mut saved = Saved::default();
        let folder = |id, parent| Folder { id, parent, ..Default::default() };
        saved.folders = vec![folder(10, None), folder(11, Some(10))];
        saved.move_to(1, Some(11));
        // A folder can't go into itself, or into a folder that is in it.
        saved.move_to(10, Some(11));
        saved.move_to(10, Some(10));
        assert_eq!(saved.folders[0].parent, None);
        saved.remove_folder(11);
        assert_eq!(saved.canvases[0].folder, Some(10));
        saved.remove_folder(10);
        assert_eq!((saved.canvases.len(), saved.canvases[0].folder), (1, None));
    }

    #[test]
    fn finds_free_places_and_names() {
        let mut canvas = Canvas::default();
        for id in 0..6 {
            let at = canvas.free_place(pos2(0.0, 0.0), 400.0, 500.0);
            let name = canvas.free_name("Claude");
            canvas.cards.push(Card { id, name, x: at.x, y: at.y, w: 400.0, h: 500.0, ..Default::default() });
        }
        assert_eq!(canvas.cards[5].name, "Claude 6");
        for (i, a) in canvas.cards.iter().enumerate() {
            assert!(canvas.cards[i + 1..].iter().all(|b| !a.rect().intersects(b.rect())));
        }
        canvas.connect(0, 1);
        canvas.connect(1, 0);
        assert_eq!((canvas.links.len(), canvas.neighbours(1)), (1, vec![0]));
        canvas.remove(0);
        assert!(canvas.links.is_empty());
    }
}

#[test]
fn one_wire_for_many_chats() {
    let mut canvas = Canvas { links: vec![(1, 2)], ..Default::default() };
    canvas.join(3, (1, 2), Pos2::ZERO);
    canvas.join_at(4, 0);
    assert!(canvas.links.is_empty());
    assert_eq!((canvas.neighbours(1), canvas.neighbours(4)), (vec![2, 3, 4], vec![1, 2, 3]));
    canvas.leave(2, Some(0));
    assert_eq!((canvas.neighbours(2), canvas.neighbours(3)), (vec![], vec![1, 4]));
    canvas.leave(1, None);
    assert_eq!((canvas.joints.len(), canvas.links.clone()), (0, vec![(3, 4)]));
}

#[test]
fn the_effort_is_medium_until_you_pick_one() {
    let model = |id: &str, efforts: &[&str]| crate::ai::Model { id: id.into(), name: id.into(), efforts: efforts.iter().map(|effort| effort.to_string()).collect() };
    let mut card = Card { model: "big".into(), ..Default::default() };
    assert_eq!(card.effort(), "", "nothing is known about the model yet");
    card.live.models = vec![model("small", &[]), model("big", &["low", "medium", "high"])];
    assert_eq!(card.effort(), "medium");
    card.effort = "high".into();
    assert_eq!(card.effort(), "high");
    (card.model, card.effort) = ("small".into(), String::new());
    assert_eq!(card.effort(), "", "this model has no effort");
}
