use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "tdt",
    version,
    about = "Prepare and run a table on The Devil's Toys",
    after_help = "Get started
  tdt host add home https://games.example.org --use
  tdt status
  tdt auth login
  tdt room list --configurable
  tdt campaign import abbey.devilcampaign.zip --room 12 --preview

Run 'tdt help setup' for credentials or 'tdt <command> --help' for examples."
)]
pub struct Cli {
    /// Named connection or full game URL. Overrides TDT_HOST and the active host
    #[arg(long, global = true)]
    pub host: Option<String>,
    /// Print machine-readable JSON, never prompt
    #[arg(long, global = true)]
    pub json: bool,
    /// Admin only. Acknowledge access to another GM's private room for this command
    #[arg(long, global = true)]
    pub view_private: bool,
    #[command(subcommand)]
    pub cmd: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Save and switch game servers
    #[command(subcommand)]
    Host(Host),
    /// Check the game server and list offered systems. No login needed
    #[command(after_help = "Example: tdt status --host http://localhost:4000")]
    Status,
    /// Connect a personal key or check your current account
    #[command(subcommand)]
    Auth(Auth),
    /// Offline setup instructions and troubleshooting
    #[command(long_about=SETUP)]
    Setup,
    /// Print a host guide URL, open it, or read its text in the terminal
    #[command(
        after_help = "Examples:\n  tdt docs gm/campaigns --text\n  tdt docs admin/systems --open"
    )]
    Docs {
        /// Guide and optional page, e.g. gm/room-config
        #[arg(default_value = "gm")]
        topic: String,
        /// Launch the web guide
        #[arg(long, conflicts_with = "text")]
        open: bool,
        /// Read Markdown from the host (requires login)
        #[arg(long)]
        text: bool,
    },
    /// Find, inspect, create and configure rooms
    #[command(subcommand)]
    Room(Room),
    /// Preview, import or export a campaign for a configurable room
    #[command(
        subcommand,
        after_help = "Example: tdt campaign import abbey.devilcampaign.zip --room 12 --preview\nGuide: tdt docs gm/campaigns"
    )]
    Campaign(Campaign),
    /// Manage maps, scenes and references
    #[command(
        subcommand,
        after_help = "Example: tdt library upload pier.png --kind map --room 12\nGuide: tdt docs gm/room-config"
    )]
    Library(Library),
    /// Show or clear the active map
    #[command(subcommand)]
    Map(Display),
    /// Show or clear the active scene
    #[command(subcommand)]
    Scene(Display),
    #[command(flatten)]
    Gm(crate::gm::Gm),
    /// Manage server-wide resources (admin account required)
    #[command(subcommand)]
    Admin(Admin),
}
pub const SETUP: &str = "Connect to the game URL you use in the browser (not The Devil's Tables).
  tdt host add home https://games.example.org --use
  tdt status
  tdt auth login
  tdt auth status
  tdt room list --configurable

Use HTTPS, or local HTTP on localhost or a loopback address. For local
development try http://localhost:10666. If the API has a proxy prefix,
specify the game's root web address for browser login and guides:
  tdt host add home https://proxy.example.org/game --web-url https://games.example.org --use
If status reports an older host, check the URL and update TDT for CLI keys.
Create a named key on the CLI keys page and paste it at the hidden prompt.
Upgrading from v0.1.0? Revoke old saved keys there and sign in again.
Use a different key for each configuration directory and connection.
Windows uses Credential Manager. Linux needs an unlocked Secret Service.
For headless use set TDT_HOST to the full URL and supply TDT_KEY through a
secret manager. Never put keys on the command line. See 'tdt docs gm'.";

#[derive(Subcommand)]
pub enum Host {
    /// Save a new name and URL, e.g. tdt host add home http://localhost:4000 --use
    Add {
        name: String,
        url: String,
        /// Root URL of this game's browser UI if the API uses a proxy prefix
        #[arg(long)]
        web_url: Option<String>,
        #[arg(long)]
        r#use: bool,
    },
    /// Show saved servers and the active selection
    List,
    /// Select a saved connection, e.g. tdt host use home
    Use { name: String },
    /// Forget this server locally. Use auth logout first to revoke the key
    Remove { name: String },
}
#[derive(Subcommand)]
pub enum Auth {
    /// Save a personal key. Log out first to change accounts. See tdt help setup
    Login {
        /// Print the key page URL instead of opening it
        #[arg(long)]
        no_browser: bool,
        /// Read one line from a secret manager on stdin
        #[arg(long)]
        key_stdin: bool,
    },
    /// Check the current identity and role with the server
    Status,
    /// Revoke the saved key and forget it locally
    Logout,
}
#[derive(Args)]
pub struct Target {
    /// Numeric room ID from tdt room list
    #[arg(long,value_parser=positive)]
    pub room: u64,
}
pub fn positive(s: &str) -> Result<u64, String> {
    s.parse()
        .ok()
        .filter(|v| (1..=9_007_199_254_740_991).contains(v))
        .ok_or_else(|| "Expected a positive numeric ID".into())
}
#[derive(Subcommand)]
pub enum Room {
    /// List rooms you joined and your membership in each
    List {
        /// List rooms you can prepare, including archived rooms (GM/admin)
        #[arg(long)]
        configurable: bool,
    },
    /// Read a joined room and its roster, e.g. tdt room show --room 12
    Show(Target),
    /// Show available and disabled sections (GM/admin). See tdt docs gm/room-config
    Config(Target),
    #[command(flatten)]
    Manage(crate::gm::ManageRoom),
    /// Create a room (GM/admin). A campaign creates it immediately with its settings
    #[command(
        after_help = "tdt room create \"Friday Night\" --system toybox\ntdt room create --from-campaign abbey.devilcampaign.zip\nUse --system for a system-neutral bundle. See tdt docs gm/campaigns."
    )]
    Create {
        #[arg(
            required_unless_present = "from_campaign",
            conflicts_with = "from_campaign"
        )]
        name: Option<String>,
        /// An offered ID from tdt status
        #[arg(long, required_unless_present = "from_campaign")]
        system: Option<String>,
        #[arg(long)]
        from_campaign: Option<PathBuf>,
        /// Confirm creation from a campaign without a preview
        #[arg(long, requires = "from_campaign")]
        yes: bool,
    },
    /// Change only these settings (GM/admin). Example: tdt room set --room 12 --wiki on
    Set {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        theme: Option<String>,
        #[arg(long)]
        wiki: Option<Switch>,
        #[arg(long)]
        calendar: Option<Switch>,
        #[arg(long)]
        music: Option<Switch>,
        #[arg(long)]
        map_notation: Option<Switch>,
        /// Set a system rule by ID. Repeat for multiple changes
        #[arg(long, value_name = "ID=on|off")]
        rule: Vec<String>,
        #[arg(long)]
        dice_3d: Option<Switch>,
        #[arg(long)]
        dice_theme: Option<String>,
        #[arg(long)]
        show_other_room_characters: Option<Switch>,
    },
}

#[derive(Clone, ValueEnum)]
pub enum Switch {
    On,
    Off,
}
#[derive(Clone, ValueEnum)]
pub enum Policy {
    Skip,
    Replace,
    Add,
}
#[derive(Clone, ValueEnum)]
pub enum Kind {
    Map,
    Scene,
    Reference,
}

#[derive(Args)]
pub struct ApplyOptions {
    #[command(flatten)]
    pub target: Target,
    /// Conflict policy. Import history still applies
    #[arg(long, default_value = "skip")]
    pub policy: Policy,
    /// Also take room settings, calendar and shared group sheet
    #[arg(long)]
    pub take_room_settings: bool,
    /// Confirm application including any required books, without a prompt
    #[arg(long)]
    pub yes: bool,
}
#[derive(Subcommand)]
pub enum Campaign {
    /// Stage a bundle, review changes and confirm (GM/admin)
    #[command(
        after_help = "tdt campaign import abbey.devilcampaign.zip --room 12 --preview\nGuide: tdt docs gm/campaigns"
    )]
    Import {
        zip: PathBuf,
        /// Upload only. Keep the stage and print how to apply or discard it
        #[arg(long,conflicts_with_all=["yes","take_room_settings","policy"])]
        preview: bool,
        #[command(flatten)]
        apply: ApplyOptions,
    },
    /// Review and apply a saved stage (GM/admin). See tdt docs gm/campaigns
    Apply {
        stage: String,
        #[command(flatten)]
        apply: ApplyOptions,
    },
    /// Delete an unused stage without changing the room
    Discard {
        stage: String,
        #[command(flatten)]
        target: Target,
    },
    /// Export prepared content, including private Wiki pages. This is not a backup
    #[command(after_help = "tdt campaign export --room 12 --out friday.devilcampaign.zip")]
    Export {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        out: PathBuf,
        /// Allow replacing an existing output file
        #[arg(long)]
        force: bool,
    },
}
#[derive(Subcommand)]
pub enum Library {
    /// Show accessible Library entries, visibility and the active map and scene
    List(Target),
    /// Upload a hidden image or Markdown reference (GM/admin)
    Upload {
        file: PathBuf,
        #[arg(long)]
        kind: Kind,
        #[command(flatten)]
        target: Target,
    },
    /// Make an asset visible to players, e.g. tdt library reveal 47 --room 12
    Reveal(Asset),
    /// Hide an asset from players, e.g. tdt library hide 47 --room 12
    Hide(Asset),
    #[command(flatten)]
    Manage(crate::gm::ManageLibrary),
}
#[derive(Args)]
pub struct Asset {
    /// Media ID from tdt library list
    #[arg(value_parser=positive)]
    pub id: u64,
    #[command(flatten)]
    pub target: Target,
}
#[derive(Subcommand)]
pub enum Display {
    /// Select and reveal an asset to players, e.g. tdt map show 47 --room 12
    Show(Asset),
    /// Clear the active selection. The asset stays visible in the Library
    Clear(Target),
}
#[derive(Subcommand)]
pub enum Admin {
    /// Install, update or manage systems as an admin. See tdt docs admin/systems
    #[command(
        subcommand,
        after_help = "Examples:\n  tdt admin system catalog\n  tdt admin system install --catalog example\n  tdt admin system updates\n  tdt admin system update example\nGuide: tdt docs admin/systems"
    )]
    System(System),
}
#[derive(Subcommand)]
pub enum System {
    /// List installed systems, versions and room counts
    List,
    /// List the IDs and sources in the server's configured catalogue
    Catalog,
    /// Install or replace a system immediately from a file, repository or catalogue
    #[command(
        after_help = "Examples:\n  tdt admin system install example.devilsystem.zip\n  tdt admin system install --repo owner/repo --ref main\n  tdt admin system install --catalog example\nRequires a running game server and admin key. A breaking change stops for review. See tdt docs admin/systems."
    )]
    Install(InstallSystem),
    /// Check available versions without installing anything
    Updates,
    /// Apply a newer release from the installed repository and ref
    #[command(
        after_help = "Example: tdt admin system update example --json\nRuns without prompts. Replace a file installation with another install. See tdt docs admin/systems."
    )]
    Update {
        /// Installed ID from tdt admin system list
        system: String,
        /// Also allow a differing version, including a possible downgrade
        #[arg(long)]
        reinstall: bool,
        #[command(flatten)]
        review: ReleaseReview,
    },
    /// Stop offering a system for new rooms. Existing rooms keep working
    Retire {
        system: String,
        #[arg(long)]
        yes: bool,
    },
    /// Offer a retired system for new rooms again
    Restore { system: String },
}

#[derive(Args)]
#[command(group(clap::ArgGroup::new("source").required(true).args(["bundle", "repo", "catalog"])))]
pub struct InstallSystem {
    /// Local .devilsystem.zip to upload
    pub bundle: Option<PathBuf>,
    /// GitHub repository in owner/repo form
    #[arg(long, value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub repo: Option<String>,
    /// Branch, tag or commit for --repo (defaults to main)
    #[arg(long = "ref", value_name = "REF", requires = "repo", conflicts_with_all = ["bundle", "catalog"], value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub git_ref: Option<String>,
    /// ID from tdt admin system catalog
    #[arg(long, value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub catalog: Option<String>,
    #[command(flatten)]
    pub review: ReleaseReview,
}

#[derive(Args)]
pub struct ReleaseReview {
    /// Fingerprint from the refused command, after reviewing its release notes
    #[arg(long, value_name = "FINGERPRINT", value_parser = crate::systems::fingerprint)]
    pub acknowledge_breaking: Option<String>,
}
