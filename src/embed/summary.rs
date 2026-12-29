use super::Embedder;

const SUMMARY_MAX_CHARS: usize = 1200;
const MMR_LAMBDA: f32 = 0.7;

/// Extract a query-independent summary by ranking sentences against their centroid with MMR.
pub fn extractive_summary(embedder: &dyn Embedder, text: &str, k: usize) -> Option<String> {
    if k == 0 {
        return None;
    }
    let sentences = split_sentences(text);
    let mut embedded = Vec::<(usize, Vec<f32>)>::new();
    for (index, sentence) in sentences.iter().enumerate() {
        if let Some(vector) = embedder.embed(sentence) {
            embedded.push((index, vector));
        }
    }
    let Some(dim) = embedded.first().map(|(_, vector)| vector.len()) else {
        return None;
    };
    if dim == 0 {
        return None;
    }
    embedded.retain(|(_, vector)| vector.len() == dim);
    if embedded.is_empty() {
        return None;
    }

    let mut centroid = vec![0.0_f32; dim];
    for (_, vector) in &embedded {
        for (slot, &value) in centroid.iter_mut().zip(vector) {
            *slot += value;
        }
    }
    let count = embedded.len() as f32;
    for value in &mut centroid {
        *value /= count;
    }
    let relevance: Vec<f32> = embedded
        .iter()
        .map(|(_, vector)| cosine(vector, &centroid))
        .collect();

    let selected_count = k.min(embedded.len());
    let mut selected: Vec<usize> = Vec::with_capacity(selected_count);
    let mut used = vec![false; embedded.len()];
    for _ in 0..selected_count {
        let mut best = None;
        let mut best_score = f32::NEG_INFINITY;
        for index in 0..embedded.len() {
            if used[index] {
                continue;
            }
            let redundancy = selected
                .iter()
                .map(|&other| cosine(&embedded[index].1, &embedded[other].1))
                .fold(0.0_f32, f32::max);
            let score = MMR_LAMBDA * relevance[index] - (1.0 - MMR_LAMBDA) * redundancy;
            if best.is_none() || score > best_score {
                best = Some(index);
                best_score = score;
            }
        }
        let Some(index) = best else {
            break;
        };
        used[index] = true;
        selected.push(index);
    }
    selected.sort_by_key(|&index| embedded[index].0);
    let summary = selected
        .into_iter()
        .map(|index| sentences[embedded[index].0])
        .collect::<Vec<_>>()
        .join(" ");
    Some(clip_chars(&summary, SUMMARY_MAX_CHARS))
}

fn split_sentences(text: &str) -> Vec<&str> {
    let mut sentences = Vec::new();
    let mut start = 0usize;
    let mut chars = text.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        let hard_break = matches!(ch, '\n' | '\r' | '|');
        let terminator = matches!(ch, '.' | '!' | '?');
        if !hard_break && !terminator {
            continue;
        }
        let end = index + ch.len_utf8();
        if terminator {
            let next = chars.peek().map(|&(_, c)| c);
            if next.is_some_and(|c| {
                !c.is_whitespace() && !matches!(c, '"' | '\'' | ')' | ']' | '”' | '’')
            }) {
                continue;
            }
        }
        let cut = if hard_break { index } else { end };
        let piece = text[start..cut].trim();
        if !piece.is_empty() && piece.chars().any(|c| c.is_alphanumeric()) {
            sentences.push(piece);
        }
        start = end;
    }
    let tail = text[start..].trim();
    if !tail.is_empty() && tail.chars().any(|c| c.is_alphanumeric()) {
        sentences.push(tail);
    }
    sentences
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let mut dot = 0.0_f32;
    let mut an = 0.0_f32;
    let mut bn = 0.0_f32;
    for (&x, &y) in a.iter().zip(b) {
        dot += x * y;
        an += x * x;
        bn += y * y;
    }
    let denom = (an * bn).sqrt();
    if denom > 1e-12 { dot / denom } else { 0.0 }
}

fn clip_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    text.chars()
        .take(max_chars)
        .collect::<String>()
        .trim_end()
        .to_owned()
}
