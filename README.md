# axiom

Immutable blockchain for human-declared ground truth.

Axiom captures the things humans know about their system — facts, decisions, behaviors, and acknowledged unknowns — as an append-only, hash-linked chain. Every declaration requires a human signature. Nothing is ever deleted; only superseded.

The chain is the single source of truth. The world model is derived from it. Agents read the world; humans write the chain.

## Install

```
cargo install --path .
```

Requires Rust 2024 edition. The embedded SLM (used for `world build` and `derive`) needs `llama-cpp-2` and a GGUF model — the build script handles model download.

## Core concepts

**Block types** — every block on the chain is one of:

| Type | What it captures |
|------|-----------------|
| `truth` | A fact about the domain that must be true |
| `decision` | A commitment, with alternatives explicitly foreclosed |
| `behavior` | A state transition: actor + preconditions + postconditions |
| `unknown` | An acknowledged gap — the system knows it doesn't know |
| `supersession` | Replaces an existing axiom with a new statement and reason |

**Axiom IDs** — every block gets a sequential ID like `AX-PANDA-00043`. These are permanent references.

**Chain integrity** — SHA-256 hash linkage from genesis to head. WAL (write-ahead log) ensures no block is lost on crash.

**World model** — computed from the chain, never stored as source of truth:
- **AxiomSet** — active, superseded, and unknown axioms
- **CascadeGraph** — dependency graph from behavior pre/postconditions
- **DomainModel** — entities, value objects, aggregates, relationships (SLM-derived)
- **BehaviorSet** — which transitions are available, which are blocked and why
- **Glossary** — domain vocabulary extracted from axiom statements
- **Simulator** — sandboxed what-if exploration without touching the declared world

---

## For humans: CLI usage

Every command works in two modes:
- **Interactive** — omit arguments and axiom prompts for each field
- **Scripted** — pass all arguments as flags for CI/automation

### Initialize a chain

```bash
axiom init panda --by pk-alice --name "Alice" --sig 0xabc
```

### Declare axioms

```bash
# Truth
axiom declare truth --statement "a policy must have a holder" --by pk-alice

# Decision
axiom declare decision \
  --statement "we use event sourcing for claims" \
  --options-closed "CRUD,active record" \
  --by pk-alice

# Behavior
axiom declare behavior \
  --statement "policyholder can submit a claim" \
  --actor policyholder \
  --preconditions "policy is active" \
  --postconditions "claim exists" \
  --layer claims \
  --by pk-alice

# Unknown
axiom declare unknown \
  --statement "we don't know how reinsurance affects premium calculation" \
  --discovered-via meeting \
  --by pk-alice
```

### Supersede an axiom

```bash
axiom supersede AX-PANDA-00003 \
  --statement "a policy must have exactly one holder" \
  --reason "legal review required singular ownership" \
  --context-shift "legal compliance review" \
  --by pk-alice
```

### Read the chain

```bash
axiom status              # block count, active/superseded/unknown counts
axiom log                 # all blocks, genesis to head
axiom show AX-PANDA-00003 # specific block by axiom ID or block number
axiom verify              # full chain integrity check
axiom walk                # interactive REPL — forward, back, genesis, head
```

### Query

```bash
axiom query active        # non-superseded blocks
axiom query truths        # all truths
axiom query decisions     # all decisions
axiom query behaviors     # all behaviors
axiom query unknowns      # open unknowns
axiom query superseded    # superseded blocks
axiom query rejections    # proposals that failed to reach consensus
axiom query by-declarer pk-alice
axiom query trail AX-PANDA-00003  # follow supersession chain
```

All query commands accept `--json` for machine-readable output.

### World model

```bash
axiom world build                    # build world.json from chain
axiom world glossary                 # domain vocabulary
axiom world glossary --term policy   # lookup a specific term
axiom world glossary --layer claims  # terms in a layer
axiom world behaviors                # available and blocked behaviors
axiom world cascade AX-PANDA-00005   # dependency graph for a node
axiom world simulate flip AX-PANDA-00003 --statement "new statement"
axiom world simulate execute AX-PANDA-00005
```

### Derive (brown field recovery)

Extract axioms from an existing codebase where they were never formally declared:

```bash
# Phase 1: bootstrap domain vocabulary from source code
axiom derive --from ./src --phase vocabulary --by pk-alice

# Phase 2: SLM-assisted axiom extraction
axiom derive --from ./src --phase axioms --by pk-alice

# Auto-declare high-confidence candidates without review
axiom derive --from ./src --phase axioms --auto-high --by pk-alice
```

Phase 1 scans source files for domain terms, uses the SLM to pre-classify them into domain/noise/review buckets, and presents only borderline cases for human review.

Phase 2 chunks the codebase, extracts structural anchors via pattern matching, then sends chunks to the embedded SLM for semantic interpretation. Each candidate shows type, confidence, statement, reasoning, and source — the human declares, edits, rejects, or skips.

### Cursors

Named, independent positions on the chain for parallel workflows:

```bash
axiom cursor create reviewer --at genesis
axiom cursor forward reviewer
axiom cursor show reviewer
axiom cursor list
axiom cursor goto reviewer head
axiom cursor destroy reviewer
```

### Configuration

```bash
# Data directory (default: .axiom)
axiom --dir /path/to/chain status
AXIOM_DIR=/path/to/chain axiom status
```

---

## For agents: programmatic integration

Axiom is designed to be operated by AI agents that need to understand, query, and respect declared ground truth. Every read command supports `--json` for structured output. Declarations require human authorization.

### Reading the world (no human required)

Agents should treat the chain as their authoritative knowledge base. These commands return structured JSON and require no human interaction:

```bash
# Get current state
axiom status --json
# Returns: { initialized, blocks, head_axiom_id, active, superseded, open_unknowns, cursors }

# Get all active axioms
axiom query active --json
# Returns: [{ type, block_id, axiom_id, statement, declared_at, declared_by, status, ... }]

# Get the world model
axiom world build --json
# Returns: { axiom_set, cascade_graph, domain_model, behavior_set, glossary, simulator }

# Check if a behavior is possible
axiom world behaviors --json
# Returns: { available: [...], blocked: [{ id, reasons }] }

# Understand dependencies before changing something
axiom world cascade AX-PANDA-00005 --json
# Returns: { node, layer, shared, depends_on, affects, safe_to_change, cascade_depth }

# Explore what-if scenarios without touching the chain
axiom world simulate flip AX-PANDA-00003 --statement "new value" --json
# Returns: { axioms_flipped, nodes_affected, behaviors_blocked, behaviors_enabled, ... }

# Check for declared unknowns before making assumptions
axiom query unknowns --json

# Follow the history of a changed axiom
axiom query trail AX-PANDA-00003 --json

# Check what was rejected and why
axiom query rejections --json
```

### Agent integration patterns

**Before writing code** — query the chain:
```bash
# What truths constrain this domain?
axiom query truths --json

# What decisions have been made (and what was foreclosed)?
axiom query decisions --json

# What behaviors are declared?
axiom query behaviors --json

# What is explicitly unknown?
axiom query unknowns --json
```

**Before changing a subsystem** — check the cascade:
```bash
axiom world cascade AX-PANDA-00005 --json
# If safe_to_change is false, the agent should flag this to the human
```

**When an agent encounters something it can't resolve** — propose an unknown:
```bash
axiom declare unknown \
  --statement "unclear whether premium recalculation applies to renewals" \
  --discovered-via agent_halt \
  --by agent-id \
  --sig <human-must-approve>
```

**When validating implementation against declarations** — use derive:
```bash
axiom derive --from ./src --phase axioms --by pk-alice --json
# Drift detection reports where code contradicts declared axioms
```

### MCP server integration

Axiom works as an MCP tool provider. Expose it by wrapping CLI commands:

```json
{
  "tools": [
    {
      "name": "axiom_query",
      "description": "Query the axiom chain for declared ground truth",
      "input_schema": {
        "type": "object",
        "properties": {
          "query_type": {
            "type": "string",
            "enum": ["active", "truths", "decisions", "behaviors", "unknowns", "superseded", "rejections", "trail"]
          },
          "axiom_id": { "type": "string" }
        }
      }
    },
    {
      "name": "axiom_cascade",
      "description": "Check dependency impact before changing an axiom",
      "input_schema": {
        "type": "object",
        "properties": {
          "axiom_id": { "type": "string" }
        },
        "required": ["axiom_id"]
      }
    },
    {
      "name": "axiom_simulate",
      "description": "Explore what-if scenarios without modifying the chain",
      "input_schema": {
        "type": "object",
        "properties": {
          "action": { "type": "string", "enum": ["flip", "execute"] },
          "axiom_id": { "type": "string" },
          "statement": { "type": "string" }
        },
        "required": ["action", "axiom_id"]
      }
    }
  ]
}
```

Each tool calls the corresponding `axiom` CLI command with `--json` and returns the structured output.

### Skill integration (Claude Code)

An agent skill can wrap axiom for inline use:

```
/axiom-query truths        — show all declared truths
/axiom-cascade AX-...      — check what depends on this axiom
/axiom-simulate flip AX-.. — what happens if this axiom changes?
```

The skill implementation shells out to `axiom <command> --json` and formats the result.

### Key rules for agents

1. **Never invent axioms.** If you need a fact, check the chain first. If it's not there, flag it as an unknown.
2. **Never declare without human signature.** Agents can propose; humans declare.
3. **Check the cascade before changing anything.** If `safe_to_change` is false, stop and ask.
4. **Respect unknowns.** If the chain declares something unknown, don't assume you know the answer.
5. **Use simulation, not mutation.** Explore hypotheticals via `simulate`, never by writing to the chain.
6. **Read the glossary.** The domain vocabulary in the glossary is the shared language. Use it.

---

## Data model

```
.axiom/
  chain.jsonl       # immutable append-only chain (one JSON record per line)
  chain.wal         # write-ahead log (present only during writes)
  rejections.jsonl  # proposals that failed to reach consensus
  cursors.json      # named cursor positions
  world.json        # computed world model (regenerated from chain)
```

Each chain record:
```json
{
  "block_hash": "0x...",
  "previous_hash": "0x...",
  "block": {
    "type": "truth",
    "block_id": 3,
    "axiom_id": "AX-PANDA-00003",
    "statement": "a policy must have a holder",
    "declared_at": "2025-01-15T10:30:00Z",
    "declared_by": "pk-alice",
    "signature": "0x...",
    "status": "active"
  }
}
```

## Tests

```bash
cargo test
```

76 tests covering chain integrity, query engine, cursor navigation, WAL crash recovery, axiom set, cascade graph, behavior execution, glossary, domain model, and simulator.
