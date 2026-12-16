# Rehearsal fixtures

Original studies written for Notera. All use 4/4. The classifications describe the first release. Keep originals retrievable even when structured import fails.

## Editable — rehearsal.musicxml

The flute sounds as written. Both pitch columns give written and sounding pitches in scientific pitch notation. Durations are in quarter-note beats, in the same order as the events.

| Bar | Original | Up a major second | Beats |
| --- | --- | --- | --- |
| 1 | C4 D4 E4 F♯4 G4 | D4 E4 F♯4 G♯4 A4 | 1 ½ ½ 1 1 |
| 2 | G4 rest A4 | A4 rest B4 | 1 1 2 |
| 3 | B4 A4 G4 F♯4 | C♯5 B4 A4 G♯4 | 1 1 1 1 |
| 4 | E4 G4 | F♯4 A4 | 2 2 |

- The key changes from C major to G major at bar 3. After transposition it changes from D major to A major. The sharp on beat 3 of bar 1 is explicit. The last note of bar 3 uses the key signature.
- Tie the last pitch of bar 1 into bar 2. Expect one two-beat sound across the barline, then silence for one beat. There are 12 attacks in 16 beats.
- Compare both versions against [the reference PDF](rehearsal.pdf). Its independent [LilyPond source](rehearsal.ly) uses automatic transposition. Rebuild here with `lilypond rehearsal.ly` (tested with 2.24.4).

## View-only

| File | Expected result |
| --- | --- |
| rehearsal.pdf | One page with the original above the transposed example. Open and download without recognition. |
| clarinet-bb.musicxml | Four written quarters C4 D4 E4 F4 sound B♭3 C4 D4 E♭4. |
| piano.musicxml | One treble staff. Upper quarters G4 A4 B4 A4 overlap lower halves C4 E4. Both voices begin together and finish after four beats. |
| repeat.musicxml | Three printed bars. Play bars 1, 2, 1, 2, 3 for 20 beats. Hear C4 E4 G4 twice, then a whole C4. |
| large.musicxml | One part with 512 bars and 2,048 quarter notes. Odd bars ascend C4 D4 E4 F4 and even bars descend G4 F4 E4 D4. Check the last bar after timing first render and resize. |

## Expected failure

`truncated.musicxml` ends inside a part declaration. Reject it as incomplete XML without creating an editable revision. A subsequent valid import must still work.
