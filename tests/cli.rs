use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Output};

fn run(args: &[&str], base: Option<&str>, expected: i32) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tdt"));
    cmd.env("TDT_CONFIG_DIR", dir.path())
        .env_remove("TDT_KEY")
        .env_remove("TDT_HOST");
    if let Some(url) = base {
        cmd.env("TDT_HOST", url)
            .env("TDT_KEY", format!("tdt_{}", "A".repeat(43)));
    }
    let out = cmd.args(args).output().unwrap();
    assert_eq!(out.status.code(), Some(expected), "{args:?}: {out:?}");
    for stream in [&out.stdout, &out.stderr] {
        assert!(!String::from_utf8_lossy(stream).contains("tdt_AAAA"));
    }
    out
}

#[test]
fn help_and_setup_work_offline() {
    for args in [
        &["help", "setup"][..],
        &["campaign", "import", "--help"],
        &["campaign", "apply", "--help"],
        &["room", "set", "--help"],
        &["admin", "system", "--help"],
        &["admin", "system", "install", "--help"],
        &["admin", "system", "update", "--help"],
        &["player", "invite", "--help"],
        &["encounter", "combatant", "--help"],
        &["wiki", "push", "--help"],
        &["character", "portrait", "--help"],
        &["asset", "update", "--help"],
        &["table", "roll", "--help"],
    ] {
        let out = run(args, None, 0);
        assert!(String::from_utf8_lossy(&out.stdout).contains("tdt"));
    }
}

#[test]
fn gm_commands_reject_invalid_targets_and_unconfirmed_changes_locally() {
    for args in [
        &["npc", "list"][..],
        &["npc", "--room", "1", "list", "--room=2"],
        &["npc", "--room=1", "delete", "4", "--room", "2", "--yes"],
        &["npc", "show", "0", "--room", "1"],
        &["character", "delete", "4", "--room", "1", "--json"],
        &["library", "delete", "1", "2", "--room", "1", "--json"],
        &["wiki", "push", "page.md", "--slug", "page", "--room", "1"],
        &["wiki", "show", "../secrets", "--room", "1"],
        &["calendar", "advance", "0d", "--room", "1"],
        &["roll", "2d6", "--private", "--invisible", "--room", "1"],
        &["table", "show", "..", "weather", "--room", "1"],
        &["room", "set", "--rule", "tags=maybe", "--room", "1"],
        &[
            "music",
            "play",
            "--track",
            "1",
            "--playlist",
            "2",
            "--room",
            "1",
        ],
    ] {
        run(args, Some("http://localhost:1"), 2);
    }
}

#[test]
fn gm_writes_preserve_explicit_room_and_visibility() {
    for (args, request, body) in [
        (
            &["roll", "2d6+3", "--private"][..],
            "POST /game/api/rooms/9/rolls ",
            json!({"expression":"2d6+3","private":true}),
        ),
        (
            &["room", "set", "--rule", "tags=on", "--music", "off"],
            "PATCH /game/api/rooms/9 ",
            json!({"rules":{"tags":true},"musicEnabled":false}),
        ),
        (
            &["encounter", "activate", "6"],
            "POST /game/api/rooms/9/encounters/6/activate ",
            json!({"confirm":false}),
        ),
        (
            &["character", "delete", "3", "--yes"],
            "DELETE /game/api/rooms/9/characters/3 ",
            json!({"confirmation":"DELETE"}),
        ),
        (
            &["calendar", "advance", "3d"],
            "POST /game/api/rooms/9/calendar/advance ",
            json!({"unit":"day","count":3}),
        ),
        (
            &["tag", "set", "npc", "7", "red", "south gate"],
            "PUT /game/api/rooms/9/tags/npc/7 ",
            json!({"tags":["red","south gate"]}),
        ),
    ] {
        let (base, server) = serve("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
        let mut args = args.to_vec();
        args.extend(["--room", "9", "--json"]);
        run(&args, Some(&base), 0);
        let req = server.join().unwrap();
        assert!(req.starts_with(request));
        assert_eq!(
            serde_json::from_str::<Value>(req.split_once("\r\n\r\n").unwrap().1).unwrap(),
            body
        );
    }
}

#[test]
fn wiki_markdown_uses_the_supplied_revision_without_retrying() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("notes.md");
    std::fs::write(&file, "\u{feff}# Notes\n").unwrap();
    let (base, server) = serve(
        "HTTP/1.1 409 Conflict\r\nConnection: close\r\nContent-Type: application/json\r\n\r\n{\"error\":\"Stale page\"}",
    );
    let out = run(
        &[
            "wiki",
            "push",
            file.to_str().unwrap(),
            "--slug",
            "notes",
            "--revision",
            "7",
            "--room",
            "12",
            "--json",
        ],
        Some(&base),
        5,
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("Stale page"));
    let req = server.join().unwrap();
    assert!(req.starts_with("PUT /game/api/rooms/12/wiki/pages/notes "));
    assert_eq!(
        serde_json::from_str::<Value>(req.split_once("\r\n\r\n").unwrap().1).unwrap(),
        json!({"markdown":"# Notes\n","revision":7})
    );
}

#[test]
fn gm_catalog_ids_and_queries_are_encoded_once() {
    for (args, request) in [
        (
            &["table", "show", "system:toybox", "rain/shine?#"][..],
            "GET /game/api/rooms/42/tables/system:toybox/rain%2Fshine%3F%23 ",
        ),
        (
            &["wiki", "search", "A & B+"],
            "GET /game/api/rooms/42/wiki/search?q=A%20%26%20B%2B ",
        ),
    ] {
        let (base, server) = serve_many(vec![json_response(json!({}))]);
        let mut args = args.to_vec();
        args.extend(["--room", "42", "--json"]);
        run(&args, Some(&base), 0);
        assert!(server.join().unwrap().starts_with(request));
    }
}

#[test]
fn destination_and_confirmation_safety() {
    for url in [
        "http://games.example.org",
        "https://user:pass@example.org",
        "https://games.example.org?token=bad",
        "file:///tmp/test",
    ] {
        run(&["host", "add", "game", url], None, 2);
    }
    run(
        &["room", "list", "--host", "https://other.invalid"],
        Some("https://game.invalid"),
        3,
    );
    run(
        &["campaign", "import", "missing.zip", "--room", "1", "--json"],
        Some("http://localhost:1"),
        2,
    );
    run(
        &["campaign", "discard", "../../bad", "--room", "1"],
        Some("http://localhost:1"),
        2,
    );
    run(
        &[
            "campaign",
            "import",
            "missing.zip",
            "--room",
            "1",
            "--preview",
            "--yes",
        ],
        None,
        2,
    );
    run(&["room", "config", "--room", "0"], None, 2);
}

#[test]
fn named_profiles_and_base_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let execute = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_tdt"))
            .env_remove("TDT_HOST")
            .env_remove("TDT_KEY")
            .env("TDT_CONFIG_DIR", tmp.path())
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    execute(&[
        "host",
        "add",
        "a",
        "https://GAME.example.org/prefix/",
        "--web-url",
        "https://play.example.org/",
        "--use",
    ]);
    execute(&["host", "add", "b", "http://[::1]:4000"]);
    assert_eq!(
        execute(&["docs", "gm/campaigns"])["url"],
        "https://play.example.org/help/gm/campaigns"
    );
    assert_eq!(
        execute(&["docs", "--host", "b"])["url"],
        "http://[::1]:4000/help/gm"
    );
    assert_eq!(execute(&["host", "list"])["active"], "a");
    assert_eq!(
        execute(&["host", "list"])["hosts"]["a"],
        "https://game.example.org/prefix"
    );
    assert_eq!(execute(&["host", "remove", "a"])["web_urls"], Value::Null);
    execute(&["host", "use", "b"]);
    assert_eq!(execute(&["host", "remove", "b"])["active"], Value::Null);
}

#[test]
fn prefixed_api_does_not_invent_a_browser_route() {
    let out = run(
        &["docs", "gm", "--host", "https://example.org/proxy"],
        None,
        2,
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("--web-url"));
    for web in [
        "https://example.org/prefix",
        "http://example.org",
        "https://foo:pass@example.org",
    ] {
        run(
            &[
                "host",
                "add",
                "a",
                "https://example.org/api-prefix",
                "--web-url",
                web,
            ],
            None,
            2,
        );
    }
    let (base, server) = serve(
        "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"guides\":[{\"id\":\"gm\",\"pages\":[{\"slug\":\"overview\",\"markdown\":\"GM guide\"}]}]}",
    );
    let guide = run(&["docs", "gm", "--text"], Some(&base), 0);
    assert!(server.join().unwrap().starts_with("GET /game/api/help "));
    assert_eq!(String::from_utf8_lossy(&guide.stdout).trim(), "GM guide");
}

fn serve(reply: &str) -> (String, std::thread::JoinHandle<String>) {
    serve_many(vec![reply.as_bytes().to_vec()])
}

fn json_response(body: Value) -> Vec<u8> {
    format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\n\r\n{body}")
        .into_bytes()
}

fn serve_many(replies: Vec<Vec<u8>>) -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/game", listener.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let mut requests = String::new();
        for reply in replies {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buf = [0; 4096];
            while !request.windows(4).any(|s| s == b"\r\n\r\n") {
                let size = stream.read(&mut buf).unwrap();
                assert_ne!(size, 0);
                request.extend_from_slice(&buf[..size]);
            }
            let start = request.windows(4).position(|s| s == b"\r\n\r\n").unwrap() + 4;
            let length = String::from_utf8_lossy(&request[..start])
                .to_ascii_lowercase()
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .map_or(0, |value| value.parse::<usize>().unwrap());
            while request.len() < start + length {
                let size = stream.read(&mut buf).unwrap();
                assert_ne!(size, 0);
                request.extend_from_slice(&buf[..size]);
            }
            stream.write_all(&reply).unwrap();
            requests.push_str(&String::from_utf8(request).unwrap());
        }
        requests
    });
    (url, h)
}

#[test]
fn authenticated_request_uses_the_game_subpath_and_no_cookie() {
    let (base, server) = serve(
        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\n\r\n{\"rooms\":[]}",
    );
    let out = run(
        &["room", "list", "--configurable", "--json"],
        Some(&base),
        0,
    );
    let req = server.join().unwrap().to_ascii_lowercase();
    assert!(req.starts_with("get /game/api/room-config/rooms "));
    assert!(req.contains("authorization: bearer tdt_"));
    assert!(!req.contains("cookie:"));
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap(),
        json!({"rooms":[]})
    );
}
#[test]
fn errors_in_json_and_no_redirects() {
    let (base, server) = serve(
        "HTTP/1.1 401 Unauthorized\r\nConnection: close\r\nContent-Type: application/json\r\n\r\n{\"error\":\"Expired\"}",
    );
    let out = run(&["auth", "status", "--json"], Some(&base), 3);
    server.join().unwrap();
    assert!(out.stdout.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stderr).unwrap()["exit"],
        3
    );
    let (base, server) = serve(
        "HTTP/1.1 307 Temporary Redirect\r\nConnection: close\r\nLocation: http://127.0.0.1:1/\r\n\r\n",
    );
    let out = run(&["auth", "status"], Some(&base), 6);
    server.join().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("Redirect refused"));
}
#[test]
fn incomplete_download_does_not_replace_existing_file() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("room.zip");
    std::fs::write(&path, b"keep").unwrap();
    let (base, server) = serve(
        "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: 300\r\nConnection: close\r\n\r\nincomplete",
    );
    run(
        &[
            "campaign",
            "export",
            "--room",
            "1",
            "--out",
            path.to_str().unwrap(),
            "--force",
        ],
        Some(&base),
        1,
    );
    server.join().unwrap();
    assert_eq!(std::fs::read(path).unwrap(), b"keep");
}

#[test]
fn invalid_exports_never_replace_a_good_file() {
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    writer.start_file("manifest.json", options).unwrap();
    writer
        .write_all(br#"{"app":"devils-toys-campaign"}"#)
        .unwrap();
    writer.start_file("map.png", options).unwrap();
    writer.write_all(b"sample map").unwrap();
    let valid = writer.finish().unwrap().into_inner();
    let mut corrupt = valid.clone();
    let offset = corrupt
        .windows(10)
        .position(|w| w == b"sample map")
        .unwrap();
    corrupt[offset] ^= 1;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("room.zip");
    std::fs::write(&path, b"keep").unwrap();
    for (status, extra, bytes, expected) in [
        ("206 Partial Content", "", "PK..".as_bytes(), 6),
        ("206 Partial Content", "", valid.as_slice(), 6),
        (
            "200 OK",
            "Content-Range: bytes 0-3/999\r\n",
            valid.as_slice(),
            6,
        ),
        ("200 OK", "", "not a zip".as_bytes(), 6),
        ("200 OK", "", corrupt.as_slice(), 6),
        ("200 OK", "", valid.as_slice(), 0),
    ] {
        let mut reply = format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: application/zip\r\n{extra}Content-Length: {}\r\n\r\n",bytes.len()).into_bytes();
        reply.extend_from_slice(bytes);
        let (base, server) = serve_many(vec![reply]);
        run(
            &[
                "campaign",
                "export",
                "--room",
                "2",
                "--out",
                path.to_str().unwrap(),
                "--force",
            ],
            Some(&base),
            expected,
        );
        server.join().unwrap();
        let wanted: &[u8] = if expected == 0 { &valid } else { b"keep" };
        assert_eq!(std::fs::read(&path).unwrap(), wanted);
    }
}

const STAGE: &str = "12345678-1234-1234-1234-123456789abc";

#[test]
fn retry_commands_preserve_destination_and_choices_but_require_fresh_confirmation() {
    let (base, server) = serve_many(vec![
        json_response(json!({"room":{"name":"Friday"}})),
        json_response(json!({"token":STAGE,"kinds":[],"guessed":[],"warnings":[],
            "bytes":{"byPolicy":{"replace":1234},"remaining":10}})),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let mut cli = Command::new(env!("CARGO_BIN_EXE_tdt"));
    cli.env("TDT_HOST", &base)
        .env("TDT_CONFIG_DIR", dir.path())
        .env("TDT_KEY", format!("tdt_{}", "A".repeat(43)));
    let added = cli
        .args(["host", "add", "secondary", &base])
        .output()
        .unwrap();
    assert!(added.status.success());
    let out = Command::new(env!("CARGO_BIN_EXE_tdt"))
        .env("TDT_CONFIG_DIR", dir.path())
        .env("TDT_HOST", &base)
        .env("TDT_KEY", format!("tdt_{}", "A".repeat(43)))
        .args([
            "campaign",
            "apply",
            STAGE,
            "--room",
            "42",
            "--host",
            "secondary",
            "--view-private",
            "--policy",
            "replace",
            "--take-room-settings",
            "--yes",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(5), "{out:?}");
    let msg = String::from_utf8(out.stderr).unwrap();
    let destination = format!("{STAGE} --host secondary --room 42 --view-private");
    assert!(msg.contains(&format!(
        "tdt campaign apply {destination} --policy replace --take-room-settings"
    )));
    assert!(msg.contains(&format!("tdt campaign discard {destination}")));
    assert!(!msg.contains("--yes"));
    assert_eq!(
        server
            .join()
            .unwrap()
            .to_ascii_lowercase()
            .matches("x-tdt-view-private: 1")
            .count(),
        2
    );
}

#[test]
fn invalid_identity_cannot_be_saved() {
    let dir = tempfile::tempdir().unwrap();
    let (base, server) = serve_many(vec![
        json_response(json!({"cli":{"version":1,"auth":["key"]},"initialized":true})),
        json_response(json!({"account":{"username":"partial"}})),
    ]);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tdt"))
        .env("TDT_CONFIG_DIR", dir.path())
        .env("TDT_HOST", &base)
        .env_remove("TDT_KEY")
        .args(["auth", "login", "--key-stdin", "--json"])
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(cmd.stdin.take().unwrap(), "tdt_{}", "A".repeat(43)).unwrap();
    let out = cmd.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&out.stderr).contains("signed-in TDT account"));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    server.join().unwrap();
}

#[test]
fn deletion_requires_204_even_when_the_body_is_json() {
    let (base, server) = serve_many(vec![json_response(json!({"error":"revocation failed"}))]);
    run(
        &["campaign", "discard", STAGE, "--room", "12"],
        Some(&base),
        6,
    );
    server.join().unwrap();
}

#[test]
fn headless_install_requires_one_source_and_explicit_review() {
    for invalid in [
        &["install"][..],
        &["install", "file.zip", "--repo", "owner/repo"],
        &["install", "--repo", "owner/repo", "--catalog", "example"],
        &["install", "--catalog", "example", "--ref", "main"],
        &["install", "file.zip", "--ref", "abc"],
        &[
            "install",
            "--catalog",
            "example",
            "--acknowledge-breaking",
            "yes",
        ],
        &["update", "example", "--yes"],
        &["update", "../bad"],
        &[
            "update",
            "example",
            "--acknowledge-breaking",
            "not-a-fingerprint",
        ],
    ] {
        run(
            &[&["admin", "system"][..], invalid].concat(),
            Some("http://127.0.0.1:1"),
            2,
        );
    }
}

#[test]
fn admin_review_preserves_notes_and_retries_only_the_requested_system() {
    let token = "c".repeat(64);
    let body = json!({"code":"breaking_system_change","error":"Review release",
        "change":{"systemId":"example","systemName":"Example","fromVersion":"1","toVersion":"2",
        "notes":["Back up saves.", "Check rooms."],"fingerprint":token}});
    let (base, server) = serve_many(vec![
        format!("HTTP/1.1 409 Conflict\r\nConnection: close\r\nContent-Type: application/json\r\n\r\n{body}").into_bytes(),
        json_response(json!({"system":{"id":"example","version":"2"},"replaced":true})),
    ]);
    let args = ["admin", "system", "update", "example", "--json"];
    let first = run(&args, Some(&base), 5);
    assert!(first.stdout.is_empty());
    let refused: Value = serde_json::from_slice(&first.stderr).unwrap();
    assert_eq!(refused["change"], body["change"]);
    assert_eq!(refused["code"], "breaking_system_change");
    let retry = run(
        &[&args[..], &["--acknowledge-breaking", &token]].concat(),
        Some(&base),
        0,
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&retry.stdout).unwrap()["system"]["version"],
        "2"
    );
    let req = server.join().unwrap();
    assert_eq!(
        req.matches("POST /game/api/admin/systems/example/update ")
            .count(),
        2
    );
    assert_eq!(req.matches("acknowledgeBreaking").count(), 1);
    assert!(req.contains(&token));
}

#[test]
fn admin_install_uses_server_sources_and_rejects_malformed_success() {
    for (args, body) in [
        (
            vec!["--repo", "owner/example", "--ref", "release/test"],
            json!({"repository":"owner/example","ref":"release/test"}),
        ),
        (
            vec!["--repo", "owner/example"],
            json!({"repository":"owner/example","ref":"main"}),
        ),
        (vec!["--catalog", "example"], json!({"id":"example"})),
    ] {
        let (base, server) =
            serve_many(vec![json_response(json!({"error":"unexpected response"}))]);
        run(
            &[&["admin", "system", "install"][..], &args].concat(),
            Some(&base),
            6,
        );
        let req = server.join().unwrap();
        assert!(req.starts_with("POST /game/api/admin/systems/import "));
        assert_eq!(
            serde_json::from_str::<Value>(req.split_once("\r\n\r\n").unwrap().1).unwrap(),
            body
        );
    }
}
