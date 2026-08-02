#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionLayerIndex(usize);

impl ActionLayerIndex {
    pub(crate) const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn position(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionLayerRegistry<L> {
    layers: Vec<L>,
}

impl<L> ActionLayerRegistry<L> {
    pub fn new(layers: impl IntoIterator<Item = L>) -> Self {
        Self {
            layers: layers.into_iter().collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.layers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    pub fn get(&self, index: ActionLayerIndex) -> Option<&L> {
        self.layers.get(index.position())
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &L> {
        self.layers.iter()
    }
}

impl<L> Default for ActionLayerRegistry<L> {
    fn default() -> Self {
        Self { layers: Vec::new() }
    }
}

impl<L, const N: usize> From<[L; N]> for ActionLayerRegistry<L> {
    fn from(layers: [L; N]) -> Self {
        Self::new(layers)
    }
}
