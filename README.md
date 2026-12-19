# Notera

A private sheet music library built with Laravel Rust, MiniJinja and SQLite. See the [development plan](PLAN.md) and [technical experiments](experiments/README.md).

Upload a PDF or uncompressed MusicXML file to create a score. Drop multiple PDFs or MusicXML files (up to 10 MiB each) onto the library upload target to create separate scores, or onto the attachment form in **Files & details** to add them to one score. The title defaults to the filename without its extension. You can rename the score or attach additional files later. Each file has a generated storage path and a SHA-256 checksum. Downloads retain the original filename.

Add comma-separated tags when uploading or editing a score. Choose a tag to filter the library. Recent lists the six scores most recently uploaded, edited, previewed or downloaded. Delete file removes a single attachment. Delete score removes the score and all its attachments.

## Find and play a part

- Open **Public scores** to search the locally indexed [OpenScore Lieder catalog](https://github.com/OpenScore/Lieder/tree/38c5db510224d9facdc4b08d741fc788cfb58ea8). Opening a result fetches the selected compressed score from GitHub in the browser. **Save to library** stores the extracted MusicXML with an OpenScore tag. The [four-bar study](/fixtures/rehearsal.musicxml) is also available at `/demo` without any external request.
- **Open score** uses the last file opened for that piece. **Files & details** lets you choose another. Scroll vertically through consecutive pages, or turn a page with the arrow keys, Page Up, Page Down or a horizontal swipe. Manual turns keep playback running. Automatic following resumes when the music crosses the next page boundary. Page turns are saved to your account for each score version. Open it from Recent on another device to resume at the same PDF page or the page containing the first note of your MusicXML passage.
- Bookmark `/scores/1` to reopen score 1 at its last file, arrangement and page. Downloads leave that choice intact. If the file is unavailable, the reader favors the newest readable MusicXML, then a PDF. With no readable files it shows score settings.
- Use `/scores/1/pdf` or `/scores/1/musicxml` to choose a format. These open the current file if it matches, otherwise the newest of that format. For an exact selection use `/scores/1/files/2` or `/scores/1/arrangements/3`. Both update what opens next. Manage attachments at `/scores/1/edit` and download an original at `/scores/1/files/2/download`.
- **Stand view** opens automatically on touch tablets. It keeps page turns, zoom and available playback in a single row. Tap **Controls** to return to the library, practice tools and version history.
- For MusicXML, press **Play** or Space, click a note to seek, and adjust playback speed. In **Practice**, set A, seek forward and set B to repeat a passage. The metronome follows playback on quarter-note beats. Changing either BPM control or tapping a tempo adjusts both and preserves relative tempo changes. PDFs use the opening tempo from recognized MusicXML when available. The default is 120 BPM. PDFs support the metronome and visual reading. Use **Open PDF** for the browser's print controls.
- **Versions** supports single-voice, concert-pitch melodies in complete 4/4 measures with conventional keys and simple rhythms. Choose a semitone interval or select an untied note and raise or lower it. Reopen any version to branch from it. Version zero is the immutable upload. Each new snapshot and its active selection are saved together. Use **Export MusicXML** or **Print** for the current arrangement. Deleting a file also deletes its revisions.
- Scores with multiple voices, repeats, transposing instruments or unsupported rhythms are read-only. Playback uses Verovio MIDI and four dynamic layers of [Salamander Grand Piano V3](https://archive.org/details/SalamanderGrandPianoV3) by Alexander Holm ([CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)). The build bundles about 20 MB of stereo recordings locally. On first play, the reader loads only the samples needed for the score. Unavailable samples fall back to synthesized tones. Engraving and playback can differ from the source application. At widths of 640 CSS pixels and above, the reader follows MusicXML line breaks while fitting the number of lines per page to the screen. Narrow screens, missing breaks or lines over 12 measures use automatic layout. Print uses A4.

## Run locally

Use Rust 1.100.1 or compatible, a C compiler, Node.js 24, npm and Bash. From a fresh checkout run

```bash
npm ci --ignore-scripts --omit=optional
npm run build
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

Open [the library](http://127.0.0.1:8000). On subsequent runs start the binary only. After an upgrade, rebuild assets and the binary and run `migrate` before restarting. Keep `resources/views` and `public` beside the app working directory. Keep the generated key and storage directory. Use a separate database from the experiments.

For a trusted local preview only, `APP_ENV=local NOTERA_DEV_LOGIN_EMAIL=your-account@example.com target/debug/notera` signs in the named user on loopback requests to localhost. Leave this variable unset for hosted environments and reverse proxies.

## Verify

```bash
cargo fmt --all --check
cargo test --workspace --locked --jobs 1
rustup target add wasm32-unknown-unknown
cargo build --locked -p notera-music --target wasm32-unknown-unknown
bash smoke.sh
npx playwright install chromium
NOTERA_BROWSER_TEST=1 bash smoke.sh
```

The [integration test](tests/library.rs) exercises two accounts, forbidden access by known ID, metadata edits, search, validation and original file retrieval. The [smoke test](smoke.sh) uses a debug build, an isolated directory under target, port 18047, curl, OpenSSL, tar and Python 3. It tests session expiry, CSRF, a stopped-server backup and restore, two revision branches and original bytes. The browser option runs the reader against this disposable library. Set `CHROMIUM` to an existing executable to override Playwright’s default.

## Running Notera on agent-box

[Notera - Main](http://192.168.10.110:8000) runs the latest successfully deployed local `main` commit. The systemd user service `notera-main.service` runs under `ken`, starts at boot and restarts automatically. Main stores its database and uploads in `~/.local/share/notera/storage`.

**Access.** Main automatically signs in clients from `192.168.0.0/16` and `10.0.0.0/8`. Anyone on those networks who can reach the app can read, edit and delete scores using the configured account. Keep this HTTP service on trusted networks and avoid reverse proxies.

**Deployment.** Every five seconds, `notera-check.timer` checks local `refs/heads/main` in `~/git/notera`. A new commit triggers `notera-deploy.service` to build an isolated release, run migrations, switch the `current` symlink and restart Main. If the login health check fails, the previous release is restored. Database migrations remain in place. Push every commit to GitHub with `git push origin main`. Deployment is independent of GitHub and can start before the push.

**Operations.** Service files live in `~/.config/systemd/user/`. The host keeps deployment scripts and the private `main.env` file in `~/.local/share/notera/`. Keep account details and keys out of Git.

```bash
systemctl --user status notera-main notera-check.timer
journalctl --user -u notera-deploy -n 30
readlink ~/.local/share/notera/current
git -C ~/git/notera rev-parse main
```

## Deployment and limits

See [Docker Compose](DEPLOY.md) for private evaluation. There is no public registration. Account recovery and invitation delivery remain open. No external hosting is configured.

Uploads are capped at 10 MiB per file. The PDF header check and bounded UTF-8 XML root check are preliminary. The MusicXML parser does not resolve external entities. The browser loads OpenScore files only on request. Documents with unsupported XML can still be downloaded. The View PDF link opens files with a recognized PDF header in the browser’s PDF viewer in a new tab. Browser settings may trigger a download instead. Filename links always download the original. Previews require the owner’s session and use the application origin. Separate-origin isolation and automatic cleanup after an interrupted write remain open. Search currently loads the signed-in user's library in memory.

For direct access on a trusted network, set `NOTERA_LOGIN_EMAIL` to an existing account and `NOTERA_LOGIN_NETWORKS` to a comma-separated list of CIDRs. The request host and port must match `APP_URL`. Every matching client can read, edit and delete that account’s scores without a password. Signing out returns to automatic login. Leave these variables unset behind proxies or on shared networks.

## PDF music recognition

Open **Files & details** and choose **Rerun recognition** beside a saved PDF. The reader shows progress and links to the new MusicXML file when ready. Earlier files and arrangements stay available. Tapping again during recognition reopens the same job.

The x86-64 Docker image includes [Audiveris](https://github.com/Audiveris/audiveris) 5.11.0 and [homr](https://github.com/liebharc/homr) 1.0.0 with CPU models. Rebuild the image when upgrading. The build downloads engine packages and models from GitHub and PyPI. Recognition runs locally.

On agent-box the launchers live in `~/.local/bin`. Both systemd user services include that directory through their `omr.conf` drop-ins. Audiveris uses its bundled Java runtime with a 320 MiB heap limit. homr runs with a segmentation batch size of one and skips title detection. The sample PDF exceeded the original 806 MiB host's available memory and swap with homr and succeeded on the upgraded 6 GiB host.

Every PDF recognition job runs Audiveris and homr sequentially, including reruns. Each engine must export a single uncompressed MusicXML file up to 10 MiB containing notes. If one fails, Notera saves the other result. When both succeed, **Audiveris + homr** identifies the comparison result. It retains Audiveris layout and notation and uses matching homr bars to repair incomplete rhythms or recover unambiguous missing rests. Plain pitch corrections and missing notes also require agreement with printed PDF symbols. Conflicting keys, mismatched measure counts, complex voices and uncertain passages keep the Audiveris notation. If comparison fails, the Audiveris export remains usable.

Single PDF uploads open immediately in the reader. A lower-right progress bar tracks background recognition, with one active job per process and a 90-second timeout per engine attempt plus five seconds for shutdown. The original remains available even if both attempts fail. Check the engine-labelled attachment against the PDF before relying on playback. Run `NOTERA_TEST_OMR=1 bash smoke.sh` after building to exercise fallback and restore with stand-in engines.

For single-staff digital PDFs the reader can recover the layout even when the music font is unknown. Recognition measures the five staff lines and full-height barlines, groups double strokes and checks that the printed bars account for the visible MusicXML measures. A complete match supplies measure widths and line and page breaks. Where the music symbols are also readable, each measure can be checked against its own printed notes and rests. Scanned images and incomplete maps keep the engine’s layout. Reopen existing files to use their encoded lines, or rerun recognition for a fresh PDF comparison.

For solo Audiveris exports, Notera uses PDFium from homr's Python environment to check printed quarter-note tempo, single-digit multi-bar rests and monophonic 4/4 rhythms. Rhythm recovery requires matching treble staves, supported embedded music glyphs and a complete bar with pitches confirmed by Audiveris. Scans lack this vector information. The pass also drops unmatched slurs and slurs spanning more than eight measures across a full measure of rest. It runs for up to 15 seconds and falls back to the original export on failure. Existing library attachments stay unchanged.

Run the recognition tests with `python -m unittest discover -s tests -p test_refine_omr.py` in homr's virtual environment.

For simple solo exports, unresolved bar durations, broken ties or a one-bar multi-rest trigger one more Audiveris pass at 240 DPI. This can add up to 90 seconds of recognition plus shutdown and PDF checks. When all treble systems align with embedded PDF glyphs, Notera compares each scan with the printed sequence of staff positions, basic note and rest values, and multi-rest counts. A disagreement can trigger a retry even when the bars add up. The retry must improve PDF agreement or reduce structural errors without worsening either check. It must preserve measure coverage, repeats, endings and known multi-rest counts. Fewer pitches are accepted only if the PDF supports the reduction. Without usable glyphs, selection relies on MusicXML checks. The comparison does not verify dots, ties or accidentals. An unsuccessful retry leaves the first result intact. If every matched treble staff explicitly prints one B-flat and no separate accidentals are detected, the PDF check can also correct a spurious second flat at a system break.

When the PDF shows two aligned repeat dots immediately after a system header, the solo check can restore a missing forward repeat. When rebuilding a bar inserts a rest between tied notes, it clears the interrupted tie in playback and notation.
