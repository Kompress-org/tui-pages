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

    pub fn get(&self, index: usize) -> Option<&L> {
        self.layers.get(index)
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
