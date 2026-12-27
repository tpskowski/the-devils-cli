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
    assert_eq!(out.status.code(), Some(expected), "{out:?}");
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
        &["room", "set", "--help"],
        &["admin", "system", "--help"],
    ] {
        let out = run(args, None, 0);
        assert!(String::from_utf8_lossy(&out.stdout).contains("tdt"));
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
        "--use",
    ]);
    execute(&["host", "add", "b", "http://[::1]:4000"]);
    assert_eq!(
        execute(&["docs", "gm/campaigns"])["url"],
        "https://game.example.org/prefix/help/gm/campaigns"
    );
    assert_eq!(
        execute(&["docs", "--host", "b"])["url"],
        "http://[::1]:4000/help/gm"
    );
    assert_eq!(execute(&["host", "list"])["active"], "a");
    execute(&["host", "use", "b"]);
    assert_eq!(execute(&["host", "remove", "b"])["active"], Value::Null);
}

fn serve(reply: &'static str) -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/game", listener.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut buf = [0; 4096];
        while !request.windows(4).any(|s| s == b"\r\n\r\n") {
            let size = stream.read(&mut buf).unwrap();
            assert_ne!(size, 0);
            request.extend_from_slice(&buf[..size]);
        }
        stream.write_all(reply.as_bytes()).unwrap();
        String::from_utf8(request).unwrap()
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
