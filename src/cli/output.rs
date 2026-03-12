use crate::block::{Block, RejectionRecord};

/// One-line summary of a block.
pub fn block_oneline(block: &Block) -> String {
    let status = if block.is_active() { "●" } else { "○" };
    format!(
        "{} {} [{}] \"{}\"",
        status,
        block.axiom_id(),
        block.type_name(),
        block.base().statement
    )
}

/// Detailed view of a block.
pub fn block_detail(block: &Block) -> String {
    let base = block.base();
    let mut out = String::new();

    out.push_str(&format!("  Block {} — {}\n", base.block_id, base.axiom_id));
    out.push_str(&format!("  Type:       {}\n", block.type_name()));
    out.push_str(&format!("  Statement:  {}\n", base.statement));
    out.push_str(&format!(
        "  Declared:   {}\n",
        base.declared_at.format("%Y-%m-%d %H:%M:%S UTC")
    ));
    out.push_str(&format!("  By:         {}\n", base.declared_by));
    out.push_str(&format!(
        "  Signatures: {}/{}\n",
        base.signatures.len(),
        base.required_signatures
    ));

    let status_str = if block.is_active() {
        "active"
    } else {
        "superseded"
    };
    out.push_str(&format!("  Status:     {status_str}\n"));

    match block {
        Block::Genesis(g) => {
            if let Some(ref parent) = g.parent_chain {
                out.push_str(&format!("  Parent:     {parent}\n"));
            }
            for p in &g.participants {
                out.push_str(&format!(
                    "  Participant: {} ({}) — {}\n",
                    p.name, p.role, p.public_key
                ));
            }
        }
        Block::Decision(d) => {
            out.push_str(&format!("  Closed:     {}\n", d.options_closed.join(", ")));
        }
        Block::Behavior(b) => {
            out.push_str(&format!("  Story:      {}\n", b.story));
            out.push_str(&format!("  Actor:      {}\n", b.actor));
            if let Some(ref layer) = b.layer {
                out.push_str(&format!("  Layer:      {layer}\n"));
            }
            out.push_str(&format!("  Pre:        {}\n", b.preconditions.join(", ")));
            out.push_str(&format!("  Post:       {}\n", b.postconditions.join(", ")));
            if !b.constraints.is_empty() {
                out.push_str(&format!(
                    "  Constraints: {}\n",
                    b.constraints.join(", ")
                ));
            }
        }
        Block::Unknown(u) => {
            out.push_str(&format!("  Discovered: {:?}\n", u.discovered_via));
            if let Some(ref resolved_by) = u.resolved_by {
                out.push_str(&format!("  Resolved:   {resolved_by}\n"));
            }
        }
        Block::Supersession(s) => {
            out.push_str(&format!("  Supersedes: {}\n", s.supersedes));
            out.push_str(&format!("  Reason:     {}\n", s.supersession_reason));
            for shift in &s.context_shift {
                out.push_str(&format!("  Shift:      {shift}\n"));
            }
            out.push_str(&format!("  Closed:     {}\n", s.options_closed.join(", ")));
        }
        _ => {}
    }

    out
}

/// Committed confirmation message.
pub fn committed(block: &Block) -> String {
    format!(
        "✓ {} [{}] committed at block {}",
        block.axiom_id(),
        block.type_name(),
        block.block_id()
    )
}

/// One-line summary of a rejection record.
pub fn rejection_oneline(r: &RejectionRecord) -> String {
    format!(
        "  ✗ {} [{}] \"{}\" — {} ({}/{} sigs, {} rejections)",
        r.rejection_id,
        r.proposed_type,
        r.proposed_statement,
        r.outcome,
        r.signatures_received,
        r.required_signatures,
        r.explicit_rejections.len(),
    )
}

/// Format a block list for display (human) or JSON.
pub fn block_list(blocks: &[&Block], json: bool) -> String {
    if json {
        serde_json::to_string_pretty(&blocks).unwrap_or_else(|_| "[]".into())
    } else if blocks.is_empty() {
        "  (none)".into()
    } else {
        blocks
            .iter()
            .map(|b| format!("  {}", block_oneline(b)))
            .collect::<Vec<_>>()
            .join("\n")
    }
}
