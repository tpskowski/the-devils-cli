# The Devil's CLI

**First release proposal for `tdt`**

Give a GM a short path from a campaign zip to a running table. They should be able to check the destination, see what an import will change, apply it, and put a map in front of the players. Give admins a smaller set of tools for managing the game systems those rooms run on.

[First session](#a-gms-first-session) · [Hosts](#connecting-to-a-server) · [Sign-in](#sign-in-decision) · [Access](#what-each-user-can-do) · [Commands](#first-release-commands) · [Help](#help-that-gets-a-gm-unstuck) · [Delivery](#delivery-order-and-acceptance-tests)

Build a standalone Rust executable named `tdt`. Use GitHub Actions to test and package releases for Windows and Linux on x64 and ARM64. Use the running game's HTTP API. Keep validation, permission checks, imports and live updates in TDT. The CLI needs neither a checkout of the game nor access to its data directory.

## A GM's first session

These are proposed commands. In this example, the server returns room 12 and map 47.

```sh
tdt host add home https://games.example.org --use
tdt status
tdt auth login
tdt auth status
tdt room list --configurable
tdt room config --room 12
tdt campaign import "Sunken Abbey.devilcampaign.zip" --room 12
tdt library list --room 12
tdt map show 47 --room 12
```

The import pauses for review. A GM preparing next week's game can stop after the import. Showing the map is a separate, player-visible action.

```text
home · https://games.example.org · signed in as sam
Room 12 · Friday Night · GM
Sunken Abbey v2 · matches the room's system

Maps         3 new    1 conflict
NPCs         8 new
Storage      84 MB needed, 620 MB available

Skip conflicts. Keep this room's settings.
Apply to Friday Night (12)? [y/N]
```

## Connecting to a server

- `tdt host add <name> <url> [--use]`, `host list`, `host use <name>` and `host remove <name>` manage named connections. Use the game URL a player opens, including any proxy base path. For local development that can be `http://localhost:10666`. A directly served game defaults to `http://localhost:4000`.
- Resolve the destination in order from `--host <name-or-url>`, `TDT_HOST`, then the active connection. A one-off override never changes the saved selection. With no destination, print the setup command. Never guess a server for a write.
- Save names, base URLs and the active selection in the user's config directory. Bind stored credentials to both the connection and its normalized URL, including scheme, port and base path. Changing the destination requires fresh authentication. Reject embedded credentials, queries and fragments. Require verified HTTPS for remote connections, with HTTP allowed on loopback for local development. Refuse redirects on authenticated requests. See [bearer token transport guidance](https://datatracker.ietf.org/doc/html/rfc6750#section-5.3).
- `tdt status` works before login. Show the selected URL, reachability, setup state, available system IDs and CLI compatibility. Diagnose an HTML response, a proxy error or an unsupported server before asking for a key.
- Require a numeric `--room` for commands targeting an existing room. Show the host, account, room name and ID before confirmation. Never infer a write target from a partial name or the last room visited.

## Sign-in decision

**Start with personal API keys and open the browser to create one.** In the TDT checkout reviewed (`a922556`), `server/src/auth.ts` authenticates a session cookie. The game and The Devil's Tables share `session-routes.ts`. There is no key issuer or browser-to-CLI handoff. Both choices need server changes.

1. `tdt auth login` opens the selected game's proposed **Account → CLI keys** page at `/account/cli-keys`, or prints the URL with `--no-browser`. Sign in normally, name a key, choose an expiry and paste the key into a hidden prompt. The CLI never asks for the account password or reads browser cookies.
2. Verify with `GET /api/me`, show the username and account role, and save the key in the OS credential store. `tdt auth status` checks the live identity. If secure storage is unavailable, explain how to use a temporary environment key. Never silently save a plaintext key.
3. For scripts, accept `TDT_KEY` only alongside an explicit `TDT_HOST` URL. Refuse a conflicting host override. Support `auth login --key-stdin` for provisioning from a secret manager. Keep credentials out of arguments, URLs, diagnostics and JSON output.
4. `tdt auth logout` revokes the current saved key and removes it locally. Distinguish a failed remote revocation from success and link to the key page. Removing a connection also clears its local credential. Manage environment-supplied keys at their source and revoke them in the web app.

**Later, if copy and paste proves awkward**, add browser approval with a short code. The CLI displays the code, the signed-in user approves it, and the CLI polls for the same kind of credential. This needs pending requests, expiry, denial, rate limits and one-time redemption. Keep it out of the first release and retain key input for automation. See the [device authorization flow](https://www.rfc-editor.org/rfc/rfc8628.html#section-3).

### Work required in The Devil's Toys

| Proposed change | Contract |
| --- | --- |
| Game server discovery | Add a game-only `cli` field to `GET /api/status` with protocol version and supported login methods. Both applications serve status today. If the field is missing, suggest checking the game URL or upgrading TDT. |
| Key management | Add an account page and session-only `GET/POST /api/account/cli-keys` and `DELETE /api/account/cli-keys/:id`. Protect changes against cross-site requests. Store only the secret's digest alongside owner, label, creation, expiry, last use and revocation metadata. Return the secret once on creation. |
| Game API authentication | Accept `Authorization: Bearer <key>` only on the game routes used by the CLI and `DELETE /api/cli-keys/current` for self-revocation. Resolve the current account into the existing `req.account`. Reject invalid or mixed credentials. Leave the Tables server, WebSockets and browser session handling unchanged. |
| Account lifecycle | Add an idempotent schema change in `server/src/db.ts`. Revoke keys on password reset, including local account recovery, and cascade account deletion. Record key ID and acting account for management changes without logging secrets. |

## What each user can do

Use the existing route checks for every request. A key identifies an account. It carries no independent GM or admin grant. Check account and room permissions again on the next request, including between preview and apply. Help may explain permissions without disclosing inaccessible rooms.

| Question | Server authority | CLI behaviour |
| --- | --- | --- |
| Which rooms have I joined? | `GET /api/rooms` | `room list` shows memberships and the caller's role in each. A GM account can be a player elsewhere. |
| Which rooms can I prepare? | `GET /api/room-config/rooms` and `GET /api/room-config/:id` | `room list --configurable` includes archived rooms. `room config --room 12` marks disabled sections. GMs get rooms they run. Admins acknowledge private rooms with `--view-private`. Player membership takes precedence on current TDT main. |
| Can I change the table? | The action's own route | Settings and media use `roomAccessRole`. Campaigns use `requireRoomConfig`. Invitations and encounter activation require actual GM membership. Configuring a room never joins it. |
| Can I manage the host? | `requireSystemAdmin` on `/api/admin/systems` | Everyone can see offered systems in status. Detailed inventory and lifecycle commands require an admin. |

Keep the server's filtering and indistinguishable 404 responses intact. A player can use identity, joined-room reads and guides. Never fetch broader records to filter them locally, or decide access from a cached account role.

## First-release commands

The following routes already exist under `/api`. Add commands in the order a GM would use them. Apart from authentication and discovery, the first release needs no new game operations.

| Task | Example after `tdt` | Existing API |
| --- | --- | --- |
| Create a room on an offered system | `room create "Friday Night" --system toybox` | `POST /rooms` |
| Inspect a joined room | `room show --room 12` | `GET /rooms/12` |
| Change selected settings | `room set --room 12 --wiki on --calendar on` | `PATCH /rooms/12` with only the named fields |
| Bring in a campaign | `campaign import abbey.devilcampaign.zip --room 12` | Stage, review and apply as described below |
| Export prepared material | `campaign export --room 12 --out friday.devilcampaign.zip` | `GET /rooms/12/campaign/export` |
| Start a new room from a campaign | `room create --from-campaign abbey.devilcampaign.zip` | `POST /rooms/from-campaign` |
| Prepare the Library | `library list --room 12`, `library upload pier.png --kind map --room 12` | `GET` and `POST /rooms/12/media` with multipart `file` and `kind` on upload |
| Reveal or hide an asset | `library reveal 47 --room 12`, `library hide 47 --room 12` | `PATCH /rooms/12/media/47/visibility` |
| Run a scene or map | `scene show 23 --room 12`, `map clear --room 12` | `PATCH /rooms/12/scene` or `PATCH /rooms/12/map` with `mediaId` set to an ID or null |
| Check installed systems | `admin system list`, `admin system updates` | `GET /admin/systems` and `GET /admin/systems/updates` |
| Change new-room availability | `admin system retire toybox`, `admin system restore toybox` | `POST /admin/systems/:id/retire` or `POST /admin/systems/:id/restore` |

`toybox` is a test fixture. Real hosts supply their own system IDs through `tdt status`. Library uploads start hidden. Showing a map or scene also reveals it. Clearing the active selection leaves it visible in the Library. Make those effects explicit in help and output. Confirm system retirement with the host and system name and explain that existing rooms keep working.

### Campaign import and recovery

1. **Stage.** Stream the zip as multipart field `campaign` to `POST /rooms/:id/campaign/stage`. Use the server's preview, including prior imports, conflicts, preserved entries, space, warnings and any permanent rule additions. Stop on insufficient space, incompatible rules or asset profile errors. Staging uses temporary server storage and leaves the room unchanged.
2. **Review.** Default to `--policy skip` and preserve room settings. Offer `replace` and `add` explicitly. Explain that `--take-room-settings` can also change the calendar and shared group sheet. Required books can be enabled independently of this flag. The server's import history determines actual updates, so preview counts are estimates.
3. **Apply or cancel.** Confirm the target and choices before `POST /rooms/:id/campaign/:stage/apply` with `{policy, takeRoomSettings}`. Print the server's added, replaced, unchanged and skipped counts with reasons. On cancellation, discard with `DELETE /rooms/:id/campaign/:stage`.
4. **Resume.** `campaign import ... --preview` stops after staging and returns the stage ID. Print `tdt campaign apply <stage> --host home --room 12` and `tdt campaign discard <stage> --host home --room 12` with the actual ID and destination filled in. Apply refreshes the preview with `GET /rooms/:id/campaign/:stage` first. A stage belongs to its room and can expire. On refusal, preserve it for a corrected retry. If a connection drops during a write, report the uncertain outcome and tell the GM how to inspect the room before retrying.

**Creating from a bundle** is a single write with no server preview. Explain that the new room takes the bundle's settings and confirm before uploading. A system-neutral bundle needs `--system`. If a named system is missing or retired, point to the admin guide.

**Exporting** writes to a temporary file and renames it only after a complete download. Refuse to overwrite an existing file without explicit consent. Warn that the archive can include private Wiki pages. It moves prepared content and cannot restore the whole server.

## Help that gets a GM unstuck

`tdt` or `tdt --help` should work offline and lead with connecting, signing in, listing rooms and previewing a campaign. Group the rest by task, with administration last. Every subcommand's `--help` includes its prerequisites, defaults, player-visible effects, a working example and a route to the relevant guide.

```text
tdt campaign import <zip> --room <id> [--preview] [--policy skip|replace|add]
                    [--take-room-settings] [--yes]

Requires Room Config access. Preview uploads the zip without changing the room.
By default, review before applying, skip conflicts and keep room settings.

  tdt room list --configurable
  tdt campaign import abbey.devilcampaign.zip --room 12 --preview
  tdt docs gm/campaigns
```

`tdt docs gm/campaigns` prints the selected host's `/help/gm/campaigns` URL. `--open` opens it and `--text` reads the corresponding guide page from authenticated `GET /api/help`. Also link to `gm/room-config`, `gm/at-the-table`, `admin/systems` and `admin/operating`. Package a local `tdt help setup` covering host selection, key creation, proxies and missing credential stores, so login trouble never requires login to resolve.

Ship a CLI guide in each release archive. Cover installation, switching between servers, a complete import and recovery example, and scripting in PowerShell and Bash. Use the generated `--help` reference for flags and link to the running host's guides for game behaviour.

| Failure | Useful next step |
| --- | --- |
| 401 or expired key | Show the host and suggest `tdt auth login`. |
| 403 or unavailable room | Explain the action's required role. Suggest `tdt room list --configurable` for imports. Never infer that a hidden room exists. |
| 409, 413 or failed validation | Surface the server's reason. Distinguish a system mismatch, upload size limit and remaining storage. Point to the campaign guide for splitting a bundle. |

For automation, keep results on stdout and prompts, progress and diagnostics on stderr. `--json` emits stable, machine-readable data and never prompts. With JSON or no terminal, require an explicit `--yes` for confirmation steps or `--preview` to stage only. Never retry a write automatically. Document exit codes for success (0), general failure (1), usage or missing confirmation (2), authentication (3), denied access (4), conflict or validation (5), and connectivity (6).

## Delivery order and acceptance tests

1. **Connect and identify.** Ship TDT key issuance, revocation and discovery alongside CLI host selection, login, status, room lists and offline help. Test two hosts with matching room IDs, a wrong port, an old server, revoked keys, password recovery and unchanged browser sign-in.
2. **Prepare a room.** Add creation, configuration and campaign workflows. Against a disposable TDT instance with `toybox` and `plainbox`, verify cancellation, expiry, re-import, incompatible systems, interrupted transfers and lost access between stage and apply. Assert that preview leaves room content untouched.
3. **Run the table.** Add Library, scene and map commands. Verify visibility in a connected player's browser. Exercise one account as GM in one room and player in another, plus an admin who never joined either.
4. **Operate and release.** Add system inventory, updates, retirement and restoration. Verify a GM is refused. Run the packaged executable through the quickstart, parse JSON in a script, check help examples and resolve guide links against TDT's help payload.

5. **Install systems (v0.2.0).** Support file, repository and catalogue installs and updates by ID. Exercise TDT's breaking-release acknowledgement, file and registry preservation on failure, and updates with existing rooms.

**Next candidates** are invitations and membership, NPCs and encounter activation, calendar, playlists and Wiki. Keep server startup, backups and locked-out account recovery in the existing host tools. A GM should be able to complete the first-session example before expanding the command set.
