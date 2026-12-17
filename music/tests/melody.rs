use notera_music::{Change, edit};
use roxmltree::Document;

const STUDY: &str = include_str!("../../fixtures/rehearsal.musicxml");

fn values(xml: &str, tag: &str) -> Vec<String> {
    let doc = Document::parse(xml).unwrap();
    doc.descendants()
        .filter(|n| n.has_tag_name(tag))
        .map(|n| n.text().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn major_second_matches_reference_and_preserves_notation() {
    let output = edit(STUDY, Change::Transpose(2)).unwrap();
    assert_eq!(values(&output, "fifths"), ["2", "3"]);
    assert_eq!(
        values(&output, "step"),
        [
            "D", "E", "F", "G", "A", "A", "B", "C", "B", "A", "G", "F", "A"
        ]
    );
    assert_eq!(
        values(&output, "octave"),
        [
            "4", "4", "4", "4", "4", "4", "4", "5", "4", "4", "4", "4", "4"
        ]
    );
    assert_eq!(values(&output, "alter"), ["1", "1", "1", "1", "1"]);
    assert_eq!(values(&output, "accidental"), ["sharp"]);
    assert_eq!(values(&output, "duration"), values(STUDY, "duration"));
    assert_eq!(values(&output, "voice"), values(STUDY, "voice"));
    assert_eq!(values(&output, "rest").len(), 1);
    for kind in ["start", "stop"] {
        assert!(output.contains(&format!("<tie type=\"{kind}\"/>")));
        assert!(output.contains(&format!("<tied type=\"{kind}\"/>")));
    }
}

#[test]
fn correction_preserves_other_content() {
    let input = STUDY.replacen(
        "</note>",
        "<lyric><text>Moon</text></lyric><!-- custom --></note>",
        1,
    );
    let output = edit(
        &input,
        Change::Pitch {
            index: 0,
            semitones: 1,
        },
    )
    .unwrap();
    let expected = input
        .replacen("</step>", "</step><alter>1</alter>", 1)
        .replacen("</type>", "</type><accidental>sharp</accidental>", 1);
    assert_eq!(output, expected);
    for index in [4, 5, 6, 999] {
        assert!(
            edit(
                &input,
                Change::Pitch {
                    index,
                    semitones: 1
                }
            )
            .is_err()
        );
    }
}

#[test]
fn unsupported_documents_stay_read_only() {
    for input in [
        include_str!("../../fixtures/clarinet-bb.musicxml"),
        include_str!("../../fixtures/piano.musicxml"),
        include_str!("../../fixtures/repeat.musicxml"),
        include_str!("../../fixtures/truncated.musicxml"),
        &STUDY.replacen("<duration>2", "<duration>1", 1),
    ] {
        assert!(edit(input, Change::Transpose(2)).is_err());
    }
    assert!(edit(STUDY, Change::Transpose(i32::MIN)).is_err());
}

#[test]
fn accepts_external_declaration_without_resolving_entities() {
    let xml=STUDY.replacen("<score-partwise",r#"<!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 4.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd"><score-partwise"#,1);
    assert!(notera_music::recognized(&xml));
    assert!(notera_music::editable(&xml));
    assert!(!notera_music::recognized(
        "<!DOCTYPE score-partwise [<!ENTITY x 'test'>]><score-partwise>&x;</score-partwise>"
    ));
    assert!(!notera_music::editable(&STUDY.replacen(
        "<type>quarter",
        "<type>eighth",
        1
    )));
}
