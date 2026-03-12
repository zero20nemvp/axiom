use std::path::Path;

use crate::world::glossary::Glossary;

/// A chunk of source content sized for a single SLM context window call.
pub struct SourceChunk {
    pub chunk_type: ChunkType,
    pub files: Vec<String>,
    pub content: String,
    pub git_context: Option<String>,
    pub token_estimate: usize,
}

#[derive(Debug, Clone, Copy)]
pub enum ChunkType {
    Models,
    Controllers,
    Migrations,
    Tests,
    Git,
}

impl std::fmt::Display for ChunkType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChunkType::Models => write!(f, "models"),
            ChunkType::Controllers => write!(f, "controllers"),
            ChunkType::Migrations => write!(f, "migrations"),
            ChunkType::Tests => write!(f, "tests"),
            ChunkType::Git => write!(f, "git"),
        }
    }
}

/// Maximum tokens per chunk. Leaves room for prompt overhead and generation.
const MAX_TOKENS_PER_CHUNK: usize = 3000;

/// Split the codebase into SLM-digestible chunks by source type.
pub fn chunk_codebase(
    source_path: &Path,
    glossary: &Glossary,
) -> Result<Vec<SourceChunk>, ChunkError> {
    let mut chunks = vec![];

    // Models — high signal, process first
    let model_patterns = [
        "**/{models,entities}/**/*.rb",
        "**/models/**/*.py",
        "**/models/**/*.rs",
    ];
    if let Some(chunk) = build_chunk(source_path, &model_patterns, ChunkType::Models, 20)? {
        chunks.push(chunk);
    }

    // Controllers — medium signal, guard clauses
    let controller_patterns = [
        "**/controllers/**/*.rb",
        "**/handlers/**/*.rs",
        "**/routes/**/*.ts",
        "**/views/**/*.py",
    ];
    if let Some(chunk) = build_chunk(source_path, &controller_patterns, ChunkType::Controllers, 15)? {
        chunks.push(chunk);
    }

    // Migrations — low token count, high signal
    let migration_patterns = [
        "**/migrate/**/*.rb",
        "**/migrations/**/*.rb",
        "**/migrations/**/*.sql",
        "**/migrations/**/*.py",
    ];
    if let Some(chunk) = build_chunk(source_path, &migration_patterns, ChunkType::Migrations, 100)? {
        chunks.push(chunk);
    }

    // Tests — high intent signal
    let test_patterns = [
        "**/*_spec.rb",
        "**/*_test.rb",
        "**/test_*.py",
        "**/*_test.rs",
        "**/*.test.ts",
        "**/*.spec.ts",
    ];
    if let Some(chunk) = build_chunk(source_path, &test_patterns, ChunkType::Tests, 15)? {
        chunks.push(chunk);
    }

    // Git — pre-filter to domain terms only
    let git_messages = filtered_git_messages(source_path, glossary)?;
    if !git_messages.is_empty() {
        chunks.push(SourceChunk {
            chunk_type: ChunkType::Git,
            files: vec!["git log".to_string()],
            content: String::new(),
            git_context: Some(git_messages),
            token_estimate: 0,
        });
    }

    Ok(chunks)
}

// ---------------------------------------------------------------------------
// Internals
// ---------------------------------------------------------------------------

fn build_chunk(
    source_path: &Path,
    patterns: &[&str],
    chunk_type: ChunkType,
    max_files: usize,
) -> Result<Option<SourceChunk>, ChunkError> {
    let mut all_files = vec![];

    for pattern in patterns {
        let full = source_path.join(pattern).display().to_string();
        if let Ok(matches) = glob::glob(&full) {
            for entry in matches.flatten() {
                if entry.is_file() {
                    all_files.push(entry);
                }
            }
        }
    }

    if all_files.is_empty() {
        return Ok(None);
    }

    // Sort by modification time (most recent first)
    all_files.sort_by(|a, b| {
        let a_time = a.metadata().and_then(|m| m.modified()).ok();
        let b_time = b.metadata().and_then(|m| m.modified()).ok();
        b_time.cmp(&a_time)
    });

    let selected: Vec<_> = all_files.into_iter().take(max_files).collect();

    let mut content_parts = vec![];
    let mut token_estimate = 0;
    let mut included_files = vec![];

    for file in &selected {
        let file_content = match std::fs::read_to_string(file) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let relative = file
            .strip_prefix(source_path)
            .unwrap_or(file)
            .display()
            .to_string();

        let file_tokens = estimate_tokens(&file_content);
        if token_estimate + file_tokens > MAX_TOKENS_PER_CHUNK && !content_parts.is_empty() {
            break;
        }

        content_parts.push(format!("// FILE: {relative}\n{file_content}"));
        token_estimate += file_tokens;
        included_files.push(relative);
    }

    if content_parts.is_empty() {
        return Ok(None);
    }

    Ok(Some(SourceChunk {
        chunk_type,
        files: included_files,
        content: content_parts.join("\n\n"),
        git_context: None,
        token_estimate,
    }))
}

fn filtered_git_messages(
    path: &Path,
    glossary: &Glossary,
) -> Result<String, ChunkError> {
    let output = std::process::Command::new("git")
        .args(["log", "--oneline", "--no-merges", "--since=90.days"])
        .current_dir(path)
        .output();

    let output = match output {
        Ok(o) if o.status.success() => o,
        _ => return Ok(String::new()),
    };

    let log = String::from_utf8_lossy(&output.stdout);

    const NOISE: &[&str] = &[
        "typo", "wip", "merge", "revert", "bump", "cleanup",
        "formatting", "whitespace", "lint", "feedback", "review",
        "todo", "fixme", "nit",
    ];

    let filtered: Vec<&str> = log
        .lines()
        .filter(|line| {
            let lower = line.to_lowercase();
            let has_domain_term = glossary.contains_domain_term(line);
            let is_noise = NOISE.iter().any(|p| lower.contains(p));
            has_domain_term && !is_noise
        })
        .take(200)
        .collect();

    Ok(filtered.join("\n"))
}

fn estimate_tokens(text: &str) -> usize {
    // Rough estimate: ~4 characters per token
    text.len() / 4
}

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ChunkError(pub String);

impl std::fmt::Display for ChunkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "chunk: {}", self.0)
    }
}

impl From<std::io::Error> for ChunkError {
    fn from(e: std::io::Error) -> Self {
        ChunkError(format!("io: {e}"))
    }
}
