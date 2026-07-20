//! Generic completion entries and selection state.

use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionEntry {
    pub value: String,
    pub description: String,
    pub insert_text: String,
}

impl CompletionEntry {
    pub fn new(value: impl Into<String>, description: impl Into<String>) -> Self {
        let value = value.into();
        Self {
            insert_text: value.clone(),
            value,
            description: description.into(),
        }
    }

    pub fn with_insert_text(mut self, insert_text: impl Into<String>) -> Self {
        self.insert_text = insert_text.into();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompletionMenuData {
    entries: Vec<CompletionEntry>,
    selected: usize,
}

impl CompletionMenuData {
    pub fn new(entries: impl IntoIterator<Item = CompletionEntry>) -> Self {
        Self {
            entries: entries.into_iter().collect(),
            selected: 0,
        }
    }

    pub fn entries(&self) -> &[CompletionEntry] {
        &self.entries
    }

    pub fn set_entries(&mut self, entries: impl IntoIterator<Item = CompletionEntry>) {
        self.entries = entries.into_iter().collect();
        self.selected = 0;
    }

    pub fn selected_index(&self) -> Option<usize> {
        (!self.entries.is_empty()).then_some(self.selected)
    }

    pub fn selected_entry(&self) -> Option<&CompletionEntry> {
        self.entries.get(self.selected)
    }

    pub fn select_next(&mut self) {
        if !self.entries.is_empty() {
            self.selected = (self.selected + 1) % self.entries.len();
        }
    }

    pub fn select_previous(&mut self) {
        if !self.entries.is_empty() {
            self.selected = self
                .selected
                .checked_sub(1)
                .unwrap_or(self.entries.len() - 1);
        }
    }

    pub fn visible_range(&self, max_rows: usize) -> Range<usize> {
        if self.entries.is_empty() || max_rows == 0 {
            return 0..0;
        }

        let end = self
            .entries
            .len()
            .min(self.selected.saturating_add(1).max(max_rows));
        end.saturating_sub(max_rows)..end
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.selected = 0;
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(count: usize) -> CompletionMenuData {
        CompletionMenuData::new(
            (0..count).map(|index| CompletionEntry::new(index.to_string(), String::new())),
        )
    }

    #[test]
    fn selection_wraps_in_both_directions() {
        let mut menu = menu(3);
        menu.select_previous();
        assert_eq!(menu.selected_index(), Some(2));
        menu.select_next();
        assert_eq!(menu.selected_index(), Some(0));
    }

    #[test]
    fn visible_range_follows_the_selection() {
        let mut menu = menu(8);
        for _ in 0..6 {
            menu.select_next();
        }

        assert_eq!(menu.visible_range(4), 3..7);
    }

    #[test]
    fn replacing_entries_resets_selection() {
        let mut menu = menu(3);
        menu.select_next();
        menu.set_entries([CompletionEntry::new("write", "Save")]);

        assert_eq!(menu.selected_index(), Some(0));
        assert_eq!(menu.selected_entry().unwrap().value, "write");
    }
}
