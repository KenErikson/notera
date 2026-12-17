//! Non-structural edits for a single concert-pitch melody. Original note order
//! is the identity shared with the renderer across all versions of a score.
use roxmltree::{Document, Node, ParsingOptions};
use std::ops::Range;

type Result<T> = std::result::Result<T, &'static str>;
const UNSUPPORTED: &str = "Editing needs one concert-pitch melody in complete 4/4 measures.";
const SPELLING: &str = "This change needs an unsupported key or double accidental.";
const STEPS: &[u8] = b"CDEFGAB";
const NATURAL: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

#[derive(Clone, Copy)]
pub enum Change {
    Transpose(i32),
    Pitch { index: usize, semitones: i32 },
}

fn child<'a>(node: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    node.children().find(|n| n.has_tag_name(name))
}

fn text<'a>(node: Node<'a, 'a>, name: &str) -> Result<&'a str> {
    child(node, name)
        .and_then(|n| n.text())
        .map(str::trim)
        .ok_or(UNSUPPORTED)
}

fn number(node: Node, name: &str) -> Result<i32> {
    text(node, name)?.parse().map_err(|_| UNSUPPORTED)
}

#[derive(Clone, Copy, PartialEq)]
struct Pitch {
    letter: i32,
    alter: i32,
}

impl Pitch {
    fn read(node: Node) -> Result<Self> {
        let step = text(node, "step")?;
        let index = STEPS
            .iter()
            .position(|&s| step.as_bytes() == [s])
            .ok_or(UNSUPPORTED)?;
        let octave = number(node, "octave")?;
        let alter = if child(node, "alter").is_some() {
            number(node, "alter")?
        } else {
            0
        };
        if !(0..=9).contains(&octave) || !(-1..=1).contains(&alter) {
            return Err(UNSUPPORTED);
        }
        Ok(Self {
            letter: octave * 7 + index as i32,
            alter,
        })
    }

    fn natural(letter: i32) -> i32 {
        12 * letter.div_euclid(7) + NATURAL[letter.rem_euclid(7) as usize]
    }

    fn shift(self, steps: i32, semitones: i32) -> Result<Self> {
        let letter = self.letter + steps;
        let target = Self::natural(self.letter) + self.alter + semitones;
        let alter = target - Self::natural(letter);
        if !(0..70).contains(&letter)
            || !(0..=127).contains(&(target + 12))
            || !(-1..=1).contains(&alter)
        {
            return Err(SPELLING);
        }
        Ok(Self { letter, alter })
    }

    fn correct(self, semitones: i32, key: i32) -> Result<Self> {
        [-1, 0, 1]
            .into_iter()
            .filter_map(|steps| self.shift(steps, semitones).ok())
            .min_by_key(|p| (p.alter.abs(), (p.alter < 0) != (key < 0)))
            .ok_or(SPELLING)
    }

    fn signature(self, fifths: i32) -> i32 {
        let order = if fifths >= 0 { b"FCGDAEB" } else { b"BEADGCF" };
        let step = STEPS[(self.letter % 7) as usize];
        if order[..fifths.unsigned_abs() as usize].contains(&step) {
            fifths.signum()
        } else {
            0
        }
    }
}

struct Patch {
    range: Range<usize>,
    value: String,
}

fn replace_text(patches: &mut Vec<Patch>, node: Node, value: String) -> Result<()> {
    let source = node
        .first_child()
        .filter(|n| n.is_text() && n.next_sibling().is_none())
        .ok_or(UNSUPPORTED)?;
    patches.push(Patch {
        range: source.range(),
        value,
    });
    Ok(())
}

fn write_pitch(patches: &mut Vec<Patch>, pitch: Node, new: Pitch) -> Result<()> {
    let step = child(pitch, "step").ok_or(UNSUPPORTED)?;
    replace_text(
        patches,
        step,
        (STEPS[(new.letter % 7) as usize] as char).to_string(),
    )?;
    if let Some(alter) = child(pitch, "alter") {
        replace_text(patches, alter, new.alter.to_string())?;
    } else if new.alter != 0 {
        let at = step.range().end;
        patches.push(Patch {
            range: at..at,
            value: format!("<alter>{}</alter>", new.alter),
        });
    }
    replace_text(
        patches,
        child(pitch, "octave").ok_or(UNSUPPORTED)?,
        (new.letter / 7).to_string(),
    )
}

fn accidental(patches: &mut Vec<Patch>, note: Node, new: Pitch, required: bool) -> Result<()> {
    let value = match new.alter {
        -1 => "flat",
        1 => "sharp",
        _ => "natural",
    };
    if let Some(symbol) = child(note, "accidental") {
        replace_text(patches, symbol, value.to_owned())?;
    } else if required {
        let at = note
            .children()
            .rfind(|n| n.has_tag_name("type") || n.has_tag_name("dot"))
            .ok_or(UNSUPPORTED)?
            .range()
            .end;
        patches.push(Patch {
            range: at..at,
            value: format!("<accidental>{value}</accidental>"),
        });
    }
    Ok(())
}

// Compare in integer divisions, including dotted values, so the printed rhythm
// agrees with the playback duration without any floating-point rounding.
fn duration(note: Node, divisions: i32) -> Result<i64> {
    let ticks = i64::from(number(note, "duration")?);
    let denominator = match text(note, "type")? {
        "whole" => 1,
        "half" => 2,
        "quarter" => 4,
        "eighth" => 8,
        "16th" => 16,
        "32nd" => 32,
        "64th" => 64,
        "128th" => 128,
        _ => return Err(UNSUPPORTED),
    };
    let dots = note.children().filter(|n| n.has_tag_name("dot")).count();
    if dots > 3 || ticks <= 0 {
        return Err(UNSUPPORTED);
    }
    let factor = 1_i64 << dots;
    if ticks * denominator * factor != 4 * i64::from(divisions) * (2 * factor - 1) {
        return Err(UNSUPPORTED);
    }
    Ok(ticks)
}

fn interval(semitones: i32) -> Result<(i32, i32)> {
    // A fifth adds seven semitones and four letter steps. Choose the spelling
    // with fewer altered key degrees, preferring a fourth for a tritone.
    if !(-12..=12).contains(&semitones) {
        return Err(SPELLING);
    }
    let steps = [0, 1, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6, 7][semitones.unsigned_abs() as usize]
        * semitones.signum();
    let fifths = 7 * semitones - 12 * steps;
    Ok((steps, fifths))
}

// Allow conventional external MusicXML declarations. Internal subsets and
// entity declarations stay disabled, and the parser has no external resolver.
fn parse(xml: &str) -> Result<Document<'_>> {
    if xml.contains("<!ENTITY")
        || xml.split("<!DOCTYPE").skip(1).any(|declaration| {
            declaration
                .split_once('>')
                .is_none_or(|(declaration, _)| declaration.contains('['))
        })
    {
        return Err(UNSUPPORTED);
    }
    Document::parse_with_options(
        xml,
        ParsingOptions {
            allow_dtd: true,
            nodes_limit: 100_000,
            ..Default::default()
        },
    )
    .map_err(|_| UNSUPPORTED)
}

pub fn recognized(xml: &str) -> bool {
    parse(xml).is_ok_and(|doc| {
        matches!(
            doc.root_element().tag_name().name(),
            "score-partwise" | "score-timewise"
        )
    })
}

pub fn recognized_with_notes(xml: &str) -> bool {
    parse(xml).is_ok_and(|doc| {
        matches!(
            doc.root_element().tag_name().name(),
            "score-partwise" | "score-timewise"
        ) && doc.descendants().any(|node| {
            node.has_tag_name("note")
                && node
                    .ancestors()
                    .any(|ancestor| ancestor.has_tag_name("measure"))
        })
    })
}

pub fn editable(xml: &str) -> bool {
    transform(xml, None).is_ok()
}

pub fn edit(xml: &str, change: Change) -> Result<String> {
    transform(xml, Some(change))
}

fn transform(xml: &str, change: Option<Change>) -> Result<String> {
    let doc = parse(xml)?;
    let root = doc.root_element();
    if !root.has_tag_name("score-partwise")
        || root.tag_name().namespace().is_some()
        || root.children().filter(|n| n.has_tag_name("part")).count() != 1
        || root.descendants().any(|n| {
            matches!(
                n.tag_name().name(),
                "backup"
                    | "forward"
                    | "chord"
                    | "grace"
                    | "cue"
                    | "unpitched"
                    | "transpose"
                    | "harmony"
                    | "time-modification"
                    | "repeat"
                    | "octave-shift"
                    | "scordatura"
                    | "key-step"
                    | "cancel"
                    | "double"
                    | "accidental-mark"
            )
        })
    {
        return Err(UNSUPPORTED);
    }
    let transpose = match change {
        Some(Change::Transpose(value)) => value,
        Some(Change::Pitch {
            semitones: -1 | 1, ..
        })
        | None => 0,
        _ => return Err(UNSUPPORTED),
    };
    let (steps, key_shift) = interval(transpose)?;
    let mut patches = Vec::new();
    let mut divisions = 0;
    let mut key = None;
    let mut common_time = false;
    let mut index = 0;
    let mut changed = false;
    let mut pitched = false;
    let mut tied = None;
    let part = child(root, "part").ok_or(UNSUPPORTED)?;
    for measure in part.children().filter(|n| n.has_tag_name("measure")) {
        let mut elapsed = 0_i64;
        let mut accidentals = [None; 70];
        for item in measure.children().filter(Node::is_element) {
            if item.has_tag_name("attributes") {
                if elapsed != 0 {
                    return Err(UNSUPPORTED);
                }
                if child(item, "divisions").is_some() {
                    divisions = number(item, "divisions")?;
                }
                if let Some(time) = child(item, "time") {
                    common_time = number(time, "beats")? == 4 && number(time, "beat-type")? == 4;
                }
                if let Some(signature) = child(item, "key") {
                    let fifths = number(signature, "fifths")?;
                    if !(-7..=7).contains(&fifths) {
                        return Err(UNSUPPORTED);
                    }
                    let target = fifths + key_shift;
                    if !(-7..=7).contains(&target) {
                        return Err(SPELLING);
                    }
                    key = Some(target);
                    if key_shift != 0 {
                        replace_text(
                            &mut patches,
                            child(signature, "fifths").ok_or(UNSUPPORTED)?,
                            target.to_string(),
                        )?;
                    }
                }
                continue;
            }
            if !item.has_tag_name("note") {
                continue;
            }
            if divisions <= 0
                || !common_time
                || child(item, "voice").is_some() && text(item, "voice")? != "1"
            {
                return Err(UNSUPPORTED);
            }
            elapsed += duration(item, divisions)?;
            let current = index;
            index += 1;
            if child(item, "rest").is_some() {
                if tied.is_some() {
                    return Err(UNSUPPORTED);
                }
                continue;
            }
            let key = key.ok_or(UNSUPPORTED)?;
            let pitch = child(item, "pitch").ok_or(UNSUPPORTED)?;
            let original = Pitch::read(pitch)?;
            pitched = true;
            let has_tie = |kind| {
                item.children()
                    .any(|n| n.has_tag_name("tie") && n.attribute("type") == Some(kind))
            };
            let stop = has_tie("stop");
            let start = has_tie("start");
            if tied.is_some() != stop || stop && tied != Some(original) {
                return Err(UNSUPPORTED);
            }
            tied = start.then_some(original);
            let mut target = original.shift(steps, transpose)?;
            if let Some(Change::Pitch {
                index: selection,
                semitones,
            }) = change
                && current == selection
            {
                if stop || start || item.descendants().any(|n| n.has_tag_name("tied")) {
                    return Err("Choose an untied note for a pitch correction.");
                }
                target = original.correct(semitones, key)?;
            }
            if target != original {
                changed = true;
                write_pitch(&mut patches, pitch, target)?;
            }
            let prior =
                accidentals[target.letter as usize].unwrap_or_else(|| target.signature(key));
            accidental(&mut patches, item, target, !stop && prior != target.alter)?;
            if !stop {
                accidentals[target.letter as usize] = Some(target.alter);
            }
        }
        if elapsed != i64::from(divisions) * 4 || divisions <= 0 {
            return Err(UNSUPPORTED);
        }
    }
    if tied.is_some() || !pitched {
        return Err(UNSUPPORTED);
    }
    if change.is_none() {
        return Ok(String::new());
    }
    if !changed {
        return Err("Select a pitched note or a different key.");
    }
    patches.sort_by_key(|p| p.range.start);
    let mut output = String::with_capacity(xml.len());
    let mut cursor = 0;
    for patch in patches {
        if patch.range.start < cursor {
            return Err(UNSUPPORTED);
        }
        output.push_str(&xml[cursor..patch.range.start]);
        output.push_str(&patch.value);
        cursor = patch.range.end;
    }
    output.push_str(&xml[cursor..]);
    Ok(output)
}
