//! Local, instant search. Never touches the internet.
//! Order of strength: name prefix > word prefix > initials ("vsc") > substring >
//! letters in order ("phshp") > what the app does ("edit photo"). Apps you open
//! often and recently get a nudge upwards.

pub struct Searchable<'a> {
    pub name: &'a str,
    pub tags: &'a str,
    pub frecency: f32,
}

fn initials(name: &str) -> String {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .filter_map(|w| w.chars().next())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn in_order(hay: &str, needle: &str) -> Option<usize> {
    // returns total gap length if every char of needle appears in order
    let mut gaps = 0;
    let mut it = hay.chars();
    for n in needle.chars() {
        let mut found = false;
        for h in it.by_ref() {
            if h == n {
                found = true;
                break;
            }
            gaps += 1;
        }
        if !found {
            return None;
        }
    }
    Some(gaps)
}

pub fn score(query: &str, s: &Searchable) -> Option<f32> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    let name = s.name.to_lowercase();
    let base = if name.starts_with(&q) {
        100.0 - (name.len() as f32 - q.len() as f32) * 0.3
    } else if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&q)) {
        82.0
    } else if q.len() >= 2 && initials(&name).starts_with(&q) {
        78.0
    } else if name.contains(&q) {
        62.0
    } else if q.len() >= 3 && !q.contains(' ') {
        match in_order(&name, &q) {
            Some(g) if g <= name.len() / 2 + 2 => 45.0 - g as f32,
            _ => intent_score(&q, &name, s.tags)?,
        }
    } else {
        intent_score(&q, &name, s.tags)?
    };
    Some(base + 8.0 * (1.0 + s.frecency).ln())
}

fn intent_score(q: &str, name: &str, tags: &str) -> Option<f32> {
    let words: Vec<&str> = q.split_whitespace().filter(|w| w.len() >= 3).collect();
    if words.is_empty() {
        return None;
    }
    // a query word that is part of the app's own name counts extra
    let name_words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut sc = 0.0;
    for w in &words {
        if name_words.iter().any(|t| *t == *w || t.trim_end_matches('s') == *w) {
            sc += 24.0;
        } else if name_words.iter().any(|t| t.starts_with(*w)) {
            sc += 16.0;
        } else if tags.split_whitespace().any(|t| t.starts_with(*w) || w.starts_with(t)) {
            sc += 10.0;
        }
    }
    if sc == 0.0 {
        None
    } else {
        Some(20.0 + sc)
    }
}

/// Best matches first, at most `limit`. Returns indices into `items`.
pub fn rank(query: &str, items: &[Searchable], limit: usize) -> Vec<usize> {
    let mut scored: Vec<(usize, f32)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, s)| score(query, s).map(|sc| (i, sc)))
        .collect();
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.into_iter().take(limit).map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s<'a>(name: &'a str, tags: &'a str) -> Searchable<'a> {
        Searchable { name, tags, frecency: 0.0 }
    }
    #[test]
    fn initials_and_intent() {
        let items = [
            s("Visual Studio Code", "visual studio code code"),
            s("Adobe Photoshop", "adobe photoshop edit photo image"),
            s("Spotify", "spotify music"),
            s("Photos", "photos edit photo image"),
        ];
        assert_eq!(rank("vsc", &items, 3)[0], 0);
        assert_eq!(rank("edit a photo", &items, 3)[0], 3);
        assert_eq!(rank("spo", &items, 3)[0], 2);
    }

    // Non-ASCII input must never panic (all matching is char-based, no byte slicing)
    // and an Indic prefix must still match. Researcher's Indic-fallback check, logic side.
    #[test]
    fn non_ascii_input_is_safe() {
        let items = [s("ಕನ್ನಡ", "kannada group"), s("Spotify", "music")];
        // Kannada prefix matches the Kannada name, ranked first.
        assert_eq!(rank("ಕನ್", &items, 3).first(), Some(&0));
        // Longer Indic and CJK queries must not panic on char boundaries.
        let _ = rank("ದೇವನಾಗರಿ", &items, 3);
        let _ = rank("日本語ひらがな", &items, 3);
        // A non-matching multibyte query simply scores nothing for an ASCII app.
        assert!(score("ಕ", &items[1]).is_none());
    }
}
