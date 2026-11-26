// src/navigation/buffer.rs
use crate::FocusWrap;
use crate::navigation::{PaneId, PaneSession, PaneSplit, WorkspaceState};

/// The buffer list (`history`), the active buffer, and the pane workspace.
///
/// Buffers and panes are related but separate:
///
/// - Buffer operations ([`update_history`](Self::update_history),
///   [`switch_buffer`](Self::switch_buffer),
///   [`close_active_buffer`](Self::close_active_buffer)) change the active
///   buffer and show it in the active pane.
/// - Pane operations ([`split_active_pane`](Self::split_active_pane),
///   [`close_active_pane`](Self::close_active_pane),
///   [`focus_next_pane`](Self::focus_next_pane), …) change the panes and then
///   select the active pane's view as the active buffer *if it is in the buffer
///   list*. They never add to the buffer list, so a pane can show a view that
///   is not a buffer (a preview or inspector). While such a pane is active,
///   [`get_active_view`](Self::get_active_view) keeps reporting the last active
///   buffer and [`active_pane_view`](Self::active_pane_view) reports the pane's
///   view.
///
/// For pane changes that should not touch the buffer selection at all, use the
/// methods on [`workspace`](Self::workspace) directly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferState<V, S = ()> {
    pub history: Vec<V>,
    pub active_index: usize,
    pub workspace: WorkspaceState<V, S>,
}

impl<V: Clone + PartialEq> BufferState<V> {
    pub fn new(initial_view: V) -> Self {
        Self::new_with_pane_state(initial_view, ())
    }
}

impl<V: Clone + PartialEq, S> BufferState<V, S> {
    pub fn new_with_pane_state(initial_view: V, initial_state: S) -> Self {
        Self {
            history: vec![initial_view.clone()],
            active_index: 0,
            workspace: WorkspaceState::new_with_pane_state(initial_view, initial_state),
        }
    }

    /// Make `view` the active buffer, adding it to the buffer list when it is
    /// not there yet, and show it in the active pane.
    pub fn update_history(&mut self, view: V) {
        match self.history.iter().position(|candidate| candidate == &view) {
            Some(position) => self.active_index = position,
            None => {
                self.history.push(view.clone());
                self.active_index = self.history.len() - 1;
            }
        }
        self.sync_active_pane_to_active_buffer();
    }

    /// The active buffer: `history[active_index]`.
    ///
    /// This is the same view as [`active_pane_view`](Self::active_pane_view)
    /// unless the active pane shows a view that is not in the buffer list.
    pub fn get_active_view(&self) -> Option<&V> {
        self.history.get(self.active_index)
    }

    /// The view shown in the active pane. This is the view the runtime builds
    /// the current page from.
    pub fn active_pane_view(&self) -> Option<&V> {
        self.workspace.active_view()
    }

    pub fn is_split(&self) -> bool {
        self.workspace.is_split()
    }

    pub fn split_direction(&self) -> Option<PaneSplit> {
        self.workspace.split
    }

    pub fn active_pane_index(&self) -> usize {
        self.workspace.active_pane
    }

    pub fn panes(&self) -> &[PaneSession<V, S>] {
        &self.workspace.panes
    }

    /// Split the active pane with a new pane showing `view` with `state`, make
    /// it active, and select `view` as the active buffer if it is in the buffer
    /// list. Returns the new pane's id.
    pub fn split_active_pane_with(&mut self, split: PaneSplit, view: V, state: S) -> Option<PaneId> {
        let pane_id = self.workspace.split_active_pane_with(split, view, state)?;
        self.sync_active_history_to_active_pane();
        Some(pane_id)
    }

    /// Close the active pane and select the newly active pane's view as the
    /// active buffer if it is in the buffer list. Returns `false` when only one
    /// pane is left.
    pub fn close_active_pane(&mut self) -> bool {
        if self.workspace.close_active_pane().is_none() {
            return false;
        }
        self.sync_active_history_to_active_pane();
        true
    }

    /// Close the pane `pane_id` and select the active pane's view as the active
    /// buffer if it is in the buffer list. Returns `false` when the pane does
    /// not exist or is the last one.
    pub fn close_pane(&mut self, pane_id: PaneId) -> bool {
        if self.workspace.close_pane(pane_id).is_none() {
            return false;
        }
        self.sync_active_history_to_active_pane();
        true
    }

    /// Activate the next pane and select its view as the active buffer if it is
    /// in the buffer list.
    pub fn focus_next_pane(&mut self, wrap: FocusWrap) -> bool {
        if !self.workspace.focus_next_pane(wrap) {
            return false;
        }
        self.sync_active_history_to_active_pane();
        true
    }

    /// Activate the previous pane and select its view as the active buffer if
    /// it is in the buffer list.
    pub fn focus_previous_pane(&mut self, wrap: FocusWrap) -> bool {
        if !self.workspace.focus_previous_pane(wrap) {
            return false;
        }
        self.sync_active_history_to_active_pane();
        true
    }

    /// Activate the pane `pane_id` and select its view as the active buffer if
    /// it is in the buffer list.
    pub fn focus_pane(&mut self, pane_id: PaneId) -> bool {
        if !self.workspace.focus_pane(pane_id) {
            return false;
        }
        self.sync_active_history_to_active_pane();
        true
    }

    /// Show the active buffer in the active pane.
    pub fn sync_active_pane_to_active_buffer(&mut self) {
        let Some(view) = self.get_active_view().cloned() else {
            return;
        };
        if let Some(pane) = self.workspace.active_pane_mut() {
            pane.view = view;
        }
    }

    /// Select the active pane's view as the active buffer when it is in the
    /// buffer list. Never adds to the buffer list. Returns whether the view was
    /// found.
    pub fn sync_active_history_to_active_pane(&mut self) -> bool {
        let Some(view) = self.workspace.active_view() else {
            return false;
        };
        match self.history.iter().position(|candidate| candidate == view) {
            Some(position) => {
                self.active_index = position;
                true
            }
            None => false,
        }
    }

    /// Show `to` in every pane currently showing `from`.
    pub fn replace_workspace_view(&mut self, from: &V, to: V) {
        self.workspace.replace_view(from, to);
    }

    /// Moves to the next or previous buffer, applying `wrap` at the ends.
    /// Returns `false` when there is no other buffer to move to.
    pub fn switch_buffer(&mut self, forward: bool, wrap: FocusWrap) -> bool {
        let len = self.history.len();
        if len <= 1 {
            return false;
        }
        self.active_index = wrap.step(self.active_index, len, forward);
        self.sync_active_pane_to_active_buffer();
        true
    }

    /// Close the active buffer and show its replacement in the active pane
    /// and any other pane that showed the closed buffer.
    pub fn close_active_buffer(&mut self, fallback: V) -> Option<V> {
        if self.history.is_empty() {
            self.history.push(fallback);
            self.active_index = 0;
            self.sync_active_pane_to_active_buffer();
            return None;
        }

        self.active_index = self.active_index.min(self.history.len() - 1);
        let closed = self.history.remove(self.active_index);
        if self.history.is_empty() {
            self.history.push(fallback);
        }
        self.active_index = self.active_index.min(self.history.len() - 1);
        self.sync_active_pane_to_active_buffer();
        let replacement = self.history[self.active_index].clone();
        self.replace_workspace_view(&closed, replacement);
        Some(closed)
    }
}

impl<V: Clone + PartialEq, S: Default> BufferState<V, S> {
    /// Split the active pane: the new pane shows the same view with
    /// `S::default()` state and becomes active. Returns `false` when there is
    /// no active pane.
    pub fn split_active_pane(&mut self, split: PaneSplit) -> bool {
        let Some(view) = self.workspace.active_view().cloned() else {
            return false;
        };
        self.split_active_pane_with(split, view, S::default()).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum View {
        Home,
        Document,
        Inspector,
    }

    #[test]
    fn closing_a_buffer_replaces_its_view_in_sibling_panes() {
        let mut buffer = BufferState::new_with_pane_state(View::Home, 10);
        buffer.update_history(View::Document);
        buffer.split_active_pane_with(PaneSplit::Vertical, View::Document, 20);
        let inspector = buffer
            .split_active_pane_with(PaneSplit::Horizontal, View::Inspector, 30)
            .unwrap();
        assert!(buffer.focus_previous_pane(FocusWrap::Clamp));

        assert_eq!(buffer.close_active_buffer(View::Home), Some(View::Document));
        assert_eq!(buffer.history, [View::Home]);
        assert!(buffer.focus_pane(PaneId(0)));
        assert_eq!(buffer.active_pane_view(), Some(&View::Home));
        assert_eq!(buffer.get_active_view(), Some(&View::Home));
        assert_eq!(buffer.workspace.active_pane().unwrap().state, 10);
        assert_eq!(buffer.workspace.pane(inspector).unwrap().view, View::Inspector);
        assert_eq!(buffer.history, [View::Home]);
    }

    #[test]
    fn closing_a_buffer_clamps_an_invalid_active_index() {
        let mut buffer = BufferState::new(View::Home);
        buffer.update_history(View::Document);
        buffer.active_index = usize::MAX;

        assert_eq!(buffer.close_active_buffer(View::Inspector), Some(View::Document));
        assert_eq!(buffer.active_index, 0);
        assert_eq!(buffer.history, [View::Home]);
        assert_eq!(buffer.active_pane_view(), Some(&View::Home));
    }

    #[test]
    fn inspector_panes_leave_buffer_history_intact_when_split_and_focused() {
        let mut buffer = BufferState::new_with_pane_state(View::Home, 10_u32);
        buffer.split_active_pane_with(PaneSplit::Vertical, View::Home, 20).unwrap();
        buffer.update_history(View::Document);
        let history = buffer.history.clone();
        let active_index = buffer.active_index;
        let inspector = buffer
            .split_active_pane_with(PaneSplit::Vertical, View::Inspector, 30)
            .unwrap();
        assert_eq!(buffer.history, history);
        assert_eq!(buffer.active_index, active_index);
        assert_eq!(buffer.active_pane_view(), Some(&View::Inspector));
        assert_eq!(buffer.get_active_view(), Some(&View::Document));

        for (pane, active) in [
            (View::Home, View::Home),
            (View::Document, View::Document),
            (View::Inspector, View::Document),
        ].into_iter().cycle().take(6) {
            assert!(buffer.focus_next_pane(FocusWrap::Wrap));
            assert_eq!(buffer.active_pane_view(), Some(&pane));
            assert_eq!(buffer.get_active_view(), Some(&active));
            assert_eq!(buffer.history, history);
        }
        assert!(buffer.focus_previous_pane(FocusWrap::Wrap));
        assert!(buffer.focus_pane(inspector));
        assert_eq!(buffer.active_index, active_index);
        assert_eq!(buffer.history, history);
    }

    #[test]
    fn direct_workspace_operations_preserve_buffer_selection_and_history() {
        let mut buffer = BufferState::new_with_pane_state(View::Home, 10_u32);
        buffer.update_history(View::Document);
        let history = buffer.history.clone();
        let active_index = buffer.active_index;
        let workspace = &mut buffer.workspace;
        let inspector = workspace
            .split_active_pane_with(PaneSplit::Vertical, View::Inspector, 30)
            .unwrap();
        let other = workspace
            .split_active_pane_with(PaneSplit::Horizontal, View::Home, 20)
            .unwrap();

        assert!(workspace.focus_pane(inspector));
        assert_eq!(workspace.close_pane(PaneId(0)).unwrap().view, View::Document);
        assert_eq!(workspace.active_pane().unwrap().pane_id, inspector);
        assert_eq!(workspace.split, Some(PaneSplit::Horizontal));

        let unknown = PaneId(100);
        assert!(!workspace.focus_pane(unknown));
        assert_eq!(workspace.close_pane(unknown), None);
        assert_eq!(workspace.close_pane(other).unwrap().state, 20);
        assert_eq!(workspace.split, None);
        assert_eq!(workspace.close_pane(inspector), None);
        assert_eq!(workspace.close_active_pane(), None);
        assert_eq!(workspace.active_pane().unwrap().pane_id, inspector);
        assert_eq!(buffer.history, history);
        assert_eq!(buffer.active_index, active_index);
    }
}
