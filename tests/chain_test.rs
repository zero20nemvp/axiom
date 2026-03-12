use axiom::block::*;
use axiom::chain::Chain;
use chrono::Utc;
use tempfile::TempDir;

fn init_chain(dir: &std::path::Path) -> Chain {
    let mut chain = Chain::open(dir).unwrap();
    chain
        .init("test", "0xTEST", "pk-alice", "Alice", "sig-genesis")
        .unwrap();
    chain
}

fn make_truth(chain: &Chain, statement: &str) -> Block {
    let now = Utc::now();
    Block::Truth(TruthBlock {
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
    })
}

fn make_decision(chain: &Chain, statement: &str, options_closed: Vec<&str>) -> Block {
    let now = Utc::now();
    Block::Decision(DecisionBlock {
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
        options_closed: options_closed.into_iter().map(String::from).collect(),
    })
}

fn make_behavior(
    chain: &Chain,
    statement: &str,
    pre: Vec<&str>,
    post: Vec<&str>,
    layer: Option<&str>,
) -> Block {
    let now = Utc::now();
    Block::Behavior(BehaviorBlock {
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
        story: String::new(),
        actor: "user".into(),
        preconditions: pre.into_iter().map(String::from).collect(),
        postconditions: post.into_iter().map(String::from).collect(),
        constraints: vec![],
        layer: layer.map(String::from),
    })
}

fn make_unknown(chain: &Chain, statement: &str) -> Block {
    let now = Utc::now();
    Block::Unknown(UnknownBlock {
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
    })
}

fn make_supersession(chain: &Chain, supersedes: &str, statement: &str) -> Block {
    let now = Utc::now();
    Block::Supersession(SupersessionBlock {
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
        supersedes: supersedes.into(),
        supersession_reason: "updated".into(),
        context_shift: vec![],
        options_closed: vec![],
    })
}

// ---------------------------------------------------------------------------
// Chain basics
// ---------------------------------------------------------------------------

#[test]
fn test_chain_init() {
    let dir = TempDir::new().unwrap();
    let chain = init_chain(dir.path());

    assert_eq!(chain.len(), 1);
    assert!(!chain.is_empty());

    let genesis = chain.genesis().unwrap();
    assert_eq!(genesis.type_name(), "genesis");
    assert_eq!(genesis.block_id(), 0);
    assert_eq!(genesis.project_id(), "test");
    assert!(genesis.is_active());
}

#[test]
fn test_chain_double_init_fails() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    let result = chain.init("test2", "0xTEST2", "pk-bob", "Bob", "sig2");
    assert!(result.is_err());
}

#[test]
fn test_chain_append_and_read() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());

    let truth = make_truth(&chain, "a policy must have a holder");
    chain.append_block(truth).unwrap();

    assert_eq!(chain.len(), 2);
    let block = chain.get_block(1).unwrap();
    assert_eq!(block.type_name(), "truth");
    assert_eq!(block.base().statement, "a policy must have a holder");
}

#[test]
fn test_chain_sequential_block_id_enforcement() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());

    let now = Utc::now();
    let bad_block = Block::Truth(TruthBlock {
        base: BaseBlock {
            block_id: 99, // wrong — should be 1
            axiom_id: "AX-TEST-00099".into(),
            project_id: "test".into(),
            chain_id: "0xTEST".into(),
            statement: "bad".into(),
            declared_at: now,
            declared_by: "pk-alice".into(),
            signature: "sig".into(),
            required_signatures: 1,
            signatures: vec![],
            status: BlockStatus::Active,
            superseded_at: None,
            superseded_by: None,
        },
    });

    let result = chain.append_block(bad_block);
    assert!(result.is_err());
}

#[test]
fn test_chain_head_and_next_ids() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());

    assert_eq!(chain.head_id(), Some(0));
    assert_eq!(chain.next_block_id(), 1);
    assert_eq!(chain.next_axiom_id(), "AX-TEST-00001");

    chain.append_block(make_truth(&chain, "truth 1")).unwrap();
    assert_eq!(chain.head_id(), Some(1));
    assert_eq!(chain.next_block_id(), 2);
}

#[test]
fn test_chain_verify_valid() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());

    chain.append_block(make_truth(&chain, "truth 1")).unwrap();
    chain.append_block(make_truth(&chain, "truth 2")).unwrap();
    chain
        .append_block(make_decision(&chain, "decision 1", vec!["option A"]))
        .unwrap();

    chain.verify().unwrap();
}

#[test]
fn test_chain_persistence() {
    let dir = TempDir::new().unwrap();

    // Create and populate chain
    {
        let mut chain = init_chain(dir.path());
        chain.append_block(make_truth(&chain, "persisted truth")).unwrap();
    }

    // Reopen and verify
    let chain = Chain::open(dir.path()).unwrap();
    assert_eq!(chain.len(), 2);
    let block = chain.get_block(1).unwrap();
    assert_eq!(block.base().statement, "persisted truth");
    chain.verify().unwrap();
}

#[test]
fn test_chain_all_block_types() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());

    chain.append_block(make_truth(&chain, "truth")).unwrap();
    chain
        .append_block(make_decision(&chain, "decision", vec!["no"]))
        .unwrap();
    chain
        .append_block(make_behavior(
            &chain,
            "behavior",
            vec!["pre"],
            vec!["post"],
            None,
        ))
        .unwrap();
    chain
        .append_block(make_unknown(&chain, "unknown"))
        .unwrap();

    assert_eq!(chain.len(), 5);
    assert_eq!(chain.get_block(1).unwrap().type_name(), "truth");
    assert_eq!(chain.get_block(2).unwrap().type_name(), "decision");
    assert_eq!(chain.get_block(3).unwrap().type_name(), "behavior");
    assert_eq!(chain.get_block(4).unwrap().type_name(), "unknown");
    chain.verify().unwrap();
}

#[test]
fn test_chain_supersession() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());

    chain.append_block(make_truth(&chain, "old truth")).unwrap();
    let target_id = chain.get_block(1).unwrap().axiom_id().to_string();

    chain
        .append_block(make_supersession(&chain, &target_id, "new truth"))
        .unwrap();

    // The original block should now be superseded
    let original = chain.get_block(1).unwrap();
    assert!(!original.is_active());
    assert_eq!(*original.status(), BlockStatus::Superseded);

    // The supersession block should be active
    let sup = chain.get_block(2).unwrap();
    assert!(sup.is_active());
    assert_eq!(sup.type_name(), "supersession");
}

#[test]
fn test_chain_supersession_persists() {
    let dir = TempDir::new().unwrap();

    {
        let mut chain = init_chain(dir.path());
        chain.append_block(make_truth(&chain, "old truth")).unwrap();
        let target = chain.get_block(1).unwrap().axiom_id().to_string();
        chain
            .append_block(make_supersession(&chain, &target, "new truth"))
            .unwrap();
    }

    // Reopen — supersession state should be resolved from the chain
    let chain = Chain::open(dir.path()).unwrap();
    let original = chain.get_block(1).unwrap();
    assert!(!original.is_active());
    chain.verify().unwrap();
}

#[test]
fn test_chain_iter() {
    let dir = TempDir::new().unwrap();
    let mut chain = init_chain(dir.path());
    chain.append_block(make_truth(&chain, "a")).unwrap();
    chain.append_block(make_truth(&chain, "b")).unwrap();

    let types: Vec<&str> = chain.iter().map(|b| b.type_name()).collect();
    assert_eq!(types, vec!["genesis", "truth", "truth"]);
}

#[test]
fn test_chain_rejection_log() {
    let dir = TempDir::new().unwrap();
    let chain = init_chain(dir.path());

    // No rejections yet
    let rejections = chain.load_rejections().unwrap();
    assert!(rejections.is_empty());

    // Append a rejection
    let now = Utc::now();
    let rejection = RejectionRecord {
        rejection_id: "REJ-001".into(),
        project_id: "test".into(),
        proposed_statement: "bad proposal".into(),
        proposed_type: "truth".into(),
        proposed_options_closed: None,
        proposed_by: "pk-bob".into(),
        proposed_at: now,
        required_signatures: 2,
        signatures_received: 1,
        signatures: vec![SignatureRecord {
            public_key: "pk-bob".into(),
            signed_at: now,
        }],
        explicit_rejections: vec![ExplicitRejection {
            rejected_by: "pk-alice".into(),
            rejected_at: now,
            reason: "not accurate".into(),
        }],
        timeout_at: now,
        outcome: "rejected".into(),
    };
    chain.append_rejection(&rejection).unwrap();

    let loaded = chain.load_rejections().unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].rejection_id, "REJ-001");
    assert_eq!(loaded[0].proposed_statement, "bad proposal");
    assert_eq!(loaded[0].explicit_rejections.len(), 1);
}

#[test]
fn test_chain_block_not_found() {
    let dir = TempDir::new().unwrap();
    let chain = init_chain(dir.path());
    assert!(chain.get_block(999).is_err());
}

#[test]
fn test_block_serde_roundtrip() {
    let now = Utc::now();
    let block = Block::Behavior(BehaviorBlock {
        base: BaseBlock {
            block_id: 5,
            axiom_id: "AX-TEST-00005".into(),
            project_id: "test".into(),
            chain_id: "0xTEST".into(),
            statement: "user can submit a claim".into(),
            declared_at: now,
            declared_by: "pk-alice".into(),
            signature: "sig".into(),
            required_signatures: 1,
            signatures: vec![],
            status: BlockStatus::Active,
            superseded_at: None,
            superseded_by: None,
        },
        story: "As a policyholder".into(),
        actor: "policyholder".into(),
        preconditions: vec!["policy is active".into()],
        postconditions: vec!["claim exists".into()],
        constraints: vec!["within coverage period".into()],
        layer: Some("claims".into()),
    });

    let json = serde_json::to_string(&block).unwrap();
    let deserialized: Block = serde_json::from_str(&json).unwrap();
    assert_eq!(deserialized.type_name(), "behavior");
    assert_eq!(deserialized.axiom_id(), "AX-TEST-00005");

    if let Block::Behavior(b) = deserialized {
        assert_eq!(b.preconditions, vec!["policy is active"]);
        assert_eq!(b.layer, Some("claims".into()));
    } else {
        panic!("wrong variant");
    }
}
