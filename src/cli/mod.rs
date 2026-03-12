pub mod commands;
pub mod output;
pub mod prompt;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "axiom",
    version,
    about = "Blockchain for human-declared ground truth"
)]
pub struct Cli {
    /// Data directory
    #[arg(long, env = "AXIOM_DIR", default_value = ".axiom", global = true)]
    pub dir: PathBuf,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Declare a new chain into existence
    Init {
        /// Project identifier (e.g. "panda")
        project: Option<String>,
        /// Public key of the sovereign
        #[arg(long)]
        by: Option<String>,
        /// Sovereign's name
        #[arg(long)]
        name: Option<String>,
        /// Chain identifier (0x...)
        #[arg(long)]
        chain_id: Option<String>,
        /// Cryptographic signature
        #[arg(long)]
        sig: Option<String>,
    },

    /// Declare an axiom to the chain
    Declare {
        #[command(subcommand)]
        block_type: DeclareCommand,
    },

    /// Supersede an existing axiom
    Supersede {
        /// Axiom ID to supersede (e.g. AX-PANDA-00043)
        axiom_id: Option<String>,
        /// New statement
        #[arg(long)]
        statement: Option<String>,
        /// Why the change
        #[arg(long)]
        reason: Option<String>,
        /// What shifted (comma-separated)
        #[arg(long, value_delimiter = ',')]
        context_shift: Option<Vec<String>>,
        /// Options now closed (comma-separated)
        #[arg(long, value_delimiter = ',')]
        options_closed: Option<Vec<String>>,
        /// Public key
        #[arg(long)]
        by: Option<String>,
        /// Signature
        #[arg(long)]
        sig: Option<String>,
    },

    /// Chain status overview
    Status {
        #[arg(long)]
        json: bool,
    },

    /// All blocks, genesis to head
    Log {
        #[arg(long)]
        json: bool,
    },

    /// Verify chain integrity
    Verify,

    /// Show a specific block
    Show {
        /// Block ID (number) or axiom ID (AX-...)
        id: Option<String>,
        #[arg(long)]
        json: bool,
    },

    /// Walk the chain interactively
    Walk,

    /// Manage cursors
    Cursor {
        #[command(subcommand)]
        action: CursorCommand,
    },

    /// Query the chain
    Query {
        #[command(subcommand)]
        query: QueryCommand,
    },

    /// Build and manage the world model
    World {
        #[command(subcommand)]
        action: WorldCommand,
    },

    /// Derive axioms from an existing codebase (brown field recovery)
    Derive {
        /// Path to the source tree to scan
        #[arg(long, default_value = ".")]
        from: std::path::PathBuf,
        /// Phase: vocabulary (bootstrap glossary) or axioms (extract axioms)
        #[arg(long, default_value = "axioms")]
        phase: String,
        /// Auto-declare HIGH confidence candidates without review
        #[arg(long)]
        auto_high: bool,
        /// Public key of the declarer
        #[arg(long)]
        by: Option<String>,
        /// Cryptographic signature
        #[arg(long)]
        sig: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum WorldCommand {
    /// Build world.json from the current chain
    Build {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show cascade graph info for a node
    Cascade {
        /// Node ID (axiom ID)
        node: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show available and blocked behaviors
    Behaviors {
        #[arg(long)]
        json: bool,
    },
    /// Show the domain glossary
    Glossary {
        /// Filter by layer
        #[arg(long)]
        layer: Option<String>,
        /// Search for a specific term
        #[arg(long)]
        term: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Run a simulation
    Simulate {
        #[command(subcommand)]
        action: SimulateCommand,
    },
}

#[derive(Subcommand)]
pub enum SimulateCommand {
    /// Flip an axiom and see the cascade
    Flip {
        /// Axiom ID to flip
        axiom_id: Option<String>,
        /// New statement
        #[arg(long)]
        statement: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Execute a behavior in simulation
    Execute {
        /// Behavior ID
        behavior_id: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum DeclareCommand {
    /// Declare a truth — a fact about the world
    Truth {
        #[arg(long)]
        statement: Option<String>,
        #[arg(long)]
        by: Option<String>,
        #[arg(long)]
        sig: Option<String>,
    },
    /// Declare a decision — a commitment with foreclosed options
    Decision {
        #[arg(long)]
        statement: Option<String>,
        /// Foreclosed options (comma-separated)
        #[arg(long, value_delimiter = ',')]
        options_closed: Option<Vec<String>>,
        #[arg(long)]
        by: Option<String>,
        #[arg(long)]
        sig: Option<String>,
    },
    /// Declare a behavior — a transition between states
    Behavior {
        #[arg(long)]
        statement: Option<String>,
        #[arg(long)]
        story: Option<String>,
        #[arg(long)]
        actor: Option<String>,
        #[arg(long, value_delimiter = ',')]
        preconditions: Option<Vec<String>>,
        #[arg(long, value_delimiter = ',')]
        postconditions: Option<Vec<String>>,
        #[arg(long, value_delimiter = ',')]
        constraints: Option<Vec<String>>,
        /// World layer (e.g. "panda", "geounderwriting")
        #[arg(long)]
        layer: Option<String>,
        #[arg(long)]
        by: Option<String>,
        #[arg(long)]
        sig: Option<String>,
    },
    /// Declare an unknown — an acknowledged gap
    Unknown {
        #[arg(long)]
        statement: Option<String>,
        /// How discovered: production_incident, meeting, review, agent_halt
        #[arg(long)]
        discovered_via: Option<String>,
        #[arg(long)]
        by: Option<String>,
        #[arg(long)]
        sig: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum CursorCommand {
    /// Create a new cursor
    Create {
        /// Cursor name
        name: Option<String>,
        /// Starting position: genesis, head, or block number
        #[arg(long, default_value = "head")]
        at: String,
    },
    /// Destroy a cursor
    Destroy { name: Option<String> },
    /// List all cursors
    List {
        #[arg(long)]
        json: bool,
    },
    /// Move cursor to a position
    Goto {
        name: Option<String>,
        /// genesis, head, or block number
        position: Option<String>,
    },
    /// Step forward one block
    Forward { name: Option<String> },
    /// Step backward one block
    Backward { name: Option<String> },
    /// Show cursor's current block
    Show {
        name: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum QueryCommand {
    /// Active (non-superseded) blocks
    Active {
        #[arg(long)]
        json: bool,
    },
    /// Truth blocks
    Truths {
        #[arg(long)]
        json: bool,
    },
    /// Decision blocks
    Decisions {
        #[arg(long)]
        json: bool,
    },
    /// Behavior blocks
    Behaviors {
        #[arg(long)]
        json: bool,
    },
    /// Open unknown blocks
    Unknowns {
        #[arg(long)]
        json: bool,
    },
    /// Superseded blocks
    Superseded {
        #[arg(long)]
        json: bool,
    },
    /// Rejection log — proposals that failed to reach consensus
    Rejections {
        #[arg(long)]
        json: bool,
    },
    /// Blocks by a specific declarer
    #[command(name = "by-declarer")]
    ByDeclarer {
        /// Public key
        key: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Follow supersession trail from an axiom
    Trail {
        /// Starting axiom ID
        axiom_id: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

pub fn run() -> crate::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Init {
            project,
            by,
            name,
            chain_id,
            sig,
        } => commands::init(&cli.dir, project, by, name, chain_id, sig),
        Command::Declare { block_type } => commands::declare(&cli.dir, block_type),
        Command::Supersede {
            axiom_id,
            statement,
            reason,
            context_shift,
            options_closed,
            by,
            sig,
        } => commands::supersede(
            &cli.dir,
            axiom_id,
            statement,
            reason,
            context_shift,
            options_closed,
            by,
            sig,
        ),
        Command::Status { json } => commands::status(&cli.dir, json),
        Command::Log { json } => commands::log_chain(&cli.dir, json),
        Command::Verify => commands::verify(&cli.dir),
        Command::Show { id, json } => commands::show(&cli.dir, id, json),
        Command::Walk => commands::walk(&cli.dir),
        Command::Cursor { action } => commands::cursor(&cli.dir, action),
        Command::Query { query } => commands::query(&cli.dir, query),
        Command::World { action } => commands::world(&cli.dir, action),
        Command::Derive {
            from,
            phase,
            auto_high,
            by,
            sig,
        } => commands::derive(&cli.dir, from, phase, auto_high, by, sig),
    }
}
