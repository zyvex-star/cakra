//! Penyebutan skill dengan `@nama` di kotak input.
use crate::skills::Skill;

/// Token `@...` yang sedang diketik di kiri kursor: (awal, akhir, query), dalam indeks karakter.
pub fn active_token(input: &str, cursor: usize) -> Option<(usize, usize, String)> {
    let chars: Vec<char> = input.chars().collect();
    let cursor = cursor.min(chars.len());
    let mut start = cursor;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    if start >= cursor || chars[start] != '@' {
        return None;
    }
    let q: String = chars[start + 1..cursor].iter().collect();
    if q.contains('@') {
        return None;
    }
    Some((start, cursor, q))
}

/// Urutan: nama diawali query, nama memuat query, deskripsi memuat query.
pub fn rank<'a>(query: &str, skills: &'a [Skill]) -> Vec<&'a Skill> {
    let q = query.to_lowercase();
    let (mut pre, mut con, mut desc) = (vec![], vec![], vec![]);
    for s in skills {
        let n = s.name.to_lowercase();
        if n.starts_with(&q) {
            pre.push(s);
        } else if n.contains(&q) {
            con.push(s);
        } else if !q.is_empty() && s.description.to_lowercase().contains(&q) {
            desc.push(s);
        }
    }
    pre.extend(con);
    pre.extend(desc);
    pre
}

/// `@nama` (tanda baca di ujung diabaikan) -> skill yang cocok.
pub fn skill_of<'a>(token: &str, skills: &'a [Skill]) -> Option<&'a Skill> {
    let t = token.strip_prefix('@')?;
    let t = t.trim_end_matches([',', '.', ';', ':', '!', '?', ')', ']', '"', '\'']);
    skills.iter().find(|s| s.name.eq_ignore_ascii_case(t))
}

/// Nama skill unik yang disebut di teks, sesuai urutan kemunculan.
pub fn extract(text: &str, skills: &[Skill]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for tok in text.split_whitespace() {
        if let Some(s) = skill_of(tok, skills) {
            if !out.contains(&s.name) {
                out.push(s.name.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sk(n: &str, d: &str) -> Skill {
        Skill { name: n.into(), description: d.into(), scope: "global" }
    }

    #[test]
    fn token_at_start_and_middle() {
        assert_eq!(active_token("@", 1), Some((0, 1, String::new())));
        assert_eq!(active_token("pakai @ui-u", 11), Some((6, 11, "ui-u".into())));
        assert_eq!(active_token("a@b", 3), None); // bukan awal kata
        assert_eq!(active_token("@abc ", 5), None); // kursor setelah spasi
        assert_eq!(active_token("halo", 4), None);
    }

    #[test]
    fn rank_prefix_then_contains_then_desc() {
        let s = vec![sk("brand", "voice"), sk("ui-brand", "x"), sk("slides", "make a brand deck")];
        let names: Vec<_> = rank("bra", &s).iter().map(|s| s.name.clone()).collect();
        assert_eq!(names, vec!["brand", "ui-brand", "slides"]);
        assert_eq!(rank("", &s).len(), 3);
    }

    #[test]
    fn extract_unique_and_punctuation() {
        let s = vec![sk("brand", ""), sk("slides", "")];
        assert_eq!(extract("pakai @brand, lalu @Slides. juga @brand @nope", &s), vec!["brand", "slides"]);
        assert!(extract("email a@brand.com", &s).is_empty());
    }
}
