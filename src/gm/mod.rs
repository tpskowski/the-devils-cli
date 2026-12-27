mod args;
mod output;
mod play;
mod prepare;

use crate::{
    api::{Api, Error, Output, Result, upload},
    args::{Switch, positive},
    commands::{choice, confirm, field, rows},
};
use args::*;
pub use args::{Gm, ManageLibrary, ManageRoom};
use clap::Subcommand;
use reqwest::{Method, blocking::multipart::Form};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read},
    path::Path,
};

fn read(path: &Path) -> Result<String> {
    let mut text = String::new();
    if path == Path::new("-") {
        io::stdin().read_to_string(&mut text)?;
    } else {
        text = fs::read_to_string(path)
            .map_err(|e| Error::new(1, format!("Cannot read {}: {e}", path.display())))?;
    }
    Ok(text
        .strip_prefix('\u{feff}')
        .map(str::to_owned)
        .unwrap_or(text))
}

fn object(path: &Path) -> Result<Value> {
    let value: Value = serde_json::from_str(&read(path)?)
        .map_err(|e| Error::usage(format!("Invalid JSON in {}: {e}", path.display())))?;
    if !value.is_object() {
        return Err(Error::usage("Expected one JSON object."));
    }
    Ok(value)
}

// A system may use punctuation or Unicode in IDs. Encode each raw ID once
// and reject the two dot segments that URL parsers would normalize away.
fn encoded(text: &str) -> String {
    let mut result = String::new();
    for c in text.bytes() {
        if c.is_ascii_alphanumeric() || b"._-:~".contains(&c) {
            result.push(c as char);
        } else {
            result.push_str(&format!("%{c:02X}"));
        }
    }
    result
}
fn segment(id: &str) -> Result<String> {
    if matches!(id, "" | "." | "..") {
        return Err(Error::usage("Expected a resource ID."));
    }
    Ok(encoded(id))
}

fn find(data: &Value, collection: &str, id: u64, key: &str) -> Result<Value> {
    let row = rows(data, collection)?
        .iter()
        .find(|row| row["id"] == id)
        .ok_or_else(|| Error::new(4, format!("No {key} with ID {id} in this room.")))?;
    Ok(json!({(key):row}))
}

struct RoomApi<'a> {
    api: &'a Api,
    room: u64,
    json_mode: bool,
}

impl RoomApi<'_> {
    fn path(&self, suffix: &str) -> String {
        format!("/rooms/{}{}", self.room, suffix)
    }
    fn get(&self, suffix: &str) -> Result<Value> {
        self.api.get(&self.path(suffix))
    }
    fn send(&self, method: Method, suffix: &str, body: Option<Value>) -> Result<Value> {
        let data = self.api.send_json(method, &self.path(suffix), body)?;
        Ok(if data.is_null() {
            json!({"ok":true,"room":self.room})
        } else {
            data
        })
    }
    fn post(&self, suffix: &str, body: Value) -> Result<Value> {
        self.send(Method::POST, suffix, Some(body))
    }
    fn patch(&self, suffix: &str, body: Value) -> Result<Value> {
        self.send(Method::PATCH, suffix, Some(body))
    }
    fn put(&self, suffix: &str, body: Value) -> Result<Value> {
        self.send(Method::PUT, suffix, Some(body))
    }
    fn remove(&self, collection: &str, remove: Remove) -> Result<Value> {
        self.delete(&format!("{collection}/{}", remove.id), remove.yes)
    }
    fn delete(&self, suffix: &str, yes: bool) -> Result<Value> {
        self.confirm_delete(suffix, yes, None)
    }
    fn confirm_delete(&self, suffix: &str, yes: bool, body: Option<Value>) -> Result<Value> {
        if !confirm(
            self.api,
            &format!("Remove {suffix} from room {}?", self.room),
            yes,
            self.json_mode,
        )? {
            return Ok(json!({"cancelled":true}));
        }
        self.send(Method::DELETE, suffix, body)
    }
}

fn render(data: Value, json_mode: bool) -> Output {
    let text = if json_mode {
        String::new()
    } else {
        output::summary(&data)
    };
    Output::new(text, data)
}

fn scoped<T: Subcommand>(
    api: &Api,
    json_mode: bool,
    cmd: Scoped<T>,
    run: impl FnOnce(&RoomApi, T) -> Result<Value>,
) -> Result<Value> {
    // Clap propagates only the last global value across subcommand levels.
    if std::env::args_os()
        .skip(1)
        .take_while(|a| a != "--")
        .filter(|a| a == "--room" || a.as_encoded_bytes().starts_with(b"--room="))
        .nth(1)
        .is_some()
    {
        return Err(Error::usage("Specify --room only once."));
    }
    let room = cmd
        .room
        .ok_or_else(|| Error::usage("Specify --room with a numeric room ID."))?;
    run(
        &RoomApi {
            api,
            room,
            json_mode,
        },
        cmd.op,
    )
}

pub fn run(api: &Api, web: Option<&str>, op: Gm, json_mode: bool) -> Result<Output> {
    let data = match op {
        Gm::Player(c) => scoped(api, json_mode, c, |r, op| prepare::player(r, web, op)),
        Gm::Character(c) => scoped(api, json_mode, c, prepare::character),
        Gm::Npc(c) => scoped(api, json_mode, c, prepare::npc),
        Gm::Encounter(c) => scoped(api, json_mode, c, play::encounter),
        Gm::Calendar(c) => scoped(api, json_mode, c, play::calendar),
        Gm::Wiki(c) => scoped(api, json_mode, c, prepare::wiki),
        Gm::Music(c) => scoped(api, json_mode, c, play::music),
        Gm::Playlist(c) => scoped(api, json_mode, c, play::playlist),
        Gm::Item(c) => scoped(api, json_mode, c, prepare::item),
        Gm::Group(c) => scoped(api, json_mode, c, prepare::group),
        Gm::Hireling(c) => scoped(api, json_mode, c, |r, op| {
            prepare::illustrated(r, "hireling", op)
        }),
        Gm::Asset(c) => scoped(api, json_mode, c, |r, op| {
            prepare::illustrated(r, "asset", op)
        }),
        Gm::Obligation(c) => scoped(api, json_mode, c, |r, op| {
            prepare::record(r, "obligation", op)
        }),
        Gm::Tag(c) => scoped(api, json_mode, c, prepare::tag),
        Gm::Notation(c) => scoped(api, json_mode, c, play::notation),
        Gm::Roll(op) => play::roll(
            &RoomApi {
                api,
                room: op.target.room,
                json_mode,
            },
            op,
        ),
        Gm::Table(c) => scoped(api, json_mode, c, play::table),
    }?;
    Ok(render(data, json_mode))
}

pub fn room(api: &Api, op: ManageRoom, json_mode: bool) -> Result<Output> {
    let data = match op {
        ManageRoom::Books(t) => api.get(&format!("/rooms/{}/system-configuration", t.room))?,
        ManageRoom::SetBooks {
            target,
            file,
            confirm_removal,
        } => {
            let mut body = object(&file)?;
            // A file cannot supply the destructive confirmation by itself.
            body["confirmRemoval"] = json!(confirm_removal);
            api.send_json(
                Method::PATCH,
                &format!("/rooms/{}/system-configuration", target.room),
                Some(body),
            )?
        }
        ManageRoom::Archive { target, yes } => {
            let room = target.room;
            let path = format!("/rooms/{room}");
            let data = api.get(&path)?;
            let count = data["room"]["affectedCharacterCount"]
                .as_u64()
                .ok_or_else(|| {
                    Error::new(
                        4,
                        "A room GM must review the character count before archiving.",
                    )
                })?;
            if !confirm(
                api,
                &format!(
                    "Archive {} ({room}), affecting {count} characters?",
                    field(&data["room"], "name")
                ),
                yes,
                json_mode,
            )? {
                return Ok(Output::message("Cancelled."));
            }
            api.patch(
                &path,
                json!({"archived":true,"expectedCharacterCount":count}),
            )?;
            json!({"room":room,"archived":true})
        }
        ManageRoom::Restore(t) => {
            api.patch(&format!("/rooms/{}", t.room), json!({"archived":false}))?;
            json!({"room":t.room,"archived":false})
        }
    };
    Ok(render(data, json_mode))
}

pub fn library(api: &Api, op: ManageLibrary, json_mode: bool) -> Result<Output> {
    let data = match op {
        ManageLibrary::Rename { asset, name } => api.send_json(
            Method::PATCH,
            &format!("/rooms/{}/media/{}", asset.target.room, asset.id),
            Some(json!({"displayName":name})),
        )?,
        ManageLibrary::Set {
            target,
            ids,
            kind,
            visible,
            discard_map_notations,
        } => {
            let room = target.room;
            let mut body = json!({"ids":ids});
            if kind.is_none() && visible.is_none() {
                return Err(Error::usage("Select --kind or --visible."));
            }
            if let Some(kind) = kind {
                body["category"] = json!(choice(&kind));
                body["discardMapNotations"] = json!(discard_map_notations);
            }
            if let Some(visible) = visible {
                body["visible"] = json!(matches!(visible, Switch::On));
            }
            api.patch(&format!("/rooms/{room}/media/bulk"), body.clone())?;
            json!({"room":room,"changes":body})
        }
        ManageLibrary::Delete { target, ids, yes } => {
            let room = target.room;
            if !confirm(
                api,
                &format!("Delete assets {ids:?} from room {room}?"),
                yes,
                json_mode,
            )? {
                return Ok(Output::message("Cancelled."));
            }
            api.post(
                &format!("/rooms/{room}/media/bulk-delete"),
                json!({"ids":ids}),
            )?
        }
    };
    Ok(render(data, json_mode))
}
