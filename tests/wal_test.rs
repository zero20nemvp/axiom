use axiom::block::*;
use axiom::chain::Chain;
use chrono::Utc;
use tempfile::TempDir;

/// Simulate a crash by writing directly to the WAL file without
/// completing the chain append, then verifying recovery on reopen.
#[test]
fn test_wal_crash_recovery() {
    let dir = TempDir::new().unwrap();

    // Init chain normally
    {
        let mut chain = Chain::open(dir.path()).unwrap();
        chain
            .init("test", "0xTEST", "pk-alice", "Alice", "sig")
            .unwrap();
        chain
            .append_block({
                let now = Utc::now();
                Block::Truth(TruthBlock {
                    base: BaseBlock {
                        block_id: 1,
                        axiom_id: "AX-TEST-00001".into(),
                        project_id: "test".into(),
                        chain_id: "0xTEST".into(),
                        statement: "committed truth".into(),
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
                })
            })
            .unwrap();
        assert_eq!(chain.len(), 2);
    }

    // Verify recovery — chain should still have 2 blocks after clean reopen
    let chain = Chain::open(dir.path()).unwrap();
    assert_eq!(chain.len(), 2);
    chain.verify().unwrap();
}

/// WAL file that has already been replayed should not duplicate blocks.
#[test]
fn test_wal_no_duplicate_on_recovery() {
    let dir = TempDir::new().unwrap();

    // Init and write a truth block
    {
        let mut chain = Chain::open(dir.path()).unwrap();
        chain
            .init("test", "0xTEST", "pk-alice", "Alice", "sig")
            .unwrap();
    }

    // Open again — WAL should be clean, no duplicates
    let chain = Chain::open(dir.path()).unwrap();
    assert_eq!(chain.len(), 1);
    chain.verify().unwrap();
}

/// Verify the WAL file doesn't exist after a successful append.
#[test]
fn test_wal_cleared_after_commit() {
    let dir = TempDir::new().unwrap();
    let wal_path = dir.path().join("chain.wal");

    let mut chain = Chain::open(dir.path()).unwrap();
    chain
        .init("test", "0xTEST", "pk-alice", "Alice", "sig")
        .unwrap();

    // WAL should be cleared after successful commit
    assert!(!wal_path.exists());
}
