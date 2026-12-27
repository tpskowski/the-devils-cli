use crate::{
    api::{Api, Error, Output, Result, upload},
    args::{InstallSystem, ReleaseReview},
    commands::{field, rows, valid_slug},
};
use reqwest::blocking::multipart::Form;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub fn fingerprint(value: &str) -> std::result::Result<String, String> {
    if value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        Ok(value.into())
    } else {
        Err("Use the full 64-character fingerprint from the breaking release review.".into())
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakingChange {
    system_id: String,
    system_name: String,
    from_version: String,
    to_version: String,
    notes: Vec<String>,
    fingerprint: String,
}

impl BreakingChange {
    pub fn parse(data: &Value, key: Option<&str>) -> Result<Self> {
        let invalid = || {
            Error::new(
                6,
                "Missing or invalid breaking release details. Review the release in TDT.",
            )
        };
        let mut change: Self = serde_json::from_value(data.clone()).map_err(|_| invalid())?;
        if !valid_slug(&change.system_id)
            || change.notes.is_empty()
            || change.notes.iter().any(|n| n.trim().is_empty())
            || fingerprint(&change.fingerprint).is_err()
        {
            return Err(invalid());
        }
        if let Some(secret) = key {
            for text in [
                &mut change.system_name,
                &mut change.from_version,
                &mut change.to_version,
            ]
            .into_iter()
            .chain(&mut change.notes)
            {
                *text = text.replace(secret, "[redacted]");
            }
        }
        Ok(change)
    }

    pub fn review(&self) -> String {
        format!(
            "{} ({}): {} → {}\nRelease notes:\n  - {}\nNo changes applied. After review, retry the same command with --acknowledge-breaking {}",
            self.system_name,
            self.system_id,
            version(&self.from_version),
            version(&self.to_version),
            self.notes.join("\n  - "),
            self.fingerprint
        )
    }
}

fn version(value: &str) -> &str {
    if value.is_empty() {
        "unversioned"
    } else {
        value
    }
}

pub fn catalog(api: &Api) -> Result<Output> {
    let data = api.get("/admin/systems/catalog")?;
    let systems = rows(&data, "systems")?;
    let text = if data["configured"] == false {
        "No catalogue configured. Set DEVILS_TOYS_SYSTEM_CATALOG_URL on the server or use --repo or a bundle.".into()
    } else if systems.is_empty() {
        "The catalogue is empty.".into()
    } else {
        systems
            .iter()
            .map(|s| {
                format!(
                    "{} · {} · {} · {} @ {}",
                    field(s, "id"),
                    field(s, "name"),
                    version(&field(s, "version")),
                    field(s, "repository"),
                    field(s, "ref")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(Output::new(text, data))
}

fn with_review(mut body: Value, review: ReleaseReview) -> Value {
    if let Some(ack) = review.acknowledge_breaking {
        body["acknowledgeBreaking"] = json!(ack);
    }
    body
}

pub fn install(api: &Api, opts: InstallSystem) -> Result<Output> {
    let result = if let Some(path) = opts.bundle {
        let mut form = Form::new().part("bundle", upload(&path, "application/zip")?);
        if let Some(ack) = opts.review.acknowledge_breaking {
            form = form.text("acknowledgeBreaking", ack);
        }
        api.send_form("/admin/systems", form)?
    } else {
        let body = if let Some(repo) = opts.repo {
            json!({"repository":repo,"ref":opts.git_ref.as_deref().unwrap_or("main")})
        } else {
            json!({"id":opts.catalog})
        };
        api.post("/admin/systems/import", with_review(body, opts.review))?
    };
    installed(result, None)
}

fn invalid_result() -> Error {
    Error::new(
        6,
        "Unexpected system response. Check tdt admin system list on this host before retrying.",
    )
}

fn installed(result: Value, expected: Option<&str>) -> Result<Output> {
    let system = &result["system"];
    let id = system["id"]
        .as_str()
        .filter(|s| valid_slug(s))
        .ok_or_else(invalid_result)?;
    if expected.is_some_and(|target| id != target) {
        return Err(invalid_result());
    }
    let release = version(system["version"].as_str().ok_or_else(invalid_result)?);
    let action = match (result["replaced"].as_bool(), expected) {
        (Some(true), Some(_)) => "Updated",
        (Some(true), None) => "Replaced",
        (Some(false), None) => "Installed",
        _ => return Err(invalid_result()),
    };
    Ok(Output::new(format!("{action} {id} · {release}"), result))
}

pub fn update(api: &Api, id: &str, reinstall: bool, review: ReleaseReview) -> Result<Output> {
    if !(2..=32).contains(&id.len()) || !id.as_bytes()[0].is_ascii_lowercase() || !valid_slug(id) {
        return Err(Error::usage(
            "Use an installed system ID from tdt admin system list.",
        ));
    }
    // The server reads the saved source and compares versions. Never interpret
    // a version label locally or turn a status check into an implicit reinstall.
    let data = api.post(
        &format!("/admin/systems/{id}/update"),
        with_review(json!({"reinstall":reinstall}), review),
    )?;
    let Some(check) = data.get("update") else {
        return installed(data, Some(id));
    };
    if check["id"] != id {
        return Err(invalid_result());
    }
    let state = check["state"].as_str().ok_or_else(invalid_result)?;
    let guidance = match state {
        "current" => "Already up to date.",
        "pinned" => "Pinned to a commit. Use install --repo with a new ref to change it.",
        "unsourced" => "Installed from a file. Use install with the new bundle.",
        "unknown" => "Missing version information. Check the system's devilsystem.json.",
        "differs" => "Upstream is not provably newer. Review it before using --reinstall.",
        "unreachable" => {
            return Err(Error::new(
                6,
                format!(
                    "{id}: upstream unreachable. {} Check the repository, ref and server allowlist.",
                    field(check, "reason")
                ),
            ));
        }
        _ => return Err(invalid_result()),
    };
    let text = format!(
        "{id} · {state} · installed {} · upstream {}. {guidance}",
        version(&field(check, "installedVersion")),
        check["availableVersion"]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or("-")
    );
    Ok(Output::new(text, data))
}
