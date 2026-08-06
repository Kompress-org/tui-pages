// src/input/sequence.rs
use crate::input::KeyChord;
use std::time::{Duration, Instant};

/// Expiration policy for an unfinished multi-key sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceTimeout {
    /// Keep waiting until the sequence resolves or is explicitly reset.
    Disabled,
    /// Reset the sequence after this much inactivity.
    After(Duration),
}

impl From<u64> for SequenceTimeout {
    fn from(timeout_ms: u64) -> Self {
        Self::After(Duration::from_millis(timeout_ms))
    }
}

#[derive(Debug, Clone)]
pub struct ChordSequenceTracker {
    sequence: Vec<KeyChord>,
    last_input: Option<Instant>,
    timeout: SequenceTimeout,
}

impl ChordSequenceTracker {
    pub fn new(timeout: impl Into<SequenceTimeout>) -> Self {
        Self {
            sequence: Vec::new(),
            last_input: None,
            timeout: timeout.into(),
        }
    }

    pub fn add(&mut self, chord: KeyChord) {
        self.sequence.push(chord);
        self.last_input = Some(Instant::now());
    }

    pub fn get(&self) -> &[KeyChord] {
        &self.sequence
    }

    pub fn is_empty(&self) -> bool {
        self.sequence.is_empty()
    }

    pub fn reset(&mut self) {
        self.sequence.clear();
        self.last_input = None;
    }

    pub fn maybe_expire(&mut self) {
        let expired = match (self.timeout, self.last_input) {
            (SequenceTimeout::After(timeout), Some(last)) => last.elapsed() > timeout,
            (SequenceTimeout::Disabled, _) | (_, None) => false,
        };
        if expired {
            self.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyModifiers};

    fn chord() -> KeyChord {
        KeyChord::new(KeyCode::Char('g'), KeyModifiers::empty())
    }

    #[test]
    fn disabled_timeout_keeps_an_old_sequence_pending() {
        let mut tracker = ChordSequenceTracker::new(SequenceTimeout::Disabled);
        tracker.add(chord());
        tracker.last_input = Some(Instant::now() - Duration::from_secs(60));

        tracker.maybe_expire();

        assert_eq!(tracker.get(), &[chord()]);
    }

    #[test]
    fn duration_timeout_expires_an_old_sequence() {
        let mut tracker = ChordSequenceTracker::new(SequenceTimeout::After(Duration::from_secs(1)));
        tracker.add(chord());
        tracker.last_input = Some(Instant::now() - Duration::from_secs(2));

        tracker.maybe_expire();

        assert!(tracker.is_empty());
    }
}
