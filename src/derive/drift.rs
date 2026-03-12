use std::path::Path;

use crate::world::axiom_set::ActiveAxiom;
use crate::world::glossary::Glossary;

/// A detected inconsistency between declared axioms and source code.
#[derive(Debug)]
pub struct Drift {
    pub axiom_id: String,
    pub statement: String,
    pub declared: String,
    pub implemented: String,
}

/// Compare declared axioms against source code to find inconsistencies.
///
/// For each declared axiom, the detector searches the codebase for supporting
/// evidence. Axioms with no corresponding implementation evidence are flagged
/// as drift — the declaration exists but the code doesn't back it up.
pub fn detect(
    axioms: &[ActiveAxiom],
    glossary: &Glossary,
    source_path: &Path,
) -> Result<Vec<Drift>, DriftError> {
    let mut drifts = vec![];

    // Read all source files into a searchable corpus
    let corpus = build_corpus(source_path)?;

    for axiom in axioms {
        // Extract the key domain terms from this axiom's statement
        let terms: Vec<&str> = axiom
            .statement
            .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
            .filter(|w| w.len() >= 3 && glossary.term_exists(w))
            .collect();

        if terms.is_empty() {
            continue;
        }

        // Check if any source file contains evidence supporting this axiom
        let evidence = find_evidence(&corpus, &terms, &axiom.statement);

        if evidence.is_none() {
            drifts.push(Drift {
                axiom_id: axiom.axiom_id.clone(),
                statement: axiom.statement.clone(),
                declared: "true".to_string(),
                implemented: format!(
                    "no supporting evidence found for terms: {}",
                    terms.join(", ")
                ),
            });
        }
    }

    Ok(drifts)
}

// ---------------------------------------------------------------------------
// Corpus
// ---------------------------------------------------------------------------

struct SourceFile {
    path: String,
    content_lower: String,
}

fn build_corpus(source_path: &Path) -> Result<Vec<SourceFile>, DriftError> {
    let mut files = vec![];

    let patterns = [
        "**/*.rb", "**/*.py", "**/*.rs", "**/*.ts", "**/*.tsx",
        "**/*.js", "**/*.jsx", "**/*.go", "**/*.java", "**/*.ex",
        "**/*.exs", "**/*.sql",
    ];

    for pattern in &patterns {
        let full = source_path.join(pattern).display().to_string();
        let matches = glob::glob(&full).map_err(|e| DriftError(format!("glob: {e}")))?;
        for entry in matches.flatten() {
            if entry.is_file() {
                if let Ok(content) = std::fs::read_to_string(&entry) {
                    let relative = entry
                        .strip_prefix(source_path)
                        .unwrap_or(&entry)
                        .display()
                        .to_string();
                    files.push(SourceFile {
                        path: relative,
                        content_lower: content.to_lowercase(),
                    });
                }
            }
        }
    }

    Ok(files)
}

/// Search the corpus for evidence supporting an axiom.
/// Returns the file path where evidence was found, or None.
fn find_evidence<'a>(
    corpus: &'a [SourceFile],
    terms: &[&str],
    _statement: &str,
) -> Option<&'a str> {
    // Require at least half the domain terms to co-occur in a single file
    let threshold = std::cmp::max(1, terms.len() / 2);

    for file in corpus {
        let matches = terms
            .iter()
            .filter(|t| file.content_lower.contains(&t.to_lowercase()))
            .count();

        if matches >= threshold {
            return Some(&file.path);
        }
    }

    None
}

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct DriftError(pub String);

impl std::fmt::Display for DriftError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "drift: {}", self.0)
    }
}
