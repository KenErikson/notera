# Notera development plan

**Put a tablet on the piano or music stand, open a piece and start playing.** The player should be able to keep both hands on the instrument through a page turn. Before practice, they can find music, bring in their own score, change key or instrument, and hear how the music goes.

Every change should advance this goal unless explicitly requested otherwise. When priorities compete, favor a quick start, readable notation and uninterrupted playing. See the [README](README.md) for what works today.

## First release — find music on desktop, play it on tablet

Run Notera privately on your own server first. Save originals, library metadata, recognition results, corrections and arrangements on the server so both devices see the same music. The browser can cache files for speed, but clearing its data must never lose saved work.

**Cross-device test** — Find or import a piece on desktop, save an arrangement and close the browser. Sign in on a tablet with an empty cache and play that arrangement without transferring files or repeating recognition. Verify it still opens after a server restart.

## 1. Make the tablet reader fast at the stand

- Give recent music a direct path back to the last score, arrangement and reading position. Keep file management and editing out of the way while playing.
- Make the notation legible at arm’s length in portrait and landscape. Use large touch targets and keep controls clear of the music. Preserve the musical position when the layout changes.
- Show the first readable page as soon as possible. Load upcoming pages ahead of turns and keep recognition and piano sample loading off the path to reading.

**Stand test** — On a real tablet, open a recent piece from a cold start, rotate the screen and play through several pages. Record taps, time to readable music, page-turn delay and peak memory for short and large scores. Track regressions on the same device.

## 2. Turn pages hands-free

- Test a Bluetooth page-turn pedal with the existing keyboard controls first. Support forward and back, including on unrecognized scans. Keep touch controls available for immediate recovery.
- During app playback, turn from the known musical position. For live playing, compare MIDI input from a digital piano with microphone-based score following on an acoustic piano. Leave the choice open until tested.
- Start with offline MIDI and MP3 alignment in section 4. Replay those performances one event or audio frame at a time, without looking ahead, to test whether the tracker can locate the player in time to turn the page. Then test live MIDI and microphone input at the piano.
- Let the player control how early the next page appears without hiding bars still being played. When tracking loses confidence, hold the page and let the player reposition it.

**Playing test** — Play a multi-page piece with pauses, tempo changes, repeats and a restart mid-piece. Count early, late, missed and false turns, and check how easily the player can recover.

## 3. Find music without running a public score library

Build on external discovery such as OpenScore. Search by title or composer, show the source, format and available rights information, and open a result directly. Let the player explicitly save a permitted copy to their private library. Keep public scores at their sources, with at most a few attributed Creative Commons examples hosted by Notera.

Let the player paste a direct file URL or a webpage URL. Look for standard links and embedded media, then let the player choose the score and any matching MIDI or MP3 reference before saving. Keep the original URL with the piece. **Source-specific parsing is out of scope.** If the page exposes no usable files, offer a direct link or manual upload.

**Discovery test** — Find an unfamiliar piece, preview it and start playing without manually moving files. Test a direct score link, a webpage with multiple scores and recordings, and a page with no usable links. Verify a source outage leaves previously saved music usable.

## 4. Import and recognize notation accurately

- Accept PDFs, images and MusicXML. Parse structured notation directly. Show PDF pages and photos immediately while optical music recognition (OMR) runs in the background. Preserve originals even if parsing fails.
- Make recognition quality a core development track. Link recognized notes to their source locations so players can compare, correct and retry uncertain passages without re-entering the score.
- Keep the backend score representation open. Compare preserved MusicXML with a typed model using real imports, corrections, transposition, playback and page tracking. Require reliable source mapping and explicit handling of unsupported notation. Never silently discard voices or symbols.

### Check recognized notes against a performance

Attach an optional MIDI or MP3 file from URL import or upload. Start with MIDI note events, then estimate pitches and note onsets from solo piano MP3s. Align the performance to measures and beats, allowing for tempo changes and repeats. Keep the mapping to the printed page for later score following.

Use mismatches to flag likely missing notes, wrong pitches and timing errors on the original page. Let the player review proposed corrections. If the recording follows a different arrangement or the alignment is uncertain, leave the notation intact.

**Comparison test** — Run the same pages through OMR alone, with MIDI and with MP3. Compare note errors, false suggestions and correction time. Include a mismatched recording to check that it flags no confident corrections.

**Recognition test** — Maintain independently checked examples of clean PDFs, skewed phone photos, accidentals, ties, chords and two-staff piano music with multiple voices. Measure pitch, onset, duration, voice and staff errors by input type, plus correction time per page. Compare against the previous version and manual entry. Use cleared fixtures and keep personal scores private.

## 5. Hear the score and follow along

Focus on a natural, expressive piano sound first. Test dynamics, sustain, overlapping notes and sample transitions by ear. Drive highlighting and page turns from the audio clock so the player can see the current notes across both staves. Support seeking by touch, tempo changes and passage loops.

**Listening test** — Start cold, seek into a chord, slow down, loop across a page break and follow a repeat. Check startup time, audible glitches and highlight drift against the sound throughout the piece.

## 6. Prepare a different key or instrument easily

Make these simple preparation steps before playing. Live switching on stage is outside the performance target.

- Let the player choose a target key and preview the result. Preserve key changes, accidental spelling, ties and rhythms.
- Offer a separate instrument choice that rewrites the part while preserving concert pitch. Show written and sounding keys clearly. Keep piano playback available regardless of the written instrument.
- Save and reopen arrangements without changing the original. Keep printing, export and version history available as supporting tools.

**Arrangement test** — Transpose a known melody up a major second, then prepare a B-flat clarinet part for the same sounding music. Check the written notes against independent fixtures and listen to both versions. Verify the original and arrangements survive a restart.

## Engineering priorities

Use Rust and Laravel Rust. Keep music logic independently testable in Rust and measure browser and server performance on representative scores. Track import and recognition time separately from reader responsiveness. Protect private files and revisions with owner-scoped access, test backup and restore, and preserve byte-identical originals.

Use the tests above to choose the next improvement based on what most often interrupts practice. Work on recognition and playback can proceed alongside reader improvements. A general notation editor and accompaniment generation are outside the core roadmap.

## Later — consider hosting Notera for others

Keep score storage separate from parsing, rendering and playback so a future hosted version could keep files and process notation entirely in each player’s browser. Avoid requiring a server upload or a server file ID in the music logic itself. Build only the private server-backed workflow for now.

Before opening the service to others, evaluate browser storage limits, recognition performance on tablets and how players could transfer music between devices. Review copyright and takedown responsibilities for the proposed service before launch. Browser-only processing is an option to evaluate, not a guarantee against claims.
