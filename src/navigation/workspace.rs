// src/navigation/workspace.rs
use crate::FocusWrap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PaneId(pub usize);

/// One pane of a [`WorkspaceState`]: a stable identity, the view it shows, and
/// application-owned per-pane state `S` (scroll position, cursor, selection,
/// and so on). `S` defaults to `()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneSession<V, S = ()> {
    pub pane_id: PaneId,
    pub view: V,
    pub state: S,
}

pub type ViewBuffer<V, S = ()> = PaneSession<V, S>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneSplit {
    Vertical,
    Horizontal,
}

/// The pane layout: which panes exist, in order, and which one is active.
///
/// The methods here only manage panes. They never look at a buffer list, so
/// they suit panes that are not buffers — a preview or inspector split, for
/// example. [`BufferState`](crate::BufferState) wraps the same operations and
/// additionally keeps its active buffer pointing at the active pane's view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceState<V, S = ()> {
    pub panes: Vec<PaneSession<V, S>>,
    pub active_pane: usize,
    pub split: Option<PaneSplit>,
    pub next_pane_id: usize,
}

impl<V> WorkspaceState<V> {
    pub fn new(initial_view: V) -> Self {
        Self::new_with_pane_state(initial_view, ())
    }
}

impl<V, S> WorkspaceState<V, S> {
    pub fn new_with_pane_state(initial_view: V, initial_state: S) -> Self {
        Self {
            panes: vec![PaneSession {
                pane_id: PaneId(0),
                view: initial_view,
                state: initial_state,
            }],
            active_pane: 0,
            split: None,
            next_pane_id: 1,
        }
    }

    /// Whether the workspace has more than one pane.
    pub fn is_split(&self) -> bool {
        self.panes.len() > 1
    }

    pub fn active_pane(&self) -> Option<&PaneSession<V, S>> {
        self.panes.get(self.active_pane)
    }

    pub fn active_pane_mut(&mut self) -> Option<&mut PaneSession<V, S>> {
        self.panes.get_mut(self.active_pane)
    }

    /// The view shown in the active pane.
    pub fn active_view(&self) -> Option<&V> {
        self.active_pane().map(|pane| &pane.view)
    }

    pub fn pane(&self, pane_id: PaneId) -> Option<&PaneSession<V, S>> {
        self.panes.iter().find(|pane| pane.pane_id == pane_id)
    }

    pub fn pane_mut(&mut self, pane_id: PaneId) -> Option<&mut PaneSession<V, S>> {
        self.panes.iter_mut().find(|pane| pane.pane_id == pane_id)
    }

    /// The position of `pane_id` in [`panes`](Self::panes).
    pub fn pane_index(&self, pane_id: PaneId) -> Option<usize> {
        self.panes.iter().position(|pane| pane.pane_id == pane_id)
    }

    /// Insert a new pane showing `view` with `state` right after the active
    /// pane, make it active, and set the split direction. Returns the new
    /// pane's id, or `None` when there is no active pane to split.
    pub fn split_active_pane_with(&mut self, split: PaneSplit, view: V, state: S) -> Option<PaneId> {
        if self.active_pane >= self.panes.len() {
            return None;
        }
        let pane_id = PaneId(self.next_pane_id);
        self.next_pane_id += 1;
        let insert_at = self.active_pane + 1;
        self.panes.insert(insert_at, PaneSession { pane_id, view, state });
        self.active_pane = insert_at;
        self.split = Some(split);
        Some(pane_id)
    }

    /// Remove the active pane and return it. The next pane becomes active, or
    /// the previous one when the last pane was closed. The last remaining pane
    /// is never closed: this returns `None` instead.
    pub fn close_active_pane(&mut self) -> Option<PaneSession<V, S>> {
        let index = self.active_pane;
        self.remove_pane_at(index)
    }

    /// Remove the pane `pane_id` and return it, keeping the active pane active
    /// when another pane is closed. Closing the active pane behaves like
    /// [`close_active_pane`](Self::close_active_pane). Returns `None` when the
    /// pane does not exist or is the last remaining pane.
    pub fn close_pane(&mut self, pane_id: PaneId) -> Option<PaneSession<V, S>> {
        let index = self.pane_index(pane_id)?;
        self.remove_pane_at(index)
    }

    /// Make the next pane active, applying `wrap` at the end. Returns `false`
    /// when there is no other pane.
    pub fn focus_next_pane(&mut self, wrap: FocusWrap) -> bool {
        self.step_active_pane(true, wrap)
    }

    /// Make the previous pane active, applying `wrap` at the start. Returns
    /// `false` when there is no other pane.
    pub fn focus_previous_pane(&mut self, wrap: FocusWrap) -> bool {
        self.step_active_pane(false, wrap)
    }

    /// Make the pane `pane_id` active. Returns `false` when it does not exist.
    pub fn focus_pane(&mut self, pane_id: PaneId) -> bool {
        let Some(index) = self.pane_index(pane_id) else {
            return false;
        };
        self.active_pane = index;
        true
    }

    fn step_active_pane(&mut self, forward: bool, wrap: FocusWrap) -> bool {
        let len = self.panes.len();
        if self.active_pane >= len {
            self.active_pane = len.saturating_sub(1);
            return len != 0;
        }
        if len <= 1 {
            return false;
        }
        self.active_pane = wrap.step(self.active_pane, len, forward);
        true
    }

    fn remove_pane_at(&mut self, index: usize) -> Option<PaneSession<V, S>> {
        if self.panes.len() <= 1 || index >= self.panes.len() {
            return None;
        }
        let removed = self.panes.remove(index);
        if index < self.active_pane {
            self.active_pane -= 1;
        }
        if self.active_pane >= self.panes.len() {
            self.active_pane = self.panes.len() - 1;
        }
        if self.panes.len() == 1 {
            self.split = None;
        }
        Some(removed)
    }
}

impl<V: Clone, S: Default> WorkspaceState<V, S> {
    /// Split the active pane: the new pane shows the same view with
    /// `S::default()` state. See [`split_active_pane_with`](Self::split_active_pane_with).
    pub fn split_active_pane(&mut self, split: PaneSplit) -> Option<PaneId> {
        let view = self.active_view()?.clone();
        self.split_active_pane_with(split, view, S::default())
    }
}

impl<V: Clone + PartialEq, S> WorkspaceState<V, S> {
    /// Show `to` in every pane currently showing `from`. Pane state is kept.
    pub fn replace_view(&mut self, from: &V, to: V) {
        for pane in &mut self.panes {
            if &pane.view == from {
                pane.view = to.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_repairs_an_invalid_active_pane_index() {
        let mut workspace = WorkspaceState::new("first");
        workspace.active_pane = usize::MAX;
        workspace.focus_next_pane(FocusWrap::Wrap);
        assert_eq!(workspace.active_view(), Some(&"first"));

        workspace.split_active_pane_with(PaneSplit::Vertical, "last", ());
        workspace.active_pane = usize::MAX;
        assert!(workspace.focus_previous_pane(FocusWrap::Clamp));
        assert_eq!(workspace.active_view(), Some(&"last"));
        workspace.focus_next_pane(FocusWrap::Clamp);
        assert_eq!(workspace.active_view(), Some(&"last"));
        workspace.focus_previous_pane(FocusWrap::Clamp);
        assert_eq!(workspace.active_view(), Some(&"first"));

        workspace.panes.clear();
        workspace.active_pane = usize::MAX;
        assert!(!workspace.focus_next_pane(FocusWrap::Wrap));
        assert_eq!(workspace.active_pane, 0);
    }
}
