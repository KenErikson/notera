# Notera development plan

**First rehearsal test** — A musician signs in, adds a PDF and a MusicXML part, finds both again next week, prints the part in two keys and listens to either version. The original files and both arrangements survive a restart.

This is a proposed sequence for one developer. Start with a private hosted application with individual accounts and one melodic part. Use the library after step 3. Target the first usable rehearsal release at step 5. Add listening in step 6. Keep PDF storage useful even if every experiment with structured music fails.

## 1. Prepare a small test collection

- Write a four-bar MusicXML melody with a key change, accidental, rest and tied note. Record the expected written notes and sounding pitches after transposing up a major second.
- Add a PDF, a B-flat instrument part, a multi-voice piano passage, a repeat, a large score and a malformed file. Use self-authored or cleared fixtures in Git. Keep personal scores outside the repository.
- Mark each case as editable, view-only or expected to fail. Initially require editing only for the melody. Use the other cases to expose silent data loss and performance problems.

**Done when** each example has an expected result that can be checked without trusting Notera's own output.

## 2. Test the two riskiest assumptions separately

Timebox each experiment to one or two focused sessions. Record versions, measurements, limitations and the decision in the repo. Both experiments can start after step 1.

### 2a. Can we safely change a note?

1. Load the melody in a small browser page with Verovio. Click a note, map it back to its source, change the pitch in Rust, render again and find the same note after a page resize and reload.
2. Start with targeted changes to a preserved MusicXML document. Compare an unchanged export and an edited export with the source in an independent reader. Check pitches, spelling, durations, ties, lyrics, voices and unknown elements where present. Measure first render and edit latency on the large fixture.
3. Decide how to store editable scores. Keep the document approach if it preserves unrelated content. Otherwise try a small typed model with source references and explicit limits on export. Assign persistent application IDs if renderer IDs change. Treat SVG and playback data as disposable.

**Decision** — Require reliable selection and faithful export for supported inputs. If either fails, continue the library and viewer while narrowing the editable subset. Never silently flatten unsupported music.

### 2b. Is the preferred web stack comfortable to maintain?

The [official Laravel Rust installation guide](https://laravel.com/rust/docs) describes a beta with possible breaking changes. Try a pinned version with sign-in, a protected server-rendered form, SQLite migration, file upload, retrieval and one integration test. Check licensing, packaging and template iteration. Measure incremental builds and focused native tests separately from WASM builds.

**Decision** — Keep Laravel Rust if this works with little custom infrastructure. If blocked, try the same exercise with Axum and templates. Keep the Rust music code independent of either framework. Defer UI libraries until a specific interaction needs one.

## 3. Deploy a private library with sign-in

Depends on 2b. This can proceed while 2a is unresolved.

- Deploy one application over HTTPS with persistent storage. Start with invitation-only accounts, sign-in, sign-out and account recovery. Test session expiry and CSRF protection before accepting uploads.
- Keep metadata in SQLite and immutable originals in a private data directory. Scope every query and file download to the signed-in owner, including future revisions and exports. Associate multiple source files with one piece. Store checksums and keep user filenames separate from storage paths.
- Add PDF and uncompressed MusicXML import, title and composer editing, search, one collection per rehearsal if desired, PDF viewing and original download. Report failed parsing separately from successful file storage.
- Define retention and deletion behavior. Limit file sizes, disable external XML resources, isolate untrusted previews, handle interrupted imports and test backup and restore of both metadata and files.

**Done when** automated tests confirm that a second account cannot list, read or modify the first account’s files even with known IDs. Verify that a musician can assemble a rehearsal collection, restart, find a part and recover byte-identical originals from a restored backup.

## 4. Save the first musical edit with branching history

Depends on 2a and 3. Start with a Rust music crate tested natively and compiled for WASM, plus a small browser adapter. Add a workspace test command and CI checks for both targets.

- Show the score and its editing limits. Validate exact fractional durations and preserve part, measure and note identity. Implement one pitch correction through a command.
- Save the import as a root revision. Each successful command stores a complete, versioned snapshot with its score, parent, operation and timestamp. Save the snapshot and active revision together. Failed edits leave the current revision intact.
- Let the user revisit any revision and choose among its children. Delay merging, deltas and deduplication until there is evidence they are needed.

**Done when** editing A produces B, returning to A and editing again produces C, and both B and C reopen independently after restart. Automate this test and verify that another account cannot access either branch or attach a revision to it.

## 5. Transpose and print a rehearsal part

- Transpose the supported melody by a chosen interval as one revision. Handle key changes, accidental spelling and tied notes. Distinguish changing the sounding key from rewriting for a transposing instrument. Defer instrument conversion until the B-flat fixture passes.
- Export MusicXML and provide a print layout for any supported revision. Check page breaks and clipping on paper or in a saved PDF.

**Done when** two keys printed from sibling revisions match the expected notes, reopen in another notation program and leave the source untouched. Ask a musician to play from the printout.

## 6. Add playback and evaluate repeat use

Playback can start after step 4. Finish printing first if working alone.

- Use the [Verovio MIDI and highlighting example](https://book.verovio.org/interactive-notation/playing-midi.html) to test local play, pause, seek and note highlighting. Derive highlighting from the audio clock. Test tempo changes, repeats and switching revisions during playback.
- Compare a simple browser playback prototype with RustySynth only if needed. Record startup time, memory and audible glitches. Verify redistribution terms for the chosen engine and samples before bundling them.
- Observe a musician doing the rehearsal test without guidance. Record time, mistakes, unsupported files and whether they return for another rehearsal.

**Release decision** — Fix lost work, misleading output and playback errors first. Choose the next feature from the biggest obstacle observed during actual use.

## 7. Choose the next investment

| Observed need | First experiment | Evidence to continue |
| --- | --- | --- |
| Most music is scanned | Benchmark optical music recognition on representative pages against manual entry. Include correction time, model licensing and device limits. | Corrected parts take less work and retain links to the original pages. |
| Players need new parts | Convert a concert-pitch melody for B-flat clarinet, then add range warnings and clef changes. | Written notes are playable and sound at the intended pitch. |
| Players need accompaniment | Generate two deterministic chord options and a root-note bass line. Store each result as a branch. | A musician keeps an option and can regenerate selected bars without changing locked bars. |
| Library use dominates | Improve setlist ordering, annotations or offline access based on rehearsal feedback. | A second rehearsal needs fewer workarounds. |

Review privacy and retention before inviting external testers. Review rights and sharing controls before enabling distribution. Design conflict handling when adding offline writes. Defer public sharing, billing, advanced orchestration and a full notation editor until the core workflow earns repeat use.
