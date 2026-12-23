//! Block triangular form (BTF) preprocessing for the supernodal solver.
//!
//! Circuit matrices are unsymmetric but usually permute to block upper
//! triangular form with many small diagonal blocks (Dulmage-Mendelsohn
//! decomposition). Each block is factorized on its own - the single largest
//! win of a KLU-style solver on circuit matrices.
//!
//! Pipeline: maximum transversal (Hopcroft-Karp) -> strongly connected
//! components of the matching graph -> block order (the first block of the
//! permuted matrix is solved last).

use std::collections::VecDeque;

/// One diagonal block: the index range `[start, end)` of the permuted matrix.
pub type Block = (usize, usize);

/// Block triangular form of a square matrix pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Btf {
    /// Row permutation: `row_perm[new] = old`.
    pub row_perm: Vec<usize>,
    /// Column permutation: `col_perm[new] = old`.
    pub col_perm: Vec<usize>,
    /// Diagonal blocks, indexed by position in the permuted matrix.
    pub blocks: Vec<Block>,
}

impl Btf {
    /// Number of diagonal blocks.
    #[must_use]
    pub const fn block_count(&self) -> usize {
        self.blocks.len()
    }
}

/// Computes the BTF permutation of a square pattern.
///
/// `columns[j]` lists the rows with an entry in column `j`. Without a
/// perfect transversal the matrix is structurally singular: the identity
/// permutation and one block are returned and the numeric factorization
/// reports the singularity.
#[must_use]
pub fn block_triangular_form(n: usize, columns: &[Vec<usize>]) -> Btf {
    let identity = || Btf {
        row_perm: (0..n).collect(),
        col_perm: (0..n).collect(),
        blocks: if n == 0 { Vec::new() } else { vec![(0, n)] },
    };

    let (col_match, row_match) = maximum_transversal(n, columns);
    let perfect = col_match
        .iter()
        .chain(row_match.iter())
        .all(Option::is_some);
    if !perfect {
        return identity();
    }

    // Matching graph: column -> column matched to one of its rows.
    let mut graph = vec![Vec::new(); n];
    let mut reverse = vec![Vec::new(); n];
    columns.iter().enumerate().for_each(|(col, rows)| {
        rows.iter().for_each(|&row| {
            if let Some(next) = row_match[row] {
                graph[col].push(next);
                reverse[next].push(col);
            }
        });
    });

    let (component, count) = components(n, &graph, &reverse);

    // Blocks in reverse topological order: a block upper triangular matrix
    // never has entries below its diagonal blocks.
    let mut col_perm = Vec::with_capacity(n);
    let mut blocks = Vec::with_capacity(count);
    (0..count).rev().for_each(|block| {
        let start = col_perm.len();
        (0..n)
            .filter(|&col| component[col] == block)
            .for_each(|col| col_perm.push(col));
        blocks.push((start, col_perm.len()));
    });

    let row_perm = col_perm
        .iter()
        .map(|&col| col_match[col].unwrap_or_default())
        .collect();
    Btf {
        row_perm,
        col_perm,
        blocks,
    }
}

/// Maximum transversal of the bipartite graph (columns -> rows) by
/// Hopcroft-Karp: `(col_match, row_match)`.
fn maximum_transversal(
    n: usize,
    columns: &[Vec<usize>],
) -> (Vec<Option<usize>>, Vec<Option<usize>>) {
    let mut col_match: Vec<Option<usize>> = vec![None; n];
    let mut row_match: Vec<Option<usize>> = vec![None; n];

    // Greedy start: every column takes its first free row.
    (0..n).for_each(|col| {
        if let Some(&row) = columns[col].iter().find(|&&row| row_match[row].is_none()) {
            col_match[col] = Some(row);
            row_match[row] = Some(col);
        }
    });

    let mut dist = vec![0usize; n];
    let mut queue = VecDeque::new();
    loop {
        // BFS layering from the free columns.
        queue.clear();
        (0..n).for_each(|col| {
            if col_match[col].is_none() {
                dist[col] = 0;
                queue.push_back(col);
            } else {
                dist[col] = usize::MAX;
            }
        });
        let mut found = false;
        while let Some(col) = queue.pop_front() {
            let next = dist[col] + 1;
            found |= columns[col].iter().fold(false, |found_row, &row| {
                found_row | bfs_relax(row, next, &mut dist, &row_match, &mut queue)
            });
        }
        if !found {
            break;
        }
        // Augment along the layered graph from every free column.
        let mut col = 0;
        while col < n {
            if col_match[col].is_none() {
                augment(col, columns, &dist, &mut col_match, &mut row_match);
            }
            col += 1;
        }
    }
    (col_match, row_match)
}

/// Relaxes one edge of the Hopcroft-Karp BFS: `true` when a free row is
/// reachable from `row`.
fn bfs_relax(
    row: usize,
    next_dist: usize,
    dist: &mut [usize],
    row_match: &[Option<usize>],
    queue: &mut VecDeque<usize>,
) -> bool {
    row_match[row].is_none_or(|matched_col| {
        if dist[matched_col] == usize::MAX {
            dist[matched_col] = next_dist;
            queue.push_back(matched_col);
        }
        false
    })
}

/// Finds one augmenting path from `start` within the layered graph.
fn augment(
    start: usize,
    columns: &[Vec<usize>],
    dist: &[usize],
    col_match: &mut [Option<usize>],
    row_match: &mut [Option<usize>],
) -> bool {
    // Stack of (column, next edge) and the (column, row) edges taken.
    let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
    let mut path: Vec<(usize, usize)> = Vec::new();
    while let Some(&(col, edge)) = stack.last() {
        if edge >= columns[col].len() {
            stack.pop();
            path.truncate(stack.len().saturating_sub(1));
            continue;
        }
        if let Some(top) = stack.last_mut() {
            top.1 += 1;
        }
        let row = columns[col][edge];
        match row_match[row] {
            None => {
                // Close the path and flip every taken edge.
                col_match[col] = Some(row);
                row_match[row] = Some(col);
                flip_path(&path, col_match, row_match);
                return true;
            }
            Some(next) if dist[next] == dist[col] + 1 => {
                path.push((col, row));
                stack.push((next, 0));
            }
            Some(_) => {}
        }
    }
    false
}

/// Flips the matching along an augmenting path.
fn flip_path(
    path: &[(usize, usize)],
    col_match: &mut [Option<usize>],
    row_match: &mut [Option<usize>],
) {
    path.iter().rev().for_each(|&(path_col, path_row)| {
        col_match[path_col] = Some(path_row);
        row_match[path_row] = Some(path_col);
    });
}

/// Strongly connected components (Kosaraju) in topological order of the
/// condensation: `(component of each node, component count)`.
fn components(n: usize, graph: &[Vec<usize>], reverse: &[Vec<usize>]) -> (Vec<usize>, usize) {
    // First pass: finishing order on `graph`.
    let mut visited = vec![false; n];
    let mut order = Vec::with_capacity(n);
    let mut start = 0;
    while start < n {
        if !visited[start] {
            depth_first(start, graph, &mut visited, &mut order);
        }
        start += 1;
    }

    // Second pass on the reversed graph in reverse finishing order.
    let mut component = vec![usize::MAX; n];
    let mut count = 0;
    let mut index = order.len();
    while index > 0 {
        index -= 1;
        let start = order[index];
        if component[start] == usize::MAX {
            visit_component(start, reverse, &mut component, count);
            count += 1;
        }
    }
    (component, count)
}

/// Iterative DFS from `start`, appending nodes to `order` when finished.
fn depth_first(start: usize, graph: &[Vec<usize>], visited: &mut [bool], order: &mut Vec<usize>) {
    visited[start] = true;
    let mut stack = vec![(start, 0usize)];
    while let Some(&(node, edge)) = stack.last() {
        if edge >= graph[node].len() {
            order.push(node);
            stack.pop();
            continue;
        }
        if let Some(top) = stack.last_mut() {
            top.1 += 1;
        }
        let next = graph[node][edge];
        if visited[next] {
            continue;
        }
        visited[next] = true;
        stack.push((next, 0));
    }
}

/// Marks one component of the reversed graph with `count`.
fn visit_component(start: usize, reverse: &[Vec<usize>], component: &mut [usize], count: usize) {
    component[start] = count;
    let mut stack = vec![start];
    while let Some(node) = stack.pop() {
        reverse[node].iter().for_each(|&next| {
            if component[next] == usize::MAX {
                component[next] = count;
                stack.push(next);
            }
        });
    }
}

#[cfg(test)]
mod tests;
