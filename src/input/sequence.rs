// src/input/sequence.rs
use crate::input::KeyChord;

/// The chord prefix typed so far toward a multi-key binding.
///
/// A prefix has no clock. Once a sequence starts it waits indefinitely for the
/// chord that resolves it; it ends by matching a binding, by matching nothing,
/// or by being reset — never by elapsed time.
#[derive(Debug, Clone, Default)]
pub struct ChordSequenceTracker {
    sequence: Vec<KeyChord>,
}

impl ChordSequenceTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, chord: KeyChord) {
        self.sequence.push(chord);
    }

    pub fn get(&self) -> &[KeyChord] {
        &self.sequence
    }

    pub fn is_empty(&self) -> bool {
        self.sequence.is_empty()
    }

    pub fn reset(&mut self) {
        self.sequence.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyModifiers};

    fn chord(ch: char) -> KeyChord {
        KeyChord::new(KeyCode::Char(ch), KeyModifiers::empty())
    }

    #[test]
    fn a_prefix_accumulates_without_any_expiry() {
        let mut tracker = ChordSequenceTracker::new();
        tracker.add(chord('g'));
        tracker.add(chord('d'));

        assert_eq!(tracker.get(), &[chord('g'), chord('d')]);
    }

    #[test]
    fn reset_drops_the_prefix() {
        let mut tracker = ChordSequenceTracker::new();
        tracker.add(chord('g'));
        tracker.reset();

        assert!(tracker.is_empty());
    }
}
