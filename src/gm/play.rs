use super::*;

pub(super) fn encounter(r: &RoomApi, op: Encounter) -> Result<Value> {
    match op {
        Encounter::List => r.get("/encounters"),
        Encounter::Show(a) => r.get(&format!("/encounters/{}", a.id)),
        Encounter::Create { name, file } => r.post(
            "/encounters",
            match file {
                Some(path) => object(&path)?,
                None => json!({"name":name}),
            },
        ),
        Encounter::Update(a) => r.patch(&format!("/encounters/{}", a.id), object(&a.file)?),
        Encounter::Delete(a) => r.remove("/encounters", a),
        Encounter::Activate { id, yes } => r.post(
            &format!("/encounters/{id}/activate"),
            json!({"confirm":yes}),
        ),
        Encounter::Deactivate(a) => r.send(
            Method::DELETE,
            &format!("/encounters/{}/activate", a.id),
            None,
        ),
        Encounter::Add(a) => r.post(
            &format!("/encounters/{}/combatants", a.id),
            object(&a.file)?,
        ),
        Encounter::Combatant(a) => r.patch(
            &format!("/encounters/{}/combatants/{}", a.encounter, a.id),
            object(&a.file)?,
        ),
        Encounter::Remove(a) => {
            r.remove(&format!("/encounters/{}/combatants", a.encounter), a.remove)
        }
        Encounter::Initiative(a) => {
            r.post(&format!("/encounters/{}/roll-initiative", a.id), json!({}))
        }
        Encounter::Side { id, side, file } => r.patch(
            &format!("/encounters/{id}/sides/{}", segment(&side)?),
            object(&file)?,
        ),
        Encounter::OpeningSaves(a) => r.post(
            &format!("/encounters/{}/opening-saves", a.id),
            object(&a.file)?,
        ),
        Encounter::ClearSaves(a) => r.send(
            Method::DELETE,
            &format!("/encounters/{}/opening-saves", a.id),
            None,
        ),
        Encounter::NextRound { id, expected_round } => r.post(
            &format!("/encounters/{id}/dcc-next-round"),
            json!({"expectedRound":expected_round}),
        ),
        Encounter::Reaction(a) => r.post(
            &format!("/encounters/{}/core-reaction-turn", a.id),
            object(&a.file)?,
        ),
        Encounter::Cards(a) => r.post(&format!("/encounters/{}/cards", a.id), object(&a.file)?),
        Encounter::AddZone { id, name } => {
            r.post(&format!("/encounters/{id}/zones"), json!({"name":name}))
        }
        Encounter::Zone(a) => r.patch(
            &format!("/encounters/{}/zones/{}", a.encounter, a.id),
            object(&a.file)?,
        ),
        Encounter::OrderZones(a) => {
            r.patch(&format!("/encounters/{}/zones", a.id), object(&a.file)?)
        }
        Encounter::RemoveZone(a) => {
            r.remove(&format!("/encounters/{}/zones", a.encounter), a.remove)
        }
    }
}

fn duration(amount: &str) -> Result<Value> {
    let (number, unit) = match amount.strip_suffix('d') {
        Some(n) => (n, "day"),
        None => (amount.strip_suffix('s').unwrap_or(amount), "segment"),
    };
    let count = positive(number)
        .map_err(|_| Error::usage("Use a positive number of segments or days, e.g. 2s or 3d."))?;
    Ok(json!({"unit":unit,"count":count}))
}

pub(super) fn calendar(r: &RoomApi, op: Calendar) -> Result<Value> {
    match op {
        Calendar::Show => {
            let data = r.api.get(&format!("/room-config/{}", r.room))?;
            Ok(json!({"calendar":data["calendar"]}))
        }
        Calendar::Advance { amount } => r.post("/calendar/advance", duration(&amount)?),
        Calendar::SetTime(a) => r.post("/calendar/set-time", object(&a.file)?),
        Calendar::Event(a) => r.post("/calendar/events", object(&a.file)?),
        Calendar::Update(a) => r.put("/calendar", object(&a.file)?),
    }
}

pub(super) fn notation(r: &RoomApi, op: Notation) -> Result<Value> {
    match op {
        Notation::List(a) => r.get(&format!("/maps/{}/notations", a.id)),
        Notation::Add(a) => r.post(&format!("/maps/{}/notations", a.id), object(&a.file)?),
        Notation::Undo(a) => r.post(&format!("/maps/{}/notations/undo", a.id), json!({})),
        Notation::Remove { map, remove } => r.remove(&format!("/maps/{map}/notations"), remove),
        Notation::Clear(a) => r.delete(&format!("/maps/{}/notations", a.id), a.yes),
    }
}

pub(super) fn roll(r: &RoomApi, op: Roll) -> Result<Value> {
    if op.history {
        return r.get("/private-rolls");
    }
    let mut body = match op.file {
        Some(path) => object(&path)?,
        None => json!({"expression":op.expression}),
    };
    if body.get("matchingFollowUp").is_some()
        && (op.private || op.invisible || body["private"] == true || body["invisible"] == true)
    {
        return Err(Error::usage(
            "Follow-ups inherit the original roll's visibility. Remove the visibility override.",
        ));
    }
    if op.private {
        body["private"] = json!(true);
    }
    if op.invisible {
        body["invisible"] = json!(true);
    }
    r.post("/rolls", body)
}

pub(super) fn table(r: &RoomApi, op: Table) -> Result<Value> {
    match op {
        Table::List => r.get("/tables"),
        Table::Show { set,table } => r.get(&format!("/tables/{}/{}",segment(&set)?,segment(&table)?)),
        Table::Roll { set,table,modifier,visibility } => r.post(
            "/tables/roll",
            json!({"setId":set,"tableId":table,"modifier":modifier,"visibility":choice(&visibility)}),
        ),
    }
}

pub(super) fn playlist(r: &RoomApi, op: Playlist) -> Result<Value> {
    match op {
        Playlist::List => r.get("/playlists"),
        Playlist::Create { name } => r.post("/playlists", json!({"name":name})),
        Playlist::Update(a) => r.patch(&format!("/playlists/{}", a.id), object(&a.file)?),
        Playlist::Delete(a) => r.remove("/playlists", a),
    }
}

fn select_track(
    data: &Value,
    name: Option<String>,
    track: Option<u64>,
    playlist: Option<u64>,
) -> Result<Value> {
    let tracks = rows(data, "tracks")?;
    let playlists = rows(data, "playlists")?;
    let mut matches = Vec::new();
    for entry in tracks {
        if track.is_some_and(|id| entry["id"] == id)
            || name
                .as_ref()
                .is_some_and(|s| entry["title"] == *s || entry["filename"] == *s)
        {
            matches.push((entry["id"].as_u64(), None));
        }
    }
    for entry in playlists {
        if playlist.is_some_and(|id| entry["id"] == id)
            || name.as_ref().is_some_and(|s| entry["name"] == *s)
        {
            matches.push((entry["trackIds"][0].as_u64(), entry["id"].as_u64()));
        }
    }
    match matches.as_slice() {
        [] => Err(Error::new(
            4,
            "No matching track or playlist. Check music list.",
        )),
        [(Some(id), playlist)] if tracks.iter().any(|t| t["id"] == *id) => {
            Ok(json!({"trackId":id,"playlistId":playlist,"playing":true,"position":0}))
        }
        [_] => Err(Error::new(5, "That selection has no playable track.")),
        _ => Err(Error::usage(
            "Ambiguous selection. Use music play --track ID or --playlist ID.",
        )),
    }
}

pub(super) fn music(r: &RoomApi, op: Music) -> Result<Value> {
    let body = match op {
        Music::List => return r.get("/audio"),
        Music::Upload { file } => {
            return r.api.send_form(
                &r.path("/audio"),
                Form::new().part("file", upload(&file, "audio/mpeg")?),
            );
        }
        Music::Tags(a) => return r.patch(&format!("/audio/{}/tags", a.id), object(&a.file)?),
        Music::Delete(a) => return r.remove("/audio", a),
        Music::Playback(a) => object(&a.file)?,
        Music::Play {
            name,
            track,
            playlist,
        } => select_track(&r.get("/audio")?, name, track, playlist)?,
        Music::Stop => json!({"trackId":null,"playlistId":null,"position":0,"playing":false}),
        Music::Pause | Music::Resume => {
            let data = r.get("/audio")?;
            let playback = &data["playback"];
            if !playback["trackId"].is_u64() {
                return Err(Error::new(5, "Select a track with music play first."));
            }
            json!({"trackId":playback["trackId"],"position":playback["position"],"playing":matches!(op,Music::Resume)})
        }
    };
    r.patch("/audio/playback", body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_distinguishes_days_from_segments() {
        assert_eq!(duration("3d").unwrap(), json!({"count":3,"unit":"day"}));
        assert_eq!(duration("2s").unwrap(), json!({"count":2,"unit":"segment"}));
        for input in ["0", "1h", "d", "-1d", "", "1.2"] {
            assert!(duration(input).is_err());
        }
    }

    #[test]
    fn playback_requires_an_unambiguous_selection() {
        let data = json!({"tracks":[{"id":11,"title":"Boss Fight","filename":"boss.mp3"}],
          "playlists":[{"id":2,"name":"Boss Fight","trackIds":[11]},{"id":3,"name":"Empty","trackIds":[]}]});
        assert!(select_track(&data, Some("Boss Fight".into()), None, None).is_err());
        assert!(select_track(&data, None, None, Some(3)).is_err());
        assert_eq!(
            select_track(&data, None, None, Some(2)).unwrap()["trackId"],
            11
        );
        assert_eq!(
            select_track(&data, Some("boss.mp3".into()), None, None).unwrap()["playlistId"],
            Value::Null
        );
    }
}
