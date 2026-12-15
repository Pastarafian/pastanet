//! Cache-oblivious recursive van Emde Boas static BST layout for PastaDB & vanity lookup indexes.

#[derive(Clone, Debug)]
struct VebNode<K, V> {
    key: K,
    val: V,
    left: Option<usize>,
    right: Option<usize>,
}

/// Static cache-oblivious sorted index arranged in recursive van Emde Boas tree order (`sqrt(N)` subtrees).
#[derive(Clone, Debug)]
pub struct VebIndex<K: Ord + Clone, V: Clone> {
    nodes: Vec<VebNode<K, V>>,
}

impl<K: Ord + Clone, V: Clone> VebIndex<K, V> {
    /// Builds a deduplicated static search tree laid out in recursive van Emde Boas memory order.
    pub fn build(mut entries: Vec<(K, V)>) -> Self {
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let mut deduped: Vec<(K, V)> = Vec::with_capacity(entries.len());
        for (k, v) in entries {
            if let Some(last) = deduped.last_mut() {
                if last.0 == k {
                    last.1 = v;
                    continue;
                }
            }
            deduped.push((k, v));
        }

        let mut nodes = Vec::with_capacity(deduped.len());
        if !deduped.is_empty() {
            let height = (usize::BITS - deduped.len().leading_zeros()) as usize;
            Self::build_veb_slice(&deduped, height, &mut nodes);
        }
        Self { nodes }
    }

    /// Recursively emits a balanced BST slice into `nodes` using the van Emde Boas top/bottom split.
    fn build_veb_slice(
        sorted: &[(K, V)],
        max_height: usize,
        nodes: &mut Vec<VebNode<K, V>>,
    ) -> Option<usize> {
        if sorted.is_empty() {
            return None;
        }
        if sorted.len() == 1 || max_height <= 1 {
            let mid = sorted.len() / 2;
            let my_idx = nodes.len();
            nodes.push(VebNode {
                key: sorted[mid].0.clone(),
                val: sorted[mid].1.clone(),
                left: None,
                right: None,
            });
            let left_idx = Self::build_veb_slice(&sorted[..mid], 1, nodes);
            let right_idx = Self::build_veb_slice(&sorted[mid + 1..], 1, nodes);
            nodes[my_idx].left = left_idx;
            nodes[my_idx].right = right_idx;
            return Some(my_idx);
        }

        // Split tree height h into top_h = floor(h/2) and bottom subtrees anchored at top leaves.
        let bottom_h = max_height / 2;
        let top_h = max_height - bottom_h;
        Self::emit_top_then_bottoms(sorted, top_h, bottom_h, nodes)
    }

    fn emit_top_then_bottoms(
        sorted: &[(K, V)],
        top_levels_left: usize,
        bottom_h: usize,
        nodes: &mut Vec<VebNode<K, V>>,
    ) -> Option<usize> {
        if sorted.is_empty() {
            return None;
        }
        if top_levels_left == 0 {
            return Self::build_veb_slice(sorted, bottom_h, nodes);
        }

        // First collect the top tree nodes level by level via recursive vEB order,
        // and store slices to recurse on for the bottom subtrees contiguously afterward.
        let mut bottom_slots: Vec<(&[(K, V)], usize, bool)> = Vec::new();
        let root_idx = Self::emit_top_recursive(
            sorted,
            top_levels_left,
            nodes,
            &mut bottom_slots,
        )?;
        for (slice, parent_idx, is_left) in bottom_slots {
            let child = Self::build_veb_slice(slice, bottom_h, nodes);
            if is_left {
                nodes[parent_idx].left = child;
            } else {
                nodes[parent_idx].right = child;
            }
        }
        Some(root_idx)
    }

    fn emit_top_recursive<'a>(
        sorted: &'a [(K, V)],
        depth_remaining: usize,
        nodes: &mut Vec<VebNode<K, V>>,
        bottom_slots: &mut Vec<(&'a [(K, V)], usize, bool)>,
    ) -> Option<usize> {
        if sorted.is_empty() || depth_remaining == 0 {
            return None;
        }
        let mid = sorted.len() / 2;
        let my_idx = nodes.len();
        nodes.push(VebNode {
            key: sorted[mid].0.clone(),
            val: sorted[mid].1.clone(),
            left: None,
            right: None,
        });
        if depth_remaining == 1 {
            if !sorted[..mid].is_empty() {
                bottom_slots.push((&sorted[..mid], my_idx, true));
            }
            if !sorted[mid + 1..].is_empty() {
                bottom_slots.push((&sorted[mid + 1..], my_idx, false));
            }
        } else {
            let left = Self::emit_top_recursive(&sorted[..mid], depth_remaining - 1, nodes, bottom_slots);
            let right = Self::emit_top_recursive(&sorted[mid + 1..], depth_remaining - 1, nodes, bottom_slots);
            nodes[my_idx].left = left;
            nodes[my_idx].right = right;
        }
        Some(my_idx)
    }

    /// Searches the cache-oblivious recursive vEB layout in `O(log N)` comparisons / `O(log_B N)` misses.
    pub fn search(&self, key: &K) -> Option<&V> {
        let mut cur = if self.nodes.is_empty() { None } else { Some(0usize) };
        while let Some(idx) = cur {
            let node = &self.nodes[idx];
            match key.cmp(&node.key) {
                std::cmp::Ordering::Equal => return Some(&node.val),
                std::cmp::Ordering::Less => cur = node.left,
                std::cmp::Ordering::Greater => cur = node.right,
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn veb_index_finds_all_inserted_keys_and_dedups() {
        let mut items: Vec<(String, u64)> = (0..129)
            .map(|i| (format!("key-{i:03}"), i as u64 * 10))
            .collect();
        items.push(("key-042".to_string(), 999));
        let idx = VebIndex::build(items);
        assert_eq!(idx.search(&"key-042".to_string()), Some(&999));
        assert_eq!(idx.search(&"key-000".to_string()), Some(&0));
        assert_eq!(idx.search(&"key-128".to_string()), Some(&1280));
        assert_eq!(idx.search(&"missing".to_string()), None);
    }
}
