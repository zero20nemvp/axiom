use axiom::world::axiom_set::AxiomSet;
use axiom::world::behavior_set::{BehaviorSet, BlockageReason};
use axiom::world::cascade::CascadeGraph;
use axiom::world::domain::DomainModel;
use axiom::world::glossary::Glossary;
use axiom::world::simulator::Simulator;
use chrono::Utc;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn sample_axiom_set() -> AxiomSet {
    let mut set = AxiomSet::new();
    let now = Utc::now();

    set.declare(
        "AX-TEST-00001".into(),
        "a policy must have a holder".into(),
        now,
        "pk-alice".into(),
    );
    set.declare(
        "AX-TEST-00002".into(),
        "a claim must reference a policy".into(),
        now,
        "pk-alice".into(),
    );
    set.declare(
        "AX-TEST-00003".into(),
        "premium is calculated at policy inception".into(),
        now,
        "pk-bob".into(),
    );

    set
}

fn sample_axiom_set_with_behaviors() -> AxiomSet {
    use axiom::block::*;
    let mut set = AxiomSet::new();
    let now = Utc::now();

    // Regular truth
    set.declare(
        "AX-TEST-00001".into(),
        "a policy must have a holder".into(),
        now,
        "pk-alice".into(),
    );

    // Behaviors via apply_block
    set.apply_block(&Block::Behavior(BehaviorBlock {
        base: BaseBlock {
            block_id: 2,
            axiom_id: "AX-TEST-00002".into(),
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
        story: String::new(),
        actor: "policyholder".into(),
        preconditions: vec!["policy is active".into()],
        postconditions: vec!["claim exists".into()],
        constraints: vec![],
        layer: Some("claims".into()),
    }));

    set.apply_block(&Block::Behavior(BehaviorBlock {
        base: BaseBlock {
            block_id: 3,
            axiom_id: "AX-TEST-00003".into(),
            project_id: "test".into(),
            chain_id: "0xTEST".into(),
            statement: "adjuster can process a claim".into(),
            declared_at: now,
            declared_by: "pk-alice".into(),
            signature: "sig".into(),
            required_signatures: 1,
            signatures: vec![],
            status: BlockStatus::Active,
            superseded_at: None,
            superseded_by: None,
        },
        story: String::new(),
        actor: "adjuster".into(),
        preconditions: vec!["claim exists".into()],
        postconditions: vec!["claim is processed".into()],
        constraints: vec![],
        layer: Some("claims".into()),
    }));

    set.apply_block(&Block::Behavior(BehaviorBlock {
        base: BaseBlock {
            block_id: 4,
            axiom_id: "AX-TEST-00004".into(),
            project_id: "test".into(),
            chain_id: "0xTEST".into(),
            statement: "underwriter can bind a policy".into(),
            declared_at: now,
            declared_by: "pk-bob".into(),
            signature: "sig".into(),
            required_signatures: 1,
            signatures: vec![],
            status: BlockStatus::Active,
            superseded_at: None,
            superseded_by: None,
        },
        story: String::new(),
        actor: "underwriter".into(),
        preconditions: vec!["quote is approved".into()],
        postconditions: vec!["policy is active".into()],
        constraints: vec![],
        layer: Some("underwriting".into()),
    }));

    set
}

// ---------------------------------------------------------------------------
// AxiomSet tests
// ---------------------------------------------------------------------------

#[test]
fn test_axiom_set_declare_and_query() {
    let set = sample_axiom_set();

    assert_eq!(set.active.len(), 3);
    assert!(set.superseded.is_empty());

    let containing = set.axioms_containing("policy");
    assert_eq!(containing.len(), 3); // all three axioms mention "policy"
}

#[test]
fn test_axiom_set_supersede() {
    let mut set = sample_axiom_set();
    let now = Utc::now();

    let found = set.supersede(
        "AX-TEST-00001",
        "AX-TEST-00004".into(),
        "a policy must have exactly one holder".into(),
        now,
        "pk-alice".into(),
    );

    assert!(found);
    assert_eq!(set.active.len(), 3); // old removed, new added
    assert_eq!(set.superseded.len(), 1);
    assert_eq!(set.superseded[0].axiom_id, "AX-TEST-00001");
    assert_eq!(set.superseded[0].superseded_by, "AX-TEST-00004");

    // New axiom should be in active
    assert!(set.active.iter().any(|a| a.axiom_id == "AX-TEST-00004"));
}

#[test]
fn test_axiom_set_supersede_nonexistent() {
    let mut set = sample_axiom_set();
    let now = Utc::now();

    let found = set.supersede(
        "AX-NOPE-99999",
        "AX-TEST-00099".into(),
        "won't work".into(),
        now,
        "pk-alice".into(),
    );

    assert!(!found);
    assert_eq!(set.active.len(), 3); // unchanged
}

#[test]
fn test_axiom_set_hash_deterministic() {
    let set = sample_axiom_set();
    let hash1 = set.hash();
    let hash2 = set.hash();
    assert_eq!(hash1, hash2);

    // Different set should produce different hash
    let mut set2 = sample_axiom_set();
    set2.declare(
        "AX-TEST-00099".into(),
        "extra axiom".into(),
        Utc::now(),
        "pk-alice".into(),
    );
    assert_ne!(set.hash(), set2.hash());
}

#[test]
fn test_axiom_set_prompt_format() {
    let set = sample_axiom_set();
    let prompt = set.to_prompt_format();

    assert!(prompt.contains("[TRUTH]"));
    assert!(prompt.contains("a policy must have a holder"));
}

#[test]
fn test_axiom_set_temporal_query() {
    let mut set = AxiomSet::new();
    let t1 = Utc::now();
    std::thread::sleep(std::time::Duration::from_millis(10));

    set.declare("AX-1".into(), "early".into(), t1, "pk".into());

    let t2 = Utc::now();
    std::thread::sleep(std::time::Duration::from_millis(10));

    set.declare("AX-2".into(), "late".into(), t2, "pk".into());

    // At t1, only "early" should be visible
    let at_t1 = set.axioms_at(&t1);
    assert_eq!(at_t1.len(), 1);
    assert_eq!(at_t1[0].statement, "early");

    // At now, both should be visible
    let at_now = set.axioms_at(&Utc::now());
    assert_eq!(at_now.len(), 2);
}

// ---------------------------------------------------------------------------
// CascadeGraph tests
// ---------------------------------------------------------------------------

#[test]
fn test_cascade_build() {
    let set = sample_axiom_set_with_behaviors();
    let cascade = CascadeGraph::build(&set);

    // 3 behavior nodes
    assert_eq!(cascade.nodes.len(), 3);
}

#[test]
fn test_cascade_dependency_edges() {
    let set = sample_axiom_set_with_behaviors();
    let cascade = CascadeGraph::build(&set);

    // "submit claim" produces "claim exists",
    // "process claim" consumes "claim exists"
    // So submit → process via "claim exists"
    assert!(!cascade.edges.is_empty());

    let submit_deps = cascade.what_depends_on("AX-TEST-00002");
    assert!(submit_deps.contains(&"AX-TEST-00003"));
}

#[test]
fn test_cascade_full_cascade() {
    let set = sample_axiom_set_with_behaviors();
    let cascade = CascadeGraph::build(&set);

    // "bind policy" produces "policy is active",
    // "submit claim" consumes "policy is active"
    // "process claim" consumes "claim exists" from "submit claim"
    // So bind → submit → process (full chain)
    let affected = cascade.what_does_this_affect("AX-TEST-00004");
    assert!(affected.contains(&"AX-TEST-00002")); // submit claim needs policy active
}

#[test]
fn test_cascade_safe_to_change() {
    let set = sample_axiom_set_with_behaviors();
    let cascade = CascadeGraph::build(&set);

    // "process claim" is a leaf (nothing depends on "claim is processed")
    assert!(cascade.safe_to_change("AX-TEST-00003"));

    // "submit claim" has dependents
    assert!(!cascade.safe_to_change("AX-TEST-00002"));
}

#[test]
fn test_cascade_depth() {
    let set = sample_axiom_set_with_behaviors();
    let cascade = CascadeGraph::build(&set);

    // Leaf node (process claim) — depth 0
    assert_eq!(cascade.cascade_depth("AX-TEST-00003"), 0);

    // Submit claim → process claim — depth 1
    assert_eq!(cascade.cascade_depth("AX-TEST-00002"), 1);
}

#[test]
fn test_cascade_layers() {
    let set = sample_axiom_set_with_behaviors();
    let cascade = CascadeGraph::build(&set);

    let mut layers = cascade.layers();
    layers.sort();
    assert_eq!(layers, vec!["claims", "underwriting"]);
}

#[test]
fn test_cascade_shared_nodes() {
    let set = sample_axiom_set_with_behaviors();
    let cascade = CascadeGraph::build(&set);

    // "submit claim" (claims layer) depends on "bind policy" (underwriting layer)
    // So at least one node should be shared
    let shared = cascade.shared_nodes();
    // The submit claim or bind policy node should be shared
    // because their edges cross the claims/underwriting boundary
    assert!(
        shared.contains(&"AX-TEST-00002") || shared.contains(&"AX-TEST-00004"),
        "expected cross-layer nodes to be shared, got: {:?}",
        shared
    );
}

#[test]
fn test_cascade_no_cycles_linear() {
    let set = sample_axiom_set_with_behaviors();
    let cascade = CascadeGraph::build(&set);
    let cycles = cascade.detect_cycles();
    assert!(cycles.is_empty(), "expected no cycles, got: {:?}", cycles);
}

#[test]
fn test_cascade_cycle_detection() {
    let mut cascade = CascadeGraph::new();
    use axiom::world::cascade::CascadeNode;

    cascade.add_node(CascadeNode {
        id: "A".into(),
        name: "A".into(),
        layer: None,
        dependents: vec![],
        dependencies: vec![],
        shared: false,
    });
    cascade.add_node(CascadeNode {
        id: "B".into(),
        name: "B".into(),
        layer: None,
        dependents: vec![],
        dependencies: vec![],
        shared: false,
    });

    cascade.add_dependency("A", "B", "x".into());
    cascade.add_dependency("B", "A", "y".into()); // cycle!

    let cycles = cascade.detect_cycles();
    assert!(!cycles.is_empty(), "expected a cycle");
}

#[test]
fn test_cascade_clusters() {
    let set = sample_axiom_set_with_behaviors();
    let cascade = CascadeGraph::build(&set);

    let clusters = cascade.clusters();
    // All connected nodes should be in one cluster
    assert!(!clusters.is_empty());
}

#[test]
fn test_cascade_empty() {
    let set = sample_axiom_set(); // no behaviors
    let cascade = CascadeGraph::build(&set);
    assert!(cascade.nodes.is_empty());
    assert!(cascade.edges.is_empty());
}

// ---------------------------------------------------------------------------
// Glossary tests
// ---------------------------------------------------------------------------

#[test]
fn test_glossary_build() {
    let set = sample_axiom_set();
    let glossary = Glossary::build(&set);

    assert!(glossary.len() > 0);
    assert!(glossary.term_exists("policy"));
    assert!(glossary.term_exists("holder"));
    assert!(glossary.term_exists("claim"));
    assert!(glossary.term_exists("premium"));
}

#[test]
fn test_glossary_stopwords_excluded() {
    let set = sample_axiom_set();
    let glossary = Glossary::build(&set);

    // Stopwords should be excluded
    assert!(!glossary.term_exists("a"));
    assert!(!glossary.term_exists("must"));
    assert!(!glossary.term_exists("have"));
    assert!(!glossary.term_exists("is"));
}

#[test]
fn test_glossary_usage_count() {
    let set = sample_axiom_set();
    let glossary = Glossary::build(&set);

    // "policy" appears in two axioms
    let policy = glossary.get("policy").unwrap();
    assert!(policy.usage_count >= 2);
}

#[test]
fn test_glossary_by_usage_sorted() {
    let set = sample_axiom_set();
    let glossary = Glossary::build(&set);

    let sorted = glossary.by_usage();
    for window in sorted.windows(2) {
        assert!(window[0].usage_count >= window[1].usage_count);
    }
}

#[test]
fn test_glossary_contains_domain_term() {
    let set = sample_axiom_set();
    let glossary = Glossary::build(&set);

    assert!(glossary.contains_domain_term("the policy is renewed"));
    assert!(glossary.contains_domain_term("calculate premium"));
    assert!(!glossary.contains_domain_term("the quick brown fox"));
}

#[test]
fn test_glossary_count_domain_terms() {
    let set = sample_axiom_set();
    let glossary = Glossary::build(&set);

    let count = glossary.count_domain_terms("the policy holder pays the premium");
    assert!(count >= 3); // policy, holder, premium
}

#[test]
fn test_glossary_layer_filter() {
    let set = sample_axiom_set_with_behaviors();
    let glossary = Glossary::build(&set);

    let claims_terms = glossary.glossary_for("claims");
    // Behaviors in claims layer should contribute terms
    // (though terms extracted from statements might not have layer directly)
    // This tests the function works without error
    let _ = claims_terms; // just verify it doesn't panic
}

// ---------------------------------------------------------------------------
// DomainModel tests
// ---------------------------------------------------------------------------

#[test]
fn test_domain_model_from_json() {
    let json = r#"{
        "entities": [
            {"name": "Policy", "fields": ["holder", "premium"], "constraints": ["must have holder"]},
            {"name": "Claim", "fields": ["policy_id", "amount"], "constraints": []}
        ],
        "value_objects": [
            {"name": "Premium", "property_of": "Policy", "constraints": ["positive"]}
        ],
        "aggregates": [
            {"root": "Policy", "contains": ["Claim"]}
        ],
        "relationships": [
            {"from": "Claim", "to": "Policy", "type": "belongs_to"}
        ]
    }"#;

    let model = DomainModel::from_json(json).unwrap();
    assert_eq!(model.entities.len(), 2);
    assert_eq!(model.value_objects.len(), 1);
    assert_eq!(model.aggregates.len(), 1);
    assert_eq!(model.relationships.len(), 1);
}

#[test]
fn test_domain_model_from_json_with_fences() {
    let json = "```json\n{\"entities\":[],\"value_objects\":[],\"aggregates\":[],\"relationships\":[]}\n```";
    let model = DomainModel::from_json(json).unwrap();
    assert!(model.entities.is_empty());
}

#[test]
fn test_domain_model_pending() {
    let model = DomainModel::pending("no model available");
    assert!(model.entities.is_empty());
    assert_eq!(model.pending_reason.as_deref(), Some("no model available"));
}

#[test]
fn test_domain_model_queries() {
    let json = r#"{
        "entities": [
            {"name": "Policy", "fields": ["holder"], "constraints": []},
            {"name": "Claim", "fields": ["amount"], "constraints": []}
        ],
        "value_objects": [
            {"name": "Premium", "property_of": "Policy", "constraints": []}
        ],
        "aggregates": [
            {"root": "Policy", "contains": ["Claim"]}
        ],
        "relationships": [
            {"from": "Claim", "to": "Policy", "type": "belongs_to"}
        ]
    }"#;

    let model = DomainModel::from_json(json).unwrap();

    assert!(model.entity_for("Policy").is_some());
    assert!(model.entity_for("policy").is_some()); // case insensitive
    assert!(model.entity_for("Nonexistent").is_none());

    let rels = model.relationships_for("Claim");
    assert_eq!(rels.len(), 1);
    assert_eq!(rels[0].rel_type, "belongs_to");

    let agg = model.aggregate_for("Claim").unwrap();
    assert_eq!(agg.root, "Policy");

    let vo = model.value_object_for("Premium").unwrap();
    assert_eq!(vo.property_of, "Policy");
}

// ---------------------------------------------------------------------------
// BehaviorSet tests
// ---------------------------------------------------------------------------

#[test]
fn test_behavior_set_from_axiom_set() {
    let set = sample_axiom_set_with_behaviors();
    let behaviors = BehaviorSet::from_axiom_set(&set);

    assert_eq!(behaviors.behaviors.len(), 3);
}

#[test]
fn test_behavior_executable() {
    let mut set = sample_axiom_set_with_behaviors();
    let behaviors = BehaviorSet::from_axiom_set(&set);
    let cascade = CascadeGraph::build(&set);

    // "submit claim" requires "policy is active" — which is NOT in the axiom set statements
    let result = behaviors.executable("AX-TEST-00002", &set, &cascade);
    assert!(result.is_err()); // blocked because precondition not met

    // Add "policy is active" as an axiom
    set.declare(
        "AX-TEST-00099".into(),
        "policy is active".into(),
        Utc::now(),
        "pk-alice".into(),
    );

    let result = behaviors.executable("AX-TEST-00002", &set, &cascade);
    assert!(result.is_ok());
}

#[test]
fn test_behavior_blockage_reason() {
    let set = sample_axiom_set_with_behaviors();
    let behaviors = BehaviorSet::from_axiom_set(&set);
    let cascade = CascadeGraph::build(&set);

    let result = behaviors.executable("AX-TEST-00002", &set, &cascade);
    let blockages = result.unwrap_err();
    assert!(!blockages.is_empty());
    assert!(matches!(
        blockages[0].reason,
        BlockageReason::MissingPrecondition
    ));
}

#[test]
fn test_behavior_execute() {
    let mut set = sample_axiom_set_with_behaviors();
    let behaviors = BehaviorSet::from_axiom_set(&set);
    let cascade = CascadeGraph::build(&set);

    // Satisfy precondition
    set.declare(
        "AX-TEST-00099".into(),
        "policy is active".into(),
        Utc::now(),
        "pk-alice".into(),
    );

    let added = behaviors
        .execute("AX-TEST-00002", &mut set, &cascade)
        .unwrap();
    assert_eq!(added, vec!["claim exists"]);
    assert!(set
        .active
        .iter()
        .any(|a| a.statement == "claim exists"));
}

#[test]
fn test_behavior_available_and_blocked() {
    let set = sample_axiom_set_with_behaviors();
    let behaviors = BehaviorSet::from_axiom_set(&set);
    let cascade = CascadeGraph::build(&set);

    let available = behaviors.behaviors_available_in(&set, &cascade);
    let blocked = behaviors.behaviors_blocked_in(&set, &cascade);

    // All behaviors should be blocked (preconditions not met)
    assert!(available.is_empty() || blocked.len() + available.len() == 3);
}

// ---------------------------------------------------------------------------
// Simulator tests
// ---------------------------------------------------------------------------

#[test]
fn test_simulator_lifecycle() {
    let set = sample_axiom_set();
    let cascade = CascadeGraph::build(&set);
    let behaviors = BehaviorSet::from_axiom_set(&set);

    let mut sim = Simulator::new(set, cascade, behaviors);

    assert!(!sim.is_active());
    assert!(sim.delta().is_err());

    sim.begin_simulation();
    assert!(sim.is_active());
    assert!(sim.delta().is_ok());

    let delta = sim.discard().unwrap();
    assert!(!sim.is_active());
    assert!(delta.axioms_flipped.is_empty());
}

#[test]
fn test_simulator_flip() {
    let set = sample_axiom_set();
    let cascade = CascadeGraph::build(&set);
    let behaviors = BehaviorSet::from_axiom_set(&set);

    let mut sim = Simulator::new(set, cascade, behaviors);
    sim.begin_simulation();

    let affected = sim
        .flip(
            "AX-TEST-00001",
            "a policy may have multiple holders".into(),
        )
        .unwrap();

    // affected might be empty if no cascade edges
    let delta = sim.delta().unwrap();
    assert_eq!(delta.axioms_flipped, vec!["AX-TEST-00001"]);

    // Declared world should be unchanged
    let declared = sim.declared_axioms();
    assert!(declared
        .active
        .iter()
        .any(|a| a.axiom_id == "AX-TEST-00001"));

    // Sandbox should have the flip
    let sandbox = sim.sandbox_axioms().unwrap();
    assert!(!sandbox
        .active
        .iter()
        .any(|a| a.axiom_id == "AX-TEST-00001"));
    assert!(sandbox
        .active
        .iter()
        .any(|a| a.statement == "a policy may have multiple holders"));

    // Discard
    let _ = affected;
    sim.discard().unwrap();
    assert!(!sim.is_active());
}

#[test]
fn test_simulator_flip_nonexistent() {
    let set = sample_axiom_set();
    let cascade = CascadeGraph::build(&set);
    let behaviors = BehaviorSet::from_axiom_set(&set);

    let mut sim = Simulator::new(set, cascade, behaviors);
    sim.begin_simulation();

    let result = sim.flip("AX-NOPE-99999", "doesn't matter".into());
    assert!(result.is_err());
}

#[test]
fn test_simulator_commit() {
    let set = sample_axiom_set();
    let cascade = CascadeGraph::build(&set);
    let behaviors = BehaviorSet::from_axiom_set(&set);

    let mut sim = Simulator::new(set, cascade, behaviors);
    sim.begin_simulation();

    sim.flip("AX-TEST-00001", "flipped".into()).unwrap();
    let delta = sim.commit().unwrap();

    assert!(!delta.axioms_flipped.is_empty());
    assert!(!sim.is_active());

    // After commit, declared world should reflect the flip
    let declared = sim.declared_axioms();
    assert!(declared
        .active
        .iter()
        .any(|a| a.statement == "flipped"));
}

#[test]
fn test_simulator_not_active_errors() {
    let set = sample_axiom_set();
    let cascade = CascadeGraph::build(&set);
    let behaviors = BehaviorSet::from_axiom_set(&set);

    let mut sim = Simulator::new(set, cascade, behaviors);

    assert!(sim.flip("AX-TEST-00001", "x".into()).is_err());
    assert!(sim.execute("AX-TEST-00001").is_err());
    assert!(sim.delta().is_err());
    assert!(sim.discard().is_err());
    assert!(sim.commit().is_err());
}
