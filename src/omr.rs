use crate::{Score, create, storage};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    sync::{LazyLock, Mutex},
};

const LIMIT: u64 = 10 * 1024 * 1024;
static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

fn output(dir: &Path) -> Option<String> {
    let mut files = fs::read_dir(dir).ok()?.flatten().filter(|entry| {
        entry.file_type().is_ok_and(|t| t.is_file())
            && matches!(
                entry.path().extension().and_then(|s| s.to_str()),
                Some("xml" | "musicxml")
            )
    });
    let path = files.next()?.path();
    // Never silently import only one movement of a split export.
    if files.next().is_some() {
        return None;
    }
    let mut xml = String::new();
    fs::File::open(path)
        .ok()?
        .take(LIMIT + 1)
        .read_to_string(&mut xml)
        .ok()?;
    (xml.len() as u64 <= LIMIT && notera_music::recognized_with_notes(&xml)).then_some(xml)
}

fn attempt(engine: &Path, audiveris: bool, pdf: &[u8]) -> Option<String> {
    let dir = tempfile::tempdir().ok()?;
    fs::write(dir.path().join("input.pdf"), pdf).ok()?;
    let mut command = Command::new("timeout");
    command
        .args(["-k", "5s", "90s"])
        .arg(engine)
        .current_dir(dir.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if audiveris {
        command.args([
            "-batch",
            "-export",
            "-constant",
            "org.audiveris.omr.sheet.BookManager.useCompression=false",
            "-output",
            ".",
            "--",
        ]);
    } else {
        command.arg("--no-title");
    }
    if !command.arg("input.pdf").status().ok()?.success() {
        return None;
    }
    output(dir.path())
}

fn recognize(pdf: &[u8], engines: [&Path; 2]) -> Option<(&'static str, String)> {
    ["Audiveris", "homr"]
        .into_iter()
        .zip(engines)
        .find_map(|(name, engine)| attempt(engine, name == "Audiveris", pdf).map(|xml| (name, xml)))
}

static RUNNING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

pub fn running(source: &str) -> bool {
    RUNNING.lock().unwrap().contains(source)
}

pub fn start(user_id: u64, score_id: u64, source: String, filename: String) {
    RUNNING.lock().unwrap().insert(source.clone());
    laravel::task::spawn(async move {
        if let Err(error) = attach(user_id, score_id, &source, &filename).await {
            eprintln!("Could not attach MusicXML for {source}: {error}");
        }
        RUNNING.lock().unwrap().remove(&source);
    });
}

async fn attach(user_id: u64, score_id: u64, source: &str, filename: &str) -> laravel::Result<()> {
    let permit = SLOTS.acquire().await.unwrap();
    let pdf = storage::disk("local")?.get(source).await?;
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        recognize(&pdf, [Path::new("audiveris"), Path::new("homr")])
    })
    .await;
    let Ok(Some((engine, xml))) = result else {
        eprintln!("No usable OMR export for {source}. Check audiveris, homr and timeout on PATH.");
        return Ok(());
    };
    let path = format!("{source}.musicxml");
    let stem = filename.rsplit_once('.').unwrap().0;
    let name = format!(
        "{} ({engine}).musicxml",
        stem.chars().take(220).collect::<String>()
    );
    let checksum = hex::encode(Sha256::digest(xml.as_bytes()));
    let disk = storage::disk("local")?;
    disk.put(&path, xml.into_bytes()).await?;
    let saved = laravel::db::transaction(async |_| {
        let original = crate::revisions::owned_score(user_id, score_id).await?;
        if original.path != source {
            return Err(laravel::abort(404));
        }
        let piece_id = original.piece_id;
        create!(Score {
            user_id: user_id,
            piece_id: piece_id,
            active_revision: 0_u64,
            filename: name,
            checksum: checksum,
            status: "MusicXML",
            path: path.clone()
        })
        .await?;
        Ok(())
    })
    .await;
    if saved.is_err() {
        disk.delete(&path).await?;
    }
    saved
}
