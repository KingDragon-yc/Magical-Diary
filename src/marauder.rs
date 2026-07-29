//! Marauder's Map passphrase recognition — transcribe handwriting, then fuzzily
//! match it against one of two spells.

use std::io::Read;

const TRANSCRIBE_PROMPT: &str = concat!(
    "You are an expert at reading messy handwriting on aged parchment. ",
    "Transcribe the writer's best-intended letters or Chinese characters, even when ",
    "some strokes are ugly, joined, faint, or ambiguous. Use context to make a best guess. ",
    "Reply with ONLY the transcription on one line, without quotes, labels, correction, ",
    "classification, or commentary. If there is truly no readable writing, reply ILLEGIBLE."
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    Open,
    Close,
}

impl Expect {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "open" | "unlock" | "swear" => Some(Self::Open),
            "close" | "seal" | "mischief" => Some(Self::Close),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    Close,
    None,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Close => "close",
            Self::None => "none",
        }
    }
}

/// Normalize OCR text for fuzzy passphrase matching.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_whitespace()
            || matches!(
                c,
                ',' | '.'
                    | '!'
                    | '?'
                    | '，'
                    | '。'
                    | '！'
                    | '？'
                    | '"'
                    | '\''
                    | '“'
                    | '”'
                    | '‘'
                    | '’'
                    | '…'
                    | ':'
                    | '：'
                    | ';'
                    | '；'
            )
        {
            continue;
        }
        out.extend(c.to_lowercase());
    }
    out
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, ac) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, bc) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(ac != bc);
            current[j + 1] = (current[j] + 1).min(previous[j + 1] + 1).min(substitution);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// Accept a recognizably similar phrase while requiring roughly the same
/// character count. This forgives ugly OCR without turning a short hint such
/// as "no good" into a valid oath.
fn fuzzy_matches(actual: &str, expected: &str) -> bool {
    if actual == expected || actual.contains(expected) {
        return true;
    }
    let actual_len = actual.chars().count();
    let expected_len = expected.chars().count();
    if actual_len == 0 || expected_len == 0 {
        return false;
    }
    let shorter = actual_len.min(expected_len) as f32;
    let longer = actual_len.max(expected_len) as f32;
    if shorter / longer < 0.68 {
        return false;
    }
    let similarity = 1.0 - edit_distance(actual, expected) as f32 / longer;
    similarity >= 0.70
}

/// Match English / Chinese Marauder's Map passphrases against an OCR transcript.
///
/// A valid phrase only works in the state where it is expected. Writing the opening
/// oath on an already-open map (or the closing phrase on a sealed map) is an error.
pub fn match_incantation(transcript: &str, expect: Expect) -> Action {
    let n = normalize(transcript);
    if n.is_empty() || n == "illegible" {
        return Action::None;
    }

    let open_en = "isolemnlyswearthatiamuptonogood";
    let open_zh = "我庄严发誓我不干好事";
    let open_zh_alt = "我庄严发誓我不是好人"; // common near-miss
    let close_en = "mischiefmanaged";
    let close_zh = "恶作剧完成";
    let close_zh_alt = "恶作剧结束";

    let looks_open = fuzzy_matches(&n, open_en)
        || fuzzy_matches(&n, &normalize(open_zh))
        || fuzzy_matches(&n, &normalize(open_zh_alt));

    let looks_close = fuzzy_matches(&n, close_en)
        || fuzzy_matches(&n, &normalize(close_zh))
        || fuzzy_matches(&n, &normalize(close_zh_alt));

    match (expect, looks_open, looks_close) {
        (Expect::Open, true, _) => Action::Open,
        (Expect::Close, _, true) => Action::Close,
        _ => Action::None,
    }
}

/// Ask a vision-capable OpenAI-compatible endpoint for its best transcription,
/// then apply the deterministic fuzzy matcher above.
pub fn classify_png(png: &[u8], expect: Expect) -> Result<Action, String> {
    let key = std::env::var("RIDDLE_OPENAI_KEY")
        .or_else(|_| std::env::var("MARAUDER_OPENAI_KEY"))
        .map_err(|_| "API key not set".to_string())?;
    let base = std::env::var("MARAUDER_OPENAI_BASE")
        .or_else(|_| std::env::var("RIDDLE_OPENAI_BASE"))
        .unwrap_or_else(|_| "https://api.moonshot.cn/v1".to_string());
    let base = base.trim_end_matches('/').to_string();
    let model = std::env::var("MARAUDER_OPENAI_MODEL")
        .or_else(|_| std::env::var("RIDDLE_OPENAI_MODEL"))
        .unwrap_or_else(|_| "kimi-k2.6".to_string());
    let thinking = std::env::var("RIDDLE_OPENAI_THINKING")
        .ok()
        .or_else(|| base.contains("moonshot.cn").then(|| "disabled".to_string()));
    let thinking_field = thinking
        .as_deref()
        .map(|t| format!(",\"thinking\":{{\"type\":{}}}", json_quote(t)))
        .unwrap_or_default();

    let img = base64(png);
    let body = format!(
        concat!(
            "{{\"model\":{},\"stream\":false,\"max_tokens\":120{}",
            ",\"messages\":[",
            "{{\"role\":\"system\",\"content\":{}}},",
            "{{\"role\":\"user\",\"content\":[",
            "{{\"type\":\"text\",\"text\":{}}},",
            "{{\"type\":\"image_url\",\"image_url\":{{\"url\":\"data:image/png;base64,{}\"}}}}",
            "]}}]}}"
        ),
        json_quote(&model),
        thinking_field,
        json_quote(TRANSCRIBE_PROMPT),
        json_quote("Transcribe the handwriting as faithfully as possible."),
        img,
    );

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout_read(std::time::Duration::from_secs(90))
        .build();

    let resp = agent
        .post(&format!("{base}/chat/completions"))
        .set("Authorization", &format!("Bearer {key}"))
        .set("Content-Type", "application/json")
        .send_string(&body)
        .map_err(|e| format!("request failed: {e}"))?;

    let mut text = String::new();
    resp.into_reader()
        .read_to_string(&mut text)
        .map_err(|e| format!("read body: {e}"))?;

    let transcript = extract_content(&text).ok_or_else(|| {
        format!(
            "unexpected response: {}",
            text.chars().take(240).collect::<String>()
        )
    })?;
    Ok(match_incantation(&transcript, expect))
}

fn extract_content(json: &str) -> Option<String> {
    // Prefer message.content under choices[0].
    let msg = json.find("\"message\"")?;
    let content = json_str_field(&json[msg..], "content")?;
    Some(clean_line(&content))
}

fn json_str_field(s: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\"");
    let i = s.find(&marker)?;
    let after = s[i + marker.len()..].trim_start();
    let after = after.strip_prefix(':')?.trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = after[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Ok(code) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    Some(out)
}

fn clean_line(s: &str) -> String {
    let t = s.trim().trim_matches('"').trim();
    t.lines().next().unwrap_or(t).trim().to_string()
}

fn json_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn base64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_english_oath() {
        assert_eq!(
            match_incantation("I solemnly swear that I am up to no good", Expect::Open),
            Action::Open
        );
        assert_eq!(
            match_incantation("mischief managed!", Expect::Close),
            Action::Close
        );
    }

    #[test]
    fn matches_chinese_oath() {
        assert_eq!(
            match_incantation("我庄严发誓我不干好事", Expect::Open),
            Action::Open
        );
        assert_eq!(
            match_incantation("恶作剧完成", Expect::Close),
            Action::Close
        );
    }

    #[test]
    fn rejects_unrelated() {
        assert_eq!(match_incantation("hello diary", Expect::Open), Action::None);
    }

    #[test]
    fn accepts_messy_but_mostly_matching_letters() {
        assert_eq!(
            match_incantation("I solernnly swcar that I am up to no goad", Expect::Open),
            Action::Open
        );
        assert_eq!(
            match_incantation("Mischif managd", Expect::Close),
            Action::Close
        );
    }

    #[test]
    fn rejects_short_fragments_even_when_words_overlap() {
        assert_eq!(
            match_incantation("solemnly no good", Expect::Open),
            Action::None
        );
        assert_eq!(match_incantation("managed", Expect::Close), Action::None);
    }

    #[test]
    fn rejects_valid_spell_in_wrong_state() {
        assert_eq!(
            match_incantation("Mischief managed", Expect::Open),
            Action::None
        );
        assert_eq!(
            match_incantation("I solemnly swear that I am up to no good", Expect::Close),
            Action::None
        );
    }
}
