// src/picker/state.rs
//! Picker content, fuzzy-search engine, and the scope-aware text-input
//! provider.
//!
//! [`PickerData`] is the turnkey state for a fuzzy-search overlay: a list of
//! [`PickerEntry`] rows, a canvas text input with scope (`%token`) parsing and
//! autocompletion, and a [`nucleo`]-backed ranking engine. It is generic over an
//! application-owned mode payload `M` (see [`PickerData::set_mode`]) that the
//! library stores but never inspects — mirroring how
//! [`DialogData`](crate::dialog::DialogData) carries an opaque purpose.

use super::query::{PickerCommandArgument, PickerCommandQuery, PickerCommandSpec};
use crate::canvas::{
    DataProvider, SuggestionItem, SuggestionQuery, SuggestionTrigger, TextInputDataProvider,
    TextInputEventOutcome, TextInputState,
};
use crate::{ActionRouting, RoutingOutcome, interaction::route_rows};
use canvas::{
    InteractionIntent, InteractionMovement, RowSelection, Rows, RowsOutcome,
    RowsSelectionAfterChange,
};
use nucleo::{
    Config as NucleoConfig, Matcher, Utf32String,
    pattern::{CaseMatching, Normalization, Pattern},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerField {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerEffect {
    Activate(RowSelection),
    QueryChanged,
    SelectionChanged,
}

impl PickerField {
    pub fn new<K: Into<String>, V: Into<String>>(key: K, value: V) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerScope {
    pub token: String,
    pub aliases: Vec<String>,
    pub label: String,
    pub field_keys: Vec<String>,
    pub completion_key: Option<String>,
    pub value_token_limit: Option<usize>,
    pub command_argument: PickerCommandArgument,
    /// When set, the inline completion suffix is suppressed while the cursor is
    /// editing this scope's value. Use it for scopes whose value is free-form
    /// (e.g. a row search) rather than a known candidate to complete toward.
    pub suppress_value_completion: bool,
    pub replace_value_with_completion: bool,
}

impl PickerScope {
    pub fn new<T: Into<String>, L: Into<String>>(
        token: T,
        label: L,
        field_keys: Vec<String>,
    ) -> Self {
        Self {
            token: token.into(),
            aliases: Vec::new(),
            label: label.into(),
            field_keys,
            completion_key: None,
            value_token_limit: None,
            command_argument: PickerCommandArgument::None,
            suppress_value_completion: false,
            replace_value_with_completion: false,
        }
    }

    pub fn with_aliases<I, S>(mut self, aliases: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.aliases = aliases.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_completion_key<S: Into<String>>(mut self, key: S) -> Self {
        self.completion_key = Some(key.into());
        self
    }

    pub fn with_value_token_limit(mut self, limit: usize) -> Self {
        self.value_token_limit = Some(limit);
        if limit == 1 {
            self.command_argument = PickerCommandArgument::Required;
        }
        self
    }

    pub fn with_command_argument(mut self) -> Self {
        self.command_argument = PickerCommandArgument::Required;
        self.value_token_limit = Some(1);
        self
    }

    pub fn without_command_argument(mut self) -> Self {
        self.command_argument = PickerCommandArgument::None;
        self.value_token_limit = None;
        self
    }

    /// Suppress the inline completion suffix while editing this scope's value.
    pub fn with_suppressed_value_completion(mut self) -> Self {
        self.suppress_value_completion = true;
        self
    }

    pub fn with_value_replacement_completion(mut self) -> Self {
        self.replace_value_with_completion = true;
        self
    }

    fn matches_token(&self, token: &str) -> bool {
        self.token == token || self.aliases.iter().any(|alias| alias == token)
    }

    fn completion_value<'a>(&'a self, entry: &'a PickerEntry) -> Option<&'a str> {
        if let Some(key) = &self.completion_key {
            if key == "label" {
                return Some(entry.label.as_str());
            }

            if let Some(field) = entry.fields.iter().find(|field| &field.key == key) {
                return Some(field.value.as_str());
            }
        }

        for key in &self.field_keys {
            if key == "label" {
                return Some(entry.label.as_str());
            }

            if let Some(field) = entry.fields.iter().find(|field| &field.key == key) {
                return Some(field.value.as_str());
            }
        }

        Some(default_completion_value(entry))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PickerEntry {
    pub label: String,
    pub preview_lines: Vec<String>,
    pub fields: Vec<PickerField>,
}

impl PickerEntry {
    pub fn new<L: Into<String>>(label: L, preview_lines: Vec<String>) -> Self {
        let label = label.into();
        Self {
            fields: vec![PickerField::new("label", label.clone())],
            label,
            preview_lines,
        }
    }

    pub fn with_fields(mut self, fields: Vec<PickerField>) -> Self {
        self.fields.extend(fields);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerLayout {
    #[default]
    Responsive,
    SinglePane,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerHead {
    pub columns: Vec<PickerHeadColumn>,
}

impl Default for PickerHead {
    fn default() -> Self {
        Self::new()
    }
}

impl PickerHead {
    pub fn new() -> Self {
        Self {
            columns: Vec::new(),
        }
    }

    pub fn with_columns(columns: Vec<PickerHeadColumn>) -> Self {
        Self { columns }
    }

    pub fn field<L: Into<String>, K: Into<String>>(
        self,
        label: L,
        field_key: K,
    ) -> PickerHeadColumnBuilder {
        PickerHeadColumnBuilder {
            head: self,
            label: label.into(),
            field_key: field_key.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerHeadColumnBuilder {
    head: PickerHead,
    label: String,
    field_key: String,
}

impl PickerHeadColumnBuilder {
    pub fn width(mut self, width: usize) -> PickerHead {
        self.head
            .columns
            .push(PickerHeadColumn::new(self.label, self.field_key, width));
        self.head
    }

    pub fn flex(self) -> PickerHead {
        self.width(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerHeadColumn {
    pub label: String,
    pub field_key: String,
    pub width: usize,
}

impl PickerHeadColumn {
    pub fn new<L: Into<String>, K: Into<String>>(label: L, field_key: K, width: usize) -> Self {
        Self {
            label: label.into(),
            field_key: field_key.into(),
            width,
        }
    }
}

/// Per-field-key scoring weights for the fuzzy matcher.
///
/// A higher weight makes matches in that field rank above matches in other
/// fields. Every entry's `label` field is always present, so the default keeps
/// `label` heaviest; applications layer their own domain keys on top via
/// [`PickerFieldWeights::with_override`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerFieldWeights {
    default: u32,
    overrides: Vec<(String, u32)>,
}

impl Default for PickerFieldWeights {
    fn default() -> Self {
        Self {
            default: 10,
            overrides: vec![("label".to_string(), 16)],
        }
    }
}

impl PickerFieldWeights {
    /// Weights with a single fallback applied to every field key.
    pub fn uniform(weight: u32) -> Self {
        Self {
            default: weight,
            overrides: Vec::new(),
        }
    }

    pub fn with_default(mut self, weight: u32) -> Self {
        self.default = weight;
        self
    }

    pub fn with_override<K: Into<String>>(mut self, key: K, weight: u32) -> Self {
        let key = key.into();
        self.overrides.retain(|(existing, _)| existing != &key);
        self.overrides.push((key, weight));
        self
    }

    pub fn weight(&self, key: &str) -> u32 {
        self.overrides
            .iter()
            .find(|(existing, _)| existing == key)
            .map(|(_, weight)| *weight)
            .unwrap_or(self.default)
    }
}

/// A generic, scope-aware fuzzy picker.
///
/// `M` is an application-owned mode payload stored opaquely (see
/// [`set_mode`](PickerData::set_mode)); the library never inspects it. Use
/// `PickerData<()>` (the default) when you don't need one.
pub struct PickerData<M = ()> {
    pub title: Option<String>,
    pub input: TextInputState<PickerInputProvider>,
    pub query_placeholder: String,
    pub rows: Rows<PickerEntry>,
    pub empty_preview: String,
    pub scopes: Vec<PickerScope>,
    pub layout: PickerLayout,
    pub head: Option<PickerHead>,
    mode: Option<M>,
    field_weights: PickerFieldWeights,
    implicit_scopes: Vec<PickerImplicitScope>,
    search_cache: Vec<PickerEntrySearchCache>,
    matcher: Matcher,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PickerInputProvider {
    value: String,
    scopes: Vec<PickerScope>,
    suggestion_scopes: Option<Vec<PickerScope>>,
}

impl PickerInputProvider {
    fn set_scopes(&mut self, scopes: Vec<PickerScope>) {
        self.scopes = scopes;
        self.suggestion_scopes = None;
    }

    fn set_suggestion_scopes(&mut self, scopes: Option<Vec<PickerScope>>) {
        self.suggestion_scopes = scopes;
    }

    fn active_suggestion_scopes(&self) -> &[PickerScope] {
        self.suggestion_scopes
            .as_deref()
            .unwrap_or(self.scopes.as_slice())
    }

    fn scope_query(&self, cursor_char: usize) -> Option<SuggestionQuery> {
        let chars = self.value.chars().collect::<Vec<_>>();
        let cursor = cursor_char.min(chars.len());
        let mut start = cursor;
        while start > 0 && !chars[start - 1].is_whitespace() {
            start -= 1;
        }

        let mut end = cursor;
        while end < chars.len() && !chars[end].is_whitespace() {
            end += 1;
        }

        let typed = chars[start..cursor].iter().collect::<String>();
        typed
            .starts_with('%')
            .then(|| SuggestionQuery::with_replace_range(typed, (start, end)))
    }
}

impl DataProvider for PickerInputProvider {
    fn field_count(&self) -> usize {
        1
    }

    fn field_name(&self, _index: usize) -> &str {
        "Search"
    }

    fn field_value(&self, index: usize) -> &str {
        if index == 0 { &self.value } else { "" }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        if index == 0 {
            self.value = sanitize_picker_input(value);
        }
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        field_index == 0 && !self.active_suggestion_scopes().is_empty()
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        if self.supports_suggestions(field_index) {
            SuggestionTrigger::SpecialChar('%')
        } else {
            SuggestionTrigger::None
        }
    }

    fn suggestion_query(&self, _field_index: usize, cursor_char: usize) -> Option<SuggestionQuery> {
        self.scope_query(cursor_char)
    }

    fn fetch_suggestions_sync(&self, _field_index: usize, query: &str) -> Vec<SuggestionItem> {
        let query = query.to_lowercase();
        self.active_suggestion_scopes()
            .iter()
            .filter_map(|scope| {
                let token = format!("%{}", scope.token);
                let token_matches = token.starts_with(&query);
                let alias_matches = scope
                    .aliases
                    .iter()
                    .map(|alias| format!("%{}", alias))
                    .any(|alias| alias.starts_with(&query));
                (token_matches || alias_matches).then(|| {
                    SuggestionItem::new(
                        format!("{}  {}", token, scope.label),
                        format!("{} ", token),
                    )
                })
            })
            .collect()
    }

    fn accept_suggestion(
        &mut self,
        field_index: usize,
        _cursor_char: usize,
        suggestion: &SuggestionItem,
        query: &SuggestionQuery,
    ) -> usize {
        if field_index != 0 {
            return 0;
        }

        let replacement = suggestion.value_to_store.as_str();
        let (start, end) = query
            .replace_range
            .unwrap_or((0, self.value.chars().count()));
        let chars = self.value.chars().collect::<Vec<_>>();
        let start = start.min(chars.len());
        let end = end.min(chars.len()).max(start);

        let mut updated = String::new();
        updated.extend(chars[..start].iter());
        updated.push_str(replacement);
        updated.extend(chars[end..].iter());
        self.value = sanitize_picker_input(updated);
        start + replacement.chars().count()
    }
}

impl TextInputDataProvider for PickerInputProvider {
    fn from_text(text: String) -> Self {
        Self {
            value: sanitize_picker_input(text),
            scopes: Vec::new(),
            suggestion_scopes: None,
        }
    }

    fn to_text(&self) -> String {
        self.value.clone()
    }

    fn set_text(&mut self, text: String) {
        self.value = sanitize_picker_input(text);
    }
}

fn sanitize_picker_input(text: String) -> String {
    text.chars()
        .take_while(|&ch| ch != '\n' && ch != '\r')
        .collect()
}

// Experimental picker-query whitespace normalization. Keep this isolated so the
// behavior can be removed if command-query editing should return to raw input.
fn normalize_picker_input_whitespace_experimental(text: &str, cursor: usize) -> (String, usize) {
    let normalized = normalize_picker_input_text_whitespace_experimental(text);
    let prefix = text.chars().take(cursor).collect::<String>();
    let normalized_cursor = normalize_picker_input_text_whitespace_experimental(&prefix)
        .chars()
        .count()
        .min(normalized.chars().count());

    (normalized, normalized_cursor)
}

fn normalize_picker_input_text_whitespace_experimental(text: &str) -> String {
    let mut normalized = String::new();
    let mut pending_separator = false;

    for ch in text.chars() {
        if ch.is_whitespace() {
            if !normalized.is_empty() {
                pending_separator = true;
            }
            continue;
        }

        if pending_separator {
            normalized.push(' ');
            pending_separator = false;
        }
        normalized.push(ch);
    }

    if pending_separator && !normalized.is_empty() {
        normalized.push(' ');
    }

    normalized
}

impl<M> PickerData<M> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_entries(entries: Vec<PickerEntry>) -> Self {
        let mut picker = Self {
            rows: Rows::new(entries),
            ..Self::default()
        };
        picker.rebuild_search_cache();
        picker.refresh_filter();
        picker
    }

    pub fn with_layout(mut self, layout: PickerLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn single_pane(mut self) -> Self {
        self.layout = PickerLayout::SinglePane;
        self
    }

    pub fn set_layout(&mut self, layout: PickerLayout) {
        self.layout = layout;
    }

    pub fn with_head(mut self, head: PickerHead) -> Self {
        self.head = Some(head);
        self
    }

    pub fn set_head(&mut self, head: PickerHead) {
        self.head = Some(head);
    }

    pub fn clear_head(&mut self) {
        self.head = None;
    }

    pub fn with_field_weights(mut self, weights: PickerFieldWeights) -> Self {
        self.field_weights = weights;
        self.refresh_filter();
        self
    }

    pub fn set_field_weights(&mut self, weights: PickerFieldWeights) {
        self.field_weights = weights;
        self.refresh_filter();
    }

    pub fn field_weights(&self) -> &PickerFieldWeights {
        &self.field_weights
    }

    /// Attach an application-owned mode payload. The library stores it verbatim
    /// and never inspects it; read it back with [`mode_ref`](PickerData::mode_ref)
    /// / [`mode_mut`](PickerData::mode_mut).
    pub fn set_mode(&mut self, mode: M) {
        self.mode = Some(mode);
    }

    pub fn with_mode(mut self, mode: M) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn clear_mode(&mut self) {
        self.mode = None;
    }

    pub fn take_mode(&mut self) -> Option<M> {
        self.mode.take()
    }

    pub fn mode_ref(&self) -> Option<&M> {
        self.mode.as_ref()
    }

    pub fn mode_mut(&mut self) -> Option<&mut M> {
        self.mode.as_mut()
    }

    pub fn set_entries(&mut self, entries: Vec<PickerEntry>) {
        if self.rows.entries() == entries {
            return;
        }

        self.rows
            .replace(entries, RowsSelectionAfterChange::KeepVisibleIndex);
        self.rebuild_search_cache();
        self.refresh_filter();
    }

    pub fn set_scopes(&mut self, scopes: Vec<PickerScope>) {
        if self.scopes == scopes {
            return;
        }

        self.scopes = scopes;
        self.input
            .data_provider_mut()
            .set_scopes(self.scopes.clone());
        self.refresh_filter();
    }

    pub fn set_suggestion_scopes(&mut self, scopes: Option<Vec<PickerScope>>) {
        self.input.data_provider_mut().set_suggestion_scopes(scopes);
        self.input.check_suggestion_trigger();
    }

    pub fn clear_suggestion_scopes(&mut self) {
        self.set_suggestion_scopes(None);
    }

    pub fn set_implicit_scope(&mut self, token: &str, value: &str) {
        self.implicit_scopes.retain(|scope| scope.token != token);
        if !value.trim().is_empty() {
            self.implicit_scopes
                .push(PickerImplicitScope::new(token, value));
        }
        self.refresh_filter();
    }

    pub fn set_selected_source_index(&mut self, source_index: Option<usize>) {
        self.rows.set_selected_source_index(source_index);
        self.apply_selection_change();
    }

    pub fn set_selected_filtered_index(&mut self, filtered_index: Option<usize>) {
        self.rows.set_selected_visible_index(filtered_index);
        self.apply_selection_change();
    }

    pub fn push_char(&mut self, ch: char) {
        self.input.enter_edit_mode();
        let _ = self.input.insert_char(ch);
        self.refresh_filter();
    }

    pub fn pop_char(&mut self) {
        let _ = self.input.delete_backward();
        self.refresh_filter();
    }

    pub fn clear_input(&mut self) {
        self.input.set_text("");
        self.input.enter_edit_mode();
        self.refresh_filter();
    }

    pub fn input_ref(&self) -> &TextInputState<PickerInputProvider> {
        &self.input
    }

    pub fn input_mut(&mut self) -> &mut TextInputState<PickerInputProvider> {
        &mut self.input
    }

    pub fn refresh_filter(&mut self) {
        self.normalize_input_whitespace_experimental();
        self.apply_query_change();
    }

    pub fn move_up(&mut self) {
        self.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Previous));
    }

    pub fn move_down(&mut self) {
        self.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Next));
    }

    pub fn handle_interaction_intent(
        &mut self,
        intent: InteractionIntent,
    ) -> RoutingOutcome<PickerEffect> {
        if self.input.is_suggestions_open() {
            if !self.input.handle_interaction_intent(intent) {
                return RoutingOutcome::continue_routing();
            }
            if matches!(intent, InteractionIntent::Select) {
                self.refresh_filter();
                return RoutingOutcome::effect(PickerEffect::QueryChanged);
            }
            return RoutingOutcome::none();
        }

        let mut routed = route_rows(&mut self.rows, intent);
        let outcome = routed
            .effects
            .pop()
            .expect("row routing always reports its outcome");
        match outcome {
            RowsOutcome::Moved { .. } => {
                self.apply_selection_change();
                RoutingOutcome::effect(PickerEffect::SelectionChanged)
            }
            RowsOutcome::Selected { selection } => RoutingOutcome {
                routing: ActionRouting::Continue,
                effects: vec![PickerEffect::Activate(selection)],
                execution: crate::ActionExecution::Completed,
            },
            RowsOutcome::BoundaryReached { .. }
            | RowsOutcome::ExitRequested
            | RowsOutcome::Unchanged { .. } => RoutingOutcome::continue_routing(),
        }
    }

    pub fn filtered_len(&self) -> usize {
        self.rows.visible_len()
    }

    pub fn visible_entries(&self) -> impl Iterator<Item = (usize, &PickerEntry)> {
        self.rows.visible_entries()
    }

    pub fn selected_entry(&self) -> Option<&PickerEntry> {
        self.rows.selected()
    }

    pub fn count_label(&self) -> String {
        match self.rows.selected_visible_index() {
            Some(index) if !self.rows.is_empty() => {
                format!("{}/{}", index + 1, self.rows.visible_len())
            }
            _ => format!("0/{}", self.rows.visible_len()),
        }
    }

    pub fn scope_hint(&self) -> String {
        if self.scopes.is_empty() {
            return String::new();
        }

        self.scopes
            .iter()
            .map(|scope| format!("%{}", scope.token))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn active_scope_label(&self) -> Option<String> {
        ParsedQuery::parse(&self.input.text(), &self.scopes)
            .active_scope_label(self.input.cursor_position())
            .map(str::to_string)
    }

    pub fn paste(&mut self, text: &str) -> TextInputEventOutcome {
        let outcome = self.input.paste(text);
        if matches!(outcome, TextInputEventOutcome::Handled) {
            self.refresh_filter();
        }
        outcome
    }

    pub fn autocomplete_selected(&mut self) -> TextInputEventOutcome {
        if self.input.is_suggestions_open() {
            if self.input.apply_suggestion().is_some() {
                self.refresh_filter();
                return TextInputEventOutcome::Handled;
            }
        }

        if let Some((text, cursor)) = self.scoped_value_completion_replacement() {
            self.input.set_text(text);
            self.input.set_cursor_position(cursor);
            self.refresh_filter();
            return TextInputEventOutcome::Handled;
        }

        let outcome = self.input.accept_suggestion_suffix();
        if matches!(outcome, TextInputEventOutcome::Handled) {
            self.refresh_filter();
        }
        outcome
    }

    fn apply_query_change(&mut self) {
        self.rebuild_filtered_indices();
        self.recompute_inline_suggestion();
        self.input.check_suggestion_trigger();
    }

    fn apply_selection_change(&mut self) {
        self.recompute_inline_suggestion();
    }

    fn normalize_input_whitespace_experimental(&mut self) {
        let text = self.input.text();
        let cursor = self.input.cursor_position();
        let (normalized, normalized_cursor) =
            normalize_picker_input_whitespace_experimental(&text, cursor);
        if normalized != text {
            self.input.set_text(normalized);
            self.input.set_cursor_position(normalized_cursor);
        }
    }

    fn rebuild_filtered_indices(&mut self) {
        let query = self.input.text();
        let parsed_query = ParsedQuery::parse(&query, &self.scopes)
            .with_implicit_scopes(&self.implicit_scopes, &self.scopes);
        let weights = &self.field_weights;
        let mut matches = self
            .rows
            .entries()
            .iter()
            .enumerate()
            .filter_map(|(index, _)| {
                let cache = self.search_cache.get(index)?;
                let score = parsed_query.score_entry(cache, &mut self.matcher, weights)?;
                Some(PickerRankedEntry {
                    source_index: index,
                    score,
                })
            })
            .collect::<Vec<_>>();
        matches.sort_by(|left, right| {
            right
                .score
                .cmp(&left.score)
                .then_with(|| left.source_index.cmp(&right.source_index))
        });
        let filtered_indices = matches
            .into_iter()
            .map(|entry| entry.source_index)
            .collect::<Vec<_>>();
        self.rows
            .set_visible_indices(filtered_indices, RowsSelectionAfterChange::KeepVisibleIndex)
            .expect("picker filtering produces unique in-bounds source indices");
    }

    fn recompute_inline_suggestion(&mut self) {
        let query = self.input.text();
        let cursor = self.input.cursor_position();
        let parsed = ParsedQuery::parse(&query, &self.scopes);
        let suffix = self
            .selected_entry()
            .and_then(|entry| parsed.trailing_completion_suffix(&query, cursor, entry));

        if let Some(suffix) = suffix {
            self.input.set_suggestion_suffix(suffix);
        } else {
            self.input.clear_suggestion_suffix();
        }
    }

    fn scoped_value_completion_replacement(&self) -> Option<(String, usize)> {
        let query = self.input.text();
        let cursor = self.input.cursor_position();
        let entry = self.selected_entry()?;
        replacement_for_active_scoped_value(&query, cursor, &self.scopes, entry)
    }

    fn rebuild_search_cache(&mut self) {
        self.search_cache = self
            .rows
            .entries()
            .iter()
            .map(PickerEntrySearchCache::from_entry)
            .collect();
    }
}

impl<M> Default for PickerData<M> {
    fn default() -> Self {
        let mut input = TextInputState::<PickerInputProvider>::default();
        input.enter_edit_mode();
        Self {
            title: None,
            input,
            query_placeholder: String::new(),
            rows: Rows::default(),
            empty_preview: String::new(),
            scopes: Vec::new(),
            layout: PickerLayout::Responsive,
            head: None,
            mode: None,
            field_weights: PickerFieldWeights::default(),
            implicit_scopes: Vec::new(),
            search_cache: Vec::new(),
            matcher: build_picker_matcher(),
        }
    }
}

impl<M: Clone> Clone for PickerData<M> {
    fn clone(&self) -> Self {
        let mut input = TextInputState::<PickerInputProvider>::default();
        input.set_text(self.input.text());
        input.data_provider_mut().set_scopes(self.scopes.clone());
        input.enter_edit_mode();
        let mut picker = Self {
            title: self.title.clone(),
            input,
            query_placeholder: self.query_placeholder.clone(),
            rows: self.rows.clone(),
            empty_preview: self.empty_preview.clone(),
            scopes: self.scopes.clone(),
            layout: self.layout,
            head: self.head.clone(),
            mode: self.mode.clone(),
            field_weights: self.field_weights.clone(),
            implicit_scopes: self.implicit_scopes.clone(),
            search_cache: Vec::new(),
            matcher: build_picker_matcher(),
        };
        picker.rebuild_search_cache();
        picker.recompute_inline_suggestion();
        picker
    }
}

impl<M: PartialEq> PartialEq for PickerData<M> {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.input.text() == other.input.text()
            && self.query_placeholder == other.query_placeholder
            && self.rows == other.rows
            && self.empty_preview == other.empty_preview
            && self.scopes == other.scopes
            && self.layout == other.layout
            && self.head == other.head
            && self.mode == other.mode
            && self.field_weights == other.field_weights
            && self.implicit_scopes == other.implicit_scopes
    }
}

impl<M: Eq> Eq for PickerData<M> {}

impl<M: std::fmt::Debug> std::fmt::Debug for PickerData<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickerData")
            .field("title", &self.title)
            .field("input_text", &self.input.text())
            .field("query_placeholder", &self.query_placeholder)
            .field("rows", &self.rows)
            .field("empty_preview", &self.empty_preview)
            .field("scopes", &self.scopes)
            .field("layout", &self.layout)
            .field("head", &self.head)
            .field("mode", &self.mode)
            .field("field_weights", &self.field_weights)
            .field("implicit_scopes", &self.implicit_scopes)
            .finish()
    }
}

include!("search.rs");

#[cfg(test)]
include!("tests.rs");
