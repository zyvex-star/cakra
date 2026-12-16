use ratatui::style::Color;

const C: [&str; 6] = [" ██████╗", "██╔════╝", "██║     ", "██║     ", "╚██████╗", " ╚═════╝"];
const A: [&str; 6] = [" █████╗ ", "██╔══██╗", "███████║", "██╔══██║", "██║  ██║", "╚═╝  ╚═╝"];
const K: [&str; 6] = ["██╗  ██╗", "██║ ██╔╝", "█████╔╝ ", "██╔═██╗ ", "██║  ██╗", "╚═╝  ╚═╝"];
const R: [&str; 6] = ["██████╗ ", "██╔══██╗", "██████╔╝", "██╔══██╗", "██║  ██║", "╚═╝  ╚═╝"];

pub struct Theme {
    pub name: &'static str,
    pub from: (u8, u8, u8),
    pub to: (u8, u8, u8),
}

pub const THEMES: &[Theme] = &[
    Theme { name: "cakra", from: (255, 107, 53), to: (255, 220, 90) },
    Theme { name: "ocean", from: (50, 110, 255), to: (120, 225, 255) },
    Theme { name: "emerald", from: (20, 150, 100), to: (150, 240, 170) },
    Theme { name: "rose", from: (255, 70, 120), to: (255, 175, 195) },
    Theme { name: "violet", from: (125, 85, 240), to: (215, 175, 255) },
    Theme { name: "mono", from: (130, 130, 130), to: (245, 245, 245) },
];

fn lerp(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> Color {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color::Rgb(f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

impl Theme {
    /// Warna baris logo ke-i dari n baris (gradien).
    pub fn row(&self, i: usize, n: usize) -> Color {
        lerp(self.from, self.to, i as f32 / (n.max(2) - 1) as f32)
    }
    pub fn accent(&self) -> Color {
        lerp(self.from, self.to, 0.6)
    }
}

pub const TAGLINE: &str = "roda berputar, kode berjalan";

pub fn lines() -> Vec<String> {
    let letters = [&C, &A, &K, &R, &A];
    (0..6)
        .map(|row| {
            letters
                .iter()
                .map(|l| {
                    let w = l.iter().map(|s| s.chars().count()).max().unwrap_or(0);
                    format!("{:<w$}", l[row], w = w)
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}
