pub fn extract_image_candidates(html: &str, base_url: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let push_unique = |list: &mut Vec<String>, candidate: String| {
        if !list.contains(&candidate) && list.len() < 4 {
            list.push(candidate);
        }
    };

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

        let is_og = attr_value(tag, tag_lower, "property").is_some_and(|v| {
            v.eq_ignore_ascii_case("og:image") || v.eq_ignore_ascii_case("og:image:secure_url")
        });
        let is_twitter = attr_value(tag, tag_lower, "name").is_some_and(|v| {
            v.eq_ignore_ascii_case("twitter:image") || v.eq_ignore_ascii_case("twitter:image:src")
        });
        if (is_og || is_twitter)
            && let Some(raw) = attr_value(tag, tag_lower, "content")
            && let Some(resolved) = resolve_url(base_url, &plain_text(raw))
            && !is_junk_image_url(&resolved)
        {
            push_unique(&mut out, resolved);
        }
    }

    let mut cursor = 0usize;
    while out.len() < 4
        && let Some(rel) = lower[cursor..].find("<img")
    {
        let start = cursor + rel;
        let Some(end_rel) = lower[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        let tag = &html[start..end];
        let tag_lower = &lower[start..end];
        cursor = end;

        let w = attr_value(tag, tag_lower, "width").and_then(|v| v.trim().parse::<u32>().ok());
        let h = attr_value(tag, tag_lower, "height").and_then(|v| v.trim().parse::<u32>().ok());
        if w.is_some_and(|n| n > 0 && n < 200) || h.is_some_and(|n| n > 0 && n < 120) {
            continue;
        }
        let raw_src =
            attr_value(tag, tag_lower, "src").or_else(|| attr_value(tag, tag_lower, "data-src"));
        if let Some(raw) = raw_src
            && let Some(resolved) = resolve_url(base_url, &plain_text(raw))
            && !is_junk_image_url(&resolved)
        {
            push_unique(&mut out, resolved);
        }
    }
    out
}

fn is_junk_image_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let path = lower.split('?').next().unwrap_or(&lower);
    if path.ends_with(".svg") || path.ends_with(".ico") || lower.starts_with("data:") {
        return true;
    }
    const SKIP: &[&str] = &[
        "favicon", "logo", "avatar", "sprite", "pixel", "badge", "emoji", "tracking", "spacer",
        "1x1", "icon-", "/icon",
    ];
    SKIP.iter().any(|needle| lower.contains(needle))
}

pub fn extract_og_image(html: &str, base_url: &str) -> Option<String> {
    extract_image_candidates(html, base_url).into_iter().next()
}

pub(super) fn attr_value<'a>(tag: &'a str, tag_lower: &str, name: &str) -> Option<&'a str> {
    let mut search = 0usize;
    while let Some(pos) = tag_lower[search..].find(name) {
        let idx = search + pos;
        let before_ok = idx == 0 || tag_lower.as_bytes()[idx - 1].is_ascii_whitespace();
        let after = idx + name.len();
        search = after;
        if !before_ok {
            continue;
        }
        let rest = tag[after..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        if let Some(inner) = rest.strip_prefix('"') {
            return inner.split('"').next();
        }
        if let Some(inner) = rest.strip_prefix('\'') {
            return inner.split('\'').next();
        }
        return rest
            .split(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
            .next()
            .filter(|v| !v.is_empty());
    }
    None
}

pub fn parse_user_cookie<'a>(headers: impl Iterator<Item = &'a str>) -> Option<String> {
    for raw in headers {
        let pair = raw.split(';').next()?.trim();
        if pair.starts_with("user=") && pair.len() > 5 {
            return Some(pair.to_owned());
        }
    }
    None
}

pub fn extract_hidden_input(html: &str, name: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find("<input") {
        let start = pos + rel;
        let end = lower[start..].find('>').map(|e| start + e + 1)?;
        pos = end;
        let tag = &html[start..end];
        let tag_lower = &lower[start..end];
        if attr_value(tag, tag_lower, "name") == Some(name)
            && let Some(val) = attr_value(tag, tag_lower, "value")
        {
            return Some(plain_text(val));
        }
    }
    None
}

pub fn extract_vote_path(html: &str, item_id: u64, how: &str) -> Option<String> {
    let needle = format!("vote?id={item_id}&how={how}&");
    let needle_esc = format!("vote?id={item_id}&amp;how={how}&amp;");
    let mut search = 0usize;
    while let Some(rel) = html[search..].find("vote?id=") {
        let start = search + rel;
        let rest = &html[start..];
        let end = rest
            .find(|c: char| c == '"' || c == '\'' || c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        let raw = &rest[..end];
        search = start + end.max(1);
        if raw.starts_with(&needle) || raw.starts_with(&needle_esc) {
            return Some(plain_text(raw));
        }
    }
    None
}

pub fn resolve_url(base: &str, candidate: &str) -> Option<String> {
    let c = candidate.trim();
    if c.is_empty() || c.chars().any(char::is_control) {
        return None;
    }
    let lower = c.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Some(c.to_owned());
    }
    if lower.starts_with("//") {
        let scheme = base.split_once("://").map_or("https", |(s, _)| s);
        return Some(format!("{scheme}:{c}"));
    }
    if c.contains(':') && !c.starts_with('/') {
        return None;
    }
    let (scheme, rest) = base.split_once("://")?;
    let origin_host = rest.split('/').next()?;
    if c.starts_with('/') {
        Some(format!("{scheme}://{origin_host}{c}"))
    } else {
        let path = rest.split_once('/').map_or("", |(_, p)| p);
        let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
        if dir.is_empty() {
            Some(format!("{scheme}://{origin_host}/{c}"))
        } else {
            Some(format!("{scheme}://{origin_host}/{dir}/{c}"))
        }
    }
}

pub fn domain(url: Option<&str>) -> &str {
    let Some(url) = url.filter(|url| !url.trim().is_empty()) else {
        return "news.ycombinator.com";
    };
    let host = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest)
        .split('/')
        .next()
        .unwrap_or(url);
    host.strip_prefix("www.").unwrap_or(host)
}

pub fn relative_time(unix_secs: Option<u64>, now_secs: u64) -> String {
    let Some(then) = unix_secs else {
        return String::new();
    };
    let delta = now_secs.saturating_sub(then);
    if delta < 60 {
        "just now".to_owned()
    } else if delta < 3600 {
        format!("{}m ago", delta / 60)
    } else if delta < 86_400 {
        format!("{}h ago", delta / 3600)
    } else if delta < 86_400 * 30 {
        format!("{}d ago", delta / 86_400)
    } else if delta < 86_400 * 365 {
        format!("{}mo ago", delta / (86_400 * 30))
    } else {
        format!("{}y ago", delta / (86_400 * 365))
    }
}

/// Convert the limited HTML subset returned by the HN API into readable plain text.
pub fn plain_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut chars = html.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '<' => {
                let mut tag = String::new();
                for inner in chars.by_ref() {
                    if inner == '>' {
                        break;
                    }
                    tag.push(inner);
                }
                let name = tag
                    .trim_start()
                    .trim_start_matches('/')
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(name.as_str(), "p" | "br" | "pre") && !out.is_empty() {
                    if name == "p" {
                        push_newline(&mut out, 2);
                    } else {
                        push_newline(&mut out, 1);
                    }
                }
            }
            '&' => {
                let mut entity = String::new();
                let mut closed = false;
                while let Some(&next) = chars.peek() {
                    if next == ';' {
                        chars.next();
                        closed = true;
                        break;
                    }
                    if entity.len() >= 10 || next.is_whitespace() || next == '&' || next == '<' {
                        break;
                    }
                    entity.push(next);
                    chars.next();
                }
                if closed && let Some(decoded) = decode_entity(&entity) {
                    out.push(decoded);
                } else {
                    out.push('&');
                    out.push_str(&entity);
                }
            }
            _ => out.push(ch),
        }
    }
    out.trim().to_owned()
}

pub(super) fn push_newline(out: &mut String, count: usize) {
    let existing = out.chars().rev().take_while(|&c| c == '\n').count();
    for _ in existing..count {
        out.push('\n');
    }
}

pub(super) fn decode_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            u32::from_str_radix(&entity[2..], 16)
                .ok()
                .and_then(char::from_u32)
        }
        _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
        _ => None,
    }
}
