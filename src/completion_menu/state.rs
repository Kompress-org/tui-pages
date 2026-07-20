//! Generic completion entries and selection state.

use std::ops::Range;
use unicode_width::UnicodeWidthStr;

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
    preferred_value_width: usize,
}

impl CompletionMenuData {
    pub fn new(entries: impl IntoIterator<Item = CompletionEntry>) -> Self {
        let mut data = Self::default();
        data.set_entries(entries);
        data
    }

    pub fn entries(&self) -> &[CompletionEntry] {
        &self.entries
    }

    pub fn set_entries(&mut self, entries: impl IntoIterator<Item = CompletionEntry>) {
        self.entries = entries.into_iter().collect();
        self.preferred_value_width = self.preferred_value_width.max(
            self.entries
                .iter()
                .map(|entry| UnicodeWidthStr::width(entry.value.as_str()))
                .max()
                .unwrap_or(0),
        );
        self.selected = 0;
    }

    pub fn preferred_value_width(&self) -> usize {
        self.preferred_value_width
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
        self.preferred_value_width = 0;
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

    #[test]
    fn filtering_preserves_the_full_menu_value_width() {
        let mut menu = CompletionMenuData::new([
            CompletionEntry::new("q", "Quit"),
            CompletionEntry::new("write-quit-all", "Save and exit"),
        ]);
        let full_width = menu.preferred_value_width();

        menu.set_entries([CompletionEntry::new("q", "Quit")]);

        assert_eq!(menu.preferred_value_width(), full_width);
    }
}
