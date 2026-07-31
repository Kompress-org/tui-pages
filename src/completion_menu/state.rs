//! Generic completion entries and selection state.

use std::ops::Range;
use canvas::{
    InteractionIntent, InteractionMovement, Rows, RowsBoundaryBehavior, RowsOutcome,
    RowsSelectionAfterChange,
};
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
    rows: Rows<CompletionEntry>,
    preferred_value_width: usize,
}

impl CompletionMenuData {
    pub fn new(entries: impl IntoIterator<Item = CompletionEntry>) -> Self {
        let mut data = Self::default();
        data.set_entries(entries);
        data
    }

    pub fn entries(&self) -> &[CompletionEntry] {
        self.rows.entries()
    }

    pub fn rows(&self) -> &Rows<CompletionEntry> {
        &self.rows
    }

    pub fn set_entries(&mut self, entries: impl IntoIterator<Item = CompletionEntry>) {
        let entries = entries.into_iter().collect::<Vec<_>>();
        self.preferred_value_width = self.preferred_value_width.max(
            entries
                .iter()
                .map(|entry| UnicodeWidthStr::width(entry.value.as_str()))
                .max()
                .unwrap_or(0),
        );
        self.rows
            .replace(entries, RowsSelectionAfterChange::First);
        self.rows.set_boundary(RowsBoundaryBehavior::Wrap);
    }

    pub fn preferred_value_width(&self) -> usize {
        self.preferred_value_width
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.rows.selected_visible_index()
    }

    pub fn selected_entry(&self) -> Option<&CompletionEntry> {
        self.rows.selected()
    }

    pub fn handle(&mut self, intent: InteractionIntent) -> RowsOutcome {
        self.rows.handle(intent)
    }

    pub fn select_next(&mut self) {
        self.handle(InteractionIntent::Move(InteractionMovement::Next));
    }

    pub fn select_previous(&mut self) {
        self.handle(InteractionIntent::Move(InteractionMovement::Previous));
    }

    pub fn visible_range(&self, max_rows: usize) -> Range<usize> {
        self.rows.visible_range(max_rows)
    }

    pub fn clear(&mut self) {
        self.rows.clear();
        self.preferred_value_width = 0;
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn len(&self) -> usize {
        self.rows.visible_len()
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
