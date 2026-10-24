//! Public-contract regressions for editable input lifecycle.

use vim_navigation::{
    Cursor, EditOutcome, EditableBuffer, EditorInput, InsertEscapeSequence, Mode, Motion,
    MotionKind, Viewport,
};

#[test]
fn resize_preserves_insert_recognition_and_normal_desired_column() {
    let mut buffer = EditableBuffer::new("abcdef\nx\nabcdefgh", Viewport::new(0, 0, 3, 80, 0));
    buffer.handle(EditorInput::Motion(Motion::new(MotionKind::LineEnd)));
    buffer.handle(EditorInput::Motion(Motion::new(MotionKind::Down)));
    let desired = buffer.viewport().desired_column();
    buffer.resize(1, 2, 0);
    assert_eq!(buffer.mode(), Mode::Normal);
    assert_eq!(buffer.cursor(), Cursor::new(1, 0));
    assert_eq!(buffer.viewport().desired_column(), desired);
    buffer.handle(EditorInput::Motion(Motion::new(MotionKind::Down)));
    assert_eq!(buffer.cursor(), Cursor::new(2, 7));
    buffer.handle(EditorInput::AppendLineEnd);
    buffer.handle(EditorInput::Character('j'));
    let text = buffer.text();
    let cursor = buffer.cursor();
    buffer.resize(0, 0, 3);
    assert_eq!(
        (
            buffer.viewport().height(),
            buffer.viewport().width(),
            buffer.viewport().gutter()
        ),
        (1, 1, 3)
    );
    assert_eq!(buffer.cursor(), cursor);
    assert_eq!(buffer.text(), text);
    assert_eq!(buffer.mode(), Mode::Insert);
    assert!(buffer.has_pending_input());
    assert_eq!(
        buffer.handle(EditorInput::Character('j')),
        EditOutcome::ModeChanged
    );
    assert_eq!(buffer.text(), "abcdef\nx\nabcdefgh");
    buffer.resize(10, 80, 0);
    assert_eq!(buffer.mode(), Mode::Normal);
}

#[test]
fn overlapping_escapes_keep_only_the_unmatched_literal_prefix() {
    for (sequence, input, limit, expected) in [
        ("aab", "aaab", usize::MAX, "a"),
        ("ababac", "ababababac", usize::MAX, "abab"),
        ("界界x", "界界界x", usize::MAX, "界"),
        ("aab", "aaab", 2, "a"),
        ("界界x", "界界界x", 3, "界"),
        ("界a界ab", "界a界a界ab", 2, "a"),
    ] {
        let sequence = InsertEscapeSequence::new(sequence)
            .unwrap_or_else(|error| panic!("valid sequence: {error}"));
        let mut buffer = EditableBuffer::with_byte_limit("", Viewport::new(0, 0, 2, 80, 0), limit)
            .with_insert_escape_sequence(sequence);
        buffer.handle(EditorInput::Insert);
        for c in input.chars() {
            buffer.handle(EditorInput::Character(c));
        }
        assert_eq!(buffer.mode(), Mode::Normal, "{input}");
        assert_eq!(buffer.text(), expected, "{input}");
        assert_eq!(buffer.byte_len(), expected.len());
        assert!(!buffer.has_pending_input());
    }
}
