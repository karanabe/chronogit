//! Shared cursor and viewport transitions for document panes and their overlays.

use super::navigation::{VerticalMove, vertical_delta};
use crate::app::{
    AppState, LoadState, SearchDirection, SearchScope, SearchState, VimMotion, VimMotionKind,
    semantic_navigation, source_view, vim,
};
use crate::domain::{DiffLine, FileDocument, SourcePosition};
use crate::layout::{DIFF_GUTTER_COLUMNS, SOURCE_GUTTER_COLUMNS};

#[derive(Clone, Copy)]
pub(super) enum Document {
    Code,
    Diff,
    File,
    FullFile,
    Message,
    MessageBody,
}

#[derive(Clone, Copy)]
pub(super) enum Motion {
    Vim(VimMotion),
    ConfirmSearch,
    Repeat(SearchDirection, usize),
    Word(SearchDirection, SearchScope, usize),
}

impl Motion {
    pub(super) fn from_vim(motion: VimMotion, direction: SearchDirection) -> Self {
        use SearchDirection::{Backward, Forward};
        use SearchScope::{Substring, WholeWord};
        use VimMotionKind::*;
        let count = motion.count();
        match motion.kind() {
            SearchNext => Self::Repeat(direction, count),
            SearchPrevious => Self::Repeat(direction.reversed(), count),
            SearchWordForward => Self::Word(Forward, WholeWord, count),
            SearchWordBackward => Self::Word(Backward, WholeWord, count),
            SearchPartialWordForward => Self::Word(Forward, Substring, count),
            SearchPartialWordBackward => Self::Word(Backward, Substring, count),
            _ => Self::Vim(motion),
        }
    }

    fn apply(
        self,
        lines: &[&str],
        anchor: SourcePosition,
        viewport: &mut vim::Viewport,
        search: &mut SearchState,
    ) -> Option<SourcePosition> {
        let position = match self {
            Self::Vim(motion) => return Some(vim::apply(lines, anchor, viewport, motion)),
            Self::ConfirmSearch => search.confirm_position(lines.iter().copied(), anchor),
            Self::Repeat(direction, count) => {
                search.repeat_position(lines.iter().copied(), anchor, direction, count)
            }
            Self::Word(direction, scope, count) => {
                search.word_at_cursor(lines, anchor, scope, direction, count)
            }
        }?;
        vim::reveal(lines, position, viewport);
        viewport.desired_column = lines
            .get(usize::try_from(position.line()).unwrap_or(usize::MAX))
            .map(|line| crate::lsp::display_column(line, position.byte_column()));
        Some(position)
    }
}

impl Document {
    pub(super) fn position(self, state: &AppState) -> SourcePosition {
        let position =
            |row, column| SourcePosition::new(u32::try_from(row).unwrap_or(u32::MAX), column);
        match self {
            Self::Code => state.code_view.cursor,
            Self::Diff => position(state.diff.vertical, state.diff.byte_column),
            Self::File => position(state.file_view.vertical, state.file_view.byte_column),
            Self::FullFile => state.full_file.cursor,
            Self::Message | Self::MessageBody => {
                position(state.message.scroll, state.message.byte_column)
            }
        }
    }

    fn row_count(self, state: &AppState) -> Option<usize> {
        match self {
            Self::Code => state.code_view.content.ready().map(vim::file_row_count),
            Self::File => state.file_view.content.ready().map(vim::file_row_count),
            Self::FullFile => state.full_file.content.ready().map(vim::file_row_count),
            Self::Diff => state.diff.content.ready().map(|document| {
                if document.message().is_some() {
                    1
                } else {
                    document
                        .lines()
                        .len()
                        .saturating_add(usize::from(document.is_truncated()))
                }
            }),
            Self::Message => state
                .message
                .content
                .ready()
                .map(|message| message.as_str().lines().count()),
            Self::MessageBody => state
                .message
                .content
                .ready()
                .map(|message| message.body().lines().count()),
        }
    }

    pub(super) fn last_line(self, state: &AppState) -> usize {
        self.row_count(state).unwrap_or(0).saturating_sub(1)
    }

    pub(super) fn sync_viewport(self, state: &mut AppState, height: usize) {
        let Some(len) = self.row_count(state) else {
            return;
        };
        let row = usize::try_from(self.position(state).line()).unwrap_or(usize::MAX);
        let top = match self {
            Self::Code => &mut state.code_view.viewport_vertical,
            Self::File => &mut state.file_view.viewport_vertical,
            Self::Diff => &mut state.diff.viewport_vertical,
            Self::Message | Self::MessageBody => &mut state.message.viewport_vertical,
            Self::FullFile => return source_view::reveal_viewport(state, height),
        };
        *top = vim::scroll_top(row, *top, height, len, state.scrolloff);
    }

    pub(super) fn move_vertical(self, state: &mut AppState, movement: VerticalMove) {
        let last = self.last_line(state);
        let row = match movement {
            VerticalMove::Top => 0,
            VerticalMove::Bottom => last,
            VerticalMove::By(delta) => {
                let current = match self {
                    Self::Message | Self::MessageBody => state.message.scroll.min(last),
                    Self::Diff if state.diff.content.loading_request().is_some() => {
                        state.diff.vertical = state.diff.vertical.saturating_add_signed(delta);
                        return;
                    }
                    Self::Diff => state.diff.vertical,
                    Self::File => state.file_view.vertical,
                    Self::Code | Self::FullFile => {
                        usize::try_from(self.position(state).line()).unwrap_or(usize::MAX)
                    }
                };
                current.saturating_add_signed(delta).min(last)
            }
        };
        match self {
            Self::Code => {
                state.code_view.cursor = vim::file_position(
                    &state.code_view.content,
                    row,
                    state.code_view.cursor.byte_column(),
                );
                state.code_view.viewport_vertical = state.code_view.viewport_vertical.min(row);
            }
            Self::FullFile => {
                state.full_file.cursor = vim::file_position(
                    &state.full_file.content,
                    row,
                    state.full_file.cursor.byte_column(),
                );
            }
            Self::Diff => state.diff.vertical = row,
            Self::File => state.file_view.vertical = row,
            Self::Message | Self::MessageBody => state.message.scroll = row,
        }
    }

    // Code may already have a jump destination while its text is pending.
    // Ignore text-dependent motions there until the file arrives.
    fn move_while_loading(self, state: &mut AppState, motion: VimMotion, height: usize) -> bool {
        let (row, top) = match self {
            Self::Code if state.code_view.content.loading_request().is_some() => {
                if let Some(delta) = vertical_delta(motion, height) {
                    let code = &mut state.code_view;
                    let row = usize::try_from(code.cursor.line())
                        .unwrap_or(usize::MAX)
                        .saturating_add_signed(delta);
                    code.cursor = SourcePosition::new(
                        u32::try_from(row).unwrap_or(u32::MAX),
                        code.cursor.byte_column(),
                    );
                    code.viewport_vertical = code.viewport_vertical.min(row);
                }
                return true;
            }
            Self::Diff if state.diff.content.loading_request().is_some() => {
                (&mut state.diff.vertical, &mut state.diff.viewport_vertical)
            }
            Self::File if state.file_view.content.loading_request().is_some() => (
                &mut state.file_view.vertical,
                &mut state.file_view.viewport_vertical,
            ),
            Self::Message | Self::MessageBody
                if state.message.content.loading_request().is_some() =>
            {
                (
                    &mut state.message.scroll,
                    &mut state.message.viewport_vertical,
                )
            }
            _ => return false,
        };
        let Some(delta) = vertical_delta(motion, height) else {
            return false;
        };
        *row = row.saturating_add_signed(delta);
        *top = (*top).min(*row);
        true
    }

    fn viewport(self, state: &AppState, height: usize, width: usize) -> vim::Viewport {
        let (top, left, desired) = match self {
            Self::Code => (
                state.code_view.viewport_vertical,
                state.code_view.viewport_horizontal,
                state.code_view.desired_display_column,
            ),
            Self::Diff => (
                state.diff.viewport_vertical,
                state.diff.horizontal,
                state.diff.desired_display_column,
            ),
            Self::File => (
                state.file_view.viewport_vertical,
                state.file_view.horizontal,
                state.file_view.desired_display_column,
            ),
            Self::FullFile => (
                source_view::source_viewport_top(state),
                state.full_file.viewport_horizontal,
                state.full_file.desired_display_column,
            ),
            Self::Message | Self::MessageBody => (
                state.message.viewport_vertical,
                state.message.horizontal,
                state.message.desired_display_column,
            ),
        };
        let (width, gutter) = match self {
            Self::Diff => (width.saturating_sub(DIFF_GUTTER_COLUMNS), 0),
            Self::Code | Self::File | Self::FullFile => (width, SOURCE_GUTTER_COLUMNS),
            Self::Message | Self::MessageBody => (width, 0),
        };
        vim::Viewport::new(top, left, height, width, gutter)
            .with_scrolloff(state.scrolloff)
            .with_desired_column(desired)
    }

    pub(super) fn navigate(
        self,
        state: &mut AppState,
        motion: Motion,
        height: usize,
        width: usize,
    ) {
        if let Motion::Vim(movement) = motion
            && self.move_while_loading(state, movement, height)
        {
            return;
        }
        let anchor = self.position(state);
        let mut viewport = self.viewport(state, height, width);
        // Borrow only the content fields so search can update its matches without
        // copying the document. Truncation notices are navigable but not searchable.
        let include_notice = matches!(motion, Motion::Vim(_));
        let lines = match self {
            Self::Code => file_lines(&state.code_view.content, include_notice),
            Self::File => file_lines(&state.file_view.content, include_notice),
            Self::FullFile => file_lines(&state.full_file.content, include_notice),
            Self::Diff => {
                let mut lines = Vec::new();
                if let LoadState::Ready(document) = &state.diff.content {
                    lines.extend(document.message());
                    lines.extend(document.lines().iter().map(DiffLine::text));
                    if include_notice && document.is_truncated() {
                        lines.push("… diff truncated at the safe output limit …");
                    }
                }
                lines
            }
            Self::Message | Self::MessageBody => state
                .message
                .content
                .ready()
                .map(|message| {
                    if matches!(self, Self::MessageBody) {
                        message.body()
                    } else {
                        message.as_str()
                    }
                })
                .unwrap_or_default()
                .lines()
                .collect(),
        };

        let Some(position) = motion.apply(&lines, anchor, &mut viewport, &mut state.search) else {
            return;
        };
        let record = match motion {
            Motion::Vim(movement) => is_jump_motion(movement.kind()),
            Motion::ConfirmSearch => position != anchor,
            Motion::Repeat(..) | Motion::Word(..) => true,
        };
        let origin = (matches!(self, Self::Code) && record)
            .then(|| semantic_navigation::current_origin(state))
            .flatten();
        self.set_position(state, position, viewport, motion);
        if let Some(origin) = origin {
            semantic_navigation::remember_jump(state, origin);
        }
    }

    fn set_position(
        self,
        state: &mut AppState,
        position: SourcePosition,
        viewport: vim::Viewport,
        motion: Motion,
    ) {
        let desired = viewport.desired_column;
        match self {
            Self::Code => {
                state.code_view.cursor = position;
                state.code_view.desired_display_column = desired;
                state.code_view.viewport_vertical = viewport.top;
                state.code_view.viewport_horizontal = viewport.left;
            }
            Self::Diff => {
                state.diff.vertical = usize::try_from(position.line()).unwrap_or(usize::MAX);
                state.diff.byte_column = position.byte_column();
                state.diff.desired_display_column = desired;
                state.diff.viewport_vertical = viewport.top;
                state.diff.horizontal = viewport.left;
            }
            Self::File => {
                state.file_view.vertical = usize::try_from(position.line()).unwrap_or(usize::MAX);
                state.file_view.byte_column = position.byte_column();
                state.file_view.desired_display_column = desired;
                state.file_view.viewport_vertical = viewport.top;
                state.file_view.horizontal = viewport.left;
            }
            Self::FullFile => {
                state.full_file.cursor = position;
                state.full_file.desired_display_column = desired;
                state.full_file.viewport_horizontal = viewport.left;
                if let Motion::Vim(movement) = motion {
                    source_view::position_viewport(state, movement.kind(), viewport);
                } else {
                    source_view::reveal_viewport(state, viewport.height);
                }
            }
            Self::Message | Self::MessageBody => {
                state.message.scroll = usize::try_from(position.line()).unwrap_or(usize::MAX);
                state.message.byte_column = position.byte_column();
                state.message.desired_display_column = desired;
                state.message.viewport_vertical = viewport.top;
                state.message.horizontal = viewport.left;
            }
        }
    }
}

fn file_lines(content: &LoadState<FileDocument>, include_notice: bool) -> Vec<&str> {
    let LoadState::Ready(document) = content else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    lines.extend(document.message());
    lines.extend(document.lines().iter().map(String::as_str));
    if include_notice && document.is_truncated() {
        lines.push("… file truncated at the safe output limit …");
    }
    lines
}

fn is_jump_motion(kind: VimMotionKind) -> bool {
    matches!(
        kind,
        VimMotionKind::BufferTop
            | VimMotionKind::BufferBottom
            | VimMotionKind::BufferBottomEnd
            | VimMotionKind::BufferPercentage
            | VimMotionKind::WindowTop
            | VimMotionKind::WindowMiddle
            | VimMotionKind::WindowBottom
            | VimMotionKind::MatchingPair
            | VimMotionKind::MatchingPairBackward
            | VimMotionKind::SentenceBackward
            | VimMotionKind::SentenceForward
            | VimMotionKind::ParagraphBackward
            | VimMotionKind::ParagraphForward
            | VimMotionKind::SectionStartBackward
            | VimMotionKind::SectionStartForward
            | VimMotionKind::SectionEndBackward
            | VimMotionKind::SectionEndForward
            | VimMotionKind::UnmatchedOpenBackward
            | VimMotionKind::UnmatchedCloseForward
            | VimMotionKind::MethodBackward
            | VimMotionKind::MethodForward
            | VimMotionKind::PreprocessorBackward
            | VimMotionKind::PreprocessorForward
            | VimMotionKind::CommentBackward
            | VimMotionKind::CommentForward
    )
}
