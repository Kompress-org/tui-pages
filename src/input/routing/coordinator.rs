use crossterm::event::KeyEvent;

use crate::input::{InputHint, KeyChord};

use super::{LayerOwner, LayerResult};

/// Result of routing one key across all eligible input layers.
pub(crate) enum RoutingResult<A, O> {
    Waiting {
        hints: Vec<InputHint<A>>,
        quit_requested: bool,
    },
    Handled {
        output: O,
        quit_requested: bool,
    },
    Cancelled {
        quit_requested: bool,
    },
    Unclaimed {
        text_chord: Option<KeyChord>,
        quit_requested: bool,
    },
}

/// Owns all state that exists between keys while multiple input layers are
/// considering the same sequence.
#[derive(Debug, Clone, Default)]
pub(crate) struct InputRouter {
    prefix: Vec<KeyChord>,
    pending: Vec<LayerOwner>,
}

impl InputRouter {
    pub(crate) fn prefix(&self) -> &[KeyChord] {
        &self.prefix
    }

    pub(crate) fn is_active(&self) -> bool {
        !self.pending.is_empty()
    }

    pub(crate) fn reset(&mut self) {
        self.prefix.clear();
        self.pending.clear();
    }

    pub(crate) fn route<A, O, E, C, Run, Abandon>(
        &mut self,
        key: KeyEvent,
        order: Vec<LayerOwner>,
        context: &mut C,
        mut run: Run,
        mut abandon: Abandon,
    ) -> Result<RoutingResult<A, O>, E>
    where
        Run: FnMut(&mut C, LayerOwner) -> Result<LayerResult<A, O>, E>,
        Abandon: FnMut(&mut C, &[LayerOwner]),
    {
        let chord = KeyChord::from_event(&key);
        let mut quit_requested = false;
        let mut text_chord = None;
        let mut offered = Vec::new();

        if !self.pending.is_empty() {
            let owners = std::mem::take(&mut self.pending);
            let mut still_pending = Vec::new();
            let mut hints = Vec::new();
            let mut sequence_died = false;

            for (position, owner) in owners.iter().copied().enumerate() {
                offered.push(owner);
                let result = match run(context, owner) {
                    Ok(result) => result,
                    Err(error) => {
                        abandon(context, &owners);
                        self.reset();
                        return Err(error);
                    }
                };
                match result {
                    LayerResult::Pending(layer_hints) => {
                        still_pending.push(owner);
                        collect_hints(layer_hints, &mut hints);
                    }
                    LayerResult::Handled(output) => {
                        abandon(context, &still_pending);
                        abandon(context, &owners[position + 1..]);
                        self.reset();
                        return Ok(RoutingResult::Handled {
                            output,
                            quit_requested,
                        });
                    }
                    LayerResult::Dropped => sequence_died = true,
                    LayerResult::Ignored(layer_chord, layer_quit_requested) => {
                        text_chord = layer_chord.or(text_chord);
                        quit_requested |= layer_quit_requested;
                    }
                }
            }

            if !still_pending.is_empty() {
                self.pending = still_pending;
                self.prefix.push(chord);
                return Ok(RoutingResult::Waiting {
                    hints,
                    quit_requested,
                });
            }

            self.prefix.clear();
            if sequence_died {
                return Ok(RoutingResult::Cancelled { quit_requested });
            }
        }

        let mut pending = Vec::new();
        let mut hints = Vec::new();
        for owner in order {
            if offered.contains(&owner) {
                continue;
            }
            let result = match run(context, owner) {
                Ok(result) => result,
                Err(error) => {
                    abandon(context, &pending);
                    self.reset();
                    return Err(error);
                }
            };
            match result {
                LayerResult::Pending(layer_hints) => {
                    pending.push(owner);
                    collect_hints(layer_hints, &mut hints);
                }
                LayerResult::Handled(output) => {
                    abandon(context, &pending);
                    self.reset();
                    return Ok(RoutingResult::Handled {
                        output,
                        quit_requested,
                    });
                }
                // Unreachable in practice: the keymap only reports a dead
                // sequence from a non-empty tracker, and this loop runs only
                // layers that were not already holding a prefix.
                LayerResult::Dropped => {}
                LayerResult::Ignored(layer_chord, layer_quit_requested) => {
                    text_chord = layer_chord.or(text_chord);
                    quit_requested |= layer_quit_requested;
                }
            }
        }

        if pending.is_empty() {
            self.reset();
            Ok(RoutingResult::Unclaimed {
                text_chord,
                quit_requested,
            })
        } else {
            self.prefix.clear();
            self.prefix.push(chord);
            self.pending = pending;
            Ok(RoutingResult::Waiting {
                hints,
                quit_requested,
            })
        }
    }
}

fn collect_hints<A>(layer_hints: Vec<InputHint<A>>, hints: &mut Vec<InputHint<A>>) {
    for hint in layer_hints {
        if hints.iter().any(|existing| existing.key == hint.key) {
            continue;
        }
        hints.push(hint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(ch: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE)
    }

    #[test]
    fn canvas_only_prefix_is_owned_by_the_router() {
        let mut router = InputRouter::default();
        let result = router
            .route(
                key('g'),
                vec![LayerOwner::Hook(0), LayerOwner::Keymap],
                &mut (),
                |_, owner| {
                    Ok::<_, ()>(match owner {
                        LayerOwner::Hook(0) => LayerResult::<(), ()>::Pending(Vec::new()),
                        _ => LayerResult::Ignored(None, false),
                    })
                },
                |_, _| {},
            )
            .unwrap();

        assert!(matches!(result, RoutingResult::Waiting { .. }));
        assert_eq!(
            router.prefix(),
            &[KeyChord::new(KeyCode::Char('g'), KeyModifiers::NONE)]
        );
        assert!(router.is_active());
    }

    #[test]
    fn errors_abandon_every_owner_and_clear_the_prefix() {
        let mut router = InputRouter::default();
        router.pending = vec![LayerOwner::Keymap, LayerOwner::Hook(0)];
        router.prefix = vec![KeyChord::new(KeyCode::Char('g'), KeyModifiers::NONE)];
        let mut abandoned = Vec::new();

        let result = router.route(
            key('d'),
            Vec::new(),
            &mut abandoned,
            |_, _| Err::<LayerResult<(), ()>, _>("handler failed"),
            |abandoned, owners| abandoned.extend_from_slice(owners),
        );

        assert_eq!(result.err(), Some("handler failed"));
        assert_eq!(abandoned, vec![LayerOwner::Keymap, LayerOwner::Hook(0)]);
        assert!(router.prefix().is_empty());
        assert!(!router.is_active());
    }
}
