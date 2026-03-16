---
name: axiom
description: "Manage axiom — the immutable blockchain for human-declared ground truth. Use when the user wants to initialize an axiom chain, declare axioms (truths, decisions, behaviors, unknowns), query the chain, build the world model, run simulations, or derive axioms from an existing codebase."
argument-hint: "[command] [args...]"
---

# Axiom — Immutable Blockchain for Human-Declared Ground Truth

Axiom is a CLI tool (`axiom`) that maintains an append-only, hash-linked chain of human declarations about a system. Humans write the chain; agents read it. Nothing is deleted — only superseded.

## Core Concepts

**Block types** on the chain:
- **Truth** — A fact that must hold (`"a policy must have a holder"`)
- **Decision** — A commitment that forecloses options (`"we use event sourcing"`, options closed: CRUD, active record)
- **Behavior** — A state transition: actor + preconditions → postconditions, optionally scoped to a layer
- **Unknown** — An acknowledged gap (`"unclear how X applies to Y"`, discovered via: production_incident, meeting, review, agent_halt)
- **Supersession** — Replaces an existing axiom with a new statement and reason

**Axiom IDs** are permanent: `AX-{PROJECT}-{SEQUENCE:05d}` (e.g., `AX-PANDA-00043`). Supersession creates a *new* ID; the original remains as history.

**World model** is derived from the chain (never stored as source of truth):
- **AxiomSet** — Active, superseded, and unknown axioms
- **CascadeGraph** — Dependency graph from behavior pre/postconditions; detects shared nodes across layers
- **DomainModel** — SLM-derived entities, value objects, aggregates, relationships
- **BehaviorSet** — Available and blocked transitions with blockage reasons
- **Glossary** — Domain vocabulary extracted from axiom statements
- **Simulator** — Sandboxed what-if exploration (flip axioms, execute behaviors, see delta)

**Storage** lives in `.axiom/` (or `--dir`):
```
.axiom/
├── chain.jsonl        # Append-only chain
├── chain.wal          # Write-ahead log (crash safety)
├── rejections.jsonl   # Failed consensus proposals
├── cursors.json       # Named cursor positions
└── world.json         # Computed world model
```

## Commands Reference

### Initialize
```bash
axiom init <project> [--by KEY] [--name NAME] [--chain_id ID] [--sig SIG]
```

### Declare
```bash
axiom declare truth --statement "..." --by KEY [--sig SIG]
axiom declare decision --statement "..." --options-closed "OPT1,OPT2" --by KEY
axiom declare behavior --statement "..." --actor ACTOR \
  --preconditions "PRE1,PRE2" --postconditions "POST1,POST2" \
  [--constraints "C1,C2"] [--layer LAYER] --by KEY
axiom declare unknown --statement "..." \
  --discovered-via {production_incident|meeting|review|agent_halt} --by KEY
```

### Supersede
```bash
axiom supersede <AXIOM_ID> --statement "new statement" \
  --reason "why" [--context-shift "SHIFT1,SHIFT2"] \
  [--options-closed "OPT1,OPT2"] --by KEY
```

### Query
```bash
axiom query active [--json]
axiom query truths [--json]
axiom query decisions [--json]
axiom query behaviors [--json]
axiom query unknowns [--json]
axiom query superseded [--json]
axiom query rejections [--json]
axiom query by-declarer KEY [--json]
axiom query trail <AXIOM_ID> [--json]    # Follow supersession chain
```

### Chain Operations
```bash
axiom status [--json]          # Overview: block count, active/superseded/unknown
axiom log [--json]             # All blocks, genesis to head
axiom verify                   # Full integrity check
axiom show [BLOCK_ID] [--json] # Show specific block by number or axiom ID
axiom walk                     # Interactive REPL navigation
```

### Cursors
```bash
axiom cursor create NAME [--at {genesis|head|BLOCK_NUM}]
axiom cursor destroy NAME
axiom cursor list [--json]
axiom cursor goto NAME {genesis|head|BLOCK_NUM}
axiom cursor forward NAME
axiom cursor backward NAME
axiom cursor show NAME [--json]
```

### World Model
```bash
axiom world build [--json]                              # Build/rebuild world.json
axiom world cascade <NODE_ID> [--json]                  # Dependency analysis
axiom world behaviors [--json]                          # Available + blocked behaviors
axiom world glossary [--term TERM] [--layer LAYER] [--json]
axiom world simulate flip <AXIOM_ID> --statement "..." [--json]
axiom world simulate execute <BEHAVIOR_ID> [--json]
```

### Derive (Brownfield Recovery)
```bash
axiom derive --from ./src --phase vocabulary --by KEY    # Phase 1: bootstrap glossary
axiom derive --from ./src --phase axioms --by KEY        # Phase 2: extract axioms
axiom derive --from ./src --phase axioms --auto-high --by KEY  # Auto-declare HIGH confidence
```

## Greenfield Workflow

When starting a new project with axiom:

1. **Initialize** — `axiom init <project> --by <key>` in the project root
2. **Declare truths** — Fundamental facts about the domain
3. **Declare decisions** — Architectural choices, with options explicitly closed
4. **Declare behaviors** — State transitions with actors, pre/postconditions, layers
5. **Declare unknowns** — Gaps you know about but haven't resolved
6. **Build world** — `axiom world build` to derive the full model
7. **Query** — Use `axiom query` and `axiom world` commands to explore
8. **Simulate** — Test hypotheticals with `axiom world simulate` before committing

## Brownfield Workflow

When adding axiom to an existing codebase:

1. **Initialize** — `axiom init <project> --by <key>`
2. **Derive vocabulary** — `axiom derive --from ./src --phase vocabulary --by <key>`
3. **Build world** — `axiom world build` (uses glossary for filtering)
4. **Derive axioms** — `axiom derive --from ./src --phase axioms --by <key>`
5. **Review and declare** — Interactive review of candidates
6. **Rebuild world** — `axiom world build` with new axioms
7. **Check drift** — Derive reports code-vs-axiom divergence

## Agent Usage Patterns

Before writing code, query constraints:
```bash
axiom query truths --json && axiom query decisions --json
```

Before changing a subsystem, check cascade safety:
```bash
axiom world cascade AX-... --json
# If safe_to_change is false → flag to human
```

When encountering something unresolvable:
```bash
axiom declare unknown --statement "unclear how X applies to Y" \
  --discovered-via agent_halt --by agent-id
```

## Key Principles

- **Chain is source of truth** — All state derives from the immutable chain
- **Append-only** — No deletion, only supersession with rationale
- **Human-signed** — Every declaration requires cryptographic authorization
- **Crash-safe** — WAL ensures no block is lost
- **Cascading** — Changes propagate through behavior dependencies
- **Layered** — Multiple world contexts coexist (multi-tenant, multi-service)
- **Simulatable** — Explore hypotheticals without modifying declared world
