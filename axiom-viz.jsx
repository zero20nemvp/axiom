import { useState } from "react"

const C = {
  bg: "#08090e",
  surface: "#10131c",
  surface2: "#161b28",
  border: "#1c2237",
  accent: "#6366f1",
  accentDim: "#4f46e5",
  green: "#10b981",
  greenDim: "#065f46",
  amber: "#f59e0b",
  amberDim: "#78350f",
  red: "#ef4444",
  cyan: "#22d3ee",
  cyanDim: "#164e63",
  purple: "#a78bfa",
  purpleDim: "#3b0764",
  rose: "#fb7185",
  text: "#e2e8f0",
  textDim: "#64748b",
  textMuted: "#3e4a65",
}

const MODULES = {
  chain: {
    name: "chain",
    layer: "core",
    color: C.accent,
    files: [
      { name: "block.rs", lines: 228, desc: "12 structs, 3 enums — Genesis, Truth, Decision, Behavior, Unknown, Supersession, BaseBlock, ChainRecord" },
      { name: "chain.rs", lines: 416, desc: "Append-only blockchain — WAL-backed, hash-linked, in-memory O(1) lookup" },
      { name: "wal.rs", lines: 71, desc: "Write-ahead log — stage, commit, crash recovery" },
      { name: "error.rs", lines: 52, desc: "AxiomError — 12 error variants via thiserror" },
    ],
  },
  query: {
    name: "query",
    layer: "core",
    color: C.cyan,
    files: [
      { name: "query.rs", lines: 117, desc: "QueryEngine — by type, by declarer, at moment, supersession trail" },
      { name: "cursor.rs", lines: 238, desc: "CursorSet — named positions, forward/back/reset, JSON persistence" },
    ],
  },
  world: {
    name: "world",
    layer: "intelligence",
    color: C.green,
    files: [
      { name: "mod.rs", lines: 151, desc: "Build pipeline — read chain, build axiom set, derive domain model, write world.json" },
      { name: "derive.rs", lines: 229, desc: "DomainDeriver — loads Qwen2.5 1.5B GGUF, runs inference at temp 0.0" },
      { name: "domain.rs", lines: 100, desc: "DomainModel — Entity, ValueObject, Aggregate, Relationship" },
      { name: "axiom_set.rs", lines: 163, desc: "AxiomSet — hash for cache, prompt format for SLM input" },
      { name: "cascade.rs", lines: 131, desc: "CascadeGraph — postcondition/precondition edges, union-find clustering" },
    ],
  },
  cli: {
    name: "cli",
    layer: "interface",
    color: C.amber,
    files: [
      { name: "mod.rs", lines: 308, desc: "CLI parser — 11 commands via clap derive" },
      { name: "commands.rs", lines: 677, desc: "Command handlers — init, declare, supersede, status, log, verify, show, walk, cursor, query, world" },
      { name: "prompt.rs", lines: 62, desc: "Interactive prompts — dialoguer integration" },
      { name: "output.rs", lines: 111, desc: "Formatting — one-line, detail, committed, block list" },
    ],
  },
  root: {
    name: "root",
    layer: "scaffold",
    color: C.purple,
    files: [
      { name: "main.rs", lines: 6, desc: "Entry point" },
      { name: "lib.rs", lines: 14, desc: "Module declarations and re-exports" },
      { name: "build.rs", lines: 92, desc: "Model download, SHA-256 verification, env var emission" },
      { name: "Cargo.toml", lines: 22, desc: "10 deps + 2 build deps" },
    ],
  },
}

const COMMANDS = [
  { cmd: "init", args: "<project>", desc: "Create genesis block" },
  { cmd: "declare truth", args: "--statement", desc: "Declare a fact" },
  { cmd: "declare decision", args: "--statement --options-closed", desc: "Declare a commitment" },
  { cmd: "declare behavior", args: "--statement --actor --pre --post", desc: "Declare a state transition" },
  { cmd: "declare unknown", args: "--statement --discovered-via", desc: "Acknowledge a gap" },
  { cmd: "supersede", args: "<axiom_id> --statement --reason", desc: "Replace an axiom" },
  { cmd: "status", args: "[--json]", desc: "Chain overview" },
  { cmd: "log", args: "[--json]", desc: "All blocks, genesis to head" },
  { cmd: "verify", args: "", desc: "Hash-chain integrity check" },
  { cmd: "show", args: "<id> [--json]", desc: "Block detail" },
  { cmd: "walk", args: "", desc: "Interactive chain walker" },
  { cmd: "cursor create|destroy|goto|forward|backward|show", args: "", desc: "Named position management" },
  { cmd: "query active|truths|decisions|behaviors|unknowns|superseded|trail", args: "", desc: "Filtered views" },
  { cmd: "world build", args: "[--json]", desc: "Derive domain model via in-process SLM" },
]

const BLOCK_TYPES = [
  { type: "Genesis", fields: ["participants", "parent_chain"], color: C.purple },
  { type: "Truth", fields: ["statement"], color: C.cyan },
  { type: "Decision", fields: ["statement", "options_closed"], color: C.amber },
  { type: "Behavior", fields: ["story", "actor", "preconditions", "postconditions", "constraints"], color: C.green },
  { type: "Unknown", fields: ["discovered_via", "resolved_by"], color: C.red },
  { type: "Supersession", fields: ["supersedes", "supersession_reason", "context_shift", "options_closed"], color: C.rose },
]

const DEPS = [
  { name: "llama-cpp-2", ver: "0.1", role: "GGUF inference", new: true },
  { name: "encoding_rs", ver: "0.8", role: "Token decoding", new: true },
  { name: "clap", ver: "4", role: "CLI parsing", new: false },
  { name: "serde", ver: "1", role: "Serialization", new: false },
  { name: "serde_json", ver: "1", role: "JSON codec", new: false },
  { name: "sha2", ver: "0.10", role: "Hash computation", new: false },
  { name: "chrono", ver: "0.4", role: "Timestamps", new: false },
  { name: "dialoguer", ver: "0.11", role: "Interactive prompts", new: false },
  { name: "hex", ver: "0.4", role: "Hash encoding", new: false },
  { name: "thiserror", ver: "2", role: "Error derives", new: false },
]

function Tag({ children, bg, fg }) {
  return (
    <span style={{
      background: bg || C.surface2,
      color: fg || C.textDim,
      fontSize: 9,
      fontFamily: "monospace",
      fontWeight: 700,
      letterSpacing: "0.1em",
      padding: "2px 7px",
      borderRadius: 3,
      textTransform: "uppercase",
      whiteSpace: "nowrap",
    }}>{children}</span>
  )
}

function Divider({ label }) {
  return (
    <div style={{ display: "flex", alignItems: "center", gap: 14, margin: "36px 0 20px" }}>
      <div style={{ height: 1, flex: 1, background: C.border }} />
      <span style={{
        fontSize: 9, fontFamily: "monospace", fontWeight: 700,
        letterSpacing: "0.18em", color: C.textMuted, textTransform: "uppercase",
      }}>{label}</span>
      <div style={{ height: 1, flex: 1, background: C.border }} />
    </div>
  )
}

function StatBox({ value, label, color }) {
  return (
    <div style={{
      display: "flex", flexDirection: "column", alignItems: "center",
      padding: "14px 0", flex: 1,
    }}>
      <div style={{ fontSize: 28, fontWeight: 800, fontFamily: "monospace", color, lineHeight: 1 }}>{value}</div>
      <div style={{ fontSize: 9, fontFamily: "monospace", color: C.textDim, marginTop: 6, letterSpacing: "0.08em", textTransform: "uppercase" }}>{label}</div>
    </div>
  )
}

function FileRow({ file, color }) {
  return (
    <div style={{
      display: "flex", alignItems: "center", gap: 12,
      padding: "7px 14px",
    }}>
      <div style={{ width: 3, height: 20, borderRadius: 2, background: color, flexShrink: 0 }} />
      <code style={{ fontSize: 11, color: C.purple, minWidth: 130, flexShrink: 0 }}>{file.name}</code>
      <div style={{
        fontSize: 10, fontFamily: "monospace", color: C.textMuted,
        minWidth: 40, textAlign: "right", flexShrink: 0,
      }}>{file.lines}</div>
      <div style={{ fontSize: 11, color: C.textDim, lineHeight: 1.4 }}>{file.desc}</div>
    </div>
  )
}

function ModuleCard({ mod, isActive, onClick }) {
  const totalLines = mod.files.reduce((s, f) => s + f.lines, 0)
  const layerColors = {
    core: { bg: "#111833", border: "#1e3a5f" },
    intelligence: { bg: "#0a1f1a", border: "#065f46" },
    interface: { bg: "#1a1506", border: "#78350f" },
    scaffold: { bg: "#150d22", border: "#3b0764" },
  }
  const lc = layerColors[mod.layer] || layerColors.core

  return (
    <div
      onClick={onClick}
      style={{
        background: isActive ? lc.bg : C.surface,
        border: `1px solid ${isActive ? lc.border : C.border}`,
        borderRadius: 8,
        cursor: "pointer",
        transition: "all 0.15s",
        overflow: "hidden",
      }}
    >
      <div style={{
        padding: "12px 14px",
        display: "flex", alignItems: "center", justifyContent: "space-between",
      }}>
        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <div style={{ width: 8, height: 8, borderRadius: "50%", background: mod.color }} />
          <span style={{ fontSize: 14, fontWeight: 700, fontFamily: "monospace", color: C.text }}>{mod.name}</span>
          <Tag bg={lc.bg} fg={mod.color}>{mod.layer}</Tag>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
          <span style={{ fontSize: 11, fontFamily: "monospace", color: C.textDim }}>
            {mod.files.length} files
          </span>
          <span style={{ fontSize: 11, fontFamily: "monospace", color: mod.color, fontWeight: 700 }}>
            {totalLines}
          </span>
        </div>
      </div>

      {isActive && (
        <div style={{ borderTop: `1px solid ${C.border}` }}>
          {mod.files.map((f, i) => (
            <div key={i} style={{ borderTop: i > 0 ? `1px solid ${C.border}` : "none" }}>
              <FileRow file={f} color={mod.color} />
            </div>
          ))}
        </div>
      )}
    </div>
  )
}

function FlowNode({ label, sub, color, width = 130 }) {
  return (
    <div style={{
      width, padding: "10px 12px",
      background: C.surface,
      border: `1px solid ${color}30`,
      borderRadius: 6,
      textAlign: "center",
    }}>
      <div style={{ fontSize: 11, fontWeight: 700, fontFamily: "monospace", color }}>{label}</div>
      {sub && <div style={{ fontSize: 9, color: C.textDim, marginTop: 3, fontFamily: "monospace" }}>{sub}</div>}
    </div>
  )
}

function Arrow() {
  return (
    <div style={{ display: "flex", alignItems: "center", padding: "0 2px" }}>
      <svg width="24" height="12" viewBox="0 0 24 12">
        <line x1="0" y1="6" x2="18" y2="6" stroke={C.textMuted} strokeWidth="1.5" />
        <polygon points="18,2 24,6 18,10" fill={C.textMuted} />
      </svg>
    </div>
  )
}

function DownArrow() {
  return (
    <div style={{ display: "flex", justifyContent: "center", padding: "2px 0" }}>
      <svg width="12" height="20" viewBox="0 0 12 20">
        <line x1="6" y1="0" x2="6" y2="14" stroke={C.textMuted} strokeWidth="1.5" />
        <polygon points="2,14 6,20 10,14" fill={C.textMuted} />
      </svg>
    </div>
  )
}

export default function AxiomViz() {
  const [activeModule, setActiveModule] = useState("world")
  const [showAllCmds, setShowAllCmds] = useState(false)

  const totalLines = Object.values(MODULES).flatMap(m => m.files).reduce((s, f) => s + f.lines, 0)
  const totalFiles = Object.values(MODULES).flatMap(m => m.files).length
  const totalStructs = 29
  const totalEnums = 12

  return (
    <div style={{
      minHeight: "100vh",
      background: C.bg,
      color: C.text,
      padding: "28px 20px",
      fontFamily: "'Inter', system-ui, sans-serif",
    }}>
      <div style={{ maxWidth: 920, margin: "0 auto" }}>

        {/* Header */}
        <div style={{ marginBottom: 8 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 10, marginBottom: 10 }}>
            <div style={{
              width: 32, height: 32, borderRadius: 6,
              background: `linear-gradient(135deg, ${C.accent}, ${C.green})`,
              display: "flex", alignItems: "center", justifyContent: "center",
              fontSize: 16, fontWeight: 900, color: "#fff",
            }}>A</div>
            <div>
              <h1 style={{ fontSize: 20, fontWeight: 800, margin: 0, color: "#f1f5f9", letterSpacing: "-0.02em" }}>
                Axiom
              </h1>
              <p style={{ fontSize: 11, color: C.textDim, margin: 0, fontFamily: "monospace" }}>
                immutable blockchain for human-declared ground truth
              </p>
            </div>
            <div style={{ marginLeft: "auto", display: "flex", gap: 6 }}>
              <Tag bg={C.accentDim + "40"} fg={C.accent}>v0.1.0</Tag>
              <Tag bg={C.amberDim + "40"} fg={C.amber}>Rust 2024</Tag>
              <Tag bg={C.greenDim + "40"} fg={C.green}>SLM</Tag>
            </div>
          </div>
        </div>

        {/* Stats */}
        <div style={{
          display: "flex",
          background: C.surface,
          border: `1px solid ${C.border}`,
          borderRadius: 8,
          marginBottom: 4,
        }}>
          <StatBox value={totalLines.toLocaleString()} label="lines" color={C.text} />
          <div style={{ width: 1, background: C.border }} />
          <StatBox value={totalFiles} label="files" color={C.textDim} />
          <div style={{ width: 1, background: C.border }} />
          <StatBox value={totalStructs} label="structs" color={C.accent} />
          <div style={{ width: 1, background: C.border }} />
          <StatBox value={totalEnums} label="enums" color={C.purple} />
          <div style={{ width: 1, background: C.border }} />
          <StatBox value={5} label="modules" color={C.green} />
          <div style={{ width: 1, background: C.border }} />
          <StatBox value={14} label="commands" color={C.amber} />
        </div>

        {/* Architecture Layers */}
        <Divider label="Architecture" />

        <div style={{
          background: C.surface,
          border: `1px solid ${C.border}`,
          borderRadius: 8,
          overflow: "hidden",
        }}>
          {/* Layer diagram */}
          {[
            { label: "INTERFACE", color: C.amber, modules: ["cli"], desc: "11 commands, interactive prompts, JSON output" },
            { label: "INTELLIGENCE", color: C.green, modules: ["world"], desc: "In-process Qwen2.5 1.5B SLM, domain model derivation" },
            { label: "CORE", color: C.accent, modules: ["chain", "query"], desc: "Append-only blockchain, WAL, hash integrity, cursors" },
          ].map((layer, i) => (
            <div key={i} style={{
              display: "flex", alignItems: "stretch",
              borderTop: i > 0 ? `1px solid ${C.border}` : "none",
            }}>
              <div style={{
                width: 110, padding: "14px 12px",
                display: "flex", flexDirection: "column", alignItems: "flex-start",
                justifyContent: "center",
                borderRight: `1px solid ${C.border}`,
                background: layer.color + "08",
              }}>
                <span style={{
                  fontSize: 9, fontFamily: "monospace", fontWeight: 800,
                  letterSpacing: "0.12em", color: layer.color,
                }}>{layer.label}</span>
              </div>
              <div style={{ flex: 1, padding: "10px 16px", display: "flex", alignItems: "center", gap: 10 }}>
                {layer.modules.map(m => (
                  <div key={m} style={{
                    padding: "5px 12px",
                    background: layer.color + "15",
                    border: `1px solid ${layer.color}30`,
                    borderRadius: 5,
                    fontSize: 12, fontFamily: "monospace", fontWeight: 700,
                    color: layer.color,
                  }}>{m}</div>
                ))}
                <span style={{ fontSize: 11, color: C.textDim, marginLeft: 6 }}>{layer.desc}</span>
              </div>
            </div>
          ))}
        </div>

        {/* World Build Pipeline */}
        <Divider label="World Build Pipeline" />

        <div style={{
          background: C.surface,
          border: `1px solid ${C.border}`,
          borderRadius: 8,
          padding: "20px 24px",
        }}>
          {/* Main flow */}
          <div style={{ display: "flex", alignItems: "center", justifyContent: "center", flexWrap: "wrap", gap: 0 }}>
            <FlowNode label="chain.jsonl" sub="append-only" color={C.accent} />
            <Arrow />
            <FlowNode label="AxiomSet" sub="hash + prompt" color={C.cyan} />
            <Arrow />
            <FlowNode label="Qwen2.5 1.5B" sub="temp 0.0" color={C.green} width={120} />
            <Arrow />
            <FlowNode label="DomainModel" sub="JSON parse" color={C.amber} />
            <Arrow />
            <FlowNode label="world.json" sub="cached by hash" color={C.purple} />
          </div>

          {/* Cascade branch */}
          <div style={{ display: "flex", justifyContent: "center", marginTop: 12 }}>
            <div style={{ display: "flex", flexDirection: "column", alignItems: "center" }}>
              <div style={{
                fontSize: 9, fontFamily: "monospace", color: C.textMuted,
                padding: "6px 12px", border: `1px dashed ${C.border}`, borderRadius: 4,
              }}>
                CascadeGraph — postcondition/precondition edges — union-find aggregate boundaries
              </div>
            </div>
          </div>

          {/* Key properties */}
          <div style={{
            display: "flex", gap: 16, marginTop: 16, justifyContent: "center",
            flexWrap: "wrap",
          }}>
            {[
              { icon: "~1GB", label: "release binary", desc: "model embedded" },
              { icon: "0.0", label: "temperature", desc: "deterministic" },
              { icon: "SHA", label: "cache key", desc: "axiom set hash" },
              { icon: "0", label: "API calls", desc: "fully offline" },
            ].map((p, i) => (
              <div key={i} style={{
                display: "flex", alignItems: "center", gap: 8,
                padding: "6px 12px",
                background: C.surface2,
                borderRadius: 5,
              }}>
                <span style={{ fontSize: 11, fontFamily: "monospace", fontWeight: 800, color: C.green }}>{p.icon}</span>
                <div>
                  <div style={{ fontSize: 10, fontFamily: "monospace", color: C.textDim }}>{p.label}</div>
                  <div style={{ fontSize: 9, fontFamily: "monospace", color: C.textMuted }}>{p.desc}</div>
                </div>
              </div>
            ))}
          </div>
        </div>

        {/* Block Types */}
        <Divider label="Block Types" />

        <div style={{
          display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: 8,
        }}>
          {BLOCK_TYPES.map(b => (
            <div key={b.type} style={{
              background: C.surface,
              border: `1px solid ${C.border}`,
              borderRadius: 7,
              padding: "10px 12px",
              borderLeft: `3px solid ${b.color}`,
            }}>
              <div style={{ fontSize: 12, fontWeight: 700, fontFamily: "monospace", color: b.color, marginBottom: 6 }}>
                {b.type}
              </div>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                {b.fields.map(f => (
                  <span key={f} style={{
                    fontSize: 9, fontFamily: "monospace", color: C.textDim,
                    background: C.surface2, padding: "1px 6px", borderRadius: 3,
                  }}>{f}</span>
                ))}
              </div>
            </div>
          ))}
        </div>

        {/* Shared BaseBlock */}
        <div style={{
          marginTop: 8,
          background: C.surface,
          border: `1px solid ${C.border}`,
          borderRadius: 7,
          padding: "10px 14px",
          display: "flex", alignItems: "center", gap: 10,
        }}>
          <span style={{ fontSize: 11, fontWeight: 700, fontFamily: "monospace", color: C.text }}>BaseBlock</span>
          <span style={{ fontSize: 10, color: C.textDim, fontFamily: "monospace" }}>
            block_id, axiom_id, project_id, chain_id, statement, declared_at, declared_by, signature, required_signatures, signatures, status, superseded_at, superseded_by
          </span>
        </div>

        {/* Modules */}
        <Divider label="Modules" />

        <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          {Object.entries(MODULES).map(([key, mod]) => (
            <ModuleCard
              key={key}
              mod={mod}
              isActive={activeModule === key}
              onClick={() => setActiveModule(activeModule === key ? null : key)}
            />
          ))}
        </div>

        {/* CLI Commands */}
        <Divider label="CLI Commands" />

        <div style={{
          background: C.surface,
          border: `1px solid ${C.border}`,
          borderRadius: 8,
          overflow: "hidden",
        }}>
          {COMMANDS.slice(0, showAllCmds ? COMMANDS.length : 7).map((c, i) => (
            <div key={i} style={{
              display: "flex", alignItems: "center", gap: 10,
              padding: "8px 14px",
              borderTop: i > 0 ? `1px solid ${C.border}` : "none",
            }}>
              <code style={{
                fontSize: 11, color: c.cmd === "world build" ? C.green : C.amber,
                fontWeight: 700, minWidth: 200, flexShrink: 0,
              }}>
                axiom {c.cmd}
              </code>
              <code style={{ fontSize: 10, color: C.textMuted, minWidth: 180, flexShrink: 0 }}>
                {c.args}
              </code>
              <span style={{ fontSize: 11, color: C.textDim }}>{c.desc}</span>
              {c.cmd === "world build" && <Tag bg={C.greenDim + "60"} fg={C.green}>NEW</Tag>}
            </div>
          ))}
          {!showAllCmds && (
            <div
              onClick={() => setShowAllCmds(true)}
              style={{
                padding: "8px 14px",
                borderTop: `1px solid ${C.border}`,
                textAlign: "center",
                fontSize: 10, fontFamily: "monospace", color: C.textMuted,
                cursor: "pointer",
              }}
            >
              +{COMMANDS.length - 7} more commands
            </div>
          )}
        </div>

        {/* Dependencies */}
        <Divider label="Dependencies" />

        <div style={{
          display: "grid", gridTemplateColumns: "repeat(2, 1fr)", gap: 6,
        }}>
          {DEPS.map((d, i) => (
            <div key={i} style={{
              display: "flex", alignItems: "center", gap: 10,
              padding: "8px 12px",
              background: C.surface,
              border: `1px solid ${C.border}`,
              borderRadius: 6,
            }}>
              <code style={{ fontSize: 11, color: d.new ? C.green : C.accent, fontWeight: 700, minWidth: 110 }}>
                {d.name}
              </code>
              <span style={{ fontSize: 10, fontFamily: "monospace", color: C.textMuted }}>{d.ver}</span>
              <span style={{ fontSize: 11, color: C.textDim, flex: 1 }}>{d.role}</span>
              {d.new && <Tag bg={C.greenDim + "60"} fg={C.green}>NEW</Tag>}
            </div>
          ))}
        </div>

        {/* Data Integrity */}
        <Divider label="Data Integrity" />

        <div style={{
          background: C.surface,
          border: `1px solid ${C.border}`,
          borderRadius: 8,
          padding: "16px 20px",
          display: "flex", flexDirection: "column", gap: 12,
        }}>
          {[
            { label: "Chain integrity", desc: "SHA-256 hash linkage. Each block hashes (previous_hash + block JSON). Verified on read.", color: C.accent },
            { label: "WAL durability", desc: "Write-ahead log with fsync. Stage to WAL, append to chain, clear WAL. Crash recovery replays.", color: C.cyan },
            { label: "Model integrity", desc: "Build-time SHA-256 verification of GGUF model file. Tampered model fails the build.", color: C.green },
            { label: "Deterministic derivation", desc: "Temperature 0.0. Same axiom set hash = same domain model. Cache invalidation on any axiom change.", color: C.amber },
            { label: "Sovereignty", desc: "Zero network calls. Model embedded in binary. Axiom data never leaves the machine.", color: C.rose },
          ].map((item, i) => (
            <div key={i} style={{ display: "flex", gap: 12, alignItems: "flex-start" }}>
              <div style={{ width: 6, height: 6, borderRadius: "50%", background: item.color, marginTop: 5, flexShrink: 0 }} />
              <div>
                <span style={{ fontSize: 12, fontWeight: 700, color: item.color }}>{item.label}</span>
                <span style={{ fontSize: 11, color: C.textDim, marginLeft: 8 }}>{item.desc}</span>
              </div>
            </div>
          ))}
        </div>

        {/* Footer */}
        <div style={{
          marginTop: 32, paddingTop: 16,
          borderTop: `1px solid ${C.border}`,
          display: "flex", justifyContent: "space-between", alignItems: "center",
        }}>
          <span style={{ fontSize: 10, fontFamily: "monospace", color: C.textMuted }}>
            axiom v0.1.0 — {totalLines.toLocaleString()} lines across {totalFiles} files — Delaney Burke
          </span>
          <span style={{ fontSize: 10, fontFamily: "monospace", color: C.textMuted }}>
            sovereign, offline, deterministic
          </span>
        </div>
      </div>
    </div>
  )
}
