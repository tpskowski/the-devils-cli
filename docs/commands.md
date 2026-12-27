# Using tdt

Run `tdt <command> --help` for all flags. In these examples, replace room 12, media 47 and the example system ID with values from your server.

## Hosts and sign-in

```sh
tdt host add local http://localhost:4000 --use
tdt host add home https://games.example.org
tdt host list
tdt host use home
tdt status --host local
tdt auth login
tdt auth status
tdt auth logout
tdt host remove home
```

The command-line `--host` override wins over `TDT_HOST`, then the active name. The active connection is marked with an asterisk. A URL override and a named connection have separate saved credentials. A key is specific to its connection and normalized URL. Removing a host forgets the local credential. To revoke it on the server, log out first or use the browser's CLI keys page.

Settings live in `%APPDATA%\tdt` on Windows or `$XDG_CONFIG_HOME/tdt` (normally `~/.config/tdt`) on Linux. Override the directory with `TDT_CONFIG_DIR`. The CLI stores the verified account ID and a random reference in this directory. Only the OS credential store holds the saved key. Use `tdt auth login --key-stdin` to pipe a key from a secret manager into that store.

Each configuration directory has its own logins. Copying or moving a configuration requires a fresh login at the new location. To use a different account on the same server, add another named connection or log out first. Use a distinct key for each login. Revoking a key on TDT affects every device or script using that same key.

When upgrading from v0.1.0, revoke old saved keys on the game's **CLI keys** page, then create a fresh key for each configuration. The CLI cannot determine which configuration owned an earlier key and leaves those old OS entries untouched. Sign in again and check `tdt auth status`.

The host applies the account and room permissions for each operation. A GM can be a player in another room. A server admin accessing another GM's private content must add `--view-private` to that command. This acknowledges viewing private material and grants no new permissions. A temporary browser elevation never applies to a CLI key.

Login verifies the account before replacing a saved key. Logout removes the local credential even if the server cannot confirm revocation. If that happens, open **CLI keys** in the game and revoke the key there.

### Proxy setup

Use the address immediately before `/api` as the host. For a server at `https://proxy.example.org/game/api/status` whose browser UI runs at `https://games.example.org/`, use these commands.

```sh
tdt host add proxied https://proxy.example.org/game --web-url https://games.example.org --use
tdt status
tdt auth login
tdt docs gm/campaigns --open
```

Use the root address of the same game for `--web-url`. It controls browser links only. The CLI sends API requests and keys to the configured host. If you omit the web address on a prefixed connection, create your key manually from the game's sidebar and paste it into the hidden login prompt. Use `tdt docs gm/campaigns --text` for guides. TDT's browser UI requires a root deployment.

## Prepare and run a room

```sh
tdt status
tdt room create "Friday Night" --system toybox
tdt room list
tdt room list --configurable
tdt room show --room 12
tdt room config --room 12
tdt room set --room 12 --calendar on --music off --wiki on --map-notation on
tdt library upload pier.png --kind map --room 12
tdt library upload handout.md --kind reference --room 12
tdt library list --room 12
tdt library reveal 48 --room 12
tdt library hide 48 --room 12
tdt map show 47 --room 12
tdt map clear --room 12
tdt scene show 49 --room 12
tdt scene clear --room 12
```

`toybox` is the test fixture. Pick an offered ID from `status` on your own host. Joined rooms and configurable rooms can differ. Use `room show` for a joined room's roster and `room config` to see available features. `room set` also takes `--theme <id>` and only sends fields you specify. The Library accepts PNG, JPEG and WebP. Only references accept Markdown. See `tdt docs gm/room-config --open`.

## Campaigns

```sh
tdt campaign import abbey.devilcampaign.zip --room 12 --preview
tdt campaign apply STAGE_ID --host home --room 12 --policy skip
tdt campaign discard OTHER_STAGE_ID --host home --room 12
tdt campaign export --room 12 --out friday.devilcampaign.zip
tdt room create --from-campaign abbey.devilcampaign.zip
```

Use the stage ID returned by preview on the same server and room. Choose apply or discard. Staging uses temporary storage and expires according to the server's policy. An ordinary import combines staging and confirmation. Declining discards the stage. A refusal can leave the stage available for retry. After a network interruption check the room before trying again.

The suggested commands include the selected host and any `--view-private` acknowledgement. Retry commands keep the conflict policy and `--take-room-settings` choice and ask for confirmation again. JSON previews include `applyCommand` and `discardCommand` for reference. Scripts should pass the structured `stage` and `room` values as arguments.

The default conflict policy is `skip`. `--policy replace` prefers incoming content and `--policy add` requests another copy. TDT's import history and per-kind rules decide which records can change. Even with `skip`, a re-import can update material the room hasn't edited. Review required books, which may be enabled permanently. Only use `--take-room-settings` when you want the campaign's room name, switches, calendar and shared group settings.

Creating a room from a bundle takes its settings in one step, with no preview. Supply `--system` for a system-neutral bundle. An export may contain private Wiki pages, so keep it private. Export refuses to overwrite an existing file unless you pass `--force`. It checks the complete ZIP, campaign manifest and entry checksums before replacing the file. Use TDT's server backup procedure for full recovery.

## Automation

Supply `TDT_HOST` as the full URL and `TDT_KEY` through a trusted secret manager. The CLI refuses to send an environment key to a different host. Avoid passing keys in command arguments.

```powershell
$env:TDT_HOST = 'https://games.example.org'
# TDT_KEY is already set by the job's secret manager.
$preview = tdt campaign import abbey.devilcampaign.zip --room 12 --preview --json | ConvertFrom-Json
if ($LASTEXITCODE -eq 0) { $preview.stage }
```

```bash
export TDT_HOST=https://games.example.org
# TDT_KEY is already set by the job's secret manager.
tdt room list --configurable --json
tdt campaign import abbey.devilcampaign.zip --room 12 --preview --json
```

JSON goes to stdout. Errors go to stderr. A preview reports `blocked` if the bundle cannot be applied. For unattended confirmation use `--yes` only after reviewing the target and changes. It also accepts required book additions. A missing prompt response never implies consent.

| Exit | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Local file or other failure |
| 2 | Usage, setup or confirmation required |
| 3 | Authentication or credential store problem |
| 4 | Access denied or resource unavailable |
| 5 | Validation or conflict |
| 6 | Connection, server or protocol failure |

## Server administration

Use a server admin key. Keep the game server running during installation and updates. The server handles validation, compatibility checks, file replacement and registry changes. No restart or direct access to its data directory is needed.

For automation, inject `TDT_KEY` from a secret manager and set `TDT_HOST` to the full deployment URL. For a native game on this machine, the default address is `http://127.0.0.1:4000`. For a container that publishes port 4000 on host port 8400, use `http://127.0.0.1:8400` from the host. Use HTTPS for remote access. Loopback inside a container points to that container.

Check the destination and admin account before making changes. System installs require a server with [TDT #105](https://github.com/tpskowski/the-devils-toys/pull/105). Look for **system installs supported** in `tdt status`, or `cli.systemInstall` in JSON.

```sh
tdt status
tdt auth status
tdt admin system list
tdt admin system catalog
```

### Install or replace

Choose one source. Install runs immediately and can replace an existing system with the same ID. The ZIP lives on the CLI machine. The server downloads repository and catalogue entries using its repository allowlist. The default repository ref is `main`.

```sh
tdt admin system install ./example.devilsystem.zip
tdt admin system install --repo owner/repo --ref release/next
tdt admin system install --catalog example
```

### Check and apply updates

```sh
tdt admin system updates
tdt admin system update example --json
```

`updates` only checks versions. `update` uses the installed ID's saved repository and ref. It applies a newer release under the same version rules as the Systems page. With `--json`, a successful write reports `system.id`, `system.version` and `replaced` on stdout. If nothing was installed, inspect `update.state`. These states exit successfully without writing.

| State | Next step |
| --- | --- |
| `current` | Already up to date. |
| `differs` | The available version may be older. After review, use `tdt admin system update example --reinstall` to allow replacement. |
| `pinned` | Use `install --repo` with a new ref to change the pinned commit. |
| `unsourced` | Install a new ZIP to replace the file installation. |
| `unknown` | Check the installed and upstream version information. |

An unreachable upstream exits with code 6. Check the ref and server allowlist. If a connection drops during a write, check the installed version before retrying.

### Review a breaking release

Install and update never prompt. A breaking replacement stops before writing and exits with code 5. With `--json`, stderr contains `code: "breaking_system_change"` and a `change` object. Review the system ID, versions and `change.notes`. Supply the reviewed `change.fingerprint` to the same command, for example

```sh
tdt admin system update example --acknowledge-breaking "$REVIEWED_FINGERPRINT" --json
```

Never automatically approve the latest fingerprint. If the version, breaking flag or release notes change, review the new release before retrying. See `tdt docs admin/systems --text` for the server guide.

### Availability

```sh
tdt admin system retire toybox
tdt admin system restore toybox
tdt docs admin/operating --text
```

Retirement stops offering a system for new rooms. Existing rooms keep working. Use the host's operating tools for backups and recovery.
