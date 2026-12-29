use super::SUMMARY_PROMPT_VERSION;
use super::html::{attr_value, decode_entity, plain_text, push_newline};
use serde::Deserialize;

#[derive(Deserialize)]
struct OllamaTags {
    #[serde(default)]
    models: Vec<OllamaModel>,
}

#[derive(Deserialize)]
struct OllamaModel {
    name: String,
    #[serde(default)]
    size: u64,
}

pub fn parse_ollama_models(tags_json: &str) -> Vec<String> {
    let Ok(mut parsed) = serde_json::from_str::<OllamaTags>(tags_json) else {
        return Vec::new();
    };
    parsed.models.sort_by(|a, b| {
        let a_size = if a.size == 0 { u64::MAX } else { a.size };
        let b_size = if b.size == 0 { u64::MAX } else { b.size };
        a_size.cmp(&b_size).then_with(|| a.name.cmp(&b.name))
    });
    parsed.models.into_iter().map(|m| m.name).collect()
}

pub fn pick_ollama_model(models: &[String]) -> Option<String> {
    models
        .iter()
        .find(|name| !name.to_ascii_lowercase().contains("embed"))
        .cloned()
}

pub fn model_summary_source(model: &str) -> String {
    format!("{model}·{SUMMARY_PROMPT_VERSION}")
}

pub fn is_model_summary_source(source: &str) -> bool {
    let source = source.trim();
    !source.is_empty() && !matches!(source, "excerpt" | "extractive" | "post")
}

pub fn is_current_model_summary(source: &str, preferred_model: Option<&str>) -> bool {
    let Some((model, version)) = source.rsplit_once('·') else {
        return false;
    };
    if model.is_empty() || version != SUMMARY_PROMPT_VERSION {
        return false;
    }
    preferred_model
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .is_none_or(|preferred| preferred == model)
}

pub fn clean_model_summary(raw: &str, title: &str) -> Option<String> {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let mut line = line.trim();
        if line.is_empty() || line.starts_with("```") {
            continue;
        }
        line = line.trim_start_matches(|c: char| matches!(c, '#' | '>' | ' ' | '\t'));
        for prefix in ["- ", "* ", "+ "] {
            if let Some(rest) = line.strip_prefix(prefix) {
                line = rest;
                break;
            }
        }
        if let Some((digits, rest)) = split_list_number(line)
            && digits <= 2
        {
            line = rest;
        }
        let mut cleaned = line
            .replace("**", "")
            .replace("__", "")
            .replace(['*', '`'], "");
        cleaned = strip_markdown_links(&cleaned);
        cleaned = cleaned
            .trim()
            .trim_matches(|c: char| matches!(c, '"' | '\'' | '“' | '”'))
            .to_owned();
        if cleaned.is_empty() {
            continue;
        }
        if cleaned.to_ascii_lowercase().starts_with("title:") {
            continue;
        }
        lines.push(cleaned);
    }
    let joined = collapse_ws(&lines.join(" "));
    let cleaned = strip_summary_preamble(&joined);
    let cleaned = collapse_ws(&cleaned);
    if cleaned.chars().count() < 40 {
        return None;
    }
    let summary_norm = normalized_words(&cleaned);
    let title_norm = normalized_words(title);
    if !title_norm.is_empty()
        && (summary_norm == title_norm
            || summary_norm.starts_with(&format!("{title_norm} "))
            || summary_norm.starts_with(&title_norm))
    {
        return None;
    }
    Some(cleaned)
}

fn split_list_number(line: &str) -> Option<(usize, &str)> {
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let rest = &line[digits..];
    rest.strip_prefix(". ").map(|rest| (digits, rest))
}

fn strip_markdown_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find("](") else {
            out.push_str(&rest[open..]);
            return out;
        };
        let label = &after[..close];
        let after_close = &after[close + 2..];
        let Some(end) = after_close.find(')') else {
            out.push_str(&rest[open..]);
            return out;
        };
        out.push_str(label);
        rest = &after_close[end + 1..];
    }
    out.push_str(rest);
    out
}

fn strip_summary_preamble(text: &str) -> String {
    let mut text = text.trim();
    loop {
        let lower = text.to_ascii_lowercase();
        const PREFIXES: &[&str] = &[
            "here is a concise summary",
            "here's a concise summary",
            "here is a summary",
            "here's a summary",
            "here is the summary",
            "here's the summary",
            "article summary:",
            "summary:",
            "tl;dr:",
            "tldr:",
            "in summary,",
            "in short,",
            "overview:",
            "here is a two-sentence summary",
            "here's a two-sentence summary",
            "here is a short summary",
            "here's a short summary",
            "this is a summary",
            "this is the summary",
            "summary of the article:",
            "summary of the paper:",
        ];
        let matched = PREFIXES.iter().find(|prefix| lower.starts_with(**prefix));
        if let Some(prefix) = matched {
            let mut rest = text[prefix.len()..].trim_start();
            if prefix.starts_with("here") {
                if let Some(idx) = rest.find(':')
                    && idx < 80
                {
                    rest = rest[idx + 1..].trim_start();
                } else if let Some(idx) = rest.find(['.', '\n']) {
                    rest = rest[idx + 1..].trim_start();
                }
            }
            text = rest.trim_start_matches(|c: char| {
                c.is_whitespace() || matches!(c, ':' | '-' | '—' | ',')
            });
            if text.is_empty() {
                return String::new();
            }
            continue;
        }
        if lower.starts_with("certainly")
            || lower.starts_with("sure!")
            || lower.starts_with("of course")
        {
            if let Some(idx) = text.find([':', '\n']) {
                text = text[idx + 1..].trim_start();
                continue;
            }
        }
        return text.trim().to_owned();
    }
}

fn normalized_words(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) enum OllamaSummary {
    Ready { source: String, summary: String },
    Rejected,
    Unavailable,
}

/// Extract a concise summary from `og:description`, `meta name="description"`, or leading `<p>` tags.
pub fn extract_summary(html: &str, title: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut meta_desc = None;
    let mut cursor = 0usize;
    while let Some(rel) = lower[cursor..].find("<meta") {
        let start = cursor + rel;
        let Some(end_rel) = lower[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        let tag = &html[start..end];
        let tag_lower = &lower[start..end];
        cursor = end;

        let is_og = attr_value(tag, tag_lower, "property")
            .is_some_and(|v| v.eq_ignore_ascii_case("og:description"));
        let is_desc = attr_value(tag, tag_lower, "name").is_some_and(|v| {
            v.eq_ignore_ascii_case("description") || v.eq_ignore_ascii_case("twitter:description")
        });
        if (is_og || is_desc)
            && let Some(raw) = attr_value(tag, tag_lower, "content")
        {
            let cleaned = collapse_ws(&plain_text(raw));
            if cleaned.len() >= 40 && !cleaned.eq_ignore_ascii_case(title.trim()) {
                meta_desc = Some(truncate_summary(&cleaned, 340));
                if is_og {
                    break;
                }
            }
        }
    }
    if meta_desc.is_some() {
        return meta_desc;
    }

    let paras = collect_paragraphs(html, 2, 280);
    if !paras.is_empty() {
        return Some(truncate_summary(&paras.join(" "), 340));
    }
    extract_fallback_body(html).map(|body| {
        let lead = body.lines().take(2).collect::<Vec<_>>().join(" ");
        truncate_summary(&lead, 340)
    })
}

pub fn extract_article_body(html: &str) -> Option<String> {
    let paras = collect_paragraphs(html, 60, 12_000);
    if !paras.is_empty() {
        return Some(truncate_at_sentence(&paras.join("\n"), 12_000));
    }
    extract_fallback_body(html)
}

pub(super) fn summary_prompt_body(body: &str) -> String {
    let selected = body
        .lines()
        .map(str::trim)
        .filter(|line| line.chars().count() >= 60)
        .take(12)
        .collect::<Vec<_>>()
        .join("\n");
    truncate_at_sentence(&selected, 6000)
}

fn collect_paragraphs(html: &str, max_paras: usize, max_chars: usize) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut paras = Vec::new();
    let mut p_cursor = 0usize;
    let mut total_len = 0usize;
    while let Some(rel) = lower[p_cursor..].find("<p") {
        let open = p_cursor + rel;
        let after_p = lower[open + 2..].chars().next().unwrap_or(' ');
        if after_p != '>' && !after_p.is_ascii_whitespace() {
            p_cursor = open + 2;
            continue;
        }
        let Some(gt_rel) = lower[open..].find('>') else {
            break;
        };
        let content_start = open + gt_rel + 1;
        let Some(close_rel) = lower[content_start..].find("</p>") else {
            break;
        };
        let content_end = content_start + close_rel;
        p_cursor = content_end + 4;
        let cleaned = collapse_ws(&plain_text(&html[content_start..content_end]));
        let chars = cleaned.chars().count();
        if chars >= 60 && !is_boilerplate_paragraph(&cleaned) {
            total_len += chars;
            paras.push(cleaned);
            if paras.len() >= max_paras || total_len >= max_chars {
                break;
            }
        }
    }
    paras
}

fn extract_fallback_body(html: &str) -> Option<String> {
    let cleaned = strip_html_comments(html);
    let cleaned = strip_elements(
        &cleaned,
        &[
            "script", "style", "noscript", "template", "svg", "head", "nav", "header", "footer",
            "aside", "form", "iframe",
        ],
    );
    let region = largest_region(&cleaned, "article")
        .or_else(|| largest_region(&cleaned, "main"))
        .or_else(|| largest_region(&cleaned, "body"))
        .unwrap_or(&cleaned);
    let text = block_text(region);
    let mut lines = Vec::new();
    let mut total = 0usize;
    for line in text.lines() {
        let line = collapse_ws(line);
        let chars = line.chars().count();
        if chars >= 40 && !is_boilerplate_paragraph(&line) {
            total += chars;
            lines.push(line);
            if total >= 12_000 {
                break;
            }
        }
    }
    if total < 200 || lines.is_empty() {
        return None;
    }
    Some(truncate_at_sentence(&lines.join("\n"), 12_000))
}

fn strip_html_comments(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(open) = rest.find("<!--") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 4..];
        let Some(close) = after.find("-->") else {
            return out;
        };
        rest = &after[close + 3..];
    }
    out.push_str(rest);
    out
}

/// Remove matching `<tag>...</tag>` blocks (with their contents) case-insensitively.
fn strip_elements(html: &str, tags: &[&str]) -> String {
    let lower = html.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut cursor = 0usize;
    while cursor < html.len() {
        let mut found = None;
        let mut pos = cursor;
        while let Some(rel) = lower[pos..].find('<') {
            let open = pos + rel;
            let mut i = open + 1;
            if bytes.get(i) == Some(&b'/') {
                i += 1;
            }
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
                i += 1;
            }
            let name = &lower[start..i];
            if tags.contains(&name) {
                found = Some((open, i, start));
                break;
            }
            pos = open + 1;
        }
        let Some((open, name_end, name_start)) = found else {
            out.push_str(&html[cursor..]);
            break;
        };
        out.push_str(&html[cursor..open]);
        let Some(gt_rel) = lower[name_end..].find('>') else {
            break;
        };
        let content_start = name_end + gt_rel + 1;
        let tag_name = lower[name_start..name_end].to_owned();
        let close_needle = format!("</{tag_name}");
        let Some(close_rel) = lower[content_start..].find(&close_needle) else {
            break;
        };
        let close = content_start + close_rel;
        let Some(close_end_rel) = lower[close..].find('>') else {
            break;
        };
        cursor = close + close_end_rel + 1;
    }
    out
}

fn largest_region<'a>(html: &'a str, tag: &str) -> Option<&'a str> {
    let lower = html.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let open_needle = format!("<{tag}");
    let close_needle = format!("</{tag}");
    let mut best = None;
    let mut cursor = 0usize;
    while let Some(rel) = lower[cursor..].find(&open_needle) {
        let open = cursor + rel;
        let after = open + open_needle.len();
        let boundary_ok = bytes
            .get(after)
            .is_some_and(|&b| b == b'>' || b.is_ascii_whitespace() || b == b'/');
        if !boundary_ok {
            cursor = after;
            continue;
        }
        let Some(gt_rel) = lower[after..].find('>') else {
            break;
        };
        let start = after + gt_rel + 1;
        let Some(close_rel) = lower[start..].find(&close_needle) else {
            break;
        };
        let end = start + close_rel;
        if best.is_none_or(|(best_start, best_end)| end - start > best_end - best_start) {
            best = Some((start, end));
        }
        cursor = end + close_needle.len();
    }
    best.map(|(start, end)| &html[start..end])
}

fn block_text(html: &str) -> String {
    const BLOCKS: &[&str] = &[
        "p",
        "div",
        "section",
        "article",
        "main",
        "li",
        "ul",
        "ol",
        "tr",
        "table",
        "blockquote",
        "pre",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "br",
        "hr",
    ];
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        decode_entities_into(&mut out, &rest[..open]);
        let after = &rest[open + 1..];
        let Some(gt) = after.find('>') else {
            return out;
        };
        let name = after[..gt]
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if BLOCKS.contains(&name.as_str()) {
            push_newline(&mut out, 1);
        }
        rest = &after[gt + 1..];
    }
    decode_entities_into(&mut out, rest);
    out
}

fn decode_entities_into(out: &mut String, text: &str) {
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        if let Some(end) = after.find(';').filter(|&end| end > 0 && end <= 10)
            && let Some(decoded) = decode_entity(&after[..end])
        {
            out.push(decoded);
            rest = &after[end + 1..];
            continue;
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
}

fn is_boilerplate_paragraph(paragraph: &str) -> bool {
    let lower = paragraph.to_ascii_lowercase();
    // These signals are almost never part of an article sentence, so they drop at any length.
    const PHRASES: &[&str] = &[
        "subscribe to our newsletter",
        "sign up for our newsletter",
        "get our newsletter",
        "we use cookies",
        "manage cookies",
        "accept cookies",
        "accept all cookies",
        "all rights reserved",
        "share this article",
        "share on facebook",
        "join our community",
        "enable javascript",
        "sponsored content",
        "skip to main content",
        "already have an account",
        "sign in to continue",
        "log in to continue",
        "copyright ©",
        "this site is protected",
        "cookie settings",
        "sign up for",
        "already a subscriber",
    ];
    if PHRASES.iter().any(|phrase| lower.contains(phrase)) || lower.matches(" | ").count() >= 3 {
        return true;
    }
    // Articles often mention these terms in a real paragraph. Only drop them when the block
    // also reads like a disclaimer, cookie banner or nav row.
    const SHORT_PHRASES: &[&str] = &[
        "privacy policy",
        "terms of service",
        "terms and conditions",
        "cookie policy",
        "follow us on",
        "advertisement",
    ];
    const CUES: &[&str] = &[
        "by continuing",
        "you agree",
        "agree to our",
        "by using this",
        "your privacy",
        "our website",
        "this website",
        "this site",
        "read our",
        "see our",
        "view our",
        "learn more",
        "click here",
        "contact us",
    ];
    if paragraph.chars().count() < 320
        && SHORT_PHRASES.iter().any(|phrase| lower.contains(phrase))
        && CUES.iter().any(|cue| lower.contains(cue))
    {
        return true;
    }
    [
        "sign in",
        "log in",
        "subscribe",
        "advertisement",
        "read more",
        "follow us",
        "share this",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

pub(super) fn truncate_at_sentence(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let slice: String = s.chars().take(max_chars).collect();
    if let Some(pos) = slice.rfind(['.', '!', '?', '\n'])
        && pos > max_chars / 2
    {
        return slice[..=pos].trim_end().to_owned();
    }
    let trimmed = slice
        .rfind(' ')
        .map_or(slice.as_str(), |pos| &slice[..pos])
        .trim_end();
    trimmed.to_owned()
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_summary(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let slice: String = s.chars().take(max_chars).collect();
    if let Some(pos) = slice.rfind(". ")
        && pos > max_chars / 2
    {
        return format!("{}.", &slice[..pos]);
    }
    let trimmed = slice
        .rfind(' ')
        .map_or(slice.as_str(), |pos| &slice[..pos])
        .trim_end_matches(|c: char| matches!(c, ',' | ';' | ':' | '-'));
    format!("{trimmed}…")
}
