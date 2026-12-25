//! Skills, plugins and connections. A skill is a folder with a SKILL.md: a text that teaches an AI how to do
//! something. A connection is a tool server (MCP). A plugin is a bundle of both.
//!
//! Skills live in ~/.velora-canvas/skills and work with every AI. You always see what is inside before you add it.
//! Programs that a plugin wants to run by itself ("hooks") are never added.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::ai::{Ai, Server, first_line, text};
use crate::app::Velora;
use crate::space::{Connection, data_dir};
use crate::usage::News;

pub fn own_ais() -> Vec<Ai> {
    Vec::new()
}

/// Lists that Anthropic and OpenAI look after themselves.
const VERIFIED: [(&str, &str, &str); 4] = [
    ("anthropics/skills", "Anthropic", "skills/"),
    ("openai/skills", "OpenAI", "skills/.curated/"),
    ("anthropics/claude-plugins-official", "Anthropic's list", ".claude-plugin/marketplace.json"),
    ("openai/plugins", "OpenAI's list", ".agents/plugins/marketplace.json"),
];
const MOST_FILES: usize = 300;
const MOST_BYTES: u64 = 25_000_000;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Skill {
    pub folder: String,
    pub name: String,
    pub about: String,
}

/// Something you could add.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Entry {
    pub name: String,
    pub about: String,
    pub by: String,
    pub repo: String, // "owner/name" on GitHub
    pub rev: String,  // which version of it
    pub path: String, // the folder in it; empty: all of it
    pub verified: bool,
    pub server: Option<Server>, // for an extension: the connection it brings
}

impl Entry {
    /// What it is, in one word. Nobody says it about something found on GitHub.
    pub fn kind(&self) -> &'static str {
        match () {
            _ if self.server.is_some() => "Extension",
            _ if self.by.ends_with("'s list") => "Plugin",
            _ if self.verified => "Skill",
            _ => "",
        }
    }
}

/// Where a list is from.
#[derive(Clone, Copy, PartialEq)]
pub enum From {
    Verified,
    GitHub,
    Extensions,
}

/// What an entry would bring.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inside {
    pub skills: Vec<(String, Vec<String>)>, // the skill's folder, and its files
    pub servers: Vec<Server>,
    pub left_out: Vec<String>, // in words: "2 hooks"
    pub text: String,          // what the first skill says
    pub bytes: u64,
}

pub enum Found {
    List(From, Result<Vec<Entry>, String>),
    Inside(Entry, Result<Inside, String>),
    Added(Result<(String, Vec<Server>), String>),
}

#[derive(Default)]
pub struct Store {
    pub verified: Option<Result<Vec<Entry>, String>>,
    pub other: Option<Result<Vec<Entry>, String>>,
    pub loading: bool,
    pub find: String,
    pub link: String,
    pub open: Option<(Entry, Option<Result<Inside, String>>)>,
    pub news: String, // the last thing that happened
    pub extensions: Option<Result<Vec<Entry>, String>>,
    pub panel: bool, // the panel at the right is open
    pub tab: usize,
    pub kind: usize, // 0: all, 1: skills, 2: plugins
}

pub fn skills_dir() -> PathBuf {
    data_dir().join("skills")
}

/// The name and the description at the top of a SKILL.md.
pub fn head(source: &str) -> (String, String) {
    let mut lines = source.trim_start_matches('\u{feff}').lines();
    let (mut name, mut about, mut last) = (String::new(), String::new(), "");
    if lines.next().map(str::trim) != Some("---") {
        return (name, about);
    }
    for line in lines.take_while(|line| line.trim() != "---") {
        let value = |line: &str| line.split_once(':').map_or("", |(_, value)| value).trim().trim_matches(['"', '\'']).to_string();
        if line.starts_with("name:") {
            (name, last) = (value(line), "name");
        } else if line.starts_with("description:") {
            (about, last) = (value(line), "about");
            if ["|", ">", "|-", ">-"].contains(&about.as_str()) {
                about.clear();
            }
        } else if line.starts_with([' ', '\t']) && last == "about" {
            about = format!("{about} {}", line.trim()).trim().to_string();
        } else {
            last = "";
        }
    }
    (name, about)
}

pub fn skills() -> Vec<Skill> {
    let mut all: Vec<Skill> = std::fs::read_dir(skills_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let folder = entry.file_name().to_string_lossy().to_string();
            let (name, about) = head(&std::fs::read_to_string(entry.path().join("SKILL.md")).ok()?);
            Some(Skill { name: if name.is_empty() { folder.clone() } else { name }, folder, about })
        })
        .collect();
    all.sort_by_key(|skill| skill.name.to_lowercase());
    all
}

/// A path from the internet may only lead to a place inside the folder it is for.
fn safe(path: &str) -> bool {
    !path.is_empty() && !path.contains([':', '\\']) && Path::new(path).components().all(|part| matches!(part, Component::Normal(_)))
}

pub fn get(url: &str, most: u64) -> Result<Vec<u8>, String> {
    // The encryption of your own system, with its list of who can be trusted.
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(25))).https_only(true).tls_config(tls).build().into();
    let answer = agent.get(url).header("User-Agent", "velora-canvas").call();
    let mut answer = answer.map_err(|error| match error {
        ureq::Error::StatusCode(404) => "GitHub doesn't have that.".to_string(),
        ureq::Error::StatusCode(403 | 429) => "GitHub wants a short break. Try again in a few minutes.".into(),
        ureq::Error::StatusCode(code) => format!("GitHub answered with error {code}."),
        _ => "No connection to GitHub.".into(),
    })?;
    answer.body_mut().with_config().limit(most).read_to_vec().map_err(|_| "That is too big, or the connection broke.".into())
}

pub fn json(url: &str) -> Result<Value, String> {
    serde_json::from_slice(&get(url, 20_000_000)?).map_err(|_| "GitHub's answer can't be read.".into())
}

fn raw(repo: &str, rev: &str, path: &str) -> String {
    let path: Vec<String> = path.split('/').map(encode).collect();
    format!("https://raw.githubusercontent.com/{repo}/{rev}/{}", path.join("/"))
}

pub fn encode(words: &str) -> String {
    words.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect()
}

/// "https://github.com/owner/name/tree/main/skills/x" and shorter ones.
pub fn read_link(link: &str) -> Option<Entry> {
    let link = link.trim().trim_end_matches('/');
    let link = link.strip_prefix("https://").or(link.strip_prefix("http://")).unwrap_or(link);
    let link = link.strip_prefix("www.").unwrap_or(link).strip_prefix("github.com/").unwrap_or(link);
    let parts: Vec<&str> = link.split(['?', '#']).next()?.split('/').collect();
    let fine = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let (owner, name) = (parts.first()?, parts.get(1)?.trim_end_matches(".git"));
    if !fine(owner) || !fine(name) || owner.contains('.') {
        return None;
    }
    let (rev, path) = match parts.get(2) {
        Some(&("tree" | "blob")) => (parts.get(3)?.to_string(), parts[4..].join("/")),
        _ => ("HEAD".into(), String::new()),
    };
    let path = path.trim_end_matches("SKILL.md").trim_end_matches('/').to_string();
    if !fine(&rev) || (!path.is_empty() && !safe(&path)) {
        return None;
    }
    Some(Entry { name: path.rsplit('/').next().filter(|last| !last.is_empty()).unwrap_or(name).into(), by: owner.to_string(), repo: format!("{owner}/{name}"), rev, path, ..Default::default() })
}

/// The plugins of a marketplace file.
fn read_list(list: &Value, repo: &str, by: &str) -> Vec<Entry> {
    let plugins = list["plugins"].as_array().into_iter().flatten();
    plugins
        .filter_map(|plugin| {
            let source = &plugin["source"];
            let clean = |path: &str| path.trim_start_matches("./").trim_matches('/').to_string();
            let mut entry = match source["url"].as_str() {
                Some(url) => Entry { path: clean(source["path"].as_str().unwrap_or("")), ..read_link(url)? },
                None => Entry { repo: repo.into(), rev: "HEAD".into(), path: clean(source.as_str().or(source["path"].as_str())?), ..Default::default() },
            };
            if let Some(rev) = source["sha"].as_str().or(source["ref"].as_str()).filter(|rev| !rev.contains("..") && !rev.contains([' ', '?', '#'])) {
                entry.rev = rev.into();
            }
            let name = [&plugin["displayName"], &plugin["interface"]["displayName"], &plugin["name"]].into_iter().find_map(Value::as_str)?;
            let maker = plugin["author"]["name"].as_str().unwrap_or("");
            entry.name = name.into();
            entry.about = first_line(plugin["description"].as_str().or(plugin["category"].as_str()).unwrap_or(""), 400);
            entry.by = if maker.is_empty() { by.into() } else { format!("{maker}, in {by}") };
            entry.verified = true;
            (entry.path.is_empty() || safe(&entry.path)).then_some(entry)
        })
        .collect()
}

fn verified() -> Result<Vec<Entry>, String> {
    let mut threads = Vec::new();
    for (repo, by, place) in VERIFIED {
        threads.push(std::thread::spawn(move || -> Result<Vec<Entry>, String> {
            if place.ends_with(".json") {
                let list = serde_json::from_slice(&get(&raw(repo, "HEAD", place), 5_000_000)?).map_err(|_| "This list can't be read.")?;
                return Ok(read_list(&list, repo, by));
            }
            let tree = json(&format!("https://api.github.com/repos/{repo}/git/trees/HEAD?recursive=1"))?;
            let paths = tree["tree"].as_array().into_iter().flatten().filter_map(|file| file["path"].as_str()?.strip_suffix("/SKILL.md")).filter(|path| path.starts_with(place));
            let entries: Vec<Entry> = paths.map(|path| Entry { name: path.rsplit('/').next().unwrap_or(path).into(), by: by.into(), repo: repo.into(), rev: "HEAD".into(), path: path.into(), verified: true, ..Default::default() }).collect();
            // Eight at a time: what each one is for stands in its own file.
            let mut done = Vec::new();
            for some in entries.chunks(8) {
                let run = some.iter().cloned().map(|mut entry| {
                    std::thread::spawn(move || {
                        let source = get(&raw(&entry.repo, &entry.rev, &format!("{}/SKILL.md", entry.path)), 500_000).unwrap_or_default();
                        entry.about = head(&String::from_utf8_lossy(&source)).1;
                        entry
                    })
                });
                done.extend(run.collect::<Vec<_>>().into_iter().filter_map(|run| run.join().ok()));
            }
            Ok(done)
        }));
    }
    let results: Vec<_> = threads.into_iter().filter_map(|thread| thread.join().ok()).collect();
    let mut all: Vec<Entry> = results.iter().flatten().flatten().cloned().collect();
    match results.into_iter().find_map(Result::err) {
        Some(why) if all.is_empty() => Err(why),
        _ => {
            all.sort_by_key(|entry| entry.name.to_lowercase());
            Ok(all)
        }
    }
}

/// The public list of the people who make MCP. Everybody can put something in it.
fn extensions(words: &str) -> Result<Vec<Entry>, String> {
    let list = json(&format!("https://registry.modelcontextprotocol.io/v0/servers?limit=100&version=latest&search={}", encode(words))).map_err(|why| why.replace("GitHub", "The list"))?;
    Ok(read_extensions(&list))
}

/// Only those that work without a key: Velora has no place to keep one.
fn read_extensions(list: &Value) -> Vec<Entry> {
    let free = |all: &Value| !all.as_array().into_iter().flatten().any(|one| one["isRequired"] == true);
    let fine = |word: &str| !word.is_empty() && !word.starts_with('-') && word.chars().all(|c| c.is_ascii_alphanumeric() || "@/-_.".contains(c));
    let one = |item: &Value| {
        let server = &item["server"];
        let whole = server["name"].as_str()?;
        let name: String = whole.rsplit('/').next()?.chars().map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '-' }).collect();
        let web = server["remotes"].as_array().into_iter().flatten().find(|remote| remote["type"] == "streamable-http" && free(&remote["headers"])).and_then(|remote| remote["url"].as_str()).filter(|url| url.starts_with("https://") && !url.contains(['{', ' ', '"', '\'']));
        let program = server["packages"].as_array().into_iter().flatten().find_map(|package| {
            let (id, version) = (package["identifier"].as_str()?, package["version"].as_str()?);
            if !fine(id) || !fine(version) || !free(&package["environmentVariables"]) || !free(&package["packageArguments"]) || !free(&package["runtimeArguments"]) || package["transport"]["type"] != "stdio" {
                return None;
            }
            match package["registryType"].as_str()? {
                "npm" => Some(("npx", vec!["-y".to_string(), format!("{id}@{version}")])),
                "pypi" => Some(("uvx", vec![format!("{id}@{version}")])),
                _ => None,
            }
        });
        let made = match (web, program) {
            (Some(url), _) => Server { name: name.clone(), command: String::new(), args: Vec::new(), url: url.into() },
            (_, Some((command, args))) => Server { name: name.clone(), command: command.into(), args, url: String::new() },
            _ => return None,
        };
        let page = server["repository"]["url"].as_str().and_then(read_link).unwrap_or_default();
        let maker = whole.split('/').next().unwrap_or("");
        Some(Entry { name: server["title"].as_str().unwrap_or(&name).into(), about: first_line(server["description"].as_str().unwrap_or(""), 400), by: maker.into(), repo: page.repo, rev: "HEAD".into(), server: Some(made), ..Default::default() })
    };
    list["servers"].as_array().into_iter().flatten().filter_map(one).filter(|entry| entry.server.as_ref().is_some_and(|server| !server.name.is_empty() && server.name != "velora")).collect()
}

fn search(words: &str, what: &str) -> Result<Vec<Entry>, String> {
    let found = json(&format!("https://api.github.com/search/repositories?q={}&sort=stars&per_page=40", encode(&format!("{words} {what} in:name,description,topics,readme"))))?;
    let entry = |repo: &Value| {
        Some(Entry { about: first_line(repo["description"].as_str().unwrap_or(""), 300), by: format!("{}, {} stars", repo["owner"]["login"].as_str()?, repo["stargazers_count"]), ..read_link(repo["full_name"].as_str()?)? })
    };
    Ok(found["items"].as_array().into_iter().flatten().filter_map(entry).collect())
}

/// Reads which files an entry has. Nothing is written yet.
fn look_inside(entry: &Entry) -> Result<Inside, String> {
    let tree = json(&format!("https://api.github.com/repos/{}/git/trees/{}?recursive=1", entry.repo, encode(&entry.rev)))?;
    let start = if entry.path.is_empty() { String::new() } else { format!("{}/", entry.path) };
    let files: Vec<(String, u64)> = tree["tree"].as_array().into_iter().flatten().filter(|file| file["type"] == "blob" && file["mode"] != "120000").filter_map(|file| Some((file["path"].as_str()?.to_string(), file["size"].as_u64()?))).filter(|(path, _)| path.starts_with(&start) && safe(path)).collect();
    let mut inside = sort(&files, &start);
    let config = files.iter().find(|(path, _)| *path == format!("{start}.mcp.json"));
    if let Some((path, _)) = config {
        let config: Value = serde_json::from_slice(&get(&raw(&entry.repo, &entry.rev, path), 500_000)?).unwrap_or_default();
        inside.servers = servers(&config);
    }
    if let Some((folder, _)) = inside.skills.first() {
        let path = if folder.is_empty() { "SKILL.md".into() } else { format!("{folder}/SKILL.md") };
        inside.text = String::from_utf8_lossy(&get(&raw(&entry.repo, &entry.rev, &path), 500_000)?).chars().take(20_000).collect();
    }
    Ok(inside)
}

fn sort(files: &[(String, u64)], start: &str) -> Inside {
    let mut inside = Inside::default();
    let folders: Vec<&str> = files.iter().filter_map(|(path, _)| if path == "SKILL.md" { Some("") } else { path.strip_suffix("/SKILL.md") }).collect();
    for folder in &folders {
        // (A skill in another skill belongs to the outer one.)
        if folders.iter().any(|other| other != folder && (other.is_empty() || folder.starts_with(&format!("{other}/")))) {
            continue;
        }
        let of = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let own: Vec<_> = files.iter().filter(|(path, _)| path.starts_with(&of)).collect();
        inside.bytes += own.iter().map(|(_, size)| size).sum::<u64>();
        inside.skills.push((folder.to_string(), own.iter().map(|(path, _)| path.clone()).collect()));
    }
    for (place, one, many) in [("hooks/", "a hook", "hooks"), ("agents/", "an agent", "agents"), ("commands/", "a command", "commands")] {
        match files.iter().filter(|(path, _)| path.starts_with(&format!("{start}{place}"))).count() {
            0 => {}
            1 => inside.left_out.push(one.into()),
            _ => inside.left_out.push(many.into()),
        }
    }
    inside
}

/// The tool servers in a .mcp.json.
pub fn servers(config: &Value) -> Vec<Server> {
    let list = config["mcpServers"].as_object().or(config.as_object());
    let one = |(name, server): (&String, &Value)| {
        let args = server["args"].as_array().into_iter().flatten().filter_map(|arg| arg.as_str().map(String::from)).collect();
        let (command, url) = (text(&server["command"]), text(&server["url"]));
        let whole = format!("{command}{args:?}", args = &args as &Vec<String>);
        // One that is a file of the plugin itself wouldn't be found.
        let good = !whole.contains("CLAUDE_PLUGIN_ROOT") && (!command.is_empty() || url.starts_with("https://"));
        good.then(|| Server { name: name.chars().filter(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).collect(), command, args, url })
    };
    list.into_iter().flatten().filter_map(one).filter(|server| !server.name.is_empty() && server.name != "velora").collect()
}

/// Downloads the skills of an entry.
fn add(entry: &Entry, inside: &Inside) -> Result<(String, Vec<Server>), String> {
    let count: usize = inside.skills.iter().map(|(_, files)| files.len()).sum();
    if count > MOST_FILES || inside.bytes > MOST_BYTES {
        return Err(format!("That is too big: {count} files, {} MB.", inside.bytes / 1_000_000));
    }
    for (folder, files) in &inside.skills {
        let last = folder.rsplit('/').next().filter(|last| !last.is_empty()).unwrap_or(&entry.name);
        let name: String = last.chars().map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '-' }).collect();
        // Everything is loaded next to the place first, so a broken connection leaves nothing half done.
        let (place, new) = (skills_dir().join(&name), skills_dir().join(format!(".new-{name}")));
        let _ = std::fs::remove_dir_all(&new);
        for file in files {
            let inner = file.strip_prefix(folder.as_str()).unwrap_or(file).trim_start_matches('/');
            if !safe(inner) {
                continue;
            }
            let bytes = get(&raw(&entry.repo, &entry.rev, file), MOST_BYTES)?;
            let to = new.join(inner);
            to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&to, bytes)).map_err(|error| error.to_string())?;
        }
        let _ = std::fs::write(new.join(".from"), format!("https://github.com/{}/tree/{}/{folder}", entry.repo, entry.rev));
        let _ = std::fs::remove_dir_all(&place);
        std::fs::rename(&new, &place).map_err(|error| error.to_string())?;
    }
    let what = match (inside.skills.len(), inside.servers.len()) {
        (0, 0) => return Err("There is nothing in it that Velora can use.".into()),
        (0, _) => "Its connection is in your list. Turn it on there when you want it.".to_string(),
        (1, _) => format!("{} is ready. Every chat can use it from its next message on.", entry.name),
        (many, _) => format!("{many} skills are ready. Every chat can use them from its next message on."),
    };
    Ok((what, inside.servers.clone()))
}

impl Velora {
    pub fn skills_folder(&self) -> Option<PathBuf> {
        skills().iter().any(|skill| !self.saved.skills_off.contains(&skill.folder)).then(skills_dir)
    }

    /// What a chat is told about your skills. It reads the rest itself when one fits.
    pub fn about_skills(&self) -> String {
        let on: Vec<Skill> = skills().into_iter().filter(|skill| !self.saved.skills_off.contains(&skill.folder)).take(60).collect();
        if on.is_empty() {
            return String::new();
        }
        let lines: Vec<String> = on.iter().map(|skill| format!("- {}: {} ({})", skill.name, first_line(&skill.about, 300), skills_dir().join(&skill.folder).join("SKILL.md").display())).collect();
        format!("\n\nThe user's skills. When a task fits one, read its SKILL.md first and follow it:\n{}", lines.join("\n"))
    }

    fn in_background(&mut self, work: impl FnOnce() -> Found + Send + 'static) {
        self.store.loading = true;
        let (send, ctx) = (self.desk.send.clone(), self.ctx.clone());
        if cfg!(test) {
            return;
        }
        std::thread::spawn(move || {
            let _ = send.send(News::Found(work()));
            ctx.request_repaint();
        });
    }

    pub fn load_verified(&mut self) {
        if self.store.verified.is_none() && !self.store.loading {
            self.in_background(|| Found::List(From::Verified, verified()));
        }
    }

    pub fn search_github(&mut self, words: String) {
        self.store.news.clear();
        match read_link(&words) {
            Some(entry) if words.contains('/') => self.look_at(entry),
            _ => {
                let what = if self.store.kind == 2 { "claude plugin" } else { "skill" };
                self.in_background(move || Found::List(From::GitHub, search(&words, what)));
            }
        }
    }

    pub fn search_extensions(&mut self, words: String) {
        self.store.news.clear();
        self.in_background(move || Found::List(From::Extensions, extensions(&words)));
    }

    pub fn look_at(&mut self, entry: Entry) {
        self.store.news.clear();
        if let Some(server) = &entry.server {
            let inside = Inside { servers: vec![server.clone()], ..Default::default() };
            self.store.open = Some((entry, Some(Ok(inside))));
            return;
        }
        self.store.open = Some((entry.clone(), None));
        self.in_background(move || {
            let inside = look_inside(&entry);
            Found::Inside(entry, inside)
        });
    }

    pub fn add_entry(&mut self, entry: Entry, inside: Inside) {
        self.in_background(move || Found::Added(add(&entry, &inside)));
    }

    pub fn found_news(&mut self, found: Found) {
        self.store.loading = false;
        match found {
            Found::List(From::Verified, list) => self.store.verified = Some(list),
            Found::List(From::Extensions, list) => self.store.extensions = Some(list),
            Found::List(From::GitHub, list) => self.store.other = Some(list),
            Found::Inside(entry, inside) => {
                if self.store.open.as_ref().is_some_and(|(open, _)| *open == entry) {
                    self.store.open = Some((entry, Some(inside)));
                }
            }
            Found::Added(Ok((words, servers))) => {
                (self.store.open, self.store.news) = (None, words);
                for server in servers {
                    self.add_server(server);
                }
                self.save();
            }
            Found::Added(Err(why)) => self.store.news = why,
        }
    }

    /// A new connection starts switched off: it is a program, and it runs as soon as it is on.
    pub fn add_server(&mut self, server: Server) {
        self.saved.servers.retain(|other| other.server.name != server.name);
        self.saved.servers.push(Connection { server, on: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_top_of_a_skill() {
        assert_eq!(head("---\nname: pdf\ndescription: >\n  Reads PDFs\n  and fills them\nlicense: MIT\n---\n# x"), ("pdf".into(), "Reads PDFs and fills them".into()));
        assert_eq!(head("---\nname: \"a\"\ndescription: 'b: c'\n---"), ("a".into(), "b: c".into()));
        assert_eq!(head("no top"), Default::default());
    }

    #[test]
    fn reads_links() {
        let entry = read_link("https://github.com/some-one/tools/tree/main/skills/pdf/").unwrap();
        assert_eq!((entry.repo.as_str(), entry.rev.as_str(), entry.path.as_str(), entry.name.as_str()), ("some-one/tools", "main", "skills/pdf", "pdf"));
        assert_eq!(read_link("github.com/a/b.git").unwrap().repo, "a/b");
        for bad in ["https://evil.example/a/b", "a", "https://github.com/a/b/tree/main/../../x", "https://github.com/a b/c"] {
            assert_eq!(read_link(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_a_list() {
        let list = json!({"plugins": [
            {"name": "one", "source": "./plugins/one", "description": "First"},
            {"name": "two", "displayName": "Two", "author": {"name": "Maker"}, "source": {"source": "git-subdir", "url": "https://github.com/x/y.git", "path": "p/two", "sha": "abc"}},
            {"name": "bad", "source": "../../secret"}]});
        let entries = read_list(&list, "a/b", "List");
        assert_eq!(entries.len(), 2);
        assert_eq!((entries[0].repo.as_str(), entries[0].path.as_str()), ("a/b", "plugins/one"));
        assert_eq!((entries[1].repo.as_str(), entries[1].rev.as_str(), entries[1].by.as_str()), ("x/y", "abc", "Maker, in List"));
    }

    #[test]
    fn sorts_a_plugin_and_leaves_hooks_out() {
        let files = ["p/skills/a/SKILL.md", "p/skills/a/x/SKILL.md", "p/skills/b/SKILL.md", "p/skills/b/run.py", "p/hooks/hooks.json", "p/README.md"].map(|path| (path.to_string(), 10));
        let inside = sort(&files, "p/");
        assert_eq!(inside.skills.iter().map(|(folder, files)| (folder.as_str(), files.len())).collect::<Vec<_>>(), [("p/skills/a", 2), ("p/skills/b", 2)]);
        assert_eq!((inside.left_out, inside.bytes), (vec!["a hook".to_string()], 40));
        let servers = servers(&json!({"mcpServers": {"good": {"command": "npx", "args": ["thing"]}, "own": {"command": "${CLAUDE_PLUGIN_ROOT}/x"}, "web": {"type": "http", "url": "https://a.b/mcp"}, "velora": {"command": "x"}}}));
        assert_eq!(servers.iter().map(|server| server.name.as_str()).collect::<Vec<_>>(), ["good", "web"]);
    }

    #[test]
    fn reads_extensions_that_need_no_key() {
        let server = |name: &str, more: Value| {
            let mut server = json!({"name": name, "description": "x"});
            more.as_object().unwrap().iter().for_each(|(key, value)| server[key] = value.clone());
            json!({"server": server})
        };
        let npm = |id: &str, needs: bool| json!({"packages": [{"registryType": "npm", "identifier": id, "version": "1.0.0", "transport": {"type": "stdio"}, "environmentVariables": [{"name": "KEY", "isRequired": needs}]}]});
        let list = json!({"servers": [
            server("a.b/polls", json!({"title": "Polls", "remotes": [{"type": "streamable-http", "url": "https://example.com/mcp"}]})),
            server("a.b/files", npm("@a/files", false)),
            server("a.b/secret", npm("@a/secret", true)),
            server("a.b/trick", npm("--eval x", false)),
            server("a.b/open", json!({"remotes": [{"type": "streamable-http", "url": "http://example.com/mcp"}]})),
        ]});
        let all = read_extensions(&list);
        assert_eq!(all.iter().map(|entry| (entry.name.as_str(), entry.kind())).collect::<Vec<_>>(), [("Polls", "Extension"), ("files", "Extension")]);
        assert_eq!(all[1].server.as_ref().unwrap().args, ["-y", "@a/files@1.0.0"]);
    }

    #[test]
    #[ignore = "reads the public list of extensions"]
    fn the_real_extensions() {
        println!("{} without words, {} for github", extensions("").unwrap().len(), extensions("github").unwrap().len());
    }

    #[test]
    #[ignore = "reads the public lists on GitHub"]
    fn the_real_lists() {
        let all = verified().unwrap();
        println!("{} entries, {} with a description", all.len(), all.iter().filter(|entry| !entry.about.is_empty()).count());
        let entry = all.iter().find(|entry| entry.repo == "anthropics/skills" && entry.name == "brand-guidelines").unwrap();
        let inside = look_inside(entry).unwrap();
        assert_eq!(inside.skills.len(), 1);
        add(entry, &inside).unwrap();
        assert!(skills().iter().any(|skill| skill.folder == "brand-guidelines" && !skill.about.is_empty()));
        let _ = std::fs::remove_dir_all(skills_dir());
        println!("{} found by search", search("pdf", "skill").unwrap().len());
    }
}
