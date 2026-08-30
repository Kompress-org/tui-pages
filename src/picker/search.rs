#[derive(Debug, Clone)]
struct QueryTerm {
    text: String,
    pattern: Pattern,
}

#[derive(Debug, Clone)]
enum QuerySegmentKind<'a> {
    Default,
    Scoped {
        scope: &'a PickerScope,
        scope_token_char_end: usize,
    },
}

#[derive(Debug, Clone)]
struct QuerySegment<'a> {
    kind: QuerySegmentKind<'a>,
    text: String,
    terms: Vec<QueryTerm>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct QueryTokenSpan {
    text: String,
    start_char: usize,
    end_char: usize,
}

#[derive(Debug, Clone)]
struct PickerCachedField {
    key: String,
    value: String,
    haystack: Utf32String,
}

#[derive(Debug, Clone, Default)]
struct PickerEntrySearchCache {
    fields: Vec<PickerCachedField>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PickerRankedEntry {
    source_index: usize,
    score: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PickerImplicitScope {
    token: String,
    value: String,
}

impl PickerImplicitScope {
    fn new(token: &str, value: &str) -> Self {
        Self {
            token: token.to_string(),
            value: value.trim().to_string(),
        }
    }
}

#[derive(Debug, Clone)]
struct ParsedQuery<'a> {
    query_char_len: usize,
    ends_with_whitespace: bool,
    segments: Vec<QuerySegment<'a>>,
}

impl<'a> ParsedQuery<'a> {
    fn parse(query: &'a str, scopes: &'a [PickerScope]) -> Self {
        let mut segments = Vec::new();
        let query_char_len = query.chars().count();
        let command_specs = command_specs_for_scopes(scopes);
        let parsed = PickerCommandQuery::parse_with_specs(query, &command_specs);

        for clause in parsed.clauses() {
            let Some(command) = clause.command() else {
                push_default_segment(&mut segments, clause.selection_query_text());
                continue;
            };

            let Some(scope) = scopes.iter().find(|scope| scope.matches_token(command)) else {
                let mut text = format!("%{}", command);
                let terms = clause.terms();
                if !terms.is_empty() {
                    text.push(' ');
                    text.push_str(&terms.join(" "));
                }
                push_default_segment(&mut segments, text);
                continue;
            };

            let scoped_text = match scope.command_argument {
                PickerCommandArgument::Required => clause.argument_or_empty().to_string(),
                PickerCommandArgument::None => clause.selection_query_text(),
            };
            segments.push(QuerySegment::from_scoped_text(scope, scoped_text));

            if scope.command_argument == PickerCommandArgument::Required {
                push_default_segment(&mut segments, clause.selection_query_text());
            }
        }

        Self {
            query_char_len,
            ends_with_whitespace: query.chars().last().is_some_and(char::is_whitespace),
            segments,
        }
    }

    fn with_implicit_scopes(
        mut self,
        implicit_scopes: &[PickerImplicitScope],
        scopes: &'a [PickerScope],
    ) -> Self {
        for implicit_scope in implicit_scopes {
            if self.has_scope(&implicit_scope.token) {
                continue;
            }

            let Some(scope) = scopes
                .iter()
                .find(|scope| scope.matches_token(&implicit_scope.token))
            else {
                continue;
            };

            self.segments.push(QuerySegment::from_scoped_value(
                scope,
                implicit_scope.value.clone(),
            ));
        }

        self
    }

    fn has_scope(&self, token: &str) -> bool {
        self.segments.iter().any(|segment| match &segment.kind {
            QuerySegmentKind::Scoped { scope, .. } => scope.matches_token(token),
            QuerySegmentKind::Default => false,
        })
    }

    fn active_scope_label(&self, cursor_chars: usize) -> Option<&'a str> {
        let QuerySegmentKind::Scoped { scope, .. } =
            self.trailing_active_segment(cursor_chars)?.kind
        else {
            return None;
        };

        Some(scope.label.as_str())
    }

    fn trailing_completion_suffix(
        &self,
        _query: &str,
        cursor_chars: usize,
        entry: &PickerEntry,
    ) -> Option<String> {
        // A scope can opt out of inline value completion (e.g. a free-form row
        // search). Suppress the suffix while the cursor is editing such a
        // scope's non-empty value.
        if cursor_chars == self.query_char_len {
            if let Some(QuerySegment {
                kind: QuerySegmentKind::Scoped { scope, .. },
                ..
            }) = self.segments.last()
            {
                let completed_required_argument = scope.command_argument
                    == PickerCommandArgument::Required
                    && self.ends_with_whitespace;
                if scope.suppress_value_completion && !completed_required_argument {
                    return None;
                }
            }
        }

        let Some(segment) = self.trailing_active_segment(cursor_chars) else {
            if cursor_chars == self.query_char_len
                && self.query_char_len == 0
                && !default_completion_value(entry).is_empty()
            {
                return Some(default_completion_value(entry).to_string());
            }

            if cursor_chars == self.query_char_len
                && self.ends_with_whitespace
                && self
                    .segments
                    .iter()
                    .any(|segment| matches!(segment.kind, QuerySegmentKind::Scoped { .. }))
                && !default_completion_value(entry).is_empty()
            {
                return Some(default_completion_value(entry).to_string());
            }

            return None;
        };
        let candidate = match &segment.kind {
            QuerySegmentKind::Default => default_completion_value(entry),
            QuerySegmentKind::Scoped { scope, .. } => scope.completion_value(entry)?,
        };

        let typed = segment.text.as_str();
        if typed.is_empty() {
            return match &segment.kind {
                QuerySegmentKind::Scoped {
                    scope_token_char_end,
                    ..
                } if *scope_token_char_end == self.query_char_len => {
                    Some(format!(" {}", candidate))
                }
                _ if candidate.is_empty() => None,
                _ => Some(candidate.to_string()),
            };
        }

        let Some(suffix_start) = case_insensitive_prefix_boundary(candidate, typed) else {
            return None;
        };
        let suffix = candidate[suffix_start..].to_string();
        if suffix.is_empty() {
            return None;
        }

        Some(suffix)
    }

    fn trailing_active_segment(&self, cursor_chars: usize) -> Option<&QuerySegment<'a>> {
        if cursor_chars != self.query_char_len {
            return None;
        }

        let segment = self.segments.last()?;
        if !self.ends_with_whitespace {
            return Some(segment);
        }

        match &segment.kind {
            QuerySegmentKind::Scoped { .. } if segment.text.is_empty() => Some(segment),
            QuerySegmentKind::Default | QuerySegmentKind::Scoped { .. } => None,
        }
    }

    fn score_entry(
        &self,
        entry_cache: &PickerEntrySearchCache,
        matcher: &mut Matcher,
        weights: &PickerFieldWeights,
    ) -> Option<u32> {
        if self.segments.is_empty() {
            return Some(0);
        }

        let mut total_score = 0;
        for segment in &self.segments {
            total_score += segment.score(entry_cache, matcher, weights)?;
        }

        Some(total_score)
    }
}

impl<'a> QuerySegment<'a> {
    fn from_text(kind: QuerySegmentKind<'a>, text: String) -> Self {
        Self {
            kind,
            terms: split_terms(&text),
            text,
        }
    }

    fn from_scoped_text(scope: &'a PickerScope, text: String) -> Self {
        Self::from_text(
            QuerySegmentKind::Scoped {
                scope,
                scope_token_char_end: 0,
            },
            text,
        )
    }

    fn from_scoped_value(scope: &'a PickerScope, text: String) -> Self {
        Self::from_scoped_text(scope, text)
    }
}

fn push_default_segment<'a>(segments: &mut Vec<QuerySegment<'a>>, text: String) {
    if !text.trim().is_empty() {
        segments.push(QuerySegment::from_text(
            QuerySegmentKind::Default,
            text.trim().to_string(),
        ));
    }
}

fn default_completion_value(entry: &PickerEntry) -> &str {
    entry
        .fields
        .iter()
        .find(|field| field.key == "completion")
        .map(|field| field.value.as_str())
        .unwrap_or(entry.label.as_str())
}

fn replacement_for_active_scoped_value(
    query: &str,
    cursor_chars: usize,
    scopes: &[PickerScope],
    entry: &PickerEntry,
) -> Option<(String, usize)> {
    let query_char_len = query.chars().count();
    if cursor_chars != query_char_len {
        return None;
    }

    let tokens = query_token_spans(query);
    let mut index = 0usize;
    let mut active_replacement = None;

    while index < tokens.len() {
        let token = &tokens[index];
        let Some(command) = token
            .text
            .strip_prefix('%')
            .filter(|command| !command.is_empty())
        else {
            index += 1;
            continue;
        };
        let Some(scope) = scopes.iter().find(|scope| scope.matches_token(command)) else {
            index += 1;
            continue;
        };

        index += 1;
        let mut value_start = token.end_char;
        let mut value_end = cursor_chars;
        if scope.command_argument == PickerCommandArgument::Required
            && index < tokens.len()
            && !tokens[index].text.starts_with('%')
        {
            value_start = tokens[index].start_char;
            index += 1;
        } else if scope.command_argument == PickerCommandArgument::None
            && index < tokens.len()
            && !tokens[index].text.starts_with('%')
        {
            value_start = tokens[index].start_char;
        }

        while index < tokens.len() && !tokens[index].text.starts_with('%') {
            value_end = tokens[index].end_char;
            index += 1;
        }

        if index == tokens.len() {
            active_replacement = Some((scope, value_start, value_end.max(cursor_chars)));
        }
    }

    let (scope, start, end) = active_replacement?;
    if !scope.replace_value_with_completion {
        return None;
    }

    let candidate = scope.completion_value(entry)?.trim();
    if candidate.is_empty() {
        return None;
    }

    let replacement = if start == end || query_char_slice(query, start, end).trim().is_empty() {
        format!(" {}", candidate)
    } else {
        candidate.to_string()
    };
    let updated = replace_query_char_range(query, start, end, &replacement);
    let cursor = start + replacement.chars().count();

    Some((updated, cursor))
}

fn query_token_spans(query: &str) -> Vec<QueryTokenSpan> {
    let chars = query.chars().collect::<Vec<_>>();
    let mut tokens = Vec::new();
    let mut index = 0usize;

    while index < chars.len() {
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        if index >= chars.len() {
            break;
        }

        let start = index;
        while index < chars.len() && !chars[index].is_whitespace() {
            index += 1;
        }
        let end = index;
        tokens.push(QueryTokenSpan {
            text: chars[start..end].iter().collect(),
            start_char: start,
            end_char: end,
        });
    }

    tokens
}

fn query_char_slice(query: &str, start: usize, end: usize) -> String {
    query.chars().skip(start).take(end - start).collect()
}

fn replace_query_char_range(query: &str, start: usize, end: usize, replacement: &str) -> String {
    let chars = query.chars().collect::<Vec<_>>();
    let start = start.min(chars.len());
    let end = end.min(chars.len()).max(start);
    let mut updated = String::new();
    updated.extend(chars[..start].iter());
    updated.push_str(replacement);
    updated.extend(chars[end..].iter());
    updated
}

fn command_specs_for_scopes(scopes: &[PickerScope]) -> Vec<PickerCommandSpec> {
    scopes
        .iter()
        .map(|scope| {
            PickerCommandSpec::new(scope.token.clone(), scope.command_argument)
                .with_aliases(scope.aliases.clone())
        })
        .collect()
}

impl QuerySegment<'_> {
    fn score(
        &self,
        entry_cache: &PickerEntrySearchCache,
        matcher: &mut Matcher,
        weights: &PickerFieldWeights,
    ) -> Option<u32> {
        if self.terms.is_empty() {
            return match &self.kind {
                QuerySegmentKind::Default => Some(0),
                QuerySegmentKind::Scoped { scope, .. } => entry_cache
                    .fields
                    .iter()
                    .any(|field| {
                        !field.value.trim().is_empty()
                            && scope.field_keys.iter().any(|key| key == &field.key)
                    })
                    .then_some(0),
            };
        }

        let mut segment_score = 0;
        for term in &self.terms {
            let best = match &self.kind {
                QuerySegmentKind::Default => {
                    term.best_score(entry_cache.fields.iter(), matcher, weights)
                }
                QuerySegmentKind::Scoped { scope, .. } => {
                    let scoped_fields = entry_cache
                        .fields
                        .iter()
                        .filter(|field| scope.field_keys.iter().any(|key| key == &field.key))
                        .collect::<Vec<_>>();

                    if scoped_fields.is_empty() {
                        term.best_score(
                            entry_cache
                                .fields
                                .iter()
                                .filter(|field| field.key == "label"),
                            matcher,
                            weights,
                        )
                    } else {
                        term.best_score(scoped_fields.into_iter(), matcher, weights)
                    }
                }
            }?;

            segment_score += best;
        }

        Some(segment_score)
    }
}

impl QueryTerm {
    fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            pattern: Pattern::parse(text, CaseMatching::Smart, Normalization::Smart),
        }
    }

    fn best_score<'a, I>(
        &self,
        candidates: I,
        matcher: &mut Matcher,
        weights: &PickerFieldWeights,
    ) -> Option<u32>
    where
        I: IntoIterator<Item = &'a PickerCachedField>,
    {
        let mut best = None;

        for candidate in candidates {
            let Some(base_score) = self.pattern.score(candidate.haystack.slice(..), matcher) else {
                continue;
            };

            let score = base_score.saturating_mul(weights.weight(&candidate.key))
                + field_match_bonus(&self.text, &candidate.value);
            best = Some(best.map_or(score, |current: u32| current.max(score)));
        }

        best
    }
}

impl PickerEntrySearchCache {
    fn from_entry(entry: &PickerEntry) -> Self {
        Self {
            fields: entry
                .fields
                .iter()
                .map(|field| PickerCachedField {
                    key: field.key.clone(),
                    value: field.value.clone(),
                    haystack: Utf32String::from(field.value.as_str()),
                })
                .collect(),
        }
    }
}

fn split_terms(text: &str) -> Vec<QueryTerm> {
    text.split_whitespace().map(QueryTerm::new).collect()
}

fn build_picker_matcher() -> Matcher {
    let mut config = NucleoConfig::DEFAULT;
    config.prefer_prefix = true;
    Matcher::new(config)
}

fn field_match_bonus(query: &str, value: &str) -> u32 {
    let needle = query.trim();
    if needle.is_empty() {
        return 0;
    }

    let needle_lower = needle.to_lowercase();
    let value_lower = value.to_lowercase();

    if value_lower == needle_lower {
        2_000
    } else if value_lower.starts_with(&needle_lower) {
        900
    } else if value_lower
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|part| !part.is_empty() && part.starts_with(&needle_lower))
    {
        450
    } else if value_lower.contains(&needle_lower) {
        150
    } else {
        0
    }
}

fn case_insensitive_prefix_boundary(candidate: &str, typed: &str) -> Option<usize> {
    let typed_lower = typed.to_lowercase();

    let mut candidate_prefix_lower = String::new();
    for (byte_index, ch) in candidate.char_indices() {
        candidate_prefix_lower.extend(ch.to_lowercase());
        let next_boundary = byte_index + ch.len_utf8();

        if candidate_prefix_lower.len() >= typed_lower.len() {
            return candidate_prefix_lower
                .starts_with(&typed_lower)
                .then_some(next_boundary);
        }

        if !typed_lower.starts_with(&candidate_prefix_lower) {
            return None;
        }
    }

    None
}
