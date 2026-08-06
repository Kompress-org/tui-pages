// src/key_menu/state.rs
//! Generic label/value content types for a key menu.

/// One label and its displayed value in a [`KeyMenuData`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyMenuEntry {
    pub label: String,
    pub value: String,
}

impl KeyMenuEntry {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Label/value content displayed by a key menu, such as Helix's `goto` popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyMenuData {
    pub title: String,
    pub entries: Vec<KeyMenuEntry>,
}

impl KeyMenuData {
    pub fn new<L, V>(
        title: impl Into<String>,
        entries: impl IntoIterator<Item = (L, V)>,
    ) -> Self
    where
        L: Into<String>,
        V: Into<String>,
    {
        Self {
            title: title.into(),
            entries: entries
                .into_iter()
                .map(|(label, value)| KeyMenuEntry::new(label, value))
                .collect(),
        }
    }

    pub fn with_entries(
        title: impl Into<String>,
        entries: impl IntoIterator<Item = KeyMenuEntry>,
    ) -> Self {
        Self {
            title: title.into(),
            entries: entries.into_iter().collect(),
        }
    }

    pub fn find_label(&self, label: &str) -> Option<&KeyMenuEntry> {
        self.entries.iter().find(|entry| entry.label == label)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}
