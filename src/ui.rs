use crate::{
    app::{App, Entry, KeyInput, Mode, Pending, Picker},
    logo, mentions,
    skills::Skill,
};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState},
};

const PANEL: Color = Color::Rgb(30, 31, 38);
const CODE: Color = Color::Rgb(160, 205, 230);
const SPIN: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

fn dim() -> Style {
    Style::new().fg(Color::DarkGray)
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = vec![];
    for line in text.replace('\t', "    ").replace('\r', "").lines() {
        if line.is_empty() {
            out.push(String::new());
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        for ch in chars.chunks(width) {
            out.push(ch.iter().collect());
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn inline(s: &str) -> Vec<Span<'static>> {
    let mut out = vec![];
    for (i, p) in s.split('`').enumerate() {
        if i % 2 == 1 {
            out.push(Span::styled(p.to_string(), Style::new().fg(CODE)));
        } else {
            for (j, q) in p.split("**").enumerate() {
                if q.is_empty() {
                    continue;
                }
                out.push(if j % 2 == 1 {
                    Span::styled(q.to_string(), Style::new().bold())
                } else {
                    Span::raw(q.to_string())
                });
            }
        }
    }
    out
}

/// Markdown ringan: heading, bullet, blok kode, `inline code`.
fn md_push(out: &mut Vec<Line<'static>>, text: &str, w: usize, accent: Color) {
    let mut fence = false;
    for raw in text.replace('\t', "    ").replace('\r', "").lines() {
        let t = raw.trim_start();
        if t.starts_with("```") {
            fence = !fence;
            if fence {
                let lang = t.trim_start_matches('`').trim();
                if !lang.is_empty() {
                    out.push(Line::from(Span::styled(format!("┌ {lang}"), dim())));
                }
            }
            continue;
        }
        if fence {
            for c in wrap(raw, w.saturating_sub(2)) {
                out.push(Line::from(vec![Span::styled("│ ", dim()), Span::styled(c, Style::new().fg(CODE))]));
            }
            continue;
        }
        if t.starts_with('#') {
            for c in wrap(t.trim_start_matches('#').trim(), w) {
                out.push(Line::from(Span::styled(c, Style::new().fg(accent).bold())));
            }
            continue;
        }
        let line = match t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            Some(r) => format!("{}• {}", " ".repeat(raw.len() - t.len()), r),
            None => raw.to_string(),
        };
        for c in wrap(&line, w) {
            out.push(Line::from(inline(&c)));
        }
    }
}

/// Pecah teks menjadi span; token `@skill` yang valid diberi warna aksen.
fn highlight(text: &str, skills: &[Skill], base: Style, accent: Color) -> Vec<Span<'static>> {
    let mut runs: Vec<(String, bool)> = vec![];
    for ch in text.chars() {
        let ws = ch.is_whitespace();
        match runs.last_mut() {
            Some((s, w)) if *w == ws => s.push(ch),
            _ => runs.push((ch.to_string(), ws)),
        }
    }
    runs.into_iter()
        .map(|(s, ws)| {
            let st = if !ws && mentions::skill_of(&s, skills).is_some() { base.fg(accent).bold() } else { base };
            Span::styled(s, st)
        })
        .collect()
}

fn push_entry(out: &mut Vec<Line<'static>>, e: &Entry, w: usize, accent: Color, skills: &[Skill]) {
    match e {
        Entry::User(t) => {
            let tw = w.saturating_sub(3);
            out.push(Line::from(Span::styled(" ".repeat(w), Style::new().bg(PANEL))));
            for l in wrap(t, tw) {
                let pad = tw.saturating_sub(l.chars().count()) + 1;
                let mut spans = vec![Span::styled("┃ ", Style::new().fg(accent).bg(PANEL))];
                spans.extend(highlight(&l, skills, Style::new().fg(Color::White).bg(PANEL), accent));
                spans.push(Span::styled(" ".repeat(pad), Style::new().bg(PANEL)));
                out.push(Line::from(spans));
            }
            out.push(Line::from(Span::styled(" ".repeat(w), Style::new().bg(PANEL))));
        }
        Entry::Assistant(t) => {
            let mut tmp = vec![];
            md_push(&mut tmp, t, w.saturating_sub(2), accent);
            for (i, mut l) in tmp.into_iter().enumerate() {
                let pre = if i == 0 { Span::styled("◆ ", Style::new().fg(accent).bold()) } else { Span::raw("  ") };
                l.spans.insert(0, pre);
                out.push(l);
            }
        }
        Entry::System(t) => {
            for (i, l) in wrap(t, w.saturating_sub(2)).into_iter().enumerate() {
                out.push(Line::from(vec![
                    Span::styled(if i == 0 { "· " } else { "  " }, dim()),
                    Span::styled(l, dim().italic()),
                ]));
            }
        }
        Entry::Error(t) => {
            for (i, l) in wrap(t, w.saturating_sub(2)).into_iter().enumerate() {
                out.push(Line::from(vec![
                    Span::styled(if i == 0 { "! " } else { "  " }, Style::new().fg(Color::Red).bold()),
                    Span::styled(l, Style::new().fg(Color::Red)),
                ]));
            }
        }
        Entry::Tool { title, body, ok } => {
            let (m, c) = if *ok { ("✓", Color::Green) } else { ("✗", Color::Red) };
            let t: String = title.chars().take(w.saturating_sub(2)).collect();
            out.push(Line::from(vec![
                Span::styled(format!("{m} "), Style::new().fg(c)),
                Span::styled(t, Style::new().fg(Color::Yellow)),
            ]));
            let lines = wrap(body.trim_end(), w.saturating_sub(4));
            let n = lines.len();
            const SHOW: usize = 6;
            if n > SHOW {
                out.push(Line::from(Span::styled(format!("    … ({} baris di atas)", n - SHOW), dim())));
            }
            for l in lines.into_iter().skip(n.saturating_sub(SHOW)) {
                out.push(Line::from(Span::styled(format!("    {l}"), dim())));
            }
        }
    }
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let home = app.is_home();
    let input = if home { draw_home(f, app, area) } else { draw_chat_screen(f, app, area) };
    draw_popups(f, app, input, home, area);
    let accent = app.accent();
    if let Some(p) = app.picker.as_mut() {
        draw_picker(f, p, accent);
    }
    if let Some(k) = &app.keyinput {
        draw_keyinput(f, k, accent);
    }
    if let Some(p) = &app.pending {
        draw_popup(f, p, accent);
    }
}

fn row(area: Rect, y: u16) -> Rect {
    Rect { x: area.x, y: y.min(area.bottom().saturating_sub(1)), width: area.width, height: 1 }
}

// ---------- home ----------
fn draw_home(f: &mut Frame, app: &mut App, area: Rect) -> Rect {
    let accent = app.accent();
    let show_logo = area.height >= 18 && area.width >= 48;
    let logo_h: u16 = if show_logo { 6 } else { 1 };
    let total = logo_h + 2 + 1 + 4 + 3;
    let mut y = area.y + area.height.saturating_sub(total) / 2;

    if show_logo {
        for (i, l) in logo::lines().into_iter().enumerate() {
            let c = app.theme().row(i, 6);
            f.render_widget(
                Paragraph::new(Span::styled(l, Style::new().fg(c).bold())).alignment(Alignment::Center),
                row(area, y),
            );
            y += 1;
        }
    } else {
        f.render_widget(
            Paragraph::new(Span::styled("☸ C A K R A", Style::new().fg(accent).bold())).alignment(Alignment::Center),
            row(area, y),
        );
        y += 1;
    }
    y += 1;
    f.render_widget(
        Paragraph::new(Span::styled(logo::TAGLINE, dim().italic())).alignment(Alignment::Center),
        row(area, y),
    );
    y += 2;

    let w = area.width.saturating_sub(4).min(76);
    let input = Rect { x: area.x + (area.width - w) / 2, y, width: w, height: 4 };
    if input.bottom() <= area.bottom() {
        draw_input_box(f, app, input, accent);
    }
    y += 5;
    let hint = Line::from(vec![
        Span::styled("tab", Style::new().fg(accent)),
        Span::styled(" mode   ", dim()),
        Span::styled("/", Style::new().fg(accent)),
        Span::styled(" perintah   ", dim()),
        Span::styled("@", Style::new().fg(accent)),
        Span::styled(" skill   ", dim()),
        Span::styled("ctrl+c", Style::new().fg(accent)),
        Span::styled(" keluar", dim()),
    ]);
    f.render_widget(Paragraph::new(hint).alignment(Alignment::Center), row(area, y));
    if let Some((text, is_err)) = &app.notice {
        let (c, t) = if *is_err { (Color::Red, format!("! {text}")) } else { (Color::Green, format!("● {text}")) };
        f.render_widget(
            Paragraph::new(Span::styled(t, Style::new().fg(c))).alignment(Alignment::Center),
            row(area, y + 2),
        );
    }
    // footer: folder kiri, versi kanan
    let foot = row(area, area.bottom().saturating_sub(1));
    f.render_widget(Paragraph::new(Span::styled(format!(" {}", short_cwd(app)), dim())), foot);
    f.render_widget(
        Paragraph::new(Span::styled(format!("v{} ", env!("CARGO_PKG_VERSION")), dim())).alignment(Alignment::Right),
        foot,
    );
    input
}

fn short_cwd(app: &App) -> String {
    let cwd = app.cwd.display().to_string();
    let h = crate::config::home().display().to_string();
    if !h.is_empty() && h != "." && cwd.starts_with(&h) {
        cwd.replacen(&h, "~", 1)
    } else {
        cwd
    }
}

// ---------- chat ----------
fn draw_chat_screen(f: &mut Frame, app: &mut App, area: Rect) -> Rect {
    let accent = app.accent();
    let [main, status] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(area);
    let (col, side) = if main.width >= 110 {
        let [a, b] = Layout::horizontal([Constraint::Min(40), Constraint::Length(34)]).areas(main);
        (a, Some(b))
    } else {
        (main, None)
    };
    let col = col.inner(Margin { horizontal: 1, vertical: 0 });
    let [msgs, input] = Layout::vertical([Constraint::Min(1), Constraint::Length(4)]).areas(col);
    draw_messages(f, app, msgs, accent);
    draw_input_box(f, app, input, accent);
    if let Some(s) = side {
        draw_sidebar(f, app, s, accent);
    }
    draw_status(f, app, status, accent);
    input
}

fn draw_messages(f: &mut Frame, app: &mut App, area: Rect, accent: Color) {
    let w = area.width.saturating_sub(2) as usize;
    let h = area.height as usize;
    let mut lines: Vec<Line<'static>> = vec![];
    for e in &app.entries {
        push_entry(&mut lines, e, w, accent, &app.skills);
        lines.push(Line::raw(""));
    }
    if app.running_cancel.is_some() {
        lines.push(Line::from(Span::styled(
            format!("{} menjalankan… (Esc untuk batal)", SPIN[app.tick % SPIN.len()]),
            Style::new().fg(Color::Yellow),
        )));
        let start = app.live.len().saturating_sub(8);
        for l in &app.live[start..] {
            let t: String = l.replace('\t', "    ").chars().take(w.saturating_sub(4)).collect();
            lines.push(Line::from(Span::styled(format!("    {t}"), dim())));
        }
    } else if app.busy {
        lines.push(Line::from(Span::styled(format!("{} berpikir…", SPIN[app.tick % SPIN.len()]), dim())));
    }
    let total = lines.len();
    let max_scroll = total.saturating_sub(h);
    app.scroll = app.scroll.min(max_scroll);
    let end = total - app.scroll;
    let start = end.saturating_sub(h);
    f.render_widget(Paragraph::new(lines[start..end].to_vec()), Rect { width: area.width.saturating_sub(1), ..area });
    if total > h {
        let mut st = ScrollbarState::new(total).viewport_content_length(h).position(start);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight).begin_symbol(None).end_symbol(None).style(dim()),
            area,
            &mut st,
        );
    }
}

fn draw_input_box(f: &mut Frame, app: &App, rect: Rect, accent: Color) {
    let blk = Block::default()
        .borders(Borders::LEFT)
        .border_type(BorderType::Thick)
        .border_style(Style::new().fg(accent))
        .style(Style::new().bg(PANEL));
    let inner = blk.inner(rect);
    f.render_widget(blk, rect);
    let text_row = Rect { x: inner.x + 1, y: inner.y + 1, width: inner.width.saturating_sub(2), height: 1 };
    let info_row = Rect { y: inner.y + 2, ..text_row };

    let prefix = if app.input.starts_with('!') { "$ " } else { "" };
    let avail = text_row.width as usize;
    let chars: Vec<char> = app.input.chars().collect();
    let start = (app.cursor + prefix.len()).saturating_sub(avail.saturating_sub(1));
    let line = if app.input.is_empty() {
        Line::from(Span::styled("Ketik pesan…  \"/\" perintah · \"@\" skill · \"!\" shell", dim()))
    } else {
        let shown: String = chars.iter().skip(start).take(avail.saturating_sub(prefix.len())).collect();
        let mut spans = vec![Span::styled(prefix, Style::new().fg(accent).bold())];
        spans.extend(highlight(&shown, &app.skills, Style::new().fg(Color::White), accent));
        Line::from(spans)
    };
    f.render_widget(Paragraph::new(line), text_row);

    let (mode, mc) = match app.mode {
        Mode::Plan => ("Plan", Color::Rgb(110, 160, 255)),
        Mode::Build => ("Build", accent),
    };
    let info = Line::from(vec![
        Span::styled(mode, Style::new().fg(mc).bold()),
        Span::styled(format!("   {}", app.label()), dim()),
    ]);
    f.render_widget(Paragraph::new(info), info_row);

    if app.pending.is_none() && app.picker.is_none() && app.keyinput.is_none() {
        let cx = text_row.x + (prefix.len() + app.cursor).saturating_sub(start) as u16;
        f.set_cursor_position((cx.min(text_row.right().saturating_sub(1)), text_row.y));
    }
}

fn draw_status(f: &mut Frame, app: &App, area: Rect, accent: Color) {
    f.render_widget(Paragraph::new(Span::styled(format!(" {}", short_cwd(app)), dim())), area);
    let right = if app.busy || app.running_cancel.is_some() {
        Line::from(vec![
            Span::styled(format!("{} ", SPIN[app.tick % SPIN.len()]), Style::new().fg(accent)),
            Span::styled("bekerja · esc batal ", dim()),
        ])
    } else {
        Line::from(vec![
            Span::styled("tab", Style::new().fg(accent)),
            Span::styled(" mode  ", dim()),
            Span::styled("/", Style::new().fg(accent)),
            Span::styled(" perintah  ", dim()),
            Span::styled("pgup/pgdn", Style::new().fg(accent)),
            Span::styled(" gulir ", dim()),
        ])
    };
    f.render_widget(Paragraph::new(right).alignment(Alignment::Right), area);
}

fn draw_sidebar(f: &mut Frame, app: &App, area: Rect, accent: Color) {
    let blk = Block::default().borders(Borders::LEFT).border_style(dim());
    let inner = blk.inner(area).inner(Margin { horizontal: 1, vertical: 1 });
    f.render_widget(blk, area);
    let w = inner.width as usize;
    let sec = |t: &str| Line::from(Span::styled(t.to_string(), Style::new().fg(accent).bold()));
    let kv = |k: &str, v: String| Line::from(vec![Span::styled(format!("{k:<7}"), dim()), Span::raw(v)]);
    let mut l: Vec<Line<'static>> = vec![
        Line::from(Span::styled("☸ CAKRA", Style::new().fg(accent).bold())),
        Line::from(Span::styled(format!("v{}", env!("CARGO_PKG_VERSION")), dim())),
        Line::raw(""),
        sec("Sesi"),
        kv("mode", if app.mode == Mode::Plan { "PLAN".into() } else { "BUILD".into() }),
        kv("pesan", app.entries.iter().filter(|e| matches!(e, Entry::User(_))).count().to_string()),
        kv("tool", app.tool_calls.to_string()),
        Line::raw(""),
        sec("Provider"),
    ];
    for c in wrap(app.provider.name, w) {
        l.push(Line::raw(c));
    }
    l.push(Line::raw(""));
    l.push(sec("Model"));
    for c in wrap(if app.model.is_empty() { "-" } else { &app.model }, w) {
        l.push(Line::from(Span::styled(c, Style::new().fg(Color::White))));
    }
    l.push(Line::raw(""));
    l.push(sec("Folder"));
    for c in wrap(&short_cwd(app), w) {
        l.push(Line::from(Span::styled(c, dim())));
    }
    l.push(Line::raw(""));
    l.push(sec(&format!("Skill ({})", app.skills.len())));
    for n in app.skills.iter().take(8) {
        l.push(Line::from(Span::styled(
            format!("• {}", n.name.chars().take(w.saturating_sub(2)).collect::<String>()),
            dim(),
        )));
    }
    f.render_widget(Paragraph::new(l), inner);
}

// ---------- popup "/" (perintah) dan "@" (skill) ----------
struct Anchor {
    input: Rect,
    home: bool,
    area: Rect,
    accent: Color,
}

impl Anchor {
    /// Kotak popup setinggi `h`: di bawah input pada layar home, di atas input pada layar chat.
    fn rect(&self, h: u16) -> Rect {
        let y = if self.home { self.input.bottom() } else { self.input.y.saturating_sub(h) };
        Rect { x: self.input.x, y, width: self.input.width, height: h.min(self.area.bottom().saturating_sub(y)) }
    }
    fn room(&self) -> u16 {
        if self.home {
            self.area.bottom().saturating_sub(self.input.bottom())
        } else {
            self.input.y.saturating_sub(self.area.y)
        }
    }
}

fn draw_popups(f: &mut Frame, app: &mut App, input: Rect, home: bool, area: Rect) {
    let a = Anchor { input, home, area, accent: app.accent() };
    let ms = app.slash_matches();
    if !ms.is_empty() {
        let items = ms
            .iter()
            .map(|c| {
                let n = if c.args.is_empty() { format!("/{}", c.name) } else { format!("/{} {}", c.name, c.args) };
                (n, c.desc.to_string())
            })
            .collect();
        let hint = " ↑↓ pilih · Tab lengkapi · Enter jalankan ";
        return draw_list(f, &a, ("perintah", hint), items, &mut app.slash_sel, &mut app.slash_top);
    }
    let sk = app.mention_matches();
    if !sk.is_empty() {
        let items = sk.iter().map(|s| (format!("@{}", s.name), s.description.clone())).collect();
        let hint = " ↑↓ pilih · Tab/Enter sisipkan · Esc tutup ";
        return draw_list(f, &a, ("skill", hint), items, &mut app.mention_sel, &mut app.mention_top);
    }
    if app.mention_hint() {
        let h = 4.min(a.room());
        if h < 3 {
            return;
        }
        let r = a.rect(h);
        f.render_widget(Clear, r);
        let blk = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(a.accent))
            .title(Span::styled(" skill ", dim()));
        let lines = vec![
            Line::from(Span::styled(" belum ada skill terpasang", Style::new().fg(Color::White))),
            Line::from(Span::styled(" pasang: /skill install <sumber>", dim())),
        ];
        f.render_widget(Paragraph::new(lines).block(blk), r);
    }
}

fn draw_list(
    f: &mut Frame,
    a: &Anchor,
    (title, hint): (&str, &str),
    items: Vec<(String, String)>,
    sel: &mut usize,
    top: &mut usize,
) {
    const NAME_W: usize = 26;
    let total = items.len();
    let vis = (total as u16).min(8).min(a.room().saturating_sub(2)).max(1) as usize;
    let h = vis as u16 + 2;
    *sel = (*sel).min(total - 1);
    if *sel < *top {
        *top = *sel;
    }
    if *sel >= *top + vis {
        *top = *sel + 1 - vis;
    }
    *top = (*top).min(total.saturating_sub(vis));

    let r = a.rect(h);
    f.render_widget(Clear, r);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(a.accent))
        .title(Span::styled(format!(" {title} {}/{total} ", *sel + 1), dim()))
        .title_bottom(Span::styled(hint.to_string(), dim()));
    let inner = blk.inner(r);
    f.render_widget(blk, r);
    let w = inner.width.saturating_sub(1) as usize;
    let mut lines = vec![];
    for (i, (name, desc)) in items.iter().enumerate().skip(*top).take(vis) {
        let n: String = name.chars().take(NAME_W - 1).collect();
        let text: String = format!(" {:<nw$}{}", n, desc.replace('\n', " "), nw = NAME_W).chars().take(w).collect();
        let text = format!("{:<w$}", text, w = w);
        let style =
            if i == *sel { Style::new().fg(Color::Black).bg(a.accent).bold() } else { Style::new().fg(Color::White) };
        lines.push(Line::from(Span::styled(text, style)));
    }
    f.render_widget(Paragraph::new(lines), inner);
    if total > vis {
        let mut st = ScrollbarState::new(total).viewport_content_length(vis).position(*top);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .style(Style::new().fg(a.accent)),
            inner,
            &mut st,
        );
    }
}

// ---------- dialog ----------
fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

fn draw_picker(f: &mut Frame, p: &mut Picker, accent: Color) {
    let area = f.area();
    let r = centered(area, (area.width * 7 / 10).max(44), (area.height * 7 / 10).max(12));
    f.render_widget(Clear, r);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(accent))
        .title(Span::styled(p.title.clone(), Style::new().fg(accent).bold()))
        .title_bottom(Span::styled(" ↑↓ pilih · Enter ok · Esc tutup ", dim()));
    let inner = blk.inner(r).inner(Margin { horizontal: 1, vertical: 0 });
    f.render_widget(blk, r);
    if inner.height < 4 {
        return;
    }
    let spin = if p.loading { "⠿ " } else { "" };
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("Cari: ", dim()),
            Span::styled(format!("{}▏", p.filter), Style::new().fg(Color::White)),
        ])),
        Rect { height: 1, ..inner },
    );
    f.render_widget(
        Paragraph::new(Span::styled(format!("{spin}{}", p.note), dim())),
        Rect { y: inner.y + 1, height: 1, ..inner },
    );
    let list = Rect { y: inner.y + 3, height: inner.height.saturating_sub(3), ..inner };
    let (total, sel) = {
        let v = p.visible();
        (v.len(), p.sel.min(v.len().saturating_sub(1)))
    };
    p.sel = sel;
    let vis = list.height as usize;
    if sel < p.top {
        p.top = sel;
    }
    if sel >= p.top + vis {
        p.top = sel + 1 - vis;
    }
    p.top = p.top.min(total.saturating_sub(vis));
    let w = list.width.saturating_sub(2) as usize;
    let mut lines = vec![];
    if total == 0 {
        let t = if p.kind == crate::app::PickerKind::Model && !p.filter.trim().is_empty() {
            format!("Enter = pakai '{}' sebagai id model", p.filter.trim())
        } else {
            "tidak ada hasil".to_string()
        };
        lines.push(Line::from(Span::styled(t, Style::new().fg(accent))));
    }
    for (i, it) in p.visible().into_iter().enumerate().skip(p.top).take(vis) {
        let det: String = it.detail.chars().take(w / 2).collect();
        let lab_w = w.saturating_sub(det.chars().count() + 1);
        let lab: String = it.label.chars().take(lab_w).collect();
        let text = format!("{:<lw$} {}", lab, det, lw = lab_w);
        let style =
            if i == sel { Style::new().fg(Color::Black).bg(accent).bold() } else { Style::new().fg(Color::White) };
        lines.push(Line::from(Span::styled(format!("{:<w$}", text, w = w), style)));
    }
    f.render_widget(Paragraph::new(lines), list);
    if total > vis {
        let mut st = ScrollbarState::new(total).viewport_content_length(vis).position(p.top);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .style(Style::new().fg(accent)),
            list,
            &mut st,
        );
    }
}

fn draw_keyinput(f: &mut Frame, k: &KeyInput, accent: Color) {
    let area = f.area();
    let r = centered(area, 64.min(area.width), 8);
    f.render_widget(Clear, r);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(accent))
        .title(Span::styled(format!(" Hubungkan {} ", k.provider.name), Style::new().fg(accent).bold()));
    let inner = blk.inner(r).inner(Margin { horizontal: 1, vertical: 0 });
    f.render_widget(blk, r);
    let masked: String = "•".repeat(k.value.chars().count().min(inner.width.saturating_sub(8) as usize));
    let env = if k.provider.env.is_empty() { String::new() } else { format!(" (atau env {})", k.provider.env) };
    let lines = vec![
        Line::from(Span::styled(format!("Tempel API key{env}"), dim())),
        Line::raw(""),
        Line::from(vec![
            Span::styled("Key: ", dim()),
            Span::styled(format!("{masked}▏"), Style::new().fg(Color::White)),
        ]),
        Line::raw(""),
        Line::from(Span::styled("Enter simpan · Esc batal", dim())),
        Line::from(Span::styled("disimpan di ~/.config/cakra/auth.json (chmod 600)", dim())),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}

fn draw_popup(f: &mut Frame, p: &Pending, accent: Color) {
    let a = f.area();
    let w = (a.width * 8 / 10).max(30).min(a.width);
    let detail: Vec<String> = wrap(&p.detail, w.saturating_sub(4) as usize).into_iter().take(10).collect();
    let h = (detail.len() as u16 + 6).min(a.height);
    let r = centered(a, w, h);
    f.render_widget(Clear, r);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(Color::Yellow))
        .title(Span::styled(" ⚠ izin diperlukan ", Style::new().fg(Color::Yellow).bold()));
    let mut lines = vec![Line::from(Span::styled(p.title.clone(), Style::new().bold())), Line::raw("")];
    for l in detail {
        lines.push(Line::from(Span::styled(l, Style::new().fg(Color::Cyan))));
    }
    lines.push(Line::raw(""));
    let mut keys = vec![Span::styled("[y]", Style::new().fg(Color::Green).bold()), Span::raw(" izinkan  ")];
    if p.can_always {
        keys.push(Span::styled("[a]", Style::new().fg(accent).bold()));
        keys.push(Span::raw(" izinkan sesi ini  "));
    }
    keys.push(Span::styled("[n]", Style::new().fg(Color::Red).bold()));
    keys.push(Span::raw(" tolak"));
    lines.push(Line::from(keys));
    f.render_widget(Paragraph::new(lines).block(blk), r);
}
