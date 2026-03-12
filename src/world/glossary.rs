use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::world::axiom_set::AxiomSet;

/// A domain term extracted from axiom statements.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlossaryEntry {
    pub term: String,
    /// Axiom ID where this term was first seen.
    pub first_seen_in: String,
    /// Layer this term was first seen in (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// How many axiom statements contain this term.
    pub usage_count: usize,
}

/// Domain vocabulary extracted from the axiom set.
/// Every significant noun/phrase that appears across axioms.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Glossary {
    pub terms: HashMap<String, GlossaryEntry>,
}

/// Words to exclude from glossary extraction.
const STOPWORDS: &[&str] = &[
    "a", "an", "the", "is", "are", "was", "were", "be", "been", "being",
    "have", "has", "had", "do", "does", "did", "will", "would", "could",
    "should", "may", "might", "shall", "can", "must", "need", "ought",
    "to", "of", "in", "for", "on", "with", "at", "by", "from", "as",
    "into", "through", "during", "before", "after", "above", "below",
    "between", "under", "over", "out", "up", "down", "off", "about",
    "and", "but", "or", "nor", "not", "no", "so", "if", "then", "than",
    "that", "this", "these", "those", "it", "its", "we", "they", "them",
    "their", "our", "all", "each", "every", "any", "some", "such",
    "only", "also", "just", "more", "most", "very", "too",
    "when", "where", "how", "what", "which", "who", "whom",
    "always", "never", "already", "still", "yet",
    "know", "known", "today", "currently",
];

impl Glossary {
    pub fn new() -> Self {
        Self {
            terms: HashMap::new(),
        }
    }

    /// Build a glossary from the axiom set.
    /// Extracts significant terms from axiom statements.
    pub fn build(axiom_set: &AxiomSet) -> Self {
        let mut glossary = Self::new();
        let stopwords: std::collections::HashSet<&str> = STOPWORDS.iter().copied().collect();

        for axiom in &axiom_set.active {
            let words = extract_terms(&axiom.statement, &stopwords);

            for word in words {
                let lower = word.to_lowercase();
                let entry = glossary.terms.entry(lower.clone()).or_insert_with(|| {
                    GlossaryEntry {
                        term: lower,
                        first_seen_in: axiom.axiom_id.clone(),
                        layer: axiom.layer.clone(),
                        usage_count: 0,
                    }
                });
                entry.usage_count += 1;
            }
        }

        // Also extract from unknowns
        for unknown in &axiom_set.unknowns {
            let words = extract_terms(&unknown.statement, &stopwords);
            for word in words {
                let lower = word.to_lowercase();
                let entry = glossary.terms.entry(lower.clone()).or_insert_with(|| {
                    GlossaryEntry {
                        term: lower,
                        first_seen_in: unknown.axiom_id.clone(),
                        layer: None,
                        usage_count: 0,
                    }
                });
                entry.usage_count += 1;
            }
        }

        glossary
    }

    /// Check if a term exists in the glossary.
    pub fn term_exists(&self, term: &str) -> bool {
        self.terms.contains_key(&term.to_lowercase())
    }

    /// Get a specific term entry.
    pub fn get(&self, term: &str) -> Option<&GlossaryEntry> {
        self.terms.get(&term.to_lowercase())
    }

    /// All terms for a given layer.
    pub fn glossary_for(&self, layer: &str) -> Vec<&GlossaryEntry> {
        self.terms
            .values()
            .filter(|e| e.layer.as_deref() == Some(layer))
            .collect()
    }

    /// All terms sorted by usage count (most used first).
    pub fn by_usage(&self) -> Vec<&GlossaryEntry> {
        let mut entries: Vec<&GlossaryEntry> = self.terms.values().collect();
        entries.sort_by(|a, b| b.usage_count.cmp(&a.usage_count));
        entries
    }

    /// Total number of terms.
    pub fn len(&self) -> usize {
        self.terms.len()
    }

    /// Check if text contains any domain term from the glossary.
    pub fn contains_domain_term(&self, text: &str) -> bool {
        let lower = text.to_lowercase();
        self.terms.keys().any(|term| {
            // Match as whole word boundary using simple whitespace/punctuation check
            lower
                .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
                .any(|w| w == term)
        })
    }

    /// Count how many distinct domain terms appear in the text.
    pub fn count_domain_terms(&self, text: &str) -> usize {
        let lower = text.to_lowercase();
        let words: std::collections::HashSet<&str> = lower
            .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
            .collect();
        self.terms.keys().filter(|term| words.contains(term.as_str())).count()
    }
}

/// Extract significant terms from a statement.
/// Splits on whitespace/punctuation, filters stopwords, keeps terms >= 2 chars.
fn extract_terms<'a>(statement: &'a str, stopwords: &std::collections::HashSet<&str>) -> Vec<&'a str> {
    statement
        .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
        .filter(|w| {
            let lower = w.to_lowercase();
            w.len() >= 2
                && !stopwords.contains(lower.as_str())
                && !w.chars().all(|c| c.is_numeric())
        })
        .collect()
}
