/// Stable identity for an application-owned semantic action layer.
///
/// `tui-pages` knows only the identity and declared order. The application
/// implements the layer's behavior through `TuiActionHandler`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionLayer {
    name: &'static str,
}

impl ActionLayer {
    pub const fn new(name: &'static str) -> Self {
        Self { name }
    }

    pub const fn name(self) -> &'static str {
        self.name
    }
}
