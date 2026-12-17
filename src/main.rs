use sha2::{Digest, Sha256};
use std::io::BufRead;
use std::{fs, io, path::Path, time::SystemTime};

fn main() -> std::process::ExitCode {
    app::configure()
        .with_views(|views, config| {
            // Migrations and other CLI commands don't deploy the web UI.
            if std::env::args_os().len() == 1 {
                match deployment_time(&config.app.base_path) {
                    Ok(seconds) => {
                        views.share("deployed_at", seconds);
                    }
                    Err(error) => eprintln!("Could not record deployment time: {error}"),
                }
            }
        })
        .run()
}

// Hash the served files in a stable order, independent of checkout and copy times.
fn fingerprint(path: &Path, hash: &mut Sha256) -> io::Result<()> {
    if path.is_dir() {
        let mut paths = fs::read_dir(path)?
            .map(|entry| entry.map(|e| e.path()))
            .collect::<io::Result<Vec<_>>>()?;
        paths.sort();
        for child in paths {
            hash.update(child.file_name().unwrap().as_encoded_bytes());
            fingerprint(&child, hash)?;
        }
    } else {
        let file = fs::File::open(path)?;
        hash.update(file.metadata()?.len().to_le_bytes());
        let mut reader = io::BufReader::new(file);
        loop {
            let bytes = reader.fill_buf()?;
            let len = bytes.len();
            if len == 0 {
                break;
            }
            hash.update(bytes);
            reader.consume(len);
        }
    }
    Ok(())
}

fn deployment_time(root: &Path) -> io::Result<u64> {
    let mut hash = Sha256::new();
    fingerprint(&std::env::current_exe()?, &mut hash)?;
    fingerprint(&root.join("resources/views"), &mut hash)?;
    fingerprint(&root.join("public"), &mut hash)?;
    let release = hex::encode(hash.finalize());
    let marker = root.join("storage/deployment");
    if let Ok(previous) = fs::read_to_string(&marker)
        && let Some((id, time)) = previous.split_once(' ')
        && id == release
        && let Ok(seconds) = time.parse()
    {
        return Ok(seconds);
    }
    let seconds = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    fs::write(&marker, format!("{release} {seconds}"))?;
    Ok(seconds)
}
