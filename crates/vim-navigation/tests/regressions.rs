//! Public-contract regressions for boundary motion and editable input lifecycle.

use vim_navigation::{
    CountSource, Cursor, EditOutcome, EditableBuffer, EditorInput, InsertEscapeSequence, Mode,
    Motion, MotionKind, MotionResolution, MotionState, Viewport, apply,
};

fn counted(kind: MotionKind, count: usize) -> Motion {
    Motion::new(kind).counted(count, CountSource::Explicit)
}

#[test]
fn counted_till_repeats_resolve_through_command_state() {
    for (kind, origin, expected) in [
        (MotionKind::TillForward, 0, 2),
        (MotionKind::TillBackward, 7, 4),
    ] {
        let mut state = MotionState::new();
        let mut viewport = Viewport::new(0, 0, 1, 80, 0);
        assert_eq!(
            state.finish(Motion::new(kind)),
            MotionResolution::AwaitingTarget
        );
        let Some(find) = state.accept_target('x') else {
            panic!("pending find")
        };
        let cursor = apply(&["axbx cxdx"], Cursor::new(0, origin), &mut viewport, find);
        assert!(state.push_count_digit('2'));
        let MotionResolution::Ready(repeat) =
            state.finish(Motion::new(MotionKind::RepeatCharacterSearch))
        else {
            panic!("repeat available")
        };
        assert_eq!(
            apply(&["axbx cxdx"], cursor, &mut viewport, repeat),
            Cursor::new(0, expected)
        );
    }
}

#[test]
fn window_motions_use_visible_text_and_clamp_counts_to_the_window() {
    let lines = vec!["line"; 50];
    for (len, top, kind, count, expected) in [
        (5, 0, MotionKind::WindowMiddle, 1, 2),
        (5, 0, MotionKind::WindowBottom, 3, 2),
        (50, 0, MotionKind::WindowTop, 30, 22),
        (50, 45, MotionKind::WindowMiddle, 1, 47),
        (50, 45, MotionKind::WindowBottom, 3, 47),
        (50, 45, MotionKind::WindowBottom, usize::MAX, 45),
        (0, usize::MAX, MotionKind::WindowMiddle, 1, 0),
    ] {
        let mut viewport = Viewport::new(top, 0, 23, 80, 0);
        assert_eq!(
            apply(
                &lines[..len],
                Cursor::new(top, 0),
                &mut viewport,
                counted(kind, count)
            ),
            Cursor::new(expected, 0)
        );
    }
}

#[test]
fn comments_match_from_both_marker_characters_and_round_trip() {
    let lines = ["/* c", "end */"];
    let mut viewport = Viewport::new(0, 0, 2, 80, 0);
    let motion = Motion::new(MotionKind::MatchingPair);
    for column in [0, 1] {
        let close = apply(&lines, Cursor::new(0, column), &mut viewport, motion);
        assert_eq!(close, Cursor::new(1, 5));
        assert_eq!(
            apply(&lines, close, &mut viewport, motion),
            Cursor::new(0, 0)
        );
    }
    for column in [4, 5] {
        assert_eq!(
            apply(&lines, Cursor::new(1, column), &mut viewport, motion),
            Cursor::new(0, 0)
        );
    }
    // A marker elsewhere on the line is not an implicit comment target.
    assert_eq!(
        apply(&lines, Cursor::new(1, 0), &mut viewport, motion),
        Cursor::new(1, 0)
    );
    let directives = ["#if A", "x", "#else", "y", "#endif"];
    assert_eq!(
        apply(&directives, Cursor::new(0, 4), &mut viewport, motion),
        Cursor::new(2, 0)
    );
}

#[test]
fn sentence_and_section_motions_reach_paragraphs_and_document_boundaries() {
    let lines = ["alpha", "", "", "beta gamma"];
    let mut viewport = Viewport::new(0, 0, 4, 80, 0);
    for line in [1, 2] {
        assert_eq!(
            apply(
                &lines,
                Cursor::new(line, 0),
                &mut viewport,
                Motion::new(MotionKind::SentenceForward)
            ),
            Cursor::new(3, 0)
        );
        assert_eq!(
            apply(
                &lines,
                Cursor::new(line, 0),
                &mut viewport,
                Motion::new(MotionKind::SentenceBackward)
            ),
            Cursor::new(0, 0)
        );
    }
    assert_eq!(
        apply(
            &lines,
            Cursor::new(3, 2),
            &mut viewport,
            Motion::new(MotionKind::SentenceBackward)
        ),
        Cursor::new(3, 0)
    );
    assert_eq!(
        apply(
            &lines,
            Cursor::new(3, 0),
            &mut viewport,
            Motion::new(MotionKind::SentenceForward)
        ),
        Cursor::new(3, 9)
    );
    for kind in [
        MotionKind::SectionStartForward,
        MotionKind::SectionEndForward,
    ] {
        assert_eq!(
            apply(&lines, Cursor::new(0, 0), &mut viewport, Motion::new(kind)),
            Cursor::new(3, 0)
        );
    }
    for kind in [
        MotionKind::SectionStartBackward,
        MotionKind::SectionEndBackward,
    ] {
        assert_eq!(
            apply(&lines, Cursor::new(3, 0), &mut viewport, Motion::new(kind)),
            Cursor::new(0, 0)
        );
    }
    assert_eq!(
        apply(
            &["  abc"],
            Cursor::new(0, 4),
            &mut viewport,
            Motion::new(MotionKind::SentenceBackward)
        ),
        Cursor::new(0, 0)
    );
}

#[test]
fn newline_byte_offsets_and_blank_only_lines_keep_normal_cursor_positions() {
    let lines = ["界x", "", "abc"];
    let mut viewport = Viewport::new(0, 0, 3, 80, 0);
    for (offset, expected) in [
        (2, Cursor::new(0, 0)),
        (5, Cursor::new(0, 3)),
        (6, Cursor::new(1, 0)),
        (7, Cursor::new(2, 0)),
    ] {
        assert_eq!(
            apply(
                &lines,
                Cursor::new(0, 0),
                &mut viewport,
                counted(MotionKind::ByteOffset, offset)
            ),
            expected
        );
    }
    assert_eq!(
        apply(
            &["   "],
            Cursor::new(0, 0),
            &mut viewport,
            Motion::new(MotionKind::FirstNonBlank)
        ),
        Cursor::new(0, 2)
    );
}

#[test]
fn large_count_scans_and_long_screen_lines_preserve_results() {
    let text = "One. Two. Three.";
    let lines = vec![text; 10_000];
    let mut viewport = Viewport::new(0, 0, 23, 80, 0);
    assert_eq!(
        apply(
            &lines,
            Cursor::new(0, 0),
            &mut viewport,
            counted(MotionKind::SentenceForward, 100)
        ),
        Cursor::new(33, 5)
    );
    assert_eq!(
        apply(
            &lines,
            Cursor::new(0, 0),
            &mut viewport,
            counted(MotionKind::SentenceForward, usize::MAX)
        ),
        Cursor::new(9_999, text.len() - 1)
    );
    let line = format!("\t界abc  {}", "x".repeat(40_000));
    let mut viewport = Viewport::new(0, 0, 1, 11, 0);
    assert_eq!(
        apply(
            &[&line],
            Cursor::new(0, 0),
            &mut viewport,
            Motion::new(MotionKind::ScreenLastNonBlank)
        ),
        Cursor::new(0, 6)
    );
}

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

#[test]
fn structural_scans_include_the_first_character_after_an_empty_origin_line() {
    let mut viewport = Viewport::new(0, 0, 3, 80, 0);
    for (lines, kind, target, expected) in [
        (
            ["{", "", "}"],
            MotionKind::UnmatchedOpenBackward,
            '{',
            Cursor::new(0, 0),
        ),
        (
            ["{", "", "}"],
            MotionKind::UnmatchedCloseForward,
            '}',
            Cursor::new(2, 0),
        ),
        (
            ["{", "", "{"],
            MotionKind::MethodForward,
            'm',
            Cursor::new(2, 0),
        ),
        (
            ["{", "", "{"],
            MotionKind::MethodBackward,
            'm',
            Cursor::new(0, 0),
        ),
    ] {
        assert_eq!(
            apply(
                &lines,
                Cursor::new(1, 0),
                &mut viewport,
                Motion::new(kind).targeting(target)
            ),
            expected
        );
    }
    assert_eq!(
        apply(
            &["/* c */ tail"],
            Cursor::new(0, 9),
            &mut viewport,
            Motion::new(MotionKind::MatchingPairBackward)
        ),
        Cursor::new(0, 0)
    );
}
