---
name: axiom-log
description: "Log axiom usage. Call this AFTER every axiom CLI command to append a structured entry to the project's axiom-usage.log. Records what command was run, where in the workflow it happened, and why. Helps humans learn axiom patterns by example."
argument-hint: "<command> | <where> | <why>"
---

# Axiom Usage Logger

Every time you run an axiom CLI command (init, declare, query, verify, status, world build, supersede, etc.), append an entry to `axiom-usage.log` in the project root.

## Format

```
[YYYY-MM-DD phase] | command | where in workflow | why
```

- **timestamp**: date + short phase label (e.g., `session-start`, `phase-3-redaction`, `mid-implementation`, `debugging`)
- **command**: the axiom command that was run, or a summary if multiple (e.g., `axiom declare truth (x3)`)
- **where**: what you were doing when you reached for axiom (e.g., "after problem discussion", "before writing code", "user asked about project state")
- **why**: the reasoning — why this axiom command was the right thing to do at this moment. This is the most important field. It teaches the pattern.

## When to Log

Log after:
- `axiom init` — why a new chain was started
- `axiom declare truth/decision/behavior/unknown` — why this was declared now, what triggered it
- `axiom supersede` — why the previous axiom was wrong or insufficient
- `axiom query *` — why you needed to read the chain (context recovery, answering a question, loading constraints)
- `axiom verify` / `axiom status` — why you checked integrity
- `axiom world build` — why you rebuilt the world model
- Any meta-event related to axiom usage (e.g., creating skills, changing workflow)

## Where to Write

The log file is always `axiom-usage.log` in the project's working directory. Create it if it doesn't exist.

## Examples from the Redact Project

```
[2026-03-12 session-start] | axiom init redact --by db --name db | Before any code, at project inception | To establish the immutable chain. Every truth, decision, and behavior gets recorded here so the project's "why" is never lost.

[2026-03-12 post-planning] | axiom declare truth (x3) | After problem discussion, before implementation | We had agreed on fundamental facts about the domain. Declaring as truths locks them in — they're the non-negotiable constraints that all design flows from.

[2026-03-12 post-planning] | axiom declare decision (x7) | After architectural decisions were made in planning | Each design choice was declared with closed options. This records not just WHAT we chose but WHAT WE REJECTED. If someone later asks "why not an SDK wrapper?" the chain has the answer.

[2026-03-12 phase-4-slm] | axiom declare truth (AX-REDACT-00014) | After implementing SLM integration | Declared that redact and axiom are independent projects. This came up during implementation when we initially symlinked the model file — user corrected that these are independent. The truth captures this boundary permanently.

[2026-03-12 world-build] | axiom query truths/decisions/behaviors | User asked "what do you know" | Used axiom as the single source of truth to answer user's questions about project state. The read-side payoff — instead of searching conversation history, query the chain.
```

## Key Principle

The log's audience is a human learning when and why to reach for axiom. The "why" column is the teaching moment — it should explain the *reasoning pattern*, not just describe the action.
