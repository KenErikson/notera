# Step 2 experiments

## 2a — Preserve source bytes for the next prototype

The [browser test](notation/check.mjs) passed on both rehearsal and large. Verovio 6.4.1 retained injected MusicXML note IDs on SVG note groups. Clicking the first C4 called Rust compiled to WASM, moved the notehead up to D4 and kept it selected after a width change and reload. The unchanged export matched the input exactly. The edited one differed by one byte. Converting both pairs with LilyPond 2.24.4 musicxml2ly confirmed only the first pitch changed musically.

| Input | First render | Render after edit | Resize |
| --- | ---: | ---: | ---: |
| 4 bars | 67 ms | 12 ms | 11 ms |
| 512 bars | 211 ms | 116 ms | 109 ms |

One headless Chromium 158 run, Playwright 1.66.0 and Node 22.23.3. Measures document import through first-page SVG layout, excluding module startup, file fetch, Rust edit and paint. Avoid full re-import on every drag event. Rust 1.100.1 took 176 ms to compile the native test and 86 ms for WASM. These are tiny standalone builds.

**Limits** — Only the bundled fixtures are accepted. The one-edit demo replays a selected index from session storage on reload. IDs depend on note order. The Rust byte matcher assumes exact formatting. It is not a general XML parser. Before accepting uploads, use an XML parser with source spans, persist identity across structural edits and test existing IDs, lyrics, extensions, voices and ties. Keep the rendering copy separate from the downloadable file.

### Reproduce

From the repository root with Rust and Node installed, run the following. Leave the loopback server running during the test.

```sh
rustup target add wasm32-unknown-unknown
cd experiments/notation
npm ci
npx playwright install chromium
mkdir -p target
rustc --edition 2021 --test pitch.rs -o target/test && target/test
rustc --edition 2021 --target wasm32-unknown-unknown --crate-type cdylib pitch.rs
cd ../..
python3 -m http.server 8080 --bind 127.0.0.1
```

In another terminal run `cd experiments/notation && node check.mjs`. Set CHROMIUM to an existing executable to skip the browser download. Inspect exports in target or open [the demo](http://127.0.0.1:8080/experiments/notation/) and click the first note.

## 2b — Keep Laravel Rust for the first library

The [web trial](web/) passed with Laravel Rust 0.4.0, MiniJinja 2.24.0 and SQLite. Use the pinned framework with default features disabled. The two enabled features are `minijinja` and `database-sqlite`. The [framework manifest](https://docs.rs/crate/laravel-rust/0.4.0/source/Cargo.toml) lists MIT and Rust 1.99 minimum. Recheck upgrades against the integration test while the framework is in beta.

The generated CLI starter includes React, Inertia and additional service dependencies. This smaller app uses Laravel's own routing, sessions, authentication, validation, migrations, storage and HTML views. No frontend build or separate database service was needed. Keep music code independent so its tests avoid the web dependency build.

### What passed

- [Integration test](web/tests/library.rs) with SQLite in memory and a fake local disk. Checked guest redirects, wrong password, valid sign-in, session cookies, invalid extension and size, multipart upload, exact download bytes, another user's empty list and 404 for a known score ID, and logout.
- [Loopback test](web/smoke.sh) with a real process, file-backed SQLite, database sessions and private local uploads. Ran migrations and provisioned an account. Verified live debug template reload, rejection of a missing CSRF token, login and upload. Restarted the binary and downloaded the original rehearsal fixture with the existing session. The files compared byte for byte.
- Rust 1.100.1, one job, dev debug symbols disabled, disk-backed build directory. One measured handler change took **2.26 s** to rebuild the binary. The focused integration command then took **2.11 s** including test compilation and **0.26 s** for the test itself. A no-change build took 0.31 s. Cold dependency compilation took several minutes.

### Reproduce

From `experiments/web` with Rust, Bash, curl, OpenSSL and port 18047 available, run the following. The smoke test creates an isolated directory under target and stops its server on exit.

```sh
export CARGO_BUILD_JOBS=1
cargo build --locked
cargo test --locked
bash smoke.sh
```

For manual use on a fresh checkout, run these commands from the same directory. Sign in at [localhost](http://127.0.0.1:8000) as `musician@example.com` with the password you entered. On subsequent runs only start the binary.

```bash
mkdir -p storage/app public
app=target/debug/notera-web-trial
"$app" key:generate
"$app" migrate
read -rsp 'Trial password: ' password
NOTERA_TRIAL_PASSWORD="$password" "$app" db:seed
unset password
"$app"
```

The [views](web/resources/views/) must accompany the binary. Keep the application key, SQLite file and private storage across restarts. The trial is local only. It accepts a .musicxml extension and up to 1 MiB, stores opaque bytes and uses a generic download name. It does not parse or render untrusted XML. Before hosting, address the account, recovery, storage and deployment checks in [step 3](../PLAN.md).
