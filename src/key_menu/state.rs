//! Content types for a prefix-key menu.

/// One key and its description in a [`KeyMenuData`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyMenuEntry {
    pub key: String,
    pub description: String,
}

impl KeyMenuEntry {
    pub fn new(key: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            description: description.into(),
        }
    }
}

/// The content of a prefix-key menu, such as Helix's `goto` popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyMenuData {
    pub title: String,
    pub entries: Vec<KeyMenuEntry>,
}

impl KeyMenuData {
    pub fn new<K, T>(
        title: impl Into<String>,
        entries: impl IntoIterator<Item = (K, T)>,
    ) -> Self
    where
        K: Into<String>,
        T: Into<String>,
    {
        Self {
            title: title.into(),
            entries: entries
                .into_iter()
                .map(|(key, description)| KeyMenuEntry::new(key, description))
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

    pub fn entry(&self, key: &str) -> Option<&KeyMenuEntry> {
        self.entries.iter().find(|entry| entry.key == key)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}
