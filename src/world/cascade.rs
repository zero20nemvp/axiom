use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::block::Block;

/// Dependency graph built from behavior axioms.
///
/// Tracks how postconditions of one behavior feed preconditions of another,
/// forming cascade chains. Used for aggregate boundary detection — tightly
/// coupled cascades cluster into aggregate roots.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CascadeGraph {
    /// Edges: (producer_axiom_id, consumer_axiom_id) via shared condition
    pub edges: Vec<CascadeEdge>,
    /// All axiom IDs that participate in cascades
    pub nodes: HashSet<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CascadeEdge {
    pub from: String,
    pub to: String,
    pub via: String,
}

impl CascadeGraph {
    pub fn new() -> Self {
        Self {
            edges: vec![],
            nodes: HashSet::new(),
        }
    }

    /// Build a complete cascade graph from a series of blocks.
    pub fn from_blocks<'a>(blocks: impl Iterator<Item = &'a Block>) -> Self {
        let mut graph = Self::new();
        let mut producers: HashMap<String, Vec<String>> = HashMap::new();
        let mut consumers: HashMap<String, Vec<String>> = HashMap::new();

        for block in blocks {
            if let Block::Behavior(b) = block {
                let axiom_id = &b.base.axiom_id;
                graph.nodes.insert(axiom_id.clone());

                producers
                    .entry(axiom_id.clone())
                    .or_default()
                    .extend(b.postconditions.iter().cloned());
                consumers
                    .entry(axiom_id.clone())
                    .or_default()
                    .extend(b.preconditions.iter().cloned());
            }
        }

        // Build condition → producer index
        let mut condition_producers: HashMap<String, Vec<String>> =
            HashMap::new();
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
                            graph.edges.push(CascadeEdge {
                                from: producer_id.clone(),
                                to: consumer_id.clone(),
                                via: cond.clone(),
                            });
                        }
                    }
                }
            }
        }

        graph
    }

    /// Identify clusters of tightly coupled nodes (potential aggregate roots).
    pub fn clusters(&self) -> Vec<Vec<String>> {
        if self.nodes.is_empty() {
            return vec![];
        }

        let node_list: Vec<&str> =
            self.nodes.iter().map(|s| s.as_str()).collect();
        let mut parent: HashMap<&str, &str> = HashMap::new();
        for &n in &node_list {
            parent.insert(n, n);
        }

        fn find<'a>(
            parent: &mut HashMap<&'a str, &'a str>,
            x: &'a str,
        ) -> &'a str {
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
        for &n in &node_list {
            let root = find(&mut parent, n).to_string();
            groups.entry(root).or_default().push(n.to_string());
        }

        groups.into_values().collect()
    }
}
