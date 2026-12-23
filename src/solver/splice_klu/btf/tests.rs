//! Unit tests for the block triangular form internals.

use super::*;

/// [BTF] Hopcroft-Karp finds the perfect matching greedy missed
///
/// **Given** columns [[0, 1], [0]]: the greedy start matches column 0 to
/// row 0 and leaves column 1 free
/// **When** `maximum_transversal` is called
/// **Then** the exact matching is col [1, 0] / row [1, 0] after the
/// augmenting path 1 -> 0 -> row 1
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `maximum_transversal`
///   (kills the tuple replacements, `dist[col] + 1`, the `found |=`/`|`
///   fold, `!found`, and the `col < n` / `col += 1` scan bounds)
#[test]
fn maximum_transversal_augments_the_greedy_matching() {
    let columns = vec![vec![0, 1], vec![0]];
    let (col_match, row_match) = maximum_transversal(2, &columns);
    assert_eq!(col_match, vec![Some(1), Some(0)]);
    assert_eq!(row_match, vec![Some(1), Some(0)]);
}

/// [BTF] BFS relaxation only enqueues a matched column once
///
/// **Given** row_match = [None, Some(1)] and dist = [MAX, MAX]
/// **When** `bfs_relax` visits free row 0 and then matched row 1 twice
/// **Then** it returns true for the free row without touching dist, and
/// false for row 1 while setting dist[1] = 2 exactly once
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `bfs_relax`
///   (kills the true/false return replacements and `dist == MAX` -> `!=`:
///   the already-layered column must not be re-enqueued)
#[test]
fn bfs_relax_layers_matched_columns_once() {
    let row_match = [None, Some(1)];
    let mut dist = [usize::MAX, usize::MAX];
    let mut queue = VecDeque::new();

    assert!(bfs_relax(0, 2, &mut dist, &row_match, &mut queue));
    assert_eq!(dist, [usize::MAX, usize::MAX]);
    assert!(queue.is_empty());

    assert!(!bfs_relax(1, 2, &mut dist, &row_match, &mut queue));
    assert_eq!(dist, [usize::MAX, 2]);
    assert_eq!(queue, VecDeque::from([1]));

    assert!(!bfs_relax(1, 5, &mut dist, &row_match, &mut queue));
    assert_eq!(dist, [usize::MAX, 2]);
    assert_eq!(queue, VecDeque::from([1]));
}

/// [BTF] Augmenting follows the layered graph and flips the path
///
/// **Given** columns [[0, 1], [0]], dist [1, 0] and the greedy matching
/// col [0, -] / row [0, -]
/// **When** `augment(1, ...)` is called
/// **Then** it returns true and the matching becomes col [1, 0] /
/// row [1, 0]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `augment`
///   (kills the true/false return replacements and the
///   `dist[next] == dist[col] + 1` guard replacements: only the layered
///   edge 1 -> 0 is followed)
#[test]
fn augment_finds_the_layered_path() {
    let columns = vec![vec![0, 1], vec![0]];
    let dist = [1, 0];
    let mut col_match = vec![Some(0), None];
    let mut row_match = vec![Some(0), None];

    assert!(augment(1, &columns, &dist, &mut col_match, &mut row_match));
    assert_eq!(col_match, vec![Some(1), Some(0)]);
    assert_eq!(row_match, vec![Some(1), Some(0)]);
}

/// [BTF] Augmenting returns false when no layered path exists
///
/// **Given** columns [[0], [0]], dist [MAX, 0] and col [0, -] / row [0, -]
/// **When** `augment(1, ...)` exhausts the stack
/// **Then** it returns false and the matching is unchanged
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `augment`
///   (kills the true return replacement and `edge >= len` -> `<`: popping
///   the exhausted frame must not index past the column entries)
#[test]
fn augment_reports_a_dead_end() {
    let columns = vec![vec![0], vec![0]];
    let dist = [usize::MAX, 0];
    let mut col_match = vec![Some(0), None];
    let mut row_match = vec![Some(0), None];

    assert!(!augment(1, &columns, &dist, &mut col_match, &mut row_match));
    assert_eq!(col_match, vec![Some(0), None]);
    assert_eq!(row_match, vec![Some(0), None]);
}

/// [BTF] Flipping a path rewrites every edge in reverse
///
/// **Given** an all-9 matching and the path [(1, 0), (2, 1)]
/// **When** `flip_path` is called
/// **Then** col [9, 0, 1] and row [1, 2] hold the flipped edges
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `flip_path`
///   (kills the no-op replacement: every path edge must be written)
#[test]
fn flip_path_rewrites_the_edges() {
    let mut col_match = vec![Some(9), Some(9), Some(9)];
    let mut row_match = vec![Some(9), Some(9)];
    flip_path(&[(1, 0), (2, 1)], &mut col_match, &mut row_match);
    assert_eq!(col_match, vec![Some(9), Some(0), Some(1)]);
    assert_eq!(row_match, vec![Some(1), Some(2)]);
}

/// [BTF] Components are Kosaraju SCCs with a cycle and a feeder
///
/// **Given** graph 0 <-> 1, 2 -> 1 with reverse 0 <- 1, 2 <- 1
/// **When** `components` is called
/// **Then** it returns ([1, 1, 0], 2): {0,1} is one component, {2} another
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `components`
///   (kills the tuple replacements, both loop-bound pairs, `start += 1`,
///   `index -= 1`, the `visited`/`component` conditions and `count += 1`)
#[test]
fn components_marks_cycles_and_feeders() {
    let graph = vec![vec![1], vec![0], vec![1]];
    let reverse = vec![vec![1], vec![0, 2], vec![]];
    assert_eq!(components(3, &graph, &reverse), (vec![1, 1, 0], 2));
}

/// [BTF] Depth-first search posts nodes in finishing order
///
/// **Given** the DAG 0 -> [1, 2], 1 -> [3]
/// **When** `depth_first(0, ...)` is called
/// **Then** the order is exactly [3, 1, 2, 0]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `depth_first`
///   (kills the no-op replacement and `edge >= len` -> `<`: the exhausted
///   frame must pop instead of indexing past the node's edges)
#[test]
fn depth_first_posts_in_finishing_order() {
    let graph = vec![vec![1, 2], vec![3], vec![], vec![]];
    let mut visited = vec![false; 4];
    let mut order = Vec::new();
    depth_first(0, &graph, &mut visited, &mut order);
    assert_eq!(order, vec![3, 1, 2, 0]);
    assert_eq!(visited, vec![true; 4]);
}

/// [BTF] A component visit marks the whole reverse-reachable set
///
/// **Given** reverse 0 <- 1, 2 <- 1 and count 5
/// **When** `visit_component(0, ...)` is called
/// **Then** every node carries component 5
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `visit_component`
///   (kills the no-op replacement and `component[next] == MAX` -> `!=`:
///   unvisited nodes must be marked and pushed)
#[test]
fn visit_component_marks_reachable_nodes() {
    let reverse = vec![vec![1], vec![0, 2], vec![]];
    let mut component = vec![usize::MAX; 3];
    visit_component(0, &reverse, &mut component, 5);
    assert_eq!(component, vec![5, 5, 5]);
}

/// [BTF] Singular patterns fall back to the identity with one block
///
/// **Given** columns [[0], [0]] (no perfect transversal)
/// **When** `block_triangular_form` is called
/// **Then** both permutations are the identity and there is one block
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `block_triangular_form`
///   (kills deleting `!` in `!perfect`: a singular pattern must not go on
///   to the matching-graph stage)
#[test]
fn block_triangular_form_singular_is_identity() {
    let btf = block_triangular_form(2, &[vec![0], vec![0]]);
    assert_eq!(btf.row_perm, vec![0, 1]);
    assert_eq!(btf.col_perm, vec![0, 1]);
    assert_eq!(btf.blocks, vec![(0, 2)]);
}

/// [BTF] A diagonal pattern splits into one block per variable
///
/// **Given** a 3x3 diagonal pattern
/// **When** `block_triangular_form` is called
/// **Then** the blocks are [(0,1), (1,2), (2,3)] in that order
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `block_triangular_form`
///   (kills `component[col] == block` -> `!=`: each block collects its own
///   column; also pins the block order)
#[test]
fn block_triangular_form_diagonal_blocks() {
    let columns: Vec<Vec<usize>> = (0..3).map(|i| vec![i]).collect();
    let btf = block_triangular_form(3, &columns);
    assert_eq!(btf.blocks, vec![(0, 1), (1, 2), (2, 3)]);
    assert_eq!(btf.col_perm, vec![0, 1, 2]);
    assert_eq!(btf.row_perm, vec![0, 1, 2]);
    assert_eq!(btf.block_count(), 3);
}

/// [BTF] An even number of free rows must not cancel the BFS discovery
///
/// **Given** columns [[0, 1, 2], [0], [0]]: the greedy matching is col0-row0,
/// leaving columns 1 and 2 free, and the BFS reaches column 0 whose edges
/// touch two free rows 1 and 2
/// **When** `maximum_transversal` is called
/// **Then** the exact matching is col [1, 0, -] / row [1, 0, -]: column 1
/// augments through row 0 and column 2 stays free
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/btf.rs` - `maximum_transversal`
///   (kills `fold`'s `|` -> `^` and -> `&`: two free rows in one column must
///   keep `found` true, not toggle it back to false or clear it)
#[test]
fn maximum_transversal_two_free_rows_keep_found() {
    let columns = vec![vec![0, 1, 2], vec![0], vec![0]];
    let (col_match, row_match) = maximum_transversal(3, &columns);
    assert_eq!(col_match, vec![Some(1), Some(0), None]);
    assert_eq!(row_match, vec![Some(1), Some(0), None]);
}
