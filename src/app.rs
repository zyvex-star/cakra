use crate::mentions;
use crate::{
    agent::{self, AgentHandle},
    commands::{self, Cmd},
    config::Config,
    logo,
    logo::{Theme, THEMES},
    providers::{self, Kind, ProviderDef, State},
    sessions::{self, Session},
    shell::{
        exec,
        policy::{split_segments, Decision, Policy},
    },
    skills, tools, ui,
};
use anyhow::Result;
use ratatui::{
    crossterm::{
        event::{
            self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event, KeyCode,
            KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
        },
        execute,
    },
    style::Color,
    DefaultTerminal,
};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::{mpsc, Notify};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Plan,
    Build,
}

pub enum Entry {
    User(String),
    Assistant(String),
    Tool { title: String, body: String, ok: bool },
    System(String),
    Error(String),
}

pub struct Pending {
    pub rpc_id: Value,
    pub name: String,
    pub args: Value,
    pub title: String,
    pub detail: String,
    pub can_always: bool,
}

pub struct Item {
    pub label: String,
    pub detail: String,
    pub value: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickerKind {
    Provider,
    Model,
    Theme,
    Session,
}

pub struct Picker {
    pub kind: PickerKind,
    pub title: String,
    pub items: Vec<Item>,
    pub filter: String,
    pub sel: usize,
    pub top: usize,
    pub loading: bool,
    pub note: String,
}

impl Picker {
    pub fn visible(&self) -> Vec<&Item> {
        let f = self.filter.to_lowercase();
        self.items
            .iter()
            .filter(|i| f.is_empty() || i.label.to_lowercase().contains(&f) || i.detail.to_lowercase().contains(&f))
            .collect()
    }
}

pub struct KeyInput {
    pub provider: &'static ProviderDef,
    pub value: String,
}

pub enum AppEvent {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Paste(String),
    Tick,
    Agent(Value),
    AgentLog(String),
    AgentExit,
    ShellLine(String),
    ToolDone { rpc_id: Value, title: String, result: Result<String, String> },
    Note(String),
}

pub struct App {
    pub cfg: Config,
    pub cwd: PathBuf,
    policy: Policy,
    session_allow: Vec<String>,
    allow_edits: bool,
    pub entries: Vec<Entry>,
    pub input: String,
    pub cursor: usize,
    history: Vec<String>,
    hist_idx: Option<usize>,
    pub scroll: usize,
    pub mode: Mode,
    pub busy: bool,
    pub tick: usize,
    pub pending: Option<Pending>,
    pub live: Vec<String>,
    pub running_cancel: Option<Arc<Notify>>,
    pub provider: &'static ProviderDef,
    pub model: String,
    state: State,
    pub theme: usize,
    pub notice: Option<(String, bool)>,
    pub picker: Option<Picker>,
    pub keyinput: Option<KeyInput>,
    pub slash_sel: usize,
    pub slash_top: usize,
    pub skills: Vec<skills::Skill>,
    pub mention_sel: usize,
    pub mention_top: usize,
    mention_off: bool,
    pub tool_calls: usize,
    pub session_id: String,
    pub session_title: String,
    session_created: u64,
    messages: Vec<Value>,
    agent: Option<AgentHandle>,
    events_tx: mpsc::UnboundedSender<AppEvent>,
    streaming: bool,
    pub should_quit: bool,
}

fn tail(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut i = s.len() - max;
    while !s.is_char_boundary(i) {
        i += 1;
    }
    format!("…{}", &s[i..])
}

impl App {
    fn new(
        cfg: Config,
        cwd: PathBuf,
        agent: Option<AgentHandle>,
        events_tx: mpsc::UnboundedSender<AppEvent>,
        err: Option<String>,
        resume: Option<Session>,
    ) -> Self {
        let cfg_warn = cfg.warnings.first().cloned();
        let policy = Policy::new(cfg.shell.allow.clone(), cfg.shell.ask.clone(), cfg.shell.deny.clone());
        let state = providers::load_state();
        let (provider, from_cfg) = providers::initial(&cfg.agent.provider, &state);
        let model = if from_cfg && !cfg.agent.model.is_empty() {
            cfg.agent.model.clone()
        } else {
            state.models.get(provider.id).cloned().unwrap_or_else(|| provider.default_model.to_string())
        };
        let (provider, model) =
            match resume.as_ref().and_then(|s| providers::find(&s.provider).map(|d| (d, s.model.clone()))) {
                Some((d, m)) if providers::is_ready(d) && !m.is_empty() => (d, m),
                _ => (provider, model),
            };
        let (session_id, session_title, session_created, entries, messages, mode) = match &resume {
            Some(s) => (
                s.id.clone(),
                s.title.clone(),
                s.created,
                Self::values_to_entries(&s.entries),
                s.messages.clone(),
                if s.mode == "plan" { Mode::Plan } else { Mode::Build },
            ),
            None => (sessions::new_id(), String::new(), sessions::now(), vec![], vec![], Mode::Build),
        };
        let theme = THEMES.iter().position(|t| t.name == state.theme).unwrap_or(0);
        let skills_list = skills::list(&cwd);
        Self {
            cfg,
            cwd,
            policy,
            session_allow: vec![],
            allow_edits: false,
            entries,
            input: String::new(),
            cursor: 0,
            history: vec![],
            hist_idx: None,
            scroll: 0,
            mode,
            busy: false,
            tick: 0,
            pending: None,
            live: vec![],
            running_cancel: None,
            provider,
            model,
            state,
            theme,
            notice: err.map(|e| (e, true)).or_else(|| cfg_warn.map(|w| (w, true))),
            picker: None,
            keyinput: None,
            slash_sel: 0,
            slash_top: 0,
            skills: skills_list,
            mention_sel: 0,
            mention_top: 0,
            mention_off: false,
            tool_calls: 0,
            session_id,
            session_title,
            session_created,
            messages,
            agent,
            events_tx,
            streaming: false,
            should_quit: false,
        }
    }

    pub fn theme(&self) -> &'static Theme {
        &THEMES[self.theme]
    }
    pub fn accent(&self) -> Color {
        self.theme().accent()
    }
    pub fn label(&self) -> String {
        format!("{} · {}", self.provider.name, if self.model.is_empty() { "(pilih model)" } else { &self.model })
    }
    pub fn is_home(&self) -> bool {
        self.entries.is_empty() && self.running_cancel.is_none() && !self.busy
    }
    pub fn slash_matches(&self) -> Vec<&'static Cmd> {
        if self.input.starts_with('/') && self.picker.is_none() && self.keyinput.is_none() && self.pending.is_none() {
            commands::matches(&self.input[1..])
        } else {
            vec![]
        }
    }

    fn mention_active(&self) -> bool {
        !self.mention_off
            && !self.input.starts_with('/')
            && !self.input.starts_with('!')
            && self.picker.is_none()
            && self.keyinput.is_none()
            && self.pending.is_none()
    }

    /// Skill yang cocok dengan token `@...` di kiri kursor (kosong bila tidak sedang mengetik mention).
    pub fn mention_matches(&self) -> Vec<skills::Skill> {
        if !self.mention_active() {
            return vec![];
        }
        match mentions::active_token(&self.input, self.cursor) {
            Some((_, _, q)) => mentions::rank(&q, &self.skills).into_iter().cloned().collect(),
            None => vec![],
        }
    }

    /// Sedang mengetik `@` tetapi belum ada skill terpasang.
    pub fn mention_hint(&self) -> bool {
        self.skills.is_empty() && self.mention_active() && mentions::active_token(&self.input, self.cursor).is_some()
    }

    fn insert_mention(&mut self, name: &str) {
        let Some((s, e, _)) = mentions::active_token(&self.input, self.cursor) else { return };
        let chars: Vec<char> = self.input.chars().collect();
        let mut out: String = chars[..s].iter().collect();
        out.push('@');
        out.push_str(name);
        let tail: String = chars[e..].iter().collect();
        if !tail.starts_with(char::is_whitespace) {
            out.push(' ');
        }
        self.cursor = out.chars().count();
        out.push_str(&tail);
        self.input = out;
        self.mention_sel = 0;
        self.mention_top = 0;
    }

    fn send_agent(&self, v: Value) -> bool {
        self.agent.as_ref().map(|a| a.send(v)).unwrap_or(false)
    }
    fn sys(&mut self, t: impl Into<String>) {
        self.entries.push(Entry::System(t.into()));
    }
    fn err(&mut self, t: impl Into<String>) {
        self.entries.push(Entry::Error(t.into()));
    }

    // ---------- provider ----------
    fn persist(&mut self) {
        self.state.provider = self.provider.id.to_string();
        self.state.theme = self.theme().name.to_string();
        self.state.models.insert(self.provider.id.to_string(), self.model.clone());
        providers::save_state(&self.state);
    }

    pub fn apply_provider(&mut self) {
        let def = self.provider;
        let key = providers::key_for(def).unwrap_or_default();
        let base = if def.id == "custom" { self.cfg.agent.base_url.clone() } else { def.base_url.to_string() };
        self.send_agent(json!({"jsonrpc":"2.0","method":"provider.set","params":{
            "id": def.id, "kind": def.kind.as_str(), "name": def.name,
            "base_url": base, "api_key": key, "model": self.model }}));
    }

    fn switch_provider(&mut self, def: &'static ProviderDef) {
        self.provider = def;
        self.model = self.state.models.get(def.id).cloned().unwrap_or_else(|| def.default_model.to_string());
        self.apply_provider();
        self.persist();
    }

    fn set_model(&mut self, id: String) {
        self.model = id;
        self.apply_provider();
        self.persist();
        let l = self.label();
        self.sys(format!("model aktif: {l}"));
    }

    fn open_providers(&mut self) {
        if self.busy {
            return self.sys("tunggu agent selesai dulu");
        }
        let mut items: Vec<(bool, Item)> = providers::PROVIDERS
            .iter()
            .map(|d| {
                let ready = providers::is_ready(d);
                let status = if d.kind == Kind::Mock {
                    "offline"
                } else if d.local {
                    "lokal"
                } else if ready {
                    "● terhubung"
                } else {
                    "○ butuh API key"
                };
                let cur = if d.id == self.provider.id { "✓ " } else { "" };
                (
                    ready && d.kind != Kind::Mock,
                    Item { label: format!("{cur}{}", d.name), detail: status.to_string(), value: d.id.to_string() },
                )
            })
            .collect();
        items.sort_by_key(|(r, _)| !*r); // yang siap dulu (stabil)
        self.picker = Some(Picker {
            kind: PickerKind::Provider,
            title: " Provider ".into(),
            items: items.into_iter().map(|(_, i)| i).collect(),
            filter: String::new(),
            sel: 0,
            top: 0,
            loading: false,
            note: "pilih provider · ketik untuk mencari".into(),
        });
    }

    fn open_models(&mut self) {
        if self.busy {
            return self.sys("tunggu agent selesai dulu");
        }
        let cur = self.model.clone();
        let mut names: Vec<String> = self.provider.models.iter().map(|s| s.to_string()).collect();
        if !cur.is_empty() && !names.contains(&cur) {
            names.insert(0, cur.clone());
        }
        let live = self.provider.kind != Kind::Mock;
        self.picker = Some(Picker {
            kind: PickerKind::Model,
            title: format!(" Model · {} ", self.provider.name),
            items: names
                .into_iter()
                .map(|n| Item {
                    detail: if n == cur { "● aktif".into() } else { String::new() },
                    label: n.clone(),
                    value: n,
                })
                .collect(),
            filter: String::new(),
            sel: 0,
            top: 0,
            loading: live,
            note: if live { "mengambil daftar model…".into() } else { String::new() },
        });
        if live {
            self.send_agent(json!({"jsonrpc":"2.0","id":"models","method":"models.list","params":{}}));
        }
    }

    fn open_themes(&mut self) {
        self.picker = Some(Picker {
            kind: PickerKind::Theme,
            title: " Tema ".into(),
            items: THEMES
                .iter()
                .enumerate()
                .map(|(i, t)| Item {
                    label: t.name.to_string(),
                    detail: if i == self.theme { "● aktif".into() } else { String::new() },
                    value: i.to_string(),
                })
                .collect(),
            filter: String::new(),
            sel: self.theme,
            top: 0,
            loading: false,
            note: String::new(),
        });
    }

    fn on_models(&mut self, r: &Value) {
        let cur = self.model.clone();
        let Some(p) = self.picker.as_mut() else { return };
        if p.kind != PickerKind::Model {
            return;
        }
        p.loading = false;
        if r["ok"].as_bool().unwrap_or(false) {
            let items: Vec<Item> = r["models"]
                .as_array()
                .map(|a| a.iter().filter_map(|m| m.as_str()).collect::<Vec<_>>())
                .unwrap_or_default()
                .into_iter()
                .map(|n| Item {
                    detail: if n == cur { "● aktif".into() } else { String::new() },
                    label: n.to_string(),
                    value: n.to_string(),
                })
                .collect();
            if items.is_empty() {
                p.note = "daftar kosong; ketik id model lalu Enter".into();
            } else {
                p.note = format!("{} model · ketik untuk mencari", items.len());
                p.items = items;
            }
        } else {
            let e: String = r["error"].as_str().unwrap_or("?").chars().take(90).collect();
            p.note = format!("gagal ambil daftar ({e}); ketik id model lalu Enter");
        }
        p.sel = 0;
        p.top = 0;
    }

    fn pick(&mut self, kind: PickerKind, val: String) {
        match kind {
            PickerKind::Theme => {
                self.theme = val.parse().unwrap_or(0).min(THEMES.len() - 1);
                self.persist();
            }
            PickerKind::Model => self.set_model(val),
            PickerKind::Session => self.load_session(&val),
            PickerKind::Provider => {
                let Some(def) = providers::find(&val) else { return };
                if providers::is_ready(def) {
                    self.switch_provider(def);
                    if def.kind != Kind::Mock {
                        self.open_models();
                    }
                } else {
                    self.keyinput = Some(KeyInput { provider: def, value: String::new() });
                }
            }
        }
    }

    // ---------- event dispatch ----------
    pub fn on_event(&mut self, ev: AppEvent) {
        match ev {
            AppEvent::Key(k) => self.on_key(k),
            AppEvent::Mouse(m) => self.on_mouse(m),
            AppEvent::Paste(s) => self.on_paste(&s),
            AppEvent::Tick => self.tick = self.tick.wrapping_add(1),
            AppEvent::Agent(v) => self.on_agent(v),
            AppEvent::AgentLog(l) => {
                if !l.trim().is_empty() {
                    self.entries.push(Entry::System(format!("[agent] {l}")));
                }
            }
            AppEvent::AgentExit => {
                self.agent = None;
                self.busy = false;
                self.err("proses agent Python berhenti. Mulai ulang cakra.");
            }
            AppEvent::ShellLine(l) => {
                if self.running_cancel.is_some() {
                    self.live.push(l);
                    if self.live.len() > 200 {
                        self.live.remove(0);
                    }
                }
            }
            AppEvent::ToolDone { rpc_id, title, result } => {
                self.running_cancel = None;
                self.live.clear();
                let (ok, body) = match &result {
                    Ok(s) => (true, s.clone()),
                    Err(e) => (false, e.clone()),
                };
                self.entries.push(Entry::Tool { title, body: tail(&body, 4000), ok });
                self.respond(rpc_id, result);
            }
            AppEvent::Note(n) => {
                self.skills = skills::list(&self.cwd);
                if n.starts_with("gagal") {
                    self.err(n);
                } else {
                    self.sys(n);
                }
            }
        }
    }

    fn on_agent(&mut self, v: Value) {
        let Some(method) = v["method"].as_str() else {
            // balasan request (mis. models.list)
            if v["result"]["models"].is_array() || v["result"]["error"].is_string() {
                let r = v["result"].clone();
                self.on_models(&r);
            }
            return;
        };
        let p = &v["params"];
        match method {
            "info" => {
                let n = p["skills"].as_u64().unwrap_or(0);
                if !self.cfg.warnings.is_empty() {
                    return; // peringatan config proyek lebih penting daripada status
                }
                self.notice = Some(if self.provider.kind == Kind::Mock {
                    ("belum ada provider terhubung · ketik /connect".to_string(), false)
                } else {
                    (format!("siap · {} · {n} skill", self.label()), false)
                });
            }
            "stream.delta" => {
                let t = p["text"].as_str().unwrap_or("");
                match (self.streaming, self.entries.last_mut()) {
                    (true, Some(Entry::Assistant(s))) => s.push_str(t),
                    _ => self.entries.push(Entry::Assistant(t.to_string())),
                }
                self.streaming = true;
            }
            "tool.call" => {
                self.streaming = false;
                self.tool_calls += 1;
                self.handle_tool(v["id"].clone(), p);
            }
            "error" => {
                let m = p["message"].as_str().unwrap_or("error").to_string();
                self.err(m);
            }
            "history" => {
                self.messages = p["messages"].as_array().cloned().unwrap_or_default();
                self.save_session();
            }
            "session.done" => {
                self.busy = false;
                self.streaming = false;
            }
            _ => {}
        }
    }

    // ---------- tool handling ----------
    fn respond(&self, rpc_id: Value, result: Result<String, String>) {
        if rpc_id.is_null() {
            return;
        }
        let (ok, out) = match result {
            Ok(s) => (true, s),
            Err(e) => (false, e),
        };
        self.send_agent(json!({"jsonrpc":"2.0","id":rpc_id,"result":{"ok":ok,"output":out}}));
    }

    fn reject(&mut self, rpc_id: Value, name: &str, args: &Value, why: &str) {
        self.entries.push(Entry::Tool { title: tools::title(name, args), body: why.to_string(), ok: false });
        self.respond(rpc_id, Err(why.to_string()));
    }

    fn handle_tool(&mut self, rpc_id: Value, p: &Value) {
        let name = p["name"].as_str().unwrap_or("").to_string();
        let args = p["args"].clone();
        const PLAN_MSG: &str = "mode PLAN aktif (read-only). Minta pengguna menekan Tab untuk beralih ke mode BUILD.";

        match name.as_str() {
            "read" => {
                let inside = tools::target(&self.cwd, &args).map(|t| tools::inside(&self.cwd, &t)).unwrap_or(true);
                if inside {
                    self.execute(rpc_id, &name, args);
                } else {
                    self.ask(rpc_id, name, args, false);
                }
            }
            "write" | "edit" => {
                if self.mode == Mode::Plan {
                    return self.reject(rpc_id, &name, &args, PLAN_MSG);
                }
                let inside = tools::target(&self.cwd, &args).map(|t| tools::inside(&self.cwd, &t)).unwrap_or(false);
                if inside && self.allow_edits {
                    self.execute(rpc_id, &name, args);
                } else {
                    self.ask(rpc_id, name, args, inside);
                }
            }
            "bash" => {
                let cmd = args["command"].as_str().unwrap_or("").to_string();
                match self.policy.decide_with(&cmd, &self.session_allow) {
                    Decision::Deny => self.reject(rpc_id, &name, &args, "command diblokir oleh policy shell"),
                    Decision::Allow => self.execute(rpc_id, &name, args),
                    Decision::Ask => {
                        if self.mode == Mode::Plan {
                            return self.reject(rpc_id, &name, &args, PLAN_MSG);
                        }
                        let single = split_segments(&cmd).len() == 1 && !cmd.contains("$(") && !cmd.contains('`');
                        self.ask(rpc_id, name, args, single);
                    }
                }
            }
            other => {
                let msg = format!("tool tidak dikenal: {other}");
                self.respond(rpc_id, Err(msg));
            }
        }
    }

    fn ask(&mut self, rpc_id: Value, name: String, args: Value, can_always: bool) {
        let title = match name.as_str() {
            "bash" => "Jalankan command shell?",
            "write" => "Tulis file?",
            "edit" => "Edit file?",
            _ => "Izinkan aksi ini?",
        }
        .to_string();
        let detail = tools::preview(&name, &args);
        self.pending = Some(Pending { rpc_id, name, args, title, detail, can_always });
    }

    fn execute(&mut self, rpc_id: Value, name: &str, args: Value) {
        match name {
            "bash" => {
                let cmd = args["command"].as_str().unwrap_or("").to_string();
                self.run_bash(rpc_id, cmd);
            }
            "read" | "write" | "edit" => {
                let r = match name {
                    "read" => tools::read(&self.cwd, &args),
                    "write" => tools::write(&self.cwd, &args),
                    _ => tools::edit(&self.cwd, &args),
                };
                let (ok, body) = match &r {
                    Ok(s) => (true, s.clone()),
                    Err(e) => (false, e.clone()),
                };
                let body = if name == "read" { body.lines().take(40).collect::<Vec<_>>().join("\n") } else { body };
                self.entries.push(Entry::Tool { title: tools::title(name, &args), body, ok });
                self.respond(rpc_id, r);
            }
            _ => self.respond(rpc_id, Err(format!("tool tidak dikenal: {name}"))),
        }
    }

    fn run_bash(&mut self, rpc_id: Value, cmd: String) {
        let cancel = Arc::new(Notify::new());
        self.running_cancel = Some(cancel.clone());
        self.live.clear();
        let (secs, max) = (self.cfg.shell.timeout_secs, self.cfg.shell.max_output);
        let cwd = self.cwd.clone();
        let ev = self.events_tx.clone();
        let (ltx, mut lrx) = mpsc::unbounded_channel::<String>();
        let ev_live = ev.clone();
        tokio::spawn(async move {
            while let Some(l) = lrx.recv().await {
                let _ = ev_live.send(AppEvent::ShellLine(l));
            }
        });
        let title = tools::title("bash", &json!({ "command": cmd }));
        tokio::spawn(async move {
            let result = match exec::run(&cmd, &cwd, secs, max, Some(ltx), cancel).await {
                Ok(r) => {
                    let text = r.render(secs);
                    if r.ok() {
                        Ok(text)
                    } else {
                        Err(text)
                    }
                }
                Err(e) => Err(format!("gagal menjalankan: {e}")),
            };
            let _ = ev.send(AppEvent::ToolDone { rpc_id, title, result });
        });
    }

    // ---------- mouse & paste ----------
    fn on_mouse(&mut self, m: MouseEvent) {
        let up = matches!(m.kind, MouseEventKind::ScrollUp);
        let down = matches!(m.kind, MouseEventKind::ScrollDown);
        if !up && !down {
            return;
        }
        if let Some(p) = self.picker.as_mut() {
            let n = p.visible().len();
            p.sel = if up { p.sel.saturating_sub(3) } else { (p.sel + 3).min(n.saturating_sub(1)) };
        } else if !self.slash_matches().is_empty() {
            let n = self.slash_matches().len();
            self.slash_sel = if up { self.slash_sel.saturating_sub(2) } else { (self.slash_sel + 2).min(n - 1) };
        } else if !self.mention_matches().is_empty() {
            let n = self.mention_matches().len();
            self.mention_sel = if up { self.mention_sel.saturating_sub(2) } else { (self.mention_sel + 2).min(n - 1) };
        } else if up {
            self.scroll += 3;
        } else {
            self.scroll = self.scroll.saturating_sub(3);
        }
    }

    fn on_paste(&mut self, s: &str) {
        let one: String = s.replace("\r\n", " ").replace(['\n', '\r'], " ");
        if let Some(k) = self.keyinput.as_mut() {
            k.value.push_str(one.trim());
        } else if let Some(p) = self.picker.as_mut() {
            p.filter.push_str(&one);
            p.sel = 0;
        } else {
            for c in one.chars() {
                self.insert_char(c);
            }
        }
    }

    // ---------- keyboard ----------
    fn byte_idx(&self, chars: usize) -> usize {
        self.input.char_indices().nth(chars).map(|(i, _)| i).unwrap_or(self.input.len())
    }

    fn insert_char(&mut self, c: char) {
        let b = self.byte_idx(self.cursor);
        self.input.insert(b, c);
        self.cursor += 1;
        self.slash_sel = 0;
        self.mention_sel = 0;
        self.mention_off = false;
        self.slash_top = 0;
    }

    fn on_key(&mut self, k: KeyEvent) {
        if k.kind != KeyEventKind::Press {
            return;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && k.code == KeyCode::Char('c') {
            match &self.running_cancel {
                Some(c) => c.notify_one(),
                None => self.should_quit = true,
            }
            return;
        }
        if ctrl && k.code == KeyCode::Char('d') {
            self.should_quit = true;
            return;
        }
        if self.pending.is_some() {
            return self.on_key_pending(k);
        }
        if self.keyinput.is_some() {
            return self.on_key_keyinput(k);
        }
        if self.picker.is_some() {
            return self.on_key_picker(k, ctrl);
        }
        let ms = self.slash_matches();
        if !ms.is_empty() {
            let sel = self.slash_sel.min(ms.len() - 1);
            match k.code {
                KeyCode::Up => return self.slash_sel = sel.saturating_sub(1),
                KeyCode::Down => return self.slash_sel = (sel + 1).min(ms.len() - 1),
                KeyCode::PageUp => return self.slash_sel = sel.saturating_sub(5),
                KeyCode::PageDown => return self.slash_sel = (sel + 5).min(ms.len() - 1),
                KeyCode::Tab => {
                    let c = ms[sel];
                    self.input = format!("/{}{}", c.name, if c.args.is_empty() { "" } else { " " });
                    self.cursor = self.input.chars().count();
                    return;
                }
                KeyCode::Enter => {
                    let c = ms[sel];
                    self.hist_idx = None;
                    if c.args.is_empty() {
                        self.input.clear();
                        self.cursor = 0;
                        self.run_command(c.name);
                    } else {
                        self.input = format!("/{} ", c.name);
                        self.cursor = self.input.chars().count();
                    }
                    return;
                }
                KeyCode::Esc => {
                    self.input.clear();
                    self.cursor = 0;
                    return;
                }
                _ => {}
            }
        }
        let mm = self.mention_matches();
        if !mm.is_empty() {
            let sel = self.mention_sel.min(mm.len() - 1);
            match k.code {
                KeyCode::Up => return self.mention_sel = sel.saturating_sub(1),
                KeyCode::Down => return self.mention_sel = (sel + 1).min(mm.len() - 1),
                KeyCode::PageUp => return self.mention_sel = sel.saturating_sub(5),
                KeyCode::PageDown => return self.mention_sel = (sel + 5).min(mm.len() - 1),
                KeyCode::Tab | KeyCode::Enter => {
                    let name = mm[sel].name.clone();
                    return self.insert_mention(&name);
                }
                KeyCode::Esc => return self.mention_off = true,
                _ => {}
            }
        }
        match k.code {
            KeyCode::Esc => match &self.running_cancel {
                Some(c) => c.notify_one(),
                None => {
                    self.input.clear();
                    self.cursor = 0;
                }
            },
            KeyCode::Tab => self.toggle_mode(),
            KeyCode::Enter => self.submit(),
            KeyCode::Backspace => {
                if self.cursor > 0 {
                    let b = self.byte_idx(self.cursor - 1);
                    self.input.remove(b);
                    self.cursor -= 1;
                    self.slash_sel = 0;
                    self.mention_sel = 0;
                    self.mention_off = false;
                }
            }
            KeyCode::Delete => {
                if self.cursor < self.input.chars().count() {
                    let b = self.byte_idx(self.cursor);
                    self.input.remove(b);
                    self.slash_sel = 0;
                    self.mention_sel = 0;
                    self.mention_off = false;
                }
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.input.chars().count()),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.input.chars().count(),
            KeyCode::PageUp => self.scroll += 10,
            KeyCode::PageDown => self.scroll = self.scroll.saturating_sub(10),
            KeyCode::Up => self.history_move(true),
            KeyCode::Down => self.history_move(false),
            KeyCode::Char(c) if !ctrl => self.insert_char(c),
            _ => {}
        }
    }

    fn toggle_mode(&mut self) {
        self.mode = if self.mode == Mode::Plan { Mode::Build } else { Mode::Plan };
    }

    fn history_move(&mut self, up: bool) {
        if self.history.is_empty() {
            return;
        }
        let idx = match (self.hist_idx, up) {
            (None, true) => self.history.len() - 1,
            (Some(i), true) => i.saturating_sub(1),
            (Some(i), false) if i + 1 < self.history.len() => i + 1,
            _ => {
                self.hist_idx = None;
                self.input.clear();
                self.cursor = 0;
                return;
            }
        };
        self.hist_idx = Some(idx);
        self.input = self.history[idx].clone();
        self.cursor = self.input.chars().count();
    }

    fn on_key_pending(&mut self, k: KeyEvent) {
        let can_always = self.pending.as_ref().map(|p| p.can_always).unwrap_or(false);
        match k.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                let p = self.pending.take().unwrap();
                self.execute(p.rpc_id, &p.name, p.args);
            }
            KeyCode::Char('a') | KeyCode::Char('A') if can_always => {
                let p = self.pending.take().unwrap();
                if p.name == "bash" {
                    let cmd = p.args["command"].as_str().unwrap_or("");
                    self.session_allow.push(cmd.split_whitespace().collect::<Vec<_>>().join(" "));
                } else {
                    self.allow_edits = true;
                }
                self.execute(p.rpc_id, &p.name, p.args);
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                let p = self.pending.take().unwrap();
                self.reject(p.rpc_id, &p.name, &p.args, "ditolak oleh pengguna");
            }
            _ => {}
        }
    }

    fn on_key_keyinput(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            KeyCode::Esc => self.keyinput = None,
            KeyCode::Backspace => {
                if let Some(ki) = self.keyinput.as_mut() {
                    ki.value.pop();
                }
            }
            KeyCode::Char(c) if !ctrl => {
                if let Some(ki) = self.keyinput.as_mut() {
                    ki.value.push(c);
                }
            }
            KeyCode::Enter => {
                let ki = self.keyinput.take().unwrap();
                let key = ki.value.trim().to_string();
                if key.is_empty() {
                    return;
                }
                match providers::save_key(ki.provider.id, &key) {
                    Ok(()) => {
                        self.sys(format!("API key {} disimpan (~/.config/cakra/auth.json)", ki.provider.name));
                        self.switch_provider(ki.provider);
                        self.open_models();
                    }
                    Err(e) => self.err(format!("gagal menyimpan key: {e}")),
                }
            }
            _ => {}
        }
    }

    fn on_key_picker(&mut self, k: KeyEvent, ctrl: bool) {
        let mut p = self.picker.take().unwrap();
        let n = p.visible().len();
        let mut chosen: Option<(PickerKind, String)> = None;
        let mut close = false;
        match k.code {
            KeyCode::Esc => close = true,
            KeyCode::Up => p.sel = p.sel.saturating_sub(1),
            KeyCode::Down => p.sel = (p.sel + 1).min(n.saturating_sub(1)),
            KeyCode::PageUp => p.sel = p.sel.saturating_sub(8),
            KeyCode::PageDown => p.sel = (p.sel + 8).min(n.saturating_sub(1)),
            KeyCode::Home => p.sel = 0,
            KeyCode::End => p.sel = n.saturating_sub(1),
            KeyCode::Backspace => {
                p.filter.pop();
                p.sel = 0;
            }
            KeyCode::Char(c) if !ctrl => {
                p.filter.push(c);
                p.sel = 0;
            }
            KeyCode::Enter => {
                let vis = p.visible();
                if let Some(it) = vis.get(p.sel) {
                    chosen = Some((p.kind, it.value.clone()));
                } else if p.kind == PickerKind::Model && !p.filter.trim().is_empty() {
                    chosen = Some((p.kind, p.filter.trim().to_string()));
                }
            }
            _ => {}
        }
        if let Some((kind, val)) = chosen {
            self.pick(kind, val);
        } else if !close {
            self.picker = Some(p);
        }
    }

    // ---------- submit & commands ----------
    fn submit(&mut self) {
        let text = self.input.trim().to_string();
        self.input.clear();
        self.cursor = 0;
        self.hist_idx = None;
        self.scroll = 0;
        if text.is_empty() {
            return;
        }
        self.history.push(text.clone());
        if let Some(rest) = text.strip_prefix('/') {
            return self.slash(rest);
        }
        if let Some(cmd) = text.strip_prefix('!') {
            return self.direct_shell(cmd.trim().to_string());
        }
        let used = mentions::extract(&text, &self.skills);
        self.send_prompt(text, used);
    }

    fn send_prompt(&mut self, text: String, skills: Vec<String>) {
        if self.busy {
            return self.sys("agent masih bekerja, tunggu sebentar…");
        }
        if self.provider.kind == Kind::Mock && self.entries.is_empty() {
            self.notice = Some(("mode offline (mock): ketik /connect untuk memakai LLM sungguhan".into(), false));
        }
        if self.session_title.is_empty() {
            self.session_title = text.lines().next().unwrap_or("").chars().take(60).collect();
        }
        self.entries.push(Entry::User(text.clone()));
        let mode = if self.mode == Mode::Plan { "plan" } else { "build" };
        if !skills.is_empty() {
            self.sys(format!("skill dimuat: {}", skills.join(", ")));
        }
        if self.send_agent(
            json!({"jsonrpc":"2.0","method":"session.send","params":{"text":text,"mode":mode,"skills":skills}}),
        ) {
            self.busy = true;
        } else {
            self.err("agent tidak berjalan");
        }
    }

    fn direct_shell(&mut self, cmd: String) {
        if cmd.is_empty() {
            return;
        }
        if self.running_cancel.is_some() {
            return self.sys("masih ada command yang berjalan");
        }
        if self.policy.decide(&cmd) == Decision::Deny {
            return self.err("command diblokir oleh policy shell");
        }
        self.run_bash(Value::Null, cmd);
    }

    /// Command bertipe argumen yang diketik penuh, mis. `/skill install x`.
    fn slash(&mut self, line: &str) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["model", id] => self.set_model(id.to_string()),
            ["mode", "plan"] => self.mode = Mode::Plan,
            ["mode", "build"] => self.mode = Mode::Build,
            ["skill", "install", src, rest @ ..] => {
                let mut opts = skills::InstallOpts::default();
                let mut it = rest.iter();
                while let Some(t) = it.next() {
                    match *t {
                        "--list" | "-l" => opts.list_only = true,
                        "--skill" | "-k" => {
                            if let Some(n) = it.next() {
                                opts.only.push(n.to_string());
                            }
                        }
                        other => opts.only.push(other.to_string()), // /skill install owner/repo nama
                    }
                }
                let (src, tx) = (src.to_string(), self.events_tx.clone());
                self.sys(format!("memasang skill dari {src} …"));
                tokio::spawn(async move {
                    let tx2 = tx.clone();
                    let msg = match skills::install(&src, &opts, move |m| {
                        let _ = tx2.send(AppEvent::Note(m));
                    })
                    .await
                    {
                        Ok(o) => skills::summarize(&o),
                        Err(e) => format!("gagal memasang skill: {e}"),
                    };
                    let _ = tx.send(AppEvent::Note(msg));
                });
            }
            ["skill", "remove", name] => match skills::remove(name, &self.cwd) {
                Ok(()) => {
                    self.skills = skills::list(&self.cwd);
                    self.sys(format!("skill dihapus: {name}"))
                }
                Err(e) => self.err(format!("gagal: {e}")),
            },
            ["skill", "list"] => {
                self.run_command("skills");
            }
            [one] => {
                let canon = match *one {
                    "clear" => "new",
                    "exit" => "quit",
                    "providers" => "connect",
                    "model" => "models",
                    "resume" | "continue" => "sessions",
                    "?" => "help",
                    o => o,
                };
                if !self.run_command(canon) {
                    self.err(format!("perintah tidak dikenal: /{line} (ketik / untuk daftar)"));
                }
            }
            _ => self.err(format!("perintah tidak dikenal: /{line} (ketik / untuk daftar)")),
        }
    }

    /// Jalankan command tanpa argumen. Return false bila tidak dikenal.
    fn run_command(&mut self, name: &str) -> bool {
        match name {
            "help" => self.sys(
                "perintah (ketik / untuk palette, ↑↓ pilih, Tab lengkapi, Enter jalankan)\n\
                 /models   pilih model          /connect  hubungkan provider\n\
                 /new      sesi baru            /sessions lanjutkan sesi lama\n                 /theme    ganti tema\n\
                 /plan /build  ganti mode       /skills   daftar skill\n\
                 /skill install <sumber>        /init     buat AGENTS.md\n\
                 /export   simpan percakapan    /quit     keluar\n\
                 \n\
                 @<skill>  muat skill ke pesan (ketik @ untuk daftar)\n                 !<perintah>  jalankan shell langsung\n\
                 Tab mode · Esc batal command · PgUp/PgDn atau mouse wheel gulir\n\
                 y/a/n jawab izin · Ctrl+C keluar",
            ),
            "new" => self.new_session(),
            "sessions" => self.open_sessions(),
            "models" => self.open_models(),
            "connect" => self.open_providers(),
            "disconnect" => match providers::remove_key(self.provider.id) {
                Ok(true) => {
                    self.sys(format!("API key {} dihapus", self.provider.name));
                    if !providers::is_ready(self.provider) {
                        self.switch_provider(providers::find("mock").unwrap());
                    }
                }
                Ok(false) => self.sys("tidak ada key tersimpan untuk provider ini (mungkin dari environment variable)"),
                Err(e) => self.err(format!("gagal: {e}")),
            },
            "mode" => self.toggle_mode(),
            "plan" => self.mode = Mode::Plan,
            "build" => self.mode = Mode::Build,
            "theme" => self.open_themes(),
            "skills" => {
                let list = skills::list(&self.cwd);
                if list.is_empty() {
                    self.sys("belum ada skill. Pasang: /skill install <sumber>");
                } else {
                    let t = list
                        .iter()
                        .map(|s| format!("• {} [{}] {}", s.name, s.scope, s.description))
                        .collect::<Vec<_>>()
                        .join("\n");
                    self.sys(t);
                }
            }
            "init" => {
                self.mode = Mode::Build;
                self.send_prompt(
                    "Analisis proyek ini (struktur, bahasa, perintah build/test, konvensi kode) lalu buat atau \
                     perbarui file AGENTS.md di root proyek berisi ringkasan singkat dan instruksi untuk agent."
                        .into(),
                    vec![],
                );
            }
            "export" => self.export(),
            "status" => {
                let t = format!(
                    "sesi: {}\nprovider: {} ({})\nmodel: {}\nmode: {}\nfolder: {}\nskill: {}\ntema: {}",
                    self.session_id,
                    self.provider.name,
                    if providers::is_ready(self.provider) { "siap" } else { "belum ada key" },
                    if self.model.is_empty() { "-" } else { &self.model },
                    if self.mode == Mode::Plan { "PLAN" } else { "BUILD" },
                    self.cwd.display(),
                    self.skills.len(),
                    self.theme().name
                );
                self.sys(t);
            }
            "quit" => self.should_quit = true,
            _ => return false,
        }
        true
    }

    fn export(&mut self) {
        let mut md = String::from("# Sesi Cakra\n\n");
        for e in &self.entries {
            match e {
                Entry::User(t) => md.push_str(&format!("## Pengguna\n\n{t}\n\n")),
                Entry::Assistant(t) => md.push_str(&format!("## Cakra\n\n{t}\n\n")),
                Entry::Tool { title, body, .. } => md.push_str(&format!("```\n{title}\n{body}\n```\n\n")),
                _ => {}
            }
        }
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let name = format!("cakra-session-{secs}.md");
        match std::fs::write(self.cwd.join(&name), md) {
            Ok(()) => self.sys(format!("diekspor: {name}")),
            Err(e) => self.err(format!("gagal ekspor: {e}")),
        }
    }
}

impl App {
    pub fn has_content(&self) -> bool {
        self.entries.iter().any(|e| matches!(e, Entry::User(_)))
    }

    fn entries_to_values(&self) -> Vec<Value> {
        self.entries
            .iter()
            .filter_map(|e| match e {
                Entry::User(t) => Some(json!({"t":"user","text":t})),
                Entry::Assistant(t) => Some(json!({"t":"assistant","text":t})),
                Entry::Tool { title, body, ok } => Some(json!({"t":"tool","title":title,"body":body,"ok":ok})),
                _ => None,
            })
            .collect()
    }

    fn values_to_entries(v: &[Value]) -> Vec<Entry> {
        v.iter()
            .filter_map(|e| {
                let s = |k: &str| e[k].as_str().unwrap_or("").to_string();
                match e["t"].as_str()? {
                    "user" => Some(Entry::User(s("text"))),
                    "assistant" => Some(Entry::Assistant(s("text"))),
                    "tool" => {
                        Some(Entry::Tool { title: s("title"), body: s("body"), ok: e["ok"].as_bool().unwrap_or(true) })
                    }
                    _ => None,
                }
            })
            .collect()
    }

    pub fn save_session(&self) {
        if !self.has_content() {
            return;
        }
        let s = Session {
            id: self.session_id.clone(),
            title: self.session_title.clone(),
            cwd: self.cwd.display().to_string(),
            created: self.session_created,
            updated: sessions::now(),
            provider: self.provider.id.to_string(),
            model: self.model.clone(),
            mode: if self.mode == Mode::Plan { "plan".into() } else { "build".into() },
            entries: self.entries_to_values(),
            messages: self.messages.clone(),
        };
        let _ = sessions::save(&s);
    }

    fn new_session(&mut self) {
        self.save_session();
        self.session_id = sessions::new_id();
        self.session_title.clear();
        self.session_created = sessions::now();
        self.entries.clear();
        self.messages.clear();
        self.tool_calls = 0;
        self.scroll = 0;
        self.send_agent(json!({"jsonrpc":"2.0","method":"session.reset","params":{}}));
    }

    fn load_session(&mut self, id: &str) {
        if self.busy {
            return self.sys("tunggu agent selesai dulu");
        }
        let s = match sessions::load(id) {
            Ok(s) => s,
            Err(e) => return self.err(format!("gagal memuat sesi: {e}")),
        };
        self.save_session();
        if let Some(d) = providers::find(&s.provider) {
            if providers::is_ready(d) && !s.model.is_empty() {
                self.provider = d;
                self.model = s.model.clone();
                self.apply_provider();
            }
        }
        self.entries = Self::values_to_entries(&s.entries);
        self.messages = s.messages.clone();
        self.mode = if s.mode == "plan" { Mode::Plan } else { Mode::Build };
        self.session_id = s.id.clone();
        self.session_title = s.title.clone();
        self.session_created = s.created;
        self.tool_calls = 0;
        self.scroll = 0;
        self.send_agent(json!({"jsonrpc":"2.0","method":"session.restore","params":{"messages":s.messages}}));
        self.sys(format!("sesi dilanjutkan: {}", if s.title.is_empty() { &s.id } else { &s.title }));
    }

    fn open_sessions(&mut self) {
        if self.busy {
            return self.sys("tunggu agent selesai dulu");
        }
        let here = self.cwd.display().to_string();
        let mut all = sessions::list();
        all.sort_by_key(|s| s.cwd != here); // folder ini dulu (stabil, terbaru dulu)
        if all.is_empty() {
            return self.sys("belum ada sesi tersimpan");
        }
        let home = crate::config::home().display().to_string();
        let items = all
            .into_iter()
            .map(|s| {
                let cur = if s.id == self.session_id { "✓ " } else { "" };
                let folder = if !home.is_empty() && s.cwd.starts_with(&home) {
                    s.cwd.replacen(&home, "~", 1)
                } else {
                    s.cwd.clone()
                };
                let title = if s.title.is_empty() { "(tanpa judul)".to_string() } else { s.title.clone() };
                Item {
                    label: format!("{cur}{title}"),
                    detail: format!("{} · {}", sessions::ago(s.updated), folder),
                    value: s.id,
                }
            })
            .collect();
        self.picker = Some(Picker {
            kind: PickerKind::Session,
            title: " Sesi ".into(),
            items,
            filter: String::new(),
            sel: 0,
            top: 0,
            loading: false,
            note: "pilih sesi untuk dilanjutkan · folder ini di atas".into(),
        });
    }

    /// Ringkasan ala OpenCode saat keluar: logo ASCII, judul, cara melanjutkan.
    fn print_exit(&self) {
        let (dim, bold, rst) = ("\x1b[2m", "\x1b[1m", "\x1b[0m");
        println!();
        for (i, l) in logo::lines().iter().enumerate() {
            if let Color::Rgb(r, g, b) = self.theme().row(i, 6) {
                println!("  \x1b[38;2;{r};{g};{b}m{l}{rst}");
            }
        }
        println!();
        let title = if self.session_title.is_empty() { "(tanpa judul)" } else { &self.session_title };
        println!("  {dim}Sesi       {rst}{bold}{title}{rst}");
        println!("  {dim}Lanjutkan  {rst}cakra -s {}", self.session_id);
        println!("  {dim}Terakhir   {rst}cakra -c  {dim}(sesi terakhir di folder ini){rst}");
        println!();
    }
}

// ---------- main loop ----------
pub async fn run(cfg: Config, resume: Option<Session>) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let (tx, mut rx) = mpsc::unbounded_channel::<AppEvent>();

    let (agent, err) = match agent::spawn(&cfg, &cwd, tx.clone()) {
        Ok(a) => (Some(a), None),
        Err(e) => (None, Some(format!("agent gagal dimulai: {e}"))),
    };
    let resumed = resume.is_some();
    let mut app = App::new(cfg, cwd, agent, tx.clone(), err, resume);
    app.apply_provider();
    if resumed {
        app.send_agent(json!({"jsonrpc":"2.0","method":"session.restore","params":{"messages":app.messages}}));
        let t = if app.session_title.is_empty() { app.session_id.clone() } else { app.session_title.clone() };
        app.sys(format!("sesi dilanjutkan: {t}"));
    }

    let mut terminal = ratatui::init();
    let _ = execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste);
    let tx_in = tx.clone();
    std::thread::spawn(move || loop {
        let sent = if event::poll(Duration::from_millis(120)).unwrap_or(false) {
            match event::read() {
                Ok(Event::Key(k)) => tx_in.send(AppEvent::Key(k)),
                Ok(Event::Mouse(m)) => match m.kind {
                    MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => tx_in.send(AppEvent::Mouse(m)),
                    _ => Ok(()),
                },
                Ok(Event::Paste(s)) => tx_in.send(AppEvent::Paste(s)),
                _ => tx_in.send(AppEvent::Tick),
            }
        } else {
            tx_in.send(AppEvent::Tick)
        };
        if sent.is_err() {
            break;
        }
    });

    let res = event_loop(&mut terminal, &mut app, &mut rx).await;
    let _ = execute!(std::io::stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
    app.send_agent(json!({"jsonrpc":"2.0","method":"shutdown","params":{}}));
    app.save_session();
    if app.has_content() {
        app.print_exit();
    }
    res
}

async fn event_loop(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    rx: &mut mpsc::UnboundedReceiver<AppEvent>,
) -> Result<()> {
    loop {
        terminal.draw(|f| ui::draw(f, app))?;
        let Some(ev) = rx.recv().await else { return Ok(()) };
        app.on_event(ev);
        while let Ok(ev) = rx.try_recv() {
            app.on_event(ev);
        }
        if app.should_quit {
            return Ok(());
        }
    }
}
