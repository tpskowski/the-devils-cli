use super::{Value, field};

fn listing(rows: &[Value], fields: &[&str]) -> String {
    if rows.is_empty() {
        return "None.".into();
    }
    let mut lines = vec![fields.join("  ")];
    for row in rows {
        lines.push(
            fields
                .iter()
                .map(|key| field(row, key))
                .collect::<Vec<_>>()
                .join("  "),
        );
    }
    lines.join("\n")
}

// Keep live actions and large collections readable in a terminal. The complete
// server payload, including system-specific fields, remains available as JSON.
pub(super) fn summary(data: &Value) -> String {
    if data["cancelled"] == true {
        return "Cancelled.".into();
    }
    if data["ok"] == true {
        return format!("Room {} updated.", field(data, "room"));
    }
    if let Some(url) = data["url"].as_str() {
        return format!(
            "Invitation for {} (keep this link private)\n{url}",
            field(&data["invitation"], "username")
        );
    }
    let page = &data["page"];
    if let Some(markdown) = page["markdown"].as_str() {
        return format!(
            "{} · {} · revision {} · {}\n{markdown}",
            field(page, "slug"),
            field(page, "title"),
            field(page, "revision"),
            if page["visible"] == true {
                "shared"
            } else {
                "private"
            }
        );
    }
    if data["roll"].is_object()
        && let Some(body) = data["message"]["body"].as_str()
    {
        let detail = data["message"]["detail"].as_str().unwrap_or("");
        return format!("{body}\n{detail}").trim_end().to_owned();
    }
    if let Some(sets) = data["sets"].as_array() {
        return sets
            .iter()
            .map(|set| {
                format!(
                    "{} · {}\n{}",
                    field(set, "id"),
                    field(set, "name"),
                    listing(
                        set["tables"]
                            .as_array()
                            .map(Vec::as_slice)
                            .unwrap_or_default(),
                        &["id", "name", "dice"]
                    )
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n");
    }
    if let Some(lists) = data["lists"].as_array() {
        let mut lines = Vec::new();
        for list in lists {
            if let Some(items) = list["items"].as_array() {
                lines.push(format!(
                    "{} · {}\n{}",
                    field(list, "key"),
                    field(list, "label"),
                    listing(items, &["id", "name", "spec", "source"])
                ));
            }
        }
        if let Some(retired) = data["retired"].as_array() {
            for entry in retired {
                lines.push(format!(
                    "Retired  {}  {}",
                    field(&entry["item"], "id"),
                    field(&entry["item"], "name")
                ));
            }
        }
        return lines.join("\n");
    }
    if let Some(tracks) = data["tracks"].as_array()
        && let Some(playlists) = data["playlists"].as_array()
    {
        return format!(
            "Playback {}\nTracks\n{}\nPlaylists\n{}",
            data["playback"],
            listing(tracks, &["id", "filename", "artist", "title"]),
            listing(playlists, &["id", "name", "trackIds"])
        );
    }
    if let Some(pages) = data["pages"].as_array() {
        let mut lines = vec![];
        if let Some(folders) = data["folders"].as_array() {
            lines.push(format!(
                "Folders\n{}",
                listing(folders, &["id", "parentId", "name"])
            ));
        }
        lines.push(format!(
            "Pages\n{}",
            listing(pages, &["slug", "title", "revision", "folderId", "visible"])
        ));
        return lines.join("\n");
    }
    for (key, fields) in [
        (
            "members",
            &["accountId", "username", "role", "displayName"][..],
        ),
        ("accounts", &["id", "username"]),
        ("invitations", &["id", "username", "status", "expiresAt"]),
        ("characters", &["id", "name", "ownerUsername"]),
        ("npcs", &["id", "name", "revealed"]),
        ("catalog", &["catalogKey", "id", "name"]),
        (
            "spawned",
            &["combatantId", "encounterName", "name", "hpCurrent"],
        ),
        ("encounters", &["id", "name", "active"]),
        ("playlists", &["id", "name", "trackIds"]),
        ("hirelings", &["id", "name", "revision"]),
        ("assets", &["id", "kind", "name", "revision"]),
        ("obligations", &["id", "name", "amount", "revision"]),
    ] {
        if let Some(list) = data[key].as_array()
            && !data["state"].is_object()
        {
            return listing(list, fields);
        }
    }
    format!("{data:#}")
}
