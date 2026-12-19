//! Resolve focus once for movement, search and viewport tracking.

use super::document::{Document, Motion};
use super::list::List;
use crate::app::{
    Action, AppState, AppView, FocusedPane, GitEffect, HistoryPanel, HistoryPreview, LoadState,
    Overlay, PAGE_OVERLAP_LINES, VimMotion, VimMotionKind,
};
use crate::layout::{
    DOCUMENT_OVERLAY_INSET, DOCUMENT_OVERLAY_RESERVED_ROWS, MESSAGE_HEIGHT_PERCENT,
    MESSAGE_WIDTH_PERCENT, PANE_BORDER_CELLS, REPOSITORY_SEARCH_HEIGHT_PERCENT,
    REPOSITORY_SEARCH_WIDTH_PERCENT, SEARCH_BAR_ROWS, SEARCH_INPUT_ROWS,
};

enum Target {
    Rows(List),
    Text(Document),
}

fn active_target(state: &AppState) -> Option<Target> {
    use Target::{Rows, Text};

    match state.overlay {
        Overlay::CodeContent => return Some(Text(Document::Code)),
        Overlay::Diff => return Some(Text(Document::Diff)),
        Overlay::FileContent => return Some(Text(Document::File)),
        Overlay::FullFile => return Some(Text(Document::FullFile)),
        Overlay::CommitMessage => return Some(Text(Document::Message)),
        Overlay::RepositorySearch => return Some(Rows(List::SearchResults)),
        Overlay::Help | Overlay::SemanticTargets | Overlay::LspHover | Overlay::SymbolContext => {
            return None;
        }
        Overlay::None => {}
    }

    use AppView::*;
    use FocusedPane::*;
    Some(match (state.view, state.focus) {
        (Changes, Primary) => Rows(List::Changes),
        (History | CommitDetails | Graph, Primary) => Rows(List::Commits),
        (History, Secondary) if state.history_panel == HistoryPanel::Tree => Rows(List::Tree),
        (History | GraphDetails, Secondary) | (CommitDetails, Diff) => Rows(List::Files),
        (FileHistory, Primary) => Rows(List::FileHistory),
        (Code, Primary | Secondary) => Rows(List::CodeTree),
        (Code, Diff) => Text(Document::Code),
        (FileHistory, Diff) if !state.file_view.mode.shows_history_diff() => Text(Document::File),
        (CommitDetails, Secondary) => Text(Document::MessageBody),
        (History, Diff) if state.history_message_focused() => Text(Document::Message),
        (Changes | History | GraphDetails | FileHistory, Diff) => Text(Document::Diff),
        (Changes | Graph | FileHistory, Secondary) | (Graph, Diff) | (GraphDetails, Primary) => {
            return None;
        }
    })
}

pub(super) fn active_text_document(state: &AppState) -> Option<Document> {
    match active_target(state) {
        Some(Target::Text(document)) => Some(document),
        _ => None,
    }
}

pub(in crate::app) fn code_content_active(state: &AppState) -> bool {
    matches!(active_text_document(state), Some(Document::Code))
}

// Only main panes participate in focus traversal. A modal list must never
// move focus or toggle the preview behind it.
pub(super) fn focus_previous_pane(state: &mut AppState) -> Vec<GitEffect> {
    if state.overlay != Overlay::None {
        return Vec::new();
    }
    let previous = state.focus;
    state.focus = match (state.view, previous) {
        (AppView::GraphDetails, _)
        | (AppView::History | AppView::CommitDetails, FocusedPane::Diff) => FocusedPane::Secondary,
        _ => FocusedPane::Primary,
    };
    if state.view == AppView::History
        && previous == FocusedPane::Secondary
        && state.history_preview == HistoryPreview::Diff
    {
        return super::toggle_message(state);
    }
    Vec::new()
}

pub(super) fn focus_next_pane(state: &mut AppState) {
    if state.overlay != Overlay::None {
        return;
    }
    state.focus = match (state.view, state.focus) {
        (AppView::Graph, _) => FocusedPane::Primary,
        (AppView::History | AppView::CommitDetails, FocusedPane::Primary) => FocusedPane::Secondary,
        _ => FocusedPane::Diff,
    };
}

pub(in crate::app) fn has_active_search_highlights(state: &AppState) -> bool {
    matches!(
        active_text_document(state),
        Some(Document::Code | Document::Diff | Document::FullFile)
    ) && state.search.has_highlights()
}

#[derive(Clone, Copy)]
pub(super) enum VerticalMove {
    By(isize),
    Top,
    Bottom,
}

pub(super) fn move_vertical(state: &mut AppState, movement: VerticalMove) -> Vec<GitEffect> {
    match active_target(state) {
        Some(Target::Rows(list)) => list.select(state, movement),
        Some(Target::Text(document)) => {
            document.move_vertical(state, movement);
            Vec::new()
        }
        None => Vec::new(),
    }
}

pub(super) fn apply_vim_motion(state: &mut AppState, motion: VimMotion) -> Vec<GitEffect> {
    let (height, width) = focused_viewport_dimensions(state);
    match active_target(state) {
        Some(Target::Text(document)) => {
            document.navigate(
                state,
                Motion::from_vim(motion, state.search.direction()),
                height,
                width,
            );
            Vec::new()
        }
        Some(Target::Rows(list)) => list.apply_motion(state, motion, height),
        None => Vec::new(),
    }
}

pub(super) fn search(state: &mut AppState, action: Action) {
    let Some(document) = active_text_document(state) else {
        return;
    };
    match action {
        Action::StartSearch(direction) => state.search.begin(direction),
        Action::InsertSearch(character) => state.search.push(character),
        Action::DeleteSearch => state.search.pop(),
        Action::ConfirmSearch | Action::NextMatch | Action::PreviousMatch => {
            let motion = match action {
                Action::NextMatch => Motion::Repeat(state.search.direction(), 1),
                Action::PreviousMatch => Motion::Repeat(state.search.direction().reversed(), 1),
                _ => Motion::ConfirmSearch,
            };
            let (height, width) = focused_viewport_dimensions(state);
            document.navigate(state, motion, height, width);
        }
        _ => {}
    }
}

/// Persist the displayed origin after navigation, loads, and resizes. Rendering
/// uses the same follow rule as a fallback for immutable snapshots.
pub(in crate::app) fn sync_viewport(state: &mut AppState) {
    use crate::app::vim::scroll_top;
    use ratatui::layout::{Constraint, Layout, Rect};
    let scrolloff = state.scrolloff;
    if let Some(picker) = &mut state.branch_picker {
        let area = crate::layout::centered(
            Rect::new(0, 0, state.terminal_width, state.terminal_height),
            85,
            80,
        );
        let area = Layout::vertical([Constraint::Min(5), Constraint::Length(7)]).split(area)[0];
        let len = match &picker.branches {
            LoadState::Ready(items) => items.len(),
            _ => return,
        };
        picker.selection.viewport_top = scroll_top(
            picker.selection.index().unwrap_or(0),
            picker.selection.viewport_top,
            usize::from(area.height.saturating_sub(PANE_BORDER_CELLS)),
            len,
            scrolloff,
        );
        return;
    }
    let (height, _) = focused_viewport_dimensions(state);
    match active_target(state) {
        Some(Target::Rows(list)) => list.sync_viewport(state, height),
        Some(Target::Text(document)) => document.sync_viewport(state, height),
        None => {}
    }
}

fn focused_viewport_dimensions(state: &AppState) -> (usize, usize) {
    use crate::layout::{centered, main_area, main_panes};
    use ratatui::layout::{Constraint, Layout, Rect};
    let screen = Rect::new(0, 0, state.terminal_width, state.terminal_height);
    let area = match state.overlay {
        Overlay::CodeContent | Overlay::Diff | Overlay::FileContent | Overlay::FullFile => {
            Rect::new(
                0,
                0,
                screen.width.saturating_sub(DOCUMENT_OVERLAY_INSET),
                screen.height.saturating_sub(DOCUMENT_OVERLAY_RESERVED_ROWS),
            )
        }
        Overlay::CommitMessage => {
            let popup = centered(screen, MESSAGE_WIDTH_PERCENT, MESSAGE_HEIGHT_PERCENT);
            Layout::vertical([Constraint::Min(1), Constraint::Length(SEARCH_BAR_ROWS)]).split(popup)
                [0]
        }
        Overlay::RepositorySearch => {
            let popup = centered(
                screen,
                REPOSITORY_SEARCH_WIDTH_PERCENT,
                REPOSITORY_SEARCH_HEIGHT_PERCENT,
            );
            Layout::vertical([Constraint::Length(SEARCH_INPUT_ROWS), Constraint::Min(1)])
                .split(popup)[1]
        }
        _ => {
            let panes = main_panes(main_area(screen), state.view, state.focus);
            match state.focus {
                FocusedPane::Primary => panes[0],
                FocusedPane::Secondary if state.view == AppView::Code => panes[0],
                FocusedPane::Secondary => panes[1],
                FocusedPane::Diff => panes[2],
            }
        }
    };
    (
        usize::from(area.height.saturating_sub(PANE_BORDER_CELLS)).max(1),
        usize::from(area.width.saturating_sub(PANE_BORDER_CELLS)).max(1),
    )
}

pub(super) fn count_as_isize(count: usize) -> isize {
    isize::try_from(count).unwrap_or(isize::MAX)
}

/// Lists and pending documents can move vertically without access to text.
pub(super) fn vertical_delta(motion: VimMotion, height: usize) -> Option<isize> {
    use VimMotionKind::*;
    let count = motion.count().max(1);
    let distance = match motion.kind() {
        Up | Down => count,
        HalfPageUp | HalfPageDown if motion.has_explicit_count() => count,
        HalfPageUp | HalfPageDown => (height / 2).max(1),
        PageUp | PageDown => height
            .saturating_sub(PAGE_OVERLAP_LINES)
            .max(1)
            .saturating_mul(count),
        _ => return None,
    };
    let delta = count_as_isize(distance);
    Some(if matches!(motion.kind(), Up | HalfPageUp | PageUp) {
        -delta
    } else {
        delta
    })
}
