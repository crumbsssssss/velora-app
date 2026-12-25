//! Pictures of the app with made-up chats, drawn without a window: `cargo test pictures -- --ignored`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::ai::{Approval, Step, Task};
use crate::app::Velora;
use crate::usage::{Usage, Window};
use crate::space::{Canvas, Folder, Kind, Part};

fn tool(title: &str, detail: &str, output: &str) -> Part {
    Part::Tool { id: detail.into(), title: title.into(), detail: detail.into(), output: output.into(), step: Step::Done }
}

fn you(text: &str) -> Part {
    Part::You { text: text.into(), images: Vec::new(), at: chrono::Utc::now().timestamp() }
}

/// A canvas in the middle of some work. Nothing here comes from a real AI.
fn example(app: &mut Velora) {
    app.here = vec!["claude".into(), "codex".into(), "gemini".into()];
    app.saved.you = "Sunny".into();
let window = |name: &str, used, hours: i64| Window { name: name.into(), used, resets: Some(chrono::Utc::now().timestamp() + hours * 3600 + 1500) };
    app.limits = vec![
        ("claude".into(), Usage { plan: "Pro".into(), windows: vec![window("Current session", 24.0, 3), window("This week", 41.0, 90)], parts: vec![("Claude Code".into(), 72.0), ("Chats".into(), 21.0), ("Cowork".into(), 7.0)], extra: Some("Extra usage is off".into()), problem: None, checked: Some(Instant::now()) }),
        ("codex".into(), Usage { plan: "Free".into(), windows: vec![window("This month", 82.0, 300)], checked: Some(Instant::now()), ..Default::default() }),
    ];
    app.canvas().name = "Snake game".into();
    let folder = PathBuf::from("/projects/snake");
    let ago = |seconds| Instant::now().checked_sub(Duration::from_secs(seconds));
    let put = |app: &mut Velora, kind, ai: &str, x: f32, y: f32, w: f32, h: f32| {
        let id = app.add(kind, ai, Default::default());
        let folder = folder.clone();
        let card = app.canvas().card_mut(id).unwrap();
        (card.x, card.y, card.w, card.h, card.folder) = (x, y, w, h, folder);
        card.live.born = None;
        id
    };
    let claude = put(app, Kind::Chat, "claude", 0.0, 0.0, 470.0, 620.0);
    let codex = put(app, Kind::Chat, "codex", 600.0, 0.0, 470.0, 620.0);
    let agent = put(app, Kind::Agent, "claude", 0.0, 690.0, 390.0, 250.0);
    let gemini = put(app, Kind::Chat, "gemini", 600.0, 690.0, 470.0, 400.0);
    let terminal = put(app, Kind::Command, "", -540.0, 0.0, 450.0, 300.0);
    let note = put(app, Kind::Note, "", -540.0, 350.0, 280.0, 200.0);
    app.canvas().connect(claude, codex);
    let canvas = app.canvas();
    let card = canvas.card_mut(claude).unwrap();
    card.parts = vec![
        you("Make the snake game feel better. Work on it together with Codex."),
        tool("Read", "src/main.rs", "fn main() {}"),
        tool("Read", "src/snake.rs", "pub struct Snake;"),
        tool("Search", "speed", "src/snake.rs:14"),
        Part::Said("The snake moves once every frame, so it runs **faster on fast screens**. I'll do two things:\n\n- give it a fixed step in `snake.rs`\n- let Codex add the sounds\n\n```rust\nif last.elapsed() > STEP {\n    snake.go();\n    last = Instant::now();\n}\n```".into()),
        Part::Letter { from: "Claude".into(), to: "Codex".into(), text: "I'm changing snake.rs. Can you do the sounds in audio.rs, and leave snake.rs to me?".into() },
        Part::Letter { from: "Codex".into(), to: "Claude".into(), text: "Yes. Call audio::eat() when it eats, I'm making that now.".into() },
    ];
    card.tasks = [("Read the game", Step::Done), ("Give the snake a fixed step", Step::Doing), ("Call Codex's sounds", Step::Waiting)].map(|(text, step)| Task { text: text.into(), step }).to_vec();
    card.live.since = ago(74);
    card.live.approvals.push_back(Approval { id: "1".into(), tool: "Edit".into(), input: json!({"file_path": "src/snake.rs", "old_string": "    self.go();", "new_string": "    if self.last.elapsed() > STEP {\n        self.go();\n        self.last = Instant::now();\n    }"}), ..Default::default() });
    let card = canvas.card_mut(codex).unwrap();
    card.live.models = [("a", "6 Luna"), ("b", "6 Sol")].map(|(id, name)| crate::ai::Model { id: id.into(), name: name.into(), efforts: vec!["low".into(), "medium".into(), "high".into()] }).to_vec();
    (card.model, card.effort) = ("a".into(), "high".into());
    card.parts = vec![
        Part::Letter { from: "Claude".into(), to: "Codex".into(), text: "I'm changing snake.rs. Can you do the sounds in audio.rs, and leave snake.rs to me?".into() },
        Part::Said("I'll make a small `audio.rs` with two sounds, and tell Claude what to call.".into()),
        tool("Edit", "src/audio.rs", ""),
        tool("Run", "cargo check", "    Checking snake v0.1.0\n    Finished in 1.42s"),
        Part::Said("The file is there and it builds. Next is the sound for game over.".into()),
    ];
    card.tasks = [("Make audio.rs", Step::Done), ("Game over sound", Step::Doing)].map(|(text, step)| Task { text: text.into(), step }).to_vec();
    card.live.since = ago(41);
    card.live.doing = "Writing audio.rs".into();
    card.live.queue.push_back(("Make the eating sound a bit softer".into(), Vec::new()));
    let card = canvas.card_mut(agent).unwrap();
    (card.name, card.parent, card.step) = ("Check the tests".into(), claude, Step::Doing);
    card.task = "Run the tests of the snake game and say which ones fail, and why.".into();
    card.parts = vec![tool("Run", "cargo test", "test result: ok. 7 passed"), Part::Said("Seven tests pass. I'm looking at the one that is skipped.".into())];
    canvas.card_mut(gemini).unwrap().parts.clear();
    canvas.card_mut(terminal).unwrap().parts = vec![you("cargo run"), Part::Output("   Compiling snake v0.1.0\n    Finished in 2.10s\n     Running snake.exe".into())];
    canvas.card_mut(note).unwrap().text = "Ideas\n\nTwo snakes at once\nA slower first level\nHigh score on the wall".into();
    app.picked = Some(codex);
}

/// Folders, and a chat that fills the window.
fn chats(app: &mut Velora, ctx: &eframe::egui::Context) -> u64 {
    app.saved.folders = [(500, "Snake game", true), (501, "School", false)].map(|(id, name, open)| Folder { id, name: name.into(), open, parent: None }).to_vec();
    app.canvas().name = "Snake team".into();
    app.canvas().folder = Some(500);
    for (id, name, folder) in [(601, "Sounds and music", Some(500)), (602, "Weekend ideas", None), (603, "History essay", Some(501))] {
        app.saved.canvases.push(Canvas { id, name: name.into(), solo: true, zoom: 1.0, folder, ..Default::default() });
    }
    app.new_chat("claude", Some(500), ctx);
    let id = app.canvas().id;
    app.set_name(id, "High score list".into());
    let card = &mut app.canvas().cards[0];
    card.folder = PathBuf::from("/projects/snake");
    let at = 1_797_000_000;
    card.parts = vec![
        you("can you add a high score list?"),
        tool("Read", "src/main.rs", "fn main() {}"),
        tool("Read", "src/snake.rs", "pub struct Snake;"),
        tool("Edit", "src/score.rs", ""),
        Part::Said("The game now remembers your five best scores. They are kept in `scores.txt`, next to the game, so they are still there tomorrow.\n\nThe list shows up when the snake hits a wall:\n\n1. Your new score is **bold** if it made the list.\n2. Press `R` to play again, or `Esc` to stop.".into()),
        Part::Done { seconds: 48, at, files: 1 },
        you("nice. how do i change it to ten?"),
        Part::Said("Change one number at the top of `score.rs`:\n\n```rust\nconst BEST: usize = 10;\n```\n\nThe old scores stay, and the list has room for five more.".into()),
        Part::Done { seconds: 6, at: at + 140, files: 0 },
        you("and can it show my name next to the score?"),
        tool("Search", "scores.txt", "src/score.rs:8"),
        Part::Said("Yes. Should the game ask for your name once at the start, or each time you make the list?\n\nI would ask once. You then type it a single time, and it's faster to start a new round.".into()),
        Part::Done { seconds: 9, at: at + 300, files: 0 },
    ];
    id
}

fn save(app: &mut Harness<'_, Velora>, name: &str) {
    app.run_steps(if name.starts_with("connect") { 1 } else { 12 });
    let folder = PathBuf::from("target/pictures");
    std::fs::create_dir_all(&folder).unwrap();
    app.render().unwrap().save(folder.join(name)).unwrap();
}

#[test]
#[ignore = "draws pictures of the app"]
fn pictures() {
    let path = crate::space::data_dir().join("pictures.json");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("accounts.json"));
    let mut app = Harness::builder().with_size([1912.0, 1028.0]).with_pixels_per_point(1.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    save(&mut app, "empty.png");
    example(app.state_mut());
    let view = |app: &mut Harness<'_, Velora>, x: f32, y: f32, zoom: f32| {
        let canvas = app.state_mut().canvas();
        (canvas.center, canvas.zoom) = ((x, y), zoom);
        app.run_steps(12);
    };
    let team = app.state_mut().canvas().id;
    let ctx = app.ctx.clone();
    let chat = chats(app.state_mut(), &ctx);
    save(&mut app, "chat.png");
    app.state_mut().new_chat("claude", None, &ctx);
    app.state_mut().canvas().cards[0].folder = PathBuf::from("/projects/snake");
    save(&mut app, "new chat.png");
    let new = app.state_mut().canvas().id;
    app.state_mut().close_tab(new);
    app.state_mut().open_tab(team);
    view(&mut app, 530.0, 370.0, 1.0);
    let you = std::mem::take(&mut app.state_mut().saved.you);
    save(&mut app, "welcome pick.png");
    app.state_mut().accounts.with = Some("claude".into());
    app.state_mut().came("claude", crate::you::Door::In { name: you.clone(), plan: "Pro".into() });
    save(&mut app, "welcome.png");
    app.state_mut().splash = Some(0.55);
    save(&mut app, "loading.png");
    app.state_mut().splash = None;
    app.state_mut().door = crate::you::Door::Out(String::new());
    save(&mut app, "welcome out.png");
    app.state_mut().saved.you = "Sunny".into();
    app.state_mut().accounts.with = None;
    app.state_mut().save();
    let one = |id, name: &str, ai: &str| crate::accounts::Account { id, name: name.into(), ai: ai.into(), face: None };
    app.state_mut().accounts.all = vec![one(0, "Sunny", "claude"), one(1, "Work", "codex"), one(2, "School", "")];
    app.state_mut().accounts.out = true;
    save(&mut app, "accounts.png");
    app.state_mut().accounts.out = false;
    app.state_mut().saved.wall_done = false;
    save(&mut app, "wallpaper.png");
    app.state_mut().saved.wall_done = true;
    app.state_mut().lock.locked = true;
    save(&mut app, "lock.png");
    app.state_mut().lock.locked = false;
    app.state_mut().saved.wall = "dawn".into();
    save(&mut app, "dawn.png");
    app.state_mut().saved.wall = String::new();
    app.state_mut().saved.you = you;
    save(&mut app, "canvas.png");
    // The widgets.
    let before = app.state_mut().canvas().center;
    let ids = crate::widget::WIDGETS.map(|(key, ..)| app.state_mut().add(Kind::Widget, key, eframe::egui::pos2(300.0, 2000.0)));
    app.state_mut().canvas().card_mut(ids[1]).unwrap().text = "x Snake moves\n- Add the sounds\n- Game over screen".into();
    app.state_mut().canvas().card_mut(ids[2]).unwrap().text = (chrono::Utc::now().timestamp() + 1500).to_string();
    app.state_mut().canvas().center = (300.0, 2000.0);
    app.state_mut().canvas().cards.iter_mut().for_each(|card| card.live.born = None);
    save(&mut app, "widgets.png");
    for id in ids {
        app.state_mut().canvas().remove(id);
    }
    app.state_mut().canvas().center = before;
    app.state_mut().picked = None;
    let wheel = |app: &mut Harness<Velora>, x: f32, y: f32, lines: f32| {
        app.event(eframe::egui::Event::PointerMoved(eframe::egui::pos2(x, y)));
        app.event(eframe::egui::Event::MouseWheel { unit: eframe::egui::MouseWheelUnit::Line, delta: eframe::egui::vec2(0.0, lines), phase: eframe::egui::TouchPhase::Move, source: eframe::egui::MouseWheelSource::Wheel, modifiers: Default::default() });
        for _ in 0..40 {
            app.step();
        }
        app.state_mut().canvas().zoom
    };
    // The terminal, with made-up output.
    let term = app.state_mut().add(Kind::Command, "", Default::default());
    {
        let card = app.state_mut().canvas().card_mut(term).unwrap();
        (card.x, card.y, card.w, card.h) = (0.0, 720.0, 620.0, 400.0);
        card.folder = crate::space::data_dir();
        card.live.term = Some(Ok(crate::term::Term::made_up()));
    }
    view(&mut app, 310.0, 920.0, 1.0);
    app.run_steps(8);
    save(&mut app, "terminal.png");
    app.state_mut().canvas().remove(term);
    view(&mut app, 530.0, 370.0, 1.0);
    app.run_steps(4);
    // Copying: the row under your message, a right click, and words you marked with the mouse.
    let copied = |app: &Harness<Velora>| app.output().platform_output.commands.iter().find_map(|command| if let eframe::egui::OutputCommand::CopyText(text) = command { Some(text.clone()) } else { None });
    wheel(&mut app, 780.0, 300.0, 20.0);
    let mine = app.query_all_by_label_contains("Make the snake game feel better").next().unwrap().rect();
    let mouse = |app: &mut Harness<Velora>, pos: eframe::egui::Pos2, button, pressed| {
        app.event(eframe::egui::Event::PointerMoved(pos));
        app.event(eframe::egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() });
        app.step();
    };
    use eframe::egui::PointerButton::{Primary, Secondary};
    app.event(eframe::egui::Event::PointerMoved(mine.center()));
    app.run_steps(3);
    save(&mut app, "copy.png");
    let button = app.query_by_label("Copy your message").unwrap().rect().center();
    mouse(&mut app, button, Primary, true);
    mouse(&mut app, button, Primary, false);
    assert!(copied(&app).is_some_and(|text| text.starts_with("Make the snake game")));
    app.run_steps(3);
    mouse(&mut app, mine.left_center() + eframe::egui::vec2(1.0, -4.0), Primary, true);
    mouse(&mut app, mine.right_center() + eframe::egui::vec2(-60.0, -4.0), Primary, true);
    mouse(&mut app, mine.right_center() + eframe::egui::vec2(-60.0, -4.0), Primary, false);
    app.event(eframe::egui::Event::Copy);
    app.step();
    let marked = copied(&app);
    println!("marked: {marked:?}");
    assert!(marked.is_some_and(|text| text.len() > 5));
    let said = mine.center();
    mouse(&mut app, said, Secondary, true);
    mouse(&mut app, said, Secondary, false);
    app.run_steps(4);
    save(&mut app, "copy menu.png");
    let button = app.query_by_label("Copy this text").unwrap().rect().center();
    mouse(&mut app, button, Primary, true);
    mouse(&mut app, button, Primary, false);
    assert!(copied(&app).is_some_and(|text| text.starts_with("Make the snake game")));
    app.run_steps(4);
    // Emojis, and the note about a new version.
    let first = app.state_mut().canvas().cards.iter().find(|card| card.ai == "codex").map(|card| card.id).unwrap();
    let old = std::mem::replace(&mut app.state_mut().canvas().card_mut(first).unwrap().parts, vec![self::you("nice 🔥🔥 can you add sounds? 😄"), Part::Said("Sure! 🎵 I'll add two:\n\n- 🍎 eating an apple\n- 💥 hitting the wall\n\nDone ✅ Have fun ❤️ 👍🏽 👩‍💻 🇩🇪".into())]);
    app.state_mut().update.new = Some(crate::update::made_up());
    app.run_steps(6);
    save(&mut app, "emojis.png");
    app.state_mut().canvas().card_mut(first).unwrap().parts = old;
    app.state_mut().update.new = None;
    // While you zoom, the words in a chat stay where they are: never a jump, not even for one picture.
    // (Compared as pictures: stretched while the wheel turns, and made again when it rests.)
    let differ = |a: &image::RgbaImage, b: &image::RgbaImage, down: u32| {
        // In squares of 6 points, because the letters themselves are a bit different.
        let gray = |image: &image::RgbaImage, x: u32, y: u32| (0..36).map(|i| image.get_pixel(x + i % 6, y + i / 6).0[1] as f32).sum::<f32>() / 36.0;
        let spots = (260..900).step_by(6).flat_map(|x| (110..700).step_by(6).map(move |y| (x, y)));
        spots.map(|(x, y)| (gray(a, x, y) - gray(b, x, y + down)).abs()).sum::<f32>()
    };
    app.run_steps(30);
    for lines in [2.0, -4.0, 5.0, -3.0] {
        app.event(eframe::egui::Event::PointerMoved(eframe::egui::pos2(1000.0, 90.0)));
        app.event(eframe::egui::Event::MouseWheel { unit: eframe::egui::MouseWheelUnit::Line, delta: eframe::egui::vec2(0.0, lines), phase: eframe::egui::TouchPhase::Move, source: eframe::egui::MouseWheelSource::Wheel, modifiers: Default::default() });
        app.run_steps(4);
        let stretched = app.render().unwrap();
        app.run_steps(41);
        let rests = app.render().unwrap();
        let (same, moved) = (differ(&stretched, &rests, 0), differ(&stretched, &rests, 18));
        println!("wheel {lines}: {same:.0} different, {moved:.0} if it had moved");
        assert!(same < moved * 0.5, "the words jumped");
    }
    // Another chat in the same place.
    app.state_mut().old = [("Homework planner", 3), ("Website for the bakery", 26), ("Learn Rust, lesson 4", 70)].map(|(name, hours)| crate::chats::Old { ai: if hours == 26 { "codex" } else { "claude" }, session: name.into(), name: name.into(), folder: "/projects/snake".into(), at: chrono::Utc::now().timestamp() - hours * 3600, file: PathBuf::new(), group: match hours { 3 => (1, "School".into()), 70 => (0, "Rust".into()), _ => Default::default() } }).to_vec();
    let name = app.query_all_by_label("Change the chat").next().unwrap();
    name.click();
    app.run_steps(4);
    app.query_all_by_label_contains("School").last().expect("the folders are there").click();
    app.run_steps(4);
    save(&mut app, "change.png");
    assert!(app.query_by_label_contains("Homework planner").is_some());
    app.key_press(eframe::egui::Key::Escape);
    app.run_steps(4);
    // While you zoom, the words you read stay in sight.
    let claude = app.state_mut().canvas().cards.iter().find(|card| card.ai == "claude" && card.kind == Kind::Chat).map(|card| card.id).unwrap();
    let more: Vec<Part> = (0..60).map(|i| Part::Said(format!("Line {i} of a long answer, with enough words that it needs more than one row in this narrow chat."))).collect();
    let old = std::mem::replace(&mut app.state_mut().canvas().card_mut(claude).unwrap().parts, more);
    app.run_steps(6);
    for _ in 0..15 {
        wheel(&mut app, 780.0, 300.0, -10.0);
    }
    for _ in 0..6 {
        wheel(&mut app, 780.0, 300.0, 8.0);
    }
    let first = |app: &Harness<Velora>| (0..60).find(|i| app.query_by_label_contains(&format!("Line {i} of")).is_some_and(|line| line.rect().top() > 215.0)).unwrap();
    let before: i32 = first(&app);
    save(&mut app, "reading.png");
    // The rest of a turn of the wheel never goes to the canvas or to another chat when the mouse moves on.
    let zoom = app.state_mut().canvas().zoom;
    app.event(eframe::egui::Event::PointerMoved(eframe::egui::pos2(780.0, 300.0)));
    app.event(eframe::egui::Event::MouseWheel { unit: eframe::egui::MouseWheelUnit::Line, delta: eframe::egui::vec2(0.0, 1.0), phase: eframe::egui::TouchPhase::Move, source: eframe::egui::MouseWheelSource::Wheel, modifiers: Default::default() });
    app.step();
    app.event(eframe::egui::Event::PointerMoved(eframe::egui::pos2(1085.0, 700.0)));
    app.run_steps(30);
    assert_eq!(app.state_mut().canvas().zoom, zoom, "the canvas stays still");
    for _ in 0..3 {
        wheel(&mut app, 780.0, 300.0, -1.0);
    }
    for _ in 0..3 {
        wheel(&mut app, 780.0, 300.0, 1.0);
    }
    for zoom in [0.8, 1.3, 1.0] {
        view(&mut app, 530.0, 370.0, zoom);
        for _ in 0..40 {
            app.step();
        }
    }
    println!("reading line {before}, then {}", first(&app));
    assert!((3..45).contains(&before) && before.abs_diff(first(&app)) <= 1);
    // And down again, to the end.
    for _ in 0..12 {
        wheel(&mut app, 780.0, 300.0, -8.0);
    }
    assert!(app.query_by_label_contains("Line 59 of").is_some_and(|line| line.rect().bottom() < 480.0), "down");
    app.state_mut().canvas().card_mut(claude).unwrap().parts = old;
    view(&mut app, 530.0, 370.0, 1.0);
    // Two that have a real conversation.
    let ids = ["claude", "codex"].map(|ai| app.state_mut().canvas().cards.iter().find(|card| card.ai == ai && card.kind == Kind::Chat).map(|card| card.id).unwrap());
    let old = ids.map(|id| {
        let card = app.state_mut().canvas().card_mut(id).unwrap();
        card.live.approvals.clear();
        card.live.queue.clear();
        card.live.doing = format!("Talking with {}", if card.ai == "claude" { "Codex" } else { "Claude" });
        let say = |from: &str, to: &str, text: &str| Part::Letter { from: from.into(), to: to.into(), text: text.into() };
        std::mem::replace(&mut card.parts, vec![
            Part::You { text: "You two talk about the best game for a rainy day.".into(), images: Vec::new(), at: 0 },
            say("Claude", "Codex", "I say a board game with a real map. You sit at one table, and everybody sees everybody's face when a plan goes wrong."),
            say("Codex", "Claude", "Only if somebody else reads the rules. I'd pick a puzzle: no turns, no waiting, and you can stop whenever the rain stops."),
            say("Claude", "Codex", "Fair. But who remembers finishing a puzzle?"),
            say("Codex", "Claude", "Whoever lost the last piece. So: a puzzle first, and the board game when it gets dark?"),
        ])
    });
    save(&mut app, "talking.png");
    for (id, parts) in ids.into_iter().zip(old) {
        app.state_mut().canvas().card_mut(id).unwrap().parts = parts;
    }
    // The line between two that talk, from near, over a longer way.
    let codex = app.state_mut().canvas().cards.iter().find(|card| card.ai == "codex").map(|card| card.id).unwrap();
    let place = app.state_mut().canvas().card(codex).map(|card| (card.x, card.y)).unwrap();
    app.state_mut().canvas().card_mut(codex).map(|card| (card.x, card.y) = (place.0 + 260.0, place.1 + 170.0));
    view(&mut app, 665.0, 390.0, 1.6);
    save(&mut app, "strands.png");
    // A chat in between: the line goes around it.
    app.state_mut().canvas().card_mut(ids[1]).map(|card| (card.x, card.y) = (1700.0, 60.0));
    let gemini = app.state_mut().canvas().cards.iter().find(|card| card.ai == "gemini").map(|card| card.id).unwrap();
    let there = app.state_mut().canvas().card_mut(gemini).map(|card| std::mem::replace(&mut (card.x, card.y), (0.0, 0.0))).unwrap();
    app.state_mut().canvas().card_mut(gemini).map(|card| (card.x, card.y) = (850.0, 60.0));
    view(&mut app, 1080.0, 330.0, 0.75);
    save(&mut app, "bends.png");
    // Three lines at one chat.
    let links = app.state_mut().canvas().links.clone();
    let other = app.state_mut().add(Kind::Chat, "claude", eframe::egui::pos2(1300.0, 620.0));
    for to in [gemini, other] {
        app.state_mut().canvas().connect(ids[0], to);
    }
    view(&mut app, 1000.0, 430.0, 0.7);
    // Pulling a wire away takes it off; a small touch doesn't.
    let way = app.state_mut().way_of(ids[0], gemini);
    let many = app.state_mut().canvas().links.len();
    for (by, left, part) in [(12.0, many, 0.97), (150.0, many, 0.5), (150.0, many - 1, 0.97)] {
        let spot = way[((way.len() - 1) as f32 * part) as usize];
        app.event(eframe::egui::Event::PointerMoved(spot));
        app.run_steps(3);
        app.event(eframe::egui::Event::PointerButton { pos: spot, button: eframe::egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
        app.step();
        for i in 1..=6 {
            app.event(eframe::egui::Event::PointerMoved(spot - eframe::egui::vec2(0.0, by * i as f32 / 6.0)));
            app.step();
        }
        if by > 100.0 {
            save(&mut app, if part < 0.9 { "bending.png" } else { "pulling.png" });
        }
        app.event(eframe::egui::Event::PointerButton { pos: spot - eframe::egui::vec2(0.0, by), button: eframe::egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
        app.run_steps(if part < 0.9 { 240 } else { 3 });
        assert_eq!(app.state_mut().canvas().links.len(), left, "pulled by {by} at {part}");
    }
    // The end hangs loose now. Put on another chat, it connects there.
    app.event(eframe::egui::Event::PointerMoved(eframe::egui::pos2(1000.0, 90.0)));
    save(&mut app, "wires.png");
    assert_eq!(app.state_mut().canvas().loose.len(), 1);
    let (_, x, y) = app.state_mut().canvas().loose[0];
    let free = app.state_mut().on_screen(eframe::egui::pos2(x, y));
    let goal = app.state_mut().canvas().card(gemini).map(|card| card.rect().center()).unwrap();
    let goal = app.state_mut().on_screen(goal);
    app.event(eframe::egui::Event::PointerMoved(free));
    app.run_steps(3);
    for (pos, pressed) in [(free, true), (goal, false)] {
        for i in 0..=5 {
            app.event(eframe::egui::Event::PointerMoved(if pressed { free } else { free + (goal - free) * (i as f32 / 5.0) }));
            app.step();
        }
        app.event(eframe::egui::Event::PointerButton { pos, button: eframe::egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        app.run_steps(2);
    }
    assert_eq!((app.state_mut().canvas().loose.len(), app.state_mut().canvas().links.len()), (0, many), "connected again");
    // A flow from one chat to the next, and what you see when you drop a wire on a chat.
    let pair = app.state_mut().canvas().links[0];
    let old_links = std::mem::take(&mut app.state_mut().canvas().links);
    let next = app.state_mut().canvas().cards.iter().find(|card| card.ai == "gemini").map(|card| card.id).unwrap();
    app.state_mut().canvas().add_flow(pair.0, next);
    app.state_mut().canvas().add_flow(next, pair.1);
    app.state_mut().canvas().flows[1].words = "Check this code".into();
    (app.state_mut().canvas().flows[0].on, app.state_mut().canvas().flows[0].round) = (true, 1);
    app.state_mut().choose = Some((pair.0, pair.1, eframe::egui::pos2(720.0, 120.0)));
    app.run_steps(60);
    save(&mut app, "flow.png");
    app.state_mut().choose = None;
    app.state_mut().open_everyone();
    app.state_mut().everyone.as_mut().unwrap().words = "How would you make the snake faster?".into();
    save(&mut app, "everyone.png");
    app.state_mut().everyone = None;
    // The button that brings the left bar back, with a real click.
    app.state_mut().saved.sidebar = false;
    app.run_steps(4);
    let spot = app.get_by_label("Show the sidebar (Ctrl+B)").rect().center();
    app.event(eframe::egui::Event::PointerMoved(spot));
    app.step();
    for pressed in [true, false] {
        app.event(eframe::egui::Event::PointerButton { pos: spot, button: eframe::egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        app.step();
    }
    assert!(app.state_mut().saved.sidebar, "a click opens the left bar");
    app.run_steps(4);
    // Checkpoints, on a canvas of their own. A wire that you drop in the middle of nowhere makes one.
    {
        let old = app.state_mut().saved.open;
        let (seen, ways) = (app.state_mut().canvas().zoom, app.state_mut().canvas().flows.clone());
        let id = app.state_mut().number();
        let app_ = app.state_mut();
        app_.saved.canvases.push(crate::space::Canvas { id, name: "Two ideas".into(), zoom: 0.8, ..Default::default() });
        app_.saved.open = app_.saved.canvases.len() - 1;
        let at = [("claude", 0.0, 0.0), ("codex", 0.0, 640.0), ("gemini", 1250.0, 0.0), ("claude", 1250.0, 640.0)];
        let ids = at.map(|(ai, x, y)| app_.add(Kind::Chat, ai, eframe::egui::pos2(x, y)));
        app_.see_all = true;
        app.run_steps(60);
        let start = { let app = app.state_mut(); let rect = app.card(ids[0]).unwrap().rect(); app.on_screen(rect.right_center()) };
        let end = app.state_mut().on_screen(eframe::egui::pos2(625.0, 320.0));
        app.event(eframe::egui::Event::PointerMoved(start));
        app.step();
        app.event(eframe::egui::Event::PointerButton { pos: start, button: eframe::egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
        for part in 1..=6 {
            app.event(eframe::egui::Event::PointerMoved(start + (end - start) * (part as f32 / 6.0)));
            app.step();
        }
        app.event(eframe::egui::Event::PointerButton { pos: end, button: eframe::egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
        app.run_steps(5);
        let canvas = app.state_mut().canvas();
        let point = canvas.cards.iter().find(|card| card.kind == Kind::Point).expect("a checkpoint is there").id;
        assert_eq!(canvas.flows.iter().map(|flow| (flow.from, flow.to)).collect::<Vec<_>>(), [(ids[0], point)]);
        canvas.wire(ids[1], point);
        canvas.wire(point, ids[2]);
        canvas.wire(point, ids[3]);
        app.event(eframe::egui::Event::Text("Pick the better idea and build it".into()));
        app.run_steps(20);
        assert_eq!(app.state_mut().card(point).unwrap().text, "Pick the better idea and build it", "you can type right away");
        save(&mut app, "checkpoint.png");
        app.state_mut().card(point).unwrap().name = "Better idea".into();
        for pressed in [true, false] {
            app.event(eframe::egui::Event::PointerButton { pos: eframe::egui::pos2(1100.0, 1000.0), button: eframe::egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            app.step();
        }
        save(&mut app, "checkpoint-closed.png");
        let part = |from: &str, to: &str, text: &str| crate::space::Part::Letter { from: from.into(), to: to.into(), text: text.into() };
        let card = app.state_mut().card(point).unwrap();
        card.parts = vec![part("Claude", "Better idea", "A snake that gets faster with every apple."), part("Codex", "Better idea", "Two snakes on one keyboard."), part("Gemini", "", "I took the two snakes. The first version runs, with W A S D and the arrow keys."), part("Claude 2", "", "Two snakes it is. I built the board and the score for both players.")];
        card.live.point_fresh = true;
        app.state_mut().notice = Some((point, "Better idea".into(), "2 new answers".into(), std::time::Instant::now()));
        save(&mut app, "checkpoint-done.png");
        app.get_by_label("Show").click();
        app.run_steps(40);
        assert!(app.query_by_label("Results").is_some(), "the note leads to the results");
        save(&mut app, "checkpoint-results.png");
        app.state_mut().saved.canvases.pop();
        app.state_mut().saved.open = old;
        app.state_mut().canvas().zoom = seen;
        app.state_mut().canvas().flows = ways;
        app.run_steps(5);
    }
    app.run_steps(3);
    app.state_mut().choose = None;
    app.state_mut().canvas().flows.clear();
    app.state_mut().canvas().links = old_links;
    // One wire for three chats: pull a wire and drop its end on another one.
    let before = (app.state_mut().canvas().links.clone(), app.state_mut().canvas().cards.len());
    let link = app.state_mut().canvas().links[0];
    let extra = app.state_mut().canvas().cards.iter().find(|card| card.kind == Kind::Chat && card.id != link.0 && card.id != link.1).map(|card| card.id).unwrap();
    app.state_mut().canvas().links.retain(|other| *other == link);
    app.run_steps(3);
    let way = app.state_mut().way_of(link.0, link.1);
    let goal = way[way.len() / 2];
    app.state_mut().pretend_pull(extra);
    app.event(eframe::egui::Event::PointerMoved(goal));
    app.event(eframe::egui::Event::PointerButton { pos: goal, button: eframe::egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    app.step();
    app.event(eframe::egui::Event::PointerButton { pos: goal, button: eframe::egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    app.run_steps(3);
    assert_eq!(app.state_mut().canvas().joints.len(), 1, "they share one wire");
    app.event(eframe::egui::Event::PointerMoved(eframe::egui::pos2(1000.0, 90.0)));
    save(&mut app, "one wire.png");
    app.state_mut().canvas().card_mut(link.0).unwrap().y += 160.0;
    app.run_steps(2);
    let off = crate::app::swings(&ctx, (0u64, link.0, 1u8));
    assert!(off.length() > 8.0, "the wire swings: {off:?}");
    app.state_mut().canvas().card_mut(link.0).unwrap().y -= 160.0;
    app.run_steps(90);
    app.state_mut().canvas().joints.clear();
    app.state_mut().canvas().links = before.0;
    app.state_mut().canvas().remove(other);
    app.state_mut().canvas().links = links;
    app.state_mut().canvas().card_mut(gemini).map(|card| (card.x, card.y) = there);
    app.state_mut().canvas().card_mut(codex).map(|card| (card.x, card.y) = place);
    view(&mut app, 530.0, 370.0, 1.0);
    assert_eq!(wheel(&mut app, 780.0, 300.0, -3.0), 1.0, "over the words of a chat the wheel moves the words");
    let out = wheel(&mut app, 1085.0, 900.0, -3.0);
    assert!(out < 0.9, "the wheel zooms out, {out}");
    assert!(wheel(&mut app, 1085.0, 900.0, 3.0) > out, "and in again");
    wheel(&mut app, 1085.0, 500.0, -9.0);
    save(&mut app, "zoomed out.png");
    println!("zoom {out} then {}", app.state_mut().canvas().zoom);
    view(&mut app, 530.0, 370.0, 1.0);
    let picked = app.state_mut().canvas().cards.iter().find(|card| card.ai == "gemini").map(|card| card.id);
    app.state_mut().picked = picked;
    view(&mut app, 700.0, 850.0, 1.0);
    app.get_by_label("Default").click();
    app.run_steps(4);
    assert!(eframe::egui::Popup::is_any_open(&app.ctx), "the first click on a chat that lies below must count");
    save(&mut app, "picked.png");
    app.key_press(eframe::egui::Key::Escape);
    // Claude's models: the newest ones, and the older ones behind a row of their own.
    let claude = app.state_mut().canvas().cards.iter().find(|card| card.ai == "claude" && card.kind == Kind::Chat).map(|card| card.id);
    app.state_mut().picked = claude;
    view(&mut app, 300.0, 300.0, 1.0);
    app.get_by_label("Sonnet 5.6").click();
    app.run_steps(4);
    app.get_by_label("More models").hover();
    app.run_steps(20);
    save(&mut app, "models.png");
    for (row, sees, name) in [("AI", "Gemini", "ais.png"), ("Permissions", "Plan only", "permissions.png"), ("Effort", "Extra high", "efforts.png")] {
        app.get_by_label(row).hover();
        app.run_steps(20);
        assert!(app.query_all_by_label(sees).next().is_some(), "{row} opens its list");
        save(&mut app, name);
    }
    app.key_press(eframe::egui::Key::Escape);
    view(&mut app, 700.0, 850.0, 1.0);
    app.state_mut().picked = None;
    app.run_steps(4);
    app.state_mut().picked = picked;
    for theme in 1..6 {
        app.state_mut().saved.fabric = theme;
        crate::look::use_fabric(&ctx, theme);
        save(&mut app, &format!("theme{theme}.png"));
    }
    app.state_mut().picked = None;
    for (own, name) in [([[30, 28, 38], [214, 200, 250], [139, 92, 246]], "own dark.png"), ([[236, 232, 224], [40, 90, 70], [60, 140, 100]], "own light.png")] {
        crate::look::mix_theme(own);
        app.state_mut().saved.fabric = crate::look::OWN_THEME;
        crate::look::use_fabric(&ctx, crate::look::OWN_THEME);
        app.run_steps(4);
        save(&mut app, name);
    }
    app.state_mut().saved.fabric = 0;
    crate::look::use_fabric(&ctx, 0);
    app.state_mut().usage_open = true;
    save(&mut app, "usage.png");
    app.state_mut().limits[0].1.windows[0].used = 81.0;
    app.state_mut().limits[0].1.windows[1].used = 94.0;
    save(&mut app, "usage full.png");
    app.state_mut().limits[0].1.windows[0].used = 24.0;
    app.state_mut().limits[0].1.windows[1].used = 41.0;
    app.state_mut().usage_open = false;
    app.state_mut().side = true;
    view(&mut app, 270.0, 480.0, 0.62);
    save(&mut app, "tasks.png");
    app.state_mut().open_tab(chat);

    app.state_mut().home = true;
    for (key, start) in [("clock", false), ("list", false), ("clock", true), ("countdown", true), ("usage", true)] {
        app.state_mut().add_widget(key, start);
    }
    app.state_mut().saved.side_widgets[1].text = "x Snake moves\n- Add the sounds".into();
    save(&mut app, "home widgets.png");
    app.get_all_by_label("Add a widget").next().unwrap().hover();
    app.state_mut().saved.side_widgets.clear();
    app.state_mut().saved.start_widgets.clear();
    save(&mut app, "home.png");
    app.state_mut().home = false;

    // The settings window, with made-up notes and skills in a folder of their own.
    use crate::pages::Page;
    let vault = crate::space::data_dir().join("picture-vault");
    let _ = std::fs::remove_dir_all(&vault);
    for (name, words) in [("weekend.md", "- fix the bike"), ("ideas/snake levels.md", "# Snake levels\n\nLevel 1: no walls\nLevel 2: walls on two sides\nLevel 3: a second snake\n\nEvery level is a bit faster than the last one."), ("school/biology.md", "Cells")] {
        let path = vault.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, words).unwrap();
    }
    app.state_mut().side = false;
    app.state_mut().only_settings = true;
    app.set_size(eframe::egui::vec2(980.0, 720.0));
    app.state_mut().saved.vault = Some(vault.clone());
    app.state_mut().open_page(Page::Vault, 0);
    app.state_mut().pages.note = Some(("ideas/snake levels.md".into(), std::fs::read_to_string(vault.join("ideas/snake levels.md")).unwrap()));
    save(&mut app, "vault.png");
    app.state_mut().open_page(Page::Vault, 1);
    app.state_mut().pages.memory = "- I'm learning Rust, so explain things simply\n- I like short answers\n".into();
    save(&mut app, "memory.png");
    let entry = |name: &str, by: &str, about: &str| crate::addons::Entry { name: name.into(), by: by.into(), about: about.into(), repo: "example/skills".into(), rev: "main".into(), path: format!("skills/{name}"), verified: true, server: None };
    let list = vec![
        entry("algorithmic-art", "Anthropic", "Creating algorithmic art with code, seeded randomness and sliders to try things out."),
        entry("docx", "Anthropic", "Create, read and change Word documents, with comments and tracked changes."),
        entry("frontend-design", "Anthropic", "Guidance for interfaces that look distinctive and are ready for real use."),
        entry("playwright", "OpenAI", "Drive a real browser from the terminal to test pages and take pictures."),
        entry("pdf", "OpenAI", "Read, create and review PDF files where the layout matters."),
    ];
    app.state_mut().store.verified = Some(Ok(list.clone()));
    app.state_mut().open_page(Page::Addons, 1);
    save(&mut app, "verified.png");
    let inside = crate::addons::Inside { skills: vec![("skills/pdf".into(), vec!["skills/pdf/SKILL.md".into(), "skills/pdf/scripts/fill.py".into()])], text: "---\nname: pdf\ndescription: Read, create and review PDF files.\n---\n\n# PDF files\n\nOpen the file first and look at every page.".into(), bytes: 4000, ..Default::default() };
    app.state_mut().store.open = Some((list[4].clone(), Some(Ok(inside))));
    save(&mut app, "inside.png");
    app.state_mut().store.open = None;
    app.state_mut().pages.skills = Vec::new();
    app.state_mut().open_page(Page::Addons, 0);
    app.state_mut().pages.skills = list.iter().take(3).map(|entry| crate::addons::Skill { folder: entry.name.clone(), name: entry.name.clone(), about: entry.about.clone() }).collect();
    app.state_mut().saved.servers = vec![crate::space::Connection { server: crate::ai::Server { name: "files".into(), command: "npx".into(), args: vec!["-y".into(), "@modelcontextprotocol/server-filesystem".into(), "C:/Projects".into()], url: String::new() }, on: true }];
    save(&mut app, "yours.png");
    for (page, name) in [(Page::General, "general"), (Page::News, "news"), (Page::Usage, "usage"), (Page::Look, "look"), (Page::Ais, "ais"), (Page::Wishes, "instructions"), (Page::Files, "files"), (Page::Shortcuts, "shortcuts"), (Page::About, "about")] {
        app.state_mut().open_page(page, 0);
        save(&mut app, &format!("settings-{name}.png"));
    }
    for (tab, name) in ["questions", "ask", "terms"].iter().enumerate() {
        app.state_mut().open_page(Page::Help, tab);
        save(&mut app, &format!("help-{name}.png"));
    }
    let _ = std::fs::remove_dir_all(&vault);
}

#[test]
#[ignore = "draws pictures of helpers, the crash guard, a used up limit, sharing and the profile"]
fn helper_pictures() {
    let path = crate::space::data_dir().join("helper-pictures.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Harness::builder().with_size([1600.0, 900.0]).with_pixels_per_point(1.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    let ctx = app.ctx.clone();
    example(app.state_mut());
    app.state_mut().saved.wall_done = true;
    app.run_steps(3);
    let state = app.state_mut();
    let id = state.number();
    state.saved.canvases.push(crate::space::Canvas { id, name: "Release night".into(), zoom: 1.0, ..Default::default() });
    state.open_tab(id);
    let boss = state.add(Kind::Chat, "claude", eframe::egui::pos2(0.0, 0.0));
    let card = state.card(boss).unwrap();
    (card.name, card.folder) = ("Release night".into(), PathBuf::from("/projects/shop"));
    card.parts.push(Part::You { text: "Finish the login page, the tests and the docs tonight.".into(), images: Vec::new(), at: chrono::Utc::now().timestamp() });
    card.parts.push(Part::Said("I take the login page. Codex can write the tests and the docs at the same time.".into()));
    card.parts.push(Part::Note("Saved for all AIs in this project: The tests need the time zone UTC".into()));
    for (name, task) in [("Tests for the login", "Write tests for the login page in src/login."), ("Docs for the login", "Describe the login page in docs/login.md.")] {
        state.start_helper(boss, "codex", name, task, &ctx);
    }
    let helpers: Vec<u64> = state.canvas().cards.iter().filter(|card| card.live.helps == Some(boss)).map(|card| card.id).collect();
    assert_eq!(helpers.len(), 2);
    for id in &helpers {
        let card = state.card(*id).unwrap();
        card.parts.retain(|part| !matches!(part, Part::Error(_)));
        card.live.since = Some(std::time::Instant::now());
    }
    state.see_all = true;
    app.run_steps(40);
    save(&mut app, "helpers.png");
    let state = app.state_mut();
    state.guard.test_full();
    state.begin(boss, "And now the footer".into(), Vec::new(), true, &ctx);
    app.run_steps(10);
    save(&mut app, "guard.png");
    let state = app.state_mut();
    state.guard = Default::default();
    helpers.iter().for_each(|id| state.card(*id).unwrap().live.since = None);
    state.card(boss).unwrap().parts.push(Part::Error("You've hit your limit. It resets at 5 pm.".into()));
    app.run_steps(10);
    save(&mut app, "limit.png");
    app.state_mut().share_canvas(id);
    save(&mut app, "share canvas.png");
    app.state_mut().share_chat(boss);
    save(&mut app, "share chat.png");
    app.state_mut().share = Some(crate::share::Open::Me);
    save(&mut app, "profile.png");
    app.state_mut().share = None;
    app.state_mut().saved.wall_done = false;
    save(&mut app, "walls.png");
}

#[test]
#[ignore = "draws pictures of the setup"]
fn setup_pictures() {
    use crate::setup::{Job, Setup};
    for (job, name) in [(Job::Install, "setup.png"), (Job::Uninstall, "uninstall.png")] {
        let mut app = Harness::builder().with_size([520.0, 420.0]).with_pixels_per_point(1.25).wgpu().build_eframe(|cc| Setup::new(&cc.egui_ctx, job));
        app.run_steps(8);
        app.render().unwrap().save(PathBuf::from("target/pictures").join(name)).unwrap();
    }
}

/// The conversation of the test `two_real_ais_talk`, without asking anyone again.
#[test]
#[ignore = "draws a picture of a real conversation"]
fn real_talk_picture() {
    let path = crate::space::data_dir().join("real-talk.json");
    if !path.exists() {
        return;
    }
    let mut app = Harness::builder().with_size([1360.0, 800.0]).with_pixels_per_point(1.25).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    let canvas = app.state_mut().canvas();
    canvas.name = "Claude and Codex talk".into();
    for (at, card) in canvas.cards.iter_mut().enumerate() {
        card.parts.retain(|part| !matches!(part, Part::Tool { title, .. } if title == "ToolSearch" || title.to_lowercase().ends_with("team chat")));
        (card.x, card.y, card.w, card.h) = (at as f32 * 540.0, 0.0, 460.0, 600.0);
    }
    (canvas.center, canvas.zoom) = ((500.0, 300.0), 1.0);
    save(&mut app, "real talk.png");
}

#[test]
#[ignore = "drags the scroll bar of a long chat with a made-up mouse, and draws it"]
fn the_scroll_bar_can_be_dragged() {
    use eframe::egui::{Event, PointerButton, pos2};
    for solo in [false, true] {
        let path = crate::space::data_dir().join("bar-test.json");
        let _ = std::fs::remove_file(&path);
        let mut app = Harness::builder().with_size([1400.0, 900.0]).with_pixels_per_point(1.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
        example(app.state_mut());
        app.state_mut().saved.wall_done = true;
        let state = app.state_mut();
        let id = state.number();
        state.saved.canvases.push(crate::space::Canvas { id, name: "Long".into(), zoom: 1.0, solo, ..Default::default() });
        state.open_tab(id);
        let chat = state.add(Kind::Chat, "claude", pos2(0.0, 0.0));
        let card = state.card(chat).unwrap();
        for at in 0..40 {
            card.parts.push(Part::You { text: format!("Question {at}"), images: Vec::new(), at: 1 });
            card.parts.push(Part::Said(format!("Answer {at}. {}", "Some words that fill the line. ".repeat(3 + at * 7 % 25))));
        }
        state.canvas().center = (0.0, 0.0);
        app.run_steps(20);
        let (right, top, bottom) = app.state().seen_bar();
        println!("solo {solo}: bar at x {right}, {top} to {bottom}, offset {}", app.state().seen_offset());
        save(&mut app, &format!("bar {solo} end.png"));
        let mut go = |app: &mut Harness<'_, Velora>, x: f32, y: f32, down: Option<bool>| {
            app.event(Event::PointerMoved(pos2(x, y)));
            if let Some(pressed) = down {
                app.event(Event::PointerButton { pos: pos2(x, y), button: PointerButton::Primary, pressed, modifiers: Default::default() });
            }
            app.run_steps(3);
        };
        let x = right - 4.0;
        go(&mut app, x, bottom - 12.0, None);
        app.run_steps(20);
        save(&mut app, &format!("bar {solo} hover.png"));
        let mut all = vec![app.state().seen_offset()];
        go(&mut app, x, bottom - 12.0, Some(true));
        for part in 1..=6 {
            go(&mut app, x, bottom - 12.0 - (bottom - top) * 0.1 * part as f32, None);
            all.push(app.state().seen_offset());
        }
        // The hand slips off the chat.
        for part in 7..=9 {
            go(&mut app, x + 90.0, bottom - 12.0 - (bottom - top) * 0.1 * part as f32, None);
            all.push(app.state().seen_offset());
        }
        go(&mut app, x + 90.0, top + 30.0, Some(false));
        println!("solo {solo}: {all:?}");
        save(&mut app, &format!("bar {solo} up.png"));
        let dragged = app.state().seen_offset();
        assert!(dragged < all[0] * 0.2, "the bar follows the mouse, also when the hand slips off");
        // The wheel, in a big chat also beside the words.
        let turn = |app: &mut Harness<'_, Velora>, x: f32, much: f32| {
            app.event(Event::PointerMoved(pos2(x, (top + bottom) / 2.0)));
            app.run_steps(2);
            app.event(Event::MouseWheel { unit: eframe::egui::MouseWheelUnit::Point, delta: eframe::egui::vec2(0.0, much), phase: eframe::egui::TouchPhase::Move, source: eframe::egui::MouseWheelSource::Wheel, modifiers: Default::default() });
            app.run_steps(40);
            app.state().seen_offset()
        };
        let x = if solo { 300.0 } else { right - 200.0 };
        let down = turn(&mut app, x, -500.0);
        assert!((down - dragged - 500.0).abs() < 5.0, "down: {dragged} to {down}");
        // While an answer comes in, you stay where you read. At the end it goes on with the new words.
        let grow = |app: &mut Harness<'_, Velora>| {
            app.state_mut().card(chat).unwrap().live.since = Some(std::time::Instant::now());
            for _ in 0..5 {
                app.state_mut().card(chat).unwrap().parts.push(Part::Said("New words. ".repeat(60)));
                app.run_steps(3);
            }
            app.state().seen_offset()
        };
        assert!((grow(&mut app) - down).abs() < 1.0, "it stays while new words come");
        let end = turn(&mut app, x, -90_000.0);
        assert!(end > all[0] && grow(&mut app) > end + 100.0, "at the end it follows");
    }
}

#[test]
#[ignore = "turns a made-up wheel over a note, a list, a live card and a results card"]
fn every_card_scrolls() {
    use eframe::egui::{Event, MouseWheelSource, MouseWheelUnit, TouchPhase, pos2, vec2};
    let path = crate::space::data_dir().join("scroll-test.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Harness::builder().with_size([1400.0, 900.0]).with_pixels_per_point(1.0).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    example(app.state_mut());
    app.state_mut().saved.wall_done = true;
    let many = |start: &str| (0..90).map(|at| format!("{start}Line number {at}")).collect::<Vec<_>>().join("\n");
    let blocks = (0..60).map(|at| serde_json::json!({"kind": "text", "text": format!("Line number {at}")})).collect::<Vec<_>>();
    for (name, kind, key, words) in [("note", Kind::Note, "", many("")), ("list", Kind::Widget, "list", many("- ")), ("live", Kind::Widget, crate::live::KEY, serde_json::json!({"blocks": blocks}).to_string()), ("results", Kind::Widget, crate::media::KEY, String::new())] {
        let state = app.state_mut();
        let id = state.number();
        state.saved.canvases.push(crate::space::Canvas { id, name: name.into(), zoom: 1.0, ..Default::default() });
        state.open_tab(id);
        let card = state.add(kind, key, pos2(0.0, 0.0));
        state.card(card).unwrap().text = words;
        if name == "results" {
            let chat = state.add(Kind::Chat, "claude", pos2(3000.0, 0.0));
            state.card(chat).unwrap().parts.push(Part::Said(many("").replace('\n', "\n\n")));
            state.canvas().wire(chat, card);
        }
        let middle = state.card(card).unwrap().rect().center();
        state.canvas().center = (middle.x, middle.y);
        app.run_steps(90);
        app.event(Event::PointerMoved(app.ctx.content_rect().center() + vec2(130.0, 10.0)));
        app.run_steps(30);
        let look = |app: &mut Harness<'_, Velora>| app.render().unwrap();
        let before = look(&mut app);
        let mut turn = |lines: f32| {
            for _ in 0..4 {
                app.event(Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, lines), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: Default::default() });
                app.run_steps(5);
            }
            app.run_steps(60);
            (look(&mut app), app.state_mut().canvas().zoom)
        };
        let ((down, zoom), (up, _)) = (turn(-2.0), turn(9.0));
        let other = |a: &image::RgbaImage, b: &image::RgbaImage| a.enumerate_pixels().filter(|(x, y, p)| (550..850).contains(x) && (330..570).contains(y) && p.0[0].abs_diff(b.get_pixel(*x, *y).0[0]) > 40).count();
        println!("{name}: down {}, back up {}, zoom {zoom}", other(&before, &down), other(&before, &up));
        down.save(format!("target/pictures/scroll {name}.png")).unwrap();
        assert!(other(&before, &down) > 100, "{name}: the words move");
        assert!(other(&before, &up) < 60, "{name}: and come back");
        assert_eq!(zoom, 1.0, "{name}: the canvas stays");
    }
}

#[test]
#[ignore = "turns a made-up wheel over a long chat, near and far away"]
fn the_wheel_does_one_thing() {
    use eframe::egui::{Event, Modifiers, MouseWheelUnit, TouchPhase, pos2, vec2};
    let path = crate::space::data_dir().join("wheel-test.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Harness::builder().with_size([1400.0, 900.0]).with_pixels_per_point(1.0).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    example(app.state_mut());
    app.state_mut().saved.wall_done = true;
    let state = app.state_mut();
    let id = state.number();
    state.saved.canvases.push(crate::space::Canvas { id, name: "Long".into(), zoom: 1.0, ..Default::default() });
    state.open_tab(id);
    let chat = state.add(Kind::Chat, "claude", pos2(0.0, 0.0));
    let card = state.card(chat).unwrap();
    for at in 0..40 {
        card.parts.push(Part::You { text: format!("Question {at}"), images: Vec::new(), at: 1 });
        card.parts.push(Part::Said(format!("Answer {at}. {}", "Some words that fill the line. ".repeat(3 + at * 7 % 25))));
    }
    let middle = card.rect().center();
    state.canvas().center = (middle.x, middle.y);
    app.run_steps(60);
    let spot = {
        let (right, top, bottom) = app.state().seen_bar();
        pos2(right - 150.0, (top + bottom) / 2.0)
    };
    // One turn of the wheel in several clicks, like a hand does it. Says whether the zoom and the words moved.
    let turn = |app: &mut Harness<'_, Velora>, clicks: usize, lines: f32, modifiers: Modifiers| {
        let before = (app.state_mut().canvas().zoom, app.state().seen_offset());
        app.event(Event::PointerMoved(spot));
        for _ in 0..clicks {
            app.event_modifiers(Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, lines), phase: TouchPhase::Move, source: eframe::egui::MouseWheelSource::Wheel, modifiers }, modifiers);
            app.run_steps(5);
        }
        app.run_steps(60);
        let after = (app.state_mut().canvas().zoom, app.state().seen_offset());
        println!("{clicks} x {lines}: zoom {} to {}, words {} to {}, to the end {}", before.0, after.0, before.1, after.1, app.state().seen_left());
        (before, after)
    };
    let ctrl = Modifiers::COMMAND | Modifiers::CTRL;
    println!("far away and back, Ctrl");
    turn(&mut app, 8, -1.0, ctrl);
    turn(&mut app, 8, 1.0, ctrl);
    let mut ends = vec![app.state().seen_left()];
    println!("far away, then near without Ctrl");
    turn(&mut app, 12, -1.0, ctrl);
    turn(&mut app, 12, 1.0, Modifiers::NONE);
    ends.push(app.state().seen_left());
    assert!(ends.iter().all(|left| left.abs() < 2.0), "the chat stays at its newest words: {ends:?}");
    app.state_mut().canvas().zoom = 1.0;
    app.run_steps(60);
    let (from, to) = turn(&mut app, 3, 1.0, Modifiers::NONE);
    assert!(from.0 == to.0 && to.1 < from.1 - 50.0, "up, and only that");
    let (from, to) = turn(&mut app, 1, -1.0, Modifiers::NONE);
    assert!(from.0 == to.0 && to.1 > from.1 + 10.0, "down, and only that");
    // Where you read, it stays too.
    let share = |app: &Harness<'_, Velora>| app.state().seen_left() / app.state().seen_offset();
    let read = share(&app);
    turn(&mut app, 5, -1.0, ctrl);
    turn(&mut app, 5, 1.0, ctrl);
    assert!((share(&app) - read).abs() < 0.02, "{read} to {}", share(&app));
}

#[test]
#[ignore = "draws the team window, a team and the panel for skills"]
fn team_and_store_pictures() {
    use eframe::egui::{Event, pos2};
    let path = crate::space::data_dir().join("team-pictures.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Harness::builder().with_size([1400.0, 860.0]).with_pixels_per_point(1.25).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    example(app.state_mut());
    app.state_mut().saved.wall_done = true;
    let state = app.state_mut();
    let id = state.number();
    state.saved.canvases.push(crate::space::Canvas { id, name: "Snake game".into(), zoom: 1.0, ..Default::default() });
    state.open_tab(id);
    app.run_steps(20);
    save(&mut app, "team empty.png");
    app.get_by_label("Start a team").click();
    app.run_steps(20);
    app.state_mut().team.as_mut().unwrap().words = "Make a small snake game that runs in the browser".into();
    app.state_mut().team.as_mut().unwrap().folder = "/projects/snake".into();
    app.run_steps(20);
    save(&mut app, "team window.png");
    for plan in 0..3 {
        let mut team = app.state_mut().team.take().unwrap_or_default();
        team.plan = plan;
        let ids = app.state_mut().make_team(&team);
        app.state_mut().start_flow(ids[0]);
        app.state_mut().card(ids[0]).unwrap().live.since = Some(std::time::Instant::now());
        app.state_mut().card(ids[0]).unwrap().parts = vec![self::you("Make a small snake game that runs in the browser"), Part::Said("I'm starting with the board and the snake.".into())];
        app.run_steps(90);
        save(&mut app, &format!("team {plan}.png"));
        app.state_mut().card(ids[0]).unwrap().live.since = None;
        for card in app.state_mut().canvas().cards.iter().map(|card| card.id).collect::<Vec<_>>() {
            app.state_mut().canvas().remove(card);
        }
        app.state_mut().team = Some(team);
    }
    app.state_mut().team = None;
    let entry = |name: &str, by: &str, about: &str| crate::addons::Entry { name: name.into(), by: by.into(), about: about.into(), repo: "example/skills".into(), rev: "main".into(), verified: true, ..Default::default() };
    app.state_mut().store.verified = Some(Ok(vec![entry("Code review", "Somebody, in Anthropic's list", "Several agents look at your change and say what is wrong."), entry("docx", "Anthropic", "Create, read and change Word documents, with comments."), entry("frontend-design", "Anthropic", "Guidance for interfaces that look distinctive and are ready for real use."), entry("playwright", "OpenAI", "Drive a real browser.")]));
    app.state_mut().toggle_store();
    app.state_mut().store.tab = 1;
    app.run_steps(40);
    save(&mut app, "store claude.png");
    let tool = crate::addons::Entry { server: Some(crate::ai::Server { name: "polls".into(), command: String::new(), args: Vec::new(), url: "https://example.com/mcp".into() }), ..entry("Meeting polls", "com.example", "Make polls and compare time zones.") };
    app.state_mut().store.extensions = Some(Ok(vec![crate::addons::Entry { verified: false, ..tool }]));
    app.state_mut().store.tab = 4;
    app.run_steps(40);
    save(&mut app, "store extensions.png");
    app.get_by_label("Meeting polls").click();
    app.run_steps(20);
    save(&mut app, "store inside.png");
    let gear = app.get_by_label("Settings (Ctrl+,)").rect().center();
    app.event(Event::PointerMoved(pos2(gear.x, gear.y)));
    app.run_steps(6);
    save(&mut app, "gear turning.png");
}

#[test]
#[ignore = "draws a wire that connects, step by step"]
fn connect_pictures() {
    let path = crate::space::data_dir().join("connect-pictures.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Harness::builder().with_size([1400.0, 860.0]).with_pixels_per_point(1.25).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    example(app.state_mut());
    app.state_mut().saved.wall_done = true;
    let state = app.state_mut();
    let id = state.number();
    state.saved.canvases.push(crate::space::Canvas { id, name: "Snake game".into(), zoom: 1.0, ..Default::default() });
    state.open_tab(id);
    let a = state.add(Kind::Chat, "claude", eframe::egui::pos2(-420.0, 0.0));
    let b = state.add(Kind::Chat, "codex", eframe::egui::pos2(420.0, 0.0));
    state.see_all = true;
    app.run_steps(60);
    app.state_mut().canvas().connect(a, b);
    let mut done = 0;
    for (name, steps) in [("1", 4), ("2", 12), ("3", 20), ("4", 50)] {
        app.run_steps(steps - done);
        done = steps;
        save(&mut app, &format!("connect {name}.png"));
    }
}

#[test]
#[ignore = "right-clicks wires with a made-up mouse, and draws their menu"]
fn wire_menu_pictures() {
    use eframe::egui::{Event, PointerButton, Pos2, pos2};
    let path = crate::space::data_dir().join("wire-pictures.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Harness::builder().with_size([1400.0, 860.0]).with_pixels_per_point(1.25).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    example(app.state_mut());
    app.state_mut().saved.wall_done = true;
    let state = app.state_mut();
    let id = state.number();
    state.saved.canvases.push(crate::space::Canvas { id, name: "Snake game".into(), zoom: 1.0, ..Default::default() });
    state.open_tab(id);
    let a = state.add(Kind::Chat, "claude", pos2(-420.0, 0.0));
    let b = state.add(Kind::Chat, "codex", pos2(420.0, 0.0));
    state.canvas().connect(a, b);
    state.see_all = true;
    app.run_steps(60);
    let right = |app: &mut Harness<Velora>, pos: Pos2| {
        app.event(Event::PointerMoved(pos));
        app.run_steps(2);
        for pressed in [true, false] {
            app.event(Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Default::default() });
            app.step();
        }
        app.run_steps(4);
    };
    let way = app.state_mut().way_of(a, b);
    let middle = way[way.len() / 2];
    right(&mut app, middle);
    assert!(app.state().wire_menu.is_some() && app.query_by_label("Disconnect").is_some(), "the menu of the wire is open");
    app.query_by_label("Colour 3").unwrap().click();
    app.run_steps(3);
    app.query_by_label("Thick").unwrap().click();
    app.run_steps(3);
    let mut look = app.state_mut().canvas().wire_look(a, b);
    assert_eq!((look.tint, look.thick), (3, 2));
    look.name = "Checks the sounds".into();
    app.state_mut().canvas().looks = vec![look];
    save(&mut app, "wire 1.png");
    app.query_by_label("Send each answer on").unwrap().click();
    app.run_steps(60);
    assert_eq!(app.state_mut().canvas().flows.len(), 1);
    save(&mut app, "wire 2.png");
    app.query_by_label("Turn it around").unwrap().click();
    app.run_steps(4);
    assert_eq!((app.state_mut().canvas().flows[0].from, app.state().wire_menu.is_some()), (b, true));
    app.query_by_label("Disconnect").unwrap().click();
    app.run_steps(4);
    assert!(app.state_mut().canvas().flows.is_empty() && app.state().wire_menu.is_none() && app.state_mut().canvas().looks.is_empty());
    // The same for a checkpoint between the two.
    let point = app.state_mut().add(Kind::Point, "", pos2(-40.0, 0.0));
    let card = app.state_mut().canvas().card_mut(point).unwrap();
    (card.name, card.text, card.live.point_new) = ("Better idea".into(), "Pick the better idea and build it".into(), false);
    card.parts = vec![crate::space::Part::Letter { from: "Codex".into(), to: String::new(), text: "Two snakes it is.".into() }];
    app.state_mut().canvas().wire(a, point);
    app.state_mut().canvas().wire(point, b);
    app.run_steps(60);
    let spot = app.state_mut().canvas().card(point).unwrap().rect().center();
    let spot = app.state_mut().on_screen(spot);
    right(&mut app, spot);
    assert!(app.state().point_menu.is_some() && app.state().wire_menu.is_none());
    app.query_by_label("Colour 5").unwrap().click();
    app.run_steps(3);
    save(&mut app, "checkpoint menu.png");
    app.query_by_label("Change what has to be done").unwrap().click();
    app.run_steps(10);
    assert!(app.state().point_menu.is_none() && app.query_by_label("What has to be done?").is_some(), "its window opens and stays");
    save(&mut app, "checkpoint window.png");
    app.event(Event::Key { key: eframe::egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
    app.run_steps(4);
    right(&mut app, spot);
    app.query_by_label("Disconnect all wires").unwrap().click();
    app.run_steps(4);
    assert!(app.state_mut().canvas().flows.is_empty() && app.state_mut().canvas().is_point(point));
    app.state_mut().canvas().remove(point);
    // Next to a wire the usual menu opens.
    right(&mut app, middle + eframe::egui::vec2(0.0, 90.0));
    assert!(app.state().wire_menu.is_none());
}

#[test]
#[ignore = "draws pictures of live cards and of a window that is split"]
fn live_pictures() {
    use serde_json::json;
    let path = crate::space::data_dir().join("live-pictures.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Harness::builder().with_size([1600.0, 960.0]).with_pixels_per_point(1.0).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    let ctx = app.ctx.clone();
    example(app.state_mut());
    app.state_mut().saved.wall_done = true;
    let state = app.state_mut();
    let id = state.number();
    state.saved.canvases.push(crate::space::Canvas { id, name: "Shop".into(), zoom: 1.0, ..Default::default() });
    state.open_tab(id);
    let chat = state.add(Kind::Chat, "claude", eframe::egui::pos2(0.0, 0.0));
    let card = state.card(chat).unwrap();
    (card.name, card.folder) = ("Faster shop".into(), PathBuf::from("/projects/shop"));
    card.parts.push(Part::You { text: "Make the shop faster, and show me the progress on a live card.".into(), images: Vec::new(), at: chrono::Utc::now().timestamp() });
    card.parts.push(Part::Said("I measure each page first. The card next to this chat shows how far I am.".into()));
    let first = json!([{"kind": "progress", "title": "Pages done", "value": 2, "max": 8}]);
    state.live_card(chat, &json!({"title": "Faster shop", "blocks": first}));
    let blocks = json!([
        {"kind": "progress", "title": "Pages done", "value": 5, "max": 8},
        {"kind": "number", "title": "Start page", "value": 412, "unit": "ms", "text": "was 1,380 ms"},
        {"kind": "number", "title": "Tests", "value": 128, "text": "all pass"},
        {"kind": "line", "title": "Loading time", "unit": "ms", "labels": ["1st try", "2nd", "3rd", "4th", "5th", "6th try"], "values": [1380, 1210, 1240, 760, 520, 412]},
        {"kind": "list", "title": "Still to do", "items": [{"text": "Smaller pictures", "done": true}, {"text": "Search page", "done": false}]}]);
    assert_eq!(state.live_card(chat, &json!({"title": "Faster shop", "blocks": blocks})), "Updated.");
    let table = json!([
        {"kind": "bars", "title": "Slowest pages", "unit": "ms", "labels": ["Search", "Checkout", "Product", "Start page"], "values": [1890, 1240, 655, 412]},
        {"kind": "table", "title": "What changed", "columns": ["Page", "Before", "After"], "rows": [["Start page", "1,380 ms", "412 ms"], ["Product", "990 ms", "655 ms"], ["Cart", "720 ms", "540 ms"]]},
        {"kind": "text", "text": "The search page is next: it loads all 900 products at once."}]);
    assert!(state.live_card(chat, &json!({"title": "Pages", "blocks": table})).contains("The user sees it"));
    state.see_all = true;
    app.run_steps(80);
    save(&mut app, "live cards.png");
    // The same chat fills the window: its agents and cards come with it.
    let state = app.state_mut();
    state.focus = None;
    let second = state.canvas().cards.iter().filter(|card| card.ai == crate::live::KEY).map(|card| card.id).last().unwrap();
    state.canvas().remove(second);
    state.canvas().solo = true;
    app.run_steps(40);
    save(&mut app, "split 2.png");
    let state = app.state_mut();
    for (name, task) in [("Tests for the search", "Write tests for the search page."), ("Look at the pictures", "Find pictures that are too big.")] {
        let id = state.number();
        let mut agent = crate::space::Card { id, kind: Kind::Agent, name: name.into(), ai: "claude".into(), parent: chat, task: task.into(), step: Step::Doing, ..Default::default() };
        agent.parts.push(Part::Said("I read the folder first.".into()));
        state.canvas().cards.push(agent);
    }
    state.start_helper(chat, "codex", "Docs for the shop", "Describe the shop in docs/shop.md.", &ctx);
    assert!(state.canvas().solo && state.panes().len() == 5);
    app.run_steps(40);
    save(&mut app, "split 5.png");
    app.state_mut().canvas().cards.retain(|card| card.id == chat);
    app.run_steps(40);
    app.state_mut().add_beside(chat, "codex");
    app.run_steps(40);
    save(&mut app, "split chats.png");
    let state = app.state_mut();
    let others: Vec<u64> = state.saved.canvases[0].cards.iter().filter(|card| card.kind == Kind::Chat).map(|card| card.id).collect();
    state.tell(others[1], "Has answered");
    state.tell(others[0], "Needs a yes from you");
    app.run_steps(30);
    save(&mut app, "news dot.png");
    app.query_by_label("You").unwrap().click();
    app.run_steps(20);
    save(&mut app, "news list.png");
    app.event(eframe::egui::Event::Key { key: eframe::egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
    app.run_steps(20);
    assert_eq!(app.state_mut().new_news(), 0, "seen once the list is closed");
    assert!(app.query_by_label("Show them on a canvas").is_some());
}

#[test]
#[ignore = "draws the loading screen, picture by picture"]
fn loading_pictures() {
    let path = crate::space::data_dir().join("loading-pictures.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Harness::builder().with_size([1200.0, 720.0]).with_pixels_per_point(1.0).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    example(app.state_mut());
    app.state_mut().saved.wall_done = true;
    for at in 0..63 {
        app.state_mut().splash = Some(at as f32 / 63.0);
        app.run_steps(2);
        save(&mut app, &format!("load/{at:02}.png"));
    }
}

#[test]
#[ignore = "draws the card for a free Claude account, and uses it"]
fn free_pictures() {
    let path = crate::space::data_dir().join("free-pictures.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Harness::builder().with_size([1200.0, 720.0]).with_pixels_per_point(1.0).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
    example(app.state_mut());
    let state = app.state_mut();
    state.saved.wall_done = true;
    let id = state.number();
    state.saved.canvases.push(crate::space::Canvas { id, name: "Free".into(), zoom: 1.0, ..Default::default() });
    state.open_tab(id);
    let empty = state.add(Kind::Widget, crate::free::KEY, eframe::egui::pos2(0.0, 0.0));
    let card = state.add(Kind::Widget, crate::free::KEY, eframe::egui::pos2(440.0, 0.0));
    state.see_all = true;
    app.run_steps(60);
    let box_ = eframe::egui::Id::unique(("claude app", card));
    app.ctx.data_mut(|data| data.insert_temp(box_, "Give me three names for a snake game".to_string()));
    app.run_steps(3);
    let button = app.get_all_by_label("Open in Claude app").last().unwrap();
    button.click();
    app.run_steps(5);
    app.get_all_by_label("Paste the answer").last().unwrap().click();
    app.run_steps(3);
    app.input_mut().events.push(eframe::egui::Event::Paste("1. Slither Rush\n2. Noodle\n3. Tail Chaser".into()));
    app.run_steps(40);
    let text = |app: &mut Harness<Velora>, id| app.state_mut().card(id).unwrap().text.clone();
    let now = text(&mut app, card);
    assert!(now.contains("three names") && now.contains("Noodle"), "{now}");
    assert_eq!(text(&mut app, empty), "", "the other card got nothing");
    save(&mut app, "free claude.png");
}

/// `ONLY=versions` and so on: the pictures of what is new in 2.4 and 2.5.
#[test]
#[ignore = "draws pictures"]
fn new_pictures() {
    let want = |name: &str| std::env::var("ONLY").map_or(true, |only| only == name);
    let path = crate::space::data_dir().join("new-pictures.json");
    let stage = || {
        let _ = std::fs::remove_file(&path);
        let mut app = Harness::builder().with_size([1400.0, 860.0]).with_pixels_per_point(if std::env::var("CLIP").is_ok() { 2.0 } else { 1.25 }).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
        example(app.state_mut());
        app.state_mut().saved.wall_done = true;
        app.run_steps(20);
        app
    };
    let find = |app: &Harness<Velora>, ai: &str| app.state().saved.canvases[0].cards.iter().find(|card| card.ai == ai && card.kind == Kind::Chat).unwrap().id;
    // Coming back, another AI, and the best answer.
    if want("round7") {
        use crate::away::{Row, What};
        let mut app = stage();
        app.state_mut().picked = None;
        app.state_mut().see_all = true;
        app.run_steps(60);
        let (claude, codex) = (find(&app, "claude"), find(&app, "codex"));
        let row = |card, name: &str, what, words: &str| Row { card, name: name.into(), ai: "claude".into(), what, words: words.into() };
        app.state_mut().away.open = Some((47 * 60, vec![
            row(claude, "Snake game", What::Needs, "Wants a yes: Run cargo add rand"),
            row(codex, "Tests", What::Stopped, "The folder isn't there. Pick another one at the top right of this chat."),
            row(claude, "Website", What::Works, "Still working: Edit index.html"),
            row(codex, "Score list", What::Done, "The score list is saved now and comes back when you open the game again. (3 files changed)"),
        ]));
        app.run_steps(20);
        save(&mut app, "away.png");
        app.state_mut().away.open = None;
        app.state_mut().offer = Some(crate::change::Offer { card: claude, to: "codex".into(), words: "Claude has used 93% of its limit (current session). Codex can go on with this chat.".into() });
        app.run_steps(20);
        save(&mut app, "offer.png");
        app.state_mut().offer = None;
        app.state_mut().changing = Some((claude, crate::change::To::Ai("codex".into())));
        app.run_steps(20);
        save(&mut app, "change.png");
        app.state_mut().changing = None;
        let question = "Give my snake game a name, and say in two lines why.";
        for (id, said) in [(claude, "## Slither Rush\n\nIt says what the game feels like: **fast**, and a bit dangerous.\n\n- short, so it fits on an icon\n- easy to say out loud"), (codex, "**Coil**\n\nOne word, easy to remember. The snake coils around itself when it gets long, and that is also how you lose.")] {
            let from = app.state_mut().card(id).unwrap().parts.len();
            app.state_mut().card(id).unwrap().live.since = None;
            app.state_mut().card(id).unwrap().parts.extend([you(question), Part::Said(said.into()), Part::Done { seconds: 9, at: 0, files: 0 }]);
            let canvas = app.state_mut().canvas().id;
            app.state_mut().saved.best.get_or_insert(crate::best::Best { canvas, words: question.into(), ..Default::default() }).chats.push((id, from, id == codex));
        }
        app.run_steps(20);
        save(&mut app, "best row.png");
        app.state_mut().saved.best.as_mut().unwrap().open = true;
        app.run_steps(20);
        save(&mut app, "best.png");
        app.state_mut().saved.best = None;
    }
    if want("draw") {
        use crate::draw::{Mark, Pen, Tool};
        use eframe::egui::pos2;
        let mut app = stage();
        app.state_mut().picked = None;
        app.state_mut().see_all = true;
        app.run_steps(60);
        let codex = find(&app, "codex");
        let rect = app.state_mut().card(codex).unwrap().rect();
        let hand = |points: Vec<(f32, f32)>, tint| Mark { tool: Tool::Pen, points, tint, thick: 5.0 };
        let shape = |tool, from: (f32, f32), to: (f32, f32), tint| Mark { tool, points: vec![from, to], tint, thick: 5.0 };
        let (x, y) = (rect.left() - 60.0, rect.bottom() + 130.0);
        let wave: Vec<(f32, f32)> = (0..90).map(|i| i as f32 / 89.0).map(|t| (x - 560.0 + t * 300.0, y + 175.0 + (t * 14.0).sin() * 34.0)).collect();
        app.state_mut().canvas().marks = vec![
            shape(Tool::Box, (x - 640.0, y), (x - 160.0, y + 340.0), 0),
            hand(wave, 2),
            shape(Tool::Circle, (x - 250.0, y + 80.0), (x - 200.0, y + 130.0), 6),
            shape(Tool::Arrow, (x - 330.0, y + 440.0), (x - 400.0, y + 225.0), 1),
            shape(Tool::Circle, (rect.left() - 26.0, rect.top() - 30.0), (rect.right() + 26.0, rect.top() + 190.0), 1),
        ];
        app.state_mut().pen = Some(Pen { tint: 2, ..Default::default() });
        app.state_mut().see_all = true;
        app.run_steps(60);
        save(&mut app, "draw.png");
        app.state_mut().send_drawing(Ok(codex));
        app.run_steps(60);
        save(&mut app, "draw sent.png");
        let path = app.state_mut().card(codex).unwrap().live.images.last().unwrap().clone();
        std::fs::copy(path, "target/pictures/draw picture.png").unwrap();
        // A real stroke with the mouse.
        app.state_mut().canvas().marks.clear();
        app.state_mut().pen = Some(Pen::default());
        app.state_mut().see_all = true;
        app.run_steps(60);
        use eframe::egui::{Event, Modifiers, PointerButton};
        let press = |app: &mut Harness<'_, Velora>, pos, pressed| app.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        app.event(Event::PointerMoved(pos2(700.0, 300.0)));
        app.run_steps(2);
        press(&mut app, pos2(700.0, 300.0), true);
        app.run_steps(2);
        for i in 0..20 {
            app.event(Event::PointerMoved(pos2(700.0 + i as f32 * 8.0, 300.0 + i as f32 * 3.0)));
            app.run_steps(1);
        }
        let before = app.state_mut().card(codex).unwrap().rect();
        press(&mut app, pos2(852.0, 357.0), false);
        app.run_steps(3);
        assert_eq!(app.state_mut().canvas().marks.len(), 1);
        assert!(app.state_mut().canvas().marks[0].points.len() > 10);
        assert_eq!(app.state_mut().card(codex).unwrap().rect(), before, "nothing under the pen moves");
        app.state_mut().undo_move(true);
        assert!(app.state_mut().canvas().marks.is_empty(), "undo takes the stroke back");
    }
    if want("times") {
        use eframe::egui::pos2;
        let mut app = stage();
        let claude = find(&app, "claude");
        app.state_mut().canvas().cards.retain(|card| card.id == claude);
        let at = app.state_mut().card(claude).unwrap().rect();
        let one = app.state_mut().add(Kind::Widget, "countdown", pos2(at.right() + 200.0, at.top() + 95.0));
        let two = app.state_mut().add(Kind::Widget, "countdown", pos2(at.right() + 200.0, at.top() + 310.0));
        let list = app.state_mut().add(Kind::Widget, "list", pos2(at.right() + 520.0, at.top() + 150.0));
        app.state_mut().card(list).unwrap().text = "x Snake moves\n- Add the sounds".into();
        app.state_mut().card(one).unwrap().task = "5400,600".into();
        app.state_mut().card(two).unwrap().text = (chrono::Utc::now().timestamp() + 5400).to_string();
        app.state_mut().canvas().wire(claude, list);
        let (plan, _) = app.state_mut().widget_plan(claude, "To-do list", "add", "High score on the wall\nA slower first level").unwrap();
        let card = app.state_mut().card(claude).unwrap();
        card.live.approvals = [crate::ai::Approval { id: "velora:1".into(), tool: "Widget".into(), input: plan, ..Default::default() }].into();
        app.state_mut().see_all = true;
        app.run_steps(60);
        save(&mut app, "times.png");
    }
    // Petting the logo, the right panel, and a photo with the panel's lists.
    if want("pet") {
        let mut app = Harness::builder().with_size([720.0, 260.0]).with_pixels_per_point(2.0).wgpu().build_ui(|ui| {
            use eframe::egui::{Rect, Vec2, pos2};
            ui.painter().rect_filled(ui.max_rect().expand(20.0), 0.0, crate::look::now().side);
            crate::look::logo(ui.painter(), Rect::from_center_size(pos2(80.0, 120.0), Vec2::splat(90.0)));
            for (i, since) in [0.15, 0.6, 1.3, 2.0].into_iter().enumerate() {
                for draw in [crate::look::petted, crate::look::hearts] { draw(ui.painter(), Rect::from_center_size(pos2(220.0 + i as f32 * 140.0, 120.0), Vec2::splat(90.0)), since); }
                for draw in [crate::look::petted, crate::look::hearts] { draw(ui.painter(), Rect::from_center_size(pos2(220.0 + i as f32 * 140.0, 225.0), Vec2::splat(20.0)), since); }
            }
        });
        app.run_steps(2);
        app.render().unwrap().save("target/pictures/pet.png").unwrap();
        let mut app = Harness::builder().with_size([300.0, 300.0]).with_step_dt(0.04).wgpu().build_ui(|ui| {
            use eframe::egui::{Rect, Vec2};
            ui.painter().rect_filled(ui.max_rect().expand(20.0), 0.0, crate::look::now().side);
            let time = ui.input(|input| input.time) as f32;
            let rect = Rect::from_center_size(ui.max_rect().center(), Vec2::splat(140.0));
            if !(0.4..3.2).contains(&time) { crate::look::logo(ui.painter(), rect) } else { crate::look::petted(ui.painter(), rect, time - 0.4); crate::look::hearts(ui.painter(), rect, time - 0.4); }
        });
        std::fs::create_dir_all("target/pictures/pet").unwrap();
        for n in 0..90 {
            app.run_steps(1);
            app.render().unwrap().save(format!("target/pictures/pet/{n:02}.png")).unwrap();
        }
    }
    if want("wires") {
        let mut app = stage();
        let (claude, codex) = (find(&app, "claude"), find(&app, "codex"));
        app.state_mut().canvas().cards.retain(|card| card.id == claude || card.id == codex);
        app.state_mut().canvas().links = vec![(claude, codex)];
        for (id, x) in [(claude, 0.0), (codex, 900.0)] {
            let card = app.state_mut().card(id).unwrap();
            (card.live.since, card.live.approvals, card.live.queue) = (None, Default::default(), Default::default());
            (card.x, card.y, card.w, card.h) = (x, 0.0, 420.0, 440.0);
        }
        let clock = app.state_mut().add(Kind::Widget, "clock", eframe::egui::pos2(660.0, 640.0));
        app.state_mut().see_all = true;
        std::fs::create_dir_all("target/pictures/wires").unwrap();
        app.run_steps(150);
        for n in 0..150 {
            let t = n as f32 / 30.0;
            // Codex is pulled up and let go down again, then the clock comes through the wire.
            let up = if t < 0.35 { t / 0.35 } else if t < 1.4 { 1.0 } else if t < 1.75 { 1.0 - (t - 1.4) / 0.35 } else { 0.0 };
            app.state_mut().card(codex).unwrap().y = -260.0 * up;
            let through = ((t - 3.0) / 1.0).clamp(0.0, 1.0);
            app.state_mut().card(clock).unwrap().y = 565.0 - 390.0 * through;
            app.run_steps(2);
            app.render().unwrap().save(format!("target/pictures/wires/{n:03}.png")).unwrap();
        }
    }
    if want("panel") {
        let mut app = stage();
        let claude = find(&app, "claude");
        app.state_mut().canvas().cards.retain(|card| card.id == claude);
        let folder = std::path::PathBuf::from("target/pictures").canonicalize().unwrap();
        let photo = |name: &str| folder.join(name);
        let card = app.state_mut().card(claude).unwrap();
        (card.live.since, card.live.approvals, card.live.queue) = (None, Default::default(), Default::default());
        card.parts = vec![Part::You { text: "Draw a picture for the start page, like this one".into(), images: vec![photo("pet.png")], at: 0 }, Part::Said("Here it is.".into()), Part::Image { path: photo("draw.png"), caption: "The start page".into() }, Part::Done { seconds: 48, at: 0, files: 2 }];
        card.made = ["index.html", "sounds.js", "times.png", "trailer.mp4", "a-very-long-name-that-does-not-fit-in-the-panel-at-all.txt"].map(photo).to_vec();
        let server = |name: &str| crate::space::Connection { server: crate::ai::Server { name: name.into(), command: "npx".into(), args: Vec::new(), url: String::new() }, on: true };
        app.state_mut().saved.servers = vec![server("Blender"), server("Context7")];
        app.state_mut().open_media(claude, &photo("draw.png"));
        app.state_mut().open_media(claude, &photo("times.png"));
        app.state_mut().picked = Some(claude);
        app.state_mut().side = true;
        app.state_mut().see_all = true;
        app.run_steps(20);
        save(&mut app, "panel.png");
    }
    if want("efforts") {
        for (ai, model, row, name) in [("claude", "Sonnet 5.6", "Effort", "effort claude.png"), ("codex", "6 Luna", "Reasoning", "effort codex.png")] {
            let mut app = stage();
            let id = find(&app, ai);
            let card = app.state_mut().card(id).unwrap();
            card.ultra = true;
            card.live.models.iter_mut().for_each(|model| model.efforts = ["low", "medium", "high", "xhigh", "max"].map(String::from).to_vec());
            app.state_mut().canvas().cards.retain(|card| card.id == id);
            app.state_mut().see_all = true;
            app.run_steps(60);
            app.get_by_label(model).click();
            app.run_steps(4);
            app.get_by_label(row).hover();
            app.run_steps(20);
            save(&mut app, name);
        }
    }
    if want("results") {
        let mut app = stage();
        let (claude, codex) = (find(&app, "claude"), find(&app, "codex"));
        app.state_mut().canvas().cards.retain(|card| [claude, codex].contains(&card.id));
        let folder = std::path::PathBuf::from("target/pictures").canonicalize().unwrap();
        let time = chrono::Utc::now().timestamp();
        let card = app.state_mut().card(claude).unwrap();
        (card.live.since, card.live.approvals, card.live.queue) = (None, Default::default(), Default::default());
        card.parts.push(Part::Said("The start page has a **new picture** now, and the snake moves at the same speed on every computer.\n\n- Changed the step in `snake.rs`\n- Drew the start page".into()));
        card.parts.push(Part::Done { seconds: 48, at: time - 150, files: 2 });
        card.made = ["walls.png", "setup.png"].map(|name| folder.join(name)).to_vec();
        card.made.push(std::path::PathBuf::from("src/scene.rs").canonicalize().unwrap());
        let rect = app.state_mut().card(codex).unwrap().rect();
        let empty = app.state_mut().add(Kind::Widget, crate::media::KEY, eframe::egui::pos2(rect.right() + 900.0, rect.center().y));
        let id = app.state_mut().add(Kind::Widget, crate::media::KEY, eframe::egui::pos2(rect.right() + 330.0, rect.center().y));
        for chat in [claude, codex] {
            app.state_mut().canvas().wire(chat, id);
        }
        app.state_mut().picked = Some(id);
        app.state_mut().see_all = true;
        app.run_steps(140);
        save(&mut app, "results.png");
        app.state_mut().canvas().remove(empty);
        app.state_mut().card(id).unwrap().text = String::new();
        app.state_mut().card(claude).unwrap().made.clear();
        app.state_mut().see_all = true;
        app.run_steps(60);
        save(&mut app, "results words.png");
        // The menu to add something: every AI has a sign.
        app.state_mut().add_at = Some((eframe::egui::pos2(500.0, 80.0), eframe::egui::Pos2::ZERO));
        app.run_steps(4);
        app.get_by_label("More AIs").click();
        app.run_steps(10);
        save(&mut app, "all ais.png");
    }
    // `ONLY=video VIDEO=file.mp4 PREVIEW=1`: a video in its card, with the real browser.
    if let (true, Ok(video)) = (std::env::var("ONLY").is_ok_and(|only| only == "video"), std::env::var("VIDEO")) {
        let mut app = stage();
        let claude = find(&app, "claude");
        app.state_mut().canvas().cards.retain(|card| card.id == claude);
        app.state_mut().open_media(claude, std::path::Path::new(&video));
        app.state_mut().canvas().cards.iter_mut().find(|card| card.ai == crate::media::KEY).unwrap().live.runs = true;
        app.state_mut().see_all = true;
        for shot in ["video 1.png", "video 2.png"] {
            for _ in 0..110 {
                app.run_steps(1);
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            save(&mut app, shot);
        }
    }
    // The real browser of this computer, without a window, with a small game that Velora's own test wrote.
    if std::env::var("ONLY").is_ok_and(|only| only == "preview") {
        use eframe::egui::{Event, Key, Modifiers, PointerButton, pos2};
        let site = crate::space::data_dir().join("preview-game");
        let _ = std::fs::remove_dir_all(&site);
        std::fs::create_dir_all(&site).unwrap();
        let page = |title: &str| format!(r##"<!doctype html><meta charset=utf-8><title>Snake</title><style>body{{margin:0;height:100vh;display:grid;place-items:center;background:#10131c;color:#e8ecf5;font:600 22px Segoe UI}}canvas{{border-radius:14px;background:#1a2032}}</style><div><div id=t>{title}</div><br><canvas id=c width=480 height=300></canvas></div><script>
let x=10,y=6,key="none",clicks=0;const g=c.getContext("2d");
function draw(){{g.clearRect(0,0,480,300);g.fillStyle="#ff7a90";g.beginPath();g.arc(360,90,9,0,7);g.fill();for(let i=0;i<7;i++){{g.fillStyle=i?"#5fd38a":"#a6f0c0";g.beginPath();g.roundRect((x-i)*20+1,y*20+1,18,18,6);g.fill()}}t.textContent=`{title} · key ${{key}} · clicks ${{clicks}}`}}
onkeydown=e=>{{key=e.key;if(e.key=="ArrowRight")x++;if(e.key=="ArrowDown")y++;draw()}};onclick=()=>{{clicks++;draw()}};draw()</script>"##);
        std::fs::write(site.join("index.html"), page("Snake")).unwrap();
        let mut app = stage();
        let claude = find(&app, "claude");
        app.state_mut().canvas().cards.retain(|card| card.id == claude);
        let card = app.state_mut().card(claude).unwrap();
        (card.live.since, card.live.approvals, card.live.queue) = (None, Default::default(), Default::default());
        card.parts = vec![you("Make me a snake game in the browser"), tool("Write", "index.html", ""), Part::Said("The game is done. Steer with the arrow keys.".into()), Part::Done { seconds: 48, at: 0, files: 1 }];
        let address = site.join("index.html").display().to_string();
        card.live.page = Some(address.clone());
        app.run_steps(10);
        save(&mut app, "preview offer.png");
        app.state_mut().open_preview(claude, &address);
        app.state_mut().see_all = true;
        let wait = |app: &mut Harness<'_, Velora>, long: f32| for _ in 0..(long * 25.0) as usize {
            app.run_steps(1);
            std::thread::sleep(std::time::Duration::from_millis(40));
        };
        wait(&mut app, 6.0);
        save(&mut app, "preview.png");
        let rect = app.state_mut().canvas().cards.iter().find(|card| card.ai == crate::preview::KEY).unwrap().rect();
        let spot = app.state_mut().on_screen(rect.center());
        app.event(Event::PointerMoved(spot));
        app.run_steps(2);
        for pressed in [true, false] {
            app.event(Event::PointerButton { pos: spot, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            app.run_steps(2);
        }
        for key in [Key::ArrowRight, Key::ArrowRight, Key::ArrowRight, Key::ArrowDown] {
            for pressed in [true, false] {
                app.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
                app.run_steps(2);
            }
        }
        wait(&mut app, 1.0);
        save(&mut app, "preview played.png");
        std::fs::write(site.join("index.html"), page("Snake 2, a faster one")).unwrap();
        wait(&mut app, 2.5);
        save(&mut app, "preview changed.png");
        std::fs::write(site.join("index.html"), "<body style='background:#234;color:#fff'>Broken<script>nothing.here()</script>").unwrap();
        wait(&mut app, 2.5);
        save(&mut app, "preview mistake.png");
        let _ = pos2(0.0, 0.0);
        app.state_mut().canvas().cards.clear();
        app.run_steps(2);
        std::thread::sleep(std::time::Duration::from_secs(4));
        let left = std::fs::read_dir(crate::space::data_dir().join("preview")).map_or(0, |all| all.count());
        assert_eq!(left, 0, "nothing is left of its profile");
    }
    // Every icon while the mouse is on it: each column is a little later.
    if want("icons") {
        use crate::look::Icon::*;
        let all = [Chart, Chat, Canvas, Note, Command, Sidebar, Tasks, Folder, Image, Trash, Keys, Layers, Chip, Clock, Lock, More, Search, Link, Copy, Vault, Pencil, Team, Plug, Tidy, Fit, Grow, Fold, Squares, Send, Help, Cards, Widgets, Tasks, Sand, Who, Timer, Calendar, Bolt, Git, Star, Music, Sun, Pulse, Film, Pet, Pause, Before, After];
        let mut app = Harness::builder().with_size([1240.0, 1240.0]).with_pixels_per_point(1.5).with_step_dt(0.13).wgpu().build_ui(move |ui| {
            let paint = ui.painter();
            paint.rect_filled(ui.max_rect().expand(20.0), 0.0, crate::look::now().back);
            for (i, icon) in all.iter().enumerate() {
                for step in 0..5 {
                    let at = eframe::egui::pos2(36.0 + (i % 5) as f32 * 244.0 + step as f32 * 44.0, 50.0 + (i / 5) as f32 * 120.0);
                    if step == 0 { crate::look::icon(paint, at, 30.0, *icon, crate::look::now().dim) } else { crate::look::icon_at(paint, at, 30.0, *icon, crate::look::now().text, step as f32 * 0.22) }
                }
            }
        });
        app.run_steps(2);
        std::fs::create_dir_all("target/pictures").unwrap();
        app.render().unwrap().save("target/pictures/icons moving.png").unwrap();
        // And as a film, for a moving picture.
        let mut app = Harness::builder().with_size([560.0, 800.0]).with_pixels_per_point(1.0).with_step_dt(0.066).wgpu().build_ui(move |ui| {
            let time = ui.input(|input| input.time) as f32;
            let paint = ui.painter();
            paint.rect_filled(ui.max_rect().expand(20.0), 0.0, crate::look::now().back);
            for (i, icon) in all.iter().enumerate() {
                crate::look::icon_at(paint, eframe::egui::pos2(55.0 + (i % 6) as f32 * 90.0, 48.0 + (i / 6) as f32 * 96.0), 44.0, *icon, crate::look::now().text, time);
            }
        });
        std::fs::create_dir_all("target/pictures/icons").unwrap();
        for n in 0..60 {
            app.run_steps(1);
            app.render().unwrap().save(format!("target/pictures/icons/{n:02}.png")).unwrap();
        }
    }
    // `ONLY=film`: tall pictures for the videos.
    if std::env::var("ONLY").is_ok_and(|only| only == "film") {
        use eframe::egui::{pos2, vec2};
        let folder = PathBuf::from(std::env::var("FILM").unwrap());
        let shot = |app: &mut Harness<'_, Velora>, clip: &str, n: usize| {
            std::fs::create_dir_all(folder.join(clip)).unwrap();
            let picture = app.render().unwrap();
            image::DynamicImage::ImageRgba8(picture).to_rgb8().save(folder.join(clip).join(format!("{n:04}.jpg"))).unwrap();
        };
        let tall = || {
            let _ = std::fs::remove_file(&path);
            let mut app = Harness::builder().with_size([720.0, 1280.0]).with_pixels_per_point(1.5).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| Velora::new(&cc.egui_ctx, path.clone()));
            example(app.state_mut());
            app.state_mut().saved.wall_done = true;
            app.state_mut().saved.sidebar = false;
            app.run_steps(20);
            app
        };
        if std::env::var("CLIP").is_ok_and(|clip| clip == "canvas") {
            let mut app = stage();
            let ctx = app.ctx.clone();
            app.state_mut().use_theme(&ctx, 6);
            app.state_mut().saved.sidebar = false;
            app.state_mut().picked = None;
            app.state_mut().see_all = true;
            app.set_size(vec2(1400.0, 860.0));
            app.run_steps(60);
            for i in 0..100 {
                app.run_steps(2);
                shot(&mut app, "canvas", i);
            }
            return;
        }
        let mut app = tall();
        let ctx = app.ctx.clone();
        let (claude, codex) = (find(&app, "claude"), find(&app, "codex"));
        let canvas = app.state_mut().canvas();
        canvas.cards.retain(|card| card.id == claude || card.id == codex);
        let spot = canvas.card(claude).unwrap().rect();
        let below = canvas.card_mut(codex).unwrap();
        (below.x, below.y) = (spot.left(), spot.bottom() + 70.0);
        for (n, theme) in (6..12).enumerate() {
            app.state_mut().use_theme(&ctx, theme);
            app.state_mut().picked = None;
            app.state_mut().see_all = true;
            app.run_steps(60);
            for i in 0..if n == 0 { 60 } else { 24 } {
                app.run_steps(2);
                shot(&mut app, &format!("theme{n}"), i);
            }
        }
        app.state_mut().use_theme(&ctx, 6);
        app.state_mut().found_new(crate::update::pretend("9.9.9"));
        app.run_steps(40);
        shot(&mut app, "update", 0);
        drop(app);

        let mut app = tall();
        let ctx = app.ctx.clone();
        app.state_mut().use_theme(&ctx, 6);
        let state = app.state_mut();
        let spot = state.canvas().card(claude).unwrap().rect();
        state.canvas().cards.retain(|card| card.id == claude);
        state.canvas().links.clear();
        let list = state.add(Kind::Widget, "list", pos2(spot.center().x, spot.bottom() + 230.0));
        state.canvas().card_mut(list).unwrap().text = "x Snow\n- A hat for the V\n- Wrap the presents".into();
        state.canvas().wire(claude, list);
        state.wired_note(claude, list);
        state.picked = None;
        state.see_all = true;
        app.run_steps(60);
        shot(&mut app, "wired", 0);
        for (n, word) in ["hat", "presents"].iter().enumerate() {
            app.state_mut().use_widget(claude, "To-do list", "tick", word);
            app.run_steps(40);
            shot(&mut app, "wired", n + 1);
        }
        app.state_mut().open_page(crate::pages::Page::Look, 0);
        app.state_mut().only_settings = true;
        app.set_size(vec2(980.0, 1500.0));
        app.run_steps(30);
        shot(&mut app, "look", 0);
        for (n, coat) in ["Sunrise", "Grape", "Mint", "Berry", "Lemon", "Ice", "Candy"].iter().enumerate() {
            app.get_by_label(coat).click();
            app.run_steps(30);
            shot(&mut app, "look", n + 1);
        }
        return;
    }
    if want("versions") {
        let mut app = stage();
        let state = app.state_mut();
        state.open_page(crate::pages::Page::News, 0);
        state.found_versions(Ok(["2.5.0", env!("CARGO_PKG_VERSION"), "2.3.1", "2.3.0"].map(crate::update::pretend).to_vec()));
        state.update.new = None;
        state.only_settings = true;
        app.set_size(eframe::egui::vec2(980.0, 860.0));
        app.run_steps(30);
        save(&mut app, "versions.png");
        app.get_all_by_label("Go back").next().unwrap().click();
        app.run_steps(5);
        assert!(app.state().update.loading);
    }
    use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
    let press = |app: &mut Harness<Velora>, pos: Pos2, button: PointerButton, pressed: bool, modifiers: Modifiers| {
        app.event(Event::PointerMoved(pos));
        app.step();
        app.event(Event::PointerButton { pos, button, pressed, modifiers });
        app.step();
    };
    let right = |app: &mut Harness<Velora>, pos: Pos2| {
        [true, false].map(|down| press(app, pos, PointerButton::Secondary, down, Modifiers::NONE));
        app.run_steps(4);
    };
    if want("search") {
        let mut app = stage();
        let claude = find(&app, "claude");
        // A long chat, with the word far up in it.
        let mut parts: Vec<Part> = (0..40).map(|at| Part::Said(format!("Line {at}. The game has walls, a score and two levels."))).collect();
        parts[6] = Part::Said("Here is the pineapple level you asked for. It has yellow walls and a hidden door.".into());
        let card = app.state_mut().card(claude).unwrap();
        (card.parts, card.live.since) = (parts, None);
        card.live.approvals.clear();
        app.run_steps(20);
        app.key_press_modifiers(Modifiers::COMMAND, Key::F);
        app.run_steps(3);
        for letters in ["pine", "apple"] {
            app.event(Event::Text(letters.into()));
            app.run_steps(3);
        }
        assert_eq!(app.state().finder.as_ref().unwrap().hits.len(), 1);
        app.state_mut().finder.as_mut().unwrap().words = "snake".into();
        save(&mut app, "search.png");
        assert!(app.state().finder.as_ref().unwrap().hits.len() >= 2);
        app.state_mut().finder.as_mut().unwrap().words = "pineapple".into();
        app.run_steps(3);
        app.key_press(Key::Enter);
        app.run_steps(45);
        assert!(app.state().finder.is_none());
        let top = app.state_mut().card(claude).unwrap().live.seek.unwrap().top.unwrap();
        save(&mut app, "search found.png");
        let at = app.get_by_label_contains("pineapple level").rect();
        assert!(app.ctx.content_rect().contains_rect(at) && top > 100.0, "the message is in sight: {at:?}");
    }
    if want("paste") {
        use eframe::egui::Event;
        let mut app = stage();
        let claude = find(&app, "claude");
        let count = |app: &mut Harness<'_, Velora>| app.state_mut().canvas().cards.len();
        let paste = |app: &mut Harness<'_, Velora>, words: &str| {
            app.event(Event::Paste(words.into()));
            app.run_steps(3);
        };
        // A widget is copied as a whole.
        let list = app.state_mut().add(Kind::Widget, "list", eframe::egui::pos2(300.0, 2000.0));
        app.state_mut().card(list).unwrap().text = "x Snake moves\n- Add sounds".into();
        let before = count(&mut app);
        app.run_steps(3);
        app.event(Event::Copy);
        app.step();
        let words = app.output().platform_output.commands.iter().find_map(|command| if let eframe::egui::OutputCommand::CopyText(text) = command { Some(text.clone()) } else { None }).unwrap();
        app.run_steps(2);
        paste(&mut app, &words);
        assert_eq!(count(&mut app), before + 1);
        let new = app.state().picked.unwrap();
        assert!(new != list && app.state_mut().card(new).unwrap().text == words);
        // Words go into the list, the chat, or a new note.
        paste(&mut app, "Milk\n\nBread");
        assert_eq!(app.state_mut().card(new).unwrap().text, format!("{words}\n- Milk\n- Bread"));
        app.state_mut().picked = Some(claude);
        let had = app.state_mut().card(claude).unwrap().text.clone();
        paste(&mut app, "look at this");
        assert_eq!(app.state_mut().card(claude).unwrap().text, if had.is_empty() { "look at this".into() } else { format!("{had}\nlook at this") });
        app.state_mut().picked = None;
        paste(&mut app, "a new thought");
        let note = app.state().picked.unwrap();
        assert_eq!((app.state_mut().card(note).unwrap().kind, app.state_mut().card(note).unwrap().text.clone()), (Kind::Note, "a new thought".into()));
        // A picture goes to the chat, or becomes a card.
        let picture = || Event::PasteImage(std::sync::Arc::new(eframe::egui::ColorImage::filled([6, 4], eframe::egui::Color32::RED)));
        app.state_mut().picked = Some(claude);
        let images = app.state_mut().card(claude).unwrap().live.images.len();
        app.event(picture());
        app.run_steps(3);
        let all = app.state_mut().card(claude).unwrap().live.images.clone();
        assert!(all.len() == images + 1 && all.last().unwrap().is_file());
        app.state_mut().picked = None;
        let before = count(&mut app);
        app.event(picture());
        app.run_steps(3);
        assert_eq!(count(&mut app), before + 1);
    }
    if want("widgets") {
        let mut app = stage();
        // (The chats stay, far away, for the list of who is working.)
        app.state_mut().canvas().cards.iter_mut().for_each(|card| card.x += 9000.0);
        let mut at = vec2(0.0, 0.0);
        let shown = ["work", "focus", "calendar", "buttons", "git", "github", "music", "weather", "pc", "pet"];
        for (i, key) in shown.iter().enumerate() {
            at = if i % 5 == 0 { vec2(0.0, at.y + if i == 0 { 0.0 } else { 420.0 }) } else { at + vec2(340.0, 0.0) };
            let id = app.state_mut().add(Kind::Widget, key, at.to_pos2());
            let card = app.state_mut().canvas().card_mut(id).unwrap();
            (card.x, card.y, card.live.born) = (at.x, at.y, None);
            card.folder = "C:/game".into();
            card.text = match *key {
                "calendar" => format!("{} Show the game to Lina", chrono::Local::now().date_naive()),
                "buttons" => "Check my code\nWhat is left to do?\nExplain it simply".into(),
                "github" => "sunny/snake".into(),
                "weather" => "Beirut".into(),
                _ => String::new(),
            };
        }
        let ctx = app.ctx.clone();
        for (name, about, words) in [("git", "C:/game", "Add the sounds (2 hours ago)\n## main...origin/main\n M src/snake.rs\n M src/score.rs\n?? sounds/eat.wav\n D old.txt"), ("github", "sunny/snake", "1280 94 25310"), ("weather", "Beirut", "Beirut\n19\nSome clouds\n21\n14\n11"), ("music", "", "on\nSnowy Roads\nThe Lanterns"), ("pc", "", "23 9.4 16.0 212 476")] {
            crate::more::put(&ctx, name, about, words);
        }
        app.state_mut().see_all = false;
        app.state_mut().picked = None;
        (app.state_mut().canvas().center, app.state_mut().canvas().zoom) = ((830.0, 380.0), 0.72);
        app.run_steps(30);
        save(&mut app, "more widgets.png");
        app.state_mut().see_all = true;
        app.run_steps(60);
        save(&mut app, "far away.png");
        for name in ["Cards", "Widgets"] {
            app.state_mut().add_at = Some((eframe::egui::pos2(500.0, 80.0), eframe::egui::Pos2::ZERO));
            app.run_steps(5);
            app.get_by_label(name).click();
            app.run_steps(5);
            save(&mut app, &format!("menu {name}.png"));
            let before = app.state_mut().canvas().cards.len();
            app.get_all_by_label(if name == "Cards" { "Note" } else { "Weather" }).last().unwrap().click();
            app.run_steps(5);
            assert_eq!(app.state_mut().canvas().cards.len(), before + 1, "{name}");
            assert!(app.state().add_at.is_none());
        }
    }
    if want("menu") {
        let mut app = stage();
        let (claude, codex) = (find(&app, "claude"), find(&app, "codex"));
        app.state_mut().saved.folders = vec![Folder { id: 500, name: "School".into(), open: true, parent: None }];
        app.state_mut().see_all = true;
        app.run_steps(60);
        let rect = app.state_mut().card(codex).unwrap().rect();
        let head = app.state_mut().on_screen(rect.min + vec2(230.0, 20.0));
        right(&mut app, head);
        assert_eq!(app.state().menu.map(|menu| menu.id), Some(codex));
        app.get_by_label("Colour 4").click();
        app.run_steps(3);
        app.get_by_label("Move to").click();
        app.run_steps(4);
        save(&mut app, "chat menu.png");
        assert_eq!(app.state_mut().card(codex).unwrap().tint, 4);
        app.get_all_by_label("School").last().unwrap().click();
        app.run_steps(5);
        assert!(app.state().menu.is_none() && app.state_mut().canvas().card(codex).is_none());
        assert_eq!(app.state().saved.canvases.last().unwrap().folder, Some(500));
        // It also opens at the name, and a click next to it closes it.
        let rect = app.state_mut().card(claude).unwrap().rect();
        let name = app.state_mut().on_screen(rect.min + vec2(45.0, 20.0));
        right(&mut app, name);
        assert_eq!(app.state().menu.map(|menu| menu.id), Some(claude));
        app.key_press(Key::Escape);
        app.run_steps(3);
        assert!(app.state().menu.is_none());
    }
    if want("boxes") {
        let mut app = stage();
        let (claude, codex, gemini) = (find(&app, "claude"), find(&app, "codex"), find(&app, "gemini"));
        app.state_mut().picked = None;
        app.state_mut().see_all = true;
        app.run_steps(60);
        // Shift and drag, around the two chats at the top.
        let (from, to) = (app.state_mut().on_screen(pos2(-60.0, -70.0)), app.state_mut().on_screen(pos2(1110.0, 655.0)));
        app.event(Event::ModifiersChanged(Modifiers::SHIFT));
        press(&mut app, from, PointerButton::Primary, true, Modifiers::SHIFT);
        for part in 1..=8 {
            app.event(Event::PointerMoved(from + (to - from) * part as f32 / 8.0));
            app.step();
        }
        press(&mut app, to, PointerButton::Primary, false, Modifiers::SHIFT);
        app.event(Event::ModifiersChanged(Modifiers::NONE));
        app.run_steps(4);
        let group = app.state_mut().canvas().boxes[0].clone();
        assert!((group.rect().min - pos2(-60.0, -70.0)).length() < 4.0, "{group:?}");
        app.state_mut().canvas().boxes[0].name = "Game work".into();
        app.run_steps(3);
        app.get_by_label("Colour 3").click();
        save(&mut app, "box menu.png");
        app.key_press(Key::Escape);
        app.run_steps(3);
        assert!(app.state().boxes.menu.is_none());
        let state = app.state_mut();
        state.box_around(&[gemini]);
        state.canvas().boxes[1].name = "Later".into();
        app.run_steps(3);
        // Its name moves everything in it, and undo brings it back.
        let place = |app: &mut Harness<Velora>, id: u64| app.state_mut().card(id).unwrap().rect().min;
        let before = [claude, codex, gemini].map(|id| place(&mut app, id));
        let grip = app.get_by_label("Game work").rect().center();
        press(&mut app, grip, PointerButton::Primary, true, Modifiers::NONE);
        for part in 1..=6 {
            app.event(Event::PointerMoved(grip - vec2(0.0, 5.0 * part as f32)));
            app.step();
        }
        press(&mut app, grip - vec2(0.0, 30.0), PointerButton::Primary, false, Modifiers::NONE);
        app.run_steps(3);
        let after = [claude, codex, gemini].map(|id| place(&mut app, id));
        assert!(after[0].y < before[0].y - 15.0 && (after[0].y - before[0].y - after[1].y + before[1].y).abs() < 0.1 && after[2] == before[2], "{before:?} {after:?}");
        save(&mut app, "boxes.png");
        app.state_mut().undo_move(true);
        assert!((place(&mut app, claude) - before[0]).length() < 0.1);
        app.state_mut().canvas().tidy();
        app.state_mut().see_all = true;
        app.run_steps(60);
        save(&mut app, "boxes tidy.png");
    }
    if want("tour") {
        let mut app = stage();
        for step in 0..7 {
            app.state_mut().tour = Some(step);
            app.run_steps(20);
            save(&mut app, &format!("tour {step}.png"));
        }
        // Next goes on, and the last one ends it. Then it never comes back by itself.
        app.state_mut().tour = Some(5);
        app.run_steps(4);
        app.get_by_role_and_label(eframe::egui::accesskit::Role::Button, "Next").click();
        app.run_steps(4);
        assert_eq!(app.state().tour, Some(6));
        app.get_by_role_and_label(eframe::egui::accesskit::Role::Button, "Start").click();
        app.run_steps(4);
        assert!(app.state().tour.is_none() && app.state().saved.toured);
        app.state_mut().saved.toured = false;
        app.state_mut().tour = Some(2);
        app.run_steps(4);
        app.get_by_role_and_label(eframe::egui::accesskit::Role::Button, "Skip").click();
        app.run_steps(4);
        assert!(app.state().tour.is_none() && app.state().saved.toured);
    }
    if want("teams") {
        let mut app = stage();
        let codex = find(&app, "codex");
        let ids = app.state_mut().team_of(codex);
        app.state_mut().open_save_team(&ids);
        app.run_steps(3);
        let own = &mut app.state_mut().save_team.as_mut().unwrap().0;
        own.name = "Game makers".into();
        for (part, words) in own.parts.iter_mut().zip(["writes the game", "makes the sounds"]) {
            part.0 = words.into();
        }
        save(&mut app, "save team.png");
        app.get_by_label("Save").click();
        app.run_steps(4);
        assert_eq!(app.state().saved.teams.len(), 1);
        app.state_mut().team.as_mut().unwrap().words = "Make a racing game".into();
        save(&mut app, "own team.png");
    }
    if want("later") {
        let mut app = stage();
        let codex = find(&app, "codex");
        app.state_mut().card(codex).unwrap().text = "Now make the music for level two".into();
        app.state_mut().go_to(codex);
        app.run_steps(60);
        let clock = app.get_by_label("Send later").rect().center();
        [true, false].map(|down| press(&mut app, clock, PointerButton::Primary, down, Modifiers::NONE));
        app.run_steps(4);
        save(&mut app, "send later.png");
        app.get_by_label("When the limit resets").click();
        app.run_steps(5);
        let card = app.state_mut().card(codex).unwrap();
        assert!(card.later.len() == 1 && card.later[0].limit && card.text.is_empty());
        save(&mut app, "waits.png");
    }
    if want("themes") {
        let mut app = stage();
        let ctx = app.ctx.clone();
        for theme in [4].into_iter().chain(6..crate::look::FABRICS.len()) {
            app.state_mut().use_theme(&ctx, theme);
            app.state_mut().see_all = true;
            app.run_steps(50);
            save(&mut app, &format!("scene {}.png", crate::look::now().name));
        }
        // Leaving them brings the old wallpaper back.
        app.state_mut().use_theme(&ctx, 6);
        for (name, icon) in [("icon christmas.png", crate::look::window_icon())] {
            image::RgbaImage::from_raw(icon.width, icon.height, icon.rgba).unwrap().save(PathBuf::from("target/pictures").join(name)).unwrap();
        }
        app.state_mut().use_theme(&ctx, 0);
        assert_eq!(app.state().saved.wall, "");
        app.state_mut().use_theme(&ctx, 6);
        app.state_mut().open_page(crate::pages::Page::Look, 0);
        app.state_mut().only_settings = true;
        app.set_size(vec2(980.0, 1500.0));
        app.run_steps(30);
        save(&mut app, "settings look.png");
        // Something new: it can't be closed before you say what happens with it.
        app.get_by_label("Grape").click();
        app.run_steps(30);
        app.state_mut().close_settings(0.0);
        assert!(app.state().pages.open.is_some() && app.state().unsaved());
        save(&mut app, "save bar.png");
        app.get_by_label("Undo changes").click();
        app.run_steps(30);
        assert!(!app.state().unsaved() && app.state().saved.coat == 0);
        app.get_by_label("Ice").click();
        app.run_steps(30);
        app.get_by_label("Save").click();
        app.run_steps(30);
        app.state_mut().close_settings(0.0);
        assert!(app.state().pages.open.is_none() && app.state().saved.coat == 8);
        crate::look::wear(0, [[0; 3]; 2]);
        crate::look::pick(0);
    }
    if want("wired") {
        let mut app = stage();
        let claude = find(&app, "claude");
        let state = app.state_mut();
        let spot = state.canvas().card(claude).unwrap().rect();
        state.canvas().cards.retain(|card| card.id == claude);
        state.canvas().links.clear();
        let list = state.add(Kind::Widget, "list", pos2(spot.right() + 330.0, spot.top() + 160.0));
        let usage = state.add(Kind::Widget, "usage", pos2(spot.right() + 330.0, spot.top() + 470.0));
        state.canvas().card_mut(list).unwrap().text = "x Snow\n- A hat for the V\n- Wrap the presents".into();
        for thing in [list, usage] {
            state.canvas().wire(claude, thing);
            state.wired_note(claude, thing);
        }
        state.use_widget(claude, "To-do list", "tick", "hat");
        state.see_all = true;
        app.run_steps(60);
        save(&mut app, "wired.png");
        app.state_mut().found_new(crate::update::pretend("9.9.9"));
        save(&mut app, "update.png");
    }
}
