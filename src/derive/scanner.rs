use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::derive::candidate::{Candidate, CandidateType, Confidence};
use crate::world::glossary::Glossary;

// ---------------------------------------------------------------------------
// Regex patterns
// ---------------------------------------------------------------------------

static BELONGS_TO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"belongs_to\s+:(\w+)").unwrap());
static HAS_MANY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"has_many\s+:(\w+)").unwrap());
static HAS_ONE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"has_one\s+:(\w+)").unwrap());
static VALIDATES_PRESENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"validates\s+:(\w+),\s*presence:\s*true").unwrap());
static ENUM_DEF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"enum\s+(\w+):\s*\[([^\]]+)\]").unwrap());
static GUARD_CLAUSE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"return\s+\w+\s+unless\s+(.+)$").unwrap());

// ---------------------------------------------------------------------------
// Term extraction (Phase 1 — vocabulary bootstrap)
// ---------------------------------------------------------------------------

/// Extract all domain term candidates from the source tree.
/// No glossary filter — this is the vocabulary bootstrap phase.
pub fn extract_terms(source_path: &Path) -> Result<Vec<TermCandidate>, ScanError> {
    let mut terms: std::collections::HashMap<String, TermCandidate> =
        std::collections::HashMap::new();

    let patterns = [
        "**/*.rb",
        "**/*.py",
        "**/*.rs",
        "**/*.ts",
        "**/*.tsx",
        "**/*.js",
        "**/*.jsx",
        "**/*.go",
        "**/*.java",
        "**/*.ex",
        "**/*.exs",
    ];

    for pattern in &patterns {
        for file in glob_files(source_path, pattern)? {
            let content = std::fs::read_to_string(&file).map_err(ScanError::Io)?;
            let relative = file
                .strip_prefix(source_path)
                .unwrap_or(&file)
                .display()
                .to_string();

            for word in extract_words(&content) {
                let lower = word.to_lowercase();

                // Skip technical noise
                if is_technical_term(&lower) {
                    continue;
                }

                let entry = terms.entry(lower.clone()).or_insert_with(|| TermCandidate {
                    term: lower,
                    count: 0,
                    files: vec![],
                });
                entry.count += 1;
                if !entry.files.contains(&relative) {
                    entry.files.push(relative.clone());
                }
            }
        }
    }

    // Also scan git commit messages
    let git_terms = extract_git_terms(source_path)?;
    for (term, count) in git_terms {
        let entry = terms.entry(term.clone()).or_insert_with(|| TermCandidate {
            term,
            count: 0,
            files: vec!["git".to_string()],
        });
        entry.count += count;
        if !entry.files.contains(&"git".to_string()) {
            entry.files.push("git".to_string());
        }
    }

    let mut result: Vec<TermCandidate> = terms.into_values().collect();
    result.sort_by(|a, b| b.count.cmp(&a.count));
    Ok(result)
}

// ---------------------------------------------------------------------------
// Axiom scanning (Phase 2 — with glossary filter)
// ---------------------------------------------------------------------------

/// Scan the source tree for axiom candidates, filtered through the glossary.
pub fn scan(source_path: &Path, glossary: &Glossary) -> Result<Vec<Candidate>, ScanError> {
    let mut candidates = vec![];

    // Scan all sources
    candidates.extend(scan_models(source_path)?);
    candidates.extend(scan_controllers(source_path)?);
    candidates.extend(scan_migrations(source_path)?);
    candidates.extend(scan_tests(source_path)?);
    candidates.extend(scan_git(source_path)?);

    // Filter through glossary — keep only candidates containing known domain terms
    let filtered: Vec<Candidate> = candidates
        .into_iter()
        .filter(|c| glossary.contains_domain_term(&c.raw_text))
        .collect();

    // Deduplicate — same semantic content from multiple sources
    let deduped = deduplicate(filtered);

    // Score confidence
    let scored: Vec<Candidate> = deduped
        .into_iter()
        .map(|c| score_confidence(c, glossary))
        .collect();

    // Sort — high confidence first
    let mut sorted = scored;
    sorted.sort_by(|a, b| b.confidence.cmp(&a.confidence));

    Ok(sorted)
}

// ---------------------------------------------------------------------------
// Source-specific scanners
// ---------------------------------------------------------------------------

fn scan_models(path: &Path) -> Result<Vec<Candidate>, ScanError> {
    let mut candidates = vec![];

    let model_patterns = ["**/models/**/*.rb", "**/model/**/*.rb", "**/models.py"];

    for pattern in &model_patterns {
        for file in glob_files(path, pattern)? {
            let content = std::fs::read_to_string(&file).map_err(ScanError::Io)?;
            let relative = file.strip_prefix(path).unwrap_or(&file);
            let model_name = model_name_from_path(&file);

            // belongs_to → truth candidate
            for cap in BELONGS_TO.captures_iter(&content) {
                let target = &cap[1];
                candidates.push(Candidate {
                    candidate_type: CandidateType::Truth,
                    raw_text: cap[0].to_string(),
                    statement: format!("{model_name} belongs to {target}"),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                    evidence: cap[0].to_string(),
                    reasoning: None,
                    actor: None,
                    preconditions: vec![],
                    postconditions: vec![],
                    confidence: Confidence::High,
                });
            }

            // has_many → truth candidate
            for cap in HAS_MANY.captures_iter(&content) {
                let target = &cap[1];
                candidates.push(Candidate {
                    candidate_type: CandidateType::Truth,
                    raw_text: cap[0].to_string(),
                    statement: format!("{model_name} has many {target}"),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                    evidence: cap[0].to_string(),
                    reasoning: None,
                    actor: None,
                    preconditions: vec![],
                    postconditions: vec![],
                    confidence: Confidence::High,
                });
            }

            // has_one → truth candidate
            for cap in HAS_ONE.captures_iter(&content) {
                let target = &cap[1];
                candidates.push(Candidate {
                    candidate_type: CandidateType::Truth,
                    raw_text: cap[0].to_string(),
                    statement: format!("{model_name} has one {target}"),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                    evidence: cap[0].to_string(),
                    reasoning: None,
                    actor: None,
                    preconditions: vec![],
                    postconditions: vec![],
                    confidence: Confidence::High,
                });
            }

            // validates :field, presence: true → truth candidate
            for cap in VALIDATES_PRESENCE.captures_iter(&content) {
                let field = &cap[1];
                candidates.push(Candidate {
                    candidate_type: CandidateType::Truth,
                    raw_text: cap[0].to_string(),
                    statement: format!("{model_name} requires {field}"),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                    evidence: cap[0].to_string(),
                    reasoning: None,
                    actor: None,
                    preconditions: vec![],
                    postconditions: vec![],
                    confidence: Confidence::High,
                });
            }

            // enum field → truth candidate
            for cap in ENUM_DEF.captures_iter(&content) {
                let field = &cap[1];
                let values = cap[2]
                    .replace('"', "")
                    .replace('\'', "")
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .collect::<Vec<_>>()
                    .join(" | ");
                candidates.push(Candidate {
                    candidate_type: CandidateType::Truth,
                    raw_text: cap[0].to_string(),
                    statement: format!("{model_name} {field} is {values}"),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                    evidence: cap[0].to_string(),
                    reasoning: None,
                    actor: None,
                    preconditions: vec![],
                    postconditions: vec![],
                    confidence: Confidence::High,
                });
            }
        }
    }

    Ok(candidates)
}

fn scan_controllers(path: &Path) -> Result<Vec<Candidate>, ScanError> {
    let mut candidates = vec![];

    let controller_patterns = [
        "**/controllers/**/*.rb",
        "**/handlers/**/*.rs",
        "**/routes/**/*.ts",
        "**/views/**/*.py",
    ];

    for pattern in &controller_patterns {
        for file in glob_files(path, pattern)? {
            let content = std::fs::read_to_string(&file).map_err(ScanError::Io)?;
            let relative = file.strip_prefix(path).unwrap_or(&file);

            // Guard clauses → behavior candidate
            // return forbidden unless X → precondition
            let guard_groups = extract_guard_groups(&content);
            for group in guard_groups {
                let actor = infer_actor_from_path(&file);
                candidates.push(Candidate {
                    candidate_type: CandidateType::Behavior,
                    raw_text: group.raw.clone(),
                    statement: group.action.clone(),
                    source: format!("{}:{}", relative.display(), group.line),
                    evidence: group.raw,
                    reasoning: None,
                    actor: Some(actor),
                    preconditions: group.guards,
                    postconditions: vec![],
                    confidence: Confidence::High,
                });
            }
        }
    }

    Ok(candidates)
}

fn scan_migrations(path: &Path) -> Result<Vec<Candidate>, ScanError> {
    let mut candidates = vec![];

    let migration_patterns = [
        "**/migrate/**/*.rb",
        "**/migrations/**/*.rb",
        "**/migrations/**/*.sql",
        "**/migrations/**/*.py",
    ];

    for pattern in &migration_patterns {
        for file in glob_files(path, pattern)? {
            let content = std::fs::read_to_string(&file).map_err(ScanError::Io)?;
            let relative = file.strip_prefix(path).unwrap_or(&file);

            // add_column → truth candidate
            let add_col =
                Regex::new(r"add_column\s+:(\w+),\s*:(\w+),\s*:(\w+)").unwrap();
            for cap in add_col.captures_iter(&content) {
                let table = &cap[1];
                let column = &cap[2];
                let col_type = &cap[3];
                candidates.push(Candidate {
                    candidate_type: CandidateType::Truth,
                    raw_text: cap[0].to_string(),
                    statement: format!("{table} has {column} ({col_type})"),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                    evidence: cap[0].to_string(),
                    reasoning: None,
                    actor: None,
                    preconditions: vec![],
                    postconditions: vec![],
                    confidence: Confidence::Medium,
                });
            }

            // add_foreign_key → truth candidate
            let add_fk =
                Regex::new(r"add_foreign_key\s+:(\w+),\s*:(\w+)").unwrap();
            for cap in add_fk.captures_iter(&content) {
                let from = &cap[1];
                let to = &cap[2];
                candidates.push(Candidate {
                    candidate_type: CandidateType::Truth,
                    raw_text: cap[0].to_string(),
                    statement: format!("{from} references {to}"),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                    evidence: cap[0].to_string(),
                    reasoning: None,
                    actor: None,
                    preconditions: vec![],
                    postconditions: vec![],
                    confidence: Confidence::High,
                });
            }

            // add_index → truth candidate
            let add_idx =
                Regex::new(r"add_index\s+:(\w+),\s*:(\w+)").unwrap();
            for cap in add_idx.captures_iter(&content) {
                let table = &cap[1];
                let column = &cap[2];
                candidates.push(Candidate {
                    candidate_type: CandidateType::Truth,
                    raw_text: cap[0].to_string(),
                    statement: format!("{table} is indexed by {column}"),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                    evidence: cap[0].to_string(),
                    reasoning: None,
                    actor: None,
                    preconditions: vec![],
                    postconditions: vec![],
                    confidence: Confidence::Medium,
                });
            }
        }
    }

    Ok(candidates)
}

fn scan_tests(path: &Path) -> Result<Vec<Candidate>, ScanError> {
    let mut candidates = vec![];

    let test_patterns = [
        "**/*_test.rb",
        "**/*_spec.rb",
        "**/test_*.py",
        "**/*_test.rs",
        "**/*.test.ts",
        "**/*.test.js",
        "**/*.spec.ts",
        "**/*.spec.js",
    ];

    for pattern in &test_patterns {
        for file in glob_files(path, pattern)? {
            let content = std::fs::read_to_string(&file).map_err(ScanError::Io)?;
            let relative = file.strip_prefix(path).unwrap_or(&file);

            // Ruby: describe/context/it blocks
            let describe_re = Regex::new(r#"(?:describe|context)\s+["']([^"']+)["']"#).unwrap();
            let it_re = Regex::new(r#"it\s+["']([^"']+)["']"#).unwrap();

            for cap in describe_re.captures_iter(&content) {
                let desc = &cap[1];
                // Only include if it looks like domain behavior, not technical test name
                if desc.len() > 10 && !is_technical_term(&desc.to_lowercase()) {
                    candidates.push(Candidate {
                        candidate_type: CandidateType::Behavior,
                        raw_text: cap[0].to_string(),
                        statement: desc.to_string(),
                        source: format!(
                            "{}:{}",
                            relative.display(),
                            line_number(&content, cap.get(0).unwrap().start())
                        ),
                        evidence: cap[0].to_string(),
                        reasoning: None,
                        actor: None,
                        preconditions: vec![],
                        postconditions: vec![],
                        confidence: Confidence::Medium,
                    });
                }
            }

            for cap in it_re.captures_iter(&content) {
                let assertion = &cap[1];
                if assertion.len() > 10 && !is_technical_term(&assertion.to_lowercase()) {
                    candidates.push(Candidate {
                        candidate_type: CandidateType::Behavior,
                        raw_text: cap[0].to_string(),
                        statement: assertion.to_string(),
                        source: format!(
                            "{}:{}",
                            relative.display(),
                            line_number(&content, cap.get(0).unwrap().start())
                        ),
                        evidence: cap[0].to_string(),
                        reasoning: None,
                        actor: None,
                        preconditions: vec![],
                        postconditions: vec![],
                        confidence: Confidence::Medium,
                    });
                }
            }
        }
    }

    Ok(candidates)
}

fn scan_git(path: &Path) -> Result<Vec<Candidate>, ScanError> {
    let mut candidates = vec![];

    let output = std::process::Command::new("git")
        .args(["log", "--oneline", "--no-merges", "-500"])
        .current_dir(path)
        .output()
        .map_err(|e| ScanError::Git(format!("failed to run git log: {e}")))?;

    if !output.status.success() {
        // Not a git repo or git not available — skip silently
        return Ok(candidates);
    }

    let log = String::from_utf8_lossy(&output.stdout);

    for line in log.lines() {
        let parts: Vec<&str> = line.splitn(2, ' ').collect();
        if parts.len() < 2 {
            continue;
        }

        let hash = parts[0];
        let message = parts[1]
            .trim_start_matches("fix: ")
            .trim_start_matches("feat: ")
            .trim_start_matches("chore: ")
            .trim_start_matches("refactor: ")
            .trim_start_matches("docs: ")
            .trim_start_matches("test: ")
            .trim_start_matches("ci: ")
            .trim_start_matches("style: ");

        // Skip very short or technical commit messages
        if message.len() < 10 {
            continue;
        }

        candidates.push(Candidate {
            candidate_type: CandidateType::Truth,
            raw_text: message.to_string(),
            statement: message.to_string(),
            source: format!("git:{hash}"),
            evidence: line.to_string(),
            reasoning: None,
            actor: None,
            preconditions: vec![],
            postconditions: vec![],
            confidence: Confidence::Medium,
        });
    }

    Ok(candidates)
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn glob_files(base: &Path, pattern: &str) -> Result<Vec<std::path::PathBuf>, ScanError> {
    let full_pattern = base.join(pattern).display().to_string();
    let paths: Vec<std::path::PathBuf> = glob::glob(&full_pattern)
        .map_err(|e| ScanError::Scan(format!("invalid glob pattern: {e}")))?
        .filter_map(|r| r.ok())
        .filter(|p| p.is_file())
        .collect();
    Ok(paths)
}

fn model_name_from_path(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string()
}

fn line_number(content: &str, byte_offset: usize) -> usize {
    content[..byte_offset].lines().count() + 1
}

fn infer_actor_from_path(path: &Path) -> String {
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("system");

    // Strip common suffixes
    let actor = name
        .strip_suffix("_controller")
        .or_else(|| name.strip_suffix("_handler"))
        .or_else(|| name.strip_suffix("Controller"))
        .or_else(|| name.strip_suffix("Handler"))
        .unwrap_or(name);

    actor.to_string()
}

/// Group guard clauses (return X unless Y) found near each other into behavior candidates.
struct GuardGroup {
    raw: String,
    action: String,
    line: usize,
    guards: Vec<String>,
}

fn extract_guard_groups(content: &str) -> Vec<GuardGroup> {
    let mut groups = vec![];
    let mut current_guards: Vec<String> = vec![];
    let mut current_raw = String::new();
    let mut current_line = 0;
    let mut current_method: Option<String> = None;
    let method_re = Regex::new(r"def\s+(\w+)").unwrap();

    for (i, line) in content.lines().enumerate() {
        let trimmed = line.trim();

        // Track current method
        if let Some(cap) = method_re.captures(trimmed) {
            // Flush previous group
            if !current_guards.is_empty() {
                let action = current_method
                    .take()
                    .unwrap_or_else(|| "action".to_string());
                groups.push(GuardGroup {
                    raw: current_raw.clone(),
                    action,
                    line: current_line,
                    guards: current_guards.clone(),
                });
                current_guards.clear();
                current_raw.clear();
            }
            current_method = Some(cap[1].to_string());
        }

        // Match guard clauses
        if let Some(cap) = GUARD_CLAUSE.captures(trimmed) {
            let guard = cap[1].to_string();
            if current_guards.is_empty() {
                current_line = i + 1;
            }
            current_guards.push(guard);
            if !current_raw.is_empty() {
                current_raw.push('\n');
            }
            current_raw.push_str(trimmed);
        }
    }

    // Flush last group
    if !current_guards.is_empty() {
        let action = current_method.unwrap_or_else(|| "action".to_string());
        groups.push(GuardGroup {
            raw: current_raw,
            action,
            line: current_line,
            guards: current_guards,
        });
    }

    groups
}

fn score_confidence(mut c: Candidate, glossary: &Glossary) -> Candidate {
    let term_count = glossary.count_domain_terms(&c.raw_text);

    // Multiple domain terms = higher confidence
    if term_count >= 3 {
        c.confidence = Confidence::High;
    } else if term_count == 2 {
        c.confidence = Confidence::Medium;
    } else if term_count <= 1 {
        c.confidence = Confidence::Low;
    }

    // Git source downgrades by one level — informal language
    if c.source.starts_with("git:") {
        c.confidence = c.confidence.downgrade();
    }

    c
}

/// Deduplicate candidates with the same statement.
fn deduplicate(candidates: Vec<Candidate>) -> Vec<Candidate> {
    let mut seen = std::collections::HashSet::new();
    let mut result = vec![];

    for c in candidates {
        let key = c.statement.to_lowercase();
        if seen.insert(key) {
            result.push(c);
        }
    }

    result
}

/// Extract words from content for term analysis.
fn extract_words(content: &str) -> Vec<String> {
    content
        .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
        .filter(|w| w.len() >= 3 && !w.chars().all(|c| c.is_numeric()))
        .map(|w| w.to_lowercase())
        .collect()
}

/// Extract terms from git commit messages.
fn extract_git_terms(
    path: &Path,
) -> Result<Vec<(String, usize)>, ScanError> {
    let output = std::process::Command::new("git")
        .args(["log", "--oneline", "--no-merges", "-500"])
        .current_dir(path)
        .output()
        .map_err(|e| ScanError::Git(format!("{e}")))?;

    if !output.status.success() {
        return Ok(vec![]);
    }

    let log = String::from_utf8_lossy(&output.stdout);
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();

    for line in log.lines() {
        let parts: Vec<&str> = line.splitn(2, ' ').collect();
        if parts.len() < 2 {
            continue;
        }
        for word in extract_words(parts[1]) {
            if !is_technical_term(&word) {
                *counts.entry(word).or_default() += 1;
            }
        }
    }

    Ok(counts.into_iter().collect())
}

/// Technical terms that are noise in domain extraction.
fn is_technical_term(term: &str) -> bool {
    const TECHNICAL: &[&str] = &[
        "controller", "model", "view", "module", "class", "def", "end",
        "function", "return", "const", "let", "var", "import", "export",
        "require", "include", "extend", "private", "public", "protected",
        "static", "new", "self", "this", "super", "nil", "null", "none",
        "true", "false", "string", "integer", "float", "boolean", "array",
        "hash", "map", "list", "vec", "struct", "enum", "trait", "impl",
        "type", "interface", "abstract", "override", "virtual",
        "begin", "rescue", "ensure", "raise", "throw", "catch", "try",
        "test", "spec", "describe", "context", "expect", "assert",
        "params", "request", "response", "render", "redirect",
        "puts", "print", "println", "printf", "log", "debug", "info",
        "error", "warn", "warning", "stderr", "stdout",
        "file", "path", "dir", "directory", "config", "setup",
        "initialize", "init", "create", "update", "delete", "destroy",
        "index", "show", "edit", "new", "save", "load", "read", "write",
        "get", "set", "put", "post", "patch", "head", "options",
        "todo", "fixme", "hack", "note", "xxx", "refactor",
        "merge", "branch", "commit", "push", "pull", "fetch", "rebase",
        "wip", "bump", "version", "release", "deploy",
    ];
    TECHNICAL.contains(&term)
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// A term candidate from the vocabulary bootstrap phase.
#[derive(Debug, Clone)]
pub struct TermCandidate {
    pub term: String,
    pub count: usize,
    pub files: Vec<String>,
}

#[derive(Debug)]
pub enum ScanError {
    Io(std::io::Error),
    Scan(String),
    Git(String),
}

impl std::fmt::Display for ScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScanError::Io(e) => write!(f, "io: {e}"),
            ScanError::Scan(s) => write!(f, "scan: {s}"),
            ScanError::Git(s) => write!(f, "git: {s}"),
        }
    }
}
