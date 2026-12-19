//! Stateful forward and backward search within a loaded document.

use crate::domain::SourcePosition;

/// Direction used when finding and repeating in-document matches.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SearchDirection {
    /// Search toward increasing line numbers, wrapping at the end.
    Forward,
    /// Search toward decreasing line numbers, wrapping at the beginning.
    Backward,
}

impl SearchDirection {
    /// Returns the Vim-style prompt character for this direction.
    #[must_use]
    pub fn prompt(self) -> char {
        match self {
            Self::Forward => '/',
            Self::Backward => '?',
        }
    }

    /// Returns the opposite search direction.
    #[must_use]
    pub fn reversed(self) -> Self {
        match self {
            Self::Forward => Self::Backward,
            Self::Backward => Self::Forward,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SearchScope {
    Substring,
    WholeWord,
}

impl SearchScope {
    const fn requires_word_boundaries(self) -> bool {
        matches!(self, Self::WholeWord)
    }
}

enum Pattern<'a> {
    Sensitive(&'a str),
    Folded(String),
}

impl<'a> Pattern<'a> {
    fn new(query: &'a str) -> Self {
        if query.chars().any(char::is_uppercase) {
            Self::Sensitive(query)
        } else {
            Self::Folded(query.to_lowercase())
        }
    }

    fn matches(&self, value: &str) -> Vec<(usize, usize)> {
        match self {
            Self::Sensitive(query) => overlapping_matches(value, query),
            Self::Folded(query) if value.is_ascii() => {
                if value.bytes().any(|byte| byte.is_ascii_uppercase()) {
                    overlapping_matches(&value.to_ascii_lowercase(), query)
                } else {
                    overlapping_matches(value, query)
                }
            }
            Self::Folded(query) => unicode_matches(value, query),
        }
    }
}

#[derive(Debug)]
struct SearchPrompt {
    direction: SearchDirection,
    input: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HighlightVisibility {
    Hidden,
    Visible,
}

impl HighlightVisibility {
    const fn from_selection(selection: Option<usize>) -> Self {
        if selection.is_some() {
            Self::Visible
        } else {
            Self::Hidden
        }
    }

    const fn is_visible(self) -> bool {
        matches!(self, Self::Visible)
    }
}

#[derive(Debug)]
pub(crate) struct SearchState {
    prompt: Option<SearchPrompt>,
    query: String,
    direction: SearchDirection,
    scope: SearchScope,
    matches: Vec<SearchMatch>,
    current: Option<usize>,
    highlight_visibility: HighlightVisibility,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SearchMatch {
    line: usize,
    byte_column: usize,
    byte_end: usize,
}

impl SearchMatch {
    fn position(self) -> SourcePosition {
        SourcePosition::new(
            u32::try_from(self.line).unwrap_or(u32::MAX),
            self.byte_column,
        )
    }
}

impl SearchState {
    pub(crate) fn new() -> Self {
        Self {
            prompt: None,
            query: String::new(),
            direction: SearchDirection::Forward,
            scope: SearchScope::Substring,
            matches: Vec::new(),
            current: None,
            highlight_visibility: HighlightVisibility::Hidden,
        }
    }

    pub(crate) fn begin(&mut self, direction: SearchDirection) {
        self.prompt = Some(SearchPrompt {
            direction,
            input: String::new(),
        });
    }

    pub(crate) fn push(&mut self, character: char) {
        if let Some(prompt) = &mut self.prompt {
            prompt.input.push(character);
        }
    }

    pub(crate) fn pop(&mut self) {
        if let Some(prompt) = &mut self.prompt
            && prompt.input.pop().is_none()
        {
            self.cancel_input();
        }
    }

    pub(crate) fn cancel_input(&mut self) {
        self.prompt = None;
    }

    pub(crate) fn clear(&mut self) {
        self.prompt = None;
        self.query.clear();
        self.scope = SearchScope::Substring;
        self.matches.clear();
        self.current = None;
        self.highlight_visibility = HighlightVisibility::Hidden;
    }

    pub(crate) fn is_input_active(&self) -> bool {
        self.prompt.is_some()
    }

    pub(crate) fn prompt_text(&self) -> Option<(SearchDirection, &str)> {
        self.prompt
            .as_ref()
            .map(|prompt| (prompt.direction, prompt.input.as_str()))
    }

    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    pub(crate) fn direction(&self) -> SearchDirection {
        self.direction
    }

    pub(crate) fn match_count(&self) -> usize {
        self.matches.len()
    }

    pub(crate) fn current_ordinal(&self) -> Option<usize> {
        self.current.map(|index| index.saturating_add(1))
    }

    pub(crate) fn current_position(&self) -> Option<SourcePosition> {
        self.current
            .and_then(|index| self.matches.get(index).copied())
            .map(SearchMatch::position)
    }

    pub(crate) fn has_highlights(&self) -> bool {
        self.highlight_visibility.is_visible() && !self.matches.is_empty()
    }

    pub(crate) fn dismiss_highlights(&mut self) -> bool {
        let dismissed = self.has_highlights();
        self.highlight_visibility = HighlightVisibility::Hidden;
        dismissed
    }

    pub(crate) fn highlighted_ranges(
        &self,
        line: usize,
    ) -> impl Iterator<Item = (std::ops::Range<usize>, bool)> + '_ {
        let start = self.matches.partition_point(|found| found.line < line);
        self.matches[start..]
            .iter()
            .enumerate()
            .take_while(move |(_, found)| self.has_highlights() && found.line == line)
            .map(move |(offset, found)| {
                (
                    found.byte_column..found.byte_end,
                    self.current == Some(start + offset),
                )
            })
    }

    pub(crate) fn confirm_position<'a>(
        &mut self,
        values: impl IntoIterator<Item = &'a str>,
        anchor: SourcePosition,
    ) -> Option<SourcePosition> {
        let prompt = self.prompt.take()?;
        self.direction = prompt.direction;
        if !prompt.input.is_empty() {
            self.query = prompt.input;
            self.scope = SearchScope::Substring;
        }
        self.repeat_position(values, anchor, self.direction, 1)
    }

    pub(crate) fn repeat_position<'a>(
        &mut self,
        values: impl IntoIterator<Item = &'a str>,
        anchor: SourcePosition,
        direction: SearchDirection,
        count: usize,
    ) -> Option<SourcePosition> {
        self.matches = matching_positions(values, &self.query, self.scope);
        self.select_from(anchor, direction, count)
    }

    fn select_from(
        &mut self,
        anchor: SourcePosition,
        direction: SearchDirection,
        count: usize,
    ) -> Option<SourcePosition> {
        let anchor = (
            usize::try_from(anchor.line()).unwrap_or(usize::MAX),
            anchor.byte_column(),
        );
        self.current = select_match(&self.matches, anchor, direction);
        if let Some(first) = self.current {
            let len = self.matches.len();
            let offset = count.max(1).saturating_sub(1) % len;
            self.current = Some(match direction {
                SearchDirection::Forward => (first + offset) % len,
                SearchDirection::Backward => (first + len - offset) % len,
            });
        }
        self.highlight_visibility = HighlightVisibility::from_selection(self.current);
        self.current_position()
    }

    pub(super) fn word_at_cursor(
        &mut self,
        lines: &[&str],
        anchor: SourcePosition,
        scope: SearchScope,
        direction: SearchDirection,
        count: usize,
    ) -> Option<SourcePosition> {
        let (word, column) = word_at_or_after(lines, anchor)?;
        self.search_word(
            lines.iter().copied(),
            word,
            scope,
            SourcePosition::new(anchor.line(), column),
            direction,
            count,
        )
    }

    fn search_word<'a>(
        &mut self,
        values: impl IntoIterator<Item = &'a str>,
        query: &str,
        scope: SearchScope,
        anchor: SourcePosition,
        direction: SearchDirection,
        count: usize,
    ) -> Option<SourcePosition> {
        self.prompt = None;
        query.clone_into(&mut self.query);
        self.direction = direction;
        self.scope = scope;
        self.repeat_position(values, anchor, direction, count)
    }
}

#[cfg(test)]
fn matching_indices<'a>(
    values: impl IntoIterator<Item = &'a str>,
    query: &str,
) -> Vec<SearchMatch> {
    matching_positions(values, query, SearchScope::Substring)
}

fn matching_positions<'a>(
    values: impl IntoIterator<Item = &'a str>,
    query: &str,
    scope: SearchScope,
) -> Vec<SearchMatch> {
    if query.is_empty() {
        return Vec::new();
    }
    let pattern = Pattern::new(query);
    values
        .into_iter()
        .enumerate()
        .flat_map(|(line, value)| {
            pattern
                .matches(value)
                .into_iter()
                .filter(move |(start, end)| {
                    !scope.requires_word_boundaries() || is_whole_word(value, *start, *end)
                })
                .map(move |(byte_column, byte_end)| SearchMatch {
                    line,
                    byte_column,
                    byte_end,
                })
        })
        .collect()
}

// Case conversion can change byte length. Translate match boundaries back to
// the original line before highlighting or moving the cursor.
fn unicode_matches(value: &str, folded_query: &str) -> Vec<(usize, usize)> {
    let mut folded = String::with_capacity(value.len());
    let mut boundaries = Vec::new();
    for (byte, character) in value.char_indices() {
        boundaries.push((folded.len(), byte));
        folded.extend(character.to_lowercase());
    }
    boundaries.push((folded.len(), value.len()));
    overlapping_matches(&folded, folded_query)
        .into_iter()
        .filter_map(|(start, end)| {
            let start = boundaries
                .binary_search_by_key(&start, |(folded, _)| *folded)
                .ok()?;
            let end = boundaries
                .binary_search_by_key(&end, |(folded, _)| *folded)
                .ok()?;
            Some((boundaries[start].1, boundaries[end].1))
        })
        .collect()
}

fn overlapping_matches(value: &str, query: &str) -> Vec<(usize, usize)> {
    let mut matches = Vec::new();
    let mut offset = 0;
    while let Some(found) = value[offset..].find(query) {
        let start = offset + found;
        matches.push((start, start + query.len()));
        offset = start + value[start..].chars().next().map_or(1, char::len_utf8);
        if offset >= value.len() {
            break;
        }
    }
    matches
}

fn is_whole_word(value: &str, start: usize, end: usize) -> bool {
    let before = value[..start].chars().next_back();
    let after = value[end..].chars().next();
    before.is_none_or(|character| !is_keyword(character))
        && after.is_none_or(|character| !is_keyword(character))
}

fn word_at_or_after<'a>(lines: &[&'a str], position: SourcePosition) -> Option<(&'a str, usize)> {
    let line = lines.get(usize::try_from(position.line()).ok()?)?;
    let mut requested = position.byte_column().min(line.len());
    while !line.is_char_boundary(requested) {
        requested = requested.saturating_sub(1);
    }
    let rest = &line[requested..];
    if let Some(offset) = rest.find(is_keyword) {
        return Some(token_at(line, requested + offset, is_keyword));
    }
    let nonblank = |character: char| !character.is_whitespace();
    let offset = rest.find(nonblank)?;
    Some(token_at(line, requested + offset, nonblank))
}

fn token_at(line: &str, found: usize, belongs: impl Fn(char) -> bool) -> (&str, usize) {
    let mut start = found;
    for (column, character) in line[..found].char_indices().rev() {
        if !belongs(character) {
            break;
        }
        start = column;
    }
    let end = line[start..]
        .char_indices()
        .find(|(_, character)| !belongs(*character))
        .map_or(line.len(), |(offset, _)| start.saturating_add(offset));
    (&line[start..end], start)
}

fn is_keyword(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn select_match(
    matches: &[SearchMatch],
    anchor: (usize, usize),
    direction: SearchDirection,
) -> Option<usize> {
    let last = matches.len().checked_sub(1)?;
    // Matches are ordered by (line, byte column). Skip a match exactly
    // under the cursor in either direction and wrap at the boundary.
    Some(match direction {
        SearchDirection::Forward => {
            matches.partition_point(|found| (found.line, found.byte_column) <= anchor)
                % matches.len()
        }
        SearchDirection::Backward => matches
            .partition_point(|found| (found.line, found.byte_column) < anchor)
            .checked_sub(1)
            .unwrap_or(last),
    })
}

#[cfg(test)]
mod tests {
    use super::{Pattern, SearchDirection, SearchScope, SearchState, matching_indices};
    use crate::domain::SourcePosition;

    #[test]
    fn matching_is_case_insensitive_unless_the_query_contains_uppercase() {
        let values = ["alpha", "ALPHA", "Alpha"];
        assert_eq!(
            matching_indices(values, "alpha")
                .into_iter()
                .map(|found| found.line)
                .collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert_eq!(
            matching_indices(values, "Alpha")
                .into_iter()
                .map(|found| found.line)
                .collect::<Vec<_>>(),
            vec![2]
        );
    }

    #[test]
    fn star_search_word_selection_falls_back_to_the_nearest_nonblank_word() {
        assert_eq!(
            super::word_at_or_after(&["foo -> bar"], SourcePosition::new(0, 4)),
            Some(("bar", 7))
        );
        assert_eq!(
            super::word_at_or_after(&["foo ---"], SourcePosition::new(0, 4)),
            Some(("---", 4))
        );
    }

    #[test]
    fn forward_and_backward_search_wrap_and_repeat() {
        let values = ["zero", "match one", "two", "match three"];
        let mut search = SearchState::new();
        search.begin(SearchDirection::Forward);
        for character in "match".chars() {
            search.push(character);
        }
        assert_eq!(
            search.confirm_position(values, SourcePosition::new(2, 0)),
            Some(SourcePosition::new(3, 0))
        );
        assert_eq!(
            search.repeat_position(
                values,
                SourcePosition::new(3, 0),
                SearchDirection::Forward,
                1
            ),
            Some(SourcePosition::new(1, 0))
        );
        assert_eq!(
            search.repeat_position(
                values,
                SourcePosition::new(1, 0),
                SearchDirection::Backward,
                1
            ),
            Some(SourcePosition::new(3, 0))
        );
    }

    #[test]
    fn an_empty_prompt_repeats_the_previous_query() {
        let values = ["first hit", "second hit"];
        let mut search = SearchState::new();
        search.begin(SearchDirection::Forward);
        for character in "hit".chars() {
            search.push(character);
        }
        assert_eq!(
            search.confirm_position(values, SourcePosition::new(0, 0)),
            Some(SourcePosition::new(0, 6))
        );
        search.begin(SearchDirection::Backward);
        assert_eq!(
            search.confirm_position(values, SourcePosition::new(1, 10)),
            Some(SourcePosition::new(1, 7))
        );
        assert_eq!(search.query(), "hit");
    }

    #[test]
    fn backspace_cancels_only_when_the_prompt_was_already_empty() {
        for direction in [SearchDirection::Forward, SearchDirection::Backward] {
            for input in ["a", "日本 /?", " ", "/", "?"] {
                let mut search = SearchState::new();
                search.begin(direction);
                for character in input.chars() {
                    search.push(character);
                }
                let mut remaining = input.to_owned();
                while !remaining.is_empty() {
                    remaining.pop();
                    search.pop();
                    assert_eq!(search.prompt_text(), Some((direction, remaining.as_str())));
                }
                // Deleting the last character still permits replacement input.
                search.push('新');
                assert_eq!(search.prompt_text(), Some((direction, "新")));
                search.pop();
                assert!(search.is_input_active());
                search.pop();
                assert!(!search.is_input_active());
                assert!(search.query().is_empty());
                assert_eq!(search.match_count(), 0);
            }
        }
    }

    #[test]
    fn positional_search_starts_after_or_before_the_cursor() {
        let values = ["cat cat"];
        let mut search = SearchState::new();
        search.begin(SearchDirection::Forward);
        for character in "cat".chars() {
            search.push(character);
        }
        assert_eq!(
            search.confirm_position(values, SourcePosition::new(0, 0)),
            Some(SourcePosition::new(0, 4))
        );

        search.begin(SearchDirection::Backward);
        assert_eq!(
            search.confirm_position(values, SourcePosition::new(0, 4)),
            Some(SourcePosition::new(0, 0))
        );
    }

    #[test]
    fn oversized_search_counts_wrap_without_iterating_the_count() {
        let mut search = SearchState::new();
        assert_eq!(
            search.search_word(
                ["cat cat cat"],
                "cat",
                SearchScope::WholeWord,
                SourcePosition::new(0, 0),
                SearchDirection::Forward,
                usize::MAX
            ),
            Some(SourcePosition::new(0, (usize::MAX % 3) * 4))
        );
        assert_eq!(
            search.repeat_position(
                ["cat cat cat"],
                SourcePosition::new(0, 0),
                SearchDirection::Backward,
                usize::MAX
            ),
            Some(SourcePosition::new(0, ((3 - usize::MAX % 3) % 3) * 4))
        );
    }

    #[test]
    fn smart_case_matches_keep_unicode_offsets_and_overlapping_hits() {
        assert_eq!(
            Pattern::new("cat").matches("界İ cat CAT"),
            vec![(6, 9), (10, 13)]
        );
        assert_eq!(Pattern::new("i\u{307}").matches("İi"), vec![(0, 2)]);
        assert_eq!(Pattern::new("aa").matches("aaa"), vec![(0, 2), (1, 3)]);
        assert_eq!(Pattern::new("AA").matches("AAA"), vec![(0, 2), (1, 3)]);
        let line = "a".repeat(100_000);
        let query = format!("{}b", "a".repeat(1_000));
        assert!(Pattern::new(&query).matches(&line).is_empty());
    }

    #[test]
    fn word_search_distinguishes_same_line_matches_and_word_boundaries() {
        let values = ["cat concatenate cat", "CAT"];
        let mut search = SearchState::new();
        assert_eq!(
            search.search_word(
                values,
                "cat",
                SearchScope::WholeWord,
                SourcePosition::new(0, 0),
                SearchDirection::Forward,
                1,
            ),
            Some(SourcePosition::new(0, 16))
        );
        assert_eq!(
            search.repeat_position(
                values,
                SourcePosition::new(0, 16),
                SearchDirection::Forward,
                1
            ),
            Some(SourcePosition::new(1, 0))
        );

        assert_eq!(
            search.search_word(
                values,
                "cat",
                SearchScope::Substring,
                SourcePosition::new(0, 0),
                SearchDirection::Forward,
                1,
            ),
            Some(SourcePosition::new(0, 7))
        );
    }
}
