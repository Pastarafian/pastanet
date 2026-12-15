//! True Suurballe-Tarjan shortest-augmenting-path solver for 2 node- and edge-disjoint mesh paths.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// Directed weighted edge in a PastaNet mesh topology.
#[derive(Clone, Debug)]
pub struct MeshEdge {
    pub from: usize,
    pub to: usize,
    pub cost: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SplitEdge {
    from: usize,
    to: usize,
    weight: i64,
    orig_from: Option<usize>,
    orig_to: Option<usize>,
}

fn dijkstra_potentials(
    total_nodes: usize,
    adj: &[Vec<(usize, i64)>],
    src: usize,
) -> (Vec<i64>, Vec<Option<usize>>) {
    let mut dist = vec![i64::MAX; total_nodes];
    let mut prev = vec![None; total_nodes];
    let mut pq = BinaryHeap::new();
    dist[src] = 0;
    pq.push(Reverse((0i64, src)));

    while let Some(Reverse((d, u))) = pq.pop() {
        if d > dist[u] {
            continue;
        }
        for &(v, w) in &adj[u] {
            let nd = d.saturating_add(w);
            if nd < dist[v] {
                dist[v] = nd;
                prev[v] = Some(u);
                pq.push(Reverse((nd, v)));
            }
        }
    }
    (dist, prev)
}

fn reconstruct_node_path(prev: &[Option<usize>], src: usize, dst: usize) -> Option<Vec<usize>> {
    if src == dst {
        return Some(vec![src]);
    }
    prev[dst]?;
    let mut path = Vec::new();
    let mut cur = Some(dst);
    while let Some(n) = cur {
        path.push(n);
        if n == src {
            break;
        }
        cur = prev[n];
    }
    if path.last().copied() != Some(src) {
        return None;
    }
    path.reverse();
    Some(path)
}

/// Computes two edge- and intermediate-node-disjoint mesh paths from `src` to `dst`
/// via Suurballe node-splitting and residual-edge augmentation with Johnson potentials.
pub fn find_disjoint_paths(
    num_nodes: usize,
    edges: &[MeshEdge],
    src: usize,
    dst: usize,
) -> Option<(Vec<usize>, Vec<usize>)> {
    if num_nodes < 2 || src >= num_nodes || dst >= num_nodes || src == dst {
        return None;
    }

    // Node split: for every vertex v, v_in = 2*v, v_out = 2*v + 1.
    // Source enters at src_out, sink ends at dst_in.
    let split_nodes = num_nodes * 2;
    let src_split = src * 2 + 1;
    let dst_split = dst * 2;

    let mut all_edges: Vec<SplitEdge> = Vec::new();
    let mut edge_lookup: HashSet<(usize, usize)> = HashSet::new();

    for v in 0..num_nodes {
        if v != src && v != dst {
            all_edges.push(SplitEdge {
                from: v * 2,
                to: v * 2 + 1,
                weight: 0,
                orig_from: None,
                orig_to: None,
            });
        }
    }
    for e in edges {
        if e.from >= num_nodes || e.to >= num_nodes || e.from == e.to {
            continue;
        }
        all_edges.push(SplitEdge {
            from: e.from * 2 + 1,
            to: e.to * 2,
            weight: e.cost as i64,
            orig_from: Some(e.from),
            orig_to: Some(e.to),
        });
    }

    let mut adj1 = vec![Vec::new(); split_nodes];
    for se in &all_edges {
        adj1[se.from].push((se.to, se.weight));
    }

    let (dist1, prev1) = dijkstra_potentials(split_nodes, &adj1, src_split);
    if dist1[dst_split] == i64::MAX {
        return None;
    }
    let p1_split = reconstruct_node_path(&prev1, src_split, dst_split)?;

    let mut p1_used: HashSet<(usize, usize)> = HashSet::new();
    for w in p1_split.windows(2) {
        p1_used.insert((w[0], w[1]));
    }

    // Build residual graph with non-negative Johnson reduced weights w'(u,v) = w(u,v) + pi[u] - pi[v].
    let mut adj_res = vec![Vec::new(); split_nodes];
    for se in &all_edges {
        let u = se.from;
        let v = se.to;
        if dist1[u] == i64::MAX || dist1[v] == i64::MAX {
            continue;
        }
        if p1_used.contains(&(u, v)) {
            // Reversed zero-cost residual edge v -> u
            adj_res[v].push((u, 0i64));
        } else {
            let reduced = se.weight + dist1[u] - dist1[v];
            if reduced >= 0 {
                adj_res[u].push((v, reduced));
            }
        }
    }

    let (dist2, prev2) = dijkstra_potentials(split_nodes, &adj_res, src_split);
    if dist2[dst_split] == i64::MAX {
        return None;
    }
    let p2_split = reconstruct_node_path(&prev2, src_split, dst_split)?;

    // Symmetric difference of split edges removes reversed edges canceled between P1 and P2.
    let mut active_split_edges: HashMap<(usize, usize), usize> = HashMap::new();
    let add_or_cancel = |map: &mut HashMap<(usize, usize), usize>, u: usize, v: usize| {
        if let Some(cnt) = map.get_mut(&(v, u)) {
            if *cnt > 1 {
                *cnt -= 1;
            } else {
                map.remove(&(v, u));
            }
        } else {
            *map.entry((u, v)).or_insert(0) += 1;
        }
    };
    for w in p1_split.windows(2) {
        add_or_cancel(&mut active_split_edges, w[0], w[1]);
    }
    for w in p2_split.windows(2) {
        add_or_cancel(&mut active_split_edges, w[0], w[1]);
    }

    // Extract original directed edges surviving in the symmetric difference.
    let mut orig_adj: HashMap<usize, Vec<usize>> = HashMap::new();
    for (u_s, v_s) in active_split_edges.keys().copied() {
        // Real mesh edges run from (u_orig*2 + 1) to (v_orig*2).
        if (u_s % 2) == 1 && (v_s % 2) == 0 {
            let u_orig = u_s / 2;
            let v_orig = v_s / 2;
            if u_orig != v_orig && edge_lookup.insert((u_orig, v_orig)) {
                orig_adj.entry(u_orig).or_default().push(v_orig);
            }
        }
    }

    let first_hops = orig_adj.get(&src)?.clone();
    if first_hops.len() < 2 {
        return None;
    }

    let mut trace = |start_next: usize| -> Option<Vec<usize>> {
        let mut path = vec![src, start_next];
        let mut cur = start_next;
        let mut guard = 0usize;
        while cur != dst {
            guard += 1;
            if guard > num_nodes {
                return None;
            }
            let nexts = orig_adj.get_mut(&cur)?;
            if nexts.is_empty() {
                return None;
            }
            cur = nexts.remove(0);
            path.push(cur);
        }
        Some(path)
    };

    let path_a = trace(first_hops[0])?;
    let path_b = trace(first_hops[1])?;
    Some((path_a, path_b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suurballe_finds_disjoint_routes_including_trap_graph() {
        // 1. Standard diamond graph
        let diamond = vec![
            MeshEdge { from: 0, to: 1, cost: 2 },
            MeshEdge { from: 1, to: 4, cost: 2 },
            MeshEdge { from: 0, to: 2, cost: 3 },
            MeshEdge { from: 2, to: 3, cost: 2 },
            MeshEdge { from: 3, to: 4, cost: 2 },
            MeshEdge { from: 1, to: 2, cost: 1 },
        ];
        let (p1, p2) = find_disjoint_paths(5, &diamond, 0, 4).expect("two disjoint paths");
        let mid1: HashSet<_> = p1[1..p1.len() - 1].iter().copied().collect();
        let mid2: HashSet<_> = p2[1..p2.len() - 1].iter().copied().collect();
        assert!(mid1.is_disjoint(&mid2));

        // 2. Classic Suurballe Trap Graph:
        // First shortest path is 0 -> 1 -> 2 -> 3 (cost 3).
        // Naive greedy Dijkstra deleting (1->2) finds NO second path,
        // even though disjoint pair (0 -> 1 -> 3) and (0 -> 2 -> 3) exists!
        let trap = vec![
            MeshEdge { from: 0, to: 1, cost: 1 },
            MeshEdge { from: 1, to: 2, cost: 1 },
            MeshEdge { from: 2, to: 3, cost: 1 },
            MeshEdge { from: 1, to: 3, cost: 5 },
            MeshEdge { from: 0, to: 2, cost: 5 },
        ];
        let (tp1, tp2) = find_disjoint_paths(4, &trap, 0, 3).expect("trap must resolve via residual reversal");
        let tmid1: HashSet<_> = tp1[1..tp1.len() - 1].iter().copied().collect();
        let tmid2: HashSet<_> = tp2[1..tp2.len() - 1].iter().copied().collect();
        assert!(tmid1.is_disjoint(&tmid2));
        assert_eq!(tmid1.len() + tmid2.len(), 2);
    }
}
