# The Devil's CLI

`tdt` is a Rust command-line client for [The Devil's Toys](https://github.com/tpskowski/the-devils-toys). GMs can prepare rooms, invite players, edit sheets and notes, run encounters, control music and roll dice. Use `--json` to drive the same commands from scripts. Administrators can install, update and retire game systems.

## Install

**Upgrading from v0.1.0** — Saved logins could switch accounts when configurations shared a host name and URL. Upgrade every copy of `tdt`. Revoke your old saved keys in the game's **CLI keys** page, then run `tdt auth login` with a fresh key for each configuration. Check `tdt auth status` before running commands. Environment keys are unaffected.

Download a [release](https://github.com/tpskowski/the-devils-cli/releases) for your machine. Each archive contains the executable and its guides. Verify the archive against the release's `SHA256SUMS` with PowerShell's `Get-FileHash` or Linux's `sha256sum`.

| Platform | Archive suffix | How to run |
| --- | --- | --- |
| Windows x64 | `windows-x64.zip` | Extract, then run `.\tdt.exe --help` in PowerShell |
| Windows ARM64 | `windows-arm64.zip` | Extract, then run `.\tdt.exe --help` in PowerShell |
| Linux x86-64 | `linux-x64.tar.gz` | Extract with `tar -xzf`, then run `./tdt --help` |
| Linux AArch64 | `linux-arm64.tar.gz` | Extract with `tar -xzf`, then run `./tdt --help` |

Put the executable in a directory on your PATH to use `tdt` anywhere. The Linux releases target glibc. Interactive login uses Windows Credential Manager or an unlocked Secret Service on Linux. Headless use is supported through environment variables.

**Server requirement** — The game server needs CLI keys v1. Run `tdt status` to check compatibility. Older servers and The Devil's Tables cannot sign in a CLI. Use HTTPS remotely. HTTP is supported on localhost and loopback IPs for development.

Include the port and any proxy prefix in the game API address. TDT's browser pages require a root address. If the API has a prefix, use `tdt host add home https://proxy.example.org/game --web-url https://games.example.org --use` with the web address of that same game. See [proxy setup](docs/commands.md#proxy-setup).

## First session

```sh
tdt host add home https://games.example.org --use
tdt status
tdt auth login
tdt auth status
tdt room list --configurable
```

Sign in to TDT in the browser and create a named, expiring key. Paste it at the terminal's hidden prompt. Use `tdt auth login --no-browser` to print the URL instead. You can revoke a lost key from **CLI keys** in the game's sidebar. `tdt auth logout` revokes the saved key and clears it locally.

Use the room ID from your list. Here the GM prepares room 12 and later reveals map 47.

```sh
tdt room config --room 12
tdt campaign import "Sunken Abbey.devilcampaign.zip" --room 12
tdt library list --room 12
tdt map show 47 --room 12
```

Import pauses for review. Use `--preview` to stage the zip without applying it. The result includes a stage ID and commands for applying or discarding it. Uploading an image leaves it hidden. Showing a map or scene reveals it to the players. Clearing it leaves it visible in the Library.

## Run a session

Check for **GM commands supported** in `tdt status` and a GM role in `tdt room list`. Replace the example IDs with your own. Invitations reserve a username immediately. Keep the returned link private.

```sh
tdt player invite alice --room 12
tdt npc create goblin.json --room 12
tdt npc list --room 12 --json
tdt encounter list --room 12
tdt encounter activate 5 --room 12
tdt calendar advance 3d --room 12
tdt wiki push session-notes.md --room 12
tdt music play "Boss Fight" --room 12
tdt roll "2d6+3" --private --room 12
```

The [GM command guide](docs/commands.md#gm-commands) covers the file formats, room permissions, visibility and confirmations. New GM operations require a game server reporting `cli.gm: true` in `tdt status --json`. Existing keys gain these permissions in rooms their owners run when the server upgrades.

## Install or update a game system

With an admin key, run `tdt status` and look for **system installs supported**. Check the account with `tdt auth status`. The game server must stay running. For example, to install from the server's catalogue and later check for an update, replace `example` with your system ID.

```sh
tdt admin system catalog
tdt admin system install --catalog example
tdt admin system updates
tdt admin system update example
```

Install can replace an existing system immediately. A breaking replacement stops for review and prints release notes and a fingerprint. See the [admin commands](docs/commands.md#server-administration) for ZIPs, repositories, unattended jobs and safe retries.

## Where to look next

- Run `tdt help setup` offline or add `--help` to any command.
- Read the [command guide](docs/commands.md) for room controls, safe imports, scripting and administration. In release archives this file is named `commands.md`.
- Run `tdt docs gm/campaigns --text` for the running server's guide or `tdt docs admin/systems --open` to use your browser.

## Development

Install stable Rust and run `cargo test --locked` and `cargo build --release --locked`. The executable is in `target/release`. The Linux Secret Service dependency builds its D-Bus library from source and needs a C compiler and pkg-config. No TDT checkout is needed for compilation or the Rust tests.

GitHub Actions tests and packages each platform on pushes to main and pull requests. It runs the packaged Linux x64 binary against TDT with temporary accounts, rooms and system releases. The integration job pins the server commit in `.github/workflows/build.yml`. Update that pin when adopting a new server contract and keep the GM scenarios in the test suite. A version tag matching Cargo.toml publishes the four archives and checksums only after all builds and integration tests pass. Versions v0.1.0, v0.1.1, v0.2.0 and versions with a prerelease suffix are marked as prereleases.
