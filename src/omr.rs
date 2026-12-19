use crate::{Score, create, storage};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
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

// homr already ships PDFium in its virtual environment. Keep the original
// export if the optional vector-PDF pass cannot run or produces invalid XML.
fn process_xml(
    dir: &Path,
    xml: &str,
    baseline: Option<&str>,
    mode: &str,
) -> Option<(String, bool)> {
    let path = std::env::var_os("PATH")?;
    let homr =
        std::env::split_paths(&path).find_map(|folder| folder.join("homr").canonicalize().ok());
    let python = homr
        .map(|bin| bin.with_file_name("python"))
        .filter(|bin| bin.is_file())
        .unwrap_or_else(|| "python3".into());
    let refined = dir.join("refined");
    fs::create_dir(&refined).ok()?;
    fs::write(dir.join("raw.musicxml"), xml).ok()?;
    if let Some(first) = baseline {
        fs::write(refined.join("baseline"), first).ok()?;
    }
    let status = Command::new("timeout")
        .current_dir(dir)
        .args(["-k", "2s", "15s"])
        .arg(python)
        .args(["-I", "-c", include_str!("refine_omr.py")])
        .args(["input.pdf", "raw.musicxml", "refined/score.musicxml", mode])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    Some((output(&refined)?, refined.join("retry").exists()))
}

fn attempt(
    engine: &Path,
    audiveris: bool,
    pdf: &[u8],
    baseline: Option<&str>,
) -> Option<(String, bool)> {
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
        ]);
        if baseline.is_some() {
            command.args([
                "-constant",
                "org.audiveris.omr.image.ImageLoading.pdfResolution=240",
            ]);
        }
        command.args(["-output", ".", "--"]);
    } else {
        command.arg("--no-title");
    }
    if !command.arg("input.pdf").status().ok()?.success() {
        return None;
    }
    let xml = output(dir.path())?;
    if audiveris {
        if let Some(result) = process_xml(dir.path(), &xml, baseline, "--check") {
            return Some(result);
        }
        // Never substitute an unchecked retry for a usable first scan.
        baseline.is_none().then_some((xml, false))
    } else {
        Some((xml, false))
    }
}

fn finish_scan(pdf: &[u8], primary: &str, other: Option<&str>) -> Option<String> {
    let dir = tempfile::tempdir().ok()?;
    fs::write(dir.path().join("input.pdf"), pdf).ok()?;
    let mode = if other.is_some() {
        "--combine"
    } else {
        "--layout"
    };
    process_xml(dir.path(), primary, other, mode).map(|(xml, _)| xml)
}

fn recognize(pdf: &[u8], engines: [&Path; 2]) -> Option<(&'static str, String)> {
    // Keep the engines sequential within the same memory-limited job.
    let first = attempt(engines[0], true, pdf, None);
    let homr = attempt(engines[1], false, pdf, None);
    let Some((mut audiveris, retry)) = first else {
        let (xml, _) = homr?;
        return Some(("homr", finish_scan(pdf, &xml, None).unwrap_or(xml)));
    };
    if retry && let Some((better, _)) = attempt(engines[0], true, pdf, Some(&audiveris)) {
        audiveris = better;
    }
    if let Some((other, _)) = homr {
        if let Some(xml) = finish_scan(pdf, &audiveris, Some(&other)) {
            return Some(("Audiveris + homr", xml));
        }
        eprintln!("Could not compare OMR exports, keeping Audiveris");
    }
    Some(("Audiveris", audiveris))
}

static RUNNING: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

pub fn running(source: &str) -> bool {
    RUNNING.lock().unwrap().contains_key(source)
}

pub fn start(user_id: u64, score_id: u64, source: String, filename: String) -> String {
    let run = {
        let mut jobs = RUNNING.lock().unwrap();
        if let Some(run) = jobs.get(&source) {
            return run.clone();
        }
        let run = uuid::Uuid::new_v4().simple().to_string();
        jobs.insert(source.clone(), run.clone());
        run
    };
    let path = format!("{source}.{run}.musicxml");
    laravel::task::spawn(async move {
        if let Err(error) = attach(user_id, score_id, &source, &filename, path).await {
            eprintln!("Could not attach MusicXML for {source}: {error}");
        }
        RUNNING.lock().unwrap().remove(&source);
    });
    run
}

async fn attach(
    user_id: u64,
    score_id: u64,
    source: &str,
    filename: &str,
    path: String,
) -> laravel::Result<()> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed Audiveris and homr with local models"]
    fn real_engines_process_rehearsal() {
        let (engine, xml) = recognize(
            include_bytes!("../fixtures/rehearsal.pdf"),
            [Path::new("audiveris"), Path::new("homr")],
        )
        .expect("usable score");
        assert_eq!(engine, "Audiveris + homr");
        assert_eq!(xml.matches("<measure ").count(), 8);
        assert_eq!(xml.matches("<pitch>").count(), 26);
    }
}
