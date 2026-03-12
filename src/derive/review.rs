use std::io::{self, BufRead, Write};

use crate::chain::Chain;
use crate::derive::candidate::{Candidate, CandidateType};
use crate::derive::scanner::TermCandidate;
use crate::derive::slm_interpreter::ClassifiedTerms;
use crate::derive::{DeriveError, DeriveSession};

// ---------------------------------------------------------------------------
// Phase 1 — Vocabulary review
// ---------------------------------------------------------------------------

/// Interactive session for reviewing extracted vocabulary terms.
/// Human approves domain terms, rejects noise.
/// Approved terms become the glossary for Phase 2.
pub fn vocabulary_session(
    terms: Vec<TermCandidate>,
    chain: &mut Chain,
    declared_by: &str,
    signature: &str,
) -> Result<DeriveSession, DeriveError> {
    let total = terms.len();
    let mut approved = 0;
    let mut rejected = 0;

    println!("\nreview session — approve domain terms, reject noise:\n");

    let mut approved_terms: Vec<String> = vec![];

    for (i, term) in terms.iter().enumerate() {
        println!(
            "[{}/{}] \"{}\"        appears {} times across {} files",
            i + 1,
            total,
            term.term,
            term.count,
            term.files.len(),
        );

        loop {
            print!("  approve as domain term? [y/n] > ");
            io::stdout().flush().unwrap();

            let mut input = String::new();
            io::stdin().lock().read_line(&mut input).unwrap();
            let input = input.trim().to_lowercase();

            match input.as_str() {
                "y" | "yes" => {
                    approved_terms.push(term.term.clone());
                    approved += 1;
                    break;
                }
                "n" | "no" => {
                    rejected += 1;
                    break;
                }
                _ => {
                    println!("  y / n");
                }
            }
        }
        println!();
    }

    // Declare each approved term as a truth axiom on the chain
    for term in &approved_terms {
        commit_term(chain, term, declared_by, signature)?;
    }

    println!(
        "\nglossary bootstrapped: {} terms approved, {} rejected",
        approved, rejected
    );
    println!("axiom world glossary — ready");

    Ok(DeriveSession {
        source_path: String::new(),
        candidates_found: total,
        candidates_declared: approved,
        candidates_rejected: rejected,
        candidates_skipped: 0,
        drift_found: 0,
    })
}

// ---------------------------------------------------------------------------
// Phase 1b — SLM-assisted vocabulary review
// ---------------------------------------------------------------------------

/// SLM-assisted vocabulary review. Terms are pre-classified into three buckets:
/// - domain: auto-approved (human shown summary, can override)
/// - noise: auto-rejected (human shown summary, can override)
/// - review: human decides one by one
///
/// A 1000-term scan becomes ~50 human decisions instead of 1000.
pub fn vocabulary_session_classified(
    classified: ClassifiedTerms,
    chain: &mut Chain,
    declared_by: &str,
    signature: &str,
) -> Result<DeriveSession, DeriveError> {
    let total = classified.domain.len() + classified.noise.len() + classified.review.len();
    let mut approved_terms: Vec<String> = vec![];

    // --- Auto-approved domain terms ---
    if !classified.domain.is_empty() {
        println!(
            "SLM auto-approved {} domain terms:",
            classified.domain.len()
        );
        for t in &classified.domain {
            println!("  ✓ {} ({}x)", t.term, t.count);
        }

        print!("\naccept all? [y/n] > ");
        io::stdout().flush().unwrap();
        let mut input = String::new();
        io::stdin().lock().read_line(&mut input).unwrap();
        let input = input.trim().to_lowercase();

        if input == "n" || input == "no" {
            // Human overrides — review each one
            println!();
            for t in &classified.domain {
                println!("  \"{}\" ({}x, {} files)", t.term, t.count, t.files.len());
                print!("    keep? [y/n] > ");
                io::stdout().flush().unwrap();
                let mut resp = String::new();
                io::stdin().lock().read_line(&mut resp).unwrap();
                if resp.trim().to_lowercase() != "n" {
                    approved_terms.push(t.term.clone());
                }
            }
        } else {
            for t in &classified.domain {
                approved_terms.push(t.term.clone());
            }
        }
    }

    // --- Auto-rejected noise terms ---
    if !classified.noise.is_empty() {
        println!(
            "\nSLM auto-rejected {} noise terms:",
            classified.noise.len()
        );
        let show_count = classified.noise.len().min(10);
        for t in classified.noise.iter().take(show_count) {
            println!("  ✗ {} ({}x)", t.term, t.count);
        }
        if classified.noise.len() > show_count {
            println!(
                "  ... and {} more",
                classified.noise.len() - show_count
            );
        }

        print!("\naccept rejections? [y/n] > ");
        io::stdout().flush().unwrap();
        let mut input = String::new();
        io::stdin().lock().read_line(&mut input).unwrap();
        let input = input.trim().to_lowercase();

        if input == "n" || input == "no" {
            // Human overrides — review each noise term
            println!();
            for t in &classified.noise {
                println!("  \"{}\" ({}x, {} files)", t.term, t.count, t.files.len());
                print!("    rescue as domain term? [y/n] > ");
                io::stdout().flush().unwrap();
                let mut resp = String::new();
                io::stdin().lock().read_line(&mut resp).unwrap();
                if resp.trim().to_lowercase() == "y" {
                    approved_terms.push(t.term.clone());
                }
            }
        }
    }

    // --- Borderline terms — human reviews each one ---
    if !classified.review.is_empty() {
        println!(
            "\n{} terms need your judgment:\n",
            classified.review.len()
        );

        for (i, t) in classified.review.iter().enumerate() {
            println!(
                "[{}/{}] \"{}\"        {} times across {} files",
                i + 1,
                classified.review.len(),
                t.term,
                t.count,
                t.files.len(),
            );

            loop {
                print!("  domain term? [y/n] > ");
                io::stdout().flush().unwrap();

                let mut input = String::new();
                io::stdin().lock().read_line(&mut input).unwrap();
                let input = input.trim().to_lowercase();

                match input.as_str() {
                    "y" | "yes" => {
                        approved_terms.push(t.term.clone());
                        break;
                    }
                    "n" | "no" => break,
                    _ => println!("  y / n"),
                }
            }
        }
    }

    // Commit approved terms to chain
    let approved_count = approved_terms.len();
    let rejected_count = total - approved_count;

    for term in &approved_terms {
        commit_term(chain, term, declared_by, signature)?;
    }

    println!(
        "\nglossary bootstrapped: {} terms approved, {} rejected",
        approved_count, rejected_count
    );
    println!("axiom world glossary — ready");

    Ok(DeriveSession {
        source_path: String::new(),
        candidates_found: total,
        candidates_declared: approved_count,
        candidates_rejected: rejected_count,
        candidates_skipped: 0,
        drift_found: 0,
    })
}

/// Commit a single term as a truth axiom on the chain.
fn commit_term(
    chain: &mut Chain,
    term: &str,
    declared_by: &str,
    signature: &str,
) -> Result<(), DeriveError> {
    let statement = format!("{term} is a domain term");
    let now = chrono::Utc::now();
    let base = crate::block::BaseBlock {
        block_id: chain.next_block_id(),
        axiom_id: chain.next_axiom_id(),
        project_id: chain
            .genesis()
            .map(|g| g.project_id().to_string())
            .unwrap_or_default(),
        chain_id: chain
            .genesis()
            .map(|g| g.base().chain_id.clone())
            .unwrap_or_default(),
        statement,
        declared_at: now,
        declared_by: declared_by.to_string(),
        signature: signature.to_string(),
        required_signatures: 1,
        signatures: vec![crate::block::SignatureRecord {
            public_key: declared_by.to_string(),
            signed_at: now,
        }],
        status: crate::block::BlockStatus::Active,
        superseded_at: None,
        superseded_by: None,
    };

    chain
        .append_block(crate::block::Block::Truth(crate::block::TruthBlock {
            base,
        }))
        .map_err(DeriveError::Chain)
}

// ---------------------------------------------------------------------------
// Phase 2 — Axiom review
// ---------------------------------------------------------------------------

/// Interactive session for reviewing axiom candidates.
/// Human declares, rejects, edits, or skips each candidate.
///
/// Display order:
///   1. type badge + confidence
///   2. statement (the proposed declaration)
///   3. reasoning (one sentence why — from SLM)
///   4. source (file and line)
///   5. evidence (collapsed — expand with ?)
///
/// Inputs:
///   y / enter — declare as-is (fastest path)
///   e         — edit statement then declare
///   n         — reject
///   s         — skip (revisit later)
///   ?         — expand evidence (show full source context)
pub fn axiom_session(
    candidates: Vec<Candidate>,
    chain: &mut Chain,
    declared_by: &str,
    signature: &str,
) -> Result<DeriveSession, DeriveError> {
    let total = candidates.len();
    let mut declared = 0;
    let mut rejected = 0;
    let mut skipped = 0;

    println!("\nreview session — {} candidates\n", total);

    for (i, candidate) in candidates.iter().enumerate() {
        // Display candidate (evidence collapsed)
        print_candidate(i + 1, total, candidate, false);

        // Get human decision
        loop {
            print!("  declare? [y/n/e/s/?] > ");
            io::stdout().flush().unwrap();

            let mut input = String::new();
            io::stdin().lock().read_line(&mut input).unwrap();
            let input = input.trim().to_lowercase();

            match input.as_str() {
                "y" | "yes" | "" => {
                    // Declare as-is — enter is alias for y (fastest path)
                    candidate
                        .commit_to_chain(chain, declared_by, signature, None)
                        .map_err(DeriveError::Chain)?;
                    let axiom_id = chain
                        .head()
                        .map(|b| b.axiom_id().to_string())
                        .unwrap_or_default();
                    println!(
                        "  ✓ {axiom_id} [{}] committed\n",
                        candidate.candidate_type
                    );
                    declared += 1;
                    break;
                }
                "n" | "no" => {
                    println!("  ✗ rejected\n");
                    rejected += 1;
                    break;
                }
                "e" | "edit" => {
                    print!("  Statement: > ");
                    io::stdout().flush().unwrap();

                    let mut edited = String::new();
                    io::stdin().lock().read_line(&mut edited).unwrap();
                    let edited = edited.trim().to_string();

                    if !edited.is_empty() {
                        candidate
                            .commit_to_chain(
                                chain,
                                declared_by,
                                signature,
                                Some(edited),
                            )
                            .map_err(DeriveError::Chain)?;
                        let axiom_id = chain
                            .head()
                            .map(|b| b.axiom_id().to_string())
                            .unwrap_or_default();
                        println!(
                            "  ✓ {axiom_id} [{}] committed\n",
                            candidate.candidate_type
                        );
                        declared += 1;
                    } else {
                        println!("  — empty edit, skipped\n");
                        skipped += 1;
                    }
                    break;
                }
                "s" | "skip" => {
                    println!("  — skipped\n");
                    skipped += 1;
                    break;
                }
                "?" => {
                    // Expand evidence — show full source context
                    print_candidate(i + 1, total, candidate, true);
                    // Loop back to prompt
                }
                _ => {
                    println!("  y / n / e / s / ?");
                }
            }
        }
    }

    println!("\nsession complete:");
    println!("  {} candidates reviewed", total);
    println!("  {} declared", declared);
    println!("  {} rejected", rejected);
    println!("  {} skipped", skipped);

    Ok(DeriveSession {
        source_path: String::new(),
        candidates_found: total,
        candidates_declared: declared,
        candidates_rejected: rejected,
        candidates_skipped: skipped,
        drift_found: 0,
    })
}

// ---------------------------------------------------------------------------
// Display
// ---------------------------------------------------------------------------

fn print_candidate(
    index: usize,
    total: usize,
    candidate: &Candidate,
    show_evidence: bool,
) {
    let type_label = match candidate.candidate_type {
        CandidateType::Truth => "truth",
        CandidateType::Decision => "decision",
        CandidateType::Behavior => "behavior",
        CandidateType::Unknown => "unknown",
    };

    // 1. Type badge + confidence
    println!(
        "[{}/{}] {:<12} confidence: {}",
        index,
        total,
        type_label,
        candidate.confidence.label()
    );

    // 2. Statement
    println!("  \"{}\"", candidate.statement);

    // 3. Reasoning (if present — from SLM)
    if let Some(ref reasoning) = candidate.reasoning {
        println!("  why: {reasoning}");
    }

    // 4. Source
    println!("  source: {}", candidate.source);

    // Actor + preconditions (if behavior)
    if let Some(ref actor) = candidate.actor {
        println!("  actor: {actor}");
    }
    if !candidate.preconditions.is_empty() {
        println!("  preconditions: {}", candidate.preconditions.join(", "));
    }
    if !candidate.postconditions.is_empty() {
        println!(
            "  postconditions: {}",
            candidate.postconditions.join(", ")
        );
    }

    // 5. Evidence (collapsed by default, expand with ?)
    if show_evidence {
        println!("  evidence:");
        for line in candidate.evidence.lines() {
            println!("    {line}");
        }
    }

    println!();
}
