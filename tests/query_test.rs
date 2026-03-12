use axiom::block::*;
use axiom::chain::Chain;
use axiom::QueryEngine;
use chrono::Utc;
use tempfile::TempDir;

fn init_chain(dir: &std::path::Path) -> Chain {
    let mut chain = Chain::open(dir).unwrap();
    chain
        .init("test", "0xTEST", "pk-alice", "Alice", "sig-genesis")
        .unwrap();
    chain
}

fn append_truth(chain: &mut Chain, statement: &str) {
    let now = Utc::now();
    chain
        .append_block(Block::Truth(TruthBlock {
            base: BaseBlock {
                block_id: chain.next_block_id(),
                axiom_id: chain.next_axiom_id(),
                project_id: "test".into(),
                chain_id: "0xTEST".into(),
                statement: statement.into(),
                declared_at: now,
                declared_by: "pk-alice".into(),
                signature: "sig".into(),
                required_signatures: 1,
                signatures: vec![SignatureRecord {
                    public_key: "pk-alice".into(),
                    signed_at: now,
                }],
                status: BlockStatus::Active,
                superseded_at: None,
                superseded_by: None,
            },
        }))
        .unwrap();
}

fn append_truth_by(chain: &mut Chain, statement: &str, by: &str) {
    let now = Utc::now();
    chain
        .append_block(Block::Truth(TruthBlock {
            base: BaseBlock {
                block_id: chain.next_block_id(),
                axiom_id: chain.next_axiom_id(),
                project_id: "test".into(),
                chain_id: "0xTEST".into(),
                statement: statement.into(),
                declared_at: now,
                declared_by: by.into(),
                signature: "sig".into(),
                required_signatures: 1,
                signatures: vec![SignatureRecord {
                    public_key: by.into(),
                    signed_at: now,
                }],
                status: BlockStatus::Active,
                superseded_at: None,
                superseded_by: None,
            },
        }))
        .unwrap();
}

fn append_unknown(chain: &mut Chain, statement: &str) {
    let now = Utc::now();
    chain
        .append_block(Block::Unknown(UnknownBlock {
            base: BaseBlock {
                block_id: chain.next_block_id(),
                axiom_id: chain.next_axiom_id(),
                project_id: "test".into(),
                chain_id: "0xTEST".into(),
                statement: statement.into(),
                declared_at: now,
                declared_by: "pk-alice".into(),
                signature: "sig".into(),
                required_signatures: 1,
                signatures: vec![SignatureRecord {
                    public_key: "pk-alice".into(),
                    signed_at: now,
                }],
                status: BlockStatus::Active,
                superseded_at: None,
                superseded_by: None,
            },
            discovered_via: DiscoveryMethod::Review,
            resolved_by: None,
            resolved_at: None,
        }))
        .unwrap();
}

fn append_supersession(chain: &mut Chain, target: &str, statement: &str) {
    let now = Utc::now();
    chain
        .append_block(Block::Supersession(SupersessionBlock {
            base: BaseBlock {
                block_id: chain.next_block_id(),
                axiom_id: chain.next_axiom_id(),
                project_id: "test".into(),
                chain_id: "0xTEST".into(),
                statement: statement.into(),
                declared_at: now,
                declared_by: "pk-alice".into(),
                signature: "sig".into(),
                required_signatures: 1,
                signatures: vec![SignatureRecord {
                    public_key: "pk-alice".into(),
                    signed_at: now,
                }],
                status: BlockStatus::Active,
                superseded_at: None,
                superseded_by: None,
            },
            supersedes: target.into(),
            supersession_reason: "updated".into(),
            context_shift: vec![],
            options_closed: vec![],
        }))
        .unwrap();
}

#[test]
fn test_query_all_blocks() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "truth 1");
    append_truth(&mut chain, "truth 2");

    let q = QueryEngine::new(&chain);
    assert_eq!(q.all_blocks().len(), 3); // genesis + 2 truths
}

#[test]
fn test_query_blocks_by_type() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "truth 1");
    append_truth(&mut chain, "truth 2");
    append_unknown(&mut chain, "unknown 1");

    let q = QueryEngine::new(&chain);
    assert_eq!(q.blocks_by_type("truth").len(), 2);
    assert_eq!(q.blocks_by_type("unknown").len(), 1);
    assert_eq!(q.blocks_by_type("genesis").len(), 1);
    assert_eq!(q.blocks_by_type("decision").len(), 0);
}

#[test]
fn test_query_active_vs_superseded() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "original");
    let target = chain.get_block(1).unwrap().axiom_id().to_string();
    append_supersession(&mut chain, &target, "replacement");

    let q = QueryEngine::new(&chain);
    let active = q.active_blocks();
    let superseded = q.superseded_blocks();

    // Genesis + supersession block are active, original truth is superseded
    assert_eq!(active.len(), 2);
    assert_eq!(superseded.len(), 1);
    assert_eq!(superseded[0].base().statement, "original");
}

#[test]
fn test_query_open_unknowns() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "a truth");
    append_unknown(&mut chain, "what is X?");
    append_unknown(&mut chain, "what is Y?");

    let q = QueryEngine::new(&chain);
    let unknowns = q.open_unknowns();
    assert_eq!(unknowns.len(), 2);
}

#[test]
fn test_query_by_declarer() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth_by(&mut chain, "alice truth", "pk-alice");
    append_truth_by(&mut chain, "bob truth", "pk-bob");
    append_truth_by(&mut chain, "alice truth 2", "pk-alice");

    let q = QueryEngine::new(&chain);
    // genesis is also by pk-alice
    assert_eq!(q.blocks_by_declarer("pk-alice").len(), 3);
    assert_eq!(q.blocks_by_declarer("pk-bob").len(), 1);
    assert_eq!(q.blocks_by_declarer("pk-nobody").len(), 0);
}

#[test]
fn test_query_supersession_chain() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());

    // truth → supersession → supersession (chain of 3)
    append_truth(&mut chain, "v1");
    let id1 = chain.get_block(1).unwrap().axiom_id().to_string();

    append_supersession(&mut chain, &id1, "v2");
    let id2 = chain.get_block(2).unwrap().axiom_id().to_string();

    append_supersession(&mut chain, &id2, "v3");

    let q = QueryEngine::new(&chain);
    let trail = q.supersession_chain(&id1);
    assert_eq!(trail.len(), 3);
    assert_eq!(trail[0].base().statement, "v1");
    assert_eq!(trail[1].base().statement, "v2");
    assert_eq!(trail[2].base().statement, "v3");
}

#[test]
fn test_query_temporal() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());

    let before = Utc::now();
    std::thread::sleep(std::time::Duration::from_millis(10));

    append_truth(&mut chain, "after the snapshot");

    let q = QueryEngine::new(&chain);
    let at_before = q.blocks_at_moment(&before);
    // Only genesis should be visible
    assert_eq!(at_before.len(), 1);
    assert_eq!(at_before[0].type_name(), "genesis");

    let at_now = q.blocks_at_moment(&Utc::now());
    assert_eq!(at_now.len(), 2);
}

#[test]
fn test_query_rejection_log() {
    let dir = TempDir::new().unwrap();
    let chain = init_chain(dir.path());

    let now = Utc::now();
    chain
        .append_rejection(&RejectionRecord {
            rejection_id: "REJ-001".into(),
            project_id: "test".into(),
            proposed_statement: "rejected proposal".into(),
            proposed_type: "truth".into(),
            proposed_options_closed: None,
            proposed_by: "pk-bob".into(),
            proposed_at: now,
            required_signatures: 2,
            signatures_received: 0,
            signatures: vec![],
            explicit_rejections: vec![],
            timeout_at: now,
            outcome: "timeout".into(),
        })
        .unwrap();

    let q = QueryEngine::new(&chain);
    let rejections = q.rejection_log().unwrap();
    assert_eq!(rejections.len(), 1);
    assert_eq!(rejections[0].outcome, "timeout");
}
