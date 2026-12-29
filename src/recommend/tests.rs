use super::*;
use rusqlite::Connection;

fn story(id: u64, title: &str, domain: &str) -> StoryText {
    StoryText {
        id,
        title: title.into(),
        domain: domain.into(),
        ..StoryText::default()
    }
}

#[test]
fn recommends_matching_unseen_story_and_clears_profile() {
    let mut db = Store::open(None).unwrap();
    db.save_story(
        &StoryText {
            id: 1,
            title: "Rust compiler internals".into(),
            domain: "rust-lang.org".into(),
            text: "Rust compiler borrow checker".into(),
            ..StoryText::default()
        },
        10,
    )
    .unwrap();
    db.record(1, Signal::Bookmark, 10).unwrap();
    let candidates = vec![StoryText {
        id: 2,
        title: "Rust compiler optimizations".into(),
        domain: "example.org".into(),
        text: "compiler optimization details".into(),
        ..StoryText::default()
    }];
    let res = db.recommend(&candidates, &HashSet::new(), 10).unwrap();
    assert_eq!(res.len(), 1);
    assert!(res[0].reason.to_ascii_lowercase().contains("saved"));
    assert!(res[0].reason.to_ascii_lowercase().contains("rust"));
    assert!(
        res[0]
            .detail
            .contains("Because you saved “Rust compiler internals”")
    );
    db.record(2, Signal::Dismiss, 11).unwrap();
    assert!(
        db.recommend(&candidates, &HashSet::new(), 10)
            .unwrap()
            .is_empty()
    );
    db.clear_signals().unwrap();
    assert!(db.candidates(10).unwrap().len() == 1);
    assert!(
        db.recommend(&candidates, &HashSet::new(), 10)
            .unwrap()
            .is_empty()
    );
    db.clear().unwrap();
    assert!(db.candidates(10).unwrap().is_empty());
}

#[test]
fn empty_profile_has_no_recommendations() {
    let db = Store::open(None).unwrap();
    let item = story(4, "Rust compiler", "example.org");
    assert!(
        db.recommend(&[item], &HashSet::new(), 5)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn migrates_v2_schema_to_v3() {
    let dir = std::env::temp_dir().join(format!("hk_rec_mig_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rec.sqlite3");
    {
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
                "CREATE TABLE stories(id INTEGER PRIMARY KEY, title TEXT NOT NULL, domain TEXT NOT NULL, body TEXT NOT NULL, updated INTEGER NOT NULL, item_json TEXT);
                 CREATE TABLE signals(id INTEGER NOT NULL, kind TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(id,kind));
                 INSERT INTO stories VALUES(1, 'SQLite internals', 'sqlite.org', 'btree', 10, NULL);
                 INSERT INTO signals VALUES(1, 'bookmark', 10);
                 PRAGMA user_version=2;",
            )
            .unwrap();
    }
    let db = Store::open(Some(&path)).unwrap();
    assert_eq!(db.stats().unwrap().bookmarks, 1);
    let loaded = db.candidates(5).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].title, "SQLite internals");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn read_signal_controls_matching_and_semantic_is_always_on() {
    let mut db = Store::open(None).unwrap();
    let s1 = StoryText {
        id: 1,
        title: "Interesting article".into(),
        domain: "a.example".into(),
        summary: "Deep dive into WebGPU compute shaders and WGSL pipelines".into(),
        ..StoryText::default()
    };
    let s2 = StoryText {
        id: 2,
        title: "Graphics notes".into(),
        domain: "b.example".into(),
        summary: "Optimizing WebGPU compute shaders for desktop apps".into(),
        ..StoryText::default()
    };
    db.save_story(&s1, 100).unwrap();
    db.save_story(&s2, 100).unwrap();
    db.record(1, Signal::Read, 100).unwrap();

    let cfg_on = RankConfig {
        use_reads: true,
        use_content: true,
        now_secs: 100,
        ..RankConfig::default()
    };
    assert_eq!(
        db.recommend_with(&[s2.clone()], &HashSet::new(), 5, cfg_on)
            .unwrap()
            .len(),
        1
    );

    let cfg_no_reads = RankConfig {
        use_reads: false,
        ..cfg_on
    };
    assert!(
        db.recommend_with(&[s2.clone()], &HashSet::new(), 5, cfg_no_reads)
            .unwrap()
            .is_empty()
    );

    let cfg_no_content = RankConfig {
        use_content: false,
        ..cfg_on
    };
    assert_eq!(
        db.recommend_with(&[s2], &HashSet::new(), 5, cfg_no_content)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn discussion_updates_deduplicate_instead_of_growing_forever() {
    let mut db = Store::open(None).unwrap();
    db.save_story(&story(1, "Topic", "example.com"), 10)
        .unwrap();
    db.set_discussion(1, "Great point about allocator design", 11)
        .unwrap();
    db.set_discussion(1, "Great point about allocator design", 12)
        .unwrap();
    let loaded = db.candidates(5).unwrap();
    assert_eq!(loaded[0].discussion, "Great point about allocator design");
}

#[test]
fn domain_diversity_and_negative_feedback_rank_better() {
    let mut db = Store::open(None).unwrap();
    let seed = StoryText {
        id: 1,
        title: "Rust async runtime internals".into(),
        domain: "blog.rust-lang.org".into(),
        author: "matklad".into(),
        ..StoryText::default()
    };
    let dislike = StoryText {
        id: 2,
        title: "Crypto token launch guide".into(),
        domain: "tokens.example".into(),
        ..StoryText::default()
    };
    db.save_story(&seed, 100).unwrap();
    db.save_story(&dislike, 100).unwrap();
    db.record(1, Signal::Bookmark, 100).unwrap();
    db.record(2, Signal::LessLikeThis, 100).unwrap();

    let candidates = vec![
        story(10, "Rust async patterns", "alpha.example"),
        story(11, "Rust async benchmarks", "alpha.example"),
        story(12, "Rust async scheduling", "beta.example"),
        story(13, "Crypto token launch tips", "tokens.example"),
    ];
    for c in &candidates {
        db.save_story(c, 100).unwrap();
    }
    let cfg = RankConfig {
        diversify: true,
        now_secs: 100,
        ..RankConfig::default()
    };
    let ranked = db
        .recommend_with(&candidates, &HashSet::new(), 4, cfg)
        .unwrap();
    assert!(!ranked.iter().any(|s| s.id == 13));
    assert!(ranked.len() >= 2);
    let first_dom = candidates
        .iter()
        .find(|c| c.id == ranked[0].id)
        .unwrap()
        .domain
        .as_str();
    let second_dom = candidates
        .iter()
        .find(|c| c.id == ranked[1].id)
        .unwrap()
        .domain
        .as_str();
    assert_ne!(first_dom, second_dom);
}

#[test]
fn reasons_exclude_stopwords_and_url_tlds() {
    let mut db = Store::open(None).unwrap();
    let a = story(1, "The new guide for using SQLite on org", "example.org");
    let b = story(2, "The new guide for using PostgreSQL on org", "other.org");
    db.save_story(&a, 10).unwrap();
    db.save_story(&b, 10).unwrap();
    db.record(1, Signal::Bookmark, 10).unwrap();
    let res = db.recommend(&[b], &HashSet::new(), 5).unwrap();
    for s in res {
        let lower = s.reason.to_ascii_lowercase();
        assert!(!lower.contains("org"));
        assert!(!lower.contains("the"));
        assert!(!lower.contains("for"));
        assert!(!lower.contains("using"));
    }
}

#[test]
fn migrates_v3_to_v4_and_clears_stale_embeddings() {
    let dir = std::env::temp_dir().join(format!("hk_rec_mig_v4_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rec.sqlite3");
    {
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
                "CREATE TABLE stories(id INTEGER PRIMARY KEY, title TEXT NOT NULL, domain TEXT NOT NULL, body TEXT NOT NULL, updated INTEGER NOT NULL, item_json TEXT, author TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL DEFAULT 'story', summary TEXT NOT NULL DEFAULT '', discussion TEXT NOT NULL DEFAULT '', score INTEGER NOT NULL DEFAULT 0, descendants INTEGER NOT NULL DEFAULT 0, story_time INTEGER);
                 CREATE TABLE signals(id INTEGER NOT NULL, kind TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(id,kind));
                 INSERT INTO stories VALUES(1, 'SQLite internals', 'sqlite.org', 'btree', 10, NULL, '', 'story', '', '', 1, 0, NULL);
                 INSERT INTO signals VALUES(1, 'bookmark', 10);
                 PRAGMA user_version=3;",
            )
            .unwrap();
    }
    let embedder: Arc<dyn Embedder> = Arc::new(crate::embed::FakeEmbedder);
    {
        let mut db = Store::open_with_embedder(Some(&path), Arc::clone(&embedder)).unwrap();
        let version: i64 = db
            .db
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 5);
        db.save_story(&story(1, "SQLite internals", "sqlite.org"), 11)
            .unwrap();
        let blob: Option<Vec<u8>> = db
            .db
            .query_row("SELECT embedding FROM stories WHERE id=1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(blob.unwrap().len(), embed::DIM * 4);
    }
    struct OtherEmbedder;
    impl Embedder for OtherEmbedder {
        fn fingerprint(&self) -> &str {
            "other-model"
        }
        fn embed(&self, _: &str) -> Option<Vec<f32>> {
            Some(vec![0.0; embed::DIM])
        }
    }
    let db = Store::open_with_embedder(Some(&path), Arc::new(OtherEmbedder)).unwrap();
    let remaining: i64 = db
        .db
        .query_row(
            "SELECT COUNT(*) FROM stories WHERE embedding IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(remaining, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stores_summary_with_source_and_migrates_v4() {
    let mut db = Store::open(None).unwrap();
    let mut saved = story(1, "SQLite internals", "sqlite.org");
    db.save_story(&saved, 10).unwrap();
    db.update_summary_with_source(1, "A stored model summary for testing.", "qwen·v2", 11)
        .unwrap();
    assert_eq!(
        db.summary(1).unwrap(),
        Some((
            "A stored model summary for testing.".to_owned(),
            "qwen·v2".to_owned()
        ))
    );
    saved.summary = String::new();
    db.save_story(&saved, 12).unwrap();
    assert_eq!(db.summary(1).unwrap().unwrap().1, "qwen·v2");

    let dir = std::env::temp_dir().join(format!("hk_rec_mig_v5_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rec.sqlite3");
    {
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
                "CREATE TABLE stories(id INTEGER PRIMARY KEY, title TEXT NOT NULL, domain TEXT NOT NULL, body TEXT NOT NULL, updated INTEGER NOT NULL, item_json TEXT, author TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL DEFAULT 'story', summary TEXT NOT NULL DEFAULT '', discussion TEXT NOT NULL DEFAULT '', score INTEGER NOT NULL DEFAULT 0, descendants INTEGER NOT NULL DEFAULT 0, story_time INTEGER, embedding BLOB);
                 CREATE TABLE signals(id INTEGER NOT NULL, kind TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(id,kind));
                 CREATE TABLE rec_meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO stories(id, title, domain, body, updated, summary) VALUES(1, 'SQLite internals', 'sqlite.org', 'btree', 10, 'old excerpt');
                 PRAGMA user_version=4;",
            )
            .unwrap();
    }
    let db = Store::open(Some(&path)).unwrap();
    let version: i64 = db
        .db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 5);
    assert_eq!(
        db.summary(1).unwrap(),
        Some(("old excerpt".to_owned(), String::new()))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn semantic_matching_blends_dense_and_reports_similar_source() {
    struct PairedEmbedder;
    impl Embedder for PairedEmbedder {
        fn fingerprint(&self) -> &str {
            "paired-v1"
        }
        fn embed(&self, text: &str) -> Option<Vec<f32>> {
            let mut vector = vec![0.0_f32; embed::DIM];
            if text.contains("Alpha") || text.contains("Beta") {
                vector[0] = 1.0;
            } else {
                vector[1] = 1.0;
            }
            Some(vector)
        }
    }
    let mut db = Store::open_with_embedder(None, Arc::new(PairedEmbedder)).unwrap();
    let saved = story(1, "Alpha project", "alpha.example");
    let candidate = story(2, "Beta release", "beta.example");
    db.save_story(&saved, 10).unwrap();
    db.record(1, Signal::Bookmark, 10).unwrap();

    let cfg = RankConfig {
        now_secs: 10,
        ..RankConfig::default()
    };
    let ranked = db
        .recommend_with(&[candidate], &HashSet::new(), 5, cfg)
        .unwrap();
    assert_eq!(ranked.len(), 1);
    assert_eq!(ranked[0].id, 2);
    assert_eq!(ranked[0].reason, "Similar to “Alpha project”");
}

#[test]
fn semantic_matching_falls_back_to_bm25_without_embeddings() {
    struct NoEmbedder;
    impl Embedder for NoEmbedder {
        fn fingerprint(&self) -> &str {
            "none-v1"
        }
        fn embed(&self, _: &str) -> Option<Vec<f32>> {
            None
        }
    }
    let mut db = Store::open_with_embedder(None, Arc::new(NoEmbedder)).unwrap();
    let saved = StoryText {
        id: 1,
        title: "Rust compiler internals".into(),
        domain: "rust-lang.org".into(),
        ..StoryText::default()
    };
    let candidate = story(2, "Rust compiler optimizations", "example.org");
    db.save_story(&saved, 10).unwrap();
    db.record(1, Signal::Bookmark, 10).unwrap();
    let cfg = RankConfig {
        now_secs: 10,
        ..RankConfig::default()
    };
    let ranked = db
        .recommend_with(&[candidate], &HashSet::new(), 5, cfg)
        .unwrap();
    assert_eq!(ranked.len(), 1);
    assert!(ranked[0].reason.to_ascii_lowercase().contains("rust"));
}

#[test]
fn more_like_this_boosts_similar_and_sets_recurring_topic() {
    let mut db = Store::open(None).unwrap();
    let s1 = story(1, "SQLite query planner deep dive", "sqlite.org");
    let s2 = story(2, "SQLite WAL checkpoints explained", "blog.example");
    let cand = story(3, "SQLite index internals", "notes.example");
    let noise1 = story(4, "Gardening tips for spring tomatoes", "plants.example");
    let noise2 = story(5, "Sourdough bread hydration ratios", "baking.example");
    let noise3 = story(6, "Bicycle frame geometry basics", "bikes.example");
    for (idx, item) in [&s1, &s2, &cand, &noise1, &noise2, &noise3]
        .iter()
        .enumerate()
    {
        db.save_story(item, 100 + idx as i64).unwrap();
    }
    db.record(1, Signal::MoreLikeThis, 100).unwrap();
    db.record(2, Signal::Read, 101).unwrap();

    let ranked = db.recommend(&[cand, noise1], &HashSet::new(), 5).unwrap();
    assert_eq!(ranked.len(), 1);
    assert_eq!(ranked[0].id, 3);
    assert_eq!(ranked[0].recurring_topic.as_deref(), Some("sqlite"));
    assert!(ranked[0].reason.to_ascii_lowercase().contains("liked"));
}
