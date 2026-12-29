use super::*;

pub(super) fn cosine_sparse(a: &HashMap<String, f32>, b: &HashMap<String, f32>) -> f32 {
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut dot = 0.0f32;
    for (k, &v) in small {
        if let Some(&ov) = large.get(k) {
            dot += v * ov;
        }
    }
    dot
}

pub(super) fn cosine_dense(a: &[f32], b: &[f32]) -> f32 {
    let mut dot = 0.0f32;
    let mut an = 0.0f32;
    let mut bn = 0.0f32;
    for (&x, &y) in a.iter().zip(b) {
        dot += x * y;
        an += x * x;
        bn += y * y;
    }
    let denom = (an * bn).sqrt();
    if denom > 1e-12 { dot / denom } else { 0.0 }
}

pub(super) fn bm25_tf(count: f32) -> f32 {
    (count * (BM25_K1 + 1.0)) / (count + BM25_K1)
}

pub(super) fn add_field_terms(
    out: &mut HashMap<String, (f32, String)>,
    text: &str,
    field_weight: f32,
    add_bigrams: bool,
) {
    let tokens = tokenize(text);
    if tokens.is_empty() {
        return;
    }
    let mut counts = HashMap::<String, (usize, String)>::new();
    for (stem, display) in &tokens {
        counts
            .entry(stem.clone())
            .and_modify(|(c, _)| *c += 1)
            .or_insert_with(|| (1, display.clone()));
    }
    for (stem, (count, display)) in counts {
        let w = field_weight * bm25_tf(count as f32);
        let key = format!("t:{stem}");
        out.entry(key)
            .and_modify(|(existing, _)| *existing += w)
            .or_insert((w, display));
    }
    if add_bigrams && tokens.len() >= 2 {
        for pair in tokens.windows(2) {
            let key = format!("bi:{}_{}", pair[0].0, pair[1].0);
            let label = format!("{} {}", pair[0].1, pair[1].1);
            let w = field_weight * 0.45;
            out.entry(key)
                .and_modify(|(existing, _)| *existing += w)
                .or_insert((w, label));
        }
    }
}

pub(super) fn extract_features(
    story: &StoryText,
    use_content: bool,
) -> HashMap<String, (f32, String)> {
    let mut out = HashMap::new();
    add_field_terms(&mut out, &story.title, 3.0, true);

    let dom = normalize_domain(&story.domain);
    if !dom.is_empty() && dom != "news.ycombinator.com" {
        out.insert(format!("dom:{dom}"), (2.6, dom.clone()));
        let root = root_domain(&dom);
        if root != dom {
            out.insert(format!("root:{root}"), (1.1, root.to_owned()));
        }
    }

    let author = story.author.trim().to_ascii_lowercase();
    if !author.is_empty() {
        out.insert(
            format!("by:{author}"),
            (1.4, format!("by {}", story.author.trim())),
        );
    }

    let title_lower = story.title.to_ascii_lowercase();
    if title_lower.starts_with("ask hn") {
        out.insert("tag:ask".to_owned(), (0.9, "Ask HN".to_owned()));
    } else if title_lower.starts_with("show hn") {
        out.insert("tag:show".to_owned(), (0.9, "Show HN".to_owned()));
    } else if title_lower.starts_with("tell hn") {
        out.insert("tag:tell".to_owned(), (0.9, "Tell HN".to_owned()));
    }
    if title_lower.contains("[pdf]") {
        out.insert("tag:pdf".to_owned(), (0.7, "PDF".to_owned()));
    }
    if title_lower.contains("[video]") {
        out.insert("tag:video".to_owned(), (0.7, "Video".to_owned()));
    }

    if use_content {
        if !story.summary.is_empty() {
            add_field_terms(&mut out, &story.summary, 1.85, false);
        }
        if !story.text.is_empty() {
            add_field_terms(&mut out, &story.text, 1.45, false);
        }
        if !story.discussion.is_empty() {
            add_field_terms(&mut out, &story.discussion, 0.5, false);
        }
    }
    out
}

pub(super) fn dedup_key(token: &str) -> String {
    let s = stem_word(token);
    s.strip_suffix('e')
        .filter(|b| b.len() >= 3)
        .unwrap_or(&s)
        .to_owned()
}

pub(super) fn join_natural(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} & {b}"),
        [rest @ .., last] => format!("{} & {last}", rest.join(", ")),
    }
}

pub(super) fn clip_title(title: &str, max_chars: usize) -> String {
    let trimmed = title.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_owned();
    }
    let slice: String = trimmed.chars().take(max_chars).collect();
    let cut = slice.rfind(' ').map_or(slice.as_str(), |p| &slice[..p]);
    format!("{}…", cut.trim_end())
}

pub(super) fn format_reason(
    contribs: &[(f32, &str, &str)],
    source: Option<(&str, &str)>,
) -> (String, String) {
    let mut topic_labels = Vec::<String>::new();
    let mut source_labels = Vec::<String>::new();
    let mut seen_keys = HashSet::<String>::new();

    for &(_, feat, label) in contribs {
        if topic_labels.len() + source_labels.len() >= 3 {
            break;
        }
        if feat.starts_with("dom:")
            || feat.starts_with("root:")
            || feat.starts_with("by:")
            || feat.starts_with("tag:")
        {
            let norm = label.to_ascii_lowercase();
            if seen_keys.insert(norm) {
                source_labels.push(label.to_owned());
            }
        } else {
            let raw = label.to_ascii_lowercase();
            let keys: Vec<String> = raw.split_whitespace().map(dedup_key).collect();
            if keys.iter().any(|k| seen_keys.contains(k)) {
                continue;
            }
            for k in keys {
                seen_keys.insert(k);
            }
            topic_labels.push(raw);
        }
    }

    let verb = match source.map(|(k, _)| k) {
        Some("bookmark") => "saved",
        Some("upvote") => "upvoted",
        Some("more") => "liked",
        Some("read") => "read",
        _ => "liked",
    };

    let short_topics = &topic_labels[..topic_labels.len().min(2)];
    let reason = if let Some(first_src) = source_labels.first() {
        if short_topics.is_empty() {
            if let Some(author) = first_src.strip_prefix("by ") {
                format!("More by {author}")
            } else {
                format!(
                    "{} {first_src}",
                    match verb {
                        "saved" => "Saved",
                        "upvoted" => "Upvoted",
                        "read" => "Read",
                        _ => "Liked",
                    }
                )
            }
        } else {
            let joined = join_natural(short_topics);
            format!("{joined} · {first_src}")
        }
    } else if !short_topics.is_empty() {
        let joined = join_natural(short_topics);
        match verb {
            "saved" => format!("Saved · {joined}"),
            "upvoted" => format!("Upvoted · {joined}"),
            "read" => format!("Read · {joined}"),
            "liked" => format!("Liked · {joined}"),
            _ => format!("About {joined}"),
        }
    } else {
        "For your interests".to_owned()
    };

    let detail = if let Some((kind, title)) = source {
        let action = match kind {
            "bookmark" => "saved",
            "upvote" => "upvoted",
            "more" => "liked",
            "read" => "read",
            _ => "liked",
        };
        let clipped = clip_title(title, 56);
        let mut parts = Vec::new();
        if !topic_labels.is_empty() {
            parts.push(join_natural(&topic_labels));
        }
        if !source_labels.is_empty() {
            parts.push(source_labels.join(", "));
        }
        if parts.is_empty() {
            format!("Because you {action} “{clipped}”")
        } else {
            format!("Because you {action} “{clipped}” · {}", parts.join(" · "))
        }
    } else {
        reason.clone()
    };

    (reason, detail)
}

pub(super) fn normalize_domain(domain: &str) -> String {
    let d = domain.trim().to_ascii_lowercase();
    d.strip_prefix("www.").unwrap_or(&d).to_owned()
}

pub(super) fn root_domain(domain: &str) -> &str {
    let parts: Vec<&str> = domain.split('.').collect();
    if parts.len() <= 2 {
        return domain;
    }
    let last2 = &parts[parts.len() - 2..];
    if matches!(last2[0], "co" | "org" | "ac" | "gov" | "edu" | "com") && parts.len() >= 3 {
        let idx = domain
            .rmatch_indices('.')
            .nth(2)
            .map_or(0, |(pos, _)| pos + 1);
        &domain[idx..]
    } else {
        let idx = domain
            .rmatch_indices('.')
            .nth(1)
            .map_or(0, |(pos, _)| pos + 1);
        &domain[idx..]
    }
}

pub(super) fn tokenize(text: &str) -> Vec<(String, String)> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '+' && c != '#')
        .filter_map(|raw| {
            let trimmed =
                raw.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '+' && c != '#');
            let lower = trimmed.to_ascii_lowercase();
            let clean = lower.trim_end_matches(|c: char| c == '+' || c == '#');
            if lower.is_empty() || STOP_WORDS.contains(&clean) {
                return None;
            }
            let keep = lower.len() >= 3
                || SHORT_TECH_TERMS.contains(&lower.as_str())
                || lower == "c++"
                || lower == "c#";
            if !keep || lower.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let stem = stem_word(&lower);
            if STOP_WORDS.contains(&stem.as_str()) {
                return None;
            }
            Some((stem, lower))
        })
        .collect()
}

pub(super) fn stem_word(word: &str) -> String {
    if word.contains('+') || word.contains('#') || word.len() <= 4 {
        return word.to_owned();
    }
    if let Some(base) = word.strip_suffix("ies")
        && base.len() >= 2
    {
        return format!("{base}y");
    }
    if let Some(base) = word.strip_suffix("ing")
        && base.len() >= 3
    {
        return base.to_owned();
    }
    if let Some(base) = word.strip_suffix("ers")
        && base.len() >= 3
    {
        return base.to_owned();
    }
    if let Some(base) = word.strip_suffix("tions")
        && base.len() >= 3
    {
        return format!("{base}t");
    }
    if let Some(base) = word.strip_suffix("tion")
        && base.len() >= 3
    {
        return format!("{base}t");
    }
    if let Some(base) = word.strip_suffix("ed")
        && base.len() >= 3
    {
        return base.to_owned();
    }
    if let Some(base) = word.strip_suffix("es")
        && base.len() >= 3
        && (base.ends_with('s')
            || base.ends_with('x')
            || base.ends_with("ch")
            || base.ends_with("sh"))
    {
        return base.to_owned();
    }
    if let Some(base) = word.strip_suffix('s')
        && !base.ends_with('s')
        && base.len() >= 3
    {
        return base.to_owned();
    }
    word.to_owned()
}
