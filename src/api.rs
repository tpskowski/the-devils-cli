use reqwest::{
    Method, StatusCode,
    blocking::{
        Client, Response,
        multipart::{Form, Part},
    },
    redirect,
};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, BufReader, Seek, Write},
    path::Path,
    time::Duration,
};

#[derive(Debug)]
pub struct Error {
    pub code: u8,
    pub message: String,
    pub change: Option<Box<crate::systems::BreakingChange>>,
}
pub type Result<T> = std::result::Result<T, Error>;
impl Error {
    pub fn new(code: u8, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            change: None,
        }
    }
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(2, message)
    }
    pub fn auth(message: impl Into<String>) -> Self {
        Self::new(3, message)
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::new(1, e.to_string())
    }
}
pub struct Output {
    pub text: String,
    pub data: Value,
}
impl Output {
    pub fn new(text: impl Into<String>, data: Value) -> Self {
        Self {
            text: text.into(),
            data,
        }
    }
    pub fn message(text: impl Into<String>) -> Self {
        Self::new(text, json!({"ok":true}))
    }
}

// Host-provided names and guide text must not control the terminal.
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|&c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}
pub fn image_mime(path: &Path) -> Result<&'static str> {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => Ok("image/png"),
        "jpg" | "jpeg" => Ok("image/jpeg"),
        "webp" => Ok("image/webp"),
        _ => Err(Error::usage("Choose a PNG, JPEG or WebP image.")),
    }
}
pub fn upload(path: &Path, mime: &str) -> Result<Part> {
    let file = File::open(path)
        .map_err(|e| Error::new(1, format!("Cannot open {}: {e}", path.display())))?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(Error::usage("Select a regular file."));
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Error::usage("File name must be UTF-8."))?;
    Part::reader_with_length(file, meta.len())
        .file_name(name.to_owned())
        .mime_str(mime)
        .map_err(|_| Error::usage("Unsupported file type."))
}

pub struct Api {
    pub base: String,
    client: Client,
    pub key: Option<String>,
    pub view_private: bool,
}
impl Api {
    pub fn new(base: String) -> Result<Self> {
        let client = Client::builder()
            .redirect(redirect::Policy::none())
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| Error::new(6, e.to_string()))?;
        Ok(Self {
            base,
            client,
            key: None,
            view_private: false,
        })
    }
    fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        form: Option<Form>,
    ) -> Result<Response> {
        let writing = method != Method::GET;
        let mut request = self
            .client
            .request(method, format!("{}/api{}", self.base, path));
        if let Some(key) = &self.key {
            request = request.bearer_auth(key);
            if self.view_private {
                request = request.header("X-TDT-View-Private", "1");
            }
        }
        if let Some(value) = body {
            request = request.json(&value);
        }
        if form.is_some() || path.ends_with("/export") || path.ends_with("/apply") {
            request = request.timeout(Duration::from_secs(3600));
        } else if path.starts_with("/admin/systems/") {
            request = request.timeout(Duration::from_secs(240));
        }
        if let Some(form) = form {
            request = request.multipart(form);
        }
        let response = request.send().map_err(|e| {
            let msg = if writing && !e.is_connect() {
                " The result is uncertain. Check the destination before retrying."
            } else {
                ""
            };
            Error::new(
                6,
                format!(
                    "Cannot reach {}: {}.{msg}",
                    self.base,
                    if e.is_timeout() {
                        "timed out"
                    } else if e.is_connect() {
                        "check the address, network and TLS certificate"
                    } else {
                        "request failed"
                    }
                ),
            )
        })?;
        let status = response.status();
        if !status.is_success() {
            let (code, hint) = match status.as_u16() {
                301..=399 => (
                    6,
                    "Redirect refused. Set the final game URL with tdt host add.",
                ),
                401 => (3, "Run tdt auth login or check TDT_KEY."),
                403 if path.starts_with("/admin/systems") => (
                    4,
                    "Check the admin role and server support for this CLI operation. See tdt docs admin/systems.",
                ),
                404 if path.starts_with("/admin/systems") => (
                    4,
                    "Check tdt admin system list or tdt admin system catalog and the server version.",
                ),
                413 if path.starts_with("/admin/systems") => (
                    5,
                    "Check the proxy upload limit and DEVILS_TOYS_SYSTEM_LIMIT_MB.",
                ),
                403 | 404 => (
                    4,
                    if path.contains("/campaign/") {
                        "Check tdt room list --configurable. A stage may have expired or been applied."
                    } else {
                        "Check the room ID and your access with tdt room list."
                    },
                ),
                413 => (
                    5,
                    "Check proxy and server upload limits. See tdt docs gm/campaigns for splitting a bundle.",
                ),
                400..=499 => (
                    5,
                    if path.contains("campaign") {
                        "See tdt docs gm/campaigns."
                    } else if path.starts_with("/admin/systems") {
                        "See tdt docs admin/systems."
                    } else {
                        ""
                    },
                ),
                _ => (
                    6,
                    if writing {
                        "Check the destination before retrying."
                    } else {
                        "Check the server and proxy."
                    },
                ),
            };
            let problem = response.json::<Value>().unwrap_or_default();
            let message = problem["error"].as_str().unwrap_or("");
            let hint = if status == StatusCode::FORBIDDEN
                && message == "CLI keys cannot access this operation."
                && path.starts_with("/rooms/")
            {
                "Check for GM support with tdt status and verify you are the GM in this room with tdt room list."
            } else if status == StatusCode::CONFLICT
                && problem["requiresConfirmation"] == true
                && path.ends_with("/activate")
            {
                "Review the active encounter. Pass --yes to switch encounters."
            } else {
                hint
            };
            let message = match &self.key {
                Some(key) => message.replace(key, "[redacted]"),
                None => message.to_owned(),
            };
            let mut error = Error::new(code, format!("{} ({status}) {message} {hint}", self.base));
            if status == StatusCode::CONFLICT
                && path.starts_with("/admin/systems")
                && problem["code"] == "breaking_system_change"
            {
                error.change = Some(Box::new(crate::systems::BreakingChange::parse(
                    &problem["change"],
                    self.key.as_deref(),
                )?));
            }
            return Err(error);
        }
        Ok(response)
    }
    fn json(&self, res: Response) -> Result<Value> {
        if res.status().as_u16() == 204 {
            return Ok(Value::Null);
        }
        res.json().map_err(|_|Error::new(6,format!("Expected JSON from {}. Check the game URL and proxy. Verify any write before retrying.",self.base)))
    }
    pub fn get(&self, path: &str) -> Result<Value> {
        let res = self.request(Method::GET, path, None, None)?;
        if res.status() != StatusCode::OK {
            return Err(Error::new(
                6,
                "Expected a complete HTTP 200 response from TDT.",
            ));
        }
        self.json(res)
    }
    pub fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send_json(Method::POST, path, Some(body))
    }
    pub fn send_json(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value> {
        self.json(self.request(method, path, body, None)?)
    }
    pub fn patch(&self, path: &str, body: Value) -> Result<()> {
        self.send_json(Method::PATCH, path, Some(body))?;
        Ok(())
    }
    pub fn delete(&self, path: &str) -> Result<()> {
        let res = self.request(Method::DELETE, path, None, None)?;
        if res.status() != StatusCode::NO_CONTENT {
            return Err(Error::new(
                6,
                "TDT did not confirm deletion. Check the server before retrying.",
            ));
        }
        Ok(())
    }
    pub fn send_form(&self, path: &str, form: Form) -> Result<Value> {
        self.json(self.request(Method::POST, path, None, Some(form))?)
    }
    pub fn export(&self, room: u64, out: &Path, force: bool) -> Result<u64> {
        if out.exists() && !force {
            return Err(Error::usage(
                "Output already exists. Choose another --out or use --force.",
            ));
        }
        let parent = out
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        let mut res = self.request(
            Method::GET,
            &format!("/rooms/{room}/campaign/export"),
            None,
            None,
        )?;
        if res.status() != StatusCode::OK
            || res.headers().contains_key("content-range")
            || !res
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split(';').next())
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/zip"))
        {
            return Err(Error::new(
                6,
                "Expected a complete campaign zip. Check the game URL and proxy.",
            ));
        }
        let bytes = io::copy(&mut res, &mut temp)?;
        temp.flush()?;
        validate_export(temp.as_file_mut())?;
        if force {
            temp.persist(out)
        } else {
            temp.persist_noclobber(out)
        }
        .map_err(|e| e.error)?;
        Ok(bytes)
    }
}

// Read each entry to EOF so the ZIP reader checks its CRC. Keep large media
// on disk and never extract host-provided paths onto the user's machine.
fn validate_export(file: &mut File) -> Result<()> {
    let invalid = || {
        Error::new(
            6,
            "Incomplete or invalid TDT campaign archive. Output file unchanged.",
        )
    };
    file.rewind()?;
    let mut zip = zip::ZipArchive::new(BufReader::new(file)).map_err(|_| invalid())?;
    let manifest = zip.index_for_name("manifest.json").ok_or_else(invalid)?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|_| invalid())?;
        if index == manifest {
            #[derive(serde::Deserialize)]
            struct Manifest {
                app: String,
            }
            let metadata: Manifest =
                serde_json::from_reader(BufReader::new(entry)).map_err(|_| invalid())?;
            if metadata.app != "devils-toys-campaign" {
                return Err(invalid());
            }
        } else if io::copy(&mut entry, &mut io::sink()).map_err(|_| invalid())? != entry.size() {
            return Err(invalid());
        }
    }
    Ok(())
}
