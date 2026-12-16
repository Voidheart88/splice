use std::ops::{Index, IndexMut};

/// A structure representing triples of an element.
///
/// Each triple consists of a row a col and a value. The struct has a compile-time
/// fixed capacity `N`, but `length` tracks the actual number of valid elements currently stored.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Triples<T, const N: usize> {
    length: usize,
    data: [(usize, usize, T); N],
}

impl<T: Copy + Default, const N: usize> Triples<T, N> {
    pub fn new(initial_data: &[(usize, usize, T)]) -> Self {
        assert!(
            initial_data.len() <= N,
            "Initial data length exceeds the capacity N."
        );
        let mut data_array: [(usize, usize, T); N] = [(0, 0, T::default()); N];
        initial_data
            .iter()
            .enumerate()
            .for_each(|(i, &item)| data_array[i] = item);

        Self {
            length: initial_data.len(),
            data: data_array,
        }
    }

    /// Returns the full fixed-capacity data array (test inspection only).
    ///
    /// Production code must use [`Self::as_slice`], which exposes only the
    /// valid entries - the unfixed capacity slots default to `(0, 0, T::default())`.
    #[cfg(test)]
    pub(crate) const fn data(&self) -> [(usize, usize, T); N] {
        self.data
    }

    pub const fn len(&self) -> usize {
        self.length
    }

    pub fn as_slice(&self) -> &[(usize, usize, T)] {
        &self.data[..self.length]
    }

    pub const fn is_empty(&self) -> bool {
        self.length == 0
    }
}

impl<T: Copy + Default, const N: usize> Index<usize> for Triples<T, N> {
    type Output = (usize, usize, T);

    fn index(&self, index: usize) -> &Self::Output {
        if index >= self.length {
            panic!(
                "Index {} out of bounds for Triples with length {}",
                index, self.length
            );
        }
        &self.data[index]
    }
}

impl<T: Copy + Default, const N: usize> IndexMut<usize> for Triples<T, N> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        if index >= self.length {
            panic!(
                "Index {} out of bounds for Triples with length {}",
                index, self.length
            );
        }
        &mut self.data[index]
    }
}

pub struct TriplesIter<'a, T, const N: usize> {
    triples: &'a Triples<T, N>,
    current: usize,
}

impl<'a, T, const N: usize> Iterator for TriplesIter<'a, T, N> {
    type Item = &'a (usize, usize, T);

    fn next(&mut self) -> Option<Self::Item> {
        if self.current < self.triples.length {
            let item = &self.triples.data[self.current];
            self.current += 1;
            Some(item)
        } else {
            None
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.triples.length - self.current;
        (remaining, Some(remaining))
    }
}

impl<T, const N: usize> ExactSizeIterator for TriplesIter<'_, T, N> {
    fn len(&self) -> usize {
        self.triples.length - self.current
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a Triples<T, N> {
    type Item = &'a (usize, usize, T);
    type IntoIter = TriplesIter<'a, T, N>;

    fn into_iter(self) -> Self::IntoIter {
        TriplesIter {
            triples: self,
            current: 0,
        }
    }
}

/// The `(row, col)` stamp positions of one element.
///
/// Unlike [`Triples`], this carries no values - only the structural
/// positions an element stamps into the matrix. The struct has a
/// compile-time fixed capacity `N`; `length` tracks the actual number
/// of valid entries.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StampIndices<const N: usize> {
    length: usize,
    data: [(usize, usize); N],
}

impl<const N: usize> StampIndices<N> {
    pub fn new(initial_data: &[(usize, usize)]) -> Self {
        assert!(
            initial_data.len() <= N,
            "Initial data length exceeds the capacity N."
        );
        let mut data_array: [(usize, usize); N] = [(0, 0); N];
        initial_data
            .iter()
            .enumerate()
            .for_each(|(i, &item)| data_array[i] = item);

        Self {
            length: initial_data.len(),
            data: data_array,
        }
    }

    pub const fn data(&self) -> [(usize, usize); N] {
        self.data
    }

    pub fn as_slice(&self) -> &[(usize, usize)] {
        &self.data[..self.length]
    }

    pub fn to_vec(&self) -> Vec<(usize, usize)> {
        self.data[..self.length].to_vec()
    }
}

#[cfg(test)]
//Some Methods solely for Testing
impl<const N: usize> StampIndices<N> {
    pub fn len(&self) -> usize {
        self.length
    }
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }
}
