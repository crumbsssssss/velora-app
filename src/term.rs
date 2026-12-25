//! A real terminal inside a card. It runs the normal shell of your system: the Command Prompt on Windows.
//! The program runs in a hidden console of the system (a "pty"); vt100 reads what it draws, and this file paints it.

use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Color32, CursorIcon, Event, Key, Modifiers, MouseWheelUnit, Pos2, Rect, Sense, Stroke, StrokeKind, TextFormat, Ui, Vec2, pos2, vec2};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize};
use vt100::{Color, MouseProtocolEncoding, MouseProtocolMode, Screen};

use crate::look::{mix, mono, now};

type Writer = Arc<Mutex<Box<dyn Write + Send>>>;

pub struct Term {
    screen: Arc<Mutex<vt100::Parser>>,
    write: Writer,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn ChildKiller + Send + Sync>,
    ended: Arc<AtomicBool>,
    size: (u16, u16), // rows and columns
    mouse: (u16, u16),
    pub name: &'static str,
}

impl Drop for Term {
    fn drop(&mut self) {
        // Only the program this card started.
        if !self.ended() {
            let _ = self.child.kill();
        }
    }
}

/// The normal shell of your system.
fn program() -> (CommandBuilder, &'static str) {
    if cfg!(windows) { (CommandBuilder::new("cmd.exe"), "Command Prompt") } else { (CommandBuilder::new_default_prog(), "Shell") }
}

fn some(number: u16) -> NonZeroU16 {
    NonZeroU16::new(number).unwrap_or(NonZeroU16::MIN)
}

impl Term {
    pub fn start(folder: &Path, size: (u16, u16), ctx: &egui::Context) -> Result<Term, String> {
        let (command, name) = program();
        Self::run(command, name, folder, size, ctx)
    }

    fn run(mut command: CommandBuilder, name: &'static str, folder: &Path, size: (u16, u16), ctx: &egui::Context) -> Result<Term, String> {
        fn why(error: impl std::fmt::Display) -> String {
            format!("The terminal didn't start: {error}")
        }
        let pair = portable_pty::native_pty_system().openpty(PtySize { rows: size.0, cols: size.1, pixel_width: 0, pixel_height: 0 }).map_err(why)?;
        if folder.is_dir() {
            command.cwd(folder);
        }
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        command.env_remove("NO_COLOR");
        let mut child = pair.slave.spawn_command(command).map_err(why)?;
        drop(pair.slave);
        let mut read = pair.master.try_clone_reader().map_err(why)?;
        let write: Writer = Arc::new(Mutex::new(pair.master.take_writer().map_err(why)?));
        let screen = Arc::new(Mutex::new(vt100::Parser::new(some(size.0), some(size.1), 4000)));
        let ended = Arc::new(AtomicBool::new(false));
        let killer = child.clone_killer();
        {
            let (screen, write, ctx) = (screen.clone(), write.clone(), ctx.clone());
            std::thread::spawn(move || {
                let mut bytes = [0; 16 * 1024];
                while let Ok(many @ 1..) = read.read(&mut bytes) {
                    let new = &bytes[..many];
                    let place = {
                        let Ok(mut screen) = screen.lock() else { return };
                        screen.process(new);
                        screen.screen().cursor_position()
                    };
                    // Some programs, and Windows itself, ask the terminal where the cursor is and what it can do.
                    let asks = |what: &[u8]| new.windows(what.len()).any(|part| part == what);
                    if asks(b"\x1b[6n") {
                        send(&write, format!("\x1b[{};{}R", place.0 + 1, place.1 + 1).as_bytes());
                    }
                    if asks(b"\x1b[c") || asks(b"\x1b[0c") {
                        send(&write, b"\x1b[?62;22c");
                    }
                    ctx.request_repaint();
                }
            });
        }
        {
            let (ended, ctx) = (ended.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = child.wait();
                ended.store(true, Ordering::Relaxed);
                ctx.request_repaint();
            });
        }
        Ok(Term { screen, write, master: pair.master, child: killer, ended, size, mouse: (0, 0), name })
    }

    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Relaxed)
    }

    fn resize(&mut self, size: (u16, u16)) {
        if size == self.size {
            return;
        }
        self.size = size;
        if let Ok(mut screen) = self.screen.lock() {
            screen.set_size(some(size.0), some(size.1));
        }
        let _ = self.master.resize(PtySize { rows: size.0, cols: size.1, pixel_width: 0, pixel_height: 0 });
    }

    /// Paints it, and gives it what you type and click. `k` is the size of the letters.
    pub fn show(&mut self, ui: &mut Ui, id: egui::Id, k: f32, wheel: bool) {
        let look = now();
        let rect = ui.available_rect_before_wrap();
        let back = mix(look.back, Color32::BLACK, 0.25);
        ui.painter().rect_filled(rect, 9.0 * k, back);
        let inner = rect.shrink2(vec2(10.0, 8.0) * k);
        // How many letters fit is counted at the normal size, so zooming doesn't change it.
        let letter = |ui: &Ui, size: f32| ui.painter().layout_no_wrap("M".repeat(20), mono(size), look.text).size() / vec2(20.0, 1.0);
        let one = letter(ui, 13.0);
        let size = (((inner.height() / k / one.y) as u16).clamp(3, 300), ((inner.width() / k / one.x) as u16).clamp(12, 500));
        if ui.input(|input| !input.pointer.any_down()) {
            self.resize(size);
        }
        let cell = one * k;
        let font = mono(13.0 * k);
        let extra = cell.x - letter(ui, 13.0 * k).x;
        let response = ui.interact(rect, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::Text);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Terminal"));
        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        let focused = response.has_focus();
        let Ok(mut parser) = self.screen.lock() else { return };
        self.mouse = pointer(ui, &response, inner, cell, parser.screen_mut(), &self.write, self.mouse, wheel);
        if focused {
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
            let events = ui.input(|input| input.events.clone());
            for event in events {
                let bytes = typed(&event, parser.screen());
                if !bytes.is_empty() {
                    parser.screen_mut().set_scrollback(0);
                    send(&self.write, &bytes);
                }
            }
        }
        paint(ui, parser.screen(), inner, cell, &font, extra, focused && !self.ended.load(Ordering::Relaxed));
        if focused {
            ui.painter().rect_stroke(rect, 9.0 * k, Stroke::new(1.0, mix(look.line, look.text, 0.12)), StrokeKind::Inside);
        }
    }

    /// For the pictures: a quiet program, and output that is made up.
    #[cfg(test)]
    pub fn made_up() -> Term {
        let mut command = CommandBuilder::new(if cfg!(windows) { "cmd.exe" } else { "cat" });
        if cfg!(windows) {
            command.args(["/d", "/q", "/k", "prompt $s"]);
        }
        let mut term = Self::run(command, "Terminal", &crate::space::data_dir(), (21, 76), &egui::Context::default()).unwrap();
        // (Its own screen, so nothing of the real program gets in.)
        term.screen = Arc::new(Mutex::new(vt100::Parser::new(some(21), some(76), 100)));
        let words = "\x1b[1m\x1b[38;2;245;150;70m  ▟▙  \x1b[0m\x1b[1msnake\x1b[0m \x1b[90mmain\x1b[0m\r\n\r\n\x1b[38;5;215m>\x1b[0m cargo test\r\n\x1b[32m   Compiling\x1b[0m snake v0.1.0\r\n\x1b[32m    Finished\x1b[0m in 1.42s\r\n\r\nrunning 3 tests\r\ntest eats_an_apple ... \x1b[32mok\x1b[0m\r\ntest hits_the_wall ... \x1b[32mok\x1b[0m\r\ntest turns_around ... \x1b[31mFAILED\x1b[0m\r\n\r\n┌──────────────────────┐\r\n│ \x1b[7m 2 passed, 1 failed \x1b[0m │\r\n└──────────────────────┘\r\n\x1b[38;5;215m>\x1b[0m ";
        term.screen.lock().unwrap().process(words.as_bytes());
        term
    }

    #[cfg(test)]
    pub fn words(&self) -> String {
        self.screen.lock().unwrap().screen().contents()
    }
}

fn send(write: &Writer, bytes: &[u8]) {
    if let Ok(mut write) = write.lock() {
        let _ = write.write_all(bytes).and_then(|()| write.flush());
    }
}

/// What a key sends to the program.
fn typed(event: &Event, screen: &Screen) -> Vec<u8> {
    match event {
        Event::Text(text) => text.clone().into_bytes(),
        Event::Copy => vec![3], // Ctrl+C stops what runs, like in every terminal
        Event::Cut => vec![24],
        Event::Paste(text) => {
            // (Without the sign for "the pasted text ends here", or a text could act like your keys.)
            let text = text.replace("\r\n", "\r").replace('\n', "\r").replace('\x1b', "");
            if screen.bracketed_paste() { format!("\x1b[200~{text}\x1b[201~").into_bytes() } else { text.into_bytes() }
        }
        Event::Key { key, pressed: true, modifiers, .. } => key_bytes(*key, *modifiers, screen.application_cursor()),
        _ => Vec::new(),
    }
}

fn key_bytes(key: Key, with: Modifiers, app: bool) -> Vec<u8> {
    let held = 1 + with.shift as u8 + 2 * with.alt as u8 + 4 * with.ctrl as u8;
    let arrow = |end: char| match held {
        1 if app => format!("\x1bO{end}"),
        1 => format!("\x1b[{end}"),
        _ => format!("\x1b[1;{held}{end}"),
    };
    let number = |number: u8| if held == 1 { format!("\x1b[{number}~") } else { format!("\x1b[{number};{held}~") };
    match key {
        Key::Enter if with.alt || with.shift => "\x1b\r".into(),
        Key::Enter => "\r".into(),
        Key::Backspace if with.ctrl => "\x17".into(),
        Key::Backspace => "\x7f".into(),
        Key::Tab if with.shift => "\x1b[Z".into(),
        Key::Tab => "\t".into(),
        Key::Escape => "\x1b".into(),
        Key::ArrowUp => arrow('A'),
        Key::ArrowDown => arrow('B'),
        Key::ArrowRight => arrow('C'),
        Key::ArrowLeft => arrow('D'),
        Key::Home => arrow('H'),
        Key::End => arrow('F'),
        Key::Insert => number(2),
        Key::Delete => number(3),
        Key::PageUp => number(5),
        Key::PageDown => number(6),
        Key::F1 => "\x1bOP".into(),
        Key::F2 => "\x1bOQ".into(),
        Key::F3 => "\x1bOR".into(),
        Key::F4 => "\x1bOS".into(),
        Key::F5 => number(15),
        Key::F6 => number(17),
        Key::F7 => number(18),
        Key::F8 => number(19),
        Key::F9 => number(20),
        Key::F10 => number(21),
        Key::F11 => number(23),
        Key::F12 => number(24),
        // Ctrl+A is 1, Ctrl+B is 2, … (Ctrl and Alt together are the AltGr key: that comes as text.)
        _ if with.ctrl && !with.alt => return key.name().bytes().next().filter(|letter| key.name().len() == 1 && letter.is_ascii_uppercase()).map(|letter| vec![letter & 0x1f]).unwrap_or_default(),
        _ => return Vec::new(),
    }
    .into_bytes()
}

/// Clicks and the wheel. Programs that want the mouse get it; else the wheel shows what was there before.
#[allow(clippy::too_many_arguments)]
fn pointer(ui: &Ui, response: &egui::Response, inner: Rect, cell: Vec2, screen: &mut Screen, write: &Writer, before: (u16, u16), wheel: bool) -> (u16, u16) {
    let canvas = ui.ctx().layer_transform_to_global(ui.layer_id()).unwrap_or_default();
    let Some(mouse) = ui.input(|input| input.pointer.latest_pos()).map(|pos| canvas.inverse() * pos) else { return before };
    let (rows, columns) = screen.size();
    let spot = (mouse - inner.min) / cell;
    let at = ((spot.x.max(0.0) as u16).min(columns.get() - 1), (spot.y.max(0.0) as u16).min(rows.get() - 1));
    let over = response.contains_pointer();
    let mode = screen.mouse_protocol_mode();
    let tell = |button: u8, down: bool| {
        if screen.mouse_protocol_encoding() == MouseProtocolEncoding::Sgr {
            send(write, format!("\x1b[<{button};{};{}{}", at.0 + 1, at.1 + 1, if down { 'M' } else { 'm' }).as_bytes());
        } else if at.0 < 220 && at.1 < 220 {
            send(write, &[27, b'[', b'M', 32 + if down { button } else { 3 }, 33 + at.0 as u8, 33 + at.1 as u8]);
        }
    };
    if mode != MouseProtocolMode::None {
        let buttons = [(egui::PointerButton::Primary, 0), (egui::PointerButton::Middle, 1), (egui::PointerButton::Secondary, 2)];
        let mut held = None;
        for (button, number) in buttons {
            let (down, up, holds) = ui.input(|input| (input.pointer.button_pressed(button), input.pointer.button_released(button), input.pointer.button_down(button)));
            if down && over {
                tell(number, true);
            }
            if up && (over || response.drag_stopped()) && mode != MouseProtocolMode::Press {
                tell(number, false);
            }
            held = held.or(holds.then_some(number));
        }
        if at != before && over {
            match (mode, held) {
                (MouseProtocolMode::ButtonMotion | MouseProtocolMode::AnyMotion, Some(button)) => tell(32 + button, true),
                (MouseProtocolMode::AnyMotion, None) => tell(35, true),
                _ => {}
            }
        }
    }
    if over && wheel {
        let turned: f32 = ui.input(|input| {
            input.events.iter().map(|event| match event {
                Event::MouseWheel { unit: MouseWheelUnit::Point, delta, .. } => delta.y / 40.0,
                Event::MouseWheel { delta, .. } => delta.y,
                _ => 0.0,
            })
            .sum()
        });
        // Nobody else gets this turn of the wheel.
        ui.ctx().input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
        let steps = (turned.abs().ceil() as usize).min(8);
        if turned != 0.0 && mode != MouseProtocolMode::None {
            (0..steps).for_each(|_| tell(if turned > 0.0 { 64 } else { 65 }, true));
        } else if turned != 0.0 {
            let now = screen.scrollback();
            screen.set_scrollback(if turned > 0.0 { now + steps * 3 } else { now.saturating_sub(steps * 3) });
        }
    }
    at
}

/// The sixteen colours every program knows, then the cube of 216, then the greys.
fn color(color: Color, usual: Color32) -> Color32 {
    const NAMED: [u32; 16] = [0x1b1c20, 0xe5646a, 0x7fbf7f, 0xe3bd6b, 0x6c9cf0, 0xc08be0, 0x62b8c4, 0xd6d3cc, 0x6d6f78, 0xf28a8f, 0x9fd89f, 0xf3d48e, 0x93b8fa, 0xd6aef0, 0x8dd5de, 0xf6f4ee];
    match color {
        Color::Default => usual,
        Color::Rgb(red, green, blue) => Color32::from_rgb(red, green, blue),
        Color::Idx(at @ 0..16) => {
            let [_, red, green, blue] = NAMED[at as usize].to_be_bytes();
            Color32::from_rgb(red, green, blue)
        }
        Color::Idx(at @ 16..232) => {
            let step = |n: u8| if n == 0 { 0 } else { 55 + n * 40 };
            let at = at - 16;
            Color32::from_rgb(step(at / 36), step(at / 6 % 6), step(at % 6))
        }
        Color::Idx(at) => Color32::from_gray(8 + (at - 232) * 10),
    }
}

/// Blocks that programs make pictures of, as a part of the letter's box: left, top, right, bottom.
fn block(letter: &str) -> Option<[f32; 4]> {
    let mut letters = letter.chars();
    let (first, None) = (letters.next()?, letters.next()) else { return None };
    Some(match first {
        '█' => [0.0, 0.0, 1.0, 1.0],
        '▀' => [0.0, 0.0, 1.0, 0.5],
        '▐' => [0.5, 0.0, 1.0, 1.0],
        '▘' => [0.0, 0.0, 0.5, 0.5],
        '▝' => [0.5, 0.0, 1.0, 0.5],
        '▖' => [0.0, 0.5, 0.5, 1.0],
        '▗' => [0.5, 0.5, 1.0, 1.0],
        '▁'..='▇' => [0.0, 1.0 - (first as u32 - 0x2580) as f32 / 8.0, 1.0, 1.0],
        '▉'..='▏' => [0.0, 0.0, 1.0 - (first as u32 - 0x2588) as f32 / 8.0, 1.0],
        _ => return None,
    })
}

fn paint(ui: &Ui, screen: &Screen, inner: Rect, cell: Vec2, font: &egui::FontId, extra: f32, cursor: bool) {
    let look = now();
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(inner.expand(2.0)));
    let (rows, columns) = (screen.size().0.get(), screen.size().1.get());
    let spot = |row: u16, column: u16| -> Pos2 { inner.min + vec2(column as f32 * cell.x, row as f32 * cell.y) };
    for row in 0..rows {
        if !painter.clip_rect().y_range().intersects(egui::Rangef::new(spot(row, 0).y, spot(row + 1, 0).y)) {
            continue;
        }
        // Letters of one kind that follow each other are drawn as one piece; signs from other fonts each on their own.
        let mut run = String::new();
        let mut start = (0, look.text, false);
        let flush = |run: &mut String, start: (u16, Color32, bool)| {
            if !run.trim().is_empty() {
                let format = TextFormat { font_id: font.clone(), color: start.1, extra_letter_spacing: extra, underline: if start.2 { Stroke::new(1.0, start.1) } else { Stroke::NONE }, ..Default::default() };
                let galley = painter.layout_job(egui::text::LayoutJob { wrap: egui::text::TextWrapping::no_max_width(), ..egui::text::LayoutJob::single_section(run.clone(), format) });
                painter.galley(spot(row, start.0), galley, start.1);
            }
            run.clear();
        };
        // The colour behind the letters, in as few pieces as possible.
        let mut behind: Option<(u16, Color32)> = None;
        for column in 0..=columns {
            let here = screen.cell(row, column).filter(|_| column < columns);
            let back = here.map_or(Color32::TRANSPARENT, |cell| if cell.inverse() { color(cell.fgcolor(), look.text) } else { color(cell.bgcolor(), Color32::TRANSPARENT) });
            if behind.is_some_and(|(_, old)| old != back || column == columns) {
                let (from, old) = behind.take().unwrap();
                painter.rect_filled(Rect::from_min_max(spot(row, from), spot(row + 1, column)), 0.0, old);
            }
            if behind.is_none() && back != Color32::TRANSPARENT && column < columns {
                behind = Some((column, back));
            }
        }
        for column in 0..columns {
            let Some(here) = screen.cell(row, column).filter(|cell| !cell.is_wide_continuation()) else { continue };
            let (mut front, back) = (color(here.fgcolor(), look.text), color(here.bgcolor(), look.back));
            if here.inverse() {
                front = back;
            }
            if here.dim() {
                front = front.gamma_multiply(0.62);
            }
            let sign = if here.has_contents() { here.contents() } else { " " };
            let kind = (front, here.underline());
            if !sign.is_ascii() {
                flush(&mut run, start);
                match block(sign) {
                    Some([left, top, right, bottom]) => {
                        let from = spot(row, column);
                        _ = painter.rect_filled(Rect::from_min_max(from + vec2(left, top) * cell, from + vec2(right, bottom) * cell), 0.0, front);
                    }
                    None => flush(&mut sign.to_string(), (column, front, here.underline())),
                }
                continue;
            }
            if !run.is_empty() && (start.1, start.2) != kind {
                flush(&mut run, start);
            }
            if run.is_empty() {
                start = (column, kind.0, kind.1);
            }
            run.push_str(sign);
        }
        flush(&mut run, start);
    }
    if cursor && !screen.hide_cursor() && screen.scrollback() == 0 {
        let (row, column) = screen.cursor_position();
        painter.rect_filled(Rect::from_min_size(spot(row, column), vec2((cell.x * 0.16).max(1.5), cell.y)), 0.0, look.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_become_what_programs_know() {
        let none = Modifiers::NONE;
        assert_eq!(key_bytes(Key::ArrowUp, none, false), b"\x1b[A");
        assert_eq!(key_bytes(Key::ArrowUp, none, true), b"\x1bOA");
        assert_eq!(key_bytes(Key::ArrowLeft, Modifiers::CTRL, false), b"\x1b[1;5D");
        assert_eq!(key_bytes(Key::D, Modifiers::CTRL, false), [4]);
        assert_eq!(key_bytes(Key::D, none, false), b"");
        let screen = vt100::Parser::new(some(5), some(20), 0);
        assert_eq!(typed(&Event::Paste("a\nb\x1b[201~".into()), screen.screen()), b"a\rb[201~");
    }

    /// A real hidden console with cmd, without any window.
    #[test]
    #[cfg(windows)]
    fn a_program_runs_in_it() {
        let mut command = CommandBuilder::new("cmd.exe");
        command.args(["/d", "/q", "/k", "prompt $g"]);
        let mut term = Term::run(command, "cmd", &crate::space::data_dir(), (10, 60), &egui::Context::default()).unwrap();
        let wait = |term: &Term, what: &str| (0..200).any(|_| term.words().contains(what) || { std::thread::sleep(std::time::Duration::from_millis(40)); false });
        assert!(wait(&term, ">"), "{:?}", term.words());
        send(&term.write, b"set /a 6*7\r");
        assert!(wait(&term, "42"), "{:?}", term.words());
        term.resize((20, 80));
        send(&term.write, b"exit\r");
        assert!((0..200).any(|_| term.ended() || { std::thread::sleep(std::time::Duration::from_millis(40)); false }));
    }
}
