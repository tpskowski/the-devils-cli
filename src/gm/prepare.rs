use super::*;

pub(super) fn player(r: &RoomApi, web: Option<&str>, op: Player) -> Result<Value> {
    match op {
        Player::List => Ok(json!({"members":rows(&r.get("")?,"members")?})),
        Player::Candidates => r.get("/member-options"),
        Player::Invite { username } => {
            let root = web.ok_or_else(|| Error::usage("Configure the browser root with host add --web-url before creating an invitation."))?;
            let mut data = r.post("/invitations", json!({"username":username}))?;
            let token = data["invitation"]["token"].as_str().ok_or_else(|| {
                Error::new(
                    6,
                    "Missing invitation token. Check player invitations before retrying.",
                )
            })?;
            data["url"] = json!(format!("{root}/invite/{}", segment(token)?));
            Ok(data)
        }
        Player::Invitations => r.get("/invitations"),
        Player::Revoke(a) => r.remove("/invitations", a),
        Player::Add(a) => r.post("/members", json!({"accountId":a.id})),
        Player::Remove(a) => r.remove("/members", a),
    }
}

fn portrait(r: &RoomApi, path: &str, suffix: &str, op: Portrait) -> Result<Value> {
    match op {
        Portrait::Portrait { id, file } => {
            let form = Form::new().part("file", upload(&file, crate::api::image_mime(&file)?)?);
            r.api
                .send_form(&r.path(&format!("{path}/{id}/{suffix}")), form)
        }
        Portrait::ClearPortrait(a) => r.delete(&format!("{path}/{}/{suffix}", a.id), a.yes),
    }
}

pub(super) fn illustrated(r: &RoomApi, kind: &str, op: IllustratedRecord) -> Result<Value> {
    match op {
        IllustratedRecord::Record(op) => record(r, kind, op),
        IllustratedRecord::Portrait(op) => portrait(r, &format!("/group/{kind}s"), "image", op),
    }
}

pub(super) fn character(r: &RoomApi, op: Character) -> Result<Value> {
    match op {
        Character::Portrait(op) => portrait(r, "/characters", "portrait", op),
        Character::List => r.get("/characters"),
        Character::Show(a) => find(&r.get("/characters")?, "characters", a.id, "character"),
        Character::Create(input) => {
            let mut body = object(&input.file)?;
            if body.get("unassigned").is_none() {
                body["unassigned"] = json!(true);
            }
            r.post("/characters", body)
        }
        Character::Update(a) => r.patch(&format!("/characters/{}", a.id), object(&a.file)?),
        Character::Fields(a) => r.patch(&format!("/characters/{}/fields", a.id), object(&a.file)?),
        Character::Assign { id, account_id } => r.patch(
            &format!("/characters/{id}/assignment"),
            json!({"ownerAccountId":account_id}),
        ),
        Character::Unassign(a) => r.post(&format!("/characters/{}/unassign", a.id), json!({})),
        Character::Delete(a) => r.confirm_delete(
            &format!("/characters/{}", a.id),
            a.yes,
            Some(json!({"confirmation":"DELETE"})),
        ),
    }
}

pub(super) fn npc(r: &RoomApi, op: Npc) -> Result<Value> {
    match op {
        Npc::CopyTo { id, to_room } => {
            r.post(&format!("/npcs/{id}/copy-to"), json!({"roomId":to_room}))
        }
        Npc::List => Ok(json!({"npcs":rows(&r.get("/npcs")?,"custom")?})),
        Npc::Show(a) => find(&r.get("/npcs")?, "custom", a.id, "npc"),
        Npc::Catalog => {
            let data = r.get("/npcs")?;
            Ok(json!({"catalog":rows(&data,"catalog")?,"definition":data["definition"]}))
        }
        Npc::Spawned => r.get("/npcs/spawned"),
        Npc::FromCatalog { name, id } => r.post(
            "/npcs/from-catalog",
            match id {
                Some(id) => json!({"id":id}),
                None => json!({"name":name}),
            },
        ),
        Npc::Template { key, file } => {
            r.put(&format!("/npcs/catalog/{}", segment(&key)?), object(&file)?)
        }
        Npc::Create(input) => r.post("/npcs", object(&input.file)?),
        Npc::Update(a) => r.patch(&format!("/npcs/{}", a.id), object(&a.file)?),
        Npc::Clone(a) => r.post(&format!("/npcs/{}/clone", a.id), json!({})),
        Npc::Reveal(ref a) | Npc::Hide(ref a) => r.post(
            &format!("/npcs/{}/reveal", a.id),
            json!({"revealed":matches!(op,Npc::Reveal(_))}),
        ),
        Npc::Delete(a) => r.remove("/npcs", a),
    }
}

fn page_path(slug: &str) -> Result<String> {
    if !crate::commands::valid_slug(slug) {
        return Err(Error::usage("Use a page slug from wiki list."));
    }
    Ok(format!("/wiki/pages/{slug}"))
}

pub(super) fn wiki(r: &RoomApi, op: Wiki) -> Result<Value> {
    match op {
        Wiki::List => r.get("/wiki"),
        Wiki::Search { query } => r.get(&format!("/wiki/search?q={}", encoded(&query))),
        Wiki::Show { slug } => r.get(&page_path(&slug)?),
        Wiki::Push {
            file,
            slug,
            revision,
            title,
            folder,
        } => {
            let mut body = json!({"markdown":read(&file)?});
            if let Some(folder) = folder {
                body["folderId"] = json!(folder);
            }
            if let Some(slug) = slug {
                body["revision"] = json!(revision);
                if let Some(title) = title {
                    body["title"] = json!(title);
                }
                r.put(&page_path(&slug)?, body)
            } else {
                let title = title
                    .or_else(|| {
                        file.file_stem()?
                            .to_str()
                            .filter(|s| *s != "-")
                            .map(str::to_owned)
                    })
                    .ok_or_else(|| {
                        Error::usage("Give the new page a --title when reading stdin.")
                    })?;
                body["title"] = json!(title);
                r.post("/wiki/pages", body)
            }
        }
        Wiki::Update { slug, file } => r.put(&page_path(&slug)?, object(&file)?),
        Wiki::Share { ref slug } | Wiki::Unshare { ref slug } => r.post(
            &format!("{}/reveal", page_path(slug)?),
            json!({"visible":matches!(op,Wiki::Share{..})}),
        ),
        Wiki::Delete { slug, yes } => r.delete(&page_path(&slug)?, yes),
        Wiki::Legend { map, slug, .. } => {
            r.post(&format!("/maps/{map}/legend"), json!({"slug":slug}))
        }
        Wiki::FromReference(a) => {
            r.post(&format!("/wiki/pages/from-reference/{}", a.id), json!({}))
        }
        Wiki::FolderCreate { name, parent } => {
            r.post("/wiki/folders", json!({"name":name,"parentId":parent}))
        }
        Wiki::FolderUpdate(a) => r.patch(&format!("/wiki/folders/{}", a.id), object(&a.file)?),
        Wiki::FolderDelete(a) => r.remove("/wiki/folders", a),
    }
}

pub(super) fn item(r: &RoomApi, op: Item) -> Result<Value> {
    match op {
        Item::CopyTo {
            ids,
            to_room,
            replace,
        } => r.post(
            "/items/copy-to",
            json!({"roomId":to_room,"itemIds":ids,"replace":replace}),
        ),
        Item::List => r.get("/items"),
        Item::Create(input) => r.post("/items", object(&input.file)?),
        Item::Update { id, file } => r.patch(&format!("/items/{}", segment(&id)?), object(&file)?),
        Item::Customise { id } => r.post(&format!("/items/{}/customise", segment(&id)?), json!({})),
        Item::Retire { id } => r.post(&format!("/items/{}/retire", segment(&id)?), json!({})),
        Item::Restore { id } => r.post(&format!("/items/{}/restore", segment(&id)?), json!({})),
        Item::Delete { id, yes } => r.delete(&format!("/items/{}", segment(&id)?), yes),
    }
}

pub(super) fn group(r: &RoomApi, op: Group) -> Result<Value> {
    match op {
        Group::Show => r.get("/group"),
        Group::Update(input) => r.patch("/group", object(&input.file)?),
        Group::Order(input) => r.patch("/group/order", object(&input.file)?),
    }
}

pub(super) fn record(r: &RoomApi, kind: &str, op: Record) -> Result<Value> {
    let collection = format!("{kind}s");
    let path = format!("/group/{collection}");
    match op {
        Record::List => Ok(json!({(collection.clone()):rows(&r.get("/group")?,&collection)?})),
        Record::Show(a) => find(&r.get("/group")?, &collection, a.id, kind),
        Record::Create(input) => r.post(&path, object(&input.file)?),
        Record::Update(a) => r.patch(&format!("{path}/{}", a.id), object(&a.file)?),
        Record::Delete(a) => r.remove(&path, a),
    }
}

pub(super) fn tag(r: &RoomApi, op: Tag) -> Result<Value> {
    let (subject, id, tags) = match op {
        Tag::List => return r.get("/tags"),
        Tag::Set { subject, id, tags } => (subject, id, tags),
        Tag::Clear { subject, id } => (subject, id, vec![]),
    };
    r.put(
        &format!("/tags/{}/{id}", choice(&subject)),
        json!({"tags":tags}),
    )
}
