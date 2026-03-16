use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::world::axiom_set::AxiomSet;
use crate::world::cascade::CascadeGraph;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AnomalyType {
    /// A behavior produces a postcondition that no other behavior consumes.
    OrphanPostcondition,
    /// A behavior requires a precondition that no behavior produces.
    OrphanPrecondition,
    /// A group of behaviors has no cascade connection to the rest of the graph.
    DisconnectedCluster,
    /// Two different condition strings are near-identical (likely the same concept).
    TermCollision,
    /// An axiom shares significant vocabulary with others but has no cascade edge.
    IsolatedAxiom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Anomaly {
    pub anomaly_type: AnomalyType,
    pub affected_axioms: Vec<String>,
    pub evidence: String,
    pub severity: Severity,
}

// ---------------------------------------------------------------------------
// Scanner
// ---------------------------------------------------------------------------

/// Structural anomaly scanner. Pure graph/set analysis — no model calls.
///
/// Detects:
///   1. Orphan postconditions — produced but never consumed
///   2. Orphan preconditions — required but never produced
///   3. Disconnected clusters — isolated subgraphs
///   4. Term collisions — near-identical condition strings
///   5. Isolated axioms — vocabulary overlap but no cascade edge
pub fn scan(axiom_set: &AxiomSet, cascade: &CascadeGraph) -> Vec<Anomaly> {
    let mut anomalies = vec![];

    anomalies.extend(detect_orphan_postconditions(axiom_set));
    anomalies.extend(detect_orphan_preconditions(axiom_set));
    anomalies.extend(detect_disconnected_clusters(cascade));
    anomalies.extend(detect_term_collisions(axiom_set));
    anomalies.extend(detect_isolated_axioms(axiom_set, cascade));

    anomalies
}

// ---------------------------------------------------------------------------
// Detector 1: Orphan postconditions
// ---------------------------------------------------------------------------

/// A postcondition that no behavior's precondition consumes.
/// This means the behavior produces a state change that nothing depends on —
/// either it's a terminal outcome (ok) or a missing downstream behavior (gap).
fn detect_orphan_postconditions(axiom_set: &AxiomSet) -> Vec<Anomaly> {
    let behaviors: Vec<_> = axiom_set
        .active
        .iter()
        .filter(|a| a.block_type == "behavior")
        .collect();

    // Collect all preconditions (what's consumed)
    let all_preconditions: HashSet<&str> = behaviors
        .iter()
        .flat_map(|b| b.preconditions.iter().flatten().map(|s| s.as_str()))
        .collect();

    // Find postconditions that nobody consumes
    let mut anomalies = vec![];
    for behavior in &behaviors {
        for post in behavior.postconditions.iter().flatten() {
            if !all_preconditions.contains(post.as_str()) {
                anomalies.push(Anomaly {
                    anomaly_type: AnomalyType::OrphanPostcondition,
                    affected_axioms: vec![behavior.axiom_id.clone()],
                    evidence: format!(
                        "behavior '{}' produces '{}' but no behavior consumes it",
                        behavior.statement, post
                    ),
                    severity: Severity::Medium,
                });
            }
        }
    }

    anomalies
}

// ---------------------------------------------------------------------------
// Detector 2: Orphan preconditions
// ---------------------------------------------------------------------------

/// A precondition that no behavior's postcondition produces.
/// This means the behavior requires a state that nothing creates —
/// either it's an external input (ok) or a missing upstream behavior (gap).
fn detect_orphan_preconditions(axiom_set: &AxiomSet) -> Vec<Anomaly> {
    let behaviors: Vec<_> = axiom_set
        .active
        .iter()
        .filter(|a| a.block_type == "behavior")
        .collect();

    // Collect all postconditions (what's produced)
    let all_postconditions: HashSet<&str> = behaviors
        .iter()
        .flat_map(|b| b.postconditions.iter().flatten().map(|s| s.as_str()))
        .collect();

    let mut anomalies = vec![];
    for behavior in &behaviors {
        for pre in behavior.preconditions.iter().flatten() {
            if !all_postconditions.contains(pre.as_str()) {
                anomalies.push(Anomaly {
                    anomaly_type: AnomalyType::OrphanPrecondition,
                    affected_axioms: vec![behavior.axiom_id.clone()],
                    evidence: format!(
                        "behavior '{}' requires '{}' but no behavior produces it",
                        behavior.statement, pre
                    ),
                    severity: Severity::High,
                });
            }
        }
    }

    anomalies
}

// ---------------------------------------------------------------------------
// Detector 3: Disconnected clusters
// ---------------------------------------------------------------------------

/// Subgraphs in the cascade with no connection to the rest.
/// A single-node cluster with no edges is especially suspect.
fn detect_disconnected_clusters(cascade: &CascadeGraph) -> Vec<Anomaly> {
    let clusters = cascade.clusters();

    if clusters.len() <= 1 {
        return vec![];
    }

    // Find the largest cluster — everything else is disconnected from it
    let largest_size = clusters.iter().map(|c| c.len()).max().unwrap_or(0);

    clusters
        .into_iter()
        .filter(|c| c.len() < largest_size)
        .map(|cluster| {
            let severity = if cluster.len() == 1 {
                Severity::High
            } else {
                Severity::Medium
            };
            Anomaly {
                anomaly_type: AnomalyType::DisconnectedCluster,
                affected_axioms: cluster.clone(),
                evidence: format!(
                    "cluster of {} behavior(s) has no cascade connection to the main graph: {}",
                    cluster.len(),
                    cluster.join(", ")
                ),
                severity,
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Detector 4: Term collisions
// ---------------------------------------------------------------------------

/// Near-identical condition strings that are probably the same concept
/// but won't match in the cascade graph because they differ slightly.
/// Uses normalized Levenshtein distance.
fn detect_term_collisions(axiom_set: &AxiomSet) -> Vec<Anomaly> {
    let behaviors: Vec<_> = axiom_set
        .active
        .iter()
        .filter(|a| a.block_type == "behavior")
        .collect();

    // Collect all unique condition strings with their source axiom
    let mut conditions: Vec<(&str, &str)> = vec![];
    for b in &behaviors {
        for pre in b.preconditions.iter().flatten() {
            conditions.push((pre.as_str(), &b.axiom_id));
        }
        for post in b.postconditions.iter().flatten() {
            conditions.push((post.as_str(), &b.axiom_id));
        }
    }

    let mut anomalies = vec![];
    let mut seen_pairs: HashSet<(String, String)> = HashSet::new();

    for i in 0..conditions.len() {
        for j in (i + 1)..conditions.len() {
            let (a_str, a_id) = conditions[i];
            let (b_str, b_id) = conditions[j];

            // Skip exact matches — those already wire correctly
            if a_str == b_str {
                continue;
            }

            // Skip if we've already reported this pair
            let pair_key = if a_str < b_str {
                (a_str.to_string(), b_str.to_string())
            } else {
                (b_str.to_string(), a_str.to_string())
            };
            if seen_pairs.contains(&pair_key) {
                continue;
            }

            let distance = levenshtein(a_str, b_str);
            let max_len = a_str.len().max(b_str.len());
            if max_len == 0 {
                continue;
            }

            let similarity = 1.0 - (distance as f64 / max_len as f64);

            // High similarity (>0.8) but not exact — likely a collision
            if similarity > 0.8 {
                seen_pairs.insert(pair_key);
                anomalies.push(Anomaly {
                    anomaly_type: AnomalyType::TermCollision,
                    affected_axioms: vec![a_id.to_string(), b_id.to_string()],
                    evidence: format!(
                        "'{}' and '{}' are {:.0}% similar — possibly the same concept with inconsistent naming",
                        a_str,
                        b_str,
                        similarity * 100.0
                    ),
                    severity: Severity::High,
                });
            }
        }
    }

    anomalies
}

// ---------------------------------------------------------------------------
// Detector 5: Isolated axioms
// ---------------------------------------------------------------------------

/// Axioms that share significant vocabulary with other axioms
/// but have no cascade edge connecting them.
/// Finds truth/decision axioms that mention the same nouns as behavior
/// pre/postconditions but aren't wired into the graph.
fn detect_isolated_axioms(axiom_set: &AxiomSet, cascade: &CascadeGraph) -> Vec<Anomaly> {
    let behaviors: Vec<_> = axiom_set
        .active
        .iter()
        .filter(|a| a.block_type == "behavior")
        .collect();

    let non_behaviors: Vec<_> = axiom_set
        .active
        .iter()
        .filter(|a| a.block_type != "behavior")
        .collect();

    if behaviors.is_empty() || non_behaviors.is_empty() {
        return vec![];
    }

    // Build vocabulary from behavior conditions
    let mut condition_words: HashMap<String, Vec<String>> = HashMap::new();
    for b in &behaviors {
        let all_conditions: Vec<&str> = b
            .preconditions
            .iter()
            .flatten()
            .chain(b.postconditions.iter().flatten())
            .map(|s| s.as_str())
            .collect();

        for cond in all_conditions {
            for word in significant_words(cond) {
                condition_words
                    .entry(word)
                    .or_default()
                    .push(b.axiom_id.clone());
            }
        }
    }

    // For each non-behavior axiom, check vocabulary overlap with behavior conditions
    let cascade_node_ids: HashSet<&str> = cascade.nodes.keys().map(|s| s.as_str()).collect();

    let mut anomalies = vec![];
    for axiom in &non_behaviors {
        let words = significant_words(&axiom.statement);
        let mut overlapping_behaviors: HashSet<String> = HashSet::new();

        for word in &words {
            if let Some(behavior_ids) = condition_words.get(word) {
                for id in behavior_ids {
                    overlapping_behaviors.insert(id.clone());
                }
            }
        }

        // If the axiom shares vocabulary with 2+ behaviors but isn't in the cascade
        if overlapping_behaviors.len() >= 2 && !cascade_node_ids.contains(axiom.axiom_id.as_str())
        {
            let mut affected: Vec<String> = vec![axiom.axiom_id.clone()];
            affected.extend(overlapping_behaviors.iter().cloned());

            anomalies.push(Anomaly {
                anomaly_type: AnomalyType::IsolatedAxiom,
                affected_axioms: affected,
                evidence: format!(
                    "axiom '{}' shares vocabulary with {} behaviors but has no cascade connection",
                    axiom.statement,
                    overlapping_behaviors.len()
                ),
                severity: Severity::Low,
            });
        }
    }

    anomalies
}

// ---------------------------------------------------------------------------
// Utilities
// ---------------------------------------------------------------------------

/// Extract significant words from a string (lowercase, >2 chars, no stopwords).
fn significant_words(s: &str) -> Vec<String> {
    const STOPWORDS: &[&str] = &[
        "a", "an", "the", "is", "are", "was", "were", "be", "been", "being",
        "have", "has", "had", "do", "does", "did", "will", "would", "could",
        "should", "may", "might", "shall", "can", "must", "need", "to", "of",
        "in", "for", "on", "with", "at", "by", "from", "as", "into", "and",
        "but", "or", "not", "no", "if", "then", "that", "this", "it", "its",
    ];
    let stop: HashSet<&str> = STOPWORDS.iter().copied().collect();

    s.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
        .filter(|w| w.len() > 2 && !stop.contains(&w.to_lowercase().as_str()))
        .map(|w| w.to_lowercase())
        .collect()
}

/// Levenshtein edit distance between two strings.
fn levenshtein(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let m = a_chars.len();
    let n = b_chars.len();

    let mut prev = (0..=n).collect::<Vec<_>>();
    let mut curr = vec![0; n + 1];

    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = if a_chars[i - 1] == b_chars[j - 1] {
                0
            } else {
                1
            };
            curr[j] = (prev[j] + 1)
                .min(curr[j - 1] + 1)
                .min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    prev[n]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::*;
    use crate::world::axiom_set::AxiomSet;
    use crate::world::cascade::CascadeGraph;
    use chrono::Utc;

    fn behavior_block(
        id: u64,
        axiom_id: &str,
        statement: &str,
        pre: Vec<&str>,
        post: Vec<&str>,
        layer: Option<&str>,
    ) -> Block {
        Block::Behavior(BehaviorBlock {
            base: BaseBlock {
                block_id: id,
                axiom_id: axiom_id.to_string(),
                project_id: "test".into(),
                chain_id: "0xTEST".into(),
                statement: statement.to_string(),
                declared_at: Utc::now(),
                declared_by: "pk-test".into(),
                signature: "sig".into(),
                required_signatures: 1,
                signatures: vec![],
                status: BlockStatus::Active,
                superseded_at: None,
                superseded_by: None,
            },
            story: String::new(),
            actor: "user".into(),
            preconditions: pre.into_iter().map(String::from).collect(),
            postconditions: post.into_iter().map(String::from).collect(),
            constraints: vec![],
            layer: layer.map(String::from),
        })
    }

    // -----------------------------------------------------------------------
    // Orphan postconditions
    // -----------------------------------------------------------------------

    #[test]
    fn test_orphan_postcondition_detected() {
        let mut set = AxiomSet::new();
        // "bind policy" produces "policy is active" — nothing consumes it
        set.apply_block(&behavior_block(
            1, "AX-1", "bind policy",
            vec!["quote approved"],
            vec!["policy is active"],
            None,
        ));

        let anomalies = detect_orphan_postconditions(&set);
        assert_eq!(anomalies.len(), 1);
        assert_eq!(anomalies[0].anomaly_type, AnomalyType::OrphanPostcondition);
        assert!(anomalies[0].evidence.contains("policy is active"));
    }

    #[test]
    fn test_no_orphan_when_consumed() {
        let mut set = AxiomSet::new();
        set.apply_block(&behavior_block(
            1, "AX-1", "bind policy",
            vec!["quote approved"],
            vec!["policy is active"],
            None,
        ));
        set.apply_block(&behavior_block(
            2, "AX-2", "submit claim",
            vec!["policy is active"],
            vec!["claim exists"],
            None,
        ));

        let anomalies = detect_orphan_postconditions(&set);
        // "policy is active" is consumed, but "claim exists" is orphaned
        assert_eq!(anomalies.len(), 1);
        assert!(anomalies[0].evidence.contains("claim exists"));
    }

    // -----------------------------------------------------------------------
    // Orphan preconditions
    // -----------------------------------------------------------------------

    #[test]
    fn test_orphan_precondition_detected() {
        let mut set = AxiomSet::new();
        // "submit claim" requires "policy is active" — nothing produces it
        set.apply_block(&behavior_block(
            1, "AX-1", "submit claim",
            vec!["policy is active"],
            vec!["claim exists"],
            None,
        ));

        let anomalies = detect_orphan_preconditions(&set);
        assert_eq!(anomalies.len(), 1);
        assert_eq!(anomalies[0].anomaly_type, AnomalyType::OrphanPrecondition);
        assert_eq!(anomalies[0].severity, Severity::High);
        assert!(anomalies[0].evidence.contains("policy is active"));
    }

    #[test]
    fn test_no_orphan_precondition_when_produced() {
        let mut set = AxiomSet::new();
        set.apply_block(&behavior_block(
            1, "AX-1", "bind policy",
            vec![],
            vec!["policy is active"],
            None,
        ));
        set.apply_block(&behavior_block(
            2, "AX-2", "submit claim",
            vec!["policy is active"],
            vec!["claim exists"],
            None,
        ));

        let anomalies = detect_orphan_preconditions(&set);
        // "policy is active" is produced by AX-1, so only "claim exists" (postcondition)
        // would be an orphan postcondition, not precondition.
        // But bind policy has no preconditions, so no orphan preconditions at all.
        assert!(
            anomalies.is_empty(),
            "expected no orphan preconditions, got: {:?}",
            anomalies
        );
    }

    // -----------------------------------------------------------------------
    // Disconnected clusters
    // -----------------------------------------------------------------------

    #[test]
    fn test_disconnected_cluster_detected() {
        let mut set = AxiomSet::new();
        // Cluster 1: bind → submit (via "policy is active")
        set.apply_block(&behavior_block(
            1, "AX-1", "bind policy",
            vec![],
            vec!["policy is active"],
            None,
        ));
        set.apply_block(&behavior_block(
            2, "AX-2", "submit claim",
            vec!["policy is active"],
            vec!["claim exists"],
            None,
        ));
        // Cluster 2: isolated behavior
        set.apply_block(&behavior_block(
            3, "AX-3", "send report",
            vec!["report ready"],
            vec!["report sent"],
            None,
        ));

        let cascade = CascadeGraph::build(&set);
        let anomalies = detect_disconnected_clusters(&cascade);

        assert_eq!(anomalies.len(), 1);
        assert_eq!(anomalies[0].anomaly_type, AnomalyType::DisconnectedCluster);
        assert!(anomalies[0].affected_axioms.contains(&"AX-3".to_string()));
    }

    #[test]
    fn test_no_disconnected_when_fully_connected() {
        let mut set = AxiomSet::new();
        set.apply_block(&behavior_block(
            1, "AX-1", "bind policy",
            vec![],
            vec!["policy is active"],
            None,
        ));
        set.apply_block(&behavior_block(
            2, "AX-2", "submit claim",
            vec!["policy is active"],
            vec!["claim exists"],
            None,
        ));

        let cascade = CascadeGraph::build(&set);
        let anomalies = detect_disconnected_clusters(&cascade);
        assert!(anomalies.is_empty());
    }

    // -----------------------------------------------------------------------
    // Term collisions
    // -----------------------------------------------------------------------

    #[test]
    fn test_term_collision_detected() {
        let mut set = AxiomSet::new();
        set.apply_block(&behavior_block(
            1, "AX-1", "bind policy",
            vec![],
            vec!["policy is active"],
            None,
        ));
        set.apply_block(&behavior_block(
            2, "AX-2", "submit claim",
            vec!["policy is actve"],  // typo — "actve" vs "active"
            vec!["claim exists"],
            None,
        ));

        let anomalies = detect_term_collisions(&set);
        assert!(
            !anomalies.is_empty(),
            "expected term collision between 'policy is active' and 'policy is actve'"
        );
        assert_eq!(anomalies[0].anomaly_type, AnomalyType::TermCollision);
    }

    #[test]
    fn test_no_collision_on_exact_match() {
        let mut set = AxiomSet::new();
        set.apply_block(&behavior_block(
            1, "AX-1", "bind policy",
            vec![],
            vec!["policy is active"],
            None,
        ));
        set.apply_block(&behavior_block(
            2, "AX-2", "submit claim",
            vec!["policy is active"],  // exact match — wires correctly
            vec!["claim exists"],
            None,
        ));

        let anomalies = detect_term_collisions(&set);
        assert!(anomalies.is_empty());
    }

    #[test]
    fn test_no_collision_on_very_different() {
        let mut set = AxiomSet::new();
        set.apply_block(&behavior_block(
            1, "AX-1", "bind policy",
            vec![],
            vec!["policy is active"],
            None,
        ));
        set.apply_block(&behavior_block(
            2, "AX-2", "submit claim",
            vec!["claim form is complete"],
            vec!["claim exists"],
            None,
        ));

        let anomalies = detect_term_collisions(&set);
        assert!(anomalies.is_empty());
    }

    // -----------------------------------------------------------------------
    // Isolated axioms
    // -----------------------------------------------------------------------

    #[test]
    fn test_isolated_axiom_detected() {
        let mut set = AxiomSet::new();
        let now = Utc::now();

        // Truth that mentions "policy" and "claim"
        set.declare(
            "AX-T1".into(),
            "a policy claim must be filed within 30 days".into(),
            now,
            "pk-test".into(),
        );

        // Behaviors that use "policy" and "claim" in conditions
        set.apply_block(&behavior_block(
            2, "AX-B1", "bind policy",
            vec![],
            vec!["policy is active"],
            None,
        ));
        set.apply_block(&behavior_block(
            3, "AX-B2", "submit claim",
            vec!["policy is active"],
            vec!["claim exists"],
            None,
        ));

        let cascade = CascadeGraph::build(&set);
        let anomalies = detect_isolated_axioms(&set, &cascade);

        assert!(
            !anomalies.is_empty(),
            "expected isolated axiom for the truth about policy claims"
        );
        assert_eq!(anomalies[0].anomaly_type, AnomalyType::IsolatedAxiom);
        assert!(anomalies[0].affected_axioms.contains(&"AX-T1".to_string()));
    }

    // -----------------------------------------------------------------------
    // Full scan
    // -----------------------------------------------------------------------

    #[test]
    fn test_scan_returns_all_anomaly_types() {
        let mut set = AxiomSet::new();
        let now = Utc::now();

        // Truth with vocabulary overlap
        set.declare(
            "AX-T1".into(),
            "a policy claim must be filed within 30 days".into(),
            now,
            "pk-test".into(),
        );

        // Connected cluster
        set.apply_block(&behavior_block(
            2, "AX-B1", "bind policy",
            vec![],
            vec!["policy is active"],
            None,
        ));
        set.apply_block(&behavior_block(
            3, "AX-B2", "submit claim",
            vec!["policy is active"],
            vec!["claim exists"],
            None,
        ));

        // Disconnected single node
        set.apply_block(&behavior_block(
            4, "AX-B3", "send report",
            vec!["report ready"],
            vec!["report sent"],
            None,
        ));

        let cascade = CascadeGraph::build(&set);
        let anomalies = scan(&set, &cascade);

        let types: HashSet<_> = anomalies.iter().map(|a| &a.anomaly_type).collect();

        // Should have at least orphan postcondition, orphan precondition, disconnected cluster
        assert!(
            types.contains(&AnomalyType::OrphanPostcondition),
            "missing OrphanPostcondition in {:?}", types
        );
        assert!(
            types.contains(&AnomalyType::OrphanPrecondition),
            "missing OrphanPrecondition in {:?}", types
        );
        assert!(
            types.contains(&AnomalyType::DisconnectedCluster),
            "missing DisconnectedCluster in {:?}", types
        );
    }

    // -----------------------------------------------------------------------
    // Levenshtein
    // -----------------------------------------------------------------------

    #[test]
    fn test_levenshtein_identical() {
        assert_eq!(levenshtein("hello", "hello"), 0);
    }

    #[test]
    fn test_levenshtein_one_edit() {
        assert_eq!(levenshtein("hello", "hallo"), 1);
    }

    #[test]
    fn test_levenshtein_empty() {
        assert_eq!(levenshtein("", "hello"), 5);
        assert_eq!(levenshtein("hello", ""), 5);
    }
}
