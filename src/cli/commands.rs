use std::io::{self, BufRead, Write};
use std::path::Path;

use chrono::Utc;

use crate::block::*;
use crate::chain::Chain;
use crate::cursor::CursorSet;
use crate::error::Result;
use crate::query::QueryEngine;

use super::output;
use super::prompt;
use super::{CursorCommand, DeclareCommand, QueryCommand, SimulateCommand, WorldCommand};

// ---------------------------------------------------------------------------
// Paths
// ---------------------------------------------------------------------------

fn cursors_path(dir: &Path) -> std::path::PathBuf {
    dir.join("cursors.json")
}

fn open_chain(dir: &Path) -> Result<Chain> {
    Chain::open(dir)
}

fn load_cursors(dir: &Path) -> Result<CursorSet> {
    CursorSet::load_from(&cursors_path(dir))
}

fn save_cursors(dir: &Path, cursors: &CursorSet) -> Result<()> {
    cursors.save_to(&cursors_path(dir))
}

// ---------------------------------------------------------------------------
// INIT
// ---------------------------------------------------------------------------

pub fn init(
    dir: &Path,
    project: Option<String>,
    by: Option<String>,
    name: Option<String>,
    chain_id: Option<String>,
    sig: Option<String>,
) -> Result<()> {
    let project = prompt::string_or("Project ID", project);
    let by = prompt::string_or("Declared by (public key)", by);
    let name = prompt::string_or("Your name", name);
    let chain_id = chain_id.unwrap_or_else(prompt::dev_chain_id);
    let sig = sig.unwrap_or_else(prompt::dev_signature);

    let mut chain = open_chain(dir)?;
    let block = chain.init(&project, &chain_id, &by, &name, &sig)?;
    println!("{}", output::committed(block));
    Ok(())
}

// ---------------------------------------------------------------------------
// DECLARE
// ---------------------------------------------------------------------------

pub fn declare(dir: &Path, cmd: DeclareCommand) -> Result<()> {
    let mut chain = open_chain(dir)?;

    match cmd {
        DeclareCommand::Truth {
            statement,
            by,
            sig,
        } => {
            let statement = prompt::string_or("Statement", statement);
            let by = prompt::string_or("Declared by (public key)", by);
            let sig = sig.unwrap_or_else(prompt::dev_signature);
            let now = Utc::now();

            chain.append_block(Block::Truth(TruthBlock {
                base: make_base(&chain, &statement, &by, &sig, now),
            }))?;
            println!("{}", output::committed(chain.head()?));
        }
        DeclareCommand::Decision {
            statement,
            options_closed,
            by,
            sig,
        } => {
            let statement = prompt::string_or("Statement", statement);
            let options = prompt::list_or("Options closed (foreclosed paths)", options_closed);
            let by = prompt::string_or("Declared by (public key)", by);
            let sig = sig.unwrap_or_else(prompt::dev_signature);
            let now = Utc::now();

            chain.append_block(Block::Decision(DecisionBlock {
                base: make_base(&chain, &statement, &by, &sig, now),
                options_closed: options,
            }))?;
            println!("{}", output::committed(chain.head()?));
        }
        DeclareCommand::Behavior {
            statement,
            story,
            actor,
            preconditions,
            postconditions,
            constraints,
            layer,
            by,
            sig,
        } => {
            let statement = prompt::string_or("Statement", statement);
            let story = prompt::string_or("User story", story);
            let actor = prompt::string_or("Actor", actor);
            let pre = prompt::list_or("Preconditions", preconditions);
            let post = prompt::list_or("Postconditions", postconditions);
            let cons = prompt::list_or("Constraints", constraints);
            let by = prompt::string_or("Declared by (public key)", by);
            let sig = sig.unwrap_or_else(prompt::dev_signature);
            let now = Utc::now();

            chain.append_block(Block::Behavior(BehaviorBlock {
                base: make_base(&chain, &statement, &by, &sig, now),
                story,
                actor,
                preconditions: pre,
                postconditions: post,
                constraints: cons,
                layer,
            }))?;
            println!("{}", output::committed(chain.head()?));
        }
        DeclareCommand::Unknown {
            statement,
            discovered_via,
            by,
            sig,
        } => {
            let statement = prompt::string_or("Statement", statement);
            let method = match discovered_via {
                Some(ref m) => parse_discovery_method(m),
                None => {
                    let idx = prompt::select(
                        "Discovered via",
                        &["production_incident", "meeting", "review", "agent_halt"],
                    );
                    match idx {
                        0 => DiscoveryMethod::ProductionIncident,
                        1 => DiscoveryMethod::Meeting,
                        2 => DiscoveryMethod::Review,
                        _ => DiscoveryMethod::AgentHalt,
                    }
                }
            };
            let by = prompt::string_or("Declared by (public key)", by);
            let sig = sig.unwrap_or_else(prompt::dev_signature);
            let now = Utc::now();

            chain.append_block(Block::Unknown(UnknownBlock {
                base: make_base(&chain, &statement, &by, &sig, now),
                discovered_via: method,
                resolved_by: None,
                resolved_at: None,
            }))?;
            println!("{}", output::committed(chain.head()?));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// SUPERSEDE
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn supersede(
    dir: &Path,
    axiom_id: Option<String>,
    statement: Option<String>,
    reason: Option<String>,
    context_shift: Option<Vec<String>>,
    options_closed: Option<Vec<String>>,
    by: Option<String>,
    sig: Option<String>,
) -> Result<()> {
    let mut chain = open_chain(dir)?;

    let axiom_id = prompt::string_or("Axiom ID to supersede", axiom_id);
    let statement = prompt::string_or("New statement", statement);
    let reason = prompt::string_or("Supersession reason", reason);
    let shifts = prompt::list_or("Context shifts", context_shift);
    let closed = prompt::list_or("Options now closed", options_closed);
    let by = prompt::string_or("Declared by (public key)", by);
    let sig = sig.unwrap_or_else(prompt::dev_signature);
    let now = Utc::now();

    chain.append_block(Block::Supersession(SupersessionBlock {
        base: make_base(&chain, &statement, &by, &sig, now),
        supersedes: axiom_id,
        supersession_reason: reason,
        context_shift: shifts,
        options_closed: closed,
    }))?;
    println!("{}", output::committed(chain.head()?));
    Ok(())
}

// ---------------------------------------------------------------------------
// STATUS
// ---------------------------------------------------------------------------

pub fn status(dir: &Path, json: bool) -> Result<()> {
    let chain = open_chain(dir)?;

    if chain.is_empty() {
        if json {
            println!("{{\"initialized\":false}}");
        } else {
            println!("Chain not initialized. Run: axiom init <project>");
        }
        return Ok(());
    }

    let q = QueryEngine::new(&chain);
    let cursors = load_cursors(dir)?;

    if json {
        let status = serde_json::json!({
            "initialized": true,
            "blocks": chain.len(),
            "head_axiom_id": chain.head()?.axiom_id(),
            "head_block_id": chain.head()?.block_id(),
            "active": q.active_blocks().len(),
            "superseded": q.superseded_blocks().len(),
            "open_unknowns": q.open_unknowns().len(),
            "cursors": cursors.count(),
        });
        println!("{}", serde_json::to_string_pretty(&status).unwrap());
    } else {
        println!("Chain:      {} blocks", chain.len());
        println!(
            "Head:       {} — block {}",
            chain.head()?.axiom_id(),
            chain.head()?.block_id()
        );
        println!("Active:     {}", q.active_blocks().len());
        println!("Superseded: {}", q.superseded_blocks().len());
        println!("Unknowns:   {}", q.open_unknowns().len());
        if cursors.count() > 0 {
            println!("Cursors:    {}", cursors.count());
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// LOG
// ---------------------------------------------------------------------------

pub fn log_chain(dir: &Path, json: bool) -> Result<()> {
    let chain = open_chain(dir)?;

    if chain.is_empty() {
        if json {
            println!("[]");
        } else {
            println!("Chain is empty.");
        }
        return Ok(());
    }

    if json {
        let blocks: Vec<&Block> = chain.iter().collect();
        println!("{}", serde_json::to_string_pretty(&blocks).unwrap());
    } else {
        for block in chain.iter() {
            println!("{}", output::block_oneline(block));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// VERIFY
// ---------------------------------------------------------------------------

pub fn verify(dir: &Path) -> Result<()> {
    let chain = open_chain(dir)?;

    if chain.is_empty() {
        println!("Chain is empty. Nothing to verify.");
        return Ok(());
    }

    chain.verify()?;
    println!("✓ Chain verified: {} blocks, integrity OK", chain.len());
    Ok(())
}

// ---------------------------------------------------------------------------
// SHOW
// ---------------------------------------------------------------------------

pub fn show(dir: &Path, id: Option<String>, json: bool) -> Result<()> {
    let chain = open_chain(dir)?;
    let id = prompt::string_or("Block ID or axiom ID", id);
    let block = resolve_block(&chain, &id)?;

    if json {
        println!("{}", serde_json::to_string_pretty(block).unwrap());
    } else {
        print!("{}", output::block_detail(block));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// WALK
// ---------------------------------------------------------------------------

pub fn walk(dir: &Path) -> Result<()> {
    let chain = open_chain(dir)?;

    if chain.is_empty() {
        println!("Chain is empty. Nothing to walk.");
        return Ok(());
    }

    let mut pos: u64 = 0;
    let head = chain.head_id().unwrap();

    loop {
        let block = chain.get_block(pos)?;
        println!("\n  Block {} of {} ─────────────────────", pos, head);
        print!("{}", output::block_detail(block));

        let can_back = pos > 0;
        let can_fwd = pos < head;

        let mut hint = String::from("  ");
        if can_fwd {
            hint.push_str("[f]orward  ");
        }
        if can_back {
            hint.push_str("[b]ack  ");
        }
        hint.push_str("[g]enesis  [h]ead  [q]uit");

        print!("\n{hint}\n  > ");
        io::stdout().flush().ok();

        let mut input = String::new();
        io::stdin().lock().read_line(&mut input).ok();
        let cmd = input.trim().to_lowercase();

        match cmd.as_str() {
            "f" | "forward" | "n" | "next" if can_fwd => pos += 1,
            "b" | "back" | "p" | "prev" if can_back => pos -= 1,
            "g" | "genesis" => pos = 0,
            "h" | "head" => pos = head,
            "q" | "quit" | "exit" | "" => break,
            _ => println!("  (unrecognized or at boundary)"),
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// CURSOR
// ---------------------------------------------------------------------------

pub fn cursor(dir: &Path, action: CursorCommand) -> Result<()> {
    let chain = open_chain(dir)?;
    let mut cursors = load_cursors(dir)?;

    match action {
        CursorCommand::Create { name, at } => {
            let name = prompt::string_or("Cursor name", name);
            match at.as_str() {
                "genesis" | "0" => cursors.create_at_genesis(&name, &chain)?,
                "head" => cursors.create(&name, &chain)?,
                n => {
                    let id: u64 = n
                        .parse()
                        .map_err(|_| crate::AxiomError::InvalidBlock(format!("bad position: {n}")))?;
                    cursors.create_at(&name, id, &chain)?;
                }
            }
            let block = cursors.current(&name, &chain)?;
            println!("✓ Cursor '{name}' created at block {}", block.block_id());
            save_cursors(dir, &cursors)?;
        }

        CursorCommand::Destroy { name } => {
            let name = prompt::string_or("Cursor name", name);
            cursors.destroy(&name)?;
            println!("✓ Cursor '{name}' destroyed");
            save_cursors(dir, &cursors)?;
        }

        CursorCommand::List { json } => {
            if json {
                let list: Vec<_> = cursors
                    .names()
                    .iter()
                    .map(|n| {
                        let pos = cursors.position(n).unwrap_or(0);
                        serde_json::json!({ "name": n, "position": pos })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&list).unwrap());
            } else if cursors.count() == 0 {
                println!("No cursors.");
            } else {
                for name in cursors.names() {
                    let pos = cursors.position(name)?;
                    let block = chain.get_block(pos)?;
                    let at_g = pos == 0;
                    let at_h = pos == chain.head_id().unwrap_or(0);
                    let marker = if at_g {
                        " (genesis)"
                    } else if at_h {
                        " (head)"
                    } else {
                        ""
                    };
                    println!(
                        "  {name} → block {pos}{marker} [{}] \"{}\"",
                        block.type_name(),
                        block.base().statement
                    );
                }
            }
        }

        CursorCommand::Goto { name, position } => {
            let name = prompt::string_or("Cursor name", name);
            let pos = prompt::string_or("Position (genesis, head, or block number)", position);
            match pos.as_str() {
                "genesis" | "0" => cursors.reset_to_genesis(&name)?,
                "head" => cursors.reset_to_head(&name, &chain)?,
                n => {
                    let id: u64 = n
                        .parse()
                        .map_err(|_| crate::AxiomError::InvalidBlock(format!("bad position: {n}")))?;
                    chain.get_block(id)?;
                    cursors.destroy(&name)?;
                    cursors.create_at(&name, id, &chain)?;
                }
            }
            let block = cursors.current(&name, &chain)?;
            println!(
                "✓ '{name}' → block {} [{}] \"{}\"",
                block.block_id(),
                block.type_name(),
                block.base().statement
            );
            save_cursors(dir, &cursors)?;
        }

        CursorCommand::Forward { name } => {
            let name = prompt::string_or("Cursor name", name);
            let block = cursors.move_forward(&name, &chain)?;
            println!(
                "→ block {} [{}] \"{}\"",
                block.block_id(),
                block.type_name(),
                block.base().statement
            );
            save_cursors(dir, &cursors)?;
        }

        CursorCommand::Backward { name } => {
            let name = prompt::string_or("Cursor name", name);
            let block = cursors.move_backward(&name, &chain)?;
            println!(
                "← block {} [{}] \"{}\"",
                block.block_id(),
                block.type_name(),
                block.base().statement
            );
            save_cursors(dir, &cursors)?;
        }

        CursorCommand::Show { name, json } => {
            let name = prompt::string_or("Cursor name", name);
            let block = cursors.current(&name, &chain)?;
            if json {
                let pos = cursors.position(&name)?;
                let out = serde_json::json!({
                    "cursor": name,
                    "position": pos,
                    "head": chain.head_id().unwrap_or(0),
                    "at_genesis": cursors.is_at_genesis(&name)?,
                    "at_head": cursors.is_at_head(&name, &chain)?,
                    "can_forward": cursors.can_move_forward(&name, &chain)?,
                    "can_backward": cursors.can_move_backward(&name)?,
                    "block": block,
                });
                println!("{}", serde_json::to_string_pretty(&out).unwrap());
            } else {
                let pos = cursors.position(&name)?;
                println!("  Cursor:       {name}");
                println!(
                    "  Position:     {} / {}",
                    pos,
                    chain.head_id().unwrap_or(0)
                );
                println!("  At genesis:   {}", cursors.is_at_genesis(&name)?);
                println!("  At head:      {}", cursors.is_at_head(&name, &chain)?);
                println!(
                    "  Can forward:  {}",
                    cursors.can_move_forward(&name, &chain)?
                );
                println!("  Can backward: {}", cursors.can_move_backward(&name)?);
                println!();
                print!("{}", output::block_detail(block));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// QUERY
// ---------------------------------------------------------------------------

pub fn query(dir: &Path, cmd: QueryCommand) -> Result<()> {
    let chain = open_chain(dir)?;
    let q = QueryEngine::new(&chain);

    match cmd {
        QueryCommand::Active { json } => {
            print_query("Active blocks", &q.active_blocks(), json);
        }
        QueryCommand::Truths { json } => {
            print_query("Truths", &q.blocks_by_type("truth"), json);
        }
        QueryCommand::Decisions { json } => {
            print_query("Decisions", &q.blocks_by_type("decision"), json);
        }
        QueryCommand::Behaviors { json } => {
            print_query("Behaviors", &q.blocks_by_type("behavior"), json);
        }
        QueryCommand::Unknowns { json } => {
            print_query("Open unknowns", &q.open_unknowns(), json);
        }
        QueryCommand::Superseded { json } => {
            print_query("Superseded", &q.superseded_blocks(), json);
        }
        QueryCommand::ByDeclarer { key, json } => {
            let key = prompt::string_or("Public key", key);
            print_query(
                &format!("Blocks by {key}"),
                &q.blocks_by_declarer(&key),
                json,
            );
        }
        QueryCommand::Trail { axiom_id, json } => {
            let id = prompt::string_or("Axiom ID", axiom_id);
            print_query(
                &format!("Trail from {id}"),
                &q.supersession_chain(&id),
                json,
            );
        }
        QueryCommand::Rejections { json } => {
            let rejections = q.rejection_log()?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&rejections).unwrap()
                );
            } else {
                println!("Rejections ({})", rejections.len());
                if rejections.is_empty() {
                    println!("  (none)");
                } else {
                    for r in &rejections {
                        println!("{}", output::rejection_oneline(r));
                    }
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn make_base(
    chain: &Chain,
    statement: &str,
    declared_by: &str,
    signature: &str,
    now: chrono::DateTime<Utc>,
) -> BaseBlock {
    let project_id = chain
        .genesis()
        .map(|g| g.project_id().to_string())
        .unwrap_or_default();
    let chain_id = chain
        .genesis()
        .map(|g| g.base().chain_id.clone())
        .unwrap_or_default();

    BaseBlock {
        block_id: chain.next_block_id(),
        axiom_id: chain.next_axiom_id(),
        project_id,
        chain_id,
        statement: statement.to_string(),
        declared_at: now,
        declared_by: declared_by.to_string(),
        signature: signature.to_string(),
        required_signatures: 1,
        signatures: vec![SignatureRecord {
            public_key: declared_by.to_string(),
            signed_at: now,
        }],
        status: BlockStatus::Active,
        superseded_at: None,
        superseded_by: None,
    }
}

fn resolve_block<'a>(chain: &'a Chain, id: &str) -> Result<&'a Block> {
    if let Ok(block_id) = id.parse::<u64>() {
        return chain.get_block(block_id);
    }
    chain
        .iter()
        .find(|b| b.axiom_id() == id)
        .ok_or_else(|| crate::AxiomError::InvalidBlock(format!("not found: {id}")))
}

fn parse_discovery_method(s: &str) -> DiscoveryMethod {
    match s.to_lowercase().as_str() {
        "production_incident" | "incident" => DiscoveryMethod::ProductionIncident,
        "meeting" => DiscoveryMethod::Meeting,
        "review" => DiscoveryMethod::Review,
        "agent_halt" | "halt" => DiscoveryMethod::AgentHalt,
        _ => DiscoveryMethod::Review,
    }
}

// ---------------------------------------------------------------------------
// WORLD
// ---------------------------------------------------------------------------

pub fn world(dir: &Path, cmd: WorldCommand) -> Result<()> {
    match cmd {
        WorldCommand::Build { json } => {
            println!("Building world...");
            let world = crate::world::World::build(dir).map_err(|e| {
                crate::AxiomError::InvalidBlock(format!("world build failed: {e}"))
            })?;

            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&world).unwrap()
                );
            } else {
                let status = match world.domain_model.status {
                    crate::world::domain::DomainModelStatus::Derived => "derived",
                    crate::world::domain::DomainModelStatus::Pending => "pending",
                };
                println!("✓ world.json written");
                println!("  Project:      {}", world.project_id);
                println!("  Chain:        {}", world.chain_id);
                println!("  Block:        {}", world.built_from_block);
                println!("  Axioms:       {} active", world.axiom_set.active.len());
                println!("  Unknowns:     {}", world.axiom_set.unknowns.len());
                println!("  Cascades:     {} edges, {} nodes", world.cascade_graph.edges.len(), world.cascade_graph.nodes.len());
                println!("  Domain:       {status}");
                println!("  Entities:     {}", world.domain_model.entities.len());
                println!("  Aggregates:   {}", world.domain_model.aggregates.len());
                println!("  Behaviors:    {}", world.behavior_set.behaviors.len());
                println!("  Glossary:     {} terms", world.glossary.len());
                println!("  Anomalies:    {}", world.anomalies.len());
                println!("  Candidates:   {}", world.candidates.len());
                let layers = world.cascade_graph.layers();
                if !layers.is_empty() {
                    println!("  Layers:       {}", layers.join(", "));
                }
                let shared = world.cascade_graph.shared_nodes();
                if !shared.is_empty() {
                    println!("  Shared nodes: {}", shared.len());
                }
                if let Some(ref reason) = world.domain_model.pending_reason {
                    println!("  Pending:      {reason}");
                }
                let cycles = world.cascade_graph.detect_cycles();
                if !cycles.is_empty() {
                    println!("  ⚠ Cycle:      {}", cycles.join(" → "));
                }
                // Print anomaly summary
                if !world.anomalies.is_empty() {
                    println!();
                    println!("  ═══ Anomalies ═══");
                    for a in &world.anomalies {
                        println!("  {:?} [{:?}] {}", a.anomaly_type, a.severity, a.evidence);
                    }
                }
                // Print candidate summary
                if !world.candidates.is_empty() {
                    println!();
                    println!("  ═══ Axiom Candidates ═══");
                    for c in &world.candidates {
                        println!("  [{}] {} ({})", c.candidate_type, c.statement, c.confidence);
                        println!("    ↳ {}", c.rationale);
                    }
                }
            }
            Ok(())
        }

        WorldCommand::Cascade { node, json } => {
            let world = load_world(dir)?;
            let node_id = prompt::string_or("Node ID", node);

            let cascade = &world.cascade_graph;

            let node_meta = cascade.nodes.get(&node_id);
            let node_layer = node_meta.and_then(|n| n.layer.as_deref());
            let node_shared = node_meta.map(|n| n.shared).unwrap_or(false);

            if json {
                let info = serde_json::json!({
                    "node": node_id,
                    "layer": node_layer,
                    "shared": node_shared,
                    "depends_on": cascade.what_depends_on(&node_id),
                    "affects": cascade.what_does_this_affect(&node_id),
                    "safe_to_change": cascade.safe_to_change(&node_id),
                    "cascade_depth": cascade.cascade_depth(&node_id),
                });
                println!("{}", serde_json::to_string_pretty(&info).unwrap());
            } else {
                let deps = cascade.what_depends_on(&node_id);
                let affects = cascade.what_does_this_affect(&node_id);

                println!("Node: {node_id}");
                if let Some(layer) = node_layer {
                    println!("  Layer:          {layer}");
                }
                if node_shared {
                    println!("  Shared:         yes");
                }
                println!("  Safe to change: {}", cascade.safe_to_change(&node_id));
                println!("  Cascade depth:  {}", cascade.cascade_depth(&node_id));

                if deps.is_empty() {
                    println!("  Depends on:     (nothing)");
                } else {
                    println!("  Depends on:");
                    for d in deps {
                        println!("    → {d}");
                    }
                }

                if affects.is_empty() {
                    println!("  Affects:        (nothing)");
                } else {
                    println!("  Affects:");
                    for a in affects {
                        println!("    → {a}");
                    }
                }
            }
            Ok(())
        }

        WorldCommand::Behaviors { json } => {
            let world = load_world(dir)?;

            let available = world.behavior_set.behaviors_available_in(
                &world.axiom_set,
                &world.cascade_graph,
            );
            let blocked = world.behavior_set.behaviors_blocked_in(
                &world.axiom_set,
                &world.cascade_graph,
            );

            if json {
                let info = serde_json::json!({
                    "available": available.iter().map(|b| &b.id).collect::<Vec<_>>(),
                    "blocked": blocked.iter().map(|(b, reasons)| {
                        serde_json::json!({
                            "id": b.id,
                            "reasons": reasons.iter().map(|r| &r.axiom).collect::<Vec<_>>(),
                        })
                    }).collect::<Vec<_>>(),
                });
                println!("{}", serde_json::to_string_pretty(&info).unwrap());
            } else {
                println!("Available ({}):", available.len());
                for b in &available {
                    println!("  ● {} — {}", b.id, b.name);
                }
                if !blocked.is_empty() {
                    println!("Blocked ({}):", blocked.len());
                    for (b, reasons) in &blocked {
                        println!("  ○ {} — {}", b.id, b.name);
                        for r in reasons {
                            println!("    ✗ {}", r.axiom);
                        }
                    }
                }
            }
            Ok(())
        }

        WorldCommand::Glossary { layer, term, json } => {
            let world = load_world(dir)?;
            let glossary = &world.glossary;

            if let Some(ref t) = term {
                // Lookup a specific term
                if let Some(entry) = glossary.get(t) {
                    if json {
                        println!("{}", serde_json::to_string_pretty(entry).unwrap());
                    } else {
                        println!("  Term:       {}", entry.term);
                        println!("  First seen: {}", entry.first_seen_in);
                        println!("  Usage:      {} axioms", entry.usage_count);
                        if let Some(ref layer) = entry.layer {
                            println!("  Layer:      {layer}");
                        }
                    }
                } else if json {
                    println!("null");
                } else {
                    println!("  Term '{}' not found in glossary.", t);
                }
            } else {
                // List terms — optionally filtered by layer
                let entries = if let Some(ref l) = layer {
                    glossary.glossary_for(l)
                } else {
                    glossary.by_usage()
                };

                if json {
                    println!("{}", serde_json::to_string_pretty(&entries).unwrap());
                } else {
                    let label = layer.as_deref().unwrap_or("all");
                    println!("Glossary — {} ({} terms):", label, entries.len());
                    for entry in &entries {
                        let layer_tag = entry.layer.as_deref().unwrap_or("");
                        if layer_tag.is_empty() {
                            println!("  {} ({})", entry.term, entry.usage_count);
                        } else {
                            println!("  {} ({}) [{}]", entry.term, entry.usage_count, layer_tag);
                        }
                    }
                }
            }
            Ok(())
        }

        WorldCommand::Simulate { action } => simulate(dir, action),
    }
}

fn simulate(dir: &Path, cmd: SimulateCommand) -> Result<()> {
    let world = load_world(dir)?;
    let mut sim = world.simulator.clone();

    match cmd {
        SimulateCommand::Flip { axiom_id, statement, json } => {
            let axiom_id = prompt::string_or("Axiom ID to flip", axiom_id);
            let statement = prompt::string_or("New statement", statement);

            sim.begin_simulation();
            let affected = sim.flip(&axiom_id, statement).map_err(|e| {
                crate::AxiomError::InvalidBlock(format!("simulation flip failed: {e}"))
            })?;
            let delta = sim.delta().map_err(|e| {
                crate::AxiomError::InvalidBlock(format!("simulation delta failed: {e}"))
            })?;

            if json {
                println!("{}", serde_json::to_string_pretty(delta).unwrap());
            } else {
                println!("Flipped: {axiom_id}");
                println!("  Nodes affected: {}", affected.len());
                for a in &affected {
                    println!("    → {a}");
                }
                if !delta.behaviors_blocked.is_empty() {
                    println!("  Behaviors now blocked:");
                    for b in &delta.behaviors_blocked {
                        println!("    ✗ {b}");
                    }
                }
                if !delta.behaviors_enabled.is_empty() {
                    println!("  Behaviors now enabled:");
                    for b in &delta.behaviors_enabled {
                        println!("    ● {b}");
                    }
                }
            }

            sim.discard().ok();
            Ok(())
        }

        SimulateCommand::Execute { behavior_id, json } => {
            let behavior_id = prompt::string_or("Behavior ID to execute", behavior_id);

            sim.begin_simulation();
            let added = sim.execute(&behavior_id).map_err(|e| {
                crate::AxiomError::InvalidBlock(format!("simulation execute failed: {e}"))
            })?;
            let delta = sim.delta().map_err(|e| {
                crate::AxiomError::InvalidBlock(format!("simulation delta failed: {e}"))
            })?;

            if json {
                println!("{}", serde_json::to_string_pretty(delta).unwrap());
            } else {
                println!("Executed: {behavior_id}");
                println!("  Axioms added:");
                for a in &added {
                    println!("    + {a}");
                }
                if !delta.behaviors_blocked.is_empty() {
                    println!("  Behaviors now blocked:");
                    for b in &delta.behaviors_blocked {
                        println!("    ✗ {b}");
                    }
                }
                if !delta.behaviors_enabled.is_empty() {
                    println!("  Behaviors now enabled:");
                    for b in &delta.behaviors_enabled {
                        println!("    ● {b}");
                    }
                }
            }

            sim.discard().ok();
            Ok(())
        }
    }
}

fn load_world(dir: &Path) -> Result<crate::world::World> {
    let world_path = dir.join("world.json");
    if !world_path.exists() {
        return Err(crate::AxiomError::InvalidBlock(
            "world.json not found — run `axiom world build` first".to_string(),
        ));
    }
    let content = std::fs::read_to_string(&world_path)?;
    let world: crate::world::World = serde_json::from_str(&content)
        .map_err(|e| crate::AxiomError::InvalidBlock(format!("invalid world.json: {e}")))?;
    Ok(world)
}

// ---------------------------------------------------------------------------
// DERIVE
// ---------------------------------------------------------------------------

pub fn derive(
    dir: &Path,
    from: std::path::PathBuf,
    phase: String,
    auto_high: bool,
    by: Option<String>,
    sig: Option<String>,
) -> Result<()> {
    let by = prompt::string_or("Declared by (public key)", by);
    let sig = sig.unwrap_or_else(prompt::dev_signature);

    let derive_phase = match phase.to_lowercase().as_str() {
        "vocabulary" | "vocab" | "v" | "1" => crate::derive::DerivePhase::Vocabulary,
        "axioms" | "axiom" | "a" | "2" => crate::derive::DerivePhase::Axioms,
        _ => {
            return Err(crate::AxiomError::InvalidBlock(format!(
                "unknown phase: {phase} — use 'vocabulary' or 'axioms'"
            )));
        }
    };

    let source_path = if from.is_absolute() {
        from
    } else {
        std::env::current_dir()?.join(from)
    };

    if !source_path.exists() {
        return Err(crate::AxiomError::InvalidBlock(format!(
            "source path not found: {}",
            source_path.display()
        )));
    }

    let options = crate::derive::DeriveOptions { auto_high };

    let session = crate::derive::run(&source_path, dir, derive_phase, &by, &sig, options).map_err(|e| {
        crate::AxiomError::InvalidBlock(format!("derive failed: {e}"))
    })?;

    println!("\n  source:     {}", session.source_path);
    println!("  found:      {}", session.candidates_found);
    println!("  declared:   {}", session.candidates_declared);
    println!("  rejected:   {}", session.candidates_rejected);
    println!("  skipped:    {}", session.candidates_skipped);
    if session.drift_found > 0 {
        println!("  drift:      {}", session.drift_found);
    }

    Ok(())
}

fn print_query(label: &str, blocks: &[&Block], json: bool) {
    if json {
        println!("{}", output::block_list(blocks, true));
    } else {
        println!("{label} ({})", blocks.len());
        println!("{}", output::block_list(blocks, false));
    }
}
