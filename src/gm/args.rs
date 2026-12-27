use crate::args::{Asset, Kind, Switch, Target, positive};
use clap::{Args, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum ManageRoom {
    /// Review available books, modules and their current revision
    Books(Target),
    /// Apply a JSON book configuration with configuration and revision
    SetBooks {
        #[command(flatten)]
        target: Target,
        file: PathBuf,
        /// Approve removal of modules and their associated content
        #[arg(long)]
        confirm_removal: bool,
    },
    /// Archive a room after reviewing its affected character count
    Archive {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        yes: bool,
    },
    /// Restore an archived room
    Restore(Target),
}

#[derive(Subcommand)]
pub enum ManageLibrary {
    /// Change an asset's display name
    Rename {
        #[command(flatten)]
        asset: Asset,
        name: String,
    },
    /// Refile assets or change visibility in bulk
    Set {
        #[command(flatten)]
        target: Target,
        #[arg(required=true, value_parser=positive)]
        ids: Vec<u64>,
        #[arg(long)]
        kind: Option<Kind>,
        #[arg(long)]
        visible: Option<Switch>,
        /// Allow removing map annotations when changing kind
        #[arg(long, requires = "kind")]
        discard_map_notations: bool,
    },
    /// Permanently delete one or more Library assets
    Delete {
        #[command(flatten)]
        target: Target,
        #[arg(required=true, value_parser=positive)]
        ids: Vec<u64>,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum Gm {
    /// Invite players and manage membership
    Player(Scoped<Player>),
    /// Prepare, edit and assign character sheets
    Character(Scoped<Character>),
    /// Manage the cast and browse or copy the bestiary
    Npc(Scoped<Npc>),
    /// Run encounters, zones, initiative and combatants
    Encounter(Scoped<Encounter>),
    /// Show or change the game clock and events
    Calendar(Scoped<Calendar>),
    /// Manage Markdown pages, folders and map legends
    Wiki(Scoped<Wiki>),
    /// Upload tracks and control shared playback
    Music(Scoped<Music>),
    /// Manage ordered playlists
    Playlist(Scoped<Playlist>),
    /// Manage the room's gear and weapons
    Item(Scoped<Item>),
    /// View and edit the party's shared sheet
    Group(Scoped<Group>),
    /// Manage hirelings
    Hireling(Scoped<IllustratedRecord>),
    /// Manage group assets such as starships
    Asset(Scoped<IllustratedRecord>),
    /// Manage group obligations
    Obligation(Scoped<Record>),
    /// Read or replace tags on room records
    Tag(Scoped<Tag>),
    /// Manage map annotations
    Notation(Scoped<Notation>),
    /// Roll dice in a room, e.g. tdt roll 2d6+3 --private --room 12
    Roll(Roll),
    /// Browse and roll random tables
    Table(Scoped<Table>),
}

// Global within each command family so --room can follow the leaf command.
// Clap disallows required globals. Validate it before issuing any request.
#[derive(Args)]
pub struct Scoped<T: Subcommand> {
    /// Required numeric room ID. Use tdt room list
    #[arg(long,global=true,value_parser=positive)]
    pub room: Option<u64>,
    #[command(subcommand)]
    pub op: T,
}

#[derive(Args)]
pub struct Id {
    #[arg(value_parser=positive)]
    pub id: u64,
}
#[derive(Args)]
pub struct Remove {
    #[arg(value_parser=positive)]
    pub id: u64,
    /// Confirm without prompting
    #[arg(long)]
    pub yes: bool,
}
#[derive(Args)]
pub struct Input {
    /// JSON object file or - for stdin
    pub file: PathBuf,
}
#[derive(Args)]
pub struct Edit {
    #[arg(value_parser=positive)]
    pub id: u64,
    /// JSON object file or - for stdin
    pub file: PathBuf,
}

#[derive(Subcommand)]
pub enum Player {
    /// List current members and account IDs
    List,
    /// List accounts that can join
    Candidates,
    /// Reserve a username and return a secret single-use invitation link
    Invite { username: String },
    /// List invitations and their status
    Invitations,
    /// Revoke a pending invitation by invitation ID
    Revoke(Remove),
    /// Seat an existing account by account ID
    Add(Id),
    /// Remove a player membership by account ID
    Remove(Remove),
}

#[derive(Subcommand)]
pub enum Character {
    #[command(flatten)]
    Portrait(Portrait),
    /// List sheets, available choices and system definitions
    List,
    /// Inspect a single sheet
    Show(Id),
    /// Create from JSON with name and optional sheet. Defaults to unassigned
    Create(Input),
    /// Change name, rule context or the entire sheet. For partial edits use fields
    Update(Edit),
    /// Set existing sheet fields from JSON, preserving unrelated values
    Fields(Edit),
    /// Give a character and linked sheets to a player in this room
    Assign {
        #[arg(value_parser=positive)]
        id: u64,
        #[arg(value_parser=positive)]
        account_id: u64,
    },
    /// Return the character and linked sheets to the room pool
    Unassign(Id),
    /// Permanently delete a sheet
    Delete(Remove),
}

#[derive(Subcommand)]
pub enum Npc {
    /// Copy to another room you GM on the same system
    CopyTo {
        #[arg(value_parser=positive)]
        id: u64,
        #[arg(long,value_parser=positive)]
        to_room: u64,
    },
    /// Show custom NPCs
    List,
    /// Read one custom NPC
    Show(Id),
    /// List available system entries
    #[command(visible_alias = "bestiary")]
    Catalog,
    /// List copies spawned in encounters
    Spawned,
    /// Copy a bestiary entry by name or --id
    FromCatalog {
        #[arg(required_unless_present = "id", conflicts_with = "id")]
        name: Option<String>,
        #[arg(long)]
        id: Option<String>,
    },
    /// Save a template override with name, notes and statblock
    Template {
        key: String,
        file: PathBuf,
    },
    /// Create an NPC from name, optional notes and statblock
    Create(Input),
    /// Provide name and notes, optionally statblock or portrait
    Update(Edit),
    Clone(Id),
    Reveal(Id),
    Hide(Id),
    Delete(Remove),
}

#[derive(Subcommand)]
pub enum Encounter {
    List,
    Show(Id),
    /// Create from a name or a JSON definition
    Create {
        #[arg(required_unless_present = "file", conflicts_with = "file")]
        name: Option<String>,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Change the name, notes, map, display or initiative settings
    Update(Edit),
    Delete(Remove),
    Activate {
        #[arg(value_parser=positive)]
        id: u64,
        /// Allow replacing a different active encounter
        #[arg(long)]
        yes: bool,
    },
    Deactivate(Id),
    /// Add a combatant from JSON with kind and npcId, characterId or hirelingId
    Add(Edit),
    /// Edit a combatant's HP, conditions, initiative, zone or position
    Combatant(ChildEdit),
    /// Remove a combatant
    Remove(ChildRemove),
    /// Roll initiative using this system's rules
    Initiative(Id),
    /// Set a side's initiative (JSON with initiative)
    Side {
        #[arg(value_parser=positive)]
        id: u64,
        side: String,
        file: PathBuf,
    },
    /// Record opening save results
    OpeningSaves(Edit),
    ClearSaves(Id),
    /// Advance a DCC round only if the current round matches
    NextRound {
        #[arg(value_parser=positive)]
        id: u64,
        #[arg(value_parser=positive)]
        expected_round: u64,
    },
    /// Manage a Core reaction turn
    Reaction(Edit),
    /// Apply a system card action
    Cards(Edit),
    AddZone {
        #[arg(value_parser=positive)]
        id: u64,
        name: String,
    },
    /// Rename or reorder one zone
    Zone(ChildEdit),
    /// Supply the complete order array
    OrderZones(Edit),
    RemoveZone(ChildRemove),
}
#[derive(Args)]
pub struct ChildEdit {
    #[arg(value_parser=positive)]
    pub encounter: u64,
    #[arg(value_parser=positive)]
    pub id: u64,
    /// JSON object file or - for stdin
    pub file: PathBuf,
}
#[derive(Args)]
pub struct ChildRemove {
    #[arg(value_parser=positive)]
    pub encounter: u64,
    #[command(flatten)]
    pub remove: Remove,
}

#[derive(Subcommand)]
pub enum Calendar {
    Show,
    /// Advance one segment, Ns segments or Nd days. Examples: 2s, 3d
    Advance {
        #[arg(default_value = "1s")]
        amount: String,
    },
    /// Set year, month, day and segment from JSON (zero-based month and segment)
    SetTime(Input),
    /// Add an event with name, year, month, day and optional hidden
    Event(Input),
    /// Save a full calendar including its last-read revision
    Update(Input),
}

#[derive(Subcommand)]
pub enum Wiki {
    List,
    Search {
        query: String,
    },
    Show {
        slug: String,
    },
    /// Create a private Markdown page or update --slug at --revision
    Push {
        /// Markdown file or - for stdin
        file: PathBuf,
        #[arg(long, requires = "revision")]
        slug: Option<String>,
        #[arg(long, requires = "slug")]
        revision: Option<u64>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long,value_parser=positive)]
        folder: Option<u64>,
    },
    /// Update page fields from JSON including revision
    Update {
        slug: String,
        file: PathBuf,
    },
    Share {
        slug: String,
    },
    Unshare {
        slug: String,
    },
    Delete {
        slug: String,
        #[arg(long)]
        yes: bool,
    },
    /// Bind a map to a page, or use --clear to unbind
    Legend {
        #[arg(value_parser=positive)]
        map: u64,
        #[arg(required_unless_present = "clear", conflicts_with = "clear")]
        slug: Option<String>,
        #[arg(long)]
        clear: bool,
    },
    /// Import a Markdown reference by media ID
    FromReference(Id),
    FolderCreate {
        name: String,
        #[arg(long,value_parser=positive)]
        parent: Option<u64>,
    },
    FolderUpdate(Edit),
    FolderDelete(Remove),
}

#[derive(Subcommand)]
pub enum Music {
    /// Show tracks, playlists and current playback
    List,
    /// Upload an MP3
    Upload {
        file: PathBuf,
    },
    /// Play an exact track title, filename or playlist name, or select by ID
    Play {
        #[arg(required_unless_present_any=["track","playlist"], conflicts_with_all=["track","playlist"])]
        name: Option<String>,
        #[arg(long,value_parser=positive,conflicts_with="playlist")]
        track: Option<u64>,
        #[arg(long,value_parser=positive)]
        playlist: Option<u64>,
    },
    Pause,
    Resume,
    Stop,
    /// Set trackId, playing, position and optional playlistId, repeat, shuffle
    Playback(Input),
    /// Edit artist, title, album and trackNo
    Tags(Edit),
    Delete(Remove),
}

#[derive(Subcommand)]
pub enum Playlist {
    List,
    Create {
        name: String,
    },
    /// Change name or replace the ordered trackIds array
    Update(Edit),
    Delete(Remove),
}
#[derive(Subcommand)]
pub enum Item {
    /// Copy one or more room entries to another room you GM
    CopyTo {
        #[arg(required = true)]
        ids: Vec<String>,
        /// Overwrite matching room items at the destination
        #[arg(long)]
        replace: bool,
        #[arg(long,value_parser=positive)]
        to_room: u64,
    },
    List,
    /// Create gear with listKey, name and optional spec, detail, cost, category
    Create(Input),
    /// Replace a room entry. Supply listKey and name
    Update {
        id: String,
        file: PathBuf,
    },
    /// Copy a system entry into the room and retire the original
    #[command(visible_alias = "customize")]
    Customise {
        id: String,
    },
    Retire {
        id: String,
    },
    Restore {
        id: String,
    },
    Delete {
        id: String,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum Group {
    Show,
    /// Update state, optionally checking revision
    Update(Input),
    /// Reorder a collection with kind and ids
    Order(Input),
}
#[derive(Subcommand)]
pub enum IllustratedRecord {
    #[command(flatten)]
    Record(Record),
    #[command(flatten)]
    Portrait(Portrait),
}
#[derive(Subcommand)]
pub enum Portrait {
    /// Upload a PNG, JPEG or WebP portrait
    Portrait {
        #[arg(value_parser=positive)]
        id: u64,
        file: PathBuf,
    },
    /// Delete the current portrait
    ClearPortrait(Remove),
}
#[derive(Subcommand)]
pub enum Record {
    List,
    Show(Id),
    Create(Input),
    /// Change record fields, optionally checking revision
    Update(Edit),
    Delete(Remove),
}

#[derive(Subcommand)]
pub enum Tag {
    List,
    /// Replace all tags. Use scene for any Library asset
    Set {
        subject: Subject,
        #[arg(value_parser=positive)]
        id: u64,
        #[arg(required = true)]
        tags: Vec<String>,
    },
    Clear {
        subject: Subject,
        #[arg(value_parser=positive)]
        id: u64,
    },
}
#[derive(Clone, ValueEnum)]
pub enum Subject {
    Character,
    Npc,
    Hireling,
    Scene,
}

#[derive(Subcommand)]
pub enum Notation {
    List(Id),
    /// Add a notation to a map from JSON
    Add(Edit),
    Undo(Id),
    Remove {
        #[arg(value_parser=positive)]
        map: u64,
        #[command(flatten)]
        remove: Remove,
    },
    /// Erase all annotations for this map
    Clear(Remove),
}

#[derive(Args)]
pub struct Roll {
    #[command(flatten)]
    pub target: Target,
    #[arg(required_unless_present_any=["file","history"],conflicts_with_all=["file","history"])]
    pub expression: Option<String>,
    /// Use a system-specific roll JSON object
    #[arg(long, conflicts_with = "history")]
    pub file: Option<PathBuf>,
    /// List the latest GM rolls
    #[arg(long)]
    pub history: bool,
    /// Hide the result
    #[arg(long,conflicts_with_all=["invisible","history"])]
    pub private: bool,
    /// Hide the roll itself
    #[arg(long, conflicts_with = "history")]
    pub invisible: bool,
}

#[derive(Subcommand)]
pub enum Table {
    /// Browse sets and table IDs
    List,
    Show {
        set: String,
        table: String,
    },
    Roll {
        set: String,
        table: String,
        #[arg(long, allow_negative_numbers = true, default_value_t = 0)]
        modifier: i32,
        /// Reveal shares the result with players
        #[arg(long, value_enum, default_value = "public")]
        visibility: Visibility,
    },
}
#[derive(Clone, ValueEnum)]
pub enum Visibility {
    Public,
    Private,
    Invisible,
    Reveal,
}
