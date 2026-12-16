# Notera

A private sheet music library built with Laravel Rust, MiniJinja and SQLite. See the [development plan](PLAN.md) and [technical experiments](experiments/README.md).

The first version of step 3 supports operator-created accounts, sign-in and sign-out, editing title, composer and a single rehearsal collection label, and case-insensitive search across all three. Create a piece first, then attach any number of PDF or uncompressed MusicXML originals. Each file has a generated storage path and a SHA-256 checksum. Downloads retain the original filename.

## Run locally

Use Rust 1.100.1 or compatible, a C compiler and Bash. From a fresh checkout run

```bash
cargo build --locked --jobs 1
mkdir -p storage/app public
app=target/debug/notera
"$app" key:generate
"$app" migrate
read -rp 'Account email: ' email
read -rsp 'Password: ' password
NOTERA_EMAIL="$email" NOTERA_PASSWORD="$password" "$app" db:seed
unset password
"$app"
```

Open [the library](http://127.0.0.1:8000). On subsequent runs start the binary only. Keep the generated key and storage directory. Use a separate database from the experiments.

## Verify

```bash
cargo fmt --check
cargo test --locked --jobs 1
bash smoke.sh
```

The [integration test](tests/library.rs) exercises two accounts, forbidden access by known ID, metadata edits, search, validation and original file retrieval. The [smoke test](smoke.sh) uses a debug build, an isolated directory under target, port 18047, curl, OpenSSL, tar and Python 3. It tests session expiry, CSRF, a stopped-server backup and restore, and a byte-for-byte comparison.

## Deployment and limits

See [Docker Compose](DEPLOY.md) for private evaluation. There is no public registration. Account recovery and invitation delivery remain open. No external hosting is configured.

Uploads are capped at 10 MiB per file. The PDF header check and bounded UTF-8 XML root check are preliminary. External resources are never fetched. Documents with unsupported XML can still be downloaded. All files are served as attachments. Isolated previews, automatic cleanup after an interrupted write and user-facing deletion remain open. Search currently loads the signed-in user's library in memory.
