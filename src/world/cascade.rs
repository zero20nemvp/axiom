use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::block::Block;
use crate::world::axiom_set::AxiomSet;

/// A node in the cascade graph — knows what it depends on and what depends on it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CascadeNode {
    pub id: String,
    pub name: String,
    /// Which nested world layer this node belongs to
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// What this node affects (downstream)
    pub dependents: Vec<String>,
    /// What this node needs (upstream)
    pub dependencies: Vec<String>,
    /// Whether this node affects multiple worlds/tenants
    pub shared: bool,
}

/// An edge in the cascade graph: producer → consumer via a shared condition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CascadeEdge {
    pub from: String,
    pub to: String,
    pub via: String,
}

/// Dependency graph built from behavior axioms.
///
/// Directed and bidirectional — every node knows both what it depends on
/// (looking up) and what depends on it (looking down).
/// Cycles are detected immediately — a cycle means a model contradiction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CascadeGraph {
    pub nodes: HashMap<String, CascadeNode>,
    pub edges: Vec<CascadeEdge>,
}

impl CascadeGraph {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            edges: vec![],
        }
    }

    // -----------------------------------------------------------------------
    // Construction
    // -----------------------------------------------------------------------

    /// Build from an AxiomSet — uses behavior axioms' pre/postconditions.
    /// Populates layers from axiom layer fields and detects shared nodes
    /// (nodes whose edges cross layer boundaries).
    pub fn build(axiom_set: &AxiomSet) -> Self {
        let mut graph = Self::new();

        // Index producers and consumers from behavior axioms
        let mut producers: HashMap<String, Vec<String>> = HashMap::new();
        let mut consumers: HashMap<String, Vec<String>> = HashMap::new();

        for axiom in &axiom_set.active {
            if axiom.block_type != "behavior" {
                continue;
            }

            let id = &axiom.axiom_id;
            graph.add_node(CascadeNode {
                id: id.clone(),
                name: axiom.statement.clone(),
                layer: axiom.layer.clone(),
                dependents: vec![],
                dependencies: vec![],
                shared: false,
            });

            if let Some(ref post) = axiom.postconditions {
                producers
                    .entry(id.clone())
                    .or_default()
                    .extend(post.iter().cloned());
            }
            if let Some(ref pre) = axiom.preconditions {
                consumers
                    .entry(id.clone())
                    .or_default()
                    .extend(pre.iter().cloned());
            }
        }

        // Build condition → producer index
        let mut condition_producers: HashMap<String, Vec<String>> = HashMap::new();
        for (axiom_id, conditions) in &producers {
            for cond in conditions {
                condition_producers
                    .entry(cond.clone())
                    .or_default()
                    .push(axiom_id.clone());
            }
        }

        // For each consumer, find producers that feed it
        for (consumer_id, conditions) in &consumers {
            for cond in conditions {
                if let Some(prods) = condition_producers.get(cond) {
                    for producer_id in prods {
                        if producer_id != consumer_id {
                            graph.add_dependency(producer_id, consumer_id, cond.clone());
                        }
                    }
                }
            }
        }

        // Detect shared nodes — a node is shared when its edges cross layer boundaries
        graph.detect_shared();

        graph
    }

    /// Build from raw chain blocks (backward compat).
    pub fn from_blocks<'a>(blocks: impl Iterator<Item = &'a Block>) -> Self {
        let mut axiom_set = AxiomSet::new();
        for block in blocks {
            axiom_set.apply_block(block);
        }
        Self::build(&axiom_set)
    }

    /// Add a node to the graph.
    pub fn add_node(&mut self, node: CascadeNode) {
        self.nodes.insert(node.id.clone(), node);
    }

    /// Add a dependency edge: `from` produces something `to` consumes.
    /// Updates both nodes' dependent/dependency lists.
    pub fn add_dependency(&mut self, from: &str, to: &str, via: String) {
        self.edges.push(CascadeEdge {
            from: from.to_string(),
            to: to.to_string(),
            via,
        });

        if let Some(node) = self.nodes.get_mut(from) {
            if !node.dependents.contains(&to.to_string()) {
                node.dependents.push(to.to_string());
            }
        }
        if let Some(node) = self.nodes.get_mut(to) {
            if !node.dependencies.contains(&from.to_string()) {
                node.dependencies.push(from.to_string());
            }
        }
    }

    // -----------------------------------------------------------------------
    // Queries (spec interface)
    // -----------------------------------------------------------------------

    /// What depends on this node? (direct dependents)
    pub fn what_depends_on(&self, node_id: &str) -> Vec<&str> {
        self.nodes
            .get(node_id)
            .map(|n| n.dependents.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default()
    }

    /// What does this node affect? (full downstream cascade)
    pub fn what_does_this_affect(&self, node_id: &str) -> Vec<&str> {
        self.full_cascade_for(node_id)
    }

    /// Is it safe to change this node?
    /// Safe if nothing depends on it (no downstream cascade).
    pub fn safe_to_change(&self, node_id: &str) -> bool {
        self.what_depends_on(node_id).is_empty()
    }

    /// Full transitive cascade — all nodes reachable downstream from this node.
    pub fn full_cascade_for(&self, node_id: &str) -> Vec<&str> {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();

        // Seed with direct dependents
        if let Some(node) = self.nodes.get(node_id) {
            for dep in &node.dependents {
                queue.push_back(dep.as_str());
            }
        }

        while let Some(current) = queue.pop_front() {
            if !visited.insert(current) {
                continue;
            }
            if let Some(node) = self.nodes.get(current) {
                for dep in &node.dependents {
                    if !visited.contains(dep.as_str()) {
                        queue.push_back(dep.as_str());
                    }
                }
            }
        }

        visited.into_iter().collect()
    }

    /// All nodes marked as shared.
    pub fn shared_nodes(&self) -> Vec<&str> {
        self.nodes
            .values()
            .filter(|n| n.shared)
            .map(|n| n.id.as_str())
            .collect()
    }

    /// All distinct layers present in the graph.
    pub fn layers(&self) -> Vec<&str> {
        let mut seen = HashSet::new();
        for node in self.nodes.values() {
            if let Some(ref layer) = node.layer {
                seen.insert(layer.as_str());
            }
        }
        seen.into_iter().collect()
    }

    /// All nodes belonging to a given layer.
    pub fn nodes_in_layer(&self, layer: &str) -> Vec<&str> {
        self.nodes
            .values()
            .filter(|n| n.layer.as_deref() == Some(layer))
            .map(|n| n.id.as_str())
            .collect()
    }

    /// Detect shared nodes — a node is shared when its edges cross layer boundaries.
    /// A node whose dependents or dependencies span multiple distinct layers is shared.
    fn detect_shared(&mut self) {
        let shared_ids: Vec<String> = self
            .nodes
            .values()
            .filter(|node| {
                let Some(ref my_layer) = node.layer else {
                    return false;
                };

                // Check if any neighbor is in a different layer
                let neighbors: Vec<&str> = node
                    .dependents
                    .iter()
                    .chain(node.dependencies.iter())
                    .map(|s| s.as_str())
                    .collect();

                for neighbor_id in neighbors {
                    if let Some(neighbor) = self.nodes.get(neighbor_id) {
                        if let Some(ref neighbor_layer) = neighbor.layer {
                            if neighbor_layer != my_layer {
                                return true;
                            }
                        }
                    }
                }
                false
            })
            .map(|n| n.id.clone())
            .collect();

        for id in shared_ids {
            if let Some(node) = self.nodes.get_mut(&id) {
                node.shared = true;
            }
        }
    }

    /// Cascade depth — longest path from this node to a leaf.
    pub fn cascade_depth(&self, node_id: &str) -> usize {
        self.depth_from(node_id, &mut HashSet::new())
    }

    fn depth_from(&self, node_id: &str, visited: &mut HashSet<String>) -> usize {
        if !visited.insert(node_id.to_string()) {
            return 0; // cycle guard
        }

        let max_child = self
            .nodes
            .get(node_id)
            .map(|n| {
                n.dependents
                    .iter()
                    .map(|d| self.depth_from(d, visited))
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);

        visited.remove(node_id);

        if max_child > 0 || self.nodes.get(node_id).is_some_and(|n| !n.dependents.is_empty()) {
            1 + max_child
        } else {
            0
        }
    }

    /// Detect cycles in the graph. Returns the first cycle found as a vec of node IDs,
    /// or empty vec if acyclic. A cycle means a model contradiction.
    pub fn detect_cycles(&self) -> Vec<String> {
        let mut visited = HashSet::new();
        let mut stack = HashSet::new();
        let mut path = Vec::new();

        for node_id in self.nodes.keys() {
            if !visited.contains(node_id.as_str()) {
                if let Some(cycle) = self.dfs_cycle(node_id, &mut visited, &mut stack, &mut path) {
                    return cycle;
                }
            }
        }

        vec![]
    }

    fn dfs_cycle<'a>(
        &'a self,
        node_id: &'a str,
        visited: &mut HashSet<&'a str>,
        stack: &mut HashSet<&'a str>,
        path: &mut Vec<&'a str>,
    ) -> Option<Vec<String>> {
        visited.insert(node_id);
        stack.insert(node_id);
        path.push(node_id);

        if let Some(node) = self.nodes.get(node_id) {
            for dep in &node.dependents {
                if !visited.contains(dep.as_str()) {
                    if let Some(cycle) = self.dfs_cycle(dep, visited, stack, path) {
                        return Some(cycle);
                    }
                } else if stack.contains(dep.as_str()) {
                    // Found a cycle — extract it from path
                    let start = path.iter().position(|&n| n == dep.as_str()).unwrap();
                    let mut cycle: Vec<String> =
                        path[start..].iter().map(|s| s.to_string()).collect();
                    cycle.push(dep.clone());
                    return Some(cycle);
                }
            }
        }

        path.pop();
        stack.remove(node_id);
        None
    }

    /// Identify clusters of tightly coupled nodes (potential aggregate roots).
    pub fn clusters(&self) -> Vec<Vec<String>> {
        if self.nodes.is_empty() {
            return vec![];
        }

        let node_ids: Vec<&str> = self.nodes.keys().map(|s| s.as_str()).collect();
        let mut parent: HashMap<&str, &str> = HashMap::new();
        for &n in &node_ids {
            parent.insert(n, n);
        }

        fn find<'a>(parent: &mut HashMap<&'a str, &'a str>, x: &'a str) -> &'a str {
            let p = parent[x];
            if p == x {
                return x;
            }
            let root = find(parent, p);
            parent.insert(x, root);
            root
        }

        for edge in &self.edges {
            let a = find(&mut parent, &edge.from);
            let b = find(&mut parent, &edge.to);
            if a != b {
                parent.insert(a, b);
            }
        }

        let mut groups: HashMap<String, Vec<String>> = HashMap::new();
        for &n in &node_ids {
            let root = find(&mut parent, n).to_string();
            groups.entry(root).or_default().push(n.to_string());
        }

        groups.into_values().collect()
    }
}
