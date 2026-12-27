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

## GM commands

Run `tdt status --json` and check that `cli.gm` is true. A server with only CLI keys v1 can still handle the original room, campaign and media commands. The additional GM routes require a GM seat in the target room. `--view-private` cannot replace that membership. Use `tdt room list` to check your role. A key that already exists gains access to the new operations in rooms its owner runs. Revoke keys you no longer trust before upgrading the server.

Every example uses a numeric room ID. Use `--json` for complete records and machine-readable results. For JSON and Markdown inputs, give a UTF-8 file path or `-` to read stdin. Pass `--room` only once. Each JSON file contains **one object**. Use the fields shown below, without the response wrapper such as `npc` or `page`. Destructive commands ask for confirmation. In scripts pass `--yes` after checking the host and IDs. Run `tdt <command> <action> --help` for options.

### Players and characters

```sh
tdt player list --room 12
tdt player invite alice --room 12
tdt player invitations --room 12
tdt player revoke 9 --room 12
tdt player candidates --room 12
tdt player add 17 --room 12
tdt character create hero.json --room 12
tdt character list --room 12 --json
tdt character show 4 --room 12 --json
tdt character fields 4 fields.json --room 12
tdt character update 4 hero-edit.json --room 12
tdt character portrait 4 hero.webp --room 12
tdt character assign 4 17 --room 12
tdt character unassign 4 --room 12
tdt player remove 17 --room 12
```

Invite a **new username** or add an **existing account ID** from `candidates`. An invitation creates an account and returns a secret, single-use URL. Keep it out of logs. Revoking a pending invitation invalidates the link. Removing a membership leaves the account intact.

`hero.json` can be as small as `{"name":"Vale"}`. Characters start in the unassigned pool unless you specify `"unassigned":false`. To rename one, use `{"name":"Captain Vale"}`. **Supplying `sheet` replaces the sheet**, so start with the full sheet from `character show`. The system definition is in `character list --json`. Assignment requires a player already seated in this room, and linked sheets travel together. `character clear-portrait` removes the image. `character delete` permanently deletes the character. Run delete and unassign only in the home room of the character and any linked sheet.

For a partial change use `character fields` with a file such as `{"hpCurrent":3}`. It changes only existing top-level keys. An array or object supplied as a field replaces that entire value. When you edit an inventory list, changed and removed slots lose their old weapon overrides. Unchanged slots keep theirs unless you also supply the override array.

### NPCs and encounters

```sh
tdt npc catalog --room 12 --json
tdt npc from-catalog "Tin Rat" --room 12
tdt npc create goblin.json --room 12
tdt npc list --room 12
tdt npc reveal 8 --room 12
tdt npc hide 8 --room 12
tdt npc copy-to 8 --room 12 --to-room 14
tdt encounter create "At the gate" --room 12
tdt encounter add-zone 5 "Doorway" --room 12
tdt encounter add 5 combatant.json --room 12
tdt encounter show 5 --room 12 --json
tdt encounter activate 5 --room 12
tdt encounter initiative 5 --room 12
tdt encounter combatant 5 31 change.json --room 12
tdt encounter deactivate 5 --room 12
```

| File | Example input |
| --- | --- |
| `goblin.json` | `{"name":"Goblin","notes":"Guards the gate","statblock":{"hp":6}}` |
| `combatant.json` | `{"kind":"npc","npcId":8}` |
| `change.json` | `{"hpCurrent":2,"conditions":"Dazed","zoneId":3}` |

Use your system's statblock keys from `npc catalog --json`. `npc update ID FILE` needs name and notes. `npc template KEY FILE` also needs a statblock and uses the catalogue's `catalogKey`. `npc clone` makes another copy, `npc spawned` lists live combatants and `npc delete` removes a room NPC. Copying NPCs or items requires matching systems and GM membership in **both** rooms.

For a character or hireling, use `kind` with `characterId` or `hirelingId`. The ID used to edit a combatant comes from `encounter show` and can differ from its source NPC ID. Use `encounter update ID FILE` with `{"display":"map","mediaId":47}` for a map or `{"display":"zones"}` for zones. The encounter map can be seen by players independently of Library visibility. Activating a different encounter requires `--yes` if one is already active.

Other controls include `zone`, `order-zones`, `remove-zone`, `remove`, `side`, `opening-saves`, `clear-saves` and `delete`. Initiative, card actions, reaction turns and DCC round advancement depend on the room's system. Use `tdt encounter --help` for details.

### Wiki and calendar

```sh
tdt room set --room 12 --wiki on --calendar on
tdt wiki folder-create Places --room 12
tdt wiki push gate.md --title "North gate" --folder 2 --room 12
tdt wiki search "North gate" --room 12
tdt wiki show north-gate --room 12 --json
tdt wiki push gate.md --slug north-gate --revision 1 --room 12
tdt wiki legend 47 north-gate --room 12
tdt wiki share north-gate --room 12
tdt wiki unshare north-gate --room 12
tdt calendar show --room 12 --json
tdt calendar advance --room 12
tdt calendar advance 3d --room 12
tdt calendar event event.json --room 12
tdt calendar set-time date.json --room 12
```

A push without a slug creates a new private page. To edit it, pass its slug and the revision you read. A stale save exits with 5. Review the latest page and reconcile your draft before retrying. `wiki update SLUG FILE` accepts fields such as `{"revision":2,"folderId":null,"title":"New title"}`. `wiki list` shows pages and folders. Use `folder-update`, `folder-delete`, `delete`, `from-reference` and `legend MAP_ID --clear` to organize them. Sharing a page and showing its map are independent actions.

An advance moves one segment by default. `2s` moves two segments and `3d` moves three whole days, preserving the segment. Each command posts one time change. Month and segment start at 0, day starts at 1. Use `{"year":1,"month":0,"day":4,"segment":0}` for a date or `{"name":"Eclipse","year":1,"month":0,"day":4,"hidden":true}` for an event. `calendar update FILE` saves the entire `calendar` object including its revision.

### Music, dice and tables

```sh
tdt room set --music on --room 12
tdt music upload battle.mp3 --room 12
tdt playlist create "Boss Fight" --room 12
tdt playlist update 3 tracks.json --room 12
tdt music list --room 12
tdt music play "Boss Fight" --room 12
tdt music pause --room 12
tdt music resume --room 12
tdt music stop --room 12
tdt roll "2d6+3" --private --room 12
tdt roll "1d20" --invisible --room 12
tdt roll --history --room 12
tdt table list --room 12
tdt table show system:toybox TABLE_ID --room 12
tdt table roll system:toybox TABLE_ID --modifier -1 --visibility reveal --room 12
```

`tracks.json` can set `{"trackIds":[20,22,21]}` in playback order. Every ID must be an audio track in this room. An invalid ID cancels the entire edit, including a rename. Play by exact title, filename or playlist name. Use `--track ID` or `--playlist ID` when names overlap. `music tags ID FILE` edits metadata. `music playback FILE` takes `{"trackId":20,"playing":true,"position":0,"repeat":"all","shuffle":false,"playlistId":3}`. Position is in seconds. The server advances CLI playback, including repeat and shuffle, without a GM browser. Files with unreadable durations fall back to browser-controlled advancement. Both `music` and `playlist` support `delete`.

Dice rolls are public by default. `--private` hides the result and `--invisible` also hides the roll notice. `roll --file FILE` takes a game roll object for system-specific options. Matching follow-ups inherit visibility from the original roll. Omit visibility flags and fields when continuing a roll. For tables use the set and table IDs from `table list`. The default `public` posts a generic notice and lets GMs see the result. `private` names the table in the notice, `invisible` sends no notice and `reveal` shares the result.

### Gear and group sheets

```sh
tdt item list --room 12
tdt item create gear.json --room 12
tdt item copy-to room:12:rope --room 12 --to-room 14
tdt group show --room 12 --json
tdt group update group.json --room 12
tdt hireling create hireling.json --room 12
tdt asset create ship.json --room 12
tdt obligation create debt.json --room 12
```

Use a `listKey` from `item list`. A room item might be `{"listKey":"equipment","name":"Rope","cost":"1"}`. `item update ID FILE` replaces a room item and can change its ID. `customise` copies a system item and retires the original. If a matching room item already exists, both entries stay unchanged and the command reports a conflict. `retire` and `restore` change its availability. `delete` removes a room entry.

`item copy-to` rejects the entire batch if a destination item already exists. Use `--replace` to overwrite matching items.

Use `group show` to check which collections the room offers. `group update` merges the supplied top-level state fields and preserves omitted fields. It takes `{"revision":0,"state":{"creed":"Owe nothing"}}`. `group order` takes `{"kind":"hirelings","ids":[8,2]}`. Hirelings, assets and obligations each support `list`, `show`, `create`, `update` and `delete`. Include the revision on edits to detect a conflicting change. Supply complete sheets when replacing `sheet`. Hirelings and assets also support `portrait` and `clear-portrait`.

| File | Example input |
| --- | --- |
| `hireling.json` | `{"name":"Brann","sheet":{}}` |
| `ship.json` | `{"name":"Desdemona","kind":"starship"}` |
| `debt.json` | `{"name":"The Guild","amount":"10k","owedTo":"The Treasurer"}` |

### Room rules, Library and map annotations

```sh
tdt room config --room 12 --json
tdt room set --room 12 --rule tags=on --dice-3d on
tdt tag set npc 8 guards "north gate" --room 12
tdt tag list --room 12
tdt library rename 47 "North gate" --room 12
tdt library set 47 48 --kind map --visible on --room 12
tdt notation add 47 mark.json --room 12
tdt notation list 47 --room 12
tdt notation undo 47 --room 12
tdt room books --room 12
tdt room archive --room 12
tdt room restore --room 12
```

Use the optional rule IDs offered by your system. Repeat `--rule` for multiple changes. Other settings include `--dice-theme` and `--show-other-room-characters`. `tag set` replaces the tag list and `tag clear` empties it. Subjects are `npc`, `character`, `hireling` and `scene` (any Library asset).

A map box uses normalized coordinates, e.g. `{"kind":"box","x":0,"y":0,"width":0.3,"height":0.4,"color":"#e53935"}`. `notation remove MAP_ID ID` deletes one mark. `notation clear MAP_ID` clears the map. Refiling a marked map requires `--discard-map-notations` if it will lose marks. `library delete ID ...` permanently removes the selected assets.

For a room with supplements, `room set-books FILE` takes an object with only `configuration` and `revision` from `room books --json`. Removing modules requires an archived room and `--confirm-removal`. Review the removal first. It permanently deletes associated room content.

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
