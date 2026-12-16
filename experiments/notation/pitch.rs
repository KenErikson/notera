// Fixed study only. The caller supplies the original, unformatted fixture bytes.
fn edit(xml: &mut [u8], index: usize) -> bool {
    let Some((start, _)) = xml.windows(6).enumerate()
        .filter(|(_, s)| *s == b"<note>").nth(index) else { return false };
    let prefix = b"<note><pitch><step>C</step><octave>4</octave></pitch>";
    if !xml[start..].starts_with(prefix) { return false }
    xml[start + b"<note><pitch><step>".len()] = b'D';
    true
}

#[cfg(target_arch="wasm32")]
mod wasm {
    // One fixed buffer shared with the single-threaded test page.
    static mut INPUT: [u8; 524288] = [0; 524288];

    #[no_mangle]
    pub fn input() -> *mut u8 { (&raw mut INPUT).cast() }

    #[no_mangle]
    pub fn change(len: usize, index: usize) -> bool {
        if len > 524288 { return false }
        super::edit(unsafe { std::slice::from_raw_parts_mut(input(), len) }, index)
    }
}

#[test]
fn only_selected_c_changes() {
    let mut xml = include_bytes!("../../fixtures/rehearsal.musicxml").to_vec();
    let original = xml.clone();
    assert!(!edit(&mut xml, 6));
    assert!(!edit(&mut xml, 99));
    assert_eq!(xml, original);
    assert!(edit(&mut xml, 0));
    assert_eq!(String::from_utf8(xml).unwrap(),
        String::from_utf8(original).unwrap().replacen("<step>C", "<step>D", 1));
}
