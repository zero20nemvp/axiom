use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

// Pattern matching is now ANCHOR EXTRACTION ONLY.
// Not primary candidate generation.
// Anchors feed the SLM as confirmed structural context — reduces hallucination.

static BELONGS_TO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"belongs_to\s+:(\w+)").unwrap());
static HAS_MANY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"has_many\s+:(\w+)").unwrap());
static HAS_ONE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"has_one\s+:(\w+)").unwrap());
static VALIDATES_PRESENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"validates\s+:(\w+),.*presence:\s*true").unwrap());
static ENUM_DEF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"enum\s+(\w+):\s*\[([^\]]+)\]").unwrap());
static ADD_FOREIGN_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"add_foreign_key\s+:(\w+),\s*:(\w+)").unwrap());
static ADD_INDEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"add_index\s+:(\w+),\s*:(\w+)").unwrap());

/// A confirmed structural fact extracted by pattern matching.
/// Passed to SLM as context — not shown to human directly.
#[derive(Debug, Clone)]
pub struct PatternAnchor {
    pub anchor_type: String,
    pub statement: String,
    pub source: String,
}

pub fn extract_anchors(source_path: &Path) -> Result<Vec<PatternAnchor>, AnchorError> {
    let mut anchors = vec![];

    // Model files — relationships and constraints
    let model_patterns = ["**/models/**/*.rb", "**/model/**/*.rb"];
    for pattern in &model_patterns {
        for file in glob_files(source_path, pattern)? {
            let content = std::fs::read_to_string(&file).map_err(AnchorError::Io)?;
            let relative = file.strip_prefix(source_path).unwrap_or(&file);
            let model_name = model_name_from_path(&file);

            for cap in BELONGS_TO.captures_iter(&content) {
                anchors.push(PatternAnchor {
                    anchor_type: "relationship".to_string(),
                    statement: format!("{model_name} belongs to {}", &cap[1]),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                });
            }

            for cap in HAS_MANY.captures_iter(&content) {
                anchors.push(PatternAnchor {
                    anchor_type: "relationship".to_string(),
                    statement: format!("{model_name} has many {}", &cap[1]),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                });
            }

            for cap in HAS_ONE.captures_iter(&content) {
                anchors.push(PatternAnchor {
                    anchor_type: "relationship".to_string(),
                    statement: format!("{model_name} has one {}", &cap[1]),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                });
            }

            for cap in VALIDATES_PRESENCE.captures_iter(&content) {
                anchors.push(PatternAnchor {
                    anchor_type: "constraint".to_string(),
                    statement: format!("{model_name} requires {}", &cap[1]),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                });
            }

            for cap in ENUM_DEF.captures_iter(&content) {
                let values = cap[2].replace('"', "").replace('\'', "");
                anchors.push(PatternAnchor {
                    anchor_type: "state".to_string(),
                    statement: format!(
                        "{model_name} {} is one of: {}",
                        &cap[1], values
                    ),
                    source: format!(
                        "{}:{}",
                        relative.display(),
                        line_number(&content, cap.get(0).unwrap().start())
                    ),
                });
            }
        }
    }

    // Migrations — unambiguous structural facts
    let migration_patterns = [
        "**/migrate/**/*.rb",
        "**/migrations/**/*.rb",
        "**/migrations/**/*.sql",
    ];
    for pattern in &migration_patterns {
        for file in glob_files(source_path, pattern)? {
            let content = std::fs::read_to_string(&file).map_err(AnchorError::Io)?;
            let relative = file.strip_prefix(source_path).unwrap_or(&file);

            for cap in ADD_FOREIGN_KEY.captures_iter(&content) {
                anchors.push(PatternAnchor {
                    anchor_type: "relationship".to_string(),
                    statement: format!("{} references {}", &cap[1], &cap[2]),
                    source: relative.display().to_string(),
                });
            }

            for cap in ADD_INDEX.captures_iter(&content) {
                anchors.push(PatternAnchor {
                    anchor_type: "index".to_string(),
                    statement: format!("{} is indexed by {}", &cap[1], &cap[2]),
                    source: relative.display().to_string(),
                });
            }
        }
    }

    Ok(anchors)
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn glob_files(base: &Path, pattern: &str) -> Result<Vec<std::path::PathBuf>, AnchorError> {
    let full_pattern = base.join(pattern).display().to_string();
    let paths: Vec<std::path::PathBuf> = glob::glob(&full_pattern)
        .map_err(|e| AnchorError::Pattern(format!("{e}")))?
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

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum AnchorError {
    Io(std::io::Error),
    Pattern(String),
}

impl std::fmt::Display for AnchorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AnchorError::Io(e) => write!(f, "io: {e}"),
            AnchorError::Pattern(s) => write!(f, "pattern: {s}"),
        }
    }
}
