//! A website or a game on the canvas, running. It is drawn by the browser that is on your computer already (Edge or
//! Chrome), without a window and with an empty profile of its own: it knows nothing of your real browser. Velora gets
//! its pictures and gives it your mouse and keys. Only pages of this computer are shown.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Align2, Color32, ColorImage, Id, Key, Rect, RichText, Sense, TextEdit, Ui, Vec2, pos2, vec2};
use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use crate::app::Velora;
use crate::look::{self, Icon, icon_button, now, text};
use crate::space::{Card, Kind};

pub const KEY: &str = "preview"; // how it is saved: a widget with this name
pub const NAME: &str = "Live preview";
pub const SIZE: (f32, f32) = (640.0, 480.0);
const REST: Duration = Duration::from_secs(12); // nobody looks at it: it stops

/// A page of this computer: an address of a program that runs here, or a file.
#[derive(Clone, PartialEq, Debug)]
pub enum Place {
    Web(String),
    File(PathBuf),
}

/// Only what is on this computer. Everything else belongs in your real browser.
pub fn place(typed: &str) -> Option<Place> {
    let typed = typed.trim().trim_matches('"');
    let bare = typed.strip_prefix("http://").or(typed.strip_prefix("https://")).unwrap_or(typed);
    let host = bare.split(['/', '?', '#']).next().unwrap_or("");
    let (name, port) = host.rsplit_once(':').unwrap_or((host, "80"));
    if ["localhost", "127.0.0.1", "[::1]"].contains(&name) && port.parse::<u16>().is_ok() {
        return Some(Place::Web(if bare.len() == typed.len() { format!("http://{typed}") } else { typed.into() }));
    }
    let path = PathBuf::from(typed);
    let page = path.extension().and_then(|end| end.to_str()).is_some_and(|end| ["html", "htm"].contains(&end.to_lowercase().as_str()));
    (page && path.is_absolute() && path.is_file()).then_some(Place::File(path))
}

/// The page an answer made: an address it names, or a page it wrote or changed something for.
pub fn page_of(said: &str, files: &[PathBuf]) -> Option<String> {
    for start in ["http://localhost:", "http://127.0.0.1:"] {
        if let Some(at) = said.find(start) {
            let address = said[at..].split(|c: char| c.is_whitespace() || "()<>\"'`*,|".contains(c)).next().unwrap_or("").trim_end_matches(['.', ':', ';']);
            if place(address).is_some() {
                return Some(address.into());
            }
        }
    }
    let ends = |path: &Path, ends: &[&str]| path.extension().and_then(|end| end.to_str()).is_some_and(|end| ends.contains(&end.to_lowercase().as_str()));
    let pages: Vec<&PathBuf> = files.iter().filter(|path| ends(path, &["html", "htm"]) && path.is_file()).collect();
    let main = pages.iter().find(|path| path.file_stem().is_some_and(|name| name == "index")).or(pages.first()).map(|path| path.to_path_buf());
    let main = main.or_else(|| {
        let part = files.iter().find(|path| ends(path, &["css", "js"]))?;
        part.ancestors().skip(1).take(3).map(|folder| folder.join("index.html")).find(|page| page.is_file())
    })?;
    // This one needs its own program to run, and an address then.
    let needs_more = std::fs::read_to_string(main.with_file_name("package.json")).is_ok_and(|words| words.contains("\"dev\""));
    (!needs_more).then(|| main.display().to_string())
}

// ---- The small server for files

/// Gives out the files of one folder, only to this computer and only by the address it was opened with.
///
/// For a video there is one page with only that video, and no other file.
struct Server {
    port: u16,
    stop: Arc<AtomicBool>,
}

impl Server {
    fn open(folder: PathBuf, video: Option<PathBuf>) -> std::io::Result<Server> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let (port, stop) = (listener.local_addr()?.port(), Arc::new(AtomicBool::new(false)));
        let (folder, off) = (folder.canonicalize()?, stop.clone());
        std::thread::spawn(move || {
            while !off.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let (folder, video) = (folder.clone(), video.clone());
                        std::thread::spawn(move || _ = give(stream, &folder, video.as_deref(), port));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(15)),
                }
            }
        });
        Ok(Server { port, stop })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The file for a request, if it may be seen.
fn wanted(folder: &Path, address: &str) -> Option<PathBuf> {
    let mut bytes = Vec::new();
    let mut rest = address.split(['?', '#']).next()?.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let code = [rest.next()?, rest.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&code).ok()?, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    let name = String::from_utf8(bytes).ok()?;
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|part| !part.is_empty()).collect();
    // No hidden files, no keys, and never out of the folder.
    let secret = |part: &str| {
        let part = part.to_lowercase();
        part.starts_with('.') || part.contains(':') || [".pem", ".key"].iter().any(|end| part.ends_with(end)) || part.starts_with("id_rsa") || part.starts_with("id_ed25519") || part == "auth.json"
    };
    if parts.iter().any(|part| secret(part)) {
        return None;
    }
    let mut path = folder.to_path_buf();
    path.extend(&parts);
    if path.is_dir() {
        path.push("index.html");
    }
    path.canonicalize().ok().filter(|path| path.starts_with(folder) && path.is_file())
}

const PLAYER: &str = "<!doctype html><meta charset=utf-8><style>html,body{margin:0;height:100%;background:#000}video{width:100%;height:100%;object-fit:contain;outline:0}</style><video src=/video controls autoplay controlslist='nodownload nofullscreen noremoteplayback' disablepictureinpicture></video>";

fn give(mut stream: TcpStream, folder: &Path, video: Option<&Path>, port: u16) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    let (mut asked, mut buffer) = (Vec::new(), [0; 4096]);
    while !asked.windows(4).any(|end| end == b"\r\n\r\n") && asked.len() < 64_000 {
        match stream.read(&mut buffer)? {
            0 => break,
            size => asked.extend(&buffer[..size]),
        }
    }
    let asked = String::from_utf8_lossy(&asked);
    let mut first = asked.lines().next().unwrap_or("").split(' ');
    let (method, address) = (first.next().unwrap_or(""), first.next().unwrap_or("/"));
    // (A website that gives itself the address of this computer has another name here.)
    let host = asked.lines().find_map(|line| line.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("host")).map(|(_, host)| host.trim().to_string()));
    let ours = host.is_some_and(|host| host == format!("127.0.0.1:{port}"));
    if video.is_some() && ours && address == "/" {
        return write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PLAYER}", PLAYER.len());
    }
    if let Some(video) = video.filter(|_| ours && address == "/video") {
        return film(stream, video, &asked);
    }
    let file = wanted(folder, address).filter(|_| video.is_none()).filter(|_| ours && ["GET", "HEAD"].contains(&method));
    let Some((path, bytes)) = file.and_then(|path| std::fs::read(&path).ok().map(|bytes| (path, bytes))) else {
        return stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    };
    let kind = match path.extension().and_then(|end| end.to_str()).unwrap_or("").to_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "wasm" => "application/wasm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    };
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", bytes.len())?;
    if method == "GET" { stream.write_all(&bytes) } else { Ok(()) }
}

/// A video goes out in pieces, so you can jump to any place in it.
fn film(mut stream: TcpStream, video: &Path, asked: &str) -> std::io::Result<()> {
    use std::io::{Seek, SeekFrom};
    let mut file = std::fs::File::open(video)?;
    let size = file.metadata()?.len();
    let range = asked.lines().find_map(|line| line.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("range")).and_then(|(_, range)| range.trim().strip_prefix("bytes=")));
    let (from, to) = range.and_then(|range| range.split_once('-')).map_or((0, size.saturating_sub(1)), |(from, to)| (from.parse().unwrap_or(0), to.parse().unwrap_or(u64::MAX).min(size.saturating_sub(1))));
    if size == 0 || from > to {
        return write!(stream, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{size}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
    let kind = if video.extension().is_some_and(|end| end.eq_ignore_ascii_case("webm")) { "video/webm" } else { "video/mp4" };
    let head = if range.is_some() { format!("206 Partial Content\r\nContent-Range: bytes {from}-{to}/{size}") } else { "200 OK".into() };
    write!(stream, "HTTP/1.1 {head}\r\nContent-Type: {kind}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", to - from + 1)?;
    file.seek(SeekFrom::Start(from))?;
    stream.set_write_timeout(None)?;
    std::io::copy(&mut file.take(to - from + 1), &mut stream).map(|_| ())
}

// ---- The browser

fn browser() -> Option<PathBuf> {
    let from = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut all = Vec::new();
    for base in [from("ProgramFiles(x86)"), from("ProgramFiles"), from("LOCALAPPDATA")].into_iter().flatten() {
        all.push(base.join("Microsoft/Edge/Application/msedge.exe"));
        all.push(base.join("Google/Chrome/Application/chrome.exe"));
    }
    all.extend(["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge", "/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser", "/usr/bin/microsoft-edge"].map(PathBuf::from));
    all.into_iter().find(|path| path.is_file())
}

/// A program that ends together with Velora, with everything it started.
struct Kept {
    child: Child,
    #[cfg(windows)]
    job: isize,
}

impl Kept {
    fn start(command: &mut Command) -> std::io::Result<Kept> {
        let child = crate::ai::quiet(command).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        #[cfg(windows)]
        let job = {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::System::JobObjects::*;
            // SAFETY: the numbers go to Windows as it wants them, and the child is alive while its handle is used.
            unsafe {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                let mut rules: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                rules.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const rules).cast(), size_of_val(&rules) as u32);
                AssignProcessToJobObject(job, child.as_raw_handle());
                job as isize
            }
        };
        Ok(Kept {
            child,
            #[cfg(windows)]
            job,
        })
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        #[cfg(windows)]
        // SAFETY: the handle is ours and is closed once. Windows ends what is in it.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.job as _);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What the browser shows, for the card.
#[derive(Default)]
struct Shared {
    picture: Option<ColorImage>,
    problem: Option<String>, // it doesn't run
    error: Option<String>,   // the page itself has a mistake
    shown: bool,
    ended: bool,
}

enum Do {
    Seen,
    Size(Vec2, f32),
    Send(&'static str, Value),
    Again,
}

/// A running page. When it is dropped, all of it ends.
pub struct View {
    page: String,
    shared: Arc<Mutex<Shared>>,
    orders: Sender<Do>,
    texture: Option<egui::TextureHandle>,
    size: Vec2,
    resized: Instant,
    told: Vec2,
}

impl View {
    fn open(page: &str, size: Vec2, scale: f32, ctx: &egui::Context, texture: Option<egui::TextureHandle>) -> View {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (orders, takes) = channel();
        // (Tests start no browser, unless they are about it.)
        if !cfg!(test) || std::env::var("PREVIEW").is_ok() {
            let (page, shared, ctx) = (page.to_string(), shared.clone(), ctx.clone());
            std::thread::spawn(move || {
                let end = run(&page, size, scale, &takes, &shared, &ctx);
                let mut shared = shared.lock().unwrap();
                (shared.ended, shared.problem) = (true, end.err());
                ctx.request_repaint();
            });
        }
        View { page: page.into(), shared, orders, texture, size, resized: Instant::now(), told: size }
    }

    fn send(&self, order: Do) {
        let _ = self.orders.send(order);
    }
}

/// The talk with the browser: numbered orders out, answers and news in.
struct Line {
    socket: WebSocket<TcpStream>,
    count: u64,
}

impl Line {
    fn send(&mut self, method: &str, params: Value) -> Result<(), String> {
        self.count += 1;
        let words = json!({"id": self.count, "method": method, "params": params}).to_string();
        match self.socket.send(Message::text(words)) {
            Ok(()) => Ok(()),
            Err(tungstenite::Error::Io(error)) if waits(&error) => Ok(()),
            Err(_) => Err("The browser stopped.".into()),
        }
    }
}

fn waits(error: &std::io::Error) -> bool {
    matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)
}

/// Starts everything, and stays until the card is gone.
fn run(page: &str, size: Vec2, scale: f32, takes: &Receiver<Do>, shared: &Mutex<Shared>, ctx: &egui::Context) -> Result<(), String> {
    let video = page.strip_prefix("video:").map(PathBuf::from);
    let place = if let Some(video) = &video { Place::File(video.clone()) } else { place(page).ok_or("This page isn't there any more.")? };
    let program = browser().ok_or("For this, Edge or Chrome has to be on your computer.")?;
    let (address, folder, _server) = match &place {
        Place::Web(address) => (address.clone(), None, None),
        Place::File(path) if video.is_some() => {
            let server = Server::open(path.parent().unwrap_or(path).to_path_buf(), Some(path.clone())).map_err(|error| format!("The video could not be opened: {error}"))?;
            (format!("http://127.0.0.1:{}/", server.port), None, Some(server))
        }
        Place::File(path) => {
            let folder = path.parent().unwrap_or(path).to_path_buf();
            let server = Server::open(folder.clone(), None).map_err(|error| format!("The page could not be opened: {error}"))?;
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("index.html");
            (format!("http://127.0.0.1:{}/{}", server.port, crate::addons::encode(name)), Some(folder), Some(server))
        }
    };
    // An empty profile of its own, thrown away afterwards.
    let mut code = [0u8; 8];
    let _ = getrandom::fill(&mut code);
    let profile = Profile(crate::space::data_dir().join("preview").join(u64::from_le_bytes(code).to_string()));
    std::fs::create_dir_all(&profile.0).map_err(|error| error.to_string())?;
    let mut command = Command::new(program);
    command.args(["--headless=new", "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync", "--disable-background-networking", "--disable-component-update", "--disable-default-apps", "--disable-features=msEdgeSidebarV2,Translate", "--autoplay-policy=no-user-gesture-required", "--hide-scrollbars", "--force-color-profile=srgb"]);
    if video.is_none() {
        command.arg("--mute-audio");
    }
    let mut wide = std::ffi::OsString::from("--user-data-dir=");
    wide.push(&profile.0);
    command.arg(wide).arg("about:blank");
    let _kept = Kept::start(&mut command).map_err(|error| format!("The browser didn't start: {error}"))?;

    // It writes down where it listens.
    let start = Instant::now();
    let port = loop {
        if let Some(port) = std::fs::read_to_string(profile.0.join("DevToolsActivePort")).ok().and_then(|words| words.lines().next().and_then(|line| line.parse::<u16>().ok())) {
            break port;
        }
        if start.elapsed() > Duration::from_secs(25) || matches!(takes.try_recv(), Err(TryRecvError::Disconnected)) {
            return Err("The browser didn't answer.".into());
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    let target = loop {
        let list = ureq::get(format!("http://127.0.0.1:{port}/json/list")).call().ok().and_then(|mut answer| answer.body_mut().read_to_string().ok()).and_then(|words| serde_json::from_str::<Value>(&words).ok());
        let found = list.as_ref().and_then(Value::as_array).and_then(|all| all.iter().find(|one| one["type"] == "page")).and_then(|one| one["webSocketDebuggerUrl"].as_str());
        if let Some(found) = found {
            break found.to_string();
        }
        if start.elapsed() > Duration::from_secs(25) {
            return Err("The browser didn't answer.".into());
        }
        std::thread::sleep(Duration::from_millis(60));
    };
    let stream = TcpStream::connect(("127.0.0.1", port)).map_err(|error| error.to_string())?;
    let _ = stream.set_nodelay(true);
    let (socket, _) = tungstenite::client::client(target.as_str(), stream).map_err(|_| "The browser didn't answer.")?;
    let _ = socket.get_ref().set_read_timeout(Some(Duration::from_millis(8)));
    let mut line = Line { socket, count: 0 };
    let measure = |line: &mut Line, size: Vec2, scale: f32| {
        line.send("Emulation.setDeviceMetricsOverride", json!({"width": size.x as u32, "height": size.y as u32, "deviceScaleFactor": scale, "mobile": false}))?;
        line.send("Page.stopScreencast", json!({}))?;
        line.send("Page.startScreencast", json!({"format": "jpeg", "quality": 85, "maxWidth": (size.x * scale) as u32, "maxHeight": (size.y * scale) as u32}))
    };
    line.send("Page.enable", json!({}))?;
    line.send("Runtime.enable", json!({}))?;
    line.send("Browser.setDownloadBehavior", json!({"behavior": "deny"}))?;
    line.send("Emulation.setFocusEmulationEnabled", json!({"enabled": true}))?;
    measure(&mut line, size, scale)?;
    line.send("Page.navigate", json!({"url": address}))?;

    let ours = |url: &str| url.is_empty() || url.starts_with("about:") || url.starts_with("chrome-error:") || crate::preview::place(url).is_some();
    let (mut seen, mut looked) = (Instant::now(), Instant::now());
    let mut newest = folder.as_deref().map(changed);
    loop {
        loop {
            match takes.try_recv() {
                Ok(Do::Seen) => seen = Instant::now(),
                Ok(Do::Size(size, scale)) => measure(&mut line, size, scale)?,
                Ok(Do::Send(method, params)) => line.send(method, params)?,
                Ok(Do::Again) => {
                    shared.lock().unwrap().error = None;
                    line.send("Page.navigate", json!({"url": address}))?;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        if seen.elapsed() > REST {
            return Ok(());
        }
        // An AI changed a file: the page is loaded again.
        if let (Some(folder), true) = (&folder, looked.elapsed() > Duration::from_millis(900)) {
            looked = Instant::now();
            let now = changed(folder);
            if newest != Some(now) {
                newest = Some(now);
                shared.lock().unwrap().error = None;
                line.send("Page.reload", json!({"ignoreCache": true}))?;
            }
        }
        let words = match line.socket.read() {
            Ok(Message::Text(words)) => words,
            Ok(_) => continue,
            Err(tungstenite::Error::Io(error)) if waits(&error) => continue,
            Err(_) => return Err("The browser stopped.".into()),
        };
        let Ok(news) = serde_json::from_str::<Value>(&words) else { continue };
        let params = &news["params"];
        match news["method"].as_str().unwrap_or("") {
            "Page.screencastFrame" => {
                line.send("Page.screencastFrameAck", json!({"sessionId": params["sessionId"]}))?;
                let bytes = from_base64(params["data"].as_str().unwrap_or(""));
                if let Ok(picture) = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg) {
                    let picture = picture.to_rgba8();
                    let picture = ColorImage::from_rgba_unmultiplied([picture.width() as usize, picture.height() as usize], &picture);
                    let mut shared = shared.lock().unwrap();
                    (shared.picture, shared.shown) = (Some(picture), true);
                    drop(shared);
                    ctx.request_repaint();
                }
            }
            "Runtime.exceptionThrown" => {
                let details = &params["exceptionDetails"];
                let words = details["exception"]["description"].as_str().or(details["text"].as_str()).unwrap_or("The page has a mistake");
                let row = details["lineNumber"].as_u64().map_or(String::new(), |row| format!(" (line {})", row + 1));
                shared.lock().unwrap().error = Some(format!("{}{row}", crate::ai::first_line(words, 160)));
                ctx.request_repaint();
            }
            // A page that asks something would stand still.
            "Page.javascriptDialogOpening" => line.send("Page.handleJavaScriptDialog", json!({"accept": true}))?,
            "Page.frameNavigated" if params["frame"]["parentId"].is_null() && !ours(params["frame"]["url"].as_str().unwrap_or("")) => {
                shared.lock().unwrap().error = Some("Other websites open in your browser, not here".into());
                line.send("Page.navigate", json!({"url": address}))?;
            }
            _ => {}
        }
    }
}

struct Profile(PathBuf);

impl Drop for Profile {
    fn drop(&mut self) {
        // The browser holds some of its files for another moment.
        for _ in 0..25 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(120));
        }
    }
}

/// When something in this folder changed last, and how many files there are.
fn changed(folder: &Path) -> (Option<SystemTime>, usize) {
    let (mut newest, mut count, mut open) = (None, 0, vec![(folder.to_path_buf(), 0)]);
    while let Some((folder, deep)) = open.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || ["node_modules", "target"].contains(&name.as_str()) || count > 3000 {
                continue;
            }
            let Ok(about) = entry.metadata() else { continue };
            if about.is_dir() {
                if deep < 5 {
                    open.push((entry.path(), deep + 1));
                }
            } else {
                count += 1;
                newest = newest.max(about.modified().ok());
            }
        }
    }
    (newest, count)
}

fn from_base64(words: &str) -> Vec<u8> {
    let (mut bytes, mut bits, mut much) = (Vec::with_capacity(words.len() / 4 * 3), 0u32, 0);
    for sign in words.bytes() {
        let value = match sign {
            b'A'..=b'Z' => sign - b'A',
            b'a'..=b'z' => sign - b'a' + 26,
            b'0'..=b'9' => sign - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        bits = bits << 6 | value as u32;
        much += 6;
        if much >= 8 {
            much -= 8;
            bytes.push((bits >> much) as u8);
        }
    }
    bytes
}

// ---- Your mouse and keys

/// How a browser calls a key: its name, its place on the keyboard, and its old number.
fn key_name(key: Key, shift: bool) -> Option<(String, String, u32)> {
    let named = |name: &str, code: &str, number: u32| Some((name.to_string(), code.to_string(), number));
    match key {
        Key::ArrowLeft => named("ArrowLeft", "ArrowLeft", 37),
        Key::ArrowUp => named("ArrowUp", "ArrowUp", 38),
        Key::ArrowRight => named("ArrowRight", "ArrowRight", 39),
        Key::ArrowDown => named("ArrowDown", "ArrowDown", 40),
        Key::Enter => named("Enter", "Enter", 13),
        Key::Space => named(" ", "Space", 32),
        Key::Tab => named("Tab", "Tab", 9),
        Key::Backspace => named("Backspace", "Backspace", 8),
        Key::Delete => named("Delete", "Delete", 46),
        Key::Home => named("Home", "Home", 36),
        Key::End => named("End", "End", 35),
        Key::PageUp => named("PageUp", "PageUp", 33),
        Key::PageDown => named("PageDown", "PageDown", 34),
        _ => {
            let name = key.name();
            let sign = name.chars().next().filter(|_| name.len() == 1)?;
            if sign.is_ascii_uppercase() {
                named(&if shift { sign.to_string() } else { sign.to_lowercase().to_string() }, &format!("Key{sign}"), sign as u32)
            } else {
                sign.is_ascii_digit().then(|| (sign.to_string(), format!("Digit{sign}"), sign as u32))
            }
        }
    }
}

fn hands_on(ui: &Ui, view: &View, response: &egui::Response, size: Vec2) {
    let spot = |pos: egui::Pos2| ((pos - response.rect.min) / response.rect.size() * size).max(Vec2::ZERO);
    let (events, held, modifiers) = ui.input(|input| (input.events.clone(), input.pointer.primary_down(), input.modifiers));
    let bits = modifiers.alt as u32 | (modifiers.ctrl as u32) << 1 | (modifiers.shift as u32) << 3;
    let mouse = |kind: &str, at: Vec2, button: &str, held: bool, clicks: u32| Do::Send("Input.dispatchMouseEvent", json!({"type": kind, "x": at.x, "y": at.y, "button": button, "buttons": held as u32, "clickCount": clicks, "modifiers": bits}));
    let mine = response.has_focus();
    // (Where the mouse is on the card, also when the canvas is stretched.)
    let layer = ui.ctx().layer_transform_from_global(ui.layer_id()).unwrap_or_default();
    for event in events {
        match event {
            egui::Event::PointerMoved(pos) if response.hovered() || response.is_pointer_button_down_on() => {
                view.send(mouse("mouseMoved", spot(layer * pos), if held { "left" } else { "none" }, held, 0));
            }
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. } if response.contains_pointer() || (!pressed && mine) => {
                view.send(mouse(if pressed { "mousePressed" } else { "mouseReleased" }, spot(layer * pos), "left", pressed, 1));
            }
            egui::Event::Key { key, pressed, .. } if mine && key != Key::Escape => {
                if let Some((name, code, number)) = key_name(key, modifiers.shift) {
                    let mut what = json!({"type": if pressed { "rawKeyDown" } else { "keyUp" }, "key": name, "code": code, "windowsVirtualKeyCode": number, "modifiers": bits});
                    view.send(Do::Send("Input.dispatchKeyEvent", what.clone()));
                    if pressed && key == Key::Enter {
                        (what["type"], what["text"]) = ("char".into(), "\r".into());
                        view.send(Do::Send("Input.dispatchKeyEvent", what));
                    }
                }
            }
            egui::Event::Text(words) if mine => view.send(Do::Send("Input.dispatchKeyEvent", json!({"type": "char", "text": words}))),
            egui::Event::Paste(words) if mine => view.send(Do::Send("Input.insertText", json!({"text": words}))),
            _ => {}
        }
    }
    let wheel = ui.input(|input| input.smooth_scroll_delta);
    if response.contains_pointer() && wheel != Vec2::ZERO && let Some(pos) = response.hover_pos() {
        let at = spot(pos);
        view.send(Do::Send("Input.dispatchMouseEvent", json!({"type": "mouseWheel", "x": at.x, "y": at.y, "deltaX": -wheel.x, "deltaY": -wheel.y, "modifiers": bits})));
        ui.input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
    }
}

// ---- The card

pub fn show(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let id = Id::unique(("preview", card.id));
    // A file you picked in the window for it.
    let picked = card.live.page_pick.lock().unwrap().take();
    if let Some(path) = picked {
        (card.text, card.live.runs, card.live.view) = (path.display().to_string(), true, None);
    }
    if card.text.trim().is_empty() {
        ui.add_space(10.0 * k);
        ui.label(RichText::new("What should run here?").font(look::bold(14.0 * k)).color(look.text));
        ui.label(RichText::new("A page on this computer: a file, or the address an AI gave you.").font(text(12.5 * k)).color(look.dim));
        let mut typed: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        let field = ui.add(TextEdit::singleline(&mut typed).id(id.with("box")).font(text(13.0 * k)).desired_width(f32::INFINITY).margin(egui::Margin::symmetric((9.0 * k) as i8, (6.0 * k) as i8)).hint_text("localhost:3000 or a path to index.html"));
        let enter = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) && !typed.trim().is_empty();
        let wrong = id.with("wrong");
        if enter {
            match place(&typed) {
                Some(Place::Web(address)) => (card.text, card.live.runs) = (address, true),
                Some(Place::File(path)) => (card.text, card.live.runs) = (path.display().to_string(), true),
                None => _ = ui.data_mut(|data| data.insert_temp(wrong, true)),
            }
        } else if field.changed() {
            ui.data_mut(|data| data.insert_temp(wrong, false));
        }
        ui.data_mut(|data| data.insert_temp(id, typed));
        if ui.data(|data| data.get_temp(wrong)).unwrap_or(false) {
            ui.label(RichText::new("Only pages on this computer run here, like localhost:3000 or a file that ends with .html.").font(text(12.0 * k)).color(look::RED));
        }
        if look::button(ui, "Pick a file", false, k).clicked() && !cfg!(test) {
            let (pick, ctx) = (card.live.page_pick.clone(), ui.ctx().clone());
            let ask = move || {
                *pick.lock().unwrap() = rfd::FileDialog::new().add_filter("Pages", &["html", "htm"]).pick_file();
                ctx.request_repaint();
            };
            if cfg!(target_os = "macos") { ask() } else { _ = std::thread::spawn(ask) }
        }
        return;
    }

    // The row at the top: what it is, again, and in your real browser.
    ui.horizontal(|ui| {
        ui.set_height(24.0 * k);
        ui.spacing_mut().item_spacing.x = 4.0 * k;
        if icon_button(ui, Icon::Again, 24.0 * k, "Load it again").clicked() {
            match &card.live.view {
                Some(view) if !view.shared.lock().unwrap().ended => view.send(Do::Again),
                _ => (card.live.runs, card.live.view) = (true, None),
            }
        }
        if icon_button(ui, Icon::Pencil, 24.0 * k, "Another page").clicked() {
            (card.live.runs, card.live.view) = (false, None);
            card.text.clear();
        }
        if card.live.runs && icon_button(ui, Icon::Stop, 24.0 * k, "Stop it").clicked() {
            (card.live.runs, card.live.view) = (false, None);
        }
        let name = match place(&card.text) {
            Some(Place::File(path)) => crate::ai::short(&path.display().to_string()),
            _ => card.text.clone(),
        };
        ui.add(egui::Label::new(RichText::new(name).font(text(12.0 * k)).color(look.faint)).truncate()).on_hover_text("Runs only on this computer, without sound");
    });
    let error = card.live.view.as_ref().and_then(|view| view.shared.lock().unwrap().error.clone());
    let below = if error.is_some() { 24.0 * k } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size((ui.available_size() - vec2(0.0, below)).max(vec2(60.0, 40.0)), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The running page"));
    ui.painter().rect_filled(rect, 8.0 * k, look.side);

    if !card.live.runs {
        if let Some(texture) = card.live.view.as_ref().and_then(|view| view.texture.as_ref()) {
            egui::Image::new(texture).corner_radius(8.0 * k).paint_at(ui, rect);
        }
        let warm = look::warm(ui, &response);
        ui.painter().circle_filled(rect.center(), (27.0 + 2.0 * warm) * k, look.main);
        look::lively(ui.painter(), rect.center() + vec2(1.5 * k, 0.0), 24.0 * k, Icon::Play, look.back, warm, look::pressed(ui, &response));
        ui.painter().text(rect.center() + vec2(0.0, 48.0 * k), Align2::CENTER_CENTER, "Run it", text(13.0 * k), look.dim);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            card.live.runs = true;
        }
        return;
    }

    let page = card.text.clone();
    running(ui, card, &page, rect, &response, k);
    if let Some(error) = error {
        ui.add(egui::Label::new(RichText::new(error).font(text(12.0 * k)).color(look::RED)).truncate());
    }
}

/// A video, in the card for photos and videos.
pub fn play(ui: &mut Ui, card: &mut Card, path: &Path, rect: Rect, response: &egui::Response, k: f32) {
    running(ui, card, &format!("video:{}", path.display()), rect, response, k);
}

fn running(ui: &mut Ui, card: &mut Card, page: &str, rect: Rect, response: &egui::Response, k: f32) {
    let look = now();
    // As big as on the canvas, so zooming out makes it smaller and not different.
    let size = (rect.size() / k).round().max(vec2(120.0, 90.0));
    let scale = (ui.ctx().pixels_per_point() * k).clamp(1.0, 2.0);
    let old = card.live.view.take();
    let mut view = match old {
        Some(view) if view.page == page && !view.shared.lock().unwrap().ended => view,
        Some(view) if view.page == page && view.shared.lock().unwrap().problem.is_some() => view, // it can't run
        other => View::open(page, size, scale, ui.ctx(), other.and_then(|view| view.texture)),
    };
    view.send(Do::Seen);
    ui.ctx().request_repaint_after(Duration::from_secs(4));
    if view.size != size {
        (view.size, view.resized) = (size, Instant::now());
    }
    if view.told != size {
        if view.resized.elapsed() > Duration::from_millis(250) {
            view.told = size;
            view.send(Do::Size(size, scale));
        }
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    let (new, problem, shown) = {
        let mut shared = view.shared.lock().unwrap();
        (shared.picture.take(), shared.problem.clone(), shared.shown)
    };
    if let Some(picture) = new {
        match &mut view.texture {
            Some(texture) => texture.set(picture, egui::TextureOptions::LINEAR),
            none => *none = Some(ui.ctx().load_texture("preview", picture, egui::TextureOptions::LINEAR)),
        }
    }
    if let Some(texture) = &view.texture {
        egui::Image::new(texture).corner_radius(8.0 * k).tint(if shown { Color32::WHITE } else { Color32::from_gray(120) }).paint_at(ui, rect);
    }
    if let Some(problem) = problem {
        ui.painter().rect_filled(rect, 8.0 * k, look.side);
        let words = ui.painter().layout(problem, text(13.0 * k), look.dim, rect.width() - 40.0 * k);
        ui.painter().galley(rect.center() - words.size() / 2.0, words, look.dim);
    } else if !shown {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Starting...", text(13.0 * k), look.dim);
    }
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    if response.has_focus() {
        // The arrows and Tab belong to the page. Esc gives them back.
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false }));
        ui.painter().rect_stroke(rect, 8.0 * k, egui::Stroke::new(1.5 * k, look.text), egui::StrokeKind::Inside);
    }
    hands_on(ui, &view, response, size);
    card.live.view = Some(view);
}

impl Velora {
    /// "See it running" under an answer: a card next to the chat, or the one that shows this page already.
    pub fn open_preview(&mut self, chat: u64, page: &str) {
        let known = self.canvas().cards.iter().find(|card| card.ai == KEY && card.text == page).map(|card| card.id);
        let id = match known {
            Some(id) => id,
            None => {
                let rect = self.canvas().card(chat).map_or(Rect::from_min_size(pos2(0.0, 0.0), Vec2::ZERO), Card::rect);
                let id = self.add(Kind::Widget, KEY, pos2(rect.right() + 60.0 + SIZE.0 / 2.0, rect.center().y));
                if let Some(card) = self.card(id) {
                    (card.text, card.parent) = (page.into(), chat);
                }
                id
            }
        };
        if let Some(card) = self.card(id) {
            card.live.runs = true;
            card.live.view.iter().for_each(|view| view.send(Do::Again));
        }
        if self.panes().is_empty() {
            self.go_to(id);
        }
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pages_of_this_computer() {
        for good in ["localhost:3000", "http://127.0.0.1:8080/a?b=c", "https://localhost/x"] {
            assert!(matches!(place(good), Some(Place::Web(_))), "{good}");
        }
        for bad in ["https://example.com", "http://localhost.evil.com:80", "http://localhost@evil.com", "http://127.0.0.1:80@evil.com/", "file:///C:/x.html", "javascript:1", "x.html", "C:/nothing/there.html"] {
            assert_eq!(place(bad), None, "{bad}");
        }
        assert_eq!(from_base64("Zm9vYg=="), b"foob");
        assert_eq!(key_name(Key::A, false), Some(("a".into(), "KeyA".into(), 65)));
        assert_eq!(key_name(Key::Num3, false), Some(("3".into(), "Digit3".into(), 51)));
    }

    #[test]
    fn it_gives_out_one_folder_and_no_secrets() {
        let folder = crate::space::data_dir().join("preview-site");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("site/js")).unwrap();
        for (name, words) in [("site/index.html", "<h1>Hi"), ("site/js/a b.js", "1"), ("site/.env", "KEY"), ("site/server.key", "KEY"), ("outside.txt", "no")] {
            std::fs::write(folder.join(name), words).unwrap();
        }
        let site = folder.join("site").canonicalize().unwrap();
        for good in ["/", "/index.html?x=1", "/js/a%20b.js"] {
            assert!(wanted(&site, good).is_some(), "{good}");
        }
        for bad in ["/.env", "/%2eenv", "/server.key", "/../outside.txt", "/..%2foutside.txt", "/..%5coutside.txt", "/C:/Windows/win.ini", "/js/no.js"] {
            assert_eq!(wanted(&site, bad), None, "{bad}");
        }
        let server = Server::open(site.clone(), None).unwrap();
        let ask = |host: &str| {
            let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
            write!(stream, "GET / HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).unwrap();
            answer
        };
        assert!(ask(&format!("127.0.0.1:{}", server.port)).ends_with("<h1>Hi"));
        assert!(ask("evil.com").starts_with("HTTP/1.1 404"), "another name for this computer");
        // Which page an answer is about.
        let index = site.join("index.html");
        assert_eq!(page_of("It runs on http://localhost:5173/.", &[]).as_deref(), Some("http://localhost:5173/"));
        assert_eq!(page_of("Done", &[site.join("js/a b.js")]), Some(index.display().to_string()));
        assert_eq!(page_of("Done", &[folder.join("outside.txt")]), None);
        std::fs::write(site.join("package.json"), "{\"scripts\": {\"dev\": \"vite\"}}").unwrap();
        assert_eq!(page_of("Done", &[index]), None, "it needs its own program");
    }
}
