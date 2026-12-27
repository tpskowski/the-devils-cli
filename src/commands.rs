use crate::{
    api::{Api, Error, Output, Result, clean, upload},
    args::*,
    config::Hosts,
};
use clap::ValueEnum;
use reqwest::blocking::multipart::Form;
use serde_json::{Value, json};
use std::io::{self, IsTerminal, Write};

pub fn run(cli: Cli) -> Result<Output> {
    if matches!(cli.cmd, Command::Setup) {
        return Ok(Output::new(SETUP, json!({"setup":SETUP})));
    }
    let hosts = Hosts::read()?;
    if let Command::Host(op) = cli.cmd {
        return hosts.manage(op);
    }
    let public = matches!(cli.cmd, Command::Status | Command::Docs { text: false, .. });
    let target = hosts.resolve(cli.host, !public)?;
    let mut api = Api::new(target.base.clone())?;
    api.view_private = cli.view_private;
    if let Command::Auth(op) = cli.cmd {
        return target.auth(op, api, cli.json);
    }
    if !public {
        api.key = Some(target.key()?);
    }
    match cli.cmd {
        Command::Status => {
            let s = api.get("/status")?;
            let initialized = s["initialized"]
                .as_bool()
                .ok_or_else(|| Error::new(6, "Expected TDT status. Check the game URL."))?;
            let systems = rows(&s, "systems")?
                .iter()
                .map(|v| json!({"id":v["id"],"name":v["name"]}))
                .collect::<Vec<_>>();
            let ready = if initialized {
                "ready"
            } else {
                "first-run setup required"
            };
            let keys = if s["cli"]["version"] == 1 && s["cli"]["systemInstall"] == true {
                "CLI v1 · system installs supported"
            } else if s["cli"]["version"] == 1 {
                "CLI v1"
            } else {
                "CLI support missing. Check the game URL or upgrade TDT."
            };
            let ids = systems
                .iter()
                .map(|s| field(s, "id"))
                .collect::<Vec<_>>()
                .join(", ");
            let gm = if s["cli"]["gm"] == true {
                " · GM commands supported"
            } else {
                ""
            };
            Ok(Output::new(
                format!(
                    "{} · {ready} · {keys}{gm}\nOffered systems: {}",
                    api.base,
                    if ids.is_empty() { "none" } else { &ids }
                ),
                json!({"host":api.base,"initialized":initialized,"cli":s["cli"],"systems":systems}),
            ))
        }
        Command::Docs { topic, open, text } => {
            let (guide, page) = topic.split_once('/').unwrap_or((&topic, "overview"));
            if !matches!(guide, "gm" | "admin" | "tables" | "player") || !valid_slug(page) {
                return Err(Error::usage("Use a guide or page such as gm/campaigns."));
            }
            if text {
                let guides = api.get("/help")?;
                let p = rows(&guides, "guides")?
                    .iter()
                    .find(|v| v["id"] == guide)
                    .and_then(|g| g["pages"].as_array())
                    .and_then(|pages| pages.iter().find(|v| v["slug"] == page))
                    .ok_or_else(|| {
                        Error::new(4, "Guide page unavailable. Try tdt docs gm --text.")
                    })?;
                Ok(Output::new(field(p, "markdown"), p.clone()))
            } else {
                let web = target.web_url.ok_or_else(|| Error::usage(
                    "TDT browser pages require a root URL. Set --web-url with tdt host add or use tdt docs <topic> --text."
                ))?;
                let url = format!("{web}/help/{topic}");
                if open {
                    open::that_detached(&url)
                        .map_err(|_| Error::new(1, format!("Open {url} in your browser.")))?;
                }
                Ok(Output::new(&url, json!({"url":url})))
            }
        }
        Command::Room(op) => room(&api, op, cli.json),
        Command::Campaign(op) => crate::campaign::run(&api, target.selector(), op, cli.json),
        Command::Library(op) => library(&api, op, cli.json),
        Command::Gm(op) => crate::gm::run(&api, target.web_url.as_deref(), op, cli.json),
        Command::Map(op) => display(&api, "map", op),
        Command::Scene(op) => display(&api, "scene", op),
        Command::Admin(Admin::System(op)) => system(&api, op, cli.json),
        _ => unreachable!(),
    }
}
pub fn valid_slug(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
pub fn field(v: &Value, key: &str) -> String {
    match &v[key] {
        Value::String(s) => s.clone(),
        Value::Null => "-".into(),
        other => other.to_string(),
    }
}
pub fn rows<'a>(v: &'a Value, key: &str) -> Result<&'a Vec<Value>> {
    v[key].as_array().ok_or_else(|| {
        Error::new(
            6,
            format!("Expected a TDT response containing {key}. Check the server version."),
        )
    })
}
pub fn choice(v: &impl ValueEnum) -> String {
    v.to_possible_value().unwrap().get_name().to_owned()
}
fn lines(rows: Vec<String>) -> String {
    if rows.is_empty() {
        "None.".into()
    } else {
        rows.join("\n")
    }
}
pub fn interactive(json_mode: bool) -> bool {
    !json_mode && io::stdin().is_terminal() && io::stderr().is_terminal()
}
pub fn confirm(api: &Api, question: &str, yes: bool, json_mode: bool) -> Result<bool> {
    if yes {
        return Ok(true);
    }
    if !interactive(json_mode) {
        return Err(Error::usage(
            "Confirmation required. Review the operation and pass --yes.",
        ));
    }
    let me = api.get("/me")?;
    eprint!(
        "{} · {}\n{} [y/N] ",
        api.base,
        clean(&field(&me["account"], "username")),
        clean(question)
    );
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}
fn summary(r: &Value) -> String {
    let role = r
        .get("role")
        .or_else(|| r.get("access"))
        .and_then(Value::as_str)
        .unwrap_or("gm");
    format!(
        "{}  {} · {} · {}{}",
        field(r, "id"),
        field(r, "name"),
        field(r, "system"),
        role,
        if r["archived"] == true {
            " · archived"
        } else {
            ""
        }
    )
}
fn room(api: &Api, op: Room, json_mode: bool) -> Result<Output> {
    match op {
        Room::List { configurable } => {
            let data = api.get(if configurable {
                "/room-config/rooms"
            } else {
                "/rooms"
            })?;
            Ok(Output::new(
                lines(rows(&data, "rooms")?.iter().map(summary).collect()),
                data,
            ))
        }
        Room::Show(ref t) | Room::Config(ref t) => {
            let config = matches!(op, Room::Config(_));
            let prefix = if config { "room-config" } else { "rooms" };
            let data = api.get(&format!("/{prefix}/{}", t.room))?;
            let r = &data["room"];
            let mut text = vec![
                summary(r),
                format!(
                    "Theme: {} · Wiki: {} · Calendar: {} · Music: {} · Map notation: {}",
                    field(r, "theme"),
                    field(r, "wikiEnabled"),
                    field(r, "calendarEnabled"),
                    field(r, "musicEnabled"),
                    field(r, "mapNotationEnabled")
                ),
            ];
            if config {
                for entry in rows(&data, "sections")? {
                    text.push(format!(
                        "{}  {}",
                        if entry["enabled"] == true {
                            "on "
                        } else {
                            "off"
                        },
                        field(entry, "label")
                    ));
                }
                if let Some(rules) = data["system"]["optionalRules"].as_array() {
                    for rule in rules {
                        let id = field(rule, "id");
                        let state = if rule["required"] == true {
                            "required"
                        } else if r["rules"][&id] == true {
                            "on"
                        } else {
                            "off"
                        };
                        text.push(format!("{state}  {} ({id})", field(rule, "label")));
                    }
                }
            } else {
                for entry in rows(&data, "members")? {
                    text.push(format!(
                        "{} · {}",
                        field(entry, "username"),
                        field(entry, "role")
                    ));
                }
            }
            Ok(Output::new(lines(text), data))
        }
        Room::Manage(op) => crate::gm::room(api, op, json_mode),
        Room::Set {
            target,
            theme,
            wiki,
            calendar,
            music,
            map_notation,
            rule,
            dice_3d,
            dice_theme,
            show_other_room_characters,
        } => {
            let mut patch = json!({});
            for (key, val) in [
                ("wikiEnabled", wiki),
                ("calendarEnabled", calendar),
                ("mapNotationEnabled", map_notation),
                ("musicEnabled", music),
                ("dice3dEnabled", dice_3d),
                ("showOtherRoomCharacters", show_other_room_characters),
            ] {
                if let Some(s) = val {
                    patch[key] = json!(matches!(s, Switch::On));
                }
            }
            if let Some(theme) = theme {
                patch["theme"] = json!(theme);
            }
            if let Some(theme) = dice_theme {
                patch["dice3dTheme"] = json!(theme);
            }
            for entry in rule {
                let (id, value) = entry
                    .split_once('=')
                    .filter(|(id, value)| !id.is_empty() && matches!(*value, "on" | "off"))
                    .ok_or_else(|| Error::usage("Use --rule ID=on or --rule ID=off."))?;
                if patch["rules"].get(id).is_some() {
                    return Err(Error::usage("Specify each rule once."));
                }
                patch["rules"][id] = json!(value == "on");
            }
            if patch == json!({}) {
                return Err(Error::usage("Select a setting. See tdt room set --help."));
            }
            api.patch(&format!("/rooms/{}", target.room), patch.clone())?;
            Ok(Output::new(
                format!("Room {} updated · {patch}", target.room),
                json!({"room":target.room,"changes":patch}),
            ))
        }
        Room::Create {
            name,
            system,
            from_campaign,
            yes,
        } => {
            let data = if let Some(zip) = from_campaign {
                let mut form = Form::new().part("campaign", upload(&zip, "application/zip")?);
                if let Some(id) = system {
                    form = form.text("system", id);
                }
                if !confirm(
                    api,
                    &format!(
                        "Create a new room from {} with its settings? There is no preview.",
                        zip.display()
                    ),
                    yes,
                    json_mode,
                )? {
                    return Ok(Output::message("Cancelled."));
                }
                api.send_form("/rooms/from-campaign", form)?
            } else {
                api.post("/rooms", json!({"name":name,"system":system}))?
            };
            let mut text = format!("Created room {}", summary(&data["room"]));
            if data.get("imported").is_some() {
                text.push_str(&format!(
                    "\n{}",
                    crate::campaign::tallies(&data["imported"])
                ));
            }
            Ok(Output::new(text, data))
        }
    }
}
fn library(api: &Api, op: Library, json_mode: bool) -> Result<Output> {
    match op {
        Library::Manage(op) => crate::gm::library(api, op, json_mode),
        Library::List(t) => {
            let data = api.get(&format!("/rooms/{}/media", t.room))?;
            let mut text = vec![format!(
                "Active map: {} · scene: {}",
                field(&data["map"], "id"),
                field(&data["scene"], "id")
            )];
            for item in rows(&data, "library")? {
                text.push(format!(
                    "{}  {}  {}  {}",
                    field(item, "id"),
                    field(item, "kind"),
                    if item["visible"] == true {
                        "visible"
                    } else {
                        "hidden"
                    },
                    item["displayName"]
                        .as_str()
                        .or_else(|| item["filename"].as_str())
                        .unwrap_or("-")
                ));
            }
            Ok(Output::new(lines(text), data))
        }
        Library::Upload { file, kind, target } => {
            let mime = if matches!(kind, Kind::Reference)
                && file
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("md"))
            {
                "text/markdown"
            } else {
                crate::api::image_mime(&file)?
            };
            let form = Form::new()
                .text("kind", choice(&kind))
                .part("file", upload(&file, mime)?);
            let data = api.send_form(&format!("/rooms/{}/media", target.room), form)?;
            Ok(Output::new(
                format!(
                    "Uploaded {} as #{} (hidden).",
                    file.display(),
                    field(&data["media"], "id")
                ),
                data,
            ))
        }
        Library::Reveal(ref a) | Library::Hide(ref a) => {
            let visible = matches!(op, Library::Reveal(_));
            api.patch(
                &format!("/rooms/{}/media/{}/visibility", a.target.room, a.id),
                json!({"visible":visible}),
            )?;
            Ok(Output::new(
                format!(
                    "Asset {} is now {}.",
                    a.id,
                    if visible { "visible" } else { "hidden" }
                ),
                json!({"room":a.target.room,"id":a.id,"visible":visible}),
            ))
        }
    }
}
fn display(api: &Api, kind: &str, op: Display) -> Result<Output> {
    let (room, id) = match op {
        Display::Show(a) => (a.target.room, Some(a.id)),
        Display::Clear(t) => (t.room, None),
    };
    api.patch(&format!("/rooms/{room}/{kind}"), json!({"mediaId":id}))?;
    let message = match id {
        Some(id) => format!("Showing {kind} {id} to players in room {room}."),
        None => format!("Cleared {kind} in room {room}. Library visibility is unchanged."),
    };
    Ok(Output::new(
        message,
        json!({"room":room,"kind":kind,"mediaId":id}),
    ))
}
fn system(api: &Api, op: System, json_mode: bool) -> Result<Output> {
    match op {
        System::Catalog => crate::systems::catalog(api),
        System::Install(options) => crate::systems::install(api, options),
        System::Update {
            system,
            reinstall,
            review,
        } => crate::systems::update(api, &system, reinstall, review),
        System::List | System::Updates => {
            let updates = matches!(op, System::Updates);
            let data = api.get(if updates {
                "/admin/systems/updates"
            } else {
                "/admin/systems"
            })?;
            let text = rows(&data, "systems")?
                .iter()
                .map(|s| {
                    if updates {
                        format!(
                            "{} · {} → {} · {} {}",
                            field(s, "id"),
                            field(s, "installedVersion"),
                            field(s, "availableVersion"),
                            field(s, "state"),
                            s["reason"].as_str().unwrap_or("")
                        )
                    } else {
                        format!(
                            "{} · {} · {} · {} rooms · {}",
                            field(s, "id"),
                            field(s, "name"),
                            field(s, "version"),
                            field(s, "rooms"),
                            if s["retired"] == true {
                                "retired"
                            } else if s["loaded"] == false {
                                "unavailable"
                            } else {
                                "offered"
                            }
                        )
                    }
                })
                .collect();
            Ok(Output::new(lines(text), data))
        }
        System::Retire { ref system, .. } | System::Restore { ref system } => {
            if !valid_slug(system) {
                return Err(Error::usage("Use a system ID from tdt admin system list."));
            }
            let action = if let System::Retire { yes, .. } = op {
                if !yes {
                    let data = api.get("/admin/systems")?;
                    let s = rows(&data, "systems")?
                        .iter()
                        .find(|s| s["id"] == *system)
                        .ok_or_else(|| Error::new(4, "System not found."))?;
                    if !confirm(
                        api,
                        &format!(
                            "Retire {} ({system}) for new rooms? Existing rooms keep working.",
                            field(s, "name")
                        ),
                        false,
                        json_mode,
                    )? {
                        return Ok(Output::message("Cancelled."));
                    }
                }
                "retire"
            } else {
                "restore"
            };
            let data = api.post(&format!("/admin/systems/{system}/{action}"), json!({}))?;
            Ok(Output::new(format!("{system} {action}d."), data))
        }
    }
}
