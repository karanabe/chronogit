//! List selection, viewport placement and the work triggered by a new selection.

use super::navigation::{
    VerticalMove, count_as_isize, focus_next_pane, focus_previous_pane, vertical_delta,
};
use super::{selected_change_diff, selected_commit_context, selected_file_diff};
use crate::app::model::Selection;
use crate::app::{
    AppState, CommitLoadMode, GitEffect, LoadState, VimMotion, VimMotionKind, code_view,
    repository_search, vim,
};
use crate::layout::FULL_PERCENT;

#[derive(Clone, Copy)]
pub(super) enum List {
    Changes,
    Commits,
    Files,
    Tree,
    FileHistory,
    CodeTree,
    SearchResults,
}

impl List {
    fn rows(self, state: &mut AppState) -> Option<(&mut Selection, usize)> {
        fn ready<'a, T>(
            selection: &'a mut Selection,
            items: &LoadState<Vec<T>>,
        ) -> Option<(&'a mut Selection, usize)> {
            Some((selection, items.ready()?.len()))
        }

        match self {
            Self::Changes => ready(&mut state.change_selection, &state.changes),
            Self::Commits => ready(&mut state.commit_selection, &state.commits),
            Self::Files => ready(&mut state.file_selection, &state.files),
            Self::Tree => ready(&mut state.tree.selection, &state.tree.visible),
            Self::FileHistory => ready(&mut state.file_view.selection, &state.file_view.commits),
            Self::CodeTree => ready(&mut state.code_view.selection, &state.code_view.visible),
            Self::SearchResults => ready(
                &mut state.repository_search.selection,
                &state.repository_search.results,
            ),
        }
    }

    pub(super) fn select(self, state: &mut AppState, movement: VerticalMove) -> Vec<GitEffect> {
        let Some((selection, len)) = self.rows(state) else {
            return Vec::new();
        };
        let changed = match movement {
            VerticalMove::By(delta) => selection.move_by(delta, len),
            VerticalMove::Top => selection.top(len),
            VerticalMove::Bottom => selection.bottom(len),
        };
        let at_end = len > 0 && selection.index() == Some(len - 1);
        let mut effects = match self {
            Self::Changes if changed => selected_change_diff(state),
            Self::Commits if changed => selected_commit_context(state),
            Self::Files if changed => selected_file_diff(state),
            Self::FileHistory if changed => repository_search::selected_file_history_diff(state),
            Self::CodeTree if changed => code_view::preview_selected_file(state),
            _ => Vec::new(),
        };
        // A second attempt at the last commit can retry a failed page load.
        if matches!(self, Self::Commits)
            && at_end
            && state.history_page.continuation.has_more()
            && state.history_page.loading_more.is_none()
        {
            effects.extend(state.request_commits(CommitLoadMode::Append));
        }
        effects
    }

    pub(super) fn sync_viewport(self, state: &mut AppState, height: usize) {
        let scrolloff = state.scrolloff;
        if let Some((selection, len)) = self.rows(state)
            && let Some(cursor) = selection.index()
        {
            selection.viewport_top =
                vim::scroll_top(cursor, selection.viewport_top, height, len, scrolloff);
        }
    }

    pub(super) fn apply_motion(
        self,
        state: &mut AppState,
        motion: VimMotion,
        height: usize,
    ) -> Vec<GitEffect> {
        use VimMotionKind::*;
        match motion.kind() {
            Left | LeftWrap | ScreenLineStart => return focus_previous_pane(state),
            Right | RightWrap | ScreenLineEnd | ScreenLastNonBlank => {
                focus_next_pane(state);
                return Vec::new();
            }
            _ => {}
        }

        self.sync_viewport(state, height);
        let count = motion.count().max(1);
        let relative = match motion.kind() {
            PreviousLineFirstNonBlank
            | WordBackward
            | BigWordBackward
            | WordEndBackward
            | BigWordEndBackward
            | SentenceBackward
            | ParagraphBackward
            | ScrollLineUp => Some(-count_as_isize(count)),
            NextLineFirstNonBlank
            | WordForward
            | BigWordForward
            | WordEndForward
            | BigWordEndForward
            | SentenceForward
            | ParagraphForward
            | ScrollLineDown => Some(count_as_isize(count)),
            CountedLineFirstNonBlank => Some(count_as_isize(count - 1)),
            _ => vertical_delta(motion, height),
        };
        if let Some(delta) = relative {
            return self.select(state, VerticalMove::By(delta));
        }

        let margin = vim::scroll_margin(height, state.scrolloff);
        let Some((selection, len)) = self.rows(state) else {
            return Vec::new();
        };
        let Some(current) = selection.index() else {
            return Vec::new();
        };
        let last = len.saturating_sub(1);
        let top = selection.viewport_top;
        let top_margin = if top == 0 { 0 } else { margin };
        let bottom_margin = if top.saturating_add(height) >= len {
            0
        } else {
            margin
        };
        let target = match motion.kind() {
            CursorToWindowTop
            | CursorToWindowTopFirstNonBlank
            | CursorToWindowMiddle
            | CursorToWindowMiddleFirstNonBlank
            | CursorToWindowBottom
            | CursorToWindowBottomFirstNonBlank => {
                let target = if motion.has_explicit_count() {
                    (count - 1).min(last)
                } else {
                    current
                };
                let row = match motion.kind() {
                    CursorToWindowTop | CursorToWindowTopFirstNonBlank => 0,
                    CursorToWindowMiddle | CursorToWindowMiddleFirstNonBlank => {
                        height.saturating_sub(1) / 2
                    }
                    _ => height.saturating_sub(1),
                };
                selection.viewport_top = target.saturating_sub(row);
                if current == target {
                    return Vec::new();
                }
                target
            }
            LineStart | FirstNonBlank => 0,
            LineEnd | LastNonBlank | BufferBottom | BufferBottomEnd => last,
            BufferTop if motion.has_explicit_count() => (count - 1).min(last),
            BufferTop => 0,
            BufferPercentage => {
                let percent = usize::from(FULL_PERCENT);
                count
                    .min(percent)
                    .saturating_mul(len)
                    .div_ceil(percent)
                    .saturating_sub(1)
                    .min(last)
            }
            WindowTop => top.saturating_add((count - 1).max(top_margin)).min(last),
            WindowMiddle => top.saturating_add(height.saturating_sub(1) / 2).min(last),
            WindowBottom => top
                .saturating_add(height.saturating_sub(count.max(bottom_margin.saturating_add(1))))
                .min(last),
            _ => return Vec::new(),
        };
        self.select(
            state,
            VerticalMove::By(count_as_isize(target).saturating_sub(count_as_isize(current))),
        )
    }
}
