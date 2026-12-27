use crate::{
    api::{Api, Error, Output, Result},
    args::{Auth, Host},
};
use keyring::Entry;
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, IsTerminal, Write},
    path::PathBuf,
};

#[derive(Default, Serialize, Deserialize)]
pub struct Hosts {
    active: Option<String>,
    hosts: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    web_urls: BTreeMap<String, String>,
}
fn config_file() -> Result<PathBuf> {
    let root = env::var_os("TDT_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            if cfg!(windows) {
                env::var_os("APPDATA").map(PathBuf::from)
            } else {
                env::var_os("XDG_CONFIG_HOME")
                    .map(PathBuf::from)
                    .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            }
            .map(|p| p.join("tdt"))
        })
        .ok_or_else(|| Error::usage("Set TDT_CONFIG_DIR to a private configuration directory."))?;
    Ok(root.join("hosts.json"))
}

pub fn normalize(raw: &str) -> Result<String> {
    let url = Url::parse(raw)
        .map_err(|_| Error::usage("Expected a full game URL, e.g. https://games.example.org"))?;
    let local = url.host_str() == Some("localhost")
        || url.host_str().is_some_and(|s| {
            s.trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
        });
    if !(url.scheme() == "https" || url.scheme() == "http" && local)
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::usage(
            "Use HTTPS (HTTP only on loopback) without credentials, query or fragment.",
        ));
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

fn web_root(raw: &str) -> Result<String> {
    let url = normalize(raw)?;
    if !Url::parse(&url).is_ok_and(|u| u.path() == "/") {
        return Err(Error::usage(
            "Use a root address for --web-url, e.g. https://games.example.org",
        ));
    }
    Ok(url)
}

impl Hosts {
    pub fn read() -> Result<Self> {
        let path = config_file()?;
        match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|_| Error::usage(format!("Invalid host config at {}", path.display()))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }
    fn save(&self) -> Result<()> {
        let file = config_file()?;
        let dir = file.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(&serde_json::to_vec_pretty(self).unwrap())?;
        tmp.persist(file).map_err(|e| e.error)?;
        Ok(())
    }
    pub fn manage(mut self, op: Host) -> Result<Output> {
        let msg = match op {
            Host::Add {
                name,
                url,
                web_url,
                r#use,
            } => {
                if name.is_empty()
                    || name.starts_with('-')
                    || !name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
                {
                    return Err(Error::usage(
                        "Use a short host name with letters, digits, dots, underscores or dashes.",
                    ));
                }
                if self.hosts.contains_key(&name) {
                    return Err(Error::usage(
                        "Name already in use. Remove the old host first or choose a new name.",
                    ));
                }
                let url = normalize(&url)?;
                if let Some(web_url) = web_url {
                    self.web_urls.insert(name.clone(), web_root(&web_url)?);
                }
                self.hosts.insert(name.clone(), url.clone());
                if r#use {
                    self.active = Some(name.clone());
                }
                format!(
                    "Saved {name} · {url}{}",
                    if r#use { " (active)" } else { "" }
                )
            }
            Host::Use { name } => {
                if !self.hosts.contains_key(&name) {
                    return Err(unknown());
                }
                self.active = Some(name.clone());
                format!("Using {name} · {}", self.hosts[&name])
            }
            Host::Remove { name } => {
                let url = self.hosts.remove(&name).ok_or_else(unknown)?;
                if self.active.as_ref() == Some(&name) {
                    self.active = None;
                }
                let target = Connection {
                    web_url: self.web_urls.remove(&name),
                    name: Some(name.clone()),
                    base: url,
                    env_key: None,
                };
                if target.has_saved_key()? {
                    target.forget()?;
                }
                format!("Removed {name} locally. Revoke any remaining keys on the server.")
            }
            Host::List => {
                let lines = self
                    .hosts
                    .iter()
                    .map(|(name, url)| {
                        format!(
                            "{} {name}  {url}{}",
                            if self.active.as_ref() == Some(name) {
                                "*"
                            } else {
                                " "
                            },
                            self.web_urls
                                .get(name)
                                .map(|u| format!("  web {u}"))
                                .unwrap_or_default()
                        )
                    })
                    .collect::<Vec<_>>();
                return Ok(Output::new(
                    if lines.is_empty() {
                        "No hosts. Run tdt help setup".into()
                    } else {
                        lines.join("\n")
                    },
                    json!(self),
                ));
            }
        };
        self.save()?;
        Ok(Output::new(msg, json!(self)))
    }
    pub fn resolve(self, host: Option<String>, with_key: bool) -> Result<Connection> {
        let from_env = env::var("TDT_HOST").ok();
        let selected = host
            .or_else(|| from_env.clone())
            .or(self.active)
            .ok_or_else(|| {
                Error::usage("Choose a host: tdt host add home https://games.example.org --use")
            })?;
        let (name, base) = if let Some(url) = self.hosts.get(&selected) {
            (Some(selected), normalize(url)?)
        } else if selected.contains("://") {
            (None, normalize(&selected)?)
        } else {
            return Err(unknown());
        };
        let env_key = if with_key {
            env::var("TDT_KEY").ok()
        } else {
            None
        };
        if env_key.is_some()
            && from_env.as_deref().and_then(|h| normalize(h).ok()).as_ref() != Some(&base)
        {
            return Err(Error::auth(
                "TDT_KEY requires TDT_HOST set to the same full game URL. Refusing to send this key.",
            ));
        }
        let web_url = match name.as_ref().and_then(|n| self.web_urls.get(n)) {
            Some(web) => Some(web_root(web)?),
            None => web_root(&base).ok(),
        };
        Ok(Connection {
            web_url,
            name,
            base,
            env_key,
        })
    }
}

fn unknown() -> Error {
    Error::usage("Unknown host. Run tdt host list or add a connection with tdt host add.")
}
fn key_error(_: keyring::Error) -> Error {
    Error::auth(
        "Cannot access secure credential storage. Unlock the OS credential store or use TDT_HOST and TDT_KEY. See tdt help setup.",
    )
}

pub struct Connection {
    name: Option<String>,
    pub base: String,
    pub web_url: Option<String>,
    env_key: Option<String>,
}
impl Connection {
    pub fn selector(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.base)
    }

    fn entry(&self) -> Result<Entry> {
        let identity = format!("{}\n{}", self.name.as_deref().unwrap_or(""), self.base);
        let hash = format!("{:x}", Sha256::digest(identity));
        Entry::new("the-devils-cli", &hash).map_err(key_error)
    }
    // Markers contain no credentials. A host that never had a key saved
    // can be removed even on a headless machine without a keychain.
    fn marker(&self) -> Result<PathBuf> {
        Ok(config_file()?.with_file_name(format!(
            "{:x}.saved",
            Sha256::digest(format!(
                "{}\n{}",
                self.name.as_deref().unwrap_or(""),
                self.base
            ))
        )))
    }
    fn has_saved_key(&self) -> Result<bool> {
        Ok(self.marker()?.try_exists()?)
    }
    fn forget(&self) -> Result<()> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(key_error(e)),
        }
        if self.has_saved_key()? {
            fs::remove_file(self.marker()?)?;
        }
        Ok(())
    }
    pub fn key(&self) -> Result<String> {
        if let Some(key) = &self.env_key {
            return validate(key);
        }
        if !self.has_saved_key()? {
            return Err(Error::auth(format!(
                "No key for {}. Run tdt auth login.",
                self.base
            )));
        }
        validate(&self.entry()?.get_password().map_err(key_error)?)
    }
    pub fn auth(&self, op: Auth, mut api: Api, json_mode: bool) -> Result<Output> {
        let page = self
            .web_url
            .as_ref()
            .map(|web| format!("{web}/account/cli-keys"));
        let location = page.as_deref().unwrap_or("CLI keys in the game sidebar");
        match op {
            Auth::Login {
                no_browser,
                key_stdin,
            } => {
                if self.env_key.is_some() {
                    return Err(Error::usage("Unset TDT_KEY before saving another key."));
                }
                let status = api.get("/status")?;
                if status["cli"]["version"] != 1
                    || !status["cli"]["auth"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|s| s == "key"))
                {
                    return Err(Error::usage(
                        "This server does not advertise CLI keys. Check the game URL or upgrade TDT.",
                    ));
                }
                if status["initialized"] != true {
                    return Err(Error::usage("Complete first-run setup in the game first."));
                }
                let input = if key_stdin {
                    let mut line = String::new();
                    io::stdin().read_line(&mut line)?;
                    line
                } else {
                    if json_mode || !io::stdin().is_terminal() {
                        return Err(Error::usage("Use --key-stdin for non-interactive login."));
                    }
                    eprintln!("Create a personal key at {location} for {}", self.base);
                    if page.is_none() {
                        eprintln!(
                            "This API uses a path prefix. Use tdt host add with --web-url for browser links."
                        );
                    } else if !no_browser && let Some(url) = &page {
                        let _ = open::that_detached(url);
                    }
                    rpassword::prompt_password("Paste CLI key (hidden): ")?
                };
                let key = validate(input.trim())?;
                api.key = Some(key.clone());
                let verified = identity(&self.base, api.get("/me")?)?;
                let marker = self.marker()?;
                fs::create_dir_all(marker.parent().unwrap())?;
                self.entry()?.set_password(&key).map_err(key_error)?;
                fs::write(marker, b"")?;
                Ok(verified)
            }
            Auth::Status => {
                api.key = Some(self.key()?);
                identity(&self.base, api.get("/me")?)
            }
            Auth::Logout => {
                if self.env_key.is_some() {
                    return Err(Error::usage(format!(
                        "Unset TDT_KEY and revoke the environment key at {location}."
                    )));
                }
                api.key = Some(self.key()?);
                let remote = api.delete("/cli-keys/current");
                self.forget()?;
                remote.map_err(|e| {
                    Error::new(
                        e.code,
                        format!(
                            "Forgot local key. Remote revocation unconfirmed. Check {location}."
                        ),
                    )
                })?;
                Ok(Output::message("Revoked and removed the saved key."))
            }
        }
    }
}
fn validate(s: &str) -> Result<String> {
    if s.len() == 47
        && s.starts_with("tdt_")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        Ok(s.into())
    } else {
        Err(Error::auth("Invalid CLI key format. Run tdt auth login."))
    }
}
fn identity(base: &str, me: serde_json::Value) -> Result<Output> {
    let account = &me["account"];
    let invalid = || Error::auth("Expected a signed-in TDT account.");
    let user = account["username"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(invalid)?;
    let role = account["role"]
        .as_str()
        .filter(|role| matches!(*role, "admin" | "gm" | "player"))
        .ok_or_else(invalid)?;
    if !account["id"].as_u64().is_some_and(|id| id > 0)
        || account["isAdmin"].as_bool() != Some(role == "admin")
    {
        return Err(invalid());
    }
    Ok(Output::new(
        format!("{base} · {user} ({role})"),
        json!({"host":base,"account":account}),
    ))
}
