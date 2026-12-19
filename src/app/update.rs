//! Dispatch semantic actions and asynchronous completions to the active view.
//! Repository reads are returned as effects and completions must match the
//! pending request and resource before they can change the selection.

mod document;
mod list;
mod navigation;
#[cfg(test)]
mod tests;

use document::Document;
use navigation::{
    VerticalMove, apply_vim_motion, focus_next_pane, focus_previous_pane, move_vertical,
};
pub(super) use navigation::{code_content_active, has_active_search_highlights, sync_viewport};

use crate::app::{
    Action, AppState, AppView, ErrorNotice, Event, FALLBACK_HALF_PAGE_LINES, FocusedPane,
    GitEffect, HORIZONTAL_SCROLL_COLUMNS, HistoryContinuation, HistoryPanel, HistoryPreview,
    JumpHistory, LoadState, MarkJumpTarget, Overlay, RepositorySearchKind, VimMotion,
    VimMotionKind, VisibleTreeEntry, repository_search, semantic_navigation,
};
use crate::domain::{CommitSummary, DiffTarget, TreeKind};

pub(super) fn apply_action(state: &mut AppState, action: Action) -> Vec<GitEffect> {
    if action == Action::ToggleWrap {
        state.wrap_lines = !state.wrap_lines;
        return Vec::new();
    }
    if action == Action::OpenBranches || state.branch_picker.is_some() {
        return crate::app::branches::apply_action(state, action);
    }
    let action = if action == Action::DismissSearchOrClose {
        if state.has_active_search_highlights() {
            state.search.dismiss_highlights();
            return Vec::new();
        }
        Action::CloseOverlay
    } else {
        action
    };
    if matches!(
        action,
        Action::FocusLeft | Action::FocusRight | Action::CancelSearch
    ) {
        state.search.cancel_input();
    }

    match action {
        Action::Quit => {
            state.should_quit = true;
            Vec::new()
        }
        Action::OpenFileSearch | Action::OpenContentSearch => {
            let kind = if action == Action::OpenFileSearch {
                RepositorySearchKind::Files
            } else {
                RepositorySearchKind::Content
            };
            repository_search::open(state, kind);
            Vec::new()
        }
        Action::SetVimMark(mark) => {
            if code_content_active(state)
                && let Some(origin) = semantic_navigation::current_origin(state)
            {
                state.vim_marks.insert(mark, origin);
                state.notice = None;
            } else {
                state.notice = Some(ErrorNotice::new(
                    "Vim marks are available in the working-tree Code viewer.",
                ));
            }
            Vec::new()
        }
        Action::JumpToVimMark {
            mark,
            target,
            history,
        } => {
            if matches!(mark, '\'' | '`') {
                return semantic_navigation::jump_to_previous(state, target);
            }
            let Some(origin) = state.vim_marks.get(&mark).cloned() else {
                state.notice = Some(ErrorNotice::new(format!("Mark {mark:?} is not set.")));
                return Vec::new();
            };
            semantic_navigation::jump_to_mark(state, origin, target, history)
        }
        Action::VimMotion(motion)
            if matches!(
                motion.kind(),
                VimMotionKind::PreviousMarkLine
                    | VimMotionKind::PreviousMarkExact
                    | VimMotionKind::NextMarkLine
                    | VimMotionKind::NextMarkExact
            ) =>
        {
            apply_mark_motion(state, motion)
        }
        // While editing the query the prompt owns all input, including motion keys.
        _ if state.overlay == Overlay::RepositorySearch
            && state.repository_search.prompt.is_some() =>
        {
            repository_search::overlay_action(state, action)
        }
        Action::VimMotion(motion) => apply_vim_motion(state, motion),
        Action::MoveUp => move_vertical(state, VerticalMove::By(-1)),
        Action::MoveDown => move_vertical(state, VerticalMove::By(1)),
        Action::MoveTop => move_vertical(state, VerticalMove::Top),
        Action::MoveBottom => move_vertical(state, VerticalMove::Bottom),
        _ if state.overlay == Overlay::RepositorySearch => {
            repository_search::overlay_action(state, action)
        }
        Action::HalfPageUp => move_vertical(state, VerticalMove::By(-FALLBACK_HALF_PAGE_LINES)),
        Action::HalfPageDown => move_vertical(state, VerticalMove::By(FALLBACK_HALF_PAGE_LINES)),
        Action::ScrollLeft | Action::ScrollRight => {
            scroll_horizontal(state, action);
            Vec::new()
        }
        Action::StartSearch(_)
        | Action::InsertSearch(_)
        | Action::DeleteSearch
        | Action::ConfirmSearch
        | Action::NextMatch
        | Action::PreviousMatch => {
            navigation::search(state, action);
            Vec::new()
        }
        Action::Activate
            if state.overlay != Overlay::None
                && navigation::active_text_document(state).is_some() =>
        {
            apply_vim_motion(state, VimMotion::new(VimMotionKind::NextLineFirstNonBlank))
        }
        _ if state.overlay != Overlay::None => {
            overlay_action(state, action);
            Vec::new()
        }
        Action::ShowChanges => switch_view(state, AppView::Changes),
        Action::ShowHistory => switch_view(state, AppView::History),
        Action::ShowGraph => switch_view(state, AppView::Graph),
        Action::ShowCode => switch_view(state, AppView::Code),
        Action::FocusLeft | Action::MoveCursorLeft => focus_previous_pane(state),
        Action::FocusRight | Action::MoveCursorRight => {
            focus_next_pane(state);
            Vec::new()
        }
        Action::Refresh => refresh(state),
        Action::ToggleMessage => toggle_message(state),
        Action::ToggleDetails => toggle_details(state),
        Action::ToggleTree => toggle_tree(state),
        Action::Activate => activate(state),
        Action::ToggleHelp => {
            state.overlay = Overlay::Help;
            Vec::new()
        }
        Action::CloseOverlay if state.view == AppView::GraphDetails => {
            state.view = AppView::Graph;
            state.focus = FocusedPane::Primary;
            Vec::new()
        }
        Action::CloseOverlay if state.view == AppView::CommitDetails => {
            state.view = AppView::History;
            state.focus = FocusedPane::Primary;
            Vec::new()
        }
        Action::CloseOverlay if state.view == AppView::FileHistory => {
            switch_view(state, state.file_view.return_view)
        }

        Action::CancelSearch
        | Action::CloseOverlay
        | Action::DismissSearchOrClose
        | Action::Tick
        | Action::OpenBranches
        | Action::ToggleLspHover
        | Action::OpenSymbolContext
        | Action::OpenFullFile
        | Action::ToggleWrap
        | Action::ToggleFullFileMode
        | Action::GoToSemanticTarget(_)
        | Action::GoBackFromSemanticTarget
        | Action::GoForwardFromSemanticTarget
        | Action::JumpListBack(_)
        | Action::JumpListForward(_) => Vec::new(),
    }
}

fn overlay_action(state: &mut AppState, action: Action) {
    match (state.overlay, action) {
        (Overlay::Diff | Overlay::CodeContent, Action::CloseOverlay) => {
            state.overlay = Overlay::None;
            state.search.clear();
        }
        (Overlay::FullFile, Action::CloseOverlay) => {
            state.overlay = state.full_file.return_overlay;
            state.search.clear();
        }
        (Overlay::FileContent, Action::CloseOverlay)
        | (Overlay::CommitMessage, Action::CloseOverlay | Action::ToggleMessage)
        | (Overlay::Help, Action::CloseOverlay | Action::ToggleHelp) => {
            state.overlay = Overlay::None
        }
        _ => {}
    }
}

// Horizontal scroll also works from a list with a document preview.
fn scroll_horizontal(state: &mut AppState, action: Action) {
    let offset = match state.overlay {
        Overlay::CodeContent => &mut state.code_view.viewport_horizontal,
        Overlay::FileContent => &mut state.file_view.horizontal,
        Overlay::FullFile => &mut state.full_file.viewport_horizontal,
        Overlay::Diff => &mut state.diff.horizontal,
        Overlay::None if state.history_message_focused() => &mut state.message.horizontal,
        Overlay::None if state.view == AppView::Code => &mut state.code_view.viewport_horizontal,
        Overlay::None
            if state.view == AppView::FileHistory && !state.file_view.mode.shows_history_diff() =>
        {
            &mut state.file_view.horizontal
        }
        Overlay::None => &mut state.diff.horizontal,
        _ => return,
    };
    *offset = if action == Action::ScrollLeft {
        offset.saturating_sub(HORIZONTAL_SCROLL_COLUMNS)
    } else {
        offset.saturating_add(HORIZONTAL_SCROLL_COLUMNS)
    };
}

pub(super) fn apply_event(state: &mut AppState, event: Event) -> Vec<GitEffect> {
    match event {
        Event::BranchesLoaded { request_id, result } => {
            crate::app::branches::loaded(state, request_id, result)
        }
        Event::BranchSwitched { request_id, result } => {
            crate::app::branches::switched(state, request_id, result)
        }
        Event::ChangesLoaded { request_id, result }
            if state.changes.loading_request() == Some(request_id) =>
        {
            match result {
                Ok(changes) => {
                    let preferred = state.preferred_change.take();
                    let selected = preferred
                        .as_ref()
                        .and_then(|path| changes.iter().position(|change| change.path() == path));
                    state.change_selection.reset_to(changes.len(), selected);
                    state.changes = LoadState::Ready(changes);
                    selected_change_diff(state)
                }
                Err(error) => {
                    state.changes = LoadState::Failed(ErrorNotice::new(error.to_string()));
                    Vec::new()
                }
            }
        }
        Event::CommitsLoaded {
            request_id,
            mode,
            page,
            result,
        } if (mode == crate::app::CommitLoadMode::Replace
            && state.commits.loading_request() == Some(request_id))
            || (mode == crate::app::CommitLoadMode::Append
                && state.history_page.loading_more == Some(request_id)) =>
        {
            state.history_page.loading_more = None;
            match result {
                Ok(mut loaded) => {
                    state.history_page.continuation = if loaded.len() == page.limit().get() {
                        HistoryContinuation::Available
                    } else {
                        HistoryContinuation::Exhausted
                    };
                    if mode.is_append() {
                        if let LoadState::Ready(existing) = &mut state.commits {
                            existing.append(&mut loaded);
                            state.commit_selection.clamp(existing.len());
                        }
                        Vec::new()
                    } else {
                        let preferred = state.preferred_commit.take();
                        let selected = preferred
                            .as_ref()
                            .and_then(|id| loaded.iter().position(|commit| commit.id() == id));
                        state.commit_selection.reset_to(loaded.len(), selected);
                        state.commits = LoadState::Ready(loaded);
                        selected_commit_context(state)
                    }
                }
                Err(error) => {
                    if mode.is_append() {
                        state.notice = Some(ErrorNotice::new(error.to_string()));
                    } else {
                        state.commits = LoadState::Failed(ErrorNotice::new(error.to_string()));
                    }
                    Vec::new()
                }
            }
        }
        Event::FilesLoaded {
            request_id,
            commit,
            result,
        } if state.files.loading_request() == Some(request_id)
            && selected_commit(state).is_some_and(|selected| selected.id() == &commit) =>
        {
            match result {
                Ok(files) => {
                    state.file_selection.reset(files.len());
                    state.files = LoadState::Ready(files);
                    selected_file_diff(state)
                }
                Err(error) => {
                    state.files = LoadState::Failed(ErrorNotice::new(error.to_string()));
                    Vec::new()
                }
            }
        }
        Event::DiffLoaded { request_id, result }
            if state.diff.content.loading_request() == Some(request_id) =>
        {
            match result {
                Ok(document) => {
                    if let Some(target) = state.diff.target.clone() {
                        state.cache_diff(target, document.clone());
                    }
                    state.diff.content = LoadState::Ready(document);
                    state.diff.vertical = state.diff.vertical.min(Document::Diff.last_line(state));
                    state.diff.viewport_vertical =
                        state.diff.viewport_vertical.min(state.diff.vertical);
                }
                Err(error) => {
                    state.diff.content = LoadState::Failed(ErrorNotice::new(error.to_string()));
                    state.diff.vertical = 0;
                    state.diff.byte_column = 0;
                    state.diff.desired_display_column = None;
                    state.diff.viewport_vertical = 0;
                }
            }
            Vec::new()
        }
        Event::MessageLoaded {
            request_id,
            commit,
            result,
        } if state.message.content.loading_request() == Some(request_id)
            && state.message.commit.as_ref() == Some(&commit) =>
        {
            state.message.content = match result {
                Ok(message) => LoadState::Ready(message),
                Err(error) => LoadState::Failed(ErrorNotice::new(error.to_string())),
            };
            Vec::new()
        }
        Event::TreeLoaded {
            request_id,
            commit,
            parent,
            result,
        } if state.tree.pending == Some(request_id)
            && state.tree.commit.as_ref() == Some(&commit) =>
        {
            state.tree.pending = None;
            tree_loaded(state, parent, result)
        }
        Event::RepositorySearchLoaded { request_id, result }
            if state.repository_search.results.loading_request() == Some(request_id) =>
        {
            match result {
                Ok(results) => {
                    state.repository_search.selection.reset(results.len());
                    state.repository_search.results = LoadState::Ready(results);
                }
                Err(error) => {
                    state.repository_search.results =
                        LoadState::Failed(ErrorNotice::new(error.to_string()));
                }
            }
            Vec::new()
        }
        Event::FileHistoryLoaded {
            request_id,
            path,
            result,
        } if state.file_view.commits.loading_request() == Some(request_id)
            && state.file_view.path.as_ref() == Some(&path) =>
        {
            match result {
                Ok(commits) => {
                    state.file_view.selection.reset(commits.len());
                    state.file_view.commits = LoadState::Ready(commits);
                }
                Err(error) => {
                    state.file_view.commits =
                        LoadState::Failed(ErrorNotice::new(error.to_string()));
                }
            }
            Vec::new()
        }
        Event::FileContentLoaded {
            request_id,
            path,
            result,
        } if state.file_view.content.loading_request() == Some(request_id)
            && state.file_view.path.as_ref() == Some(&path) =>
        {
            state.file_view.content = match result {
                Ok(document) => LoadState::Ready(document),
                Err(error) => LoadState::Failed(ErrorNotice::new(error.to_string())),
            };
            state.file_view.vertical = state
                .file_view
                .vertical
                .min(Document::File.last_line(state));
            Vec::new()
        }
        Event::CodeTreeLoaded { request_id, result }
            if state.code_view.visible.loading_request() == Some(request_id) =>
        {
            crate::app::code_view::tree_loaded(state, result)
        }
        Event::CodeFileLoaded {
            request_id,
            path,
            result,
        } if state.code_view.content.loading_request() == Some(request_id)
            && state.code_view.path.as_ref() == Some(&path) =>
        {
            crate::app::code_view::file_loaded(state, result)
        }
        _ => Vec::new(),
    }
}

fn switch_view(state: &mut AppState, view: AppView) -> Vec<GitEffect> {
    let previous = state.view;
    state.view = view;
    state.focus = FocusedPane::Primary;
    if previous != view && !(previous.uses_commit_history() && view.uses_commit_history()) {
        state.diff = crate::app::model::DiffViewState::new();
    }
    match view {
        AppView::Changes if matches!(state.changes, LoadState::Idle) => state.request_changes(),
        AppView::Changes if previous != view => selected_change_diff(state),
        AppView::History | AppView::CommitDetails | AppView::Graph | AppView::GraphDetails
            if matches!(state.commits, LoadState::Idle) =>
        {
            state.request_commits(crate::app::CommitLoadMode::Replace)
        }
        AppView::History | AppView::CommitDetails | AppView::Graph | AppView::GraphDetails
            if !previous.uses_commit_history() && matches!(state.commits, LoadState::Ready(_)) =>
        {
            selected_commit_context(state)
        }
        AppView::Code if matches!(state.code_view.visible, LoadState::Idle) => {
            crate::app::code_view::request_tree(state)
        }
        AppView::History => selected_commit(state)
            .map(|commit| commit.id().clone())
            .map(|commit| request_message(state, commit))
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn apply_mark_motion(state: &mut AppState, motion: VimMotion) -> Vec<GitEffect> {
    let Some(current) = code_content_active(state)
        .then(|| semantic_navigation::current_origin(state))
        .flatten()
    else {
        state.notice = Some(ErrorNotice::new(
            "Vim marks are available in the working-tree Code viewer.",
        ));
        return Vec::new();
    };
    let target = if matches!(
        motion.kind(),
        VimMotionKind::PreviousMarkLine | VimMotionKind::NextMarkLine
    ) {
        MarkJumpTarget::Line
    } else {
        MarkJumpTarget::Exact
    };
    let forward = matches!(
        motion.kind(),
        VimMotionKind::NextMarkLine | VimMotionKind::NextMarkExact
    );
    let mut candidates = state
        .vim_marks
        .iter()
        .filter(|(mark, origin)| mark.is_ascii_lowercase() && origin.path == current.path)
        .map(|(_, origin)| origin)
        .filter(|origin| {
            let ordering = if target.is_linewise() {
                origin.cursor.line().cmp(&current.cursor.line())
            } else {
                (origin.cursor.line(), origin.cursor.byte_column())
                    .cmp(&(current.cursor.line(), current.cursor.byte_column()))
            };
            if forward {
                ordering.is_gt()
            } else {
                ordering.is_lt()
            }
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|origin| (origin.cursor.line(), origin.cursor.byte_column()));
    if !forward {
        candidates.reverse();
    }
    let Some(origin) = candidates
        .into_iter()
        .nth(motion.count().saturating_sub(1))
        .cloned()
    else {
        state.notice = Some(ErrorNotice::new("No Vim mark in that direction."));
        return Vec::new();
    };
    semantic_navigation::jump_to_mark(state, origin, target, JumpHistory::Record)
}

fn refresh(state: &mut AppState) -> Vec<GitEffect> {
    match state.view {
        AppView::Changes => {
            if let (LoadState::Ready(changes), Some(index)) =
                (&state.changes, state.change_selection.index())
                && let Some(change) = changes.get(index)
            {
                state.preferred_change = Some(change.path().clone());
            }
        }
        AppView::History | AppView::CommitDetails | AppView::Graph | AppView::GraphDetails => {
            if let Some(commit) = selected_commit(state) {
                state.preferred_commit = Some(commit.id().clone());
            }
        }
        AppView::FileHistory => {
            state.clear_cache();
            return state
                .file_view
                .path
                .clone()
                .map(|path| repository_search::load_file_view(state, path))
                .unwrap_or_default();
        }
        AppView::Code => return crate::app::code_view::request_tree(state),
    }
    state.clear_cache();
    state.diff = crate::app::model::DiffViewState::new();
    match state.view {
        AppView::Changes => state.request_changes(),
        AppView::History | AppView::CommitDetails | AppView::Graph | AppView::GraphDetails => {
            state.request_commits(crate::app::CommitLoadMode::Replace)
        }
        AppView::FileHistory => Vec::new(),
        AppView::Code => crate::app::code_view::request_tree(state),
    }
}

fn toggle_details(state: &mut AppState) -> Vec<GitEffect> {
    if state.view == AppView::CommitDetails {
        state.view = AppView::History;
        state.focus = FocusedPane::Primary;
        return if state.history_panel == HistoryPanel::Tree {
            ensure_tree(state)
        } else {
            Vec::new()
        };
    }
    if state.view != AppView::History {
        return Vec::new();
    }
    let Some(commit) = selected_commit(state).map(|summary| summary.id().clone()) else {
        return Vec::new();
    };
    state.view = AppView::CommitDetails;
    state.focus = FocusedPane::Primary;
    state.message.reset_position();
    request_message(state, commit)
}

fn toggle_message(state: &mut AppState) -> Vec<GitEffect> {
    if state.view == AppView::History {
        state.history_preview = match state.history_preview {
            HistoryPreview::Message => HistoryPreview::Diff,
            HistoryPreview::Diff => HistoryPreview::Message,
        };
        state.search.clear();
        return if state.history_preview == HistoryPreview::Message {
            selected_commit(state)
                .map(|commit| commit.id().clone())
                .map(|commit| request_message(state, commit))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
    }
    if !matches!(
        state.view,
        AppView::History | AppView::CommitDetails | AppView::Graph | AppView::GraphDetails
    ) {
        return Vec::new();
    }
    let Some(commit) = selected_commit(state).map(|summary| summary.id().clone()) else {
        return Vec::new();
    };
    state.message.reset_position();
    state.overlay = Overlay::CommitMessage;
    request_message(state, commit)
}

fn request_message(state: &mut AppState, commit: crate::domain::ObjectId) -> Vec<GitEffect> {
    if state.message.commit.as_ref() == Some(&commit)
        && matches!(
            state.message.content,
            LoadState::Ready(_) | LoadState::Loading { .. }
        )
    {
        return Vec::new();
    }
    if state.message.commit.as_ref() != Some(&commit) {
        state.message.reset_position();
    }
    let request_id = state.request_id();
    state.message.commit = Some(commit.clone());
    state.message.content = LoadState::Loading { request_id };
    vec![GitEffect::LoadMessage { request_id, commit }]
}

fn toggle_tree(state: &mut AppState) -> Vec<GitEffect> {
    if state.view != AppView::History {
        return Vec::new();
    }
    state.history_panel = match state.history_panel {
        HistoryPanel::ChangedFiles => HistoryPanel::Tree,
        HistoryPanel::Tree => HistoryPanel::ChangedFiles,
    };
    if state.history_panel == HistoryPanel::Tree {
        ensure_tree(state)
    } else {
        Vec::new()
    }
}

fn activate(state: &mut AppState) -> Vec<GitEffect> {
    if state.history_message_focused() {
        return apply_vim_motion(state, VimMotion::new(VimMotionKind::NextLineFirstNonBlank));
    }
    if state.view == AppView::Code {
        return if state.focus == FocusedPane::Diff {
            crate::app::code_view::open_content(state);
            Vec::new()
        } else {
            crate::app::code_view::activate_tree(state)
        };
    }
    match (state.view, state.focus, state.history_panel) {
        (AppView::History, FocusedPane::Primary, _) => {
            state.history_panel = HistoryPanel::ChangedFiles;
            state.history_preview = HistoryPreview::Diff;
            state.search.clear();
            state.focus = FocusedPane::Secondary;
            Vec::new()
        }
        (AppView::CommitDetails, FocusedPane::Primary, _) => {
            state.focus = FocusedPane::Diff;
            Vec::new()
        }
        (AppView::Graph, FocusedPane::Primary, _) => {
            state.view = AppView::GraphDetails;
            state.focus = FocusedPane::Secondary;
            selected_commit_context(state)
        }
        (AppView::History, FocusedPane::Secondary, HistoryPanel::Tree) => activate_tree(state),
        (AppView::Changes, FocusedPane::Primary | FocusedPane::Diff, _)
        | (AppView::History, FocusedPane::Secondary | FocusedPane::Diff, _) => {
            open_diff_overlay(state);
            Vec::new()
        }
        (AppView::CommitDetails, FocusedPane::Diff, _) => {
            open_diff_overlay(state);
            Vec::new()
        }
        (AppView::GraphDetails, FocusedPane::Secondary | FocusedPane::Diff, _) => {
            open_diff_overlay(state);
            Vec::new()
        }
        (AppView::FileHistory, _, _) if state.file_view.mode.shows_history_diff() => {
            open_diff_overlay(state);
            Vec::new()
        }
        (AppView::FileHistory, _, _) => {
            if state.file_view.path.is_some() {
                state.overlay = Overlay::FileContent;
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}

fn open_diff_overlay(state: &mut AppState) {
    if state.diff.target.is_some() {
        state.search.clear();
        state.overlay = Overlay::Diff;
    }
}

fn selected_change_diff(state: &mut AppState) -> Vec<GitEffect> {
    if state.view != AppView::Changes {
        return Vec::new();
    }
    let target = match (&state.changes, state.change_selection.index()) {
        (LoadState::Ready(changes), Some(index)) => {
            changes.get(index).map(|change| DiffTarget::Worktree {
                path: change.path().clone(),
                kind: change.kind().into(),
            })
        }
        _ => None,
    };
    target
        .map(|target| state.request_diff(target))
        .unwrap_or_default()
}

fn selected_commit(state: &AppState) -> Option<&CommitSummary> {
    match (&state.commits, state.commit_selection.index()) {
        (LoadState::Ready(commits), Some(index)) => commits.get(index),
        _ => None,
    }
}

fn selected_commit_context(state: &mut AppState) -> Vec<GitEffect> {
    if !state.view.uses_commit_history() {
        state.files = LoadState::Idle;
        state.file_selection.reset(0);
        return Vec::new();
    }
    let Some(commit) = selected_commit(state).cloned() else {
        state.files = LoadState::Ready(Vec::new());
        state.diff.content = LoadState::Idle;
        state.message.commit = None;
        state.message.content = LoadState::Idle;
        return Vec::new();
    };
    let request_id = state.request_id();
    state.files = LoadState::Loading { request_id };
    state.file_selection.reset(0);
    state.diff.target = None;
    state.diff.content = LoadState::Idle;
    let mut effects = vec![GitEffect::LoadFiles {
        request_id,
        commit: commit.id().clone(),
        baseline: commit.baseline(),
    }];
    if state.view == AppView::History && state.history_panel == HistoryPanel::Tree {
        effects.extend(reset_and_load_tree(state, &commit));
    }
    if matches!(
        state.view,
        AppView::History | AppView::CommitDetails | AppView::GraphDetails
    ) {
        effects.extend(request_message(state, commit.id().clone()));
    }
    effects
}

fn selected_file_diff(state: &mut AppState) -> Vec<GitEffect> {
    if !state.view.uses_commit_history() {
        return Vec::new();
    }
    let path = match (&state.files, state.file_selection.index()) {
        (LoadState::Ready(files), Some(index)) => files.get(index).map(|file| file.path().clone()),
        _ => None,
    };
    let commit = selected_commit(state).cloned();
    match (commit, path) {
        (Some(commit), Some(path)) => state.request_diff(DiffTarget::Commit {
            commit: commit.id().clone(),
            baseline: commit.baseline(),
            path,
        }),
        _ => Vec::new(),
    }
}

fn ensure_tree(state: &mut AppState) -> Vec<GitEffect> {
    let Some(commit) = selected_commit(state).cloned() else {
        return Vec::new();
    };
    if state.tree.commit.as_ref() == Some(commit.id())
        && !matches!(state.tree.visible, LoadState::Idle)
    {
        Vec::new()
    } else {
        reset_and_load_tree(state, &commit)
    }
}

fn reset_and_load_tree(state: &mut AppState, commit: &CommitSummary) -> Vec<GitEffect> {
    let request_id = state.request_id();
    state.tree.commit = Some(commit.id().clone());
    state.tree.visible = LoadState::Loading { request_id };
    state.tree.selection.reset(0);
    state.tree.children.clear();
    state.tree.pending = Some(request_id);
    vec![GitEffect::LoadTree {
        request_id,
        commit: commit.id().clone(),
        treeish: commit.id().clone(),
        parent: None,
    }]
}

fn activate_tree(state: &mut AppState) -> Vec<GitEffect> {
    if state.view != AppView::History
        || state.history_panel != HistoryPanel::Tree
        || state.focus != FocusedPane::Secondary
    {
        return Vec::new();
    }
    let Some(index) = state.tree.selection.index() else {
        return Vec::new();
    };
    let selected = match &state.tree.visible {
        LoadState::Ready(visible) => visible.get(index).cloned(),
        _ => None,
    };
    let Some(selected) = selected else {
        return Vec::new();
    };
    if selected.entry().kind() != TreeKind::Directory {
        let Some(commit) = selected_commit(state).cloned() else {
            return Vec::new();
        };
        let effects = state.request_diff(DiffTarget::Commit {
            commit: commit.id().clone(),
            baseline: commit.baseline(),
            path: selected.path().clone(),
        });
        open_diff_overlay(state);
        return effects;
    }
    if selected.expanded() {
        collapse_tree(state, index);
        return Vec::new();
    }
    if let Some(children) = state
        .tree
        .children
        .get(selected.entry().object_id())
        .cloned()
    {
        insert_children(state, index, &selected, children);
        return Vec::new();
    }
    let Some(commit) = selected_commit(state).map(|summary| summary.id().clone()) else {
        return Vec::new();
    };
    let request_id = state.request_id();
    state.tree.pending = Some(request_id);
    vec![GitEffect::LoadTree {
        request_id,
        commit,
        treeish: selected.entry().object_id().clone(),
        parent: Some(selected),
    }]
}

fn collapse_tree(state: &mut AppState, index: usize) {
    let LoadState::Ready(visible) = &mut state.tree.visible else {
        return;
    };
    let Some(depth) = visible.get(index).map(VisibleTreeEntry::depth) else {
        return;
    };
    if let Some(parent) = visible.get_mut(index) {
        parent.collapse();
    }
    let end = visible[index + 1..]
        .iter()
        .position(|entry| entry.depth() <= depth)
        .map_or(visible.len(), |offset| index + 1 + offset);
    visible.drain(index + 1..end);
    state.tree.selection.clamp(visible.len());
}

fn insert_children(
    state: &mut AppState,
    index: usize,
    parent: &VisibleTreeEntry,
    children: Vec<crate::domain::TreeEntry>,
) {
    let LoadState::Ready(visible) = &mut state.tree.visible else {
        return;
    };
    if let Some(parent_entry) = visible.get_mut(index) {
        parent_entry.expand();
    }
    let additions = children.into_iter().map(|entry| {
        let path = parent.path().join(entry.name());
        VisibleTreeEntry::new(entry, path, parent.depth().saturating_add(1))
    });
    visible.splice(index + 1..index + 1, additions);
}

fn tree_loaded(
    state: &mut AppState,
    parent: Option<VisibleTreeEntry>,
    result: Result<Vec<crate::domain::TreeEntry>, crate::git::GitError>,
) -> Vec<GitEffect> {
    match (parent, result) {
        (None, Ok(entries)) => {
            let visible = entries
                .into_iter()
                .map(|entry| {
                    let path = entry.name().clone();
                    VisibleTreeEntry::new(entry, path, 0)
                })
                .collect::<Vec<_>>();
            state.tree.selection.reset(visible.len());
            state.tree.visible = LoadState::Ready(visible);
        }
        (Some(parent), Ok(entries)) => {
            state
                .tree
                .children
                .insert(parent.entry().object_id().clone(), entries.clone());
            let index = match &state.tree.visible {
                LoadState::Ready(visible) => visible.iter().position(|entry| {
                    entry.path() == parent.path()
                        && entry.entry().object_id() == parent.entry().object_id()
                }),
                _ => None,
            };
            if let Some(index) = index {
                insert_children(state, index, &parent, entries);
            }
        }
        (_, Err(error)) => {
            if matches!(state.tree.visible, LoadState::Loading { .. }) {
                state.tree.visible = LoadState::Failed(ErrorNotice::new(error.to_string()));
            } else {
                state.notice = Some(ErrorNotice::new(error.to_string()));
            }
        }
    }
    Vec::new()
}
