use axiom::block::*;
use axiom::chain::Chain;
use axiom::CursorSet;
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

#[test]
fn test_cursor_create_at_head() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "a");
    append_truth(&mut chain, "b");

    let mut cursors = CursorSet::new();
    cursors.create("reader", &chain).unwrap();

    assert_eq!(cursors.position("reader").unwrap(), 2);
    assert!(cursors.is_at_head("reader", &chain).unwrap());
}

#[test]
fn test_cursor_create_at_genesis() {
    let dir = TempDir::new().unwrap();
    let chain = init_chain(dir.path());

    let mut cursors = CursorSet::new();
    cursors.create_at_genesis("walker", &chain).unwrap();

    assert_eq!(cursors.position("walker").unwrap(), 0);
    assert!(cursors.is_at_genesis("walker").unwrap());
}

#[test]
fn test_cursor_create_at_block() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "a");
    append_truth(&mut chain, "b");
    append_truth(&mut chain, "c");

    let mut cursors = CursorSet::new();
    cursors.create_at("mid", 2, &chain).unwrap();

    assert_eq!(cursors.position("mid").unwrap(), 2);
}

#[test]
fn test_cursor_duplicate_name_fails() {
    let dir = TempDir::new().unwrap();
    let chain = init_chain(dir.path());

    let mut cursors = CursorSet::new();
    cursors.create("x", &chain).unwrap();
    assert!(cursors.create("x", &chain).is_err());
}

#[test]
fn test_cursor_destroy() {
    let dir = TempDir::new().unwrap();
    let chain = init_chain(dir.path());

    let mut cursors = CursorSet::new();
    cursors.create("temp", &chain).unwrap();
    assert_eq!(cursors.count(), 1);

    cursors.destroy("temp").unwrap();
    assert_eq!(cursors.count(), 0);
    assert!(cursors.destroy("temp").is_err());
}

#[test]
fn test_cursor_navigation() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "a");
    append_truth(&mut chain, "b");
    append_truth(&mut chain, "c");
    // blocks: 0=genesis, 1=a, 2=b, 3=c

    let mut cursors = CursorSet::new();
    cursors.create_at_genesis("nav", &chain).unwrap();

    // Move forward
    let block = cursors.move_forward("nav", &chain).unwrap();
    assert_eq!(block.base().statement, "a");
    assert_eq!(cursors.position("nav").unwrap(), 1);

    let block = cursors.move_forward("nav", &chain).unwrap();
    assert_eq!(block.base().statement, "b");

    let block = cursors.move_forward("nav", &chain).unwrap();
    assert_eq!(block.base().statement, "c");

    // At head — can't move forward
    assert!(cursors.is_at_head("nav", &chain).unwrap());
    assert!(cursors.move_forward("nav", &chain).is_err());

    // Move backward
    let block = cursors.move_backward("nav", &chain).unwrap();
    assert_eq!(block.base().statement, "b");

    // Back to genesis
    cursors.reset_to_genesis("nav").unwrap();
    assert!(cursors.is_at_genesis("nav").unwrap());
    assert!(cursors.move_backward("nav", &chain).is_err());
}

#[test]
fn test_cursor_peek() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "a");
    append_truth(&mut chain, "b");

    let mut cursors = CursorSet::new();
    cursors.create_at("peek", 1, &chain).unwrap();

    // Peek doesn't move
    let next = cursors.next("peek", &chain).unwrap();
    assert_eq!(next.base().statement, "b");
    assert_eq!(cursors.position("peek").unwrap(), 1); // unchanged

    let prev = cursors.previous("peek", &chain).unwrap();
    assert_eq!(prev.type_name(), "genesis");
    assert_eq!(cursors.position("peek").unwrap(), 1); // unchanged
}

#[test]
fn test_cursor_boundary_awareness() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "a");

    let mut cursors = CursorSet::new();
    cursors.create_at_genesis("c", &chain).unwrap();

    assert!(cursors.is_at_genesis("c").unwrap());
    assert!(!cursors.is_at_head("c", &chain).unwrap());
    assert!(cursors.can_move_forward("c", &chain).unwrap());
    assert!(!cursors.can_move_backward("c").unwrap());

    cursors.move_forward("c", &chain).unwrap();

    assert!(!cursors.is_at_genesis("c").unwrap());
    assert!(cursors.is_at_head("c", &chain).unwrap());
    assert!(!cursors.can_move_forward("c", &chain).unwrap());
    assert!(cursors.can_move_backward("c").unwrap());
}

#[test]
fn test_cursor_persistence() {
    let dir = TempDir::new().unwrap();
    let chain = init_chain(dir.path());
    let cursor_path = dir.path().join("cursors.json");

    let mut cursors = CursorSet::new();
    cursors.create("saved", &chain).unwrap();
    cursors.save_to(&cursor_path).unwrap();

    let loaded = CursorSet::load_from(&cursor_path).unwrap();
    assert_eq!(loaded.position("saved").unwrap(), 0);
    assert_eq!(loaded.count(), 1);
}

#[test]
fn test_cursor_load_missing_file() {
    let dir = TempDir::new().unwrap();
    let cursor_path = dir.path().join("nonexistent.json");
    let cursors = CursorSet::load_from(&cursor_path).unwrap();
    assert_eq!(cursors.count(), 0);
}

#[test]
fn test_cursor_multiple_independent() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "a");
    append_truth(&mut chain, "b");

    let mut cursors = CursorSet::new();
    cursors.create_at_genesis("alpha", &chain).unwrap();
    cursors.create("beta", &chain).unwrap();

    // Move alpha forward, beta stays at head
    cursors.move_forward("alpha", &chain).unwrap();

    assert_eq!(cursors.position("alpha").unwrap(), 1);
    assert_eq!(cursors.position("beta").unwrap(), 2);
}

#[test]
fn test_cursor_reset_all() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    append_truth(&mut chain, "a");

    let mut cursors = CursorSet::new();
    cursors.create("x", &chain).unwrap(); // at head (1)
    cursors.create_at_genesis("y", &chain).unwrap(); // at genesis (0)

    cursors.reset_all_to_genesis();
    assert_eq!(cursors.position("x").unwrap(), 0);
    assert_eq!(cursors.position("y").unwrap(), 0);

    cursors.reset_all_to_head(&chain).unwrap();
    assert_eq!(cursors.position("x").unwrap(), 1);
    assert_eq!(cursors.position("y").unwrap(), 1);
}

#[test]
fn test_cursor_names() {
    let dir = TempDir::new().unwrap();
    let chain = init_chain(dir.path());

    let mut cursors = CursorSet::new();
    cursors.create("alpha", &chain).unwrap();
    cursors.create_at_genesis("beta", &chain).unwrap();

    let mut names: Vec<&str> = cursors.names();
    names.sort();
    assert_eq!(names, vec!["alpha", "beta"]);
}
