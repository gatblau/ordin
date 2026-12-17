//! `OnnxEmbedder` and `OnnxReranker`: the two bundled models in-process through `fastembed`
//! (ADR-033, SA-MEM-01), loaded on first use and unloaded after 10 minutes without a call.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use fastembed::{
    InitOptionsUserDefined, Pooling, RerankInitOptionsUserDefined, TextEmbedding, TextRerank,
    TokenizerFiles, UserDefinedEmbeddingModel, UserDefinedRerankingModel,
};
use memory::types::ports::{EmbeddingClient, ProviderError, RerankClient};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::config::{ModelManifest, MODEL_IDLE_SECS, MODEL_THREADS, RERANK_IDLE_SECS};

/// The bundled files, relative to `MemoryServiceConfig::models_dir`.
pub(crate) const EMBEDDING_MODEL: &str = "embedding/model.onnx";
pub(crate) const RERANK_MODEL: &str = "reranker/model.onnx";
const TOKENIZER_FILES: [&str; 4] = [
    "tokenizer.json",
    "config.json",
    "special_tokens_map.json",
    "tokenizer_config.json",
];
/// `intfloat/multilingual-e5-small` and the reranker both read at most 512 tokens.
const MAX_LENGTH: usize = 512;

/// Every file §1 step 3 checks.
pub(crate) fn bundled_files() -> Vec<String> {
    let mut files = vec![EMBEDDING_MODEL.to_owned(), RERANK_MODEL.to_owned()];
    for model in ["embedding", "reranker"] {
        for name in TOKENIZER_FILES {
            files.push(format!("{model}/{name}"));
        }
    }
    files
}

/// §1 step 3: presence and SHA-256 of every bundled file against the manifest. Logs
/// `memory.model_missing { file }` for each that fails; the service still starts.
pub(crate) async fn check_models(models_dir: &Path, manifest: &ModelManifest) -> bool {
    let dir = models_dir.to_path_buf();
    let manifest = manifest.clone();
    let failed = tokio::task::spawn_blocking(move || {
        bundled_files()
            .into_iter()
            .filter(|file| {
                let digest = crate::service::file_sha256(&dir.join(file)).ok();
                digest.is_none() || digest.as_deref() != manifest.digest_of(file)
            })
            .collect::<Vec<String>>()
    })
    .await
    .unwrap_or_else(|_| bundled_files());
    // MEM-MD-6: when no model file is there at all, the models are not downloaded yet (the person has not
    // agreed, or the build has no models input): one info line, not ten errors Diagnostics would show.
    // A partial or damaged set is still an error per file.
    // spec: ordin-desktop/components/MemoryService#MEM-MD-6
    let none_present = !failed.is_empty() && failed.len() == bundled_files().len() && {
        let dir = models_dir.to_path_buf();
        tokio::task::spawn_blocking(move || bundled_files().iter().all(|f| !dir.join(f).exists()))
            .await
            .unwrap_or(false)
    };
    if none_present {
        tracing::info!(target: "ordin::memory", files = failed.len(), "memory.models_not_downloaded");
    } else {
        for file in &failed {
            tracing::error!(target: "ordin::memory", file = file.to_string().as_str(), "memory.model_missing");
        }
    }
    failed.is_empty()
}

tokio::task_local! {
    static RECALL_QUERY: ();
}

/// Runs `f` with the embedder reading its text as a recall query.
// `EmbeddingClient::embed` is one seam for the three components that embed, and the model needs to
// know which text it has (*Shared Context* §6): "query: " for a recall, "passage: " for stored
// content. A recall embeds inside `Service::recall`, on the caller's task, so a task-local marks it.
pub(crate) async fn as_recall_query<F: Future>(f: F) -> F::Output {
    RECALL_QUERY.scope((), f).await
}

fn input_prefix() -> &'static str {
    if RECALL_QUERY.try_with(|_| ()).is_ok() {
        "query: "
    } else {
        "passage: "
    }
}

/// ONNX Runtime allows one environment per process, and `fastembed` builds its own for a model given
/// none, so the second model would fail to load. Both are given this one.
fn onnx_environment() -> Result<ort::environment::Environment, ProviderError> {
    static ENVIRONMENT: OnceLock<ort::environment::Environment> = OnceLock::new();
    if let Some(environment) = ENVIRONMENT.get() {
        return Ok(environment.clone());
    }
    let built = ort::init()
        .with_name("ordin-memory")
        .build()
        .map_err(load_failed)?;
    Ok(ENVIRONMENT.get_or_init(|| built).clone())
}

/// Plan 41 FU-037: the execution providers both models are given. Left empty, ONNX Runtime picks one
/// itself, and on macOS that is CoreML, which compiles and keeps a model for every input length:
/// the single-fact embeds after a start grew the app past 30 GB in minutes. Registered here, CoreML may take only
/// nodes whose inputs have fixed shapes, which a text model has none of, so everything runs on the CPU.
// spec: ordin-desktop/components/MemoryService#MEM-MD-7
fn execution_providers() -> Vec<ort::ep::ExecutionProviderDispatch> {
    // Plan 41 FU-039 (MEM-MD-7): the CPU provider runs without its arena, which keeps the largest
    // buffer every call ever asked for and gives none of it back until the model is dropped.
    let cpu = ort::ep::CPU::default().with_arena_allocator(false).build();
    #[cfg(target_os = "macos")]
    {
        vec![
            ort::ep::CoreML::default()
                .with_static_input_shapes(true)
                .build(),
            cpu,
        ]
    }
    #[cfg(not(target_os = "macos"))]
    {
        vec![cpu]
    }
}

/// Plan 41 FU-039 (MEM-MD-7): the threads one model runs on. One text at a time needs few, and every
/// thread keeps its own scratch memory; left unset, ONNX Runtime starts one per core.
fn model_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(MODEL_THREADS)
}

/// ONNX Runtime session settings (MEM-MD-7): idle threads sleep instead of spinning on a core, and
/// the weights are not copied a second time into a prepacked form.
const SESSION_SETTINGS: [(&str, &str); 3] = [
    ("session.intra_op.allow_spinning", "0"),
    ("session.inter_op.allow_spinning", "0"),
    ("session.disable_prepacking", "1"),
];

struct Slot<T> {
    model: Option<T>,
    last_used: Instant,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Slot {
            model: None,
            last_used: Instant::now(),
        }
    }
}

/// The two models of one service.
pub(crate) struct Models {
    dir: PathBuf,
    manifest: ModelManifest,
    embedding: Arc<Mutex<Slot<TextEmbedding>>>,
    reranker: Arc<Mutex<Slot<TextRerank>>>,
}

/// A bundled file's bytes, once they match the manifest. These are the bytes the parser is given:
/// a file changed after the check at start, or between the check and the read, is refused here.
fn read_checked(
    dir: &Path,
    manifest: &ModelManifest,
    file: &str,
) -> Result<Vec<u8>, ProviderError> {
    let bytes = std::fs::read(dir.join(file)).map_err(load_failed)?;
    let digest = ordin_types::num::Sha256Hex::from_digest(&Sha256::digest(&bytes).into()).0;
    if manifest.digest_of(file) != Some(digest.as_str()) {
        tracing::error!(target: "ordin::memory", file = file.to_string().as_str(), "memory.model_missing");
        return Err(ProviderError::Transport(
            "the model could not be loaded".to_owned(),
        ));
    }
    Ok(bytes)
}

fn read_tokenizer(
    dir: &Path,
    manifest: &ModelManifest,
    model: &str,
) -> Result<TokenizerFiles, ProviderError> {
    let read = |name: &str| read_checked(dir, manifest, &format!("{model}/{name}"));
    Ok(TokenizerFiles {
        tokenizer_file: read("tokenizer.json")?,
        config_file: read("config.json")?,
        special_tokens_map_file: read("special_tokens_map.json")?,
        tokenizer_config_file: read("tokenizer_config.json")?,
    })
}

fn load_failed(_error: impl std::fmt::Display) -> ProviderError {
    // A loader's error can name a file under the person's home, so the line carries no detail.
    tracing::error!(target: "ordin::memory", "memory.model_load_failed");
    ProviderError::Transport("the model could not be loaded".to_owned())
}

fn load_embedding(dir: &Path, manifest: &ModelManifest) -> Result<TextEmbedding, ProviderError> {
    let started = Instant::now();
    let tokenizer = read_tokenizer(dir, manifest, "embedding")?;
    let onnx = read_checked(dir, manifest, EMBEDDING_MODEL)?;
    let model = TextEmbedding::try_new_from_user_defined(
        UserDefinedEmbeddingModel::new(onnx, tokenizer).with_pooling(Pooling::Mean),
        InitOptionsUserDefined::new()
            .with_environment(onnx_environment()?)
            .with_execution_providers(execution_providers())
            .with_max_length(MAX_LENGTH)
            .with_intra_threads(model_threads())
            .with_session_config(SESSION_SETTINGS[0].0, SESSION_SETTINGS[0].1)
            .with_session_config(SESSION_SETTINGS[1].0, SESSION_SETTINGS[1].1)
            .with_session_config(SESSION_SETTINGS[2].0, SESSION_SETTINGS[2].1),
    )
    .map_err(load_failed)?;
    tracing::info!(
        target: "ordin::memory",
        model = "embedding",
        elapsed_ms = started.elapsed().as_millis() as u64,
        "memory.model_loaded"
    );
    Ok(model)
}

fn load_reranker(dir: &Path, manifest: &ModelManifest) -> Result<TextRerank, ProviderError> {
    let started = Instant::now();
    let tokenizer = read_tokenizer(dir, manifest, "reranker")?;
    let onnx = read_checked(dir, manifest, RERANK_MODEL)?;
    let model = TextRerank::try_new_from_user_defined(
        UserDefinedRerankingModel::new(onnx, tokenizer),
        RerankInitOptionsUserDefined::new()
            .with_environment(onnx_environment()?)
            .with_execution_providers(execution_providers())
            .with_max_length(MAX_LENGTH)
            .with_intra_threads(model_threads())
            .with_session_config(SESSION_SETTINGS[0].0, SESSION_SETTINGS[0].1)
            .with_session_config(SESSION_SETTINGS[1].0, SESSION_SETTINGS[1].1)
            .with_session_config(SESSION_SETTINGS[2].0, SESSION_SETTINGS[2].1),
    )
    .map_err(load_failed)?;
    tracing::info!(
        target: "ordin::memory",
        model = "reranker",
        elapsed_ms = started.elapsed().as_millis() as u64,
        "memory.model_loaded"
    );
    Ok(model)
}

/// The cross-encoder reads prose: a stored fact's content is its statement and subject.
fn plain_text(document: &str) -> String {
    match serde_json::from_str::<Value>(document) {
        Ok(Value::Object(content)) => {
            let text = |key: &str| content.get(key).and_then(Value::as_str);
            match (text("subject"), text("statement")) {
                (Some(subject), Some(statement)) => format!("{subject}. {statement}"),
                (None, Some(statement)) => statement.to_owned(),
                _ => document.to_owned(),
            }
        }
        _ => document.to_owned(),
    }
}

/// A cross-encoder answers a logit; the component's final score reads a probability in [0, 1].
fn probability(logit: f32) -> f64 {
    1.0 / (1.0 + f64::from(-logit).exp())
}

/// Every live `Models` of this process, so the desktop memory watch can release them (DSK-MW-9).
static LIVE: Mutex<Vec<Weak<Models>>> = Mutex::new(Vec::new());

/// Drops every loaded model of every memory service in this process, without waiting: a slot
/// whose lock is held by a running inference is left alone (an ONNX Runtime call cannot be
/// interrupted) and is dropped later by the idle check. Answers whether any model was dropped.
/// The next recall or remember loads the model again. Call it off the async runtime.
// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-9
pub fn release_models() -> bool {
    let live: Vec<Arc<Models>> = match LIVE.lock() {
        Ok(mut list) => {
            list.retain(|w| w.strong_count() > 0);
            list.iter().filter_map(Weak::upgrade).collect()
        }
        Err(_) => return false,
    };
    let mut released = false;
    for models in live {
        released |= models.release();
    }
    released
}

impl Models {
    /// Builds the models of one service and registers them for `release_models` (DSK-MW-9).
    pub(crate) fn shared(dir: PathBuf, manifest: ModelManifest) -> Arc<Models> {
        let models = Arc::new(Models::new(dir, manifest));
        if let Ok(mut list) = LIVE.lock() {
            list.retain(|w| w.strong_count() > 0);
            list.push(Arc::downgrade(&models));
        }
        models
    }

    /// Drops both loaded models now, skipping a slot a running call holds (`try_lock`, never waits).
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-9
    pub(crate) fn release(&self) -> bool {
        let mut released = false;
        if let Ok(mut slot) = self.embedding.try_lock() {
            if slot.model.take().is_some() {
                released = true;
                tracing::info!(target: "ordin::memory", model = "embedding", "memory.model_unloaded");
            }
        }
        if let Ok(mut slot) = self.reranker.try_lock() {
            if slot.model.take().is_some() {
                released = true;
                tracing::info!(target: "ordin::memory", model = "reranker", "memory.model_unloaded");
            }
        }
        released
    }

    pub(crate) fn new(dir: PathBuf, manifest: ModelManifest) -> Models {
        Models {
            dir,
            manifest,
            embedding: Arc::default(),
            reranker: Arc::default(),
        }
    }

    /// The folder and manifest of §1 step 3, for `recheck_models` (MEM-MD-3).
    pub(crate) fn source(&self) -> (&Path, &ModelManifest) {
        (&self.dir, &self.manifest)
    }

    pub(crate) fn embedder(self: &Arc<Self>) -> Arc<OnnxEmbedder> {
        Arc::new(OnnxEmbedder {
            models: self.clone(),
        })
    }

    pub(crate) fn reranker(self: &Arc<Self>) -> Arc<OnnxReranker> {
        Arc::new(OnnxReranker {
            models: self.clone(),
        })
    }

    /// Drops the embedder unused for `MODEL_IDLE_SECS` and the reranker unused for
    /// `RERANK_IDLE_SECS`, each on its own (`force`: both, at shutdown). MEM-MD-7 item 5.
    // spec: ordin-desktop/components/MemoryService#MEM-MD-7
    pub(crate) fn unload(&self, force: bool) {
        if let Ok(mut slot) = self.embedding.lock() {
            let idle = Duration::from_secs(MODEL_IDLE_SECS);
            if slot.model.is_some() && (force || slot.last_used.elapsed() >= idle) {
                slot.model = None;
                tracing::info!(target: "ordin::memory", model = "embedding", "memory.model_unloaded");
            }
        }
        if let Ok(mut slot) = self.reranker.lock() {
            let idle = Duration::from_secs(RERANK_IDLE_SECS);
            if slot.model.is_some() && (force || slot.last_used.elapsed() >= idle) {
                slot.model = None;
                tracing::info!(target: "ordin::memory", model = "reranker", "memory.model_unloaded");
            }
        }
    }

    /// Which models are loaded now: (embedder, reranker).
    #[cfg(test)]
    pub(crate) fn loaded(&self) -> (bool, bool) {
        let e = self
            .embedding
            .lock()
            .map(|s| s.model.is_some())
            .unwrap_or(false);
        let r = self
            .reranker
            .lock()
            .map(|s| s.model.is_some())
            .unwrap_or(false);
        (e, r)
    }

    /// Ages a model's last use, so a test can reach the idle limit without waiting.
    #[cfg(test)]
    pub(crate) fn age(&self, embedder_secs: u64, reranker_secs: u64) {
        if let Ok(mut slot) = self.embedding.lock() {
            if let Some(earlier) = slot
                .last_used
                .checked_sub(Duration::from_secs(embedder_secs))
            {
                slot.last_used = earlier;
            }
        }
        if let Ok(mut slot) = self.reranker.lock() {
            if let Some(earlier) = slot
                .last_used
                .checked_sub(Duration::from_secs(reranker_secs))
            {
                slot.last_used = earlier;
            }
        }
    }
}

pub(crate) struct OnnxEmbedder {
    models: Arc<Models>,
}

#[async_trait]
impl EmbeddingClient for OnnxEmbedder {
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, ProviderError> {
        let prefix = input_prefix();
        let inputs: Vec<String> = texts.iter().map(|t| format!("{prefix}{t}")).collect();
        let models = self.models.clone();
        tokio::task::spawn_blocking(move || {
            let mut slot = models
                .embedding
                .lock()
                .map_err(|_| ProviderError::Transport("the embedder failed earlier".to_owned()))?;
            slot.last_used = Instant::now();
            if slot.model.is_none() {
                slot.model = Some(load_embedding(&models.dir, &models.manifest)?);
            }
            let model = slot
                .model
                .as_mut()
                .ok_or_else(|| ProviderError::Transport("no embedder".to_owned()))?;
            model
                .embed(inputs, None)
                .map_err(|_| ProviderError::Malformed("the embedder failed".to_owned()))
        })
        .await
        .map_err(|_| ProviderError::Transport("the embedder stopped".to_owned()))?
    }
}

pub(crate) struct OnnxReranker {
    models: Arc<Models>,
}

#[async_trait]
impl RerankClient for OnnxReranker {
    async fn rerank(&self, query: &str, docs: &[String]) -> Result<Vec<f64>, ProviderError> {
        let query = query.to_owned();
        let documents: Vec<String> = docs.iter().map(|d| plain_text(d)).collect();
        let models = self.models.clone();
        tokio::task::spawn_blocking(move || {
            let mut slot = models
                .reranker
                .lock()
                .map_err(|_| ProviderError::Transport("the reranker failed earlier".to_owned()))?;
            slot.last_used = Instant::now();
            if slot.model.is_none() {
                slot.model = Some(load_reranker(&models.dir, &models.manifest)?);
            }
            let model = slot
                .model
                .as_mut()
                .ok_or_else(|| ProviderError::Transport("no reranker".to_owned()))?;
            let refs: Vec<&str> = documents.iter().map(String::as_str).collect();
            let ranked = model
                .rerank(query.as_str(), refs.as_slice(), false, None)
                .map_err(|_| ProviderError::Malformed("the reranker failed".to_owned()))?;
            let mut scores = vec![0.0f64; documents.len()];
            for hit in ranked {
                if let Some(slot) = scores.get_mut(hit.index) {
                    *slot = probability(hit.score);
                }
            }
            Ok(scores)
        })
        .await
        .map_err(|_| ProviderError::Transport("the reranker stopped".to_owned()))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Lines(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Lines {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("lines").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// The text ordin's own log format writes while `f` runs.
    fn logged(f: impl FnOnce()) -> String {
        let lines = Lines::default();
        let writer = lines.clone();
        let subscriber = ordin_types::log::subscriber(move || writer.clone(), tracing::Level::INFO);
        tracing::subscriber::with_default(subscriber, f);
        let text = String::from_utf8(lines.0.lock().expect("lines").clone()).expect("utf-8");
        text
    }

    #[test]
    fn a_model_load_failure_is_logged_without_the_loader_text() {
        let text = logged(|| {
            let _ = load_failed("cannot open /home/sam/models/tokenizer.json");
        });
        assert!(
            text.contains(r#""event":"memory.model_load_failed""#),
            "{text}"
        );
        assert!(!text.contains("/home/sam"), "the path leaked: {text}");
        assert!(!text.contains("<debug>"), "{text}");
    }

    #[tokio::test]
    async fn a_recall_embeds_as_a_query_and_everything_else_as_a_passage() {
        assert_eq!(input_prefix(), "passage: ");
        assert_eq!(as_recall_query(async { input_prefix() }).await, "query: ");
    }

    #[test]
    fn the_reranker_reads_the_statement_and_a_probability_comes_back() {
        assert_eq!(
            plain_text(r#"{"statement":"Rates are reviewed.","subject":"Rates"}"#),
            "Rates. Rates are reviewed."
        );
        assert_eq!(plain_text(r#"{"statement":"Plain."}"#), "Plain.");
        assert_eq!(plain_text("not json"), "not json");
        assert_eq!(plain_text(r#"{"other":1}"#), r#"{"other":1}"#);
        assert!((probability(0.0) - 0.5).abs() < 1e-9);
        assert!(probability(10.0) > 0.99);
        assert!(probability(-10.0) < 0.01);
    }

    fn bundle(dir: &Path) -> ModelManifest {
        let mut manifest = ModelManifest::default();
        for file in bundled_files() {
            let path = dir.join(&file);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
            std::fs::write(&path, format!("bytes of {file}")).expect("the file");
            manifest.files.push(crate::config::ModelFileDigest {
                sha256: crate::service::file_sha256(&path).expect("a digest"),
                path: file,
            });
        }
        manifest
    }

    #[test]
    fn a_load_reads_the_checked_bytes_and_refuses_a_swapped_file() {
        let dir = std::env::temp_dir().join(format!("ordin-models-{}", uuid::Uuid::now_v7()));
        let manifest = bundle(&dir);
        let bytes = read_checked(&dir, &manifest, EMBEDDING_MODEL).expect("the file checks");
        assert_eq!(bytes, format!("bytes of {EMBEDDING_MODEL}").into_bytes());
        assert!(read_tokenizer(&dir, &manifest, "reranker").is_ok());

        // Swapped after the check at start, while the model sat unloaded.
        std::fs::write(dir.join(EMBEDDING_MODEL), b"another model").expect("the swap");
        std::fs::write(dir.join("reranker/tokenizer.json"), b"{}").expect("the swap");
        assert!(read_checked(&dir, &manifest, EMBEDDING_MODEL).is_err());
        assert!(read_tokenizer(&dir, &manifest, "reranker").is_err());
        assert!(read_tokenizer(&dir, &manifest, "embedding").is_ok());
        // A file the manifest does not list is no file of the bundle.
        assert!(read_checked(&dir, &ModelManifest::default(), RERANK_MODEL).is_err());
        std::fs::remove_dir_all(&dir).expect("clean up");
    }

    /// DSK-MW-9: releasing never waits on a slot a running call holds, and a service's models are
    /// registered while they live and forgotten after.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-9
    #[test]
    fn releasing_never_waits_and_forgets_dropped_services() {
        let models = Models::shared(PathBuf::from("/nonexistent"), ModelManifest::default());
        let weak = Arc::downgrade(&models);
        let held = models.embedding.lock().expect("the slot");
        assert!(!models.release(), "nothing loaded, and the held slot is skipped");
        assert!(!release_models());
        drop(held);
        assert!(LIVE.lock().unwrap().iter().any(|w| w.ptr_eq(&weak)));
        drop(models);
        release_models();
        assert!(!LIVE.lock().unwrap().iter().any(|w| w.ptr_eq(&weak)));
    }

    /// Plan 41 FU-037: the providers are always named, so ONNX Runtime never picks one by itself.
    #[test]
    fn both_models_name_their_execution_provider() {
        let providers = execution_providers();
        let names: Vec<_> = providers.iter().map(|p| p.name()).collect();
        let expected: &[&str] = if cfg!(target_os = "macos") {
            &["CoreMLExecutionProvider", "CPUExecutionProvider"]
        } else {
            &["CPUExecutionProvider"]
        };
        assert_eq!(names, expected);
        assert!((1..=MODEL_THREADS).contains(&model_threads()));
    }

    /// The process's resident memory in MB, from `/proc/self/status` (Linux, where the model job runs).
    #[cfg(target_os = "linux")]
    fn resident_mb() -> u64 {
        let status = std::fs::read_to_string("/proc/self/status").expect("the status");
        let line = status
            .lines()
            .find(|l| l.starts_with("VmRSS:"))
            .expect("VmRSS");
        let kb: u64 = line
            .split_whitespace()
            .nth(1)
            .and_then(|n| n.parse().ok())
            .expect("a number");
        kb / 1024
    }

    /// The process's resident memory in MB on macOS, from `ps -o rss=` (kilobytes), so the model
    /// job's memory tests also run on the platform where CoreML grew the app (2026-12-17).
    #[cfg(target_os = "macos")]
    fn resident_mb() -> u64 {
        let out = std::process::Command::new("/bin/ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .expect("ps runs");
        let kb: u64 = String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse()
            .expect("a number");
        kb / 1024
    }

    /// Plan 41 FU-037: every input length is a new tensor shape. On macOS the CoreML provider ONNX
    /// Runtime picked by itself compiled and kept a model for each, and the app passed 30 GB within
    /// minutes. Over many lengths, memory must level off (the model job, on Linux).
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "model job: needs the model files"]
    async fn embedding_many_lengths_levels_off_instead_of_growing() {
        let dir = PathBuf::from(
            std::env::var("ORDIN_TEST_MODEL_DIR").expect("ORDIN_TEST_MODEL_DIR names the models"),
        );
        let mut manifest = ModelManifest::default();
        for file in bundled_files() {
            manifest.files.push(crate::config::ModelFileDigest {
                sha256: crate::service::file_sha256(&dir.join(&file)).expect("a model file"),
                path: file,
            });
        }
        let models = Arc::new(Models::new(dir, manifest));
        let embedder = models.embedder();
        let reranker = models.reranker();
        let text = |n: usize| {
            (0..n)
                .map(|i| format!("word{i}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        for n in 1..=20 {
            embedder.embed(&[text(n)]).await.expect("an embedding");
            reranker.rerank("q", &[text(n)]).await.expect("a score");
        }
        let warm = resident_mb();
        for n in 21..=250 {
            embedder.embed(&[text(n)]).await.expect("an embedding");
            reranker.rerank("q", &[text(n)]).await.expect("a score");
        }
        let after = resident_mb();
        eprintln!("resident: warm {warm} MB, after {after} MB");
        assert!(
            after < warm + 400,
            "memory grew from {warm} MB to {after} MB over 230 new input lengths"
        );
    }

    /// Plan 41 FU-039 (MEM-MD-7): what the loaded models hold, and that unload and reload cycles
    /// level off instead of adding a model's worth each time (the model job, on Linux). The ceiling
    /// is the measured footprint with the limits of MEM-MD-7 (1,045 MB, 2026-12-14) plus a margin;
    /// it is not §5's 400 MB budget, which this pair of models does not meet (FU-040).
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "model job: needs the model files"]
    async fn loaded_models_stay_under_the_ceiling_and_reloads_level_off() {
        let dir = PathBuf::from(
            std::env::var("ORDIN_TEST_MODEL_DIR").expect("ORDIN_TEST_MODEL_DIR names the models"),
        );
        let mut manifest = ModelManifest::default();
        for file in bundled_files() {
            manifest.files.push(crate::config::ModelFileDigest {
                sha256: crate::service::file_sha256(&dir.join(&file)).expect("a model file"),
                path: file,
            });
        }
        let models = Arc::new(Models::new(dir, manifest));
        let embedder = models.embedder();
        let reranker = models.reranker();
        let before = resident_mb();
        let text = |n: usize| {
            (0..n)
                .map(|i| format!("word{i}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let use_both = || async {
            for n in [1, 8, 32, 128, 400] {
                embedder.embed(&[text(n)]).await.expect("an embedding");
                reranker
                    .rerank("q", &[text(n), text(n / 2 + 1)])
                    .await
                    .expect("a score");
            }
        };
        use_both().await;
        let loaded = resident_mb();
        models.unload(true);
        let unloaded = resident_mb();
        let mut reloaded = 0;
        for _ in 0..3 {
            use_both().await;
            reloaded = resident_mb();
            models.unload(true);
        }
        eprintln!(
            "resident: before {before} MB, loaded {loaded} MB, unloaded {unloaded} MB, after three reloads {reloaded} MB"
        );
        assert!(
            loaded <= before + 1_150,
            "the loaded models added {} MB",
            loaded - before
        );
        assert!(
            reloaded <= loaded + 150,
            "three unload and reload cycles grew memory from {loaded} MB to {reloaded} MB"
        );
    }

    /// Plan 41 FU-039 (MEM-MD-7): a call while the idle check unloads either finishes on the loaded
    /// model or loads it again; it never fails (the model job).
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore = "model job: needs the model files"]
    async fn calls_during_unloads_all_succeed() {
        let dir = PathBuf::from(
            std::env::var("ORDIN_TEST_MODEL_DIR").expect("ORDIN_TEST_MODEL_DIR names the models"),
        );
        let mut manifest = ModelManifest::default();
        for file in bundled_files() {
            manifest.files.push(crate::config::ModelFileDigest {
                sha256: crate::service::file_sha256(&dir.join(&file)).expect("a model file"),
                path: file,
            });
        }
        let models = Arc::new(Models::new(dir, manifest));
        let unloader = {
            let models = models.clone();
            tokio::spawn(async move {
                for _ in 0..20 {
                    let models = models.clone();
                    tokio::task::spawn_blocking(move || models.unload(true))
                        .await
                        .expect("the unload");
                    tokio::time::sleep(Duration::from_millis(15)).await;
                }
            })
        };
        let mut calls = Vec::new();
        for i in 0..40 {
            let embedder = models.embedder();
            let reranker = models.reranker();
            calls.push(tokio::spawn(async move {
                embedder
                    .embed(&[format!("fact {i}")])
                    .await
                    .expect("an embedding");
                reranker
                    .rerank("q", &[format!("fact {i}")])
                    .await
                    .expect("a score");
            }));
        }
        for call in calls {
            call.await.expect("a call");
        }
        unloader.await.expect("the unloader");
    }

    /// FU-040 (MEM-MD-7 item 5): embed-only work never loads the reranker; a reranked recall loads
    /// it; each unloads on its own idle limit; the embedder alone is the steady footprint (the model job).
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "model job: needs the model files"]
    async fn the_reranker_loads_only_for_a_reranked_recall_and_unloads_on_its_own() {
        let dir = PathBuf::from(
            std::env::var("ORDIN_TEST_MODEL_DIR").expect("ORDIN_TEST_MODEL_DIR names the models"),
        );
        let mut manifest = ModelManifest::default();
        for file in bundled_files() {
            manifest.files.push(crate::config::ModelFileDigest {
                sha256: crate::service::file_sha256(&dir.join(&file)).expect("a model file"),
                path: file,
            });
        }
        let models = Arc::new(Models::new(dir, manifest));
        let embedder = models.embedder();
        let reranker = models.reranker();
        let before = resident_mb();
        for i in 0..20 {
            embedder
                .embed(&[format!("fact {i}")])
                .await
                .expect("an embedding");
        }
        assert_eq!(
            models.loaded(),
            (true, false),
            "embedding loaded the reranker"
        );
        let embedder_only = resident_mb();
        reranker
            .rerank("q", &["fact".to_owned()])
            .await
            .expect("a score");
        assert_eq!(models.loaded(), (true, true));
        let both = resident_mb();
        models.age(0, RERANK_IDLE_SECS);
        models.unload(false);
        assert_eq!(
            models.loaded(),
            (true, false),
            "the reranker did not unload on its own"
        );
        models.age(MODEL_IDLE_SECS, 0);
        models.unload(false);
        assert_eq!(models.loaded(), (false, false));
        eprintln!("resident: before {before} MB, embedder only {embedder_only} MB, both {both} MB");
        assert!(
            embedder_only <= before + 700,
            "the embedder alone added {} MB",
            embedder_only - before
        );
    }

    #[test]
    fn the_reranker_unloads_sooner_than_the_embedder() {
        const { assert!(RERANK_IDLE_SECS < MODEL_IDLE_SECS) };
    }

    #[tokio::test]
    async fn a_folder_without_model_files_fails_the_call_and_never_panics() {
        let models = Arc::new(Models::new(
            PathBuf::from("/nonexistent/ordin-models"),
            ModelManifest::default(),
        ));
        let embedder = models.embedder();
        let reranker = models.reranker();
        assert!(embedder.embed(&["x".to_owned()]).await.is_err());
        assert!(reranker.rerank("q", &["d".to_owned()]).await.is_err());
        models.unload(true);
    }
}
