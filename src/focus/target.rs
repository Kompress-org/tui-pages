/// Stable identity of a page-level input component. Field indices remain
/// owned by that component and are never page focus identities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct ComponentId(pub usize);

/// Stable identity of a page navigation section, distinct from its item count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct SectionId(pub usize);

// src/focus/target.rs
/// A focusable element of a page.
///
/// `O` is the application's control identity type, shared by buttons, custom
/// controls, and named overlays. Use an enum such as `Control::SaveButton` or
/// `Control::CommandBar`; sections and components use distinct typed identities. Collection items
/// retain their section-owned indices. Apps without named controls can use `()`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum FocusTarget<O = ()> {
    Component(ComponentId),
    InternalComponent(ComponentId),
    Button(O),
    Section(SectionId),
    SectionItem {
        section: SectionId,
        item: usize,
    },
    /// Focus on an open [`OverlayFocus::Simple`](crate::focus::OverlayFocus::Simple)
    /// overlay, such as a picker, palette, or command bar. Its widget owns its
    /// own selection.
    Overlay(O),
    /// Focus on item `N` of the open indexed choice modal
    /// ([`OverlayFocus::Modal`](crate::focus::OverlayFocus::Modal)), such as
    /// button `N` of a `DialogData` dialog. Overlays that
    /// own their selection, such as a picker's rows, use
    /// [`Overlay`](Self::Overlay) instead.
    ModalItem(usize),
    Custom(O),
}

impl<O> FocusTarget<O> {
    pub fn component_id(&self) -> Option<ComponentId> {
        match self {
            Self::Component(id) | Self::InternalComponent(id) => Some(*id),
            _ => None,
        }
    }

    pub fn is_canvas(&self) -> bool {
        matches!(
            self,
            FocusTarget::Component(_) | FocusTarget::InternalComponent(_)
        )
    }

    pub fn is_button(&self) -> bool {
        matches!(self, FocusTarget::Button(_))
    }

    pub fn is_overlay(&self) -> bool {
        matches!(self, FocusTarget::Overlay(_) | FocusTarget::ModalItem(_))
    }

    pub fn is_top_level_navigable(&self) -> bool {
        !matches!(self, FocusTarget::InternalComponent(_))
    }
}

impl<O: Clone> FocusTarget<O> {
    /// The overlay identity if this target is an [`Overlay`](FocusTarget::Overlay).
    pub fn to_overlay(&self) -> Option<O> {
        match self {
            FocusTarget::Overlay(kind) => Some(kind.clone()),
            _ => None,
        }
    }
}
