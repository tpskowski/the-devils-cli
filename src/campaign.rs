use crate::{
    api::{Api, Error, Output, Result, clean, upload},
    args::{ApplyOptions, Campaign},
    commands::{choice, confirm, field, interactive, rows},
};
use reqwest::blocking::multipart::Form;
use serde_json::{Value, json};

fn stage_path(room: u64, id: &str) -> Result<String> {
    if id.len() != 36
        || !id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit() && !b.is_ascii_uppercase()
            }
        })
    {
        return Err(Error::usage(
            "Use a stage ID from tdt campaign import --preview.",
        ));
    }
    Ok(format!("/rooms/{room}/campaign/{id}"))
}
fn preview_text(data: &Value) -> Result<String> {
    let mut out = vec![format!(
        "{} {} · {} · {} match",
        field(&data["campaign"], "name"),
        field(&data["campaign"], "version"),
        field(&data["campaign"], "system"),
        field(data, "systemMatch")
    )];
    if let Some(date) = data["previous"]["importedAt"].as_str() {
        out.push(format!(
            "Last imported {date}. Previously imported material can be updated."
        ));
    }
    for k in rows(data, "kinds")? {
        out.push(format!(
            "{}: {} new, {} conflicts, {} preserved",
            field(k, "kind"),
            field(k, "new"),
            field(k, "conflict"),
            k["preserved"].as_u64().unwrap_or(0)
        ));
    }
    if !data["wiki"].is_null() {
        out.push(format!(
            "Wiki: {} pages, {} folders",
            field(&data["wiki"], "pages"),
            field(&data["wiki"], "folders")
        ));
    }
    let bytes = &data["bytes"];
    out.push(format!(
        "Storage: {} bytes needed, {} available",
        field(bytes, "incoming"),
        field(bytes, "remaining")
    ));
    if !data["rules"].is_null() {
        let rules = &data["rules"];
        out.push(format!(
            "Required rules: {} · books {} · choices {} · modes {}",
            field(rules, "base"),
            field(rules, "books"),
            field(rules, "resolutions"),
            field(rules, "modes")
        ));
        for v in rows(rules, "additions")? {
            out.push(format!("Permanently enables {v}"));
        }
    }
    for k in ["guessed", "warnings"] {
        for v in rows(data, k)? {
            out.push(format!("Warning: {}", v.as_str().unwrap_or("-")));
        }
    }
    Ok(out.join("\n"))
}

pub fn tallies(data: &Value) -> String {
    let mut out = vec![];
    if let Some(obj) = data.as_object() {
        for (k, v) in obj {
            if v.get("added").is_some() {
                out.push(format!(
                    "{k}: {} added, {} replaced, {} unchanged, {} skipped",
                    field(v, "added"),
                    field(v, "replaced"),
                    field(v, "unchanged"),
                    field(v, "skipped")
                ));
            }
        }
    }
    for k in ["skipped", "room"] {
        if let Some(list) = data[k].as_array() {
            for item in list {
                out.push(format!("{k}: {}", item.as_str().unwrap_or("-")));
            }
        }
    }
    out.join("\n")
}

// Keep a named connection named. A raw URL has a separate saved credential.
fn host_argument(host: &str) -> String {
    if host
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || b"-_.:/".contains(&c))
    {
        return host.to_owned();
    }
    let quote = if cfg!(windows) { "''" } else { "'\\''" };
    format!("'{}'", host.replace('\'', quote))
}

pub fn run(api: &Api, host: &str, op: Campaign, json_mode: bool) -> Result<Output> {
    let (data, apply, preview, room) = match op {
        Campaign::Export { target, out, force } => {
            if !json_mode {
                eprintln!("Export can include private Wiki pages. Keep the file private.");
            }
            let bytes = api.export(target.room, &out, force)?;
            return Ok(Output::new(
                format!("Exported {bytes} bytes to {}", out.display()),
                json!({"room":target.room,"file":out,"bytes":bytes,"mayContainPrivateWiki":true}),
            ));
        }
        Campaign::Discard { target, stage } => {
            api.delete(&stage_path(target.room, &stage)?)?;
            return Ok(Output::message("Discarded stage. Room unchanged."));
        }
        Campaign::Import {
            zip,
            preview,
            apply,
        } => {
            if !preview && !apply.yes && !interactive(json_mode) {
                return Err(Error::usage(
                    "Use --preview to stage only or --yes to apply without prompting.",
                ));
            }
            let id = apply.target.room;
            let room = api.get(&format!("/room-config/{id}"))?;
            let form = Form::new().part("campaign", upload(&zip, "application/zip")?);
            let data = api.send_form(&format!("/rooms/{id}/campaign/stage"), form)?;
            (data, apply, preview, room)
        }
        Campaign::Apply { stage, apply } => {
            let id = apply.target.room;
            let path = stage_path(id, &stage)?;
            let room = api.get(&format!("/room-config/{id}"))?;
            (api.get(&path)?, apply, false, room)
        }
    };
    apply_stage(api, host, apply, preview, json_mode, data, room)
}
fn apply_stage(
    api: &Api,
    host: &str,
    opts: ApplyOptions,
    preview: bool,
    json_mode: bool,
    data: Value,
    room: Value,
) -> Result<Output> {
    let id = opts.target.room;
    let name = field(&room["room"], "name");
    let token = data["token"]
        .as_str()
        .ok_or_else(|| Error::new(6, "Missing stage ID."))?
        .to_owned();
    let path = stage_path(id, &token)?;
    let policy = choice(&opts.policy);
    let mut destination = format!("{token} --host {} --room {id}", host_argument(host));
    if api.view_private {
        destination.push_str(" --view-private");
    }
    // Never carry --yes over to a retry. The stage or room may have changed.
    let mut resume = format!("tdt campaign apply {destination} --policy {policy}");
    if opts.take_room_settings {
        resume.push_str(" --take-room-settings");
    }
    let discard = format!("tdt campaign discard {destination}");
    let mut data = data;
    if let Some(actual) = data["bytes"]["byPolicy"][&policy].as_u64() {
        data["bytes"]["incoming"] = json!(actual);
    }
    let summary = format!("{} · {name} ({id})\n{}", api.base, preview_text(&data)?);
    let mut blocked = data["rules"]["error"]
        .as_str()
        .or_else(|| data["assetProfileError"].as_str());
    if let (Some(needed), Some(available)) = (
        data["bytes"]["incoming"].as_u64(),
        data["bytes"]["remaining"].as_u64(),
    ) && needed > available
    {
        blocked = Some("Not enough space. See tdt docs gm/campaigns.");
    }
    if preview {
        let reason = blocked
            .map(|s| format!("\nBlocked: {s}"))
            .unwrap_or_default();
        return Ok(Output::new(
            format!("{summary}{reason}\nRoom unchanged. On this host:\n  {resume}\n  {discard}"),
            json!({"host":api.base,"room":id,"stage":token,"blocked":blocked,"preview":data,
                   "applyCommand":resume,"discardCommand":discard}),
        ));
    }
    if let Some(reason) = blocked {
        return Err(Error::new(
            5,
            format!("{summary}\n{reason}\nStage retained. {resume}\n{discard}"),
        ));
    }
    if !json_mode {
        eprintln!(
            "{}",
            clean(&format!(
                "{summary}\nConflicts: {policy}. {}",
                if opts.take_room_settings {
                    "Take room settings, calendar and shared group sheet."
                } else {
                    "Keep room settings."
                }
            ))
        );
    }
    if !confirm(
        api,
        &format!("Apply to {name} ({id})?"),
        opts.yes,
        json_mode,
    )? {
        api.delete(&path)?;
        return Ok(Output::message(
            "Cancelled and discarded stage. Room unchanged.",
        ));
    }
    let result = api
        .post(
            &format!("{path}/apply"),
            json!({"policy":policy,"takeRoomSettings":opts.take_room_settings}),
        )
        .map_err(|e| {
            Error::new(
                e.code,
                format!(
                    "{} Check room {id} before retrying. If the stage is still available: {resume}",
                    e.message
                ),
            )
        })?;
    Ok(Output::new(
        format!(
            "Imported {} into {name} ({id})\n{}",
            field(&result, "campaign"),
            tallies(&result)
        ),
        result,
    ))
}
