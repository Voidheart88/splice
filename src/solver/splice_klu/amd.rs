//! Fill-reducing minimum-degree ordering.
//!
//! Exact minimum-degree elimination with fill simulation on the symmetric
//! structure `A + A^T`. Ordering runs once per matrix - the BTF blocks of a
//! circuit are usually small - so this simple form wins over the
//! quotient-graph machinery of full AMD. The pivot search uses a lazily
//! invalidated binary heap so it stays scalable on the larger blocks.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::btf::Btf;

/// Minimum-degree elimination order of a symmetric pattern.
///
/// `adjacency[i]` lists the neighbours of node `i` (symmetric, without self
/// loops). Returns `order`, where `order[k]` is the node eliminated k-th.
#[must_use]
pub fn minimum_degree_order(n: usize, adjacency: &[Vec<usize>]) -> Vec<usize> {
    // Working graph with simulated fill, sorted and deduplicated.
    let mut graph: Vec<Vec<usize>> = adjacency
        .iter()
        .map(|neighbours| {
            let mut sorted = neighbours.clone();
            sorted.sort_unstable();
            sorted.dedup();
            sorted
        })
        .collect();

    let mut eliminated = vec![false; n];
    let mut order = Vec::with_capacity(n);
    let mut heap: BinaryHeap<Reverse<(usize, usize)>> = (0..n)
        .map(|node| Reverse((graph[node].len(), node)))
        .collect();

    while order.len() < n {
        let Some(Reverse((degree, pivot))) = heap.pop() else {
            break;
        };
        // Skip stale entries: the node was eliminated or its degree changed.
        if eliminated[pivot] || degree != graph[pivot].len() {
            continue;
        }
        eliminated[pivot] = true;
        order.push(pivot);

        // Fill: the neighbours become a clique, and the pivot disappears.
        let neighbours = graph[pivot].clone();
        neighbours.iter().for_each(|&a| {
            neighbours
                .iter()
                .filter(|&&b| b != a)
                .for_each(|&b| insert_sorted(&mut graph[a], b));
            graph[a].retain(|&node| node != pivot);
            heap.push(Reverse((graph[a].len(), a)));
        });
    }
    order
}

/// Inserts `node` into a sorted list unless it is already there.
fn insert_sorted(list: &mut Vec<usize>, node: usize) {
    if let Err(position) = list.binary_search(&node) {
        list.insert(position, node);
    }
}

/// Minimum-degree ordering of every BTF block, in permuted local indices.
///
/// The blocks are independent, so each gets its own ordering; the returned
/// vector follows `btf.blocks`.
#[must_use]
pub fn block_orderings(btf: &Btf, columns: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let n = btf.col_perm.len();
    if n == 0 {
        return Vec::new();
    }
    let mut col_pos = vec![0; n];
    btf.col_perm
        .iter()
        .enumerate()
        .for_each(|(new, &old)| col_pos[old] = new);
    let mut row_pos = vec![0; n];
    btf.row_perm
        .iter()
        .enumerate()
        .for_each(|(new, &old)| row_pos[old] = new);

    // Block of every permuted index.
    let mut block_of = vec![0; n];
    btf.blocks
        .iter()
        .enumerate()
        .for_each(|(block, &(start, end))| {
            (start..end).for_each(|index| block_of[index] = block);
        });

    // Symmetric structure of each block (local indices).
    let mut adjacency: Vec<Vec<Vec<usize>>> = btf
        .blocks
        .iter()
        .map(|&(start, end)| vec![Vec::new(); end - start])
        .collect();
    columns.iter().enumerate().for_each(|(col, rows)| {
        rows.iter().for_each(|&row| {
            let (new_col, new_row) = (col_pos[col], row_pos[row]);
            let block = block_of[new_col];
            if block_of[new_row] != block {
                return;
            }
            let start = btf.blocks[block].0;
            let (a, b) = (new_col - start, new_row - start);
            if a != b {
                adjacency[block][a].push(b);
                adjacency[block][b].push(a);
            }
        });
    });

    adjacency
        .iter()
        .map(|block| minimum_degree_order(block.len(), block))
        .collect()
}

#[cfg(test)]
mod tests;
