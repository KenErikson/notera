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

## 2b — Framework trial in progress

Laravel CLI 0.5.5 generated a disposable React/Inertia starter with PostgreSQL, Redis and SQS features enabled. The [0.4.0 manifest](https://docs.rs/crate/laravel-rust/0.4.0/source/Cargo.toml) lists MIT, Rust 1.99 minimum and separate MiniJinja and SQLite features. The [packaged view guide](https://docs.rs/crate/laravel-rust/0.4.0/source/docs/views.md) specifies debug reload and deployment of resources/views beside the binary. Verify those behaviors in the trial.

The starter build was stopped to avoid exhausting the memory-backed temporary filesystem. Use disk-backed Cargo storage and one build job for the next test. Try this narrower dependency before deciding on the framework.

```toml
laravel-rust = { version = "=0.4.0", default-features = false, features = ["minijinja", "database-sqlite"] }
```

Still to test together: migration, sign-in, protected HTML form, upload and byte-identical download, denial for another account, template reload and incremental backend timing.
