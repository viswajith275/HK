use super::*;

#[test]
fn extractive_summary_keeps_relevant_sentences_in_order_and_clips() {
    let text =
        "Rust compiler internals. Gardening tomatoes in spring. Rust compiler borrow checker.";
    let summary = extractive_summary(&FakeEmbedder, text, 2).unwrap();
    let rust = summary.find("Rust compiler internals").unwrap();
    let borrow = summary.find("Rust compiler borrow checker").unwrap();
    assert!(rust < borrow);
    assert!(!summary.contains("Gardening"));

    let long = format!("{}. {}", "alpha ".repeat(400), "beta ".repeat(400));
    let clipped = extractive_summary(&FakeEmbedder, &long, 1).unwrap();
    assert!(clipped.chars().count() <= 1200);
}
