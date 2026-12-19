use std::num::NonZeroUsize;
use std::path::PathBuf;

use super::{apply_action, apply_event};
use crate::app::{
    Action, AppState, AppView, Event, FocusedPane, GitEffect, HistoryContinuation, HistoryPanel,
    LoadState, Overlay, RepositorySearchKind, SearchDirection, VimMotion, VimMotionKind,
};
use crate::domain::{
    ChangeKind, ChangedFile, CommitMessage, CommitPage, CommitSummary, DiffDocument, DiffLine,
    DiffLineKind, DiffTarget, FileDocument, GitTreeMode, LineNumber, ObjectId, RepoPath,
    RepositoryRoot, SearchHit, SourcePosition, TreeEntry, WorktreeChange,
};

fn state() -> AppState {
    let root =
        RepositoryRoot::new(PathBuf::from("/tmp/repo")).unwrap_or_else(|error| panic!("{error}"));
    AppState::new(root, AppView::Changes)
}

fn commit_page(skip: usize, limit: usize) -> CommitPage {
    CommitPage::new(
        skip,
        NonZeroUsize::new(limit).unwrap_or_else(|| panic!("page size must be non-zero")),
    )
}

#[test]
fn quit_reaches_the_application_from_every_overlay() {
    for overlay in [
        Overlay::None,
        Overlay::Help,
        Overlay::CommitMessage,
        Overlay::Diff,
        Overlay::RepositorySearch,
        Overlay::FileContent,
        Overlay::CodeContent,
        Overlay::SemanticTargets,
        Overlay::LspHover,
        Overlay::FullFile,
        Overlay::SymbolContext,
    ] {
        let mut state = state();
        state.overlay = overlay;
        assert!(state.handle_app_action(Action::Quit).is_empty());
        assert!(state.should_quit(), "quit was swallowed by {overlay:?}");
    }
}

#[test]
fn switching_back_to_loaded_changes_restores_the_selected_worktree_diff() {
    let mut state = state();
    let path = RepoPath::from_bytes(b"working.rs".to_vec())
        .unwrap_or_else(|error| panic!("path: {error}"));
    state.changes = LoadState::Ready(vec![WorktreeChange::new(
        path.clone(),
        None,
        ChangeKind::Modified,
    )]);
    state.change_selection.reset(1);
    apply_action(&mut state, Action::ShowHistory);
    let effects = apply_action(&mut state, Action::ShowChanges);
    assert!(
        matches!(effects.as_slice(), [GitEffect::LoadDiff { target: DiffTarget::Worktree { path: selected, .. }, .. }] if selected == &path)
    );
}

#[test]
fn background_history_completion_cannot_replace_the_worktree_diff() {
    let mut state = state();
    let effects = apply_action(&mut state, Action::ShowHistory);
    let GitEffect::LoadCommits {
        request_id,
        page,
        mode,
    } = effects[0]
    else {
        panic!("expected history request");
    };
    state.changes = LoadState::Ready(vec![WorktreeChange::new(
        RepoPath::from_bytes(b"working.rs".to_vec())
            .unwrap_or_else(|error| panic!("path: {error}")),
        None,
        ChangeKind::Modified,
    )]);
    state.change_selection.reset(1);
    apply_action(&mut state, Action::ShowChanges);
    let target = state.diff.target.clone();
    let effects = apply_event(
        &mut state,
        Event::CommitsLoaded {
            request_id,
            page,
            mode,
            result: Ok(vec![commit('a', "history")]),
        },
    );
    assert!(effects.is_empty());
    assert_eq!(state.diff.target, target);
    assert!(matches!(state.commits, LoadState::Ready(_)));
    let effects = apply_action(&mut state, Action::ShowHistory);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, GitEffect::LoadFiles { .. }))
    );
    assert!(state.diff.target.is_none());
}

#[test]
fn background_worktree_completion_cannot_replace_the_history_diff() {
    let mut state = state();
    let effects = state.start();
    let GitEffect::LoadChanges { request_id } = effects[0] else {
        panic!("expected changes request");
    };
    apply_action(&mut state, Action::ShowHistory);
    state.request_diff(DiffTarget::Commit {
        commit: commit('a', "history").id().clone(),
        baseline: crate::domain::CommitBaseline::EmptyTree,
        path: RepoPath::from_bytes(b"historical.rs".to_vec())
            .unwrap_or_else(|error| panic!("path: {error}")),
    });
    let target = state.diff.target.clone();
    let effects = apply_event(
        &mut state,
        Event::ChangesLoaded {
            request_id,
            result: Ok(vec![WorktreeChange::new(
                RepoPath::from_bytes(b"working.rs".to_vec())
                    .unwrap_or_else(|error| panic!("path: {error}")),
                None,
                ChangeKind::Modified,
            )]),
        },
    );
    assert!(effects.is_empty());
    assert_eq!(state.diff.target, target);
}

#[test]
fn background_changed_files_cannot_replace_the_worktree_diff() {
    let mut state = state();
    state.commits = LoadState::Ready(vec![commit('a', "history")]);
    state.commit_selection.reset(1);
    let effects = apply_action(&mut state, Action::ShowHistory);
    let GitEffect::LoadFiles {
        request_id, commit, ..
    } = effects[0].clone()
    else {
        panic!("expected changed-file request");
    };
    state.changes = LoadState::Ready(vec![WorktreeChange::new(
        RepoPath::from_bytes(b"working.rs".to_vec())
            .unwrap_or_else(|error| panic!("path: {error}")),
        None,
        ChangeKind::Modified,
    )]);
    state.change_selection.reset(1);
    apply_action(&mut state, Action::ShowChanges);
    let target = state.diff.target.clone();
    let effects = apply_event(
        &mut state,
        Event::FilesLoaded {
            request_id,
            commit,
            result: Ok(vec![ChangedFile::new(
                RepoPath::from_bytes(b"historical.rs".to_vec())
                    .unwrap_or_else(|error| panic!("path: {error}")),
                None,
                ChangeKind::Modified,
            )]),
        },
    );
    assert!(effects.is_empty());
    assert_eq!(state.diff.target, target);
}

#[test]
fn closing_file_history_restores_the_originating_views_diff() {
    let mut state = state();
    let path = RepoPath::from_bytes(b"working.rs".to_vec())
        .unwrap_or_else(|error| panic!("path: {error}"));
    state.changes = LoadState::Ready(vec![WorktreeChange::new(
        path.clone(),
        None,
        ChangeKind::Modified,
    )]);
    state.change_selection.reset(1);
    state.view = AppView::FileHistory;
    state.file_view.return_view = AppView::Changes;
    let effects = apply_action(&mut state, Action::CloseOverlay);
    assert_eq!(state.view, AppView::Changes);
    assert!(
        matches!(effects.as_slice(), [GitEffect::LoadDiff { target: DiffTarget::Worktree { path: selected, .. }, .. }] if selected == &path)
    );
}

#[test]
fn stale_change_response_is_ignored() {
    let mut state = state();
    let first = state.start();
    let request_id = match &first[0] {
        crate::app::GitEffect::LoadChanges { request_id } => *request_id,
        _ => panic!("expected change request"),
    };
    let _newer = apply_action(&mut state, Action::Refresh);
    let _effects = apply_event(
        &mut state,
        Event::ChangesLoaded {
            request_id,
            result: Ok(vec![WorktreeChange::new(
                RepoPath::from_bytes(b"old".to_vec()).unwrap_or_else(|error| panic!("{error}")),
                None,
                ChangeKind::Modified,
            )]),
        },
    );
    assert!(matches!(state.changes, LoadState::Loading { .. }));
}

#[test]
fn diff_response_for_current_request_is_applied() {
    let mut state = state();
    let target = crate::domain::DiffTarget::Worktree {
        path: RepoPath::from_bytes(b"file".to_vec()).unwrap_or_else(|error| panic!("{error}")),
        kind: crate::domain::WorktreeDiffKind::Tracked,
    };
    let effect = state.request_diff(target);
    let request_id = match &effect[0] {
        crate::app::GitEffect::LoadDiff { request_id, .. } => *request_id,
        _ => panic!("expected diff request"),
    };
    let _effects = apply_event(
        &mut state,
        Event::DiffLoaded {
            request_id,
            result: Ok(DiffDocument::Empty {
                message: "none".to_owned(),
            }),
        },
    );
    assert!(matches!(state.diff.content, LoadState::Ready(_)));
}

#[test]
fn switching_views_while_loading_starts_the_other_resource() {
    let mut state = state();
    let _changes = state.start();
    let effects = apply_action(&mut state, Action::ShowHistory);
    assert!(matches!(state.changes, LoadState::Loading { .. }));
    assert!(matches!(state.commits, LoadState::Loading { .. }));
    assert!(matches!(
        effects.first(),
        Some(crate::app::GitEffect::LoadCommits { .. })
    ));
}

#[test]
fn refresh_retries_after_a_loading_error() {
    let mut state = state();
    let effects = state.start();
    let request_id = match &effects[0] {
        crate::app::GitEffect::LoadChanges { request_id } => *request_id,
        _ => panic!("expected change request"),
    };
    let _none = apply_event(
        &mut state,
        Event::ChangesLoaded {
            request_id,
            result: Err(crate::git::GitError::Unsupported("failed".to_owned())),
        },
    );
    assert!(matches!(state.changes, LoadState::Failed(_)));
    let retry = apply_action(&mut state, Action::Refresh);
    assert!(matches!(state.changes, LoadState::Loading { .. }));
    assert!(matches!(
        retry.first(),
        Some(crate::app::GitEffect::LoadChanges { .. })
    ));
}

#[test]
fn refresh_preserves_the_selected_change_by_path() {
    let mut state = state();
    let first = RepoPath::from_bytes(b"first".to_vec()).unwrap_or_else(|error| panic!("{error}"));
    let selected =
        RepoPath::from_bytes(b"selected".to_vec()).unwrap_or_else(|error| panic!("{error}"));
    state.changes = LoadState::Ready(vec![
        WorktreeChange::new(first.clone(), None, ChangeKind::Modified),
        WorktreeChange::new(selected.clone(), None, ChangeKind::Modified),
    ]);
    state.change_selection.reset_to(2, Some(1));

    let refresh = apply_action(&mut state, Action::Refresh);
    let request_id = match refresh.first() {
        Some(crate::app::GitEffect::LoadChanges { request_id }) => *request_id,
        _ => panic!("expected refresh request"),
    };
    let effects = apply_event(
        &mut state,
        Event::ChangesLoaded {
            request_id,
            result: Ok(vec![
                WorktreeChange::new(selected.clone(), None, ChangeKind::Modified),
                WorktreeChange::new(first, None, ChangeKind::Modified),
            ]),
        },
    );

    assert_eq!(state.change_selection.index(), Some(0));
    assert!(matches!(
        effects.first(),
        Some(crate::app::GitEffect::LoadDiff {
            target: crate::domain::DiffTarget::Worktree { path, .. },
            ..
        }) if path == &selected
    ));
}

#[test]
fn history_refresh_preserves_the_selected_commit_by_id() {
    let mut state = state();
    state.view = AppView::History;
    let first = commit('a', "first");
    let selected = commit('b', "selected");
    state.commits = LoadState::Ready(vec![first.clone(), selected.clone()]);
    state.commit_selection.reset_to(2, Some(1));

    let refresh = apply_action(&mut state, Action::Refresh);
    let request_id = match refresh.first() {
        Some(crate::app::GitEffect::LoadCommits { request_id, .. }) => *request_id,
        _ => panic!("expected history refresh request"),
    };
    let effects = apply_event(
        &mut state,
        Event::CommitsLoaded {
            request_id,
            mode: crate::app::CommitLoadMode::Replace,
            page: commit_page(0, 200),
            result: Ok(vec![selected.clone(), first]),
        },
    );

    assert_eq!(state.commit_selection.index(), Some(0));
    assert!(matches!(
        effects.first(),
        Some(crate::app::GitEffect::LoadFiles { commit, .. }) if commit == selected.id()
    ));
}

#[test]
fn help_overlay_does_not_change_commit_body_scroll() {
    let mut state = state();
    state.message.scroll = 7;
    let _none = apply_action(&mut state, Action::ToggleHelp);
    let _none = apply_action(&mut state, Action::HalfPageDown);
    assert_eq!(state.message.scroll, 7);
    let _none = apply_action(&mut state, Action::CloseOverlay);
    assert_eq!(state.overlay, crate::app::Overlay::None);
}

#[test]
fn focus_moves_across_every_history_and_detail_pane() {
    for view in [AppView::History, AppView::CommitDetails] {
        let mut state = state();
        state.view = view;

        let _none = apply_action(&mut state, Action::FocusRight);
        assert_eq!(state.focus, FocusedPane::Secondary);
        let _none = apply_action(&mut state, Action::FocusRight);
        assert_eq!(state.focus, FocusedPane::Diff);
        let _none = apply_action(&mut state, Action::FocusLeft);
        assert_eq!(state.focus, FocusedPane::Secondary);
        let _none = apply_action(&mut state, Action::FocusLeft);
        assert_eq!(state.focus, FocusedPane::Primary);
    }
}

fn apply_control_key(state: &mut AppState, key: char) -> Option<Action> {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let mut mapper = crate::tui::keymap::KeyMapper::new();
    let context = if state.is_search_input_active() {
        crate::tui::keymap::KeyInputContext::SearchInput
    } else {
        crate::tui::keymap::KeyInputContext::Normal
    };
    let action = mapper.map(
        KeyEvent::new(KeyCode::Char(key), KeyModifiers::CONTROL),
        context,
    );
    if let Some(action) = action {
        assert!(apply_action(state, action).is_empty());
    }
    action
}

#[test]
fn standalone_control_keys_follow_every_existing_pane_topology_and_edge() {
    let cases = [
        (
            AppView::Changes,
            FocusedPane::Primary,
            FocusedPane::Primary,
            FocusedPane::Diff,
        ),
        (
            AppView::Changes,
            FocusedPane::Diff,
            FocusedPane::Primary,
            FocusedPane::Diff,
        ),
        (
            AppView::History,
            FocusedPane::Primary,
            FocusedPane::Primary,
            FocusedPane::Secondary,
        ),
        (
            AppView::History,
            FocusedPane::Secondary,
            FocusedPane::Primary,
            FocusedPane::Diff,
        ),
        (
            AppView::History,
            FocusedPane::Diff,
            FocusedPane::Secondary,
            FocusedPane::Diff,
        ),
        (
            AppView::CommitDetails,
            FocusedPane::Primary,
            FocusedPane::Primary,
            FocusedPane::Secondary,
        ),
        (
            AppView::CommitDetails,
            FocusedPane::Secondary,
            FocusedPane::Primary,
            FocusedPane::Diff,
        ),
        (
            AppView::CommitDetails,
            FocusedPane::Diff,
            FocusedPane::Secondary,
            FocusedPane::Diff,
        ),
        (
            AppView::Graph,
            FocusedPane::Primary,
            FocusedPane::Primary,
            FocusedPane::Primary,
        ),
        (
            AppView::GraphDetails,
            FocusedPane::Secondary,
            FocusedPane::Secondary,
            FocusedPane::Diff,
        ),
        (
            AppView::GraphDetails,
            FocusedPane::Diff,
            FocusedPane::Secondary,
            FocusedPane::Diff,
        ),
        (
            AppView::FileHistory,
            FocusedPane::Primary,
            FocusedPane::Primary,
            FocusedPane::Diff,
        ),
        (
            AppView::FileHistory,
            FocusedPane::Diff,
            FocusedPane::Primary,
            FocusedPane::Diff,
        ),
        (
            AppView::Code,
            FocusedPane::Primary,
            FocusedPane::Primary,
            FocusedPane::Diff,
        ),
        (
            AppView::Code,
            FocusedPane::Diff,
            FocusedPane::Primary,
            FocusedPane::Diff,
        ),
    ];
    for (view, start, previous, next) in cases {
        for (key, expected) in [('h', previous), ('k', previous), ('j', next), ('l', next)] {
            let mut state = state();
            state.view = view;
            state.focus = start;
            assert!(matches!(
                apply_control_key(&mut state, key),
                Some(Action::FocusLeft | Action::FocusRight)
            ));
            assert_eq!(state.focus, expected, "{view:?}/{start:?}/Ctrl-{key}");
        }
    }

    for width in [80, 109, 110, 140] {
        for (key, start, expected) in [
            ('h', FocusedPane::Diff, FocusedPane::Primary),
            ('k', FocusedPane::Diff, FocusedPane::Primary),
            ('j', FocusedPane::Primary, FocusedPane::Diff),
            ('l', FocusedPane::Primary, FocusedPane::Diff),
        ] {
            let mut state = state();
            state.set_terminal_size(width, 24);
            state.focus = start;
            let _action = apply_control_key(&mut state, key);
            assert_eq!(state.focus, expected, "Changes {width} columns/Ctrl-{key}");
        }
    }
}

#[test]
fn standalone_control_keys_respect_search_and_single_overlay_boundaries() {
    for overlay in [
        Overlay::Help,
        Overlay::Diff,
        Overlay::CommitMessage,
        Overlay::FileContent,
        Overlay::CodeContent,
        Overlay::LspHover,
        Overlay::SemanticTargets,
    ] {
        for key in ['h', 'j', 'k', 'l'] {
            let mut state = state();
            state.view = AppView::History;
            state.focus = FocusedPane::Secondary;
            state.overlay = overlay;
            let _action = apply_control_key(&mut state, key);
            assert_eq!(state.overlay, overlay, "{overlay:?}/Ctrl-{key}");
            assert_eq!(
                state.focus,
                FocusedPane::Secondary,
                "{overlay:?}/Ctrl-{key} changed the underlying focus"
            );
        }
    }

    for (key, expected_action, expected_focus) in [
        ('h', None, FocusedPane::Diff),
        ('l', None, FocusedPane::Diff),
        ('k', Some(Action::FocusLeft), FocusedPane::Primary),
        ('j', Some(Action::FocusRight), FocusedPane::Diff),
    ] {
        let mut state = searchable_code(&["needle"]);
        let _none = apply_action(&mut state, Action::StartSearch(SearchDirection::Forward));
        assert!(state.is_search_input_active());
        assert_eq!(apply_control_key(&mut state, key), expected_action);
        assert_eq!(state.focus, expected_focus, "document search/Ctrl-{key}");
        assert_eq!(
            state.is_search_input_active(),
            matches!(key, 'h' | 'l'),
            "document search/Ctrl-{key} must preserve its existing input contract"
        );
    }

    for (key, results_focused) in [('h', false), ('k', false), ('j', true), ('l', false)] {
        let mut state = state();
        crate::app::repository_search::open(&mut state, RepositorySearchKind::Files);
        let _effects = apply_action(&mut state, Action::InsertSearch('R'));
        assert_eq!(state.repository_search.prompt.as_deref(), Some("R"));
        let _action = apply_control_key(&mut state, key);
        assert_eq!(
            state.repository_search.prompt.is_none(),
            results_focused,
            "repository Search/Ctrl-{key}"
        );
        assert_eq!(state.repository_search.query, "R");
    }

    for (key, search_focused) in [('h', true), ('k', true), ('j', false), ('l', false)] {
        let mut state = state();
        crate::app::repository_search::open(&mut state, RepositorySearchKind::Files);
        state.repository_search.query = "kept query".to_owned();
        state.repository_search.prompt = None;
        let _action = apply_control_key(&mut state, key);
        assert_eq!(
            state.repository_search.prompt.as_deref(),
            search_focused.then_some("kept query"),
            "repository Results/Ctrl-{key}"
        );
    }
}

#[test]
fn history_loads_selected_messages_and_ignores_stale_completions() {
    let mut state = state();
    let first = commit('a', "first");
    let second = commit('b', "second");
    let effects = apply_action(&mut state, Action::ShowHistory);
    let request_id = match effects[0] {
        GitEffect::LoadCommits { request_id, .. } => request_id,
        _ => panic!("expected history request"),
    };
    let effects = apply_event(
        &mut state,
        Event::CommitsLoaded {
            request_id,
            mode: crate::app::CommitLoadMode::Replace,
            page: commit_page(0, 200),
            result: Ok(vec![first.clone(), second.clone()]),
        },
    );
    assert!(effects.iter().any(|effect| matches!(effect,
        GitEffect::LoadMessage { commit, .. } if commit == first.id())));
    assert_eq!(state.history_preview, crate::app::HistoryPreview::Message);
    let first_request = state
        .message
        .content
        .loading_request()
        .unwrap_or_else(|| panic!("message loading"));
    let effects = apply_action(&mut state, Action::MoveDown);
    assert!(effects.iter().any(|effect| matches!(effect,
        GitEffect::LoadMessage { commit, .. } if commit == second.id())));
    let second_request = state
        .message
        .content
        .loading_request()
        .unwrap_or_else(|| panic!("message loading"));
    apply_event(
        &mut state,
        Event::MessageLoaded {
            request_id: first_request,
            commit: first.id().clone(),
            result: Ok(CommitMessage::new("stale message".to_owned())),
        },
    );
    assert_eq!(
        state.message.content.loading_request(),
        Some(second_request)
    );
    apply_event(
        &mut state,
        Event::MessageLoaded {
            request_id: second_request,
            commit: second.id().clone(),
            result: Ok(CommitMessage::new("second\n\ncomplete body".to_owned())),
        },
    );
    assert!(
        matches!(&state.message.content, LoadState::Ready(message) if message.as_str().contains("complete body"))
    );
    // Empty history must not leave the previous commit's message visible.
    let effects = apply_action(&mut state, Action::Refresh);
    let request_id = match effects[0] {
        GitEffect::LoadCommits { request_id, .. } => request_id,
        _ => panic!("expected history refresh"),
    };
    apply_event(
        &mut state,
        Event::CommitsLoaded {
            request_id,
            mode: crate::app::CommitLoadMode::Replace,
            page: commit_page(0, 200),
            result: Ok(Vec::new()),
        },
    );
    assert!(matches!(state.message.content, LoadState::Idle));
}

#[test]
fn history_message_keys_navigate_search_and_toggle_without_touching_diff() {
    let mut state = state();
    state.view = AppView::History;
    let selected = commit('a', "subject");
    state.commits = LoadState::Ready(vec![selected.clone()]);
    state.commit_selection.reset(1);
    state.message.commit = Some(selected.id().clone());
    state.message.content = LoadState::Ready(CommitMessage::new(
        "subject\n\n  body needle\nlast line".to_owned(),
    ));
    state.diff.vertical = 17;
    state.diff.horizontal = 9;
    let mut mapper = crate::tui::keymap::KeyMapper::new();
    assert_eq!(apply_control_key(&mut state, 'l'), Some(Action::FocusRight));
    assert_eq!(state.focus, FocusedPane::Secondary);
    assert_eq!(state.history_preview, crate::app::HistoryPreview::Message);
    apply_control_key(&mut state, 'j');
    assert!(state.history_message_focused());
    search_keys(&mut state, &mut mapper, "j\n");
    assert_eq!(state.message.scroll, 2);
    assert_eq!(state.message.byte_column, 2);
    search_keys(&mut state, &mut mapper, "/needle\n");
    assert_eq!(state.message.scroll, 2);
    assert_eq!(state.message.byte_column, 7);
    search_keys(&mut state, &mut mapper, "G");
    assert_eq!(state.message.scroll, 3);
    assert_eq!(state.diff.vertical, 17);
    assert_eq!(state.diff.horizontal, 9);
    search_keys(&mut state, &mut mapper, " m");
    assert_eq!(state.history_preview, crate::app::HistoryPreview::Diff);
    assert_eq!(state.overlay, Overlay::None);
    assert!(state.search.query().is_empty());
    search_keys(&mut state, &mut mapper, " m");
    assert!(state.history_message_focused());
    apply_control_key(&mut state, 'k');
    apply_control_key(&mut state, 'h');
    assert_eq!(state.focus, FocusedPane::Primary);
    search_keys(&mut state, &mut mapper, "\n");
    assert_eq!(state.focus, FocusedPane::Secondary);
    assert_eq!(state.history_preview, crate::app::HistoryPreview::Diff);
    apply_control_key(&mut state, 'k');
    assert_eq!(state.focus, FocusedPane::Primary);
    assert_eq!(state.history_preview, crate::app::HistoryPreview::Message);
    assert_eq!(state.message.scroll, 3);
    apply_control_key(&mut state, 'l');
    assert_eq!(state.focus, FocusedPane::Secondary);
    assert_eq!(state.history_preview, crate::app::HistoryPreview::Message);
}

#[test]
fn returning_to_commits_restores_message_only_when_focus_moves_back() {
    for action in [
        Action::FocusLeft,
        Action::MoveCursorLeft,
        Action::VimMotion(VimMotion::new(VimMotionKind::Left)),
    ] {
        let mut state = state();
        state.view = AppView::History;
        apply_action(&mut state, Action::Activate);
        assert_eq!(state.history_preview, crate::app::HistoryPreview::Diff);

        apply_action(&mut state, Action::FocusRight);
        apply_action(&mut state, Action::FocusLeft);
        assert_eq!(state.focus, FocusedPane::Secondary);
        assert_eq!(state.history_preview, crate::app::HistoryPreview::Diff);

        apply_action(&mut state, action);
        assert_eq!(state.focus, FocusedPane::Primary);
        assert_eq!(state.history_preview, crate::app::HistoryPreview::Message);

        // A focus command at the top edge preserves an explicitly chosen diff.
        apply_action(&mut state, Action::ToggleMessage);
        apply_action(&mut state, action);
        assert_eq!(state.focus, FocusedPane::Primary);
        assert_eq!(state.history_preview, crate::app::HistoryPreview::Diff);
    }
}

#[test]
fn enter_on_a_history_commit_focuses_changed_files() {
    let mut state = state();
    state.view = AppView::History;
    state.focus = FocusedPane::Primary;
    state.history_panel = HistoryPanel::Tree;

    let effects = apply_action(&mut state, Action::Activate);
    assert!(effects.is_empty());
    assert_eq!(state.history_panel, HistoryPanel::ChangedFiles);
    assert_eq!(state.history_preview, crate::app::HistoryPreview::Diff);
    assert_eq!(state.focus, FocusedPane::Secondary);

    state.view = AppView::CommitDetails;
    state.focus = FocusedPane::Primary;
    let effects = apply_action(&mut state, Action::Activate);
    assert!(effects.is_empty());
    assert_eq!(state.focus, FocusedPane::Diff);
}

#[test]
fn diff_navigation_is_preserved_while_the_diff_loads() {
    let mut state = state();
    let target = DiffTarget::Worktree {
        path: RepoPath::from_bytes(b"pending.txt".to_vec())
            .unwrap_or_else(|error| panic!("{error}")),
        kind: crate::domain::WorktreeDiffKind::Tracked,
    };
    let effects = state.request_diff(target);
    let request_id = match effects.first() {
        Some(GitEffect::LoadDiff { request_id, .. }) => *request_id,
        _ => panic!("expected diff request"),
    };
    state.overlay = Overlay::Diff;

    let _none = apply_action(&mut state, Action::HalfPageDown);
    assert_eq!(state.diff.vertical, 10);
    let _none = apply_action(&mut state, Action::HalfPageUp);
    assert_eq!(state.diff.vertical, 0);
    let _none = apply_action(&mut state, Action::HalfPageDown);
    assert_eq!(state.diff.vertical, 10);

    let _none = apply_event(
        &mut state,
        Event::DiffLoaded {
            request_id,
            result: Ok(DiffDocument::Text {
                lines: (0..30)
                    .map(|index| {
                        DiffLine::new(DiffLineKind::Context, None, None, format!("line {index}"))
                    })
                    .collect(),
                bytes: 210,
            }),
        },
    );
    assert_eq!(state.diff.vertical, 10);
}

#[test]
fn changed_file_opens_a_scrollable_searchable_diff_overlay() {
    let mut state = state();
    state.view = AppView::History;
    state.focus = FocusedPane::Secondary;
    let selected = commit('a', "searchable");
    let path =
        RepoPath::from_bytes(b"src/lib.rs".to_vec()).unwrap_or_else(|error| panic!("{error}"));
    state.commits = LoadState::Ready(vec![selected.clone()]);
    state.commit_selection.reset(1);
    state.files = LoadState::Ready(vec![ChangedFile::new(
        path.clone(),
        None,
        ChangeKind::Modified,
    )]);
    state.file_selection.reset(1);
    state.diff.target = Some(DiffTarget::Commit {
        commit: selected.id().clone(),
        baseline: selected.baseline(),
        path,
    });
    state.diff.content = LoadState::Ready(DiffDocument::Text {
        lines: vec![
            DiffLine::new(DiffLineKind::Context, None, None, "first".to_owned()),
            DiffLine::new(DiffLineKind::Added, None, None, "+search needle".to_owned()),
            DiffLine::new(
                DiffLineKind::Removed,
                None,
                None,
                "-second needle".to_owned(),
            ),
        ],
        bytes: 34,
    });

    let _none = apply_action(&mut state, Action::Activate);
    assert_eq!(state.overlay, Overlay::Diff);

    let _none = apply_action(&mut state, Action::MoveDown);
    assert_eq!(state.diff.vertical, 1);
    let _none = apply_action(&mut state, Action::MoveUp);
    assert_eq!(state.diff.vertical, 0);

    state.diff.vertical = 1;
    state.diff.byte_column = 0;
    let _none = apply_action(
        &mut state,
        Action::VimMotion(VimMotion::new(VimMotionKind::WordForward)),
    );
    assert_eq!(state.diff.vertical, 1);
    assert_eq!(state.diff.byte_column, 1);

    let _none = apply_action(&mut state, Action::StartSearch(SearchDirection::Forward));
    for character in "needle".chars() {
        let _none = apply_action(&mut state, Action::InsertSearch(character));
    }
    let _none = apply_action(&mut state, Action::ConfirmSearch);
    assert_eq!(state.diff.vertical, 1);
    assert_eq!(state.search.match_count(), 2);

    let _none = apply_action(&mut state, Action::NextMatch);
    assert_eq!(state.diff.vertical, 2);
    let _none = apply_action(&mut state, Action::PreviousMatch);
    assert_eq!(state.diff.vertical, 1);

    let _none = apply_action(&mut state, Action::CloseOverlay);
    assert_eq!(state.overlay, Overlay::None);
    assert!(state.search.query().is_empty());
}

#[test]
fn reaching_the_history_page_end_requests_and_appends_the_next_page() {
    let mut state = state();
    state.view = AppView::History;
    state.commits = LoadState::Ready((0..200).map(numbered_commit).collect());
    state.commit_selection.reset_to(200, Some(198));
    state.history_page.continuation = HistoryContinuation::Available;

    let effects = apply_action(&mut state, Action::MoveDown);
    let (request_id, page) = effects
        .iter()
        .find_map(|effect| match effect {
            GitEffect::LoadCommits {
                request_id,
                page,
                mode: crate::app::CommitLoadMode::Append,
            } => Some((*request_id, *page)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("expected next history page request"));
    assert_eq!((page.skip(), page.limit().get()), (200, 200));

    let _none = apply_event(
        &mut state,
        Event::CommitsLoaded {
            request_id,
            mode: crate::app::CommitLoadMode::Append,
            page,
            result: Ok(vec![numbered_commit(200)]),
        },
    );
    assert!(matches!(&state.commits, LoadState::Ready(commits) if commits.len() == 201));
    assert!(!state.history_page.continuation.has_more());
    assert!(state.history_page.loading_more.is_none());
}

#[test]
fn retrying_a_failed_history_page_keeps_the_current_commit_and_preview() {
    let mut state = state();
    state.view = AppView::History;
    state.commits = LoadState::Ready((0..200).map(numbered_commit).collect());
    state.commit_selection.reset_to(200, Some(199));
    state.history_page.continuation = HistoryContinuation::Available;

    let effects = state.handle_action(Action::MoveDown);
    let [
        GitEffect::LoadCommits {
            request_id,
            mode,
            page,
        },
    ] = effects.as_slice()
    else {
        panic!("expected only the next page request");
    };
    assert_eq!(*mode, crate::app::CommitLoadMode::Append);
    assert!(state.handle_action(Action::MoveBottom).is_empty());
    state.handle_event(Event::CommitsLoaded {
        request_id: *request_id,
        mode: *mode,
        page: *page,
        result: Err(crate::git::GitError::TimedOut { operation: "log" }),
    });
    let retry = state.handle_action(Action::VimMotion(VimMotion::new(VimMotionKind::Down)));
    assert!(matches!(
        retry.as_slice(),
        [GitEffect::LoadCommits { request_id: next, page: retried, mode: crate::app::CommitLoadMode::Append }]
        if next != request_id && retried == page
    ));
    assert_eq!(state.commit_selection.index(), Some(199));
}

#[test]
fn tree_expands_collapses_and_selects_a_blob_diff() {
    let mut state = state();
    state.view = AppView::History;
    let selected_commit = commit('a', "tree");
    state.commits = LoadState::Ready(vec![selected_commit.clone()]);
    state.commit_selection.reset(1);

    let root_effects = apply_action(&mut state, Action::ToggleTree);
    assert_eq!(state.history_panel, HistoryPanel::Tree);
    let (root_request, commit_id) = match root_effects.first() {
        Some(GitEffect::LoadTree {
            request_id,
            commit,
            parent: None,
            ..
        }) => (*request_id, commit.clone()),
        _ => panic!("expected root tree request"),
    };
    let directory = tree_entry('b', GitTreeMode::Directory, "dir");
    let _none = apply_event(
        &mut state,
        Event::TreeLoaded {
            request_id: root_request,
            commit: commit_id.clone(),
            parent: None,
            result: Ok(vec![directory.clone()]),
        },
    );
    let _none = apply_action(&mut state, Action::FocusRight);

    let child_effects = apply_action(&mut state, Action::Activate);
    let (child_request, parent) = match child_effects.first() {
        Some(GitEffect::LoadTree {
            request_id,
            parent: Some(parent),
            ..
        }) => (*request_id, parent.clone()),
        _ => panic!("expected child tree request"),
    };
    let file = tree_entry('c', GitTreeMode::RegularFile, "file.txt");
    let _none = apply_event(
        &mut state,
        Event::TreeLoaded {
            request_id: child_request,
            commit: commit_id,
            parent: Some(parent),
            result: Ok(vec![file]),
        },
    );
    assert!(matches!(
        &state.tree.visible,
        LoadState::Ready(entries) if entries.len() == 2 && entries[0].expanded()
    ));

    let _none = apply_action(&mut state, Action::Activate);
    assert!(matches!(&state.tree.visible, LoadState::Ready(entries) if entries.len() == 1));
    let cached = apply_action(&mut state, Action::Activate);
    assert!(cached.is_empty());
    assert!(matches!(&state.tree.visible, LoadState::Ready(entries) if entries.len() == 2));
    let _none = apply_action(&mut state, Action::MoveDown);
    let diff = apply_action(&mut state, Action::Activate);
    assert!(matches!(
        diff.first(),
        Some(GitEffect::LoadDiff {
            target: crate::domain::DiffTarget::Commit { path, .. },
            ..
        }) if path.display() == "dir/file.txt"
    ));
    assert_eq!(state.overlay, Overlay::Diff);
}

#[test]
fn commit_message_overlay_retries_errors_and_scrolls_the_full_message() {
    let mut state = state();
    state.view = AppView::Graph;
    let selected = commit('a', "message");
    state.commits = LoadState::Ready(vec![selected.clone()]);
    state.commit_selection.reset(1);

    let first = apply_action(&mut state, Action::ToggleMessage);
    assert_eq!(state.overlay, Overlay::CommitMessage);
    let first_request = match first.first() {
        Some(GitEffect::LoadMessage { request_id, .. }) => *request_id,
        _ => panic!("expected message request"),
    };
    let _none = apply_event(
        &mut state,
        Event::MessageLoaded {
            request_id: first_request,
            commit: selected.id().clone(),
            result: Err(crate::git::GitError::Unsupported(
                "message failed".to_owned(),
            )),
        },
    );
    assert!(matches!(state.message.content, LoadState::Failed(_)));
    let _closed = apply_action(&mut state, Action::ToggleMessage);
    assert_eq!(state.overlay, Overlay::None);

    let retry = apply_action(&mut state, Action::ToggleMessage);
    let retry_request = match retry.first() {
        Some(GitEffect::LoadMessage { request_id, .. }) => *request_id,
        _ => panic!("expected message retry"),
    };
    let _none = apply_event(
        &mut state,
        Event::MessageLoaded {
            request_id: retry_request,
            commit: selected.id().clone(),
            result: Ok(CommitMessage::new(
                "message\n\nbody one\nbody two\nbody three\n".to_owned(),
            )),
        },
    );
    let _none = apply_action(&mut state, Action::HalfPageDown);
    assert_eq!(state.message.scroll, 4);
    assert!(matches!(state.message.content, LoadState::Ready(_)));

    let _closed = apply_action(&mut state, Action::ToggleMessage);
    assert_eq!(state.overlay, Overlay::None);
}

#[test]
fn commit_body_view_keeps_the_commit_list_interactive() {
    let mut state = state();
    state.view = AppView::History;
    let first = commit('a', "first");
    let second = commit('b', "second");
    state.commits = LoadState::Ready(vec![first.clone(), second.clone()]);
    state.commit_selection.reset(2);

    let open = apply_action(&mut state, Action::ToggleDetails);
    assert_eq!(state.view, AppView::CommitDetails);
    let message_request = match open.first() {
        Some(GitEffect::LoadMessage { request_id, commit }) if commit == first.id() => *request_id,
        _ => panic!("expected first commit message request"),
    };
    let _none = apply_event(
        &mut state,
        Event::MessageLoaded {
            request_id: message_request,
            commit: first.id().clone(),
            result: Ok(CommitMessage::new(
                "first\n\nbody one\nbody two\nbody three\n".to_owned(),
            )),
        },
    );

    let _none = apply_action(&mut state, Action::FocusRight);
    let _none = apply_action(&mut state, Action::MoveDown);
    assert_eq!(state.message.scroll, 1);
    let _none = apply_action(&mut state, Action::FocusLeft);
    let effects = apply_action(&mut state, Action::MoveDown);
    assert_eq!(state.commit_selection.index(), Some(1));
    assert_eq!(state.message.scroll, 0);
    assert!(effects.iter().any(
        |effect| matches!(effect, GitEffect::LoadFiles { commit, .. } if commit == second.id())
    ));
    assert!(effects.iter().any(
        |effect| matches!(effect, GitEffect::LoadMessage { commit, .. } if commit == second.id())
    ));

    state.history_panel = HistoryPanel::Tree;
    state.tree.commit = Some(first.id().clone());
    let close = apply_action(&mut state, Action::ToggleDetails);
    assert_eq!(state.view, AppView::History);
    assert!(close.iter().any(
        |effect| matches!(effect, GitEffect::LoadTree { commit, .. } if commit == second.id())
    ));
}

#[test]
fn commit_body_view_changed_file_opens_a_diff() {
    let mut state = state();
    state.view = AppView::CommitDetails;
    state.focus = FocusedPane::Diff;
    let selected = commit('a', "details");
    let path =
        RepoPath::from_bytes(b"src/lib.rs".to_vec()).unwrap_or_else(|error| panic!("{error}"));
    state.commits = LoadState::Ready(vec![selected.clone()]);
    state.commit_selection.reset(1);
    state.files = LoadState::Ready(vec![ChangedFile::new(
        path.clone(),
        None,
        ChangeKind::Modified,
    )]);
    state.file_selection.reset(1);
    state.diff.target = Some(DiffTarget::Commit {
        commit: selected.id().clone(),
        baseline: selected.baseline(),
        path,
    });

    let _none = apply_action(&mut state, Action::Activate);
    assert_eq!(state.overlay, Overlay::Diff);
}

#[test]
fn close_action_returns_from_commit_details() {
    let mut state = state();
    state.view = AppView::CommitDetails;
    state.focus = FocusedPane::Diff;

    let effects = apply_action(&mut state, Action::CloseOverlay);

    assert!(effects.is_empty());
    assert_eq!(state.view, AppView::History);
    assert_eq!(state.focus, FocusedPane::Primary);
}

#[test]
fn graph_opens_changed_files_and_diff_then_returns_with_escape() {
    let mut state = state();
    state.view = AppView::Graph;
    let selected = commit('a', "graph commit");
    state.commits = LoadState::Ready(vec![selected.clone()]);
    state.commit_selection.reset(1);

    let effects = apply_action(&mut state, Action::Activate);
    assert_eq!(state.view, AppView::GraphDetails);
    assert_eq!(state.focus, FocusedPane::Secondary);
    let files_request = effects
        .iter()
        .find_map(|effect| match effect {
            GitEffect::LoadFiles { request_id, .. } => Some(*request_id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("graph details must request changed files"));
    let path =
        RepoPath::from_bytes(b"src/graph.rs".to_vec()).unwrap_or_else(|error| panic!("{error}"));
    let diff_effects = apply_event(
        &mut state,
        Event::FilesLoaded {
            request_id: files_request,
            commit: selected.id().clone(),
            result: Ok(vec![ChangedFile::new(path, None, ChangeKind::Modified)]),
        },
    );
    assert!(
        diff_effects
            .iter()
            .any(|effect| matches!(effect, GitEffect::LoadDiff { .. }))
    );

    let _none = apply_action(&mut state, Action::Activate);
    assert_eq!(state.overlay, Overlay::Diff);
    let _none = apply_action(&mut state, Action::CloseOverlay);
    assert_eq!(state.overlay, Overlay::None);
    let _none = apply_action(&mut state, Action::CloseOverlay);
    assert_eq!(state.view, AppView::Graph);

    let pending = state.message.content.loading_request();
    assert!(pending.is_some());
    let message = apply_action(&mut state, Action::ToggleMessage);
    assert_eq!(state.overlay, Overlay::CommitMessage);
    assert!(message.is_empty());
    assert_eq!(state.message.content.loading_request(), pending);
}

#[test]
fn global_content_search_opens_current_file_then_history_diff() {
    let mut state = state();
    let _none = apply_action(&mut state, Action::OpenContentSearch);
    assert_eq!(state.overlay, Overlay::RepositorySearch);
    assert_eq!(state.repository_search.kind, RepositorySearchKind::Content);
    let first_search = apply_action(&mut state, Action::InsertSearch('n'));
    let first_request = match first_search.first() {
        Some(GitEffect::SearchContent { request_id, query }) => {
            assert_eq!(query, "n");
            *request_id
        }
        other => panic!("unexpected first live-search effect: {other:?}"),
    };
    for character in "eedle".chars() {
        let _live_search = apply_action(&mut state, Action::InsertSearch(character));
    }
    let delete_search = apply_action(&mut state, Action::DeleteSearch);
    assert!(matches!(
        delete_search.first(),
        Some(GitEffect::SearchContent { query, .. }) if query == "needl"
    ));
    let latest_search = apply_action(&mut state, Action::InsertSearch('e'));
    let search_request = match latest_search.first() {
        Some(GitEffect::SearchContent { request_id, query }) => {
            assert_eq!(query, "needle");
            *request_id
        }
        other => panic!("unexpected latest live-search effect: {other:?}"),
    };
    let path =
        RepoPath::from_bytes(b"src/search.rs".to_vec()).unwrap_or_else(|error| panic!("{error}"));
    let _ignored = apply_event(
        &mut state,
        Event::RepositorySearchLoaded {
            request_id: first_request,
            result: Ok(vec![SearchHit::content(
                path.clone(),
                LineNumber::new(1).unwrap_or_else(|| panic!("fixture line must be nonzero")),
                "old result".to_owned(),
            )]),
        },
    );
    assert_eq!(
        state.repository_search.results.loading_request(),
        Some(search_request),
        "a result from an earlier query must not replace the live search"
    );
    let confirm = apply_action(&mut state, Action::ConfirmSearch);
    assert!(confirm.is_empty());
    assert!(state.repository_search.prompt.is_none());
    let _none = apply_event(
        &mut state,
        Event::RepositorySearchLoaded {
            request_id: search_request,
            result: Ok(vec![SearchHit::content(
                path.clone(),
                LineNumber::new(2).unwrap_or_else(|| panic!("fixture line must be nonzero")),
                "needle".to_owned(),
            )]),
        },
    );
    let file_effects = apply_action(&mut state, Action::Activate);
    assert_eq!(state.view, AppView::FileHistory);
    assert_eq!(state.overlay, Overlay::None);
    assert_eq!(state.file_view.vertical, 1);

    let history_request = file_effects
        .iter()
        .find_map(|effect| match effect {
            GitEffect::LoadFileHistory { request_id, .. } => Some(*request_id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("file history must load"));
    let content_request = file_effects
        .iter()
        .find_map(|effect| match effect {
            GitEffect::LoadFileContent { request_id, .. } => Some(*request_id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("file content must load"));
    let first = commit('a', "newer");
    let second = commit('b', "older");
    let _none = apply_event(
        &mut state,
        Event::FileHistoryLoaded {
            request_id: history_request,
            path: path.clone(),
            result: Ok(vec![first, second.clone()]),
        },
    );
    let _none = apply_event(
        &mut state,
        Event::FileContentLoaded {
            request_id: content_request,
            path,
            result: Ok(FileDocument::exact_text("one\nneedle")),
        },
    );
    assert_eq!(
        state.file_view.mode,
        crate::app::model::FileViewMode::CurrentContent
    );
    let _none = apply_action(&mut state, Action::Activate);
    assert_eq!(state.overlay, Overlay::FileContent);
    let _none = apply_action(&mut state, Action::CloseOverlay);

    let diff = apply_action(&mut state, Action::MoveDown);
    assert_eq!(
        state.file_view.mode,
        crate::app::model::FileViewMode::HistoryDiff
    );
    assert!(diff.iter().any(|effect| {
        matches!(
            effect,
            GitEffect::LoadDiff {
                target: DiffTarget::Commit { commit, .. },
                ..
            } if commit == second.id()
        )
    }));
    let _none = apply_action(&mut state, Action::Activate);
    assert_eq!(state.overlay, Overlay::Diff);
    let _none = apply_action(&mut state, Action::CloseOverlay);
    let _none = apply_action(&mut state, Action::CloseOverlay);
    assert_eq!(state.view, AppView::Changes);
}

#[test]
fn repository_search_can_return_to_the_prompt_and_search_again() {
    let mut state = state();
    let _none = apply_action(&mut state, Action::OpenFileSearch);
    let initial = apply_action(&mut state, Action::InsertSearch('R'));
    assert!(matches!(
        initial.first(),
        Some(GitEffect::SearchFiles { query, .. }) if query == "R"
    ));

    let focus_results = apply_action(&mut state, Action::FocusRight);
    assert!(focus_results.is_empty());
    assert!(state.repository_search.prompt.is_none());

    let focus_search = apply_action(&mut state, Action::FocusLeft);
    assert!(focus_search.is_empty());
    assert_eq!(state.repository_search.prompt.as_deref(), Some("R"));

    let repeated = apply_action(&mut state, Action::InsertSearch('E'));
    assert!(matches!(
        repeated.first(),
        Some(GitEffect::SearchFiles { query, .. }) if query == "RE"
    ));
    assert_eq!(state.repository_search.query, "RE");

    let confirm = apply_action(&mut state, Action::ConfirmSearch);
    assert!(confirm.is_empty());
    assert!(state.repository_search.prompt.is_none());
}

#[test]
fn code_view_expands_files_opens_full_content_and_keeps_search_in_the_workflow() {
    let mut state = state();
    let tree_effects = apply_action(&mut state, Action::ShowCode);
    assert_eq!(state.view, AppView::Code);
    let tree_request = match tree_effects.first() {
        Some(GitEffect::LoadCodeTree { request_id }) => *request_id,
        other => panic!("expected code-tree request, got {other:?}"),
    };
    let readme = RepoPath::from_bytes(b"README.md".to_vec())
        .unwrap_or_else(|error| panic!("invalid fixture path: {error}"));
    let source = RepoPath::from_bytes(b"src/lib.rs".to_vec())
        .unwrap_or_else(|error| panic!("invalid fixture path: {error}"));
    let preview = apply_event(
        &mut state,
        Event::CodeTreeLoaded {
            request_id: tree_request,
            result: Ok(vec![readme, source.clone()]),
        },
    );
    assert!(preview.is_empty());
    assert!(matches!(
        &state.code_view.visible,
        LoadState::Ready(entries)
            if entries.len() == 2
                && entries[0].path().display() == "src"
                && entries[1].path().display() == "README.md"
    ));

    let _expanded = apply_action(&mut state, Action::Activate);
    assert!(matches!(
        &state.code_view.visible,
        LoadState::Ready(entries) if entries.len() == 3 && entries[0].expanded()
    ));
    let file_effects = apply_action(&mut state, Action::MoveDown);
    let file_request = match file_effects.first() {
        Some(GitEffect::LoadCodeFile { request_id, path }) if path == &source => *request_id,
        other => panic!("expected code-file request, got {other:?}"),
    };
    let _none = apply_event(
        &mut state,
        Event::CodeFileLoaded {
            request_id: file_request,
            path: source,
            result: Ok(FileDocument::exact_text("first\nsearchable code")),
        },
    );
    let _none = apply_action(&mut state, Action::FocusRight);
    let _none = apply_action(&mut state, Action::Activate);
    assert_eq!(state.overlay, Overlay::CodeContent);

    let _none = apply_action(&mut state, Action::StartSearch(SearchDirection::Forward));
    for character in "searchable".chars() {
        let _none = apply_action(&mut state, Action::InsertSearch(character));
    }
    let _none = apply_action(&mut state, Action::ConfirmSearch);
    assert_eq!(state.code_view.cursor.line(), 1);
    assert_eq!(state.semantic_navigation.back_stack.len(), 1);
    assert_eq!(
        state
            .semantic_navigation
            .back_stack
            .back()
            .map(|origin| origin.cursor),
        Some(SourcePosition::new(0, 0))
    );
    let _none = apply_action(&mut state, Action::CloseOverlay);
    assert_eq!(state.overlay, Overlay::None);
    assert_eq!(state.focus, FocusedPane::Diff);
    let _none = apply_action(&mut state, Action::FocusLeft);
    assert_eq!(state.focus, FocusedPane::Primary);
    let _none = apply_action(&mut state, Action::FocusRight);
    assert_eq!(state.focus, FocusedPane::Diff);

    let _none = apply_action(&mut state, Action::OpenContentSearch);
    let search = apply_action(&mut state, Action::InsertSearch('x'));
    let search_request = match search.first() {
        Some(GitEffect::SearchContent { request_id, .. }) => *request_id,
        other => panic!("expected repository search, got {other:?}"),
    };
    let match_path = RepoPath::from_bytes(b"src/lib.rs".to_vec())
        .unwrap_or_else(|error| panic!("invalid fixture path: {error}"));
    let _none = apply_event(
        &mut state,
        Event::RepositorySearchLoaded {
            request_id: search_request,
            result: Ok(vec![SearchHit::content(
                match_path.clone(),
                LineNumber::new(2).unwrap_or_else(|| panic!("fixture line must be nonzero")),
                "x".to_owned(),
            )]),
        },
    );
    let _none = apply_action(&mut state, Action::ConfirmSearch);
    let opened = apply_action(&mut state, Action::Activate);
    assert_eq!(state.view, AppView::Code);
    assert_eq!(state.focus, FocusedPane::Diff);
    assert_eq!(state.code_view.cursor.line(), 1);
    assert!(matches!(
        opened.first(),
        Some(GitEffect::LoadCodeFile { path, .. }) if path == &match_path
    ));
}

fn searchable_code(lines: &[&str]) -> AppState {
    let mut state = state();
    state.view = AppView::Code;
    state.focus = FocusedPane::Diff;
    state.code_view.content = LoadState::Ready(FileDocument::exact_text(lines.join("\n")));
    state
}

fn search_key(state: &mut AppState, mapper: &mut crate::tui::keymap::KeyMapper, key: char) {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let code = match key {
        '\u{1b}' => KeyCode::Esc,
        '\n' => KeyCode::Enter,
        '\u{7f}' => KeyCode::Backspace,
        character => KeyCode::Char(character),
    };
    let context = if state.is_search_input_active() {
        crate::tui::keymap::KeyInputContext::SearchInput
    } else {
        crate::tui::keymap::KeyInputContext::Normal
    };
    if let Some(action) = mapper.map(KeyEvent::new(code, KeyModifiers::NONE), context) {
        assert!(state.handle_app_action(action).is_empty());
    }
}

fn search_keys(state: &mut AppState, mapper: &mut crate::tui::keymap::KeyMapper, keys: &str) {
    for key in keys.chars() {
        search_key(state, mapper, key);
    }
}

#[test]
fn search_backspace_preserves_every_document_context_and_retained_search() {
    for (view, overlay, focus, history_diff) in [
        (AppView::Code, Overlay::None, FocusedPane::Diff, false),
        (
            AppView::Code,
            Overlay::CodeContent,
            FocusedPane::Primary,
            false,
        ),
        (AppView::Changes, Overlay::None, FocusedPane::Diff, false),
        (AppView::Changes, Overlay::Diff, FocusedPane::Primary, false),
        (
            AppView::Changes,
            Overlay::FullFile,
            FocusedPane::Primary,
            false,
        ),
        (AppView::History, Overlay::None, FocusedPane::Diff, false),
        (
            AppView::GraphDetails,
            Overlay::None,
            FocusedPane::Diff,
            false,
        ),
        (AppView::FileHistory, Overlay::None, FocusedPane::Diff, true),
        (
            AppView::FileHistory,
            Overlay::None,
            FocusedPane::Diff,
            false,
        ),
        (
            AppView::FileHistory,
            Overlay::FileContent,
            FocusedPane::Primary,
            false,
        ),
        (
            AppView::CommitDetails,
            Overlay::None,
            FocusedPane::Secondary,
            false,
        ),
        (
            AppView::History,
            Overlay::CommitMessage,
            FocusedPane::Primary,
            false,
        ),
    ] {
        for previous in [None, Some(true), Some(false)] {
            for direction in [SearchDirection::Forward, SearchDirection::Backward] {
                let lines = ["  cat cat cat with surrounding text"; 60];
                let mut state = searchable_code(&lines);
                state.view = view;
                state.overlay = overlay;
                state.focus = focus;
                state.file_view.mode = if history_diff {
                    crate::app::model::FileViewMode::HistoryDiff
                } else {
                    crate::app::model::FileViewMode::CurrentContent
                };
                state.file_view.content =
                    LoadState::Ready(FileDocument::exact_text(lines.join("\n")));
                state.diff.content = LoadState::Ready(DiffDocument::Text {
                    lines: lines
                        .iter()
                        .map(|line| {
                            DiffLine::new(DiffLineKind::Context, None, None, (*line).to_owned())
                        })
                        .collect(),
                    bytes: lines.join("\n").len(),
                });
                state.message.content = LoadState::Ready(CommitMessage::new(format!(
                    "subject\n\n{}",
                    lines.join("\n")
                )));
                state.full_file.content =
                    LoadState::Ready(FileDocument::exact_text(lines.join("\n")));
                state.set_terminal_size(80, 24);
                let mut mapper = crate::tui::keymap::KeyMapper::new();
                if let Some(visible) = previous {
                    search_keys(
                        &mut state,
                        &mut mapper,
                        &format!("{}cat\n", direction.prompt()),
                    );
                    if !visible {
                        state.search.dismiss_highlights();
                    }
                }
                // Preserve nonzero cursor and both scroll coordinates, even in
                // floats whose underlying focus is the file/commit list.
                state.code_view.cursor = SourcePosition::new(20, 6);
                state.diff.vertical = 20;
                state.diff.byte_column = 6;
                state.file_view.vertical = 20;
                state.file_view.byte_column = 6;
                state.message.scroll = 20;
                state.message.byte_column = 6;
                state.full_file.cursor = SourcePosition::new(20, 6);
                state.code_view.viewport_vertical = 15;
                state.code_view.viewport_horizontal = 2;
                state.diff.viewport_vertical = 15;
                state.diff.horizontal = 2;
                state.file_view.viewport_vertical = 15;
                state.file_view.horizontal = 2;
                state.message.viewport_vertical = 15;
                state.message.horizontal = 2;
                state.full_file.viewport_vertical = 15;
                state.full_file.viewport_horizontal = 2;
                let before = format!("{state:?}");
                for prompt in ['/', '?'] {
                    for input in ["", "a\u{7f}"] {
                        search_keys(&mut state, &mut mapper, &format!("{prompt}{input}\u{7f}"));
                        assert!(!state.is_search_input_active(), "{view:?}/{overlay:?}");
                        assert_eq!(format!("{state:?}"), before, "{view:?}/{overlay:?}");
                    }
                }
                let document = super::navigation::active_text_document(&state)
                    .unwrap_or_else(|| panic!("fixture must be searchable"));
                if previous.is_some() {
                    search_key(&mut state, &mut mapper, 'n');
                    assert_eq!(
                        document.position(&state),
                        SourcePosition::new(
                            20,
                            if direction == SearchDirection::Forward {
                                10
                            } else {
                                2
                            },
                        )
                    );
                    assert!(state.search.has_highlights());
                    search_key(&mut state, &mut mapper, 'N');
                    assert_eq!(document.position(&state), SourcePosition::new(20, 6));
                }
                search_key(&mut state, &mut mapper, 'j');
                assert_eq!(document.position(&state).line(), 21);
                search_key(&mut state, &mut mapper, 'k');
                assert_eq!(document.position(&state).line(), 20);
                search_key(&mut state, &mut mapper, '\u{7f}');
                assert_eq!(document.position(&state).byte_column(), 5);
            }
        }
    }
}

#[test]
fn search_backspace_keeps_replacement_empty_enter_and_custom_keys() {
    let directory = tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"));
    let path = directory.path().join("keymap.conf");
    std::fs::write(&path, "cursor_left_wrap = alt-h\nclose = backspace")
        .unwrap_or_else(|error| panic!("{error}"));
    for custom in [false, true] {
        for prompt in ['/', '?'] {
            let mut state = searchable_code(&["cat dog", "cat dog", "cat dog"]);
            state.overlay = Overlay::CodeContent;
            let mut mapper = if custom {
                crate::tui::keymap::KeyMapper::load(Some(&path))
                    .unwrap_or_else(|error| panic!("{error}"))
            } else {
                crate::tui::keymap::KeyMapper::new()
            };
            search_keys(&mut state, &mut mapper, &format!("{prompt}a\u{7f}cat\n"));
            assert_eq!(state.search.query(), "cat");
            let previous = format!("{:?}", state.search);
            search_keys(&mut state, &mut mapper, "/\u{7f}?\u{7f}");
            assert_eq!(format!("{:?}", state.search), previous);
            assert_eq!(state.overlay, Overlay::CodeContent);
            search_keys(&mut state, &mut mapper, &format!("{prompt}a\u{7f}\n"));
            assert_eq!(state.search.query(), "cat");
            assert_eq!(state.search.direction().prompt(), prompt);
            assert!(!state.is_search_input_active());
            search_keys(&mut state, &mut mapper, "?dog\u{1b}");
            assert_eq!(state.search.query(), "cat");
            assert_eq!(state.overlay, Overlay::CodeContent);
            search_keys(&mut state, &mut mapper, "/dog\n");
            assert_eq!(state.search.query(), "dog");
            if custom {
                search_key(&mut state, &mut mapper, '\u{7f}');
                assert_eq!(state.overlay, Overlay::None);
            }
        }
    }
}

#[test]
fn search_backspace_leaves_repository_search_and_frontmost_screens_in_control() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let mut state = searchable_code(&["cat cat", "cat cat"]);
    let mut mapper = crate::tui::keymap::KeyMapper::new();
    search_keys(&mut state, &mut mapper, "/cat\n");
    let search = format!("{:?}", state.search);
    let cursor = state.code_view.cursor;
    for kind in [RepositorySearchKind::Files, RepositorySearchKind::Content] {
        crate::app::repository_search::open(&mut state, kind);
        let context = if state.is_search_input_active() {
            crate::tui::keymap::KeyInputContext::SearchInput
        } else {
            crate::tui::keymap::KeyInputContext::Normal
        };
        let action = mapper
            .map(
                KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
                context,
            )
            .unwrap_or_else(|| panic!("expected search edit"));
        let effects = state.handle_app_action(action);
        assert!(matches!(effects.as_slice(),
            [crate::app::AppEffect::Git(GitEffect::SearchFiles { query, .. }
                | GitEffect::SearchContent { query, .. })] if query.is_empty()
        ));
        assert_eq!(state.repository_search.prompt.as_deref(), Some(""));
        assert_eq!(state.overlay, Overlay::RepositorySearch);
        assert!(state.is_search_input_active());
        search_key(&mut state, &mut mapper, '\n');
        assert!(state.repository_search.prompt.is_none());
        assert_eq!(state.overlay, Overlay::RepositorySearch);
        assert!(
            mapper
                .map(
                    KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL),
                    crate::tui::keymap::KeyInputContext::Normal,
                )
                .is_none()
        );
        search_key(&mut state, &mut mapper, 'k');
        assert_eq!(state.repository_search.prompt.as_deref(), Some(""));
        search_key(&mut state, &mut mapper, '\u{1b}');
        assert_eq!(state.overlay, Overlay::None);
        assert_eq!(format!("{:?}", state.search), search);
    }
    for overlay in [Overlay::Help, Overlay::LspHover, Overlay::SemanticTargets] {
        state.overlay = overlay;
        search_key(&mut state, &mut mapper, '\u{7f}');
        assert_eq!(state.overlay, overlay);
        assert_eq!(state.code_view.cursor, cursor);
        assert_eq!(format!("{:?}", state.search), search);
    }
}

#[test]
fn search_escape_preserves_position_and_resumes_in_panes_and_floats() {
    for code in [false, true] {
        for float in [false, true] {
            for (prompt, direction) in [
                ('/', SearchDirection::Forward),
                ('?', SearchDirection::Backward),
            ] {
                let mut state = searchable_code(&["cat cat", "cat cat", "cat cat"]);
                if !code {
                    state.view = AppView::GraphDetails;
                    state.diff.content = LoadState::Ready(DiffDocument::Text {
                        lines: (0..3)
                            .map(|_| {
                                DiffLine::new(
                                    DiffLineKind::Context,
                                    None,
                                    None,
                                    "cat cat".to_owned(),
                                )
                            })
                            .collect(),
                        bytes: 21,
                    });
                }
                state.overlay = match (code, float) {
                    (true, true) => Overlay::CodeContent,
                    (false, true) => Overlay::Diff,
                    _ => Overlay::None,
                };
                let mut mapper = crate::tui::keymap::KeyMapper::new();
                search_keys(&mut state, &mut mapper, &format!("{prompt}cat\n"));
                assert_eq!(state.search.direction(), direction);
                assert_eq!(state.search.match_count(), 6);
                // Non-default viewport coordinates must survive dismissal exactly.
                state.code_view.viewport_vertical = 1;
                state.code_view.viewport_horizontal = 4;
                state.diff.viewport_vertical = 1;
                state.diff.horizontal = 4;
                let before = (
                    state.view,
                    state.overlay,
                    state.focus,
                    state.code_view.cursor,
                    state.code_view.viewport_vertical,
                    state.code_view.viewport_horizontal,
                    state.diff.vertical,
                    state.diff.byte_column,
                    state.diff.viewport_vertical,
                    state.diff.horizontal,
                );
                let ordinal = state.search.current_ordinal();
                search_key(&mut state, &mut mapper, '\u{1b}');
                assert!(!state.search.has_highlights());
                assert_eq!(
                    before,
                    (
                        state.view,
                        state.overlay,
                        state.focus,
                        state.code_view.cursor,
                        state.code_view.viewport_vertical,
                        state.code_view.viewport_horizontal,
                        state.diff.vertical,
                        state.diff.byte_column,
                        state.diff.viewport_vertical,
                        state.diff.horizontal
                    )
                );
                assert_eq!(state.search.query(), "cat");
                assert_eq!(state.search.direction(), direction);
                assert_eq!(state.search.current_ordinal(), ordinal);
                // Six hits: a counted repeat wraps to the same hit, then N
                // goes in the opposite direction without changing the query direction.
                search_keys(&mut state, &mut mapper, "6n");
                assert!(state.search.has_highlights());
                assert_eq!(state.search.current_ordinal(), ordinal);
                search_keys(&mut state, &mut mapper, "\u{1b}N");
                assert!(state.search.has_highlights());
                let previous = ordinal.unwrap_or(0);
                let expected = if direction == SearchDirection::Forward {
                    (previous + 4) % 6 + 1
                } else {
                    previous % 6 + 1
                };
                assert_eq!(state.search.current_ordinal(), Some(expected));
                assert_eq!(state.search.direction(), direction);
                search_keys(&mut state, &mut mapper, "\u{1b}/at\n");
                assert!(state.search.has_highlights());
                assert_eq!(state.search.query(), "at");
                search_keys(&mut state, &mut mapper, "\u{1b}\u{1b}");
                assert_eq!(state.overlay, Overlay::None);
                assert_eq!(
                    state.view,
                    if code {
                        AppView::Code
                    } else if float {
                        AppView::GraphDetails
                    } else {
                        AppView::Graph
                    }
                );
            }
        }
    }
}

#[test]
fn search_cancel_and_frontmost_screens_keep_underlying_highlights() {
    let mut state = searchable_code(&["cat cat"]);
    let mut mapper = crate::tui::keymap::KeyMapper::new();
    search_keys(&mut state, &mut mapper, "/cat\n");
    for visible in [true, false] {
        if !visible {
            search_key(&mut state, &mut mapper, '\u{1b}');
        }
        let position = state.code_view.cursor;
        for pending in ["/new", "?new", "f", "F", "t", "T", "m", "'", "`"] {
            search_keys(&mut state, &mut mapper, pending);
            search_key(&mut state, &mut mapper, '\u{1b}');
            assert!(!state.search.is_input_active());
            assert_eq!(state.search.has_highlights(), visible, "{pending}");
            assert_eq!(state.search.query(), "cat");
            assert_eq!(state.search.direction(), SearchDirection::Forward);
            assert_eq!(state.code_view.cursor, position);
            assert_eq!(state.overlay, Overlay::None);
        }
    }
    search_key(&mut state, &mut mapper, 'n');
    for overlay in [
        Overlay::Help,
        Overlay::RepositorySearch,
        Overlay::LspHover,
        Overlay::SemanticTargets,
        Overlay::CommitMessage,
        Overlay::FileContent,
    ] {
        state.overlay = overlay;
        state.repository_search.prompt = None;
        search_key(&mut state, &mut mapper, '\u{1b}');
        assert_ne!(state.overlay, overlay, "{overlay:?}");
        assert!(state.search.has_highlights(), "{overlay:?}");
    }
    state.overlay = Overlay::RepositorySearch;
    state.repository_search.prompt = Some("cat".to_owned());
    search_key(&mut state, &mut mapper, '\u{1b}');
    assert_ne!(state.overlay, Overlay::RepositorySearch);
    assert!(state.search.has_highlights());
}

#[test]
fn search_q_no_match_and_custom_close_need_no_dismissal() {
    for code in [false, true] {
        for (query, close) in [("cat", "q"), ("missing", "\u{1b}")] {
            let mut state = searchable_code(&["cat cat"]);
            state.overlay = if code {
                Overlay::CodeContent
            } else {
                Overlay::Diff
            };
            state.diff.content = LoadState::Ready(DiffDocument::Text {
                lines: vec![DiffLine::new(
                    DiffLineKind::Context,
                    None,
                    None,
                    "cat cat".to_owned(),
                )],
                bytes: 7,
            });
            let mut mapper = crate::tui::keymap::KeyMapper::new();
            search_keys(&mut state, &mut mapper, &format!("/{query}\n{close}"));
            assert_eq!(state.overlay, Overlay::None);
        }
    }
    let directory = tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"));
    let path = directory.path().join("keymap.conf");
    for (config, close) in [
        ("close = x", "x"),
        ("close = q, esc", "\u{1b}"),
        ("close = x\nrefresh = esc", "x"),
    ] {
        std::fs::write(&path, config).unwrap_or_else(|error| panic!("{error}"));
        let mut mapper = crate::tui::keymap::KeyMapper::load(Some(&path))
            .unwrap_or_else(|error| panic!("{error}"));
        let mut state = searchable_code(&["cat cat"]);
        state.overlay = Overlay::CodeContent;
        search_keys(&mut state, &mut mapper, "/cat\n");
        assert!(state.search.has_highlights());
        search_keys(&mut state, &mut mapper, close);
        assert_eq!(state.overlay, Overlay::None, "{config}");
    }
}

#[test]
fn repeated_search_uses_the_current_cursor_after_a_motion() {
    let mut state = searchable_code(&["cat", "cat", "cat", "cat"]);
    let _none = apply_action(&mut state, Action::StartSearch(SearchDirection::Forward));
    for character in "cat".chars() {
        let _none = apply_action(&mut state, Action::InsertSearch(character));
    }
    let _none = apply_action(&mut state, Action::ConfirmSearch);
    assert_eq!(state.code_view.cursor.line(), 1);
    let _none = apply_action(
        &mut state,
        Action::VimMotion(VimMotion::new(VimMotionKind::Down)),
    );
    let _none = apply_action(
        &mut state,
        Action::VimMotion(VimMotion::new(VimMotionKind::SearchNext)),
    );
    assert_eq!(state.code_view.cursor.line(), 3);
    let _none = apply_action(
        &mut state,
        Action::VimMotion(VimMotion::new(VimMotionKind::Up)),
    );
    let _none = apply_action(&mut state, Action::PreviousMatch);
    assert_eq!(state.code_view.cursor.line(), 1);
}

#[test]
fn backward_word_search_skips_the_word_containing_the_cursor() {
    let mut state = searchable_code(&["cat cat cat"]);
    state.code_view.cursor = SourcePosition::new(0, 5);
    let _none = apply_action(
        &mut state,
        Action::VimMotion(VimMotion::new(VimMotionKind::SearchWordBackward)),
    );
    assert_eq!(state.code_view.cursor, SourcePosition::new(0, 0));
}

#[test]
fn repeat_search_rebuilds_matches_for_the_active_document() {
    let mut state = searchable_code(&["cat", "cat", "cat"]);
    let _none = apply_action(
        &mut state,
        Action::VimMotion(VimMotion::new(VimMotionKind::SearchWordForward)),
    );
    state.view = AppView::FileHistory;
    state.file_view.content = LoadState::Ready(FileDocument::exact_text("catfish cat"));
    let _none = apply_action(
        &mut state,
        Action::VimMotion(VimMotion::new(VimMotionKind::SearchNext)),
    );
    assert_eq!(
        (state.file_view.vertical, state.file_view.byte_column),
        (0, 8)
    );
}

#[test]
fn leaving_document_search_does_not_trap_input_in_an_unfocused_pane() {
    let mut state = searchable_code(&["cat"]);
    let _none = apply_action(&mut state, Action::StartSearch(SearchDirection::Forward));
    let _none = apply_action(&mut state, Action::FocusLeft);
    let _none = apply_action(&mut state, Action::CancelSearch);
    assert!(!state.search.is_input_active());
}

fn commit(value: char, subject: &str) -> CommitSummary {
    CommitSummary::new(
        ObjectId::parse(value.to_string().repeat(40))
            .unwrap_or_else(|error| panic!("invalid fixture object ID: {error}")),
        Vec::new(),
        "Ada".to_owned(),
        "2026-01-01T00:00:00Z".to_owned(),
        subject.to_owned(),
    )
}

fn numbered_commit(value: usize) -> CommitSummary {
    CommitSummary::new(
        ObjectId::parse(format!("{value:040x}"))
            .unwrap_or_else(|error| panic!("invalid numbered object ID: {error}")),
        Vec::new(),
        "Ada".to_owned(),
        "2026-01-01T00:00:00Z".to_owned(),
        format!("commit {value}"),
    )
}

fn tree_entry(value: char, mode: GitTreeMode, name: &str) -> TreeEntry {
    TreeEntry::new(
        ObjectId::parse(value.to_string().repeat(40))
            .unwrap_or_else(|error| panic!("invalid tree object ID: {error}")),
        mode,
        RepoPath::from_bytes(name.as_bytes().to_vec())
            .unwrap_or_else(|error| panic!("invalid tree path: {error}")),
    )
}
