use model2vec_rs::model::StaticModel;
use std::sync::OnceLock;

pub const DIM: usize = 256;
pub const FINGERPRINT: &str = "blink-8m-int8-256-v1";

pub trait Embedder: Send + Sync {
    fn fingerprint(&self) -> &str;
    fn embed(&self, text: &str) -> Option<Vec<f32>>;
}

pub struct BlinkEmbedder;

impl Embedder for BlinkEmbedder {
    fn fingerprint(&self) -> &str {
        FINGERPRINT
    }

    fn embed(&self, text: &str) -> Option<Vec<f32>> {
        let vector = model()?.encode_single(text);
        (vector.len() == DIM).then_some(vector)
    }
}

static MODEL: OnceLock<Option<StaticModel>> = OnceLock::new();

fn model() -> Option<&'static StaticModel> {
    MODEL
        .get_or_init(|| {
            StaticModel::from_bytes(
                include_bytes!("../../assets/blink-8m/tokenizer.json").as_slice(),
                include_bytes!("../../assets/blink-8m/model.safetensors").as_slice(),
                include_bytes!("../../assets/blink-8m/config.json").as_slice(),
                None,
            )
            .ok()
        })
        .as_ref()
}

/// Deterministic hashed bag-of-words embedder for tests.
pub struct FakeEmbedder;

impl Embedder for FakeEmbedder {
    fn fingerprint(&self) -> &str {
        "fake-embedder-v1"
    }

    fn embed(&self, text: &str) -> Option<Vec<f32>> {
        let mut vector = vec![0.0_f32; DIM];
        for word in text.split(|c: char| !c.is_ascii_alphanumeric()) {
            if word.is_empty() {
                continue;
            }
            let lower = word.to_ascii_lowercase();
            let mut hash = 1469598103934665603_u64;
            for byte in lower.bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(1099511628211);
            }
            let idx = (hash as usize) % DIM;
            vector[idx] += if (hash >> 32) & 1 == 0 { 1.0 } else { -1.0 };
        }
        let norm = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > 0.0 {
            for value in &mut vector {
                *value /= norm;
            }
        }
        Some(vector)
    }
}
