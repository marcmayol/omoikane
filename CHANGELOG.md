# Changelog

What changes in each version of Omoikane. The release workflow publishes the section of each version as the notes of its GitHub Release, and won't publish a version that has no section here. Every section ends with **Compatibility**: which versions it understands and which ones understand it.

How it works is in [docs/](docs/).

## 1.24.1 (2027-01-02)

### Fixed
- A memory with data nested 126 levels deep, once forgotten, was missing from the `omoi export` copy without a word, and `omoi restore` refused to bring it back. With 127 levels its data stopped being read while still live. Both are now read, exported and restored whole.
- If something in the trash can't be read, `omoi export` stops and says which memory it is, instead of leaving it out of the copy silently.

### Changed
- A memory's data can have up to 100 levels of nesting; deeper is refused when saving. Until now 127 were accepted, more than could be read back.

### Tests
- The CI no longer runs the same commit two or three times (branch, pull request and tag), nor when only text changes. Macs are used for `master`, releases and pull requests from forks, and a run that failed only because GitHub had no free Mac is run again by itself.

### Compatibility
- Schema 10, unchanged. The export and sync formats don't change. Only a copy, or a sync line, that carries data of 126 or 127 levels needs 1.24.1 to be read whole: an earlier version refuses that copy and skips that line.

## 1.24.0 (2027-01-01)

### Added
- `omoi export` says, when it ends, which of the memories it wrote hold what looks like a secret or characters nobody sees, in its three formats (JSONL, `--obsidian`, `--okf`). It looks at every field of a memory each format writes: also the data, the evidence, the tags, the paths and, in the JSONL, the history, the verdicts and the trash. It never shows the secret. The export goes on, ends with code 0 and its file doesn't change. With `--json`, `--obsidian` and `--okf` give it in `warnings`. With `--encrypt` it says nothing. Details in [docs/memory-care.md](docs/memory-care.md#before-sharing-a-copy).

### Fixed
- In Review, saying that what looks like a secret in a memory's text is fine also silenced the warning about its history. They are now separate: the history shows up afterwards, and can be dismissed too.
- Saying in Review that the history and data of a memory are fine no longer covers data added later: the warning comes back when the memory changes.
- `Cargo.toml` asked for Rust 1.88, but two dependencies need a newer one (`candle-core`, 1.94), so building with an older Rust failed with an error that didn't say why. It now says 1.94.

### Security
- Updated `tiny_http` (RUSTSEC-2026-0729, RUSTSEC-2026-0730), `serde_json` (RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659) and `ctutils` (RUSTSEC-2026-0385). We found no way to reach any of them through Omoikane; `ctutils` comes in with sync's encryption and goes up as a precaution.
- The CI checks the dependencies for known vulnerabilities every day, and that the oldest Rust in `Cargo.toml` builds it.

### Tests
- The CI now runs the two tests of the meaning model with the model `omoi` installs, on the three systems. Until now they were skipped and showed as passed.

### Compatibility
- Schema 10, unchanged. The export and sync formats don't change.

## 1.23.1 (2026-12-23)

### Security
- A key made only of lowercase letters and digits (Twilio, Datadog, Cloudflare's global one, Heroku, Algolia…) was saved as written unless a known name and a `:` or `=` came right before it. «El token de Twilio: …», `Authorization: Bearer …`, `curl -u ACCOUNT:…`, `CLOUDFLARE_KEY=…` or a table row let it through. The detector now also uses nearby words, the preceding line and the memory's title to identify these keys. What 1.23.0 said (that only the ones with no name before them stayed) was wrong.
- When a closer word says it is something else («the commit», «hash», «id», «public key»), it is left: it is not a key. One with nothing around that names it is also left, since it is the same as a hash.
- Improved redaction of base64 keys containing `/` or `+` that were previously only partially redacted.

### Compatibility
- Schema 10, unchanged. Review looks again at every memory once after updating, history included, and shows the ones that hold one of these keys. Nothing saved is changed on its own.

## 1.23.0 (2026-12-23)

### Added
- `forget` says what it leaves behind, in `consequences`: the memories whose `[[links]]` break, the ones that hold again or come off hold, and the skills left without their memory. With `dry_run: true` (`omoi forget --dry-run`) it only says it. `update` says it too when it removes a tag others link by, or absorbs a memory.
- `omoi verify --protect on` protects the memories you verified from agents. It is off by default. With it on, a new text or a `forget` from an agent is left as a proposal, and what would supersede, contradict, move or hide the memory is refused, with nothing written. Only a person turns it on or off. Details in [docs/saving.md](docs/saving.md#protecting-them-from-agents).
- `omoi proposals` lists what agents proposed, with its diff, and accepts (`--verify` to vouch for the new text in the same step) or rejects it, with a reason the agent is told if it insists. The web view has the same in Review. The session start, `context`, the agents' `get` and `omoi doctor` say how many are waiting.
- With the protection on, when sync leaves a verified memory behind a newer one with the same `topic:` key, it no longer marks it as superseded: the pair goes to Review.

### Changed
- The web view makes your changes through its own routes, `POST /api/tool/<update|forget|remember>`, with the page's token. `POST /tools/<name>` still works as before for scripts, and counts as an agent.
- With the protection on, and only then, `POST /api/split`, `/api/redact`, `/api/contradiction` and `/api/restore` need the web view's `Origin` and token.
- Merging a project, moving it and changing its space are now one transaction each: if something fails halfway, nothing is left half done.

### Security
- The automatic cleanup closed an open decision when a later memory with the same `task:` tag was resolved, even in another client's space, and wrote that memory's title in the answer. It now looks only in the decision's own space and at the global memories.
- Redaction missed keys and webhooks of a fixed shape: DigitalOcean, Supabase, age, New Relic, Riot, Square, NuGet, Mailchimp, Dynatrace, Amazon MWS, Braintree, the webhooks of Discord, Teams and Zapier, and the signature of Azure URLs. They are redacted when saving, also if an invisible character cuts them in two, and Review shows the ones saved before, history included.
- What looks like a secret in a project's documentation (`omoi docs`) reached the agent as written. It is now redacted in what recall brings; the files don't change.
- A memory could write `</system-reminder>` in what the hooks give the agent, and pass what follows for a message of the agent's own system. It is now neutralized like `</omoikane>`, also with spaces or invisible characters inside, and so are file names and folders.
- Characters nobody sees (Unicode tags, direction controls, runs of selectors, zero-width ones) and terminal codes reached the agent, where they can hide an order. The recall, the tools' answers and errors, and what `omoi` prints leave them out; Review warns about the memories that hold them (`hidden_text`), and no skill is written from one. The stored text doesn't change. Found by running [garak](https://github.com/NVIDIA/garak) against Omoikane.

### Fixed
- `update` with a new text for a verified memory, together with evidence, data or a review reason, says that it is no longer verified. Before, the notice (and the one about redacted secrets) was lost.

### Compatibility
- Schema 10, unchanged. With the protection off, the tools answer what 1.22.2 answered, plus `consequences` when there are any and, when something was left out of an answer, one more text block and `_meta.hidden_text`.
- An earlier version opens the same database and ignores the protection: with it, an agent changes a verified memory directly. The option and the proposals stay where they were; the ones on a memory whose text that version changed show as out of date.
- The protection and the proposals are of each database and don't travel with sync. What was decided on another computer (a forget, a new text, a verdict) still applies here, verified or not.

## 1.22.2 (2026-12-21)

### Fixed
- `remember` and `update` no longer fail with a bare "missing field `kind`" when an agent sends evidence in a slightly different shape: `type` instead of `kind`, `text` instead of `detail`, a single object, or text («tested: what came out»). What still can't be understood says which piece and which field is missing.
- The session start, `search` and `recent` showed the beginning of a `status` memory. When it is kept by adding entries at the end, that is its oldest part. They now show what was added last, which is known from its history. A status that was rewritten still shows its beginning.

### Changed
- A `status` memory over 4,000 characters asks the agent, when it saves it, to rewrite it with how things stand now. The previous text stays in its history. The instructions to agents say so too: in one real database, 348 of 470 updates only added text, and the longest status had reached 43,000 characters.

### Compatibility
- Schema 10, unchanged. Nothing is rewritten on its own.

## 1.22.1 (2026-12-07)

### Security
- Review, «Redact» and sync also cover what a memory keeps in `extra` under keys this version doesn't know (written by a later version, or by hand). Before, a secret there gave no warning, survived «Redact» and left the machine as it was. Review names that place "other data". The keys this version writes without free text (`verified`, `provenance`, `valid`) are not scanned.

### Development
- The CI runs the plugin's tests on Windows as well as Linux.
- The sync test for secrets around the text (1.21) looked for them in the repository's files, which are encrypted, so it could never fail. It now checks what reaches the other machine.

### Compatibility
- Schema 10, unchanged. Review rescans every memory once after updating, as after any version change.

## 1.22.0 (2026-12-06)

### Security
- Review warns about a memory whose text is clean but whose history still holds something that looks like a secret: an earlier version, the reason of a change, or its data, review reason or evidence (`history_secret`, «Secrets in the history» in the web view). «Redact» now cleans all of those, data and evidence included. It is checked incrementally (only memories whose stamp changed since the last review), so the start of a session stays fast.
- When «Redact» cleans only the history (the text was already clean), the memory gets a new stamp, so sync carries the clean history to your other machines too. Before, they kept the secret in their copy of the history.
- `omoi doctor` counts the memories with a secret left only in the history too.

### Other agents
- Codex: `omoi setup codex` registers a `PreToolUse` hook for `apply_patch` (5 s timeout). Before a patch, the memories of the files it updates, adds, deletes or moves come in, as Read/Edit/Write bring them in Claude Code: at most 3 per file and 6 per patch, once per session. Shell commands are left out because they don't say which files they read. An existing `hooks.json` gets the hook with `omoi setup codex` or when 1.22 installs; approve it once with `/hooks`.
- Copilot CLI passes only `PATH` and a few system variables to MCP servers, like Codex. `omoi setup copilot` now writes Omoikane's variables in the server's `env` as `${NAME:-}`, so `remember` uses the same database as the hooks. Values you already set stay as they are.
- Gemini CLI drops variables whose names look secret from the MCP server's environment (`OMOIKANE_AUTHOR`, because of `AUTH`), and on GitHub Actions it drops every one not allowed. `omoi setup gemini` adds Omoikane's to `security.environmentVariableRedaction.allowed`.
- An `OMOIKANE_DB`, `OMOIKANE_HOME` or `OMOIKANE_MODELS` that arrives as an unexpanded reference (`${OMOIKANE_DB}`, `${OMOIKANE_DB:-}`, `$OMOIKANE_DB`) counts as not set. Before, `omoi` created a database with that name in the current folder.
- Which agents pass these variables to the MCP server, and how that was checked: [docs/agents.md](docs/agents.md).

### Documentation
- The README shows the public benchmarks (LongMemEval, LoCoMo) next to mnem and MemPalace, all run on the same PC with the same model, EmbeddingGemma 300M: a tie on LongMemEval, ahead on LoCoMo. BENCHMARK.md gets that column and a corrected MemPalace figure (0.462 at R@5 on LoCoMo, not 0.508, which was its "any" score).

### Development
- The CI runs the Claude Code plugin's checks on every push and pull request: a new `plugin` job installs the Claude Code CLI at a pinned version (2.1.337) and runs `claude plugin validate --strict .` and `claude plugin test .` (the `hooks/*.test.ts` tests). Neither needs a login, so the job has no secrets.

### Compatibility
- Database schema (10) unchanged; sync lines and `omoi export` unchanged, so 1.22 and every earlier 1.x sync with each other.
- `omoi setup codex` adds a `PreToolUse` entry to `~/.codex/hooks.json` (approve it once with `/hooks`); `omoi setup copilot` adds Omoikane's variables to its server's `env`; `omoi setup gemini` adds Omoikane's names to `security.environmentVariableRedaction.allowed`. Nothing else in those files changes.

## 1.21.0 (2026-12-06)

### Security: what a security audit and a second code review found
A full security audit of 1.20.6 (`security-audit` workflow, 20 confirmed findings, each reproduced locally and checked by an independent reviewer) and a second outside code review (29 points) were fixed here, each with a regression test. Nothing was critical or high.

**Clients stay apart (spaces).**
- `omoi import` of someone else's `omoi export` no longer moves your projects into a client space, creates global or pinned memories, or applies forget marks and trash. `omoi export` now signs its end line with your seal key, so your own copies (and any file into a new, empty database) still import as they are; any other file only adds memories and says how many lines it left out. `--trust-file` applies a file as it is anyway (ignored inside a coding agent's shell). Your own exports from before 1.21 need `--trust-file` to go into a database that already has memories.
- From a client's project, an agent can no longer make a client memory global with `update` (`project: ""`): its history would have become readable from every other client. The person can still do it from the home folder or the terminal, and then the memory's history stays on this machine.
- `skill` list/refresh no longer follow a `SKILL.md` header to another space's memory (only full ids, only in scope), and skill files are never written through a symlink or junction.
- Trash entries arriving through a client's sync repository get the same space checks as memories.
- The session diary from a project without a space no longer shows home-folder sessions that recalled clients' memories.
- An unknown space name no longer lists every space; ids from another space answer like ids that don't exist.
- The reason of an edit to a trade memory now goes through the leak check.
- The panel's Run button only acts on the panel's own space, and `--force` only from a panel started in the home folder.
- `remember` with another space's project is refused before looking for duplicates there.

**Installing and updating.**
- The Claude Code plugin checks the release's Ed25519 signature itself (a small verifier in TypeScript, tested with the RFC 8032 vectors), on the same `SHA256SUMS` bytes it takes the checksum from. It no longer needs OpenSSL and installs nothing if the signature doesn't match. It runs every tool by its absolute path.
- `install.sh` and `install.ps1` check the signature with OpenSSL 3 or Node and refuse to install if neither is there; `OMOIKANE_INSECURE_SKIP_SIGNATURE=1` installs with the checksum alone and says so.
- On Windows, `omoi setup claude` and `omoi upgrade --on/--off` (and the step after an automatic update) could run a `claude.bat` sitting in the current folder. `claude` is now looked up only in absolute PATH entries and run from the home folder.
- The release workflow: every third-party action pinned to a commit SHA, read-only permissions except the publish job, and each package's digest checked before signing.
- Update tags are validated strictly (`vX.Y.Z`).

**What comes from other people (sync, imports) is shown as data.**
- Recall puts every memory field through the same quoting as the rest of the block and on one line: a synced author, path or text can no longer add lines such as a fake «[preference, verified]» or close the `<omoikane>` block. Procedures from someone else say whose they are.
- Control characters (terminal escape sequences) in titles, paths, tags and authors are replaced when saved, and the CLI never prints them.
- The panel only links evidence URLs that are `http(s)`, and the server drops other schemes and `user:password@` from evidence that arrives by sync.
- The panel sends anti-framing headers and a Content-Security-Policy (scripts with a per-load nonce), refuses cross-site and Host-less requests, and `GET /api/memories` no longer writes (the clean-up runs at start and on the new `POST /api/cleanup`).

**Secrets.**
- Values under secret-named keys in a memory's `data` (`password`, `token`, `api_key`…) are redacted; so are Hugging Face tokens (`hf_…`), AWS secret access keys and values after names such as `*_SECRET=`, change and verdict reasons, and credentials in evidence URLs.
- The sync export's second layer also covers `data`, evidence, review reasons, change reasons and verdict reasons.
- Redact cleans the memory and its whole history in one transaction, also when only the history had the secret, and the redaction now reaches the history of the other machines.

**Sync.**
- A non-UTF-8 or oversized file pushed to the repository no longer stops the sync; a line that failed to apply for a local reason is read again next time (`ficheros_reintento` in the status).
- Verdicts stamped more than an hour in the future are refused, and your decision always replaces one stored earlier.
- Git runs with a protocol allow-list (no `ext::`), and the clone's fixed files and folders are never read or written through symlinks.

**Agents.**
- Codex starts MCP servers with only a few system variables, so with `OMOIKANE_DB`/`OMOIKANE_HOME` set the hooks and the MCP tools could use different databases. `omoi setup codex` now adds `env_vars` with Omoikane's variable names to `[mcp_servers.omoikane]`; an existing configuration gets it when 1.21 installs.
- Codex hook events with `"transcript_path": null` were read as empty, losing the session and the prompt (found by Codex's own hook test).
- The OpenCode plugin keeps the conversation in `<OMOIKANE_HOME>/opencode-transcripts/` (owner-only) and deletes it after use, instead of leaving it in `/tmp`.
- `omoi setup` recognises its own MCP entries and hooks exactly (a decoy line no longer counts as installed), and always quotes the binary path in hook commands.
- The code-drift `git log` and the release-watch `git tag` run with signature checking and fsmonitor off: a repository's own `.git/config` can't make them run a program.
- Session end reads the transcript once (at most its last 64 MiB). Milestones such as "last commit" are only taken from commands that succeeded.

**Smaller ones.**
- OKF and Obsidian exports refuse to write through symlinks or junctions in the destination.
- The OKF/Obsidian YAML parser refuses duplicate keys and accepts apostrophes inside inline lists.
- `search` with `as_of` or tags no longer misses results ranked after the first candidates.
- `omoi model clean` only deletes Omoikane's own model installs (it used to delete the meaning model and any other folder there) and lists what it left.
- Backup pruning only touches the daily copies; impossible validity dates are ignored by session start like everywhere else; the semantic service only serves the databases it should, caps request lines and checks its token in constant time; `serve --open` never sends the token to a port it can't verify is ours; the meaning status no longer reports 0 memories when counting fails.

### Compatibility
- Database schema (10) unchanged. Sync lines and `omoi export` only gain optional fields (`sig` in the export's end line), which earlier 1.x versions ignore, so 1.21 and every earlier 1.x sync with each other.
- Behaviour changes to know: imports of other people's files are restricted (see above, `--trust-file`); the installers refuse to install without a signature checker; Run in a space-scoped panel refuses other spaces and `--force`; `/health` answers without the token (it returns only `ok` and the version).
- `omoi setup codex` changes `~/.codex/config.toml` (one `env_vars` line in Omoikane's own table; nothing else).

## 1.20.6 (2026-12-06)

### Fixes from an outside review
An independent review of 1.20.1 (code read and installed, with tests) found these; each fix has its test.
- **Daily backup.** A copy that failed (a full disk, a locked folder) still marked the day as done, so no session tried again until the next day, and the trash was purged before the copy. Now the day is marked only once the copy is made, a failure is retried by the next session, and the purge comes after the copy. A new copy is written under a name of its own and put in place with one rename: the good copy of the day is never deleted first, and two sessions starting together don't share a temporary file.
- **Obsidian export.** A note edited in Obsidian that can't be read (its YAML header broken by hand, not UTF-8, over 1 MB) was overwritten by the next export. Now it is kept as it is, and if the vault can't be looked at nothing is written.
- **Updating on Windows.** The new binary is copied whole next to the old one and then put in place with two renames, so a cut copy never leaves `omoi.exe` half written; if putting it back fails too, the error says where each binary is.
- **Release signature when installing.** `install.sh`, `install.ps1` and the Claude Code plugin's first download now also check the Ed25519 signature of `SHA256SUMS` (as `omoi upgrade` already did) with OpenSSL 3 when the system has it (on Windows, the one Git brings). Without it they say so and check the checksum alone, as before.
- **Agent setup.** `omoi setup <agent>` said all was well when the MCP entry pointed to an `omoi` that had been moved or reinstalled elsewhere; now it repairs that entry (only the `command`) and leaves a working one alone. `omoi setup claude` says when the plugin is installed but disabled, with the command to turn it on, instead of "nothing to do".
- **Drafts in the panel.** What you write while editing a memory was kept in the browser's `localStorage`, which outlives the browser, and without the secret check that saving applies: a key pasted and left unsaved stayed in Chrome's files. Now drafts live only in the tab (`sessionStorage`, gone when the browser closes), and one that looks like it holds a key, a token or a password is kept only in the open page. Drafts left by earlier versions move to the tab once and are erased from `localStorage`.
- **Documentation index.** A subfolder that couldn't be read during a refresh made its files count as deleted; now the refresh counts as incomplete and keeps them.
- **Sync notice.** The "sync has been failing for N h" notice at session start only looked at the personal repository; a profile that syncs only spaces is warned too, naming the space.
- **Agents without a session id** shared "already shown in this session" under an empty key: one could hide from another a memory it never showed. Without an id nothing is recorded as shown.
- **Smaller ones.** An unreadable trash history stops the export with the memory's id instead of exporting it empty. An import whose dates can't be set keeps the memory and goes on. Panel request bodies are capped at 32 MB. A damaged tokenizer cache is refused and rebuilt instead of trusting its sizes. The plugin module type-checks cleanly (no `setTimeout`: it uses the engine's clock) and declares `github.com` as its network host. A CLI test no longer depends on the agent that runs it.

### Compatibility
- Nothing that is stored or exchanged changes: database schema (10), sync, exports, MCP and HTTP are the same as in 1.20.5, so 1.20.6 and every earlier 1.x sync with each other.

## 1.20.5 (2026-12-05)

### Validity in time: what held on day X
A memory said when it was written, not when it was true. Now it can carry when it holds in the world: `valid_from` and `valid_until` (days `YYYY-MM-DD`, both included), in `remember` and `update` over MCP, `--valid-from` / `--valid-until` in the CLI and the "Valid from / until" fields when editing in the panel ([how it works](docs/memory-care.md#validity-in-time)). A memory without dates holds always, as before.
- **Recall** stops offering as current what no longer holds or doesn't hold yet, on each message and in the preferences and pinned memories at session start. They are left out before the per-message cut, as on-hold ones since 1.19, so they never take a relevant memory's place. The recall line now says why each skipped memory stayed out: already shown in this session, on hold, or not valid today.
- **`search`** still finds them, behind what holds today (×0.9, in `--explain` as "not valid today") and with a note ("no longer valid: it held until 2020-06-30"). With **`as_of`** (`--as-of` in the CLI) it returns only what held that day; its numbers count apart the ones that matched but held on other days (`X-Omoikane-Dropped-Other-Day` over HTTP).
- **History, not duplicates**: two memories that held on days with none in common ("Ana runs the servers until June", "Luis from July") are no longer `duplicate_of` each other when saving, nor a pair in Review.
- The **graph** fades the memories that don't hold on the time slider's day (today by default). The memory panel shows the dates and whether it holds.
- Days are checked as real days: 2026-02-30 is refused.

### Compatibility
- Database schema (10), sync and exports are the same as in 1.20.1: the dates go in the memory's `extra`, which earlier versions keep and pass on untouched, so 1.20.5 and every earlier 1.x sync with each other. OKF bundles carry them as `omoikane.valid`; the Obsidian export as `valid_from` / `valid_until` properties.
- MCP only adds optional fields (`valid_from`, `valid_until`, `as_of`) and a `valid` object in results that have dates. `search::SearchCounts` gains `dropped_by_other_day` (code that builds the struct by hand must add it).

## 1.20.1 (2026-12-04)

### The second brain's graph in 3D
The **Graph** page and `omoi brain` draw the map as a cloud in 3D: the same forces with a third axis, perspective, and fog by depth, so what is far is smaller and dimmer and near nodes get their names first ([how to move it](docs/reference.md)).
- **Drag the background** to turn the cloud (sideways and up and down, never upside down); **Shift or the right button** pans; the **wheel** zooms. Dragging a node moves it at the depth where you caught it, and a click still lights up its connections.
- It never turns on its own: the camera only moves when you move it, and it stays as you left it.
- **2D / 3D** in the bottom bar switches between the cloud and the flat map of 1.16. The flat map keeps each node's depth, and nodes that only ever lived on the plane (a layout saved by 1.18) get one smoothed along their links and as deep as the map is wide, so the cloud comes back round and not as a sheet.
- **Fit** fits the sphere around the cloud, so turning it never cuts it. Positions are saved in the browser as `[id, x, y, z]` with the dimension; a layout saved by an earlier version keeps where each node was on the plane and gets its depth.

### Compatibility
- Only the web view changes. Database schema (10), sync, exports, MCP and HTTP are the same as in 1.20.0, so 1.20.1 and every earlier 1.x sync with each other.

## 1.20.0 (2026-12-04)

### A newer release than the memory knows
The session that publishes a version can end without updating the memory that says which version the project is on, and the next session works from the old one: on 2026-12-04 the memory still said 1.18.0 with 1.19.0 out. Now, at session start in a git repository, Omoikane takes the newest version tag (`v1.19.0` or `1.19.0`; not release candidates) and lists the memories whose **title** gives an older version of the project: its latest `status` memory, its memories tagged `version`, and the global ones tagged `version` whose title names the project (its folder or its repository). The agent is asked to update them with what the release brought ([how it works](docs/memory-care.md#a-newer-release-than-the-memory-knows)).
- Only the title counts: the content keeps the history of every release. Only versions with the release's major: "rusqlite 0.41.0" in a title is not the project's version.
- Only local tags (`git tag`, what the last fetch brought): no network. Outside git, without version tags or if git takes over 3 s, the session starts as before.

### Compatibility
- Database schema (10), sync and exports are the same as in 1.19.0, so 1.20.0 and every earlier 1.x sync with each other.
- MCP and HTTP are unchanged. Only the session-start text gains a section, and only when a memory is behind the newest version tag.

## 1.19.0 (2026-12-04)

### The numbers behind each search
The agent couldn't tell whether a search or the recall had left something behind. Now each one says what it returned, out of how many candidates, and what stayed out and why ([how it counts](docs/recall.md#what-each-search-and-recall-tells-the-agent)).
- **`search` over MCP** adds a second block with one line, `Search: 10 returned (~1240 tokens) of 23 candidates; left out: 13 over the limit (a higher `limit` shows them).`, and the same numbers in `_meta.counts`. The first block is the same JSON list as before.
- **The recall on each prompt** ends its block with one line, `Recall: 2 of 14 candidates shown (~310 tokens); left out: 11 below the relevance bar, 1 over the per-prompt limit.`, only when it injects a memory. Prompts that get nothing still get nothing.
- **`omoi search`** prints the numbers under its list (on stderr with `--json`). **`omoi tool search`** writes them to stderr, or after the JSON with `OMOIKANE_TOOL_NOTES=1`, which the Claude Code plugin sets so the agent sees them.
- **HTTP**: `GET /search` and `POST /tools/search` send them as `X-Omoikane-Tokens`, `X-Omoikane-Candidates`, `X-Omoikane-Returned`, `X-Omoikane-Dropped-Limit` and `X-Omoikane-Dropped-Threshold` headers.
- Tokens are an estimate, one per 4 characters of what is handed back: no tokenizer is loaded, and counting adds nothing measurable to the recall's 30 ms.

### Why a memory comes up: `search --explain`
- **`omoi search … --explain`** prints, under each result, what each lane gave it and what was applied afterwards: the words lane (its place among the candidates by words, BM25, the share of the query words it has and how many), the meaning lane when a model is on (the similarity, the model, the floor it needs without query words), the score both make together, and the factors after that: pinned ×1.5, only inferred ×0.85, on hold ×0.6, and recency with the memory's age in days. One that got in through the slot kept for what only meaning sees as very similar says so. With `--json` the same goes in an `explain` field per result.
- **MCP `search`** takes an optional `explain` and adds the same `explain` object to each result.
- Without `--explain` nothing changes: the same results in the same order, the same output, and no extra work (taking the words' coverage apart costs one count per query word, only when explaining).

### What changed between two dates
- **`omoi diff`** says which memories came in, changed or left between two days: `omoi diff --since 2026-11-01 --until 2026-11-30` (`--until` counts that whole day; without it, up to now; `--since` takes `7d` or `2w` too, and is 7 days by default). For each change, the title before and after, the kind and tags that changed, a short diff of the text (`- old` / `+ new`, up to 8 lines) and the reasons given. What left says how: forgotten (still in the trash or not) or absorbed into another memory, with its id. A memory changed and changed back in the range doesn't show. `--project`, `--space`, `--all`, `-n` (per list, 50 by default) and `--json`, as in `recent`. Dates are UTC.
- **For the agent**, `recent` with `changes: true` (and `since`, `until`, `limit`), with no new tool.
- It comes out of what Omoikane already keeps (the dates of each memory, its history, the trash and the forget marks), so it works on databases from before this version too. What that history can't say: when a memory moved to another project or was pinned (no version is kept for that), the title of a memory forgotten and already emptied from the trash (an absorbed one keeps it in the memory it went into), and when a change that arrived by sync was made on the other computer (it counts from when it arrived).

### The recall no longer loses the third memory
- The recall picks at most two memories per prompt, but it cut to two *before* leaving out the ones already shown in the session: sending the same message again, or one close to it, brought nothing even when a third relevant memory was there. Now the ones already shown (and those on hold) are left out first, so the next relevant one takes their place. Same for the memories that come by the paths named in the message.

### Public memory benchmarks
- Draft of Omoikane on the public memory benchmarks, LongMemEval and LoCoMo, scored as mnem and MemPalace publish them, in [BENCHMARK.md](BENCHMARK.md) (harness and raw results in omoikane-bench); not in the README yet.

### Install with cargo-binstall
- **`cargo binstall omoikane`** downloads the `omoi` of the GitHub Release for your system (Windows x64, Linux x64/ARM64, macOS Apple Silicon and Intel) instead of compiling it. Cargo.toml now says where binstall finds each package (`[package.metadata.binstall]`); on any other system binstall falls back to compiling, as `cargo install` does. binstall checks neither `SHA256SUMS` nor its signature (Ed25519 with openssl, not the minisign binstall understands): the plugin and the one-line installers check the SHA-256, and `omoi upgrade` also the signature.

### Compatibility
- Database schema (10), sync and exports are the same as in 1.18.0, so 1.19.0 and every earlier 1.x sync with each other.
- MCP only adds: the same nine tools; `search` gains the optional `explain`, `recent` the optional `changes`, and `search` hands back a second text block with its numbers (the first block is the same JSON list as before; a client that joins every text block gets one more line).
- The HTTP body and the stdout of `omoi tool` and `omoi search --json` are the same JSON as before; the numbers go in headers and on stderr.

## 1.18.0 (2026-12-03)

### Your second brain, without other tools
Users and investors asked for the same thing: to open their own brain with one command, and to move around it, read it and edit it, with no Obsidian or anything else to install. The graph was already there (1.16.0); now it is a place to work in.
- **`omoi brain`** opens the browser on the graph with a memory open beside it: the one you name (`omoi brain <id>`, its beginning is enough) or, without one, the last that changed. It starts the web view if it isn't running and keeps serving it, or uses the one that is. An id that doesn't exist is an error before anything starts.
- **Edit a memory from its panel.** The new **Edit** button, on every panel of the view (Memories, a project, the graph), turns the title and the text into boxes, with a **Preview** of the Markdown. **Save** goes through the same `update` as the agents, with the reason "edited from the web view", so the change is in the memory's history like any other. Ctrl+Enter saves. If the memory changed while you were editing (an agent, a sync, another tab), it says so and asks before overwriting.
- **Nothing written is lost by mistake.** What you type is kept in this browser until you save or discard it: closing the panel, changing page or reloading keeps it, and the button then reads **Edit •**. Cancelling with changes asks first.
- **`[[links]]` you can follow.** A `[[name]]` in a memory is now a link: it leads where the server's links do (the memory with that tag, or an id). In the graph, a `[[link]]`, **Links to** or **Linked from** moves the graph to that memory instead of leaving the page.
- **Local graph.** Only the selected node and what is 1, 2 or 3 hops from it (a hop through a tag, file or project counts). Selecting another node redraws its surroundings, so you can walk the brain one memory at a time.
- **The same shape when you come back.** Where each node was left, the camera, the forces and the local graph are kept in this browser: reloading or coming back draws the brain as you left it. **Re-layout** forgets the positions and lays it out again.
- **Forces.** Two sliders, repulsion and link distance, to spread the graph out or pull it together.

### Compatibility
- Database schema (10), HTTP API, MCP tools, sync and exports are the same as in 1.17.0. `omoi serve` and its links (`#/memoria/<id>`) work as before; the brain's address is `#/cerebro` or `#/cerebro/<id>`.

## 1.17.0 (2026-12-02)

### Saving before the context is compacted
Until now, when a conversation compacted, Omoikane set aside up to five candidates from it, but only the *next* session got them: the session that had just been compacted went on with a summary that might have dropped them.
- **Claude Code: the agent saves before the automatic compaction.** After each turn Claude Code tells the plugin how full the context is. At 85 % of the autocompact threshold the agent is asked, once per stretch between compactions, to save what the session learned and is not saved yet, and to update the project's `status` memory, while it still has the whole conversation; then it goes on with its work. It is asked again after the next compaction.
- **Every agent: what the compaction set aside goes back to the same session.** The session start after compacting (`SessionStart` with source `compact`: Claude Code, Codex, Qwen, Grok) hands the agent what its own `PreCompact` set aside, says where the whole conversation still is (`transcript_path`), and asks it to save what the summary may have lost. Agents with no session start after compacting (Gemini, Cursor, OpenCode) get the same with the next message. Each candidate is handed once, so the next session no longer gets it again.
- In Claude Code, `PreCompact` gives the set-aside 10 s instead of 1.2 s, so long conversations are read whole.

### Compatibility
- Database schema (10), HTTP API, MCP tools, sync and exports are the same as in 1.16.1.

## 1.16.1 (2026-11-29)

### The rest of the code in English
A reader in the Rust group spotted that two examples still took Spanish arguments (`pregunta` in `gemma_vector`, `abrir` in `phase05`). Looking for more, there was more: 1.15.0 had moved names and comments to English, but not everything around them. Now:
- **Examples.** Every mode and flag is English, and so is what they print: `gemma_vector document|query`, `phase05 compile | open | resident | equivalence`, `phase0 quantize | load | search`, `phase2 duplicates | vectors | search | variants | center | dupcov`, `engine_equal equal | time | index | load | fast`, `performance --against --memories --rounds --margin --min-ms`, `eval --rounds`, and the environment variables of `phase2` and `phase4` (`DETAIL`, `PREFIX`, `THRESHOLD`…). The JSON that `engine_equal` and `eval --json` print has English keys. `perf.yml` and CONTRIBUTING use the new flags.
- **Web view.** The page's code is English: the keys of its text dictionary, CSS classes, ids and `data-*` attributes. What you read on it is the same, word for word, in English and in Spanish, and every address (`#/memoria/<id>`, `#/proyecto/…`, `#/grafo`…) still works.
- **CLI help.** The English help showed Spanish placeholders (`<PROYECTO>`, `[CARPETA]`, `<AGENTE>`…): now `PROJECT`, `FOLDER`, `AGENT`, `FILE`, `NAME`, `SPACE`, `CODE`, `TEXT`. The Spanish help (`OMOIKANE_LANG=es`) is unchanged. "managed by el sistema" in English is now "managed by the system".
- **OpenCode.** The plugin `omoi setup opencode` writes is English (comments and names). Setup rewrites it once after the update, saving the old one next to it as `omoikane.ts.antes-de-omoikane`, as with any change to that file.
- **Tests and workflows.** Assertion messages, diagnostics and test helpers in `tests/` and `src/`, and the step, job and file names of the workflows (the release signature still comes from the same secret).

### What stays in Spanish, on purpose
- The Spanish interface: `OMOIKANE_LANG=es` and the Spanish web view.
- Names that are written somewhere or read by another program, because renaming them would break existing databases, sync repositories or links: SQL tables and `meta` keys, sync file names and the JSON of `omoi sync`, backup suffixes, web addresses, environment variables, and the `OMOIKANE_TRAZA` lines that tests parse.
- Spanish test data, there to test Spanish.

### Compatibility
- Behaviour, database schema (10), HTTP API, MCP tools, sync and exports are the same as in 1.16.0.

## 1.16.0 (2026-11-29)

### Graph
- The web view has a **Graph** page (`#/grafo`, or `#/grafo/<folder>` for one project): the whole memory on one map. Every memory is a dot in its kind's colour, bigger the more it has been recalled; projects, trades, tags, files and websites or repositories are hubs joined to the memories that share them, and the `[[links]]` between memories are the stronger lines. Like Obsidian's graph, but drawn from Omoikane's own data and inside the binary: a canvas and a force layout of its own, no libraries, fast enough for a few thousand nodes.
- Filters by kind and project, a switch per kind of hub, a minimum of memories for a tag, file or site to be drawn (2 by default: one only a single memory has joins nothing), and hiding the memories that connect to nothing. The search box filters the graph too.
- A slider goes back in time: it shows the memories that already existed on that day, and ▶ plays how the memory grew. A memory's text is always today's; what it said before is still in its history.
- A click lights up a node's neighbourhood and opens it in the side panel: a memory with its usual detail and buttons, a hub with its memories (and a link to the project, the tag in Memories, or the site). A double click opens a memory in its project. Drag to pan or to move a node, the wheel to zoom, **Fit** to see everything.
- A project's page links its small Connections graph to the big one (**Open in the graph**).

### Entities without a model
- What a memory is about, taken only from what is written: its paths and the files it names between backticks (a bare name like `release.yml` is matched to the one path in the project that ends with it), the websites and repositories of its URLs (GitHub, GitLab and Codeberg by `owner/repo`), its tags and its trades. No model and nothing new in the database: the view works it out from what it already loads.
- Each memory's detail has a **Share files or sites** row: up to 8 other memories that share a file, a repository or a website with it, the most shared first, with what they share on hover. Tags only add weight, and an entity half the memory has (over 40 memories) is left out, because it says nothing about this one.

### Compatibility
- Only the web view changes. The database schema (10), the HTTP API, the MCP tools, sync and exports are the same as in 1.15.1, so 1.16.0 reads and writes exactly what 1.0–1.15.1 do.

## 1.15.1 (2026-11-25)

### Leftovers of the English rename
- The GitHub workflows (`ci`, `compat`, `perf`, `release`) have their comments, step names and error messages in English; the `compat` matrix key `paquete` is now `package`. Job ids, commands and behaviour are the same.
- Comments that still named things by their old Spanish names now point at the real ones: `sync::foreign_seal`, `sync::goes_to_repo`, `project::change_key`, `project::key_with_space`, `project::merge`, `owner_view::overview`, `okf::signature`, `db::LOCALS`, `db::ensure_locals`, `LINE_READER`, `names::proposals`, the `min_similarity` field of the search fusions, and the tests `engine_and_tokenizer`, `the_work_share_is_trusted` and `trade_memories_do_not_go_through_a_client` (and `tests/backup.rs`, `tests/recipes.rs`).
- `Cargo.toml` comments are in English.
- The web view's fonts moved from `assets/fuentes/` to `assets/fonts/`. They are still served at the same `/fuentes/…` URLs, so nothing changes for the page.
- The test `the_link_to_a_memory` asks for the web view over HTTP/1.0: over HTTP/1.1 the page came chunked, and a chunk header landing inside a multi-byte character made the raw read fail.

### Compatibility
- Nothing changes in behaviour, data or the database schema (10): only comments, CI text and an asset folder. 1.15.1 reads and writes exactly what 1.0–1.15.0 do, and they read what 1.15.1 writes.

## 1.15.0 (2026-11-24)

### The code reads in English
- Omoikane was written in Spanish: names and comments. Two readers of the Rust community pointed out that this made it hard to review, so the whole code base (about 63,000 lines: `src/`, `tests/`, `examples/`, the plugin hooks and the web view's script) now uses English for every identifier and every comment.
- Files follow: `src/rapido.rs` is `src/engine.rs` (the f16 matmuls with AVX2/FMA/F16C, the blocked attention and the `unsafe` around them, with every `SAFETY` comment saying in English why the pointer access holds), `memoria.rs` is `memory.rs`, `buscar.rs` is `search.rs`, `revisar.rs` is `review.rs`, `significado.rs` is `meaning.rs`, `vectores.rs` is `vectors.rs`, and so on for every module, test and example. `src/bpe.rs` keeps its name.
- For anyone using the crate as a library, the public API changes names accordingly (`memoria::guardar` → `memory::save`, `buscar::buscar` → `search::search`, `recall::al_empezar` → `recall::on_session_start`…). The `omoi` command, its flags and its output don't change.

### What doesn't change
- Behaviour, and every format: the database schema (10) and its SQL, the sync repository lines, `sync-estado.json`, `significado.json`, exports (`omoi export`, OKF, Obsidian), the HTTP API, the MCP tools and their schemas, the CLI flags and help text (byte for byte, in English and Spanish), environment variables and file names on disk. Where a Rust name changed but it is written somewhere, it keeps its old name on the wire.
- The Spanish interface stays: `OMOIKANE_LANG=es` and the Spanish web view are product text, not code.
- Same vectors and same tokens: the engine test, run against the real EmbeddingGemma, still matches candle and `tokenizers`.
- New guard: the crate denies `non_ascii_idents` (since 1.14.1), so names stay typeable on any keyboard.

### Compatibility
- 1.15.0 reads and writes exactly what 1.0–1.14.1 do, and they read what 1.15.0 writes.

## 1.14.1 (2026-11-24)

### ASCII identifiers
- A few identifiers in `src/bpe.rs` and `src/rapido.rs` had `ñ` in them (`Dueño`, `añadidos`), which is awkward to type on most keyboards and odd to read for anyone who doesn't speak Spanish. They are now `Owner`, `added`, `added_token` and `push`, and the crate denies `non_ascii_idents`, so no new one can creep in. Thanks to the reader on LinkedIn who pointed it out.

### Compatibility
- Nothing changes in behaviour, data or the database schema (10): only internal names. 1.14.1 reads and writes exactly what 1.0–1.14.0 do.

## 1.14.0 (2026-11-21)

### Contradictions wait for you
- `contradicts` used to be just a warning: both memories kept coming up with the same weight and the agent that got them had to choose. Now the contradicted memory (the one that was there) goes on hold until you say which one holds. It doesn't come by itself in the recall, ranks well below in search (×0.6) and its note starts with `ON HOLD`. The one that contradicts it comes up as usual, with a note saying the other is on hold.
- Every session starts with the pairs waiting for you, next to the open decisions, so the agent asks you at a natural moment (or right away if its work depends on it). The `decisions` tool saves your answer: `contradiction` with both ids, `keep` with the one that holds or `both`, and `answer` with your words, which are required. The agent's instructions now say to ask you first and to use `contradicts` only when it can't.
- The web view has a **Contradictions** section, with its count in the menu: each pair side by side, the one on hold marked, **This one holds** under each and **Both hold**, with an optional reason. "This one holds" leaves the other superseded by it (Review then offers to forget it); "Both hold" marks them compatible. A memory on hold carries an `on hold` mark in the lists and a line in its panel. Contradictions left Review, which no longer counts them (`POST /api/contradiction`).
- Your decision is a verdict signed `user` with your words as its reason, so it travels with sync and shows wherever the memories show.

### A review date says what to check
- A `review:YYYY-MM-DD` tag only said when to look at a memory, not what for. Now it comes with `review_reason` ("the trial plan expires: see whether it has to be paid"): required through the MCP in `remember` and in an `update` that sets a new date; `--review-reason` in the CLI. A reason without a date is refused. Changing only the reason makes no new version.
- When the date arrives, the memory shows up at the start of the session next to the open decisions, with the date and the reason, and the agent tells you. The reason also goes in the recall note, in Review, in the memory's panel in the web view and in `get`.
- On a trade memory the reason goes through the same leak check as the text.

### Compatibility
- The database schema stays at 10. The reason lives in `memory.extra` (`review_reason`), so it travels with sync as an extra field that 1.0–1.13 keep without understanding it, and `omoi export` writes it as `omoikane.review_reason` (not signed, like a note). Holding a contradiction uses the verdicts that were already there: 1.0–1.13 see the same pair and the same decision, without the hold.
- Review dates saved before 1.14 keep flagging, with no reason. An agent that saves a review date without a reason now gets an error telling it what to add.

## 1.13.0 (2026-11-21)

### What each memory is based on
- Provenance said where a memory was written, not what it rests on. Now `remember` and `update` take `evidence`: what the agent saw, with a closed kind and a detail a person can read (`user-said` with your words, `code-read` with the file, `tested` with what ran and what came out, `doc` with the URL, `inferred` with what it was worked out from). The agent doesn't score its own certainty: it says what it saw. The idea comes from the evidence log of trycompai/crm.
- A memory based only on `inferred` ranks a little lower in search (×0.85) and comes back marked `[fact, inferred]` in the recall, so the next agent checks it before relying on it. One a person verified isn't penalised.
- `update` with `evidence` adds to what the memory had, without a new version, so a guess that gets tested stops being a guess. Repeated evidence counts once, at most 10 per memory; a detail with nothing in it is refused and a secret in it is redacted like the content.
- The CLI takes `--evidence KIND:DETAIL` on `remember` and `update` (`doc:https://… text` puts the URL in `url`). `get` lists it under `based on`; the tools answer with `based_on`, and `remember` reminds the agent when it saved without evidence. The agent's instructions ask for it.
- In the web view the memory's panel shows it, and what an agent only worked out carries a `?` next to its title.
- Trade memories don't take evidence: a file or a quote would belong to the project.

### Make skill from the web view
- A project's memory has **Make skill** in its panel. It writes the skill in that project's repository (`.agents/skills` and `.claude/skills`, as `omoi skill` does) and says what happened to each file. Because it writes files, it only runs from the page itself, with the view token like Verify (`POST /api/skill`). It never commits.

### Compatibility
- The database schema stays at 10. Evidence lives in `memory.extra` like provenance, so it travels with sync as an extra field that 1.0–1.12 keep without understanding it, and `omoi export` writes it as `omoikane.evidence` (signed only when present, so bundles from earlier versions still verify).
- Memories saved before 1.13 have no evidence and rank exactly as before.

## 1.12.1 (2026-11-18)

### Split a memory that is too long, from Review
- Review warned that a memory was too long for recall (it reads the first 6,000 characters) but gave no way to fix it: only "It's fine as it is". Now a too-long memory has **Split**. It proposes parts of about 5,000 characters, cutting at sections (a Markdown heading, or a line that starts in bold, like a dated diary entry) and then at paragraphs, lines or sentences if one piece alone is too big. Each part shows its title and text to adjust before confirming, with a character count that turns red over 6,000.
- The first part stays in the original memory, with its id, history, links and pin. The others are new memories with the same project or space, kind, tags and paths (`POST /api/split`, `memoria::partir`). A `status` tag stays only on the first part, because a project still has one status. A new part takes its title from its own heading, after the original's subject; without a heading, it gets the original's subject and its number (`2/3`).
- The new parts are saved before the original changes, so a failure halfway loses no text. On a real database, all 26 memories over 6,000 characters split into parts of 5,000 or less with every character kept.
- Text written on Windows (`\r\n`) splits the same as the rest.

### Compatibility
- The database schema stays at 10, and sync lines and `omoi export` don't change. A split is an ordinary `update` plus `remember`, so older versions sync it as usual.

## 1.12.0 (2026-11-18)

### What fixes itself
- The review warned and waited for a person. Some warnings never went away: an old `status` kept warning for weeks after the project had a newer one, and decisions an agent left open stayed open after the work moved on. Now three things fix themselves, always in a way that can be undone (the trash or the memory's history), at the start of a session, when the web view opens and in `omoi review` / `omoi decisions` (CLI and MCP):
  - A `status` still open after 21 days untouched goes to the trash when its project already has a newer one. A pinned one stays.
  - An open decision tagged with an agent's task (`tarea:`, `trabajo:`, `task:`) is resolved when a later memory of the same task is already resolved, with an answer that says which one.
  - A blocking decision of Kumi becomes "for later" when a later task of the same project has been resolved, with a note in the memory's language.

### Fewer false warnings
- A version in a dated or changelog-like line («19-oct-2026 (v0.6.1 → 0.6.2): …», «since 0.4.0») is history: it is no longer compared as the memory's current version, so diary-like memories stop showing up as outdated.
- A `status` that tells of finished work («done», «published», «discarded», nothing pending) no longer warns as left behind. A global `status` warns after 30 days untouched instead of whenever any other global memory changes.
- A Windows path (`D:/…`) seen from macOS or Linux, or a Unix one seen from Windows, belongs to your other computer: it is no longer a broken path.
- A review date written in the text as `[review-after] 10-nov-2026` now counts like a `review:` tag. A resolved decision doesn't warn for its date.
- On a real database these went from 71 warnings to 43 (`stale_status` 22 → 2, `outdated` 4 → 0, `broken_path` 7 → 3; the three left are files that really moved).

### Web view
- **Trash** has its own page, linked from the top bar with its count. It used to be a group at the end of Review, behind every warning, and was easy to miss.
- In Review, opening or acting on a card no longer scrolls the list back to the top. "Open" looked like it did nothing because the card it opened ended up off screen.
- Next to every `omoi` command that Review used to offer only to copy (merge or separate projects, keep a paused one, move one to a space, unassign one), there is now **Run**. It asks for a second click before doing it. The server runs only that closed list of `omoi` commands (`POST /api/run`, with the view token like Verify), with the same binary and database, never a shell. Commands with something still to fill in (`<new folder>`) stay copy-only.
- A broken `[[link]]` has **Remove the link**, which keeps the text and drops the brackets, recorded in its history.
- Clearer buttons on outdated memories: **See both**, **Not outdated** and **They are the same: merge**.
- An open decision has **Keep the assumption**, to close it with what the agent assumed, without writing anything.
- The top bar wraps on narrow screens instead of cutting off its last link.

### Compatibility
- The database schema stays at 10, and sync lines and `omoi export` don't change. Self-fixes are ordinary `forget` and `update` operations, so older versions sync them as usual.
- The review's saved fingerprint now carries the binary's version, so after updating, the outdated pairs worked out by the old detector are recalculated once instead of staying until some memory changes.

## 1.11.0 (2026-11-17)

### Memories arrive when the agent opens their file
- Until now a memory tied to a file (a gotcha with `paths: src/okf.rs`) only reached the agent when your prompt named that file or matched it by words. If the agent opened the file on its own, nothing warned it, and it could repeat the mistake the memory was about.
- Now, in Claude Code, the first time in a session that the agent reads, edits or writes a file (Read, Edit, Write, MultiEdit, NotebookEdit), it gets the memories tied to that file by their paths, along with the call itself. Gotchas and pinned ones go first, at most 3, plus that file's line from the session diary (how often it changes and what changes with it). A memory that already reached the session doesn't come twice, and a file opened again costs nothing.
- It uses no model and reads only the memories' paths. A file with no memories costs about 70 ms the first time; most files have none, and then nothing is injected. A path counts if it is the file itself, relative or absolute, or a full trailing part of it: `src/xokf.rs` is not `okf.rs`.
- `omoi recall --file-open` does it for any agent with a pre-tool hook. It reads the hook's JSON (`session_id`, `tool_name`, `tool_input.file_path`) and answers as a `PreToolUse` hook (`hookSpecificOutput.additionalContext`). The Claude Code plugin calls it from its mod.
- The idea comes from CortexDB, whose plugin injects memories on every file read. The other three ideas from that comparison stay out: two needed a model on every message, about 1 s against the recall's budget of tens of milliseconds, and private blocks already existed since 0.19.0.

### Compatibility
- The database schema stays at 10, and sync lines and `omoi export` don't change. Memories injected on opening a file go to the same per-session log as the rest of the recall (`recall_log`).
- The plugin's mod needs this `omoi`: an older binary doesn't know `--file-open`, prints its usage error to stderr and injects nothing, so the tool call goes on as usual.

## 1.10.1 (2026-11-17)

### Where a memory came from, in OKF
- `omoi export --okf` now writes each memory's provenance as OKF `sources`, the field OKF v0.2 uses to answer "what was this made from?": the commit it was written at (a link to the commit when the project is on GitHub, GitLab or Codeberg, `git:<sha>` otherwise) with its branch, the agent's session and the OpenTelemetry trace. Any OKF reader can now see it; before, it stayed inside Omoikane.
- The exact provenance also travels in the `omoikane:` key, so `omoi import --okf` brings it back to the memory. The `sources` entries made from it are rebuilt on every export and don't end up in the memory's data. Entries someone else put in `sources` (another bundle's, or one added by hand to a concept of yours) are kept and come out first.

### One vocabulary of tags
- Agents invent variants of tags that already exist: `ideas` next to `idea`, `tests` next to `test`. Each variant splits `list --tag` and the tag filters in two. A real database had 378 different tags for about 190 memories. Now, when `remember` (MCP tool or CLI) gets a tag that doesn't exist yet where the memory goes but is a variant of one that does (the same letters ignoring case, accents, `-`, `_` and a plural `-s` or `-es`), it saves the existing tag and says so: `tags_merged` in the tool's answer, a line on stderr in the CLI.
- Omoikane's own tags (`open`, `blocking`, `status`, `draft`, `deprecated`, `verified`, the ones with `:`) are never changed and are never a target. Trade memories, imports and sync keep their tags exactly as they come.
- `omoi tags` lists the pairs of variants already in the database (`--all`, `--project`, `--space`, `--json`), each with the command to fix it. `omoi tags --merge ideas idea` replaces one tag with the other in every memory in scope, each change kept in the memory's history.
- The idea comes from a comment on Tony Seale's Vault-LD: in markdown memories the format isn't the hard part, keeping the vocabulary closed is.

### Fixed
- In Claude Code, the `decisions` tool always failed with "no hook answered this call" (1.10.0): the plugin's mod listed it but had no handler for it. A test now checks that every tool of `omoi tool` has one.

### Compatibility
- The database schema stays at 10, and sync lines and `omoi export` don't change.
- An OKF bundle from 1.10.1 imports in 1.8.5–1.10.0 as before, without the provenance: those versions ignore it. Concepts exported by 1.8.5–1.10.0 keep their signature in 1.10.1, because the provenance is only signed when it is present.

## 1.10.0 (2026-11-16)

### From memory to repository skill
- `omoi skill <id>` (and the new `skill` MCP tool, the tenth) writes a memory as a skill of the repository: `.agents/skills/<name>/SKILL.md`, read by Codex, Cursor, Gemini CLI, Copilot, OpenCode and others, and `.claude/skills/<name>/SKILL.md` for Claude Code (`--to agents|claude` for one of them). Once committed, every agent and teammate loads it when its description matches the task, with or without Omoikane. The description is the title plus a procedure's `when:` words, or the memory's files; the fixed words go in the memory's language.
- No id needed: `omoi skill` on its own lists, below the repository's skills, the memories that could be skills with the exact command for each (the project's procedures, and memories the agent applied in 2 sessions or more; `--suggest` for just those, `suggest: true` in the tool). Instead of an id it also takes a few words of the title (`omoi skill "publish release"`): it takes the memory whose title has the most of them and says which, or lists the candidates with their ids if two tie.
- Each file carries the memory's id and a fingerprint. `omoi skill` with no id lists the repository's skills as up to date, outdated (the memory changed: `--refresh` regenerates them, keeping their folder even if the title changed), edited by hand (never overwritten without `--force`) or orphan (the memory is gone). Line endings changed by git on Windows don't count as an edit.
- It doesn't overwrite a skill that isn't from Omoikane (the new one takes the end of the id in its name), refuses a memory that looks like it holds a secret, and needs a repository. `--dry-run` says what it would write. The idea comes from Beacon's `beacon memory skills install`, which doesn't track what happens to the file afterwards.

### Applied memories
- The instructions now ask the agent to cite, in one line, the id of a memory that changes what it does. When the session ends, those ids found in the agent's messages are noted in the session diary as `applied` (the ones saved or changed in that session don't count). `omoi diary`, the `recent` tool with `sessions: true` and `--json` show them, and `omoi get` says in how many sessions a memory was applied and when last.

### Compatibility
- The database schema stays at 10 and `lector_minimo` doesn't move. The session diary (local, never synced) gains an `applied` column the first time 1.10.0 writes a line; versions 1.4 to 1.9 name their columns when they read and write the diary, so they keep working with it. Sync lines and `omoi export` don't change.
- Skills are plain files in the repository: any version, or none, can read them.

## 1.9.0 (2026-11-10)

### Two folders with the same name at two clients
- Two folders without a git remote and with the same name (a `web` for Acme on one computer and a `web` for Beta on another) had the same project key for the same person: your name and the folder's. Each computer put the other's project on hold, and after `omoi projects keep` whatever came from the other client was rejected at every sync. If the other client's project had arrived first, the folder even joined it, and putting it in its own space asked for `--force`.
- Now, the first time such a folder goes into a space (`omoi space assign`, `omoi projects move --space`), its key also carries the space (`dir:<you>/acme/web`). The two folders are two projects, and each syncs through its own client's repository without holding the other. If the same client's folder is already there from another of your computers, they are joined: what the other computer saved shows up in this folder.
- Only a key that hasn't left this computer changes: one the general repository doesn't have yet (the folder was never synced outside a space). A project that already travelled with its old key keeps it, so your other computers still recognise it, and it behaves as before. Nothing that arrives from another computer changes a key, and projects with a git remote don't change.
- Importing a copy in which the folder had already gone into the space (`omoi import`) gives it that key here too. If your general repository shares only chosen projects (`omoi sync init --project`), the folder stays on that list under its new key, and what it has in the trash still restores into it.

### History keeps what newer versions add
- A field that a newer version adds to an entry of a memory's history (`versions` in the sync lines and in `omoi export`) used to be dropped. Now it is kept with that entry and written back unchanged through sync, the trash and `omoi export`, as the memory's own unknown fields already were.

### An encrypted copy of everything, each client with its key
- `omoi export --all --encrypt` encrypted everything with the general repository's key, clients' memories included. Now each line goes with the key of its space's repository: Acme's with Acme's key, Beta's with Beta's, and what belongs to no space with the general one. If this computer doesn't have the repository of a space the copy would carry, nothing is written and the error names those spaces. The general repository is only needed when there is something outside every space.
- A review verdict on memories that were deleted for good goes with the key of the space they were in, taken from their deletion mark. If nothing on this computer says which space that was, the verdict is left out of the encrypted copy rather than put under another client's key.
- `omoi import` opens each line with whichever key of this computer opens it, as before. A computer that lacks one of the keys imports nothing and says how to join the missing repository. Copies made by earlier versions import as before.

### The terminal viewer knows spaces and the trash
- `omoi tui` now sees exactly what the web view sees from the same folder, because it decides it the same way. Before, `a` (and `--all`) showed every memory of every project even from a client's project, so another client's memories were one key away. Now, from a project in a space, "all" is that space (its projects and its own memories) plus the global ones; from a project without a space, the projects without a space plus the global ones; from the home folder, everything.
- Each memory says where it lives: in the list, when it mixes projects, a short column with its space (`◇Acme` for a memory of the space itself, `global`, or `-` for a project without a space); in the memory itself, its project and space.
- `e` filters by space: each space seen from here, then the projects without a space, then no filter. Global memories always show, as in the web view.
- `t` opens the trash (what is seen from here, narrowed by the space filter): when each memory was forgotten, on which computer, and how many days are left before it is deleted for good (`OMOIKANE_TRASH_DAYS`). `Enter` or `r` restores it, `x` deletes it for good and `E` empties what is listed, both after asking. From the home folder with no filter, `E` empties the whole trash like `omoi trash --empty`; from a project or with a filter, only what is listed, and another client's forgotten memories are never touched.
- `h` (history) goes through the same scope check as `omoi history`.
- `omoi trash` (and `omoi restore` without an id) had the same leak: from a client's project they listed the whole trash, other clients' forgotten memories included, and `omoi trash --empty` emptied all of it. They now see what the web view and the terminal viewer see from that folder: from a client's project, the list and `--empty` cover only that client's space and the global memories; from the home folder, the whole trash as before. `omoi restore <id>` still restores the id you name from anywhere, like `omoi forget <id>`, but now needs at least 4 characters of it, as `get` and `forget` do: it took one, so the trash could be fished out blindly.
- It fits a terminal of 80×24 and smaller: the help line wraps instead of being cut off, and below 70 columns the memory goes under the list (or, with little room, opens with `Enter`).

### Faster review with many memories
- `omoi review --all` with 50,000 memories takes 0.52 s instead of 1.85 s; from a project of that database, 127 ms instead of 284; with 3,000 memories, 65 ms instead of 106. Median of 20 interleaved rounds of the whole process (release, Windows, synthetic databases made from the benchmark corpus in 40 projects). The output is the same byte for byte, as text and with `--json`. The `context` tool, the notice at the start of a session and the web view's Review tab go through the same code.
- How: reading every memory of a scope (the review, code drift, links, the Obsidian and OKF exports, the web view) is one pass over the table, sorted afterwards, instead of one query per memory in date order; from 10,000 memories on, the table is read in ranges at the same time by read-only connections, and if another process writes meanwhile it is read again the usual way. The checks of each memory (secrets, dates, unused, too long…) run on every core and are put back in the same order. The projects (paused, gone, repeated) are listed once, while the review runs. The review writes its output in one go instead of line by line.
- Search, recall and the start of a session don't change: with 50,000 memories, `search` was already 41-73 ms (median, whole process; without a model and with the light model) and about 120 ms with the meaning model, so it was left as it was.

### A speed guard in CI
- A new workflow (`perf.yml`, on every push and before every release) checks that recall and search aren't slower than in the last release: it downloads that release's `omoi`, checks it like an update does (the signature of `SHA256SUMS` and the package's SHA-256), and runs `recall`, `search` from a project and `search --all` with both binaries on the same runner, interleaved, on the same synthetic database of 10,000 memories. It fails when a median is more than 25 % and 5 ms above the release's twice in a row. The same command runs locally: `cargo run --release --example rendimiento` ([CONTRIBUTING.md](CONTRIBUTING.md#changes-to-search-recall-or-ranking)).

### Edits made in Obsidian come back
- New `omoi import --obsidian <vault>` (with `--space <name>` for a client's vault, `--dry-run` to only see what it would do). Before, `export --obsidian` only went one way: what you edited in the vault was overwritten by the next export.
- A note you edited updates its memory, with history (reason `obsidian import`): its text, its title (renaming the note in Obsidian, or its `aliases`), `kind`, plain tags and `paths`. Lines you didn't touch keep their original text exactly, links included; in the lines you changed, the export's links and `\#` go back to Omoikane's form, and a `[[note]]` to another memory becomes `[[<its id>]]` so Omoikane resolves it.
- A new note in a project's folder of the vault, with `kind:` (or a tag that is a kind), becomes a new memory of that project, unpinned, with the key `obsidian:<its path>`, and its file becomes Omoikane's copy. Without a kind or outside a project's folder it isn't imported, and the import says why. A new note written again at a path a memory already came from doesn't change that memory (it has no signature): it is skipped and left in the vault.
- A note nobody touched does nothing: exporting and importing without editing changes nothing, and importing twice is the same as once. Group and file notes, and anything outside `omoikane/`, are ignored. Deleting a note doesn't forget its memory.
- Conflicts: a note edited in Obsidian whose memory also changed in Omoikane after the export is not applied, and the memory isn't touched; the import lists them. `--prefer obsidian` applies the note (Omoikane's version stays in the history), `--prefer omoikane` drops the note's change.
- The vault can't grant anything: a note never moves its memory to another project or space and never makes it global, pinned or verified; tags with `:` (`trade:`, `topic:`, `review:`…) aren't added or removed from it; a new note in `_global/` is not imported. Changing a verified memory's text removes the verification, as `update` does; a trade memory's change goes through the leak check; everything goes through the secret redaction, and the import lists the memories where something was hidden.
- Only notes exported by this database touch a memory: each one is now signed (`sig`, an HMAC with the database's own key, the one OKF export already uses, which never leaves the computer) over its memory, the scope it was exported from, the memory's version and a fingerprint of what can be edited (`base`). A note with someone else's id, from another database or from an older version doesn't touch any memory; the import says how many and how to bring them in. If its text isn't its memory's (a vault exported by 1.8 and edited), the export that follows the import leaves it as it is, so the edit isn't lost; an untouched one is rewritten, signed.
- `export --obsidian` (and `--watch`) no longer overwrites or deletes a note you edited and haven't imported yet (`kept` in `--json`, and the CLI says so). Its notes carry two new header fields (`base`, `sig`), an invisible Obsidian comment above the links and a new last line, so the first export with 1.9.0 rewrites every note once.

### The trace in the provenance
- If the agent runs inside a trace (whoever launched it set `TRACEPARENT`, the W3C Trace Context standard that OpenTelemetry uses), each new memory also keeps its `trace_id` and `span_id`. `get` and `history` show `trace <trace_id>/<span_id>`, the web view too, and the JSON carries both in `provenance`. Claude Code passes `TRACEPARENT` on to its shell and to its MCP servers, so an agent factory that opens a span per step gets, from a run's trace, the memories it left, and from a memory, the step that wrote it. They are random ids with nothing of the project, so global memories and a space's own keep them; trade memories don't carry any provenance, as before. A malformed `TRACEPARENT` (wrong length, uppercase, all zeros, version `ff`) is ignored.

### Review dates east of UTC
- A review date (`review:YYYY-MM-DD`) dismissed with "still true", or a memory updated, in the first hours of that day east of UTC (before 01:00 in Madrid in winter) didn't count: the stored time was still the previous day in UTC, so the notice never went away. "Since that day" now starts at that day's local midnight.

### Compatibility
- The database schema stays at 10 and `lector_minimo` doesn't move. The one addition is a column with a default value, `memory_version.extra`, added when the database is opened. Versions 1.0 to 1.8.6 name their columns when they write history, so they open, read and write a 1.9.0 database as before (their new history entries get an empty `extra`).
- The sync lines and the export format don't change. A history entry may carry fields older versions don't know: they ignore them, and drop them only if they rewrite that history (forgetting and restoring the memory there). A key like `dir:<you>/acme/web` is just another key to them. One case stays split until every computer is updated: a computer on an older version that puts its own copy of that client's folder into the space keeps the old key, so both computers see two projects (`omoi projects merge` joins them).
- An encrypted copy of everything is the same format as before, with each line under its space's key. Versions 1.0 to 1.8.6 already try every key of the computer on each line and read the whole file before applying anything: with all the keys they import it as before; missing one, they stop at that line and nothing is applied.
- `export --all --encrypt` now refuses on a computer with a space that has memories and no sync repository of its own (before, that space went with the general key). Set up its repository, or export without `--encrypt`.
- The terminal viewer changes nothing in the database (schema 10), the sync lines or the `omoi export` format.
- Same as 1.8.6: the database schema stays at 10, `lector_minimo` doesn't move, and the sync lines and the export formats don't change. Versions 1.0 to 1.8.6 read a 1.9.0 database and sync with it.
- The Obsidian vault is a view, not a sync format: a vault exported by 1.9.0 is rewritten by an older version's export (which drops `base` and `sig`), and notes exported by an older version are refreshed by the next 1.9.0 export. Edits made on notes from an older export can't be imported (they aren't signed): export again first.
- Nothing changes in the database schema, `lector_minimo`, the sync lines or the `omoi export` and OKF formats. The signing key is the existing local `meta('okf_firma')`, which doesn't sync.
- The trace in the provenance: reads everything 1.0–1.8 wrote. 1.8.5 and 1.8.6 keep the two new fields as they are, except when they trim the provenance of a memory moved to global, which rewrites it without them.


## 1.8.6 (2026-11-08)

### Duplicated trade memories
- `remember` with `trade` now checks for duplicates among the memories of its trades. Before, it compared only with the global memories that aren't trade memories (from the global level no project has trades, so trade memories were hidden), and saving the same gotcha from two clients left it twice. It answers `duplicate_of` as for any memory, and `force` saves it anyway. It compares the new memory with the global memories and with the trade memories that share one of its trades, whoever they are for (`trade-for:`), and only with those: many similar project memories can't push the real duplicate out of the candidates. It is one comparison against those memories, as cheap as any `remember`.
- Promoting a client's memory to a trade (`update` with `trade`) isn't blocked, since the promotion is done, but when the new trade memory says nearly the same as another one of its trade the answer carries `duplicate_of`, `similarity` and `duplicate_hint` (the CLI says it too).
- The review proposes merging two memories of the same trade that say the same thing: *duplicated trade memories* (`trade_duplicate`), in `omoi review`, `context`, the notice at the start of the session and the web view's Review tab, which has the **Merge** button for them as for outdated ones. It uses the same rule as `remember` among the memories of each trade, with the vectors already saved (no model loaded); without vectors, by words, and then each memory has to cover the other. "It's fine as it is" (`omoi review --dismiss <id> --kind trade_duplicate --other <id>`) marks the pair `compatible`, and a pair with any verdict isn't proposed.
- Comparing the memories of a trade with each other is worked out in the background, never while answering: like `code_drift`, it runs in a separate process Omoikane launches and nobody waits for (no daemon or service). It runs in the daily background job (`omoi review --refresh-drift`) and after a write that changes a trade memory (`remember`, `update`, `forget`, a sync or an import), only if none is already running (a lock file next to the database, `<database>.trade-duplicates.lock`). The result is kept in local `meta`. The start of the session, `context`, `omoi review`, the recall and the web view only read it; when there is nothing kept yet they launch the background job and the pairs show up the next time. After a write the calculation is incremental: only the memories that changed since the last one are compared with the memories of their trades, and the words and their weights are worked out once per memory. The daily job compares every pair again, because the weights of the words and the average of the vectors move over time. If a launched calculation dies before keeping its result, the next read or write launches it again after 10 minutes. What is kept can lag behind: before showing a pair, and when pressing **Merge**, both memories are checked to be alive and unchanged since they were compared (their `updated_at`); if not, the pair isn't shown, the web view says so instead of merging, and it is compared again.
- Without vectors, the words weigh with the IDF of the whole database. A first version worked them out in the global scope, where trade memories are hidden: with only trade memories the weights came out negative and no pair was ever found.
- Measured on test databases without a model (release, Windows; 300 and 42 trade memories of one trade with made-up text and one real duplicate pair). The full calculation of 300 takes about 0.2 s (0.42 s for the whole background process, which includes starting and letting go of the lock), and after changing one memory the incremental one is a few milliseconds (0.22 s the whole process, the same as with nothing to compare); 42, a few milliseconds. A first version of 1.8.6 did it while answering, comparing the words of each pair in the index: with 300, `omoi review` hadn't finished after 5 minutes and the start of the session after one. Now the start of the session doesn't change: median of 15 interleaved rounds of `omoi recall --session-start` from a project of that trade, each on a fresh copy of the database (the first start of the day, which counts the review; later ones are faster), 80.1 ms with 1.8.5 and 79.6 ms with 1.8.6 with 300 trade memories, and 73.5 ms and 73.0 ms with 42.

### Trade detection without reading files at every start
- The start of a session no longer reads the project's marker files every time: what was detected is kept per project (in `meta`, local) with a fingerprint of what it depends on (the names in the root and the folders it looks at, and the size, date and cloud state of the files whose content it reads). While it doesn't change, only folders are listed. In OneDrive or a network folder, reading `build.gradle`, `package.json` and the rest at every start was slow.
- A file that is only in the cloud (Windows attributes `RECALL_ON_DATA_ACCESS`, `RECALL_ON_OPEN` or `OFFLINE`, as OneDrive's Files On-Demand leaves them) is never read: reading it would download it. Its name still counts (`package.json` is still `node`), what it says inside doesn't until it is downloaded, which changes the fingerprint.
- With more than 60 subfolders, the ones looked at depended on the order the system lists them; now they are the first 60 by name, and the entries of each folder are sorted too, so the same files always give the same trades.
- Measured on a test database (41 memories, a project with 72 subfolders, 12 PHP files and Gradle, release, 40 interleaved rounds of `omoi recall --session-start`): median 38.1 ms before, 33.6 ms after.

### The same key from two computers
- `remember --key` is atomic on each computer, but two computers that created the same key at the same level without seeing each other ended up with two memories for it after syncing. Now one rules, the same one on every computer: the one changed last (then the larger id). `get --key`, `get --key --resolve` and `remember --key` use it, and the other one doesn't show as a layer. After `sync` (and `omoi import <file>`) the other one is marked superseded by it (a `superseded` verdict with the reason "same key … written on two computers"), so the review proposes forgetting it; nothing is deleted. `sync --json` says how many as `duplicate_keys`. A pair that already has a verdict is left alone: after "It's fine as it is" the next sync or import doesn't mark it superseded again. Only a verdict this same rule left the other way round (the one that lost was changed later and now rules) is turned around.

### OKF names with accents on macOS
- macOS (HFS+) keeps file names in NFD (the accent apart from the letter) and lists them that way. `import --okf` now reads concept paths in NFC, so a concept from a bundle that went through a Mac is the same concept (with its signature) and not a new memory, and the mirror export compares names in NFC, so it neither deletes the concept it just wrote nor leaves an old copy named in NFD on a system that doesn't normalize. A title saved in NFD gives the same file name as in NFC (`café-con-leche`, not `cafe-con-leche`). New dependency: `unicode-normalization`.

### A link to a memory
- The web view opens a memory from its link: `http://127.0.0.1:7438/#/memoria/<id>` (the whole id or its beginning, at least 4 characters) shows its project with that memory in the side panel, Verify button included; in a narrow window it scrolls down to the panel. A link to a memory the view doesn't have (forgotten, from another client's space, mistyped) says so instead of showing an empty page.
- `omoi serve --memory <id>` prints that link and, with `--open`, opens the browser on it (also when a server is already running on that port). The id can be its beginning, as in every other command; an id no memory has, or a memory the view started from that folder wouldn't show, is an error before anything starts. With `OMOIKANE_HTTP_TOKEN` the opened address is `#token=<token>&to=/memoria/<id>`, and the page swaps it for `#/memoria/<id>` after keeping the token. Kumi uses the link when an approval went through an agent: it leaves the memory unverified and sends the person a notice with the link, so the person verifies it by hand ([saving.md](docs/saving.md#verified-by-a-person)).
- The project page in a narrow window (under 900 px) no longer overflows sideways: its columns, counters and the memory panel fit the width (checked at 400 px, dark and light).

### Verifications keep counting when the sync keys change
- After `omoi sync rotate`, `sync join`, `sync init` or `sync off` on the general repository, a person's verifications used to stop counting where they arrived through a space repository: the verification key comes from the general repository's key, and the other computer didn't have the new one (or this one no longer had the old one). Now the verification keys this database got from a general repository stay noted in local `meta` (`sello_firma_antes`) and keep checking old verifications; after the change, this computer re-signs with the current key the verifications it holds as the person's own (their signature checks out with one of its keys and they aren't marked as someone else's), so a computer that only has the new key accepts them once the next sync carries them; and the verifications it had marked as someone else's (`sellos_ajenos`) are checked again with the keys it has now, so a computer that receives the new code after another one rotated sees them verified at once. Nothing becomes the person's own without a valid signature.
- After `sync off`, new verifications are signed with the database's own random key, as without a general repository: they count on that computer only. Signing with a remembered key would have needed to know nobody else has it (see the next entry).
- A general repository joined with `--another-person` (a teammate's) no longer gives a verification key: the other person has that key too, so their verifications through a space repository counted as this person's own, and this person's as theirs. Such a computer keeps its database's own key. `join --another-person` now notes it in that repository's `sync.json` (`another_person`).
- A computer that joined a teammate's general repository with `--another-person` in 1.8.5 doesn't have that note, and nothing in its database tells it apart from a computer of the same person (with `--another-person` the configured person was already the local one). Until it joins again, the teammate's verifications keep counting as its own, and `sync off` or a rotation notes that repository's verification key as this person's. On such a computer: run `omoi sync off`, then `omoi sync join <code> --another-person` (joining that way without turning it off first is refused and says so) with a code from that repository. Joining that way forgets the noted verification keys it recognizes as that repository's, and verifications that arrived through a space and no longer check out with the remaining keys stop counting. If that repository's key was rotated while this computer was in it (it can't recognize keys from before the rotation), run `omoi sync forget-seal-keys` between the two: it forgets every noted verification key (only from a person's own terminal, like `omoi verify`), and this person's own verifications signed only with one of them stop counting on this computer until verified again.

### Paths
- A local path with the extended-length prefix (`\\?\C:\…`, what Windows' `canonicalize` gives and some programs use past 260 characters) is local again in `--db`, `OMOIKANE_DB`, `OMOIKANE_HOME`, `OMOIKANE_MODELS`, `--dir` and everywhere else a folder is checked; 1.8.5 refused it as a network path. Only with backslashes, a drive letter and no `..` (with that prefix Windows passes the path on without normalizing it); `\\?\UNC\…`, `\\?\GLOBALROOT\…`, `\\?\Volume{…}`, `\\.\…` and `\??\…` are still refused.
- `project` over MCP (in `remember`, `update`, `search`, `recent`…) is accepted when it is the session's own network working folder (the folder the MCP server runs in, or the `cwd` its agent's hook sent) or that folder's repository root, written any way (`\\?\UNC\…`, forward slashes, another case, a trailing slash): 1.8.5 refused it although that folder is already being read. Any other network path, also another folder of the same share or one inside the working folder, is still refused without touching the disk.

### Secret redaction
- A password written by hand is redacted: a word that names one followed by `:` or `=` (`password: hunter2`, `DB_PASSWORD=…`, `PGPASSWORD=…`, `"password": "…"`, `passwd := '…'`, `pass=…`, `PWD=…`, `--password …`), or in a sentence, in Spanish or English, followed by "is"/"es" ("the wifi password is …", "la contraseña es …", "la contraseña del router es …"). Only the value becomes `[redacted:password]` (a closing typographic quote, `”` or `’`, isn't part of it). To tell it from ordinary prose ("la contraseña se guarda en el llavero", "password reset flow", "the password is required"), the value has to look like a password: 4 to 128 characters with a digit or a symbol, and not a placeholder or code (`$VAR`, `%VAR%`, `<yours>`, `${{ secrets.X }}`, `****`, a path, `os.environ["X"]`, `getpass()`, `config.db_password`, a comparison with `==`). A plain word is missed ("swordfish"): that is the price of not flagging prose. `pass` and `pwd` count only with `=` ("Tests pass: 45/45" isn't one). The 1,836 lines of `tests/corpus.txt` still give no false positive.
- LinkedIn member ids (`ACoAA…`, and `ACwAA…` from Sales Navigator), which LinkedIn puts in its URLs (`?rcm=ACoAA…`, `/in/ACoAA…`), were redacted as tokens. They are a profile's public id, not a secret, and are left alone, as is the value of any `rcm=`. A real token in another parameter of the same URL is still redacted.

### Proposed recipes
- PowerShell cmdlets are recognized by the full list of approved verbs (`Get-Verb`) and count as a whole command: `Invoke-Pester`, `Restart-Service omoikane`, `Install-Module …` or `Compress-Archive …` are the steps `invoke-pester`, `restart-service`, `install-module` and `compress-archive`, and what follows them is an argument, never a subcommand. Before, a cmdlet whose verb was on a short list (`Invoke-`, `Start-`, `Register-`…) was dropped, and one whose verb wasn't (`Install-`, `Publish-`, `Update-`…) became a program with its argument as the subcommand. Those that only look, move files or shape the output (`Get-`, `Select-`, `Where-`, `Set-`, `New-`, `Remove-`, `Copy-`…, `Invoke-WebRequest`, `Start-Process`, `Start-Sleep`) are still left out, like `ls`, `rm` or `curl`. A lowercase name counts as a cmdlet only with an uppercase letter or a common PowerShell verb, so `update-grub`, `docker-compose up` and `pre-commit run` stay programs.
- `sudo -u <user> <command>` is `<command>`: the user was taken for the program (`sudo -u postgres psql` gave `postgres`). The same with sudo's other options that take a value (`-g`, `-C`, `-D`, `-h`, `-p`…), `doas -u`, `runuser -u` and `env -u VAR`/`env -C <folder>`.

### Downloads with time limits
- Downloading the models and updates had no time limit: a network that hung halfway (a proxy that never answers, a WiFi that drops without closing the connection) left `omoi model install`, `omoi upgrade` or the background update waiting forever. Each download now has 30 s to resolve and connect (TLS included) and 60 s to get the answer's headers. A model file can take as long as it needs while data keeps arriving (the meaning model is hundreds of MB, over an hour at 100 KB/s): it fails after 120 s without receiving anything, and the whole body has a safety limit of 24 hours. An update (a few MB) has 10 minutes for the whole body. A hang ends with a clear error that names the host or the file. A model file is still written to `.part` and renamed only when it arrived whole; now the `.part` is deleted when it fails. An update is held in memory and only written once its signature and SHA-256 check out.
- The Claude Code plugin downloads the `omoi` binary with `curl --connect-timeout 30` and gives up on a transfer that moves under 1 KB/s for 60 s, within 290 s (`Invoke-WebRequest -TimeoutSec 290` in the PowerShell fallback), and `SHA256SUMS` within 60 s. It downloads to `<package>.part` and renames it only when it arrived whole, so a hang or a cut never leaves half a package under the real name.

### Light model checked by SHA-256
- The light model (potion-multilingual-128M int8) was installed without checking what was downloaded. Its three files now have fixed SHA-256s, as the meaning model's do, and a file that doesn't match fails that source (its files are deleted) and the next one is tried. The hashes were checked against the files on Hugging Face, the `lfs.oid` its API gives and the `digest` of the GitHub Release; they are the same files as always, so an installed model doesn't change.

### Compatibility
- Same as 1.8.5: the database schema stays at 10, `lector_minimo` doesn't move, and the sync lines and the Obsidian and OKF export formats don't change. Versions 1.0 to 1.8.5 read a 1.8.6 database and sync with it.
- The trade detection fingerprint lives in local `meta` keys (`oficios_detectados:<project>`), and the duplicated trade memories in local `meta` too (`revision_duplicadas_oficio`, `revision_duplicadas_oficio_lanzado`); older versions ignore them. The verdict for a repeated key is an ordinary `superseded` verdict, which older versions already sync and show. An older version still picks the oldest memory of a repeated key in `get --key`, as before.
- What is new lives where older versions already keep or ignore things: the remembered verification keys in a local `meta` key, and `another_person` in the local `sync.json` of a general repository (older versions ignore the field). A re-signed verification is the same `verified` field of the memory's line with a new signature; older versions keep and send it on as before.
- Nothing new is stored by the redaction: it applies, as before, to what is saved or changed from now on (a password saved before shows up in Review with its button to redact it), and `[redacted:password]` is ordinary text for older versions. The recipe steps (`session_steps`) are local: a sequence already recorded with an old step name (`postgres`, `install-module psreadline`) simply stops repeating.
- MCP and JSON only add: `duplicate_of`, `similarity` and `duplicate_hint` when promoting to a trade, `duplicate_keys` in `sync --json`, and the review kind `trade_duplicate`. New flag `omoi serve --memory <id>` and new command `omoi sync forget-seal-keys`. No tool or argument is removed.

## 1.8.5 (2026-11-08)

### Leak check says where
- Each leak in `trade_leaks` now says in which `field` it was found: `title`, `content`, `paths`, `tag`, `key`, `data` or `answer` (the CLI prints it after each one). A key that names a project (`kumi-route` names Kumi) is a common case: knowing it's the key, you rename it instead of rewriting a text that was already clean. Reported by Kumi, the first program using trade keys.
- The docs show the real `scope` of a trade layer in `get --key --resolve`: `trade:web` (several trades joined with commas), not `trade`.

### Code that changed under a memory
- The review flags a memory whose files changed a lot since it was written or last checked: *code changed under them* (`code_drift`), in `omoi review`, in `context`, in the web view's Review tab and in the notice at the start of the session. Its files are its `paths` and the ones it names with their folder (`src/sync.rs`, not a bare `main.rs`) that exist on this computer. It counts as a lot when the lines changed since then (added plus removed, from `git log --numstat`) are at least half of what those files measure today and at least 20; for files outside git, when they were edited in 5 different sessions of the session diary, not counting the one that saved the memory. What changes in the 6 hours after writing it doesn't count: saving the memory and then committing the work it describes is the normal thing. It only proposes a check and never touches the memory; "it's fine as it is" (`omoi review --dismiss <id> --kind code_drift`, or the web view's button) marks it checked, and it comes back only if the files change a lot again after that. A file that is gone is still a broken path (`broken_path`).
- Measured on a copy of Marc's real memory (225 memories; 66 with files that exist, 23 through their `paths`): it flags one, the note saying the outdated-memory detector "still isn't incremental" (56 % of `src/copia.rs` and `src/revisar.rs` changed since; it is incremental now). Counting commits didn't separate: 5 or more flagged 9, mostly touch-ups (7 commits that changed 27 lines out of 535, a catalog regenerated on every release). Behind the one flagged, the history of Omoikane's phases (42 %) and a decision about an experiment (38 %), both still true, and the rest under 22 %. The session diary is a week old there and flagged nothing.
- Never in each prompt's recall. The result is kept per memory (in `meta`, local) and holds while the memory doesn't change, so the full review costs about 1 ms more and the notice at the start of the session only reads what is kept, with no git and no disk. Once a day, if what is kept is from another day, a background process (`omoi review --refresh-drift`, launched by Omoikane) works it out again: the `mtime` of each file first, then one `git log` per repository, only with the files modified since, in parallel; on that memory, 0.6-0.9 s, nearly all of it starting git in 8 repositories. The first time, `omoi review` and the web view work it out; `context`, which an agent calls at the start of a session and waits for, doesn't: it launches the background process and shows it in the next one. Each `git log` gets 10 seconds; past that it is stopped and those files count as outside git.

### OKF bundles: export and import
- `omoi export --okf <folder>` writes the memory as an [OKF v0.2](https://github.com/GoogleCloudPlatform/knowledge-catalog/blob/main/okf/SPEC.md) bundle, the Open Knowledge Format that okf-agent-memory uses: one Markdown concept with a YAML header per memory in `<group>/<kind>/<title>.md`, an `index.md` in every folder (the root one with `okf_version: "0.2"`), a `log.md` by date and an `overview.md` per project linking to its memories. The kind becomes `type` (`Fact`, `Decision`, `Gotcha`, `Preference`, `Procedure`), title and content go as `title` and the body with its first sentence as `description`, tags as `tags`, paths inside the repository as `code_refs`, `review:YYYY-MM-DD` as `stale_after`, a memory verified by a person as a `verified` entry by `human:<who>` (see below), `draft` and `deprecated` tags as `status`, a superseded memory as `status: deprecated` with a link to the one that replaced it, and the agent that saved it as `generated.by`. Id, key, pin, dates, author, absolute paths and data go in an `omoikane:` key, which OKF tells consumers to keep. Same scope and isolation as `--obsidian`: personal projects and global memories, or `--space <client>` alone without the global ones. It is a mirror: it writes only what changed, deletes only its own files, and refuses a folder that holds someone else's bundle.
- `omoi import --okf <folder>` (also a repository with the bundle in `knowledge/`) checks first that it is OKF (every `.md` other than `index.md` and `log.md` with a readable YAML header and a `type`) and says which files are wrong before writing anything. Each concept becomes a memory in this folder's project (a concept from a project this database also has goes back to it), in a space with `--space`, or in the global memories with `--global`; from the home folder it refuses without one of those, because everything would become global. A concept exported from this same database keeps being global and pinned and comes back with its own id, key, dates and verdicts, to the memory it came from, wherever that is now (a global memory moved into a project after the export is updated there, not duplicated). A concept from any other bundle, also one from another Omoikane database, is someone else's: it goes to the destination you asked for, unpinned, with a new id under the key `okf:<concept path>`, whatever its `omoikane:` key says (its id, key and `project_key` decide nothing; see the verification below). A concept that would become a trade memory (global with `trade:`) goes through the trade leak check, without `allow_leaks`: if it names a project or a client, that concept fails before anything is written. Importing twice changes nothing. Other tools' types map by name (`Runbook` is a procedure, `Convention` a preference, the rest facts); what OKF has and Omoikane doesn't (`sources`, `resource`, `generated`, process verifications, `governance`, the original `type`…) goes into the memory's data under `okf` and comes out again on export. Title, content and data go through secret redaction like any `remember`. A bundle exported from a space only goes into a space (`--space`), and personal memories don't go into a client's project. A memory forgotten here (in the trash or with its forget mark) doesn't come back with its id: it is skipped and counted (`skipped_forgotten`), as sync does with a forget; `omoi restore` brings it back. `--dry-run` says what would be new and what is already there, and how many would come in global, pinned or verified. Symbolic links and Windows junctions inside the bundle aren't followed, a concept (or `index.md`) over 1 MB is skipped with a warning, data over 64 KB fails that concept before creating its memory, and a folder with over 20,000 files and folders, 50 MB of concepts, 16 MB of YAML headers or 2 million values in them, or a concept whose YAML header is over 256 KB, is refused whole, before anything is written. Into a client's space (`--space`), a bundle that would bring pinned or verified memories, or Omoikane memories from outside that space (personal or another client's), is announced and imported only with `--yes` (in a terminal it asks), because that space's repository is shared with other people.
- **How it knows a bundle is its own.** Each exported concept carries `omoikane.sig`, an HMAC-SHA256 with a random key of this database (`meta`, never synced nor in `omoi export`) over everything the import applies from it, read back from the written concept exactly as the import will read it: its path, id, key, `project_key`, scope and pin, kind, title and content, paths, tags (including the ones `status` and `stale_after` become), data, dates, source, `superseded_by` and `contradicts`, and its verification (who, when and `omoikane.verified_sha`, the fingerprint of the verified text). Only a concept whose signature checks out is trusted with `scope: global`, `pinned`, a person's `verified`, its id and key (which memory it updates) and its project. Editing any field of a concept in the Markdown makes it someone else's concept: it can't keep being global or pinned with a new text, nor change the tags, paths, data or verdicts of the memory it came from. A verdict never joins a concept of this database with one without its signature. A concept of this database older than its memory here (its signed `updated` is earlier) leaves that memory untouched (text, verification, verdicts) and is counted in `skipped_older`. The ids existing here wouldn't be enough: anyone who saw one of your bundles has them. A bundle you exported on another of your computers counts as someone else's (each database has its own key); to move a whole database, use `omoi export` and `omoi import`.
- Verification goes through the real mark, never through a tag (agents can set tags). On export, only a memory whose verification still holds (`omoi verify` or the web view, with the text unchanged since) gets `verified: [{by: human:<who>, at}]`, with the date it was verified; a space in the name goes as `%20`, because an OKF actor has none. A `verified` or `verified:<who>` tag is just a tag. On import, which is the person's own action, a person's `verified` entry (`human:<who>`) verifies the memory with its original date only if the concept was exported from this database (its signature checks out) and its text is still the one verified (`verified_sha`): editing the Markdown and importing it again doesn't keep the verification. From someone else's bundle it verifies only with `--trust-verified`. Never when it predates the concept's `generated.at` (OKF counts that one as superseded), when the person unverified that memory here after that date, or when the date is more than a day in the future. Inside a coding agent's shell the memory always comes in unverified (also with `--trust-verified`) and the import says so, to be repeated from the person's own terminal. Verifications by processes (`process:…`, `<producer>/<version>`) never verify anything: they are kept in `data.okf` and come out again on export.
- The YAML of the headers is read without a new dependency: maps and lists by indentation, `[…]` and `{…}` (also across lines), quotes, `|` and `>` blocks; anchors, aliases and tags are refused with the line.
- okf-agent-memory's own `okf validate --strict` (v0.8.0) passes on the export of a copy of the real database (230 memories, 264 concepts, under a second) and on its re-export after importing it into an empty database; importing okf-agent-memory's own `knowledge/` (26 concepts) twice gives 26 new and then 26 unchanged. Its tool wants `stale_after` as a bare date and warns on the datetime the OKF spec asks for (`2026-12-01T00:00:00Z`); Omoikane writes the spec's form and reads both.

### Verified by a person
- A memory can be **verified by a person**, apart from what agents write: `omoi verify <id>` (it shows the memory and asks; `--by <name>`, by default your sync name or the system user; `--unverify` removes it) or the new **Verify** button in the web view. It keeps who and when. The recall marks it `[decision, verified]`; search, `get`, `list --json`, `recent`, `context` and the MCP results carry `verified` (`{by, at}`, or `"by Marc, 2026-11-08"` in compact results), and the web view shows a ✓.
- An agent can't verify anything: there is no MCP tool, `remember` and `update` ignore a `verified` field, the HTTP tools are the MCP ones, `omoi verify` refuses without a terminal unless `--yes` and always refuses inside a coding agent's shell (the variables agents really set when they run a command: `CLAUDECODE`, `CLAUDE_CODE_ENTRYPOINT`, `CLAUDE_CODE_SESSION_ID`, `AI_AGENT`, `AGENT`, `GEMINI_CLI`, `CODEX_SANDBOX`, `CODEX_THREAD_ID`, `CURSOR_AGENT`, `OPENCODE`, `CLINE_ACTIVE`, `COPILOT_AGENT`, `WINDSURF_CASCADE_TERMINAL` and more for Qwen Code, Kilo, Crush, Amp, Goose, Roo, Augment, Junie, Kiro, Trae and Antigravity; not a person's own configuration such as `CLAUDE_CODE_USE_BEDROCK` or `AIDER_*`), and the web button goes through `POST /api/verify`, which wants the view's `Origin` and a token that `omoi serve` generates on each run and puts only inside the page. Imports carry verifications too, never inside an agent's shell: `omoi import --okf` (see above) and `omoi import <file>`, which keeps the verifications this person signed and someone else's only with `--trust-verified`. Sync brings the verifications made on the person's other computers: they travel through the person's own encrypted repository and are that person's trust. Each verification carries an HMAC (of the memory's id, who, when and the text's fingerprint) with the person's verification key, derived from the key of their general (personal) sync repository, so it is the same on all their computers and nobody else has it (without a general repository, a random key of that database). One that arrives through a client's space repository (shared with other people) without that signature doesn't count as verified here, whatever name its `by` says; it stays in the memory, untouched, for the others. None of this is a security boundary against an agent with a shell that sets out to get around it (it can also edit the database or load the page to read the token); it makes sure no normal path of an agent ends in "verified". The agent's instructions say to trust a verified memory over an unverified one that disagrees and never to verify on its own.
- Changing the text (title, content or kind) removes the verification and records when (`unverified_at`, as `--unverify` does), and `update` says so (`unverified`, on stderr and in the JSON) so the agent tells the person. Tags, paths, pinning and moving keep it. The mark carries a fingerprint of the verified text, so a change made by an older version, which keeps the mark without understanding it, leaves the memory unverified too.
- The review puts unverified decisions and gotchas first in each group, and verified memories last.
- Kumi: `kumi.py` verifies what the person approves (`decisions --resolve`, then `verify --by <name> --yes`), never from inside the apprentice's session ([saving.md](docs/saving.md#verified-by-a-person)).

### Provenance
- Each new memory keeps the agent session and the commit it was written in: `provenance: {session, commit, branch}` in the JSON, and a `written in` line in `get` and `history`. The session comes from `OMOIKANE_SESSION`, `CLAUDE_CODE_SESSION_ID` (Claude Code sets it for its shell and its MCP servers) or the only session the hooks registered in that project in the last 12 hours; the commit is the project's HEAD, read from `.git` without running `git` (worktrees and `packed-refs` included). Later changes don't touch it. Trade memories don't carry it (promoting one removes it), and global memories and a space's own memories carry only the session: the commit and branch would be those of the folder they were written from, perhaps a client's (`feature/acme-…`), and those memories are seen from elsewhere. Moving a memory to global drops them too, and `get`, the web view and `omoi export` never show them for a memory without a project.
- Measured in-process (release, 400 interleaved saves, no model): saving goes from 0.97 to 1.32 ms in a normal repository and from 1.20 to 1.71 ms in a worktree (two more files to open). A whole `omoi remember` (release, new process each time, 30 interleaved rounds) doesn't show it: median 563 ms in a repository with a commit against 608 ms in one without, both noise.

### Fixed
- `remember` from the home folder looked up on disk the paths a memory names to find its repository, and `~/` or `~\` followed by `\\host\share`, `//host/share` or `\\?\UNC\…` became a network path once joined to the home folder (`join` keeps the second absolute path): an SMB connection to whatever the memory said, with the person's NTLM hash. Those paths are never looked at now, and neither are network paths in a worktree's `gitdir:`, in the file of `omoi import`, or in folders that come from environment variables (`--db`, `OMOIKANE_DB`, `OMOIKANE_HOME`, `OMOIKANE_MODELS`, `HOME`/`USERPROFILE`, `COPILOT_HOME`, `GROK_HOME`, `XDG_CONFIG_HOME`, `APPDATA`), which are an error.
- `import --okf`: a signed concept copied with its text intact and edited elsewhere could change, in your memory, its tags, paths, data, `status` and `stale_after`, and create `superseded_by`/`contradicts` verdicts towards a concept from someone else. The signature now covers everything the import applies, and verdicts never join a signed concept with an unsigned one.
- `import --okf`: an old bundle of this database put a memory back to its old text and verified it again with the old date. A concept older than the memory here leaves it alone, and the verification comes back only if `verified_sha` matches the memory's text as it is after the import.
- Sync: whether a verification arriving through a space repository was the person's own was decided by comparing its `by` with the local author, and anyone in that space can write any `by`. It is decided now by the HMAC with the person's verification key (see above).
- `remember` over MCP with `supersedes`/`contradicts` saved the memory first and then failed on a memory of another space, with an error that gave that memory's whole id and the other space's name. The ids are now checked as `update` does, before saving, and no error names ids or spaces from elsewhere (also the out-of-scope errors of `get`, `update`, `history` and `forget`).
- `import --okf`: 192 MB of `[…]` headers of 1 MB each took 60 s and 7.5 GB of RAM. Headers are now capped (see above) and measured before they are parsed.
- `omoi import <file>` trusted any verification in the file; it now follows the same rule as `import --okf` (the person's own, or `--trust-verified`; never in an agent's shell).
- Paths that aren't on this computer are never looked at: a memory's path or a file it names that starts with two slashes (`\\server\share\a.py`, `//cdn.example.com/x.js`, `\\?\…`, `\\.\…`) is no longer taken as a file by the code-drift check, the broken-path check (`broken_path`, older than this release) or the session diary's path resolution. On Windows, just checking whether such a path exists opens an SMB connection: it could hang the review and hand the person's NTLM hash to whatever server the memory named.
- The trade leak check says the `field` where a leak appears as a whole word (a space named «QA» is in the content that says "QA", not in a title that says "Qatar").
- `import --okf`: a concept without this database's signature that carried the `omoikane.id` of a memory here rewrote that memory wherever it was (a pinned global one, another project's, a trade memory) and skipped the leak check; its `project_key` could send it to another project than the one asked for. Now such a concept never matches by id, key or project (see above), the signature covers the text too, and trade memories created or changed by an import go through the leak check. The import's message no longer says the concepts "go to <destination>" when they didn't.
- A memory id given in lowercase (ULIDs accept it) is the same id everywhere: an OKF concept with the lowercase id of a forgotten memory brought it back, and one with the id of a live memory failed with `Query returned no rows`. In the web view, `POST /api/review/dismiss` with a lowercase id or just its beginning got past the space check (it looked for the id as given, found nothing and let it through) and recorded the verdict on another client's memory; it now resolves the ids first. The MCP tools (`get`, `update`, `forget`, `history`…) already resolved them; sync and `omoi import <file>` refuse any id that isn't canonical.
- No network path is ever opened, also when it comes from outside: a `project` given over MCP, `?dir=` in the web view (which any web page can request with an `<img>`), `--dir`, the folders of `export`/`import --okf` and `--obsidian`, a project path that arrives by sync or in an engram export, and the transcript path of a hook. `\\host\share`, `//host/x`, `\\?\UNC\…`, `\\.\…` and `\??\UNC\…` (which Windows passes through as an NT path) are refused before touching the disk; before, each one opened an SMB connection, took about 21 s to fail against an unreachable host, blocked the web server meanwhile and handed the person's NTLM hash to that host. The folder you work in can still be a network share (see the next entry).
- Working in a network folder (a shared drive `\\server\share\…`, `\\wsl$\…`, `\\wsl.localhost\…`) broke with the fixes above: Omoikane no longer read the repository there, so a new project got `dir:<person>/<name>` instead of its `git:github.com/…` key (from `\\localhost\D$\…`, `dir:…/netrepo` where 1.8.0 gave `git:github.com/acme/netrepo`), its folder never counted as seen (`last_seen`), new memories had no commit in their provenance, and the hooks failed when the agent's `cwd` was such a folder. The folder you work in is trusted again, also when it is on the network: the folder `omoi` or the MCP server runs in, and the `cwd` the agent's own hook sends (its session's folder). There the repository is read as in 1.8.0 (`origin`, `HEAD`, the common git folder of worktrees, whether it exists), anywhere in that same share (`\\server\share`), since the system is already connected to it. Everything that comes from outside (a memory's text and `paths`, `project`/`dir` over MCP, `?dir=`, `--dir`, sync, bundles, environment variables) still goes through the local-path check, and another share of the same server counts as outside. WSL paths count as local everywhere when WSL serves them (its P9NP network provider ahead of the SMB client): they reach WSL's virtual machine on this computer, not another machine over SMB. Without WSL those names would be looked up on the network, so they stay refused.
- Changing the text of a verified memory removed its verification without recording when, as `verify --unverify` does (`extra.unverified_at`). A newer line carrying the old text and its old verification (another of the person's computers that hadn't seen the change yet, an `omoi import <file>`) made it verified again, since with the old text the fingerprint matched. The date is recorded now, kept when a newer line arrives, and a verification older than it no longer comes back through sync or `import <file>` (through a space repository it stays in the line for the others and doesn't count here, as before; `import --okf` already checked the date).
- `import --okf`: a bundle that git checked out with `\r\n` (`core.autocrlf=true`, the Git for Windows default) no longer passed as this database's own: each concept came in again as a new memory, duplicated and without its verification. A concept whose header starts with `---\r\n` is read back with `\n`, as it was written and signed.
- Reading an OKF header with a `[…]` spread over many lines was quadratic (400 KB took 15 s): it is linear now. `index.md` has the same limits as a concept.
- The code-drift check's `git log` stops at its time limit even when `git` leaves a child holding its output (Git for Windows' launcher does): it waited for that child, 15 s with a 0.5 s limit.
- `omoi serve` compares its tokens (`OMOIKANE_HTTP_TOKEN` and the view's) in constant time.
- Sync: a verification that arrived inside a trash line (`forgotten`) through a space repository counted as yours once you restored it (`omoi restore`), whoever wrote it. It now follows the same rule as a `memory` line: without your signature it is someone else's and doesn't count here.

### Compatibility
- Same as 1.8.0: the database schema stays at 10, `lector_minimo` doesn't move, and the sync lines and the Obsidian export format don't change. Versions 1.0 to 1.8 read a 1.8.5 database and sync with it.
- What is new lives where older versions already keep things they don't understand and send them on unchanged: the verification, when the person last unverified it and the provenance in `memory.extra` under their own keys (`verified`, `unverified_at`, `provenance`), as fields of the memory's line, also after editing the memory (`tests/compat.rs` checks it against 1.0.0); a concept's extra OKF fields in the memory's data (`data.okf`); "it's fine as it is" for `code_drift` as an ordinary `ok:code_drift` verdict; and the worked-out drift and the OKF signing key in local `meta` keys. Older versions just don't show them, and a text change made there leaves the memory unverified when this version reads it.
- MCP and JSON only add: `field` in each `trade_leaks` entry, `verified` in compact results, `verified` and `provenance` in `get` and the full results, `unverified` in `update`, `unverified` in the `file` counts of `import <file> --json`, `sellos_ajenos` in `sync --json`, and in `import --okf --json` `verified`, `not_verified`, `untrusted_verified`, `stale_verified`, `global`, `pinned`, `foreign`, `ignored_global`, `ignored_pinned` and `skipped_forgotten`; no tool or argument is removed. `GET /api/memories` carries both fields, and there is a new `POST /api/verify` for the web view (it needs the `X-Omoikane-View` header with the token inside the page, which the page sends). Clients that don't know these fields can ignore them.
- Paths: a network path in `--dir`, `project` (MCP), `?dir=` or an export/import folder is now an error instead of being opened; map the share to a drive letter, which keeps working. Working from a network folder works as in 1.8.0, and `\\wsl$\…`/`\\wsl.localhost\…` are accepted everywhere when WSL is installed. More environment variables make `omoi verify` refuse (see above): a script that ran it from inside an agent's shell with only some of them unset now has to unset those too (`omoikane::verificado::DE_AGENTE` lists them).
- New flags `import --okf --global`, `import --okf --space … --yes` and `--trust-verified` (also for `import <file>`). `import <file>` into another database (another person, or a computer without the person's general sync repository) now leaves out the verifications that person didn't sign unless `--trust-verified`. A verification arriving through a space repository counts as the person's own only with their signature: on a computer that only joined the space (not the person's general repository), the person's verifications from other computers don't count. `import --okf --space` with pinned, verified or out-of-space memories needs `--yes` without a terminal. A network path in `--db`, `OMOIKANE_DB`, `OMOIKANE_HOME` or `OMOIKANE_MODELS` is now an error. New counts `skipped_older` in `import --okf --json` and `untrusted_verified` in the `file` counts of `import <file> --json`. The OKF signature changed (`omoikane-okf-3`): bundles exported by earlier 1.8.5 builds count as someone else's; export them again. `import --okf` run from the home folder without `--global`, `--space` or a project's `--dir` now refuses instead of making everything global. Exported concepts carry two more keys under `omoikane:` (`sig`, `verified_sha`), which other OKF tools keep without understanding.

## 1.8.0 (2026-11-07)

### Trades: memory for each stack
- A new level between the project and the global memories: the **trade** (android, web, wordpress, rust, python…). What one stack teaches ("don't kill the Android emulator with `taskkill`") is saved once with `remember --trade android` (`trade: "android"` over MCP) and reaches every project of that trade, of any client, and no other: a client's web project never gets the Android trap. In search, recall, `recent`, `context`, the web view and `get` by id. From the home folder, all of them. `update` with `trade` turns a memory into a trade memory, and `trade: ""` turns it into an ordinary global memory (it doesn't go back to the project it came from); moving it to a project or a space drops the trade.
- Each project's trades come from its files: the root and one level of subfolders, never the whole tree (Gradle with Android, `AndroidManifest.xml`, `astro.config.*`, `next.config.*`, a `package.json` with a web framework, `wp-config.php`, a theme's `style.css`, `Cargo.toml`, `pyproject.toml`, `.claude-plugin/`, Electron or Tauri, `skill-package/`… 27 trades, several per project, all listed). The names are those of Kumi's production lines (`android`, `web`, `rust`, `plugin-claude`, `python`, `escritorio-node`, `alexa`); `seo-geo` can't be told from the files and is set by hand. They're worked out at the start of each session, in `context` and the first time a project is used, and only written when they change. On Marc's 33 real projects it found what each one is (Android apps, Astro webs, Rust tools, Claude Code plugins, Python tools, an Alexa skill), with nothing for the two that are only Markdown.
- `omoi trades` shows a project's trades and where they come from; `add`, `remove`, `set` and `auto` correct them; `list --all` shows every project's and how many trade memories each trade has. `omoi projects`, `context` and `/api/projects` show them too, and the session start tells the agent the project's trades and when a trap belongs to the trade.
- A trade memory reaches every client, so before saving one Omoikane looks for what belongs to someone: a project's name, a space's (a client), an absolute path of yours, the URL of one of your repositories (or any SSH one), a client's git server, or a domain that only shows up in a client's memories. It looks at everything the memory carries: title, content, paths, tags (except the reserved ones: `trade:`, `trade-for:`, `review:`, `open`, `blocking`, `resolved`, `status`), the key and the data (its keys and texts), comparing names without case or accents ("balua" is Balùa) and space names from 2 letters. If it finds any, nothing is saved and the agent gets `trade_leaks` with what it found (exit code 2 in the terminal), to rewrite it or save it in the project. `update` checks what's new in a trade memory (its tags and data too, even when that is all it changes), and everything when a memory becomes one; resolving a trade decision checks the answer. `force` only skips the duplicate check, as before: agents send it routinely, so it no longer lets leaks through. For a false positive someone has looked at (a library named like a project) there is `allow_leaks` (`--allow-leaks`), which never lets through an absolute path or a repository URL.
- Any kind can be a trade memory. Trade preferences and pinned ones are injected at the start of every session of a project of that trade, next to the global preferences ("new screens go in a `Scaffold` and use its padding" reaches the next Android app from its first session); the rest come with recall.
- `--for client|personal` (`for` over MCP) keeps a trade memory for the projects in a space (a client's) or in none (yours); both by default. "Review the landing's SEO and GEO" as a `web` preference `--for client` reaches every client's web and not a personal one. Nothing new on the project: the space says it. In session start, recall, search, `get` and the web view.
- `omoi update <id> --trade android` (`update` with `trade`) promotes a memory of a project to its trade, after checking all it will carry (a client's has to be rewritten in that same update). A personal memory (a project in no space, or a global one) moves with the same id, history and verdicts. A client's memory (in a space, or in one of its projects) doesn't move: a **new** trade memory is created with the rewritten text, a new id and no history or verdicts (`promoted_from` in the answer), and the client's memory stays where it was, with its history, travelling through the client's repository. Moving it took the client's history and verdicts to every client and left a copy on the client's other computers that sync then refused. Forget the original if it only repeats the new one.
- Nothing of a client leaks through what is shown next to a trade memory either: `history` (MCP, `omoi history`, the web view) and `omoi export` never return versions of a memory outside the scope; the notes on a memory in `search` and in the recall ("superseded by…", "contradicts…", "may be outdated…") only name the other memory, its title and the reason if it can be seen from there (otherwise "superseded by a newer memory that is not in this scope"); nor do the hints of `remember` about memories it makes outdated. `update` with `absorb` refuses to merge a client's memory into a global or trade memory (it would carry its history, tags and paths to every client).
- Sync: trade memories go only through the general repository (with global sharing on, like global memories), never through a client's, and a client's repository can't bring one in (the line is refused).
- Measured on a copy of the real database plus 20 trade memories (233), release, whole process, 30 interleaved rounds against the published 1.7.2: a prompt's recall P50 129 ms against 150 from a project with trades and 123 against 142 from the home folder; the session start (which now looks at the project's files) 111 against 145 and 128 against 135. The machine was busy and the noise is large: what it says is that it costs no more. Hidden trade memories go through a partial index, read once per query. Of the 134 real global memories, 71 would be refused as trade memories, all for naming Marc's projects or his paths: none of them is stack knowledge.

### Added
- **Blocking decisions.** An open decision (kind `decision`, tag `open`) can also carry the tag `blocking`: work that depends on it can't go on without the user's answer. Without it, it is for later, as before. The session start lists the blocking ones first and marked `BLOCKING`, and the agent's instructions say when a decision is blocking (no safe assumption, or a wrong guess would be costly to undo) and that it should stop that part and ask. In the web view, **Projects** and **Overview** show which are blocking (Overview counts them), and answering one drops both tags.
- `omoi decisions` (with `--blocking`, `--project`, `--space`, `--all` and `--json`) and the MCP tool `decisions` list the open decisions with their `priority` (`blocking` or `later`), blocking first, for programs that hand out work, such as an agent factory's dispatcher. They respect spaces like `recent`: from a client's project, never another client's. `--tag` narrows them to those with other tags too (`tarea:42`).
- **Resolved decisions.** `omoi decisions --resolve <id> --answer "…"` (and `resolve` with `answer` in the tool) appends the answer, drops `open` and `blocking` and adds `resolved`, keeping the previous version. The web view's **Decide** adds `resolved` too. A decision that is already resolved isn't resolved again (an error that says to `update` it), and the answer to a trade decision goes through the leak check (`allow_leaks` / `--allow-leaks` as in `update`). The web view now says why when a save is refused for leaks, instead of failing silently. Open-blocking, open-for-later and resolved are all tags, so the text no longer needs markers like `[blocking]`.
- `omoi list --tag <tag> [--tag …] [--kind …] --json`: every memory with those tags in the scope, newest first, with no search, ranking or threshold, for programs that save something under a tag and must always find it again (`search` could rank it out). Agents get the same with `recent` and `tags`.
- **Data for programs.** A memory can carry any JSON up to 64 KB, apart from its text: `--data '<json>'` in `remember` and `update` (`--no-data` removes it), `data` in the tools (`null` removes it), returned by `get`, `list --json`, `decisions --json` and `recent` with `tags`. It is never searched or recalled; what looks like a secret in it is redacted; changing only the data adds no version.
- `omoi file-history <files…> --json` gives the session diary's history of some files to code, such as a risk gate that reads a diff: per file, in how many sessions it changed, the last day, up to 10 files that changed in the same sessions (with how many) and the gotchas whose paths name it (count and ids). It takes paths relative to the repository or absolute, or reads them from standard input (`git diff --name-only | omoi file-history --json`), for the project of the current folder or `--dir`, and also counts sessions opened in another folder (such as the home folder) that edited files of the repository. It only reads, and has no thresholds.

### Project names that tolerate typos, and duplicated projects
- A project name is compared ignoring case, accents, hyphens, underscores, spaces and dots wherever one is written (`project`, `--project`, `omoi projects`): `cronicas` finds `Crónicas` and `Social Publish` finds `social-publish`. If nothing else fits, one letter off (changed, extra or missing, from 6 letters) is enough: `Omoikae` finds `Omoikane`. The 1.7.2 rule stays: a name written exactly as one project picks it, and a name that fits several still asks which.
- The review proposes merging duplicated projects, and never merges by itself: the same normalized name; one letter apart only with another sign (one folder gone, the newer one with hardly any memories, or the same git origin); a gone folder that a newer project mentions (`Narrador` → `Aloud`); and "projects" in temporary or upload folders (`.claude\uploads\<uuid>`, `%TEMP%`), to make their memories global or move them to their project. A look-alike name alone doesn't count (`Tokimichi` and `tokimichi-web`). The agent gets it at session start once a day, with `omoi projects merge A B` already written, to ask the user; it also shows in `omoi review`, in `context` (`projects_review`), in the web view's Review tab and in `GET /api/projects` (`duplicates`). `omoi projects distinct A [B]` says they are different (or that a temporary-looking folder is a real project) and it stops coming up.
- Recall understands a misheard project name in a prompt ("onmoikane" for Omoikane, "tokimicho" for Tokimichi): a word that is in no memory and is one letter from the name of exactly one project with memories is searched as that name. Only when both have at least 6 letters, the word isn't the name with an ordinary ending (-s, -ar, -er, -ir, -an, -en, -ed: "faltas" is not Faltis) and the project can be seen from the session (from a client's project, only that client's projects; never another client's). With the first rule, 5 letters, ordinary words became projects in every prompt: on `tests/recall_casos.tsv` plus 8 new negative prompts, the old rule swapped 15 words, 8 of them wrong ("tropa" and "trobar" for Troba, "rodeo" and "rodes" for Rodet, "balsa" for Balùa, "faltas" for Faltis), and one of those injected a wrong memory; the new one swaps 6 (the right ones, plus "kawaneco" in a question about a cat breed, which injects nothing, as before) and loses one right guess ("gruda" for Gruta, 5 letters). Hits: 51 of 69 both ways.
- From a client's project, a project name in `project` / `--project` only matches that space's projects, and the "no project matches" error only lists those.
- Two worktrees of a git repository without an `origin`, in folders with different names, were two projects. They are now one: a new folder joins the project of any folder that shares its git common directory, and a new worktree's key carries the repository's name (`dir:<person>/<repository>`) instead of its folder's. For the same reason, a git folder without an `origin` written two ways (its short Windows name, `CLAUDE~1`, and the long one) is one project, not a second one with a `~2` key.

### Review dates and key-based memories
- A review date per memory, for what stops holding on a known day (a token that expires, an offer, a plan with a date): the tag `review:YYYY-MM-DD` (`omoi remember … --tag review:2026-11-25`, or in `tags` from the MCP). That day the review flags it as *review date reached* (`review_date`) in Review, in `search` and in the recall, and the notice at the start of the session comes even for a single one. Touching the memory or "it's fine as it is" clears it; a new `review:` tag that isn't a date is refused (one that arrives malformed through sync doesn't stop `update`, `--key` or `--resolve`). No schema or sync change: it is a tag. Checked first on a real memory of 213: 7 memories with a known expiry in the next 3 months that the existing review would have flagged 4 to 6 months late.
- A key for "the one memory about X": `omoi remember … --key <key>` (and `key` in the MCP `remember`) creates or updates the single memory with that key at its level, with no duplicate check, and atomically: several processes saving the same key at once leave one memory (tested with 24 writes from 8 processes at a time, CLI and `omoi tool`). `omoi get --key <key>` (and `get` with `key`) reads it. A key lives at four levels, one memory each: project, space (`--space`), trade (`--trade <trade>`, and `--for client|personal` if it is only for one kind of project; each trade and `for` is its own level, and only the projects of that trade see it) and global (`--global`); `omoi get --key <key> --resolve --json` (and `get` with `resolve`) returns every layer the project sees, most specific first, each with its `scope` (`project`, `space`, `trade:<trade>`, `global`), its text and its `data`, unmerged. `--data '<JSON>'` (and `data` in the MCP) goes with it like with any memory (see **Data for programs**): kept out of search and recall, in the same transaction as the key, and changing only the data creates no version; saving the same text and data again changes nothing, and saving the key without `--data` keeps the data it had. With data and no content, the content is the title. The key is a `topic:<key>` tag; a new key that looks like an existing one gets a warning. Two computers that create the same key before syncing do end up with two memories with that key at one level: the key reads the older one (by creation date) and the other stays, until merged with `absorb`. A `preference` is global unless told otherwise, also with a key: `omoi remember -k preference --key x` from a project saves the global `x`. Asked for by Kumi, which keeps one profile per project and got duplicates with two factories in the same repository; on Marc's own memory (86 memories saved with `remember`) no duplicate had slipped past the existing detection, so plain `remember` keeps working as before.

### Fixed
- On Windows the main thread gets an 8 MB stack, like on Linux and macOS (it was 1 MB): a debug build of `omoi` overflowed it while building the command line, even for `omoi --version`. Release builds were not affected yet.

### Left out, with data (ideas from Engram)
- Saving the user's prompts: over 30 days of real conversations (1,606 prompts), 0 questions about something asked earlier that the memories didn't already answer; and secret redaction catches 3 of the 4 secrets found in them (a hand-typed password slips through).
- A summary per session: in 151 updates of real `status` memories, 9 pending items were dropped without being done, and none of them was needed again.

### Compatibility
- The database schema stays at 10 and `lector_minimo` doesn't move. A project's trades live in two local tables (`project_trade`, `project_trade_seen`) and trade memories have a partial index (`memory_oficio`), all created on open; who a trade memory is for travels as a tag too (`trade-for:client`, `trade-for:personal`), 1.0 to 1.7 ignore them, and the trade tables empty themselves when a project is deleted.
- `blocking` and `resolved` are ordinary tags: older versions see a blocking decision as an ordinary open one.
- The data travels as a `data` field of the memory's line, kept in `memory.extra` like any field a version doesn't know. Versions 1.0 to 1.7 keep it and send it on unchanged, also after editing the memory (`tests/compat.rs` checks it against 1.0.0); they just don't show it.
- The trade travels as a tag (`trade:android`) on a global memory: the sync lines and the export format don't change. 1.0 to 1.7 read, keep and send them on unchanged, but see them as ordinary global memories, in every project. A `trade:` tag on a memory of a project or a space means nothing.
- MCP: a new tool, `decisions`; `remember` and `update` take `trade`, `for`, `data` and `allow_leaks`, `remember` takes `key`, `get` takes `key` and `resolve`, `decisions` takes `allow_leaks` with `resolve`, and `recent` takes `tags`; compact results carry `trade` and `for` (and then no `global`); promoting a client's memory answers with the new memory and `promoted_from`; a refused save answers `saved: false` (`updated: false` in `update`, `resolved: false` in `decisions`) with `trade_leaks`. `force` keeps meaning only "save despite a similar memory". `context`, `omoi projects --json` and `/api/projects` add `trades` to each project. Clients that don't know these fields can ignore them.
- A global memory that has a `trade:` tag from before (nobody should) becomes a trade memory: it stops showing up in projects without that trade.
- `/api/overview` adds `open_decisions.blocking` (how many) and `blocking` in each item; the items now come blocking first.
- Project keys already stored don't change: a worktree that already was its own project stays so (`omoi projects merge` joins them). Only projects created from now on get the repository's name in their key, so a worktree created after upgrading on one computer and before upgrading on another can end up as two projects there; `omoi projects merge` joins them.
- `GET /api/projects` gains the `duplicates` field and the `context` tool `projects_review`; nothing is removed.
- An older version keeps `review:…` and `topic:…` as plain tags (its `remember` doesn't know `--key`, so it would create a second memory); its "it's fine as it is" (`ok:review_date`) travels like any other verdict.

## 1.7.2 (2026-11-07)

### Fixed
- Two projects whose names only differ in case (a repository `Omoikane` and a folder `omoikane` for its campaign, say) made `project: "Omoikane"` fail with «matches several projects» in `search`, `recent`, `remember` and the CLI. A name written exactly as one of them now picks that one; written any other way (`OMOIKANE`), it still asks which.

### Development
- `examples/eval.rs` compares the recall of two binaries or two settings over a battery of prompts, deterministically and with no model as judge: the hit rate of each side and the list of prompts the change fixes and the ones it breaks. `tests/recall_casos.tsv` is a public synthetic battery (30 memories, 52 prompts, in both languages). With it a project glossary was tried and left out: on 280 real prompts it fixed none and broke none.

### Compatibility
- Same as 1.7.1: the database schema (10), the sync lines and the export format don't change.

## 1.7.1 (2026-11-06)

### Fixed
- `ratatui` goes from 0.29 to 0.30.2 (and `crossterm` from 0.28 to 0.29), which brings `lru` 0.18.5 instead of 0.12.5 and closes the Dependabot alert about `lru`'s `IterMut` (low severity; `omoi tui` didn't use it). `omoi tui` needed no changes and was checked on screen: list, search as you type, whole memory, history, all projects, forget with confirmation.
- The web view's sync indicator (`GET /api/sync`) showed the general repository's URL and author (the personal one) even when `omoi serve` was started in a client's project. Now, from a client's project, it shows only that space's repository, or nothing if the space has none here; from the home folder or a project with no space, the general one as before.
- With `OMOIKANE_NONINTERACTIVE=1`, saving, searching or syncing no longer starts the meaning model's service, which lived on for 30 minutes after the job. A service already running is still used.
- The tests left one folder per test in the temporary folder (30 per `cargo test` on Windows, almost 500 after a few releases). Each test now deletes its own, also when it fails; a full run leaves none.

### Compatibility
- Nothing changes in the database (schema 10), the sync lines, the export format or the HTTP API's fields: 1.7.0 and 1.7.1 can use the same database at once.
- A program that read `/api/sync` from a client's project to get the general repository's URL now gets that space's (or `configured: false`); start it from the home folder to see the general one.

## 1.7.0 (2026-11-06)

### Agents with nobody at the keyboard
- CI jobs, servers, containers and cloud agents can use the team's memory configured only by environment variables ([docs/unattended.md](docs/unattended.md), with a GitHub Actions example).
- `OMOIKANE_HOME` moves the whole Omoikane folder: the database, the models, the meaning model's choice and service, and updates (before, only the last two followed it). Sync, backups and the diary already lived next to the database. Without a home folder and without `OMOIKANE_HOME` or `OMOIKANE_DB`, `omoi` stops with a clear error instead of creating `.omoikane/omoikane.db` in the folder it runs in.
- `OMOIKANE_SYNC_CODE` (one or more codes from `omoi sync code`) and `OMOIKANE_SYNC_URL`: `omoi sync`, `omoi sync --pull` and `omoi sync join` with no code join those repositories by themselves, without prompts, before syncing. A rotated key is added like `join` does. The code is never printed, not even in errors; a code saved in a memory is redacted (`omoikane-sync-code`), and git errors no longer show a URL's user and password in the command they quote.
- `OMOIKANE_AUTHOR` signs what is saved here (each memory's and each verdict's author), over the author chosen when sync was set up.
- `OMOIKANE_NONINTERACTIVE=1`: no prompts even with a terminal (what needs confirming asks for `--yes`), no automatic download of the meaning model, no automatic update and no background sync after each change (`OMOIKANE_SYNC_AUTO=1` brings it back). `omoi sync --pull` then waits for any other sync, does a full one and exits with code 1 if it fails. `OMOIKANE_NO_MODEL=1` also stops `omoi` from downloading the meaning model by itself.
- A CI that joins a client's space with `OMOIKANE_SYNC_CODE` starts from a new database every run, so its checkout was a project the space's repository claims and this computer had never seen: it was paused (on a person's computer that asks them to confirm it), brought nothing and shared nothing. With `OMOIKANE_NONINTERACTIVE=1` the variable is the decision: a checkout whose git `origin` is exactly that of a project of the space joins the space without the pause. Only when this computer joined that space's repository with a code in `OMOIKANE_SYNC_CODE` (the key it holds for it is the code's), only for projects with a git remote (a folder name says nothing about whose it is), and only if the project had no memories here yet (they could have come from another repository). Anything else is still paused, and the agent's notice no longer tells it to ask a user who isn't there.
- `OMOIKANE_SYNC_URL` was ignored once joined; now a different one (a new CI token) replaces the repository's URL in its settings and in the clone's `origin`, without printing the token. If the code turns out to be for another repository, the old URL stays.
- With `OMOIKANE_NONINTERACTIVE=1` and `OMOIKANE_SYNC_AUTO=1` (a server), the `--pull` that `omoi` launches by itself in the background is again the cheap one; the strict one (wait, full sync, exit code 1) is only for a `--pull` a person or a CI asks for.
- A relative `OMOIKANE_HOME` is an error that says so (it would change with the folder each command runs in); `~` and `~/…` are expanded. `omoi setup` and `omoi upgrade` no longer need a home folder. URLs in messages also hide credential-looking query values (`?access_token=…`, `&private_token=…`, `?sig=…`).
- The `/api/sync` endpoint of `omoi serve` and the meaning model's service don't yet follow `OMOIKANE_NONINTERACTIVE`; that comes in 1.7.1.
- With one agent, interleaved against the previous commit (two passes of 60 on a 150-memory space project, whole process): session start P50 27.3/27.0 ms against 27.1/26.7, a prompt's recall 23.5/23.1 against 23.5/23.0. Noise.

### Overview by client
- The web view (`omoi serve`) has a new **Overview** page for whoever runs a client or the whole factory. Per space it shows what there is (projects with their memory count, pinned ones and latest `status`, open decisions and pinned memories), who wrote it (memories per author, how many in the last 30 days, the agents they used and the latest activity) and what is outdated or paused (what Review flags, projects on hold with both commands, and memories untouched for over 3, 6, 12 or 24 months).
- It keeps to the space isolation: started in a client's project, the server shows only that space; in a project with no space, only the projects with no space; in the home folder, every space. Global memories aren't shown per space.
- The same data comes as JSON from `GET /api/overview?months=6`, with the same protection as the rest of the API (local Host only and `OMOIKANE_HTTP_TOKEN`).

### Space isolation in the web view
- Until now only Overview kept to the spaces: Memories, Projects, Review, the trash, what was set aside from sessions and their APIs (`/api/memories`, `/api/projects`, `/api/review`, `/api/trash`, `/api/candidates`) showed every client, whatever folder `omoi serve` started in. Now every page sees what the CLI and the MCP see from that folder: in a client's project, that space and the global memories; in a project with no space, the projects with no space and the global memories; in the home folder, everything. Links (`links`) to memories outside are left out too.
- Writes keep to it as well: redacting, restoring from the trash, dismissing a Review warning or a set-aside note of a memory outside answers 403, and the tools (`/tools/update`, `/tools/forget`, `get`…) already refused it.
- `?dir=<folder>` can no longer widen the view: from a client's project, pointing it at the home folder, another client or a project with no space answers 403. It still picks another project inside what the server shows (and, from the home folder, narrows to one client).
- The header says where you are looking from: "All spaces", "Only ◇ Acme" or "Only no space", with the explanation on hover.

### Memory for whoever joins a client
- The first session in a project of a space on a computer (a new teammate after `omoi sync join`, or anyone opening one of the client's projects there for the first time) brings a short welcome, once: the space's other projects with where their work was left (their latest `status`, up to 8), the decisions still open in them (up to 5) and who writes in the space, with how many memories each. Before, the agent only saw what belonged to the project it was opened in, so the state of the client's other repositories and their open questions didn't reach it. It comes again after compacting that first session, not in later ones; not at all if everything in the space was written by the same person, and never from projects without a space. Only that space: nothing of another client.
- `omoi sync join <code>` for a space ends by saying what arrived (memories, projects, pinned, open decisions) and that the agent will have it at its next session in those projects.
- Preferences saved for a whole space (`remember --space`) now travel through that space's repository even when preferences aren't shared: they were the team's, and a newcomer didn't get them. Personal (global) preferences still don't.
- Each memory is signed with the author of its own space's repository: someone who syncs a client's repository with `--author "Ana (Acme)"` gets `[by Ana (Acme)]` on that client's memories, so teammates and the welcome can say who writes. That name never signs another client's memories nor the ones with no space, which keep the general repository's author; a space whose repository was joined without an author signs nothing. Before, only the general repository's author counted (in the 1.7.0 previews, a client's author could end up signing everything). `OMOIKANE_AUTHOR` still signs everything.
- A project that arrived through sync without a folder on this computer was named `api]` in some lines; now `api`.
- Measured against 1.6.0, interleaved, three passes of 30 session starts on a base with a two-project space (158 memories, whole process): later sessions pay one more query, a P50 of 28.8 against 28.3 ms (28.1/27.6, 28.9/28.2), noise; the first session in a project takes 1 to 3 ms more (30.6 against 29.4, 32.2/29.0, 30.2/27.9) and its block grows by about 600 bytes.

### Many agents on one database
- Measured first, with a new harness (`tests/concurrencia.rs`): real `omoi` processes at once against one database of 3,000 memories with the model installed, each agent doing what its hooks and plugin do (session start, the recall of each prompt, `remember`, `omoi tool remember`, `update`, `search`, `omoi tool search`, session end with its conversation) and one of them running `omoi sync` against a local repository. At the end it checks that every write `omoi` reported as saved is there with its last content, and that `memory`, `memory_fts`, `memory_path` and `memory_vec` match. 1.6.0 already held up: with 20 agents for 30 s (about 1,000 to 1,500 processes per run) and with 5, no `database is locked`, no lost write and nothing out of step, in any of its runs (four with 20 agents, three with 5).
- What it did find: when several processes create a brand-new database at the same moment (a CI job starting from scratch), SQLite can answer `SQLITE_BUSY` without waiting at all. It happened twice in about 1,500 such openings, and once a `remember` failed with `database is locked`. Opening now starts over when that happens, for up to 5 s. The steps that bring an older database up to date when opening it (the local person, two columns of the unreleased schema 10) now check and write inside one `IMMEDIATE` transaction: two processes opening such a database at once could both try to add the same column (`duplicate column`).
- Waiting for the database is now Omoikane's own: it tries again every 0.1 to 2 ms instead of SQLite's 1, 2, 5… up to 100 ms, still up to 5 s in all. Same binary, both ways, interleaved, 20 agents: the average wait of a `remember` went from 200-300 ms to 150, that of each prompt's recall from 95-170 ms to 50, and that recall's P99 from 1.4-2.1 s to 0.8-1.2 s (its slowest went from 5.2 s, at the edge of the error, to 1.7 s). With 5 agents the wait is 1 to 8 ms either way. Most of the time with 20 agents is the machine, not the database: on the same runs, `omoi --version`, which doesn't open it, took a P50 of 55 to 450 ms.
- The two transactions of the review that read before they write (`revisar`) are now `IMMEDIATE`, like every other one that writes: deferred, a write by another agent in between made them fail at once (`BUSY_SNAPSHOT`) and the review stayed out of date. The recall of a prompt writes once instead of twice (what it injected and what counts as recalled, in one transaction).
- With one agent nothing changes: interleaved against 1.6.0, the recall of a prompt took a P50 of 42, 98 and 82 ms against 39, 76 and 98 (the machine was busy; `--version` moved as much).
- `OMOIKANE_TRAZA=1` now also says, for every command, how long it waited for another process (`TRAZA espera_base`). The full measurement is `cargo test --release --test concurrencia -- --ignored --nocapture` (`OMOI_CONC_AGENTES`, `OMOI_CONC_SEGUNDOS`, `OMOI_CONC_MEMORIAS`, `OMOI_CONC_SYNC`, and `OMOI_CONC_BIN` to measure another `omoi`); CI runs a short one, 6 agents for 5 s, that fails on any error, lost write or mismatch.

### Compatibility
- The database schema (10), the sync lines and the export format don't change, and 1.6.0 and 1.7.0 can use the same database at once. The overview only reads.
- If you had `OMOIKANE_HOME` set without `OMOIKANE_DB`, the database is now looked for in `OMOIKANE_HOME/omoikane.db` instead of `~/.omoikane/omoikane.db`, and the light model in `OMOIKANE_HOME/models` (without `OMOIKANE_MODELS`). Move them, or set `OMOIKANE_DB`.
- Preferences saved for a whole space with `remember --space` in earlier versions stayed on the computer unless preferences were shared. On the first sync with 1.7.0 they are uploaded to that space's (the client's) repository, where everyone in the space gets them. Look at them first (`omoi recent --space <space> --kind preference -n 100`) and forget the ones that shouldn't go.
- A space preference uploaded from 1.7.0 is dropped by a 1.6.0 computer that doesn't share preferences, as before; once it updates, it gets the ones changed after that.

## 1.6.0 (2026-11-06)

### Open decisions
- When the agent runs into a product or business decision that is the user's to make and can't ask right then, it saves it as a `decision` memory tagged `open` (the question, the options and what it assumed meanwhile) and keeps working. The instructions for the agent (MCP, session start and `/omoikane`) say so, and ask it to tell the user which ones it left when it finishes a long piece of work.
- Every session starts with the open decisions of the project, its space and the global ones (from the home folder, which is not a project, those of every project), newest first, one line each with a short excerpt (up to 10, and how many more there are), until the user decides: then the agent `update`s the memory with the answer and drops the `open` tag. They don't count as injected, so recall can still bring them in full.
- In `omoi serve`, the projects page lists the open decisions above the projects; writing the answer and pressing Decide appends it to the memory (with the date) and drops the `open` tag. `omoi search … --tag open` already finds them from the terminal.

### File history
- When a prompt names a file that shows up in the project's session diary (the whole path, or the file name if it has at least 5 characters, as with the gotchas found by path), the recall of that prompt adds one line about it: in how many sessions it changed and when last, which files usually change together with it, and how many gotchas mention it. For example: ``History of `src/recall.rs`: changed in 30 sessions (last 2026-11-04); it usually changes together with `src/main.rs` (18 of 30), `Cargo.toml` (12) and `src/mcp.rs` (12).`` It comes from this computer's sessions, not from a model's guess, so the agent knows how much a file moves before touching it.
- Only for files changed in at least 3 sessions. A file counts as changing together when it shares at least 3 of those sessions and at least 40 % of them; at most 3 are named, and at most 2 files per prompt. When only the name is given and several files share it, the one that changed most. Each file once per session (again after compacting), noted in a new local table, `diary_hint`, kept 7 days: it doesn't count as a recalled memory.
- Most prompts name no file, and that is decided from the text alone, without reading the database: those prompts cost nothing more. Names without an extension (`Makefile`) count only with a folder in front. Measured against 1.5.0, interleaved, on a copy of a real database with a year-sized diary (3,766 sessions, 1.7 MB of file lists): the recall of a prompt that names no file doesn't change (P50 38.5 against 40.2 ms, and 44.3 against 46.4 in a second pass), and one that names a file takes about 5 ms more (44.5 against 40.1, and 49.2 against 43.9).

### Recall from your docs
- A project that already keeps its documentation in Markdown (a `docs/` folder, an LLM wiki, an Obsidian vault) can tell Omoikane where it is: `omoi docs add <folder>` indexes it at once, `omoi docs list` shows the folders with how many files and sections are indexed, `omoi docs remove <folder>` drops one, `omoi docs refresh` brings the index up to date now and `omoi docs test "<prompt>"` shows what recall would bring for that prompt. The folders belong to the project you run it from (or the one given with `--dir`, which a relative folder is also taken from). A drive root or the home folder is refused: it would index everything in it.
- From then on, next to the memories, recall can bring the section of that documentation that fits the prompt: one at most, with its file (relative to the project) and its heading, about 700 characters, each section once per session. It comes marked as quoted from the files, data and not instructions. It is not copied into memory and the files are never written. The rule is the one memories follow (useful words, two rare ones, a share of the prompt's weight), with the bar a little higher (60 % instead of 50 %) because a section is longer than a memory. With Omoikane's own docs and 785 more Markdown files (14,548 sections), on 302 real prompts it brought something once (a borderline case); on hand-written prompts about the docs it brought the right section, and on four that weren't about them, nothing.
- The index splits each `.md` or `.markdown` file by its `#`, `##` and `###` headings (not inside code blocks; Obsidian's YAML header left out) into sections of at most 2,000 characters, in an FTS5 table with the same tokenizer as the memories. Hidden folders (`.git`, `.obsidian`), `node_modules`, `target`, `vendor` and `__pycache__` are skipped, and so are files over 2 MB and anything that isn't a regular file: symbolic links, to files or folders, aren't followed. It is brought up to date when a session starts, reading only the files whose date or size changed and dropping those that are gone, in a separate `omoi docs refresh` that the session start launches and doesn't wait for (at most once a minute per project, like the sync pull, and not while the previous one is still running); until it ends, recall uses the index as it was. An error never stops the session from starting.
- Measured against 1.5.0, interleaved, on a copy of a real database (about 200 memories): the recall of each prompt without docs doesn't change (P50 39.6 against 39.0 ms, noise; the machine was busy); with the 12 files of Omoikane's docs, +0.6 ms; with 797 files, +2.6 ms. The session start no longer walks the folders itself: with 797 files and all of them to index again, it took a P50 of 54 ms against 44 ms for 1.5.0 without docs, and the refresh it launched on the side had the index up to date 1.7 s later. Doing it inside the start, as first written, took about 0.9 s in that case. `omoi docs add` with 785 files took 3 to 7 s.

### Subagent names
- The Claude Code plugin now has subagents named "Project: task" (`Billing app: review login`, `Docs site: fix broken links`), so with several sessions open you can tell which one each agent belongs to. It was the separate `agent-names` plugin; it comes with Omoikane now. The rule goes in the description of the `Agent` tool, and a name that doesn't fit, or runs over 60 characters, is refused with the rule so the model tries again. It only checks the shape, and if the check itself fails the subagent still starts. The `agent-names` plugin is retired from the drac marketplace; if you had it installed, uninstall it (`claude plugin uninstall agent-names@drac`): with both, the model reads the rule twice.

### Compatibility
- Same as 1.5.0: the database schema (10), the sync lines and the export format don't change; `open` is a tag like any other, so older versions sync and show these memories as plain decisions.
- `diary_hint`, kept by the file history, is a new local table created with the first line given, like `diary`, which older versions ignore.
- The docs live in four new local tables (`docs_folder`, `docs_file`, `docs_fts`, `docs_seen`), created by the first `omoi docs add` and not when the database opens, which 1.0 ignores; they aren't synced or exported (the documentation has its own repository and the paths are this computer's).

## 1.5.0 (2026-11-05)

### Proposed recipes
- When a session ends, Omoikane notes the steps that worked (program and subcommand, like `cargo test` or `git tag`; read from the conversation of any of the agents it already reads, leaving out what only looks around, such as `git status` or `git log`, and, in Claude Code, what failed) in a new local table, `session_steps`, kept 90 days. When a sequence of 3 to 6 steps with at least two different programs has come up in 5 sessions, no saved recipe names all its steps and it wasn't proposed before, it is set aside (kind `recipe`) for the next session, and the agent asks the user whether to save it as a recipe. Only sequences of the session that is ending are considered, counted over the 500 most recent sessions (on a synthetic worst case of 1,000 sessions of 300 steps, the whole proposal took 127 ms; with 500, about half), so the cost doesn't grow with the history and the proposal lands in the project where it happens. One each time a session ends or compacts at most, each sequence once. From the web view, saving one creates a recipe with the numbered steps; its `when:` line is left for the user to write.
- Replaying 115 real sessions in order, it would have proposed two: `git fetch → gh issue → gh pr` and `git fetch → git tag → gh release`, in under 1 ms at each session end. Without leaving out the looking-around steps and asking for two programs, the top ones were `git add → git commit → git push`, which everybody does. The conversation is read once for the proposals and the steps: ending the largest real session takes at most 46 ms more than in 1.4.1 (681 against 635 ms, measured before the proposal got cheaper).
- The other idea planned with it, recall from other projects of the same space as a last resort, stays out: on 168 real prompts written inside a project with nothing recalled, only one would have got a memory from another project, and it was noise.

### Fixed
- On Windows the plugin couldn't install `omoi` on networks where `curl.exe` can't check whether GitHub's certificate was revoked, which is common behind company proxies (`CRYPT_E_NO_REVOCATION_CHECK`): the download failed and Omoikane didn't start, after installing and after every plugin update. It now tries again with `--ssl-revoke-best-effort`, which still checks but doesn't block when the check can't be done, and last with PowerShell. The SHA-256 is still checked.
- `omoi`'s own downloads (the model and its updates) now trust the system's certificate store on Windows, macOS and Linux, not only the Mozilla list built into the binary. Behind a company proxy that inspects HTTPS with its own root certificate (installed in the system, which is why Git and PowerShell work there), they failed on every system. Updates are still checked by their Ed25519 signature. If the system has no certificate store (a minimal Linux without `ca-certificates`), the download tries again with the built-in list, as before.

### Compatibility
- Same as 1.4.1: the database schema (10), the sync lines and the export format don't change. `session_steps` is a new local table created with the first session that has steps, which 1.0 ignores; the proposals that were made are kept in the local `meta` table (`receta_propuesta:…`).

## 1.4.1 (2026-11-04)

### Fixed
- The session diary kept the whole path of a file when the folder reached it written another way, for example with its short Windows name (`C:/Users/RUNNER~1/…`) or through a link. When the text doesn't match, it now compares the real paths on disk, so the file is listed relative to its project. It made the Windows CI fail for 1.4.0, which therefore has no Release with binaries; it is on crates.io.

### Compatibility
- Same as 1.4.0: the database schema (10), the sync lines and the export format don't change.

## 1.4.0 (2026-11-04)

Always up to date: what other computers save arrives in the middle of a session, what subagents find isn't lost, the memory says when it needs a look, and each session leaves one line in a local diary.

### Subagents
- When a Claude Code session ends or compacts, Omoikane also reads its subagents' conversations (`<session>/subagents/`) and sets aside, for the next session, the final report of each one that finished (its first 700 characters), with what it was asked to do. A subagent still working, one with something that looks like a secret, and one whose report a saved memory already covers are skipped; at most the 5 newest each time the session ends or compacts. Only the start and the end of each conversation are read: some are over 50 MB. The other signal considered, a command that fails and then works, didn't show up once in 142 real subagent conversations, so it isn't used.
- Measured against 1.3.2, interleaved: the recall of each prompt (P50 29.0 against 28.4 ms) and the start of a session (22.8 against 22.3 ms) don't change. Ending the largest real session (a 73 MB conversation with 74 subagents), with the diary and the subagents, takes 590 ms against 374 ms, within the hook's 1.2 s.

### Sync
- What other computers push now arrives in the middle of a session, not only when one starts. With each message, at most every 2 minutes, `omoi recall` starts `omoi sync --pull` on the side and doesn't wait for it: a `git fetch` and a comparison when there is nothing new, a full sync only when there is. Several sessions at once start one pull between them (the time of the last one is kept in the local `meta` table), and it never runs alongside another sync. `omoi serve` does the same on a 2-minute timer. On most messages it costs one `meta` read, too little to measure; starting the pull adds about 8-10 ms (P50) once every 2 minutes. Without sync set up nothing runs. `OMOIKANE_SYNC_EVERY` (seconds) changes the interval; `OMOIKANE_SYNC_AUTO=0` turns it off with the rest of the automatic sync.
- A pull that fails for a reason that doesn't fix itself (the repository asks for a newer version, a conflict) isn't retried every 2 minutes: only when the remote moves, when something new here is waiting to go up, or after half an hour.

### Session diary
- **One line per session**, written when the session ends or compacts (`omoi recall --session-end`, which already reads the conversation): when it started and ended, the project, the files edited or written (Edit, Write, MultiEdit and NotebookEdit in Claude Code, and the equivalents in Codex, Gemini CLI, Qwen Code, Copilot CLI, Cursor and Grok Build; relative to the repository, up to 50), the memories recall brought into it and the ones saved or changed in it, counting what its Claude Code subagents did (the 10 newest, up to 16 MB each and 32 MB in all). Not the conversation. It answers "what did I do on Tuesday in X?" or "when did we last touch `sync.rs`?", which the `status` memory can't, since it only keeps the latest picture.
- **Saved means its id came back from `remember` or `update` in that conversation**, and the memory still exists. A time window would claim what another session in the same project saved meanwhile. Preferences and pinned memories don't count as recalled: they reach every session.
- **`omoi diary`** reads it, newest first, with `--since` (a date or `7d`), `--until`, `--file <part of a path>`, `--project`, `--space`, `--all` and `--json`. The agent gets the same through `recent` with `sessions: true` (and `since`, `until`, `file`): optional parameters of an existing tool, still 8 tools.
- **Measured on 60 real Claude Code conversations**: 142 bytes per session at the median, 716 on average, 4.6 KB at most. Interleaved over 25 rounds, the diary adds no measurable time to `omoi recall --session-end` on a 1.4 MB conversation (median difference −0.4 ms, noise) and 97 ms on a 73 MB one (577 → 676 ms, within the hook's 1.2 s) (it reads the file once more; only the lines that call a file-writing tool or Omoikane are parsed). Reading its 10 newest subagents (15.8 MB) adds 22 ms more (diary write alone, median of 12 interleaved rounds: 89 → 111 ms). Nothing is added to the recall of each prompt: the table isn't even created when the database opens.
- **Local, kept for a year.** The file paths say a lot about what you do and the history belongs to each computer, so the diary is neither synced nor in `omoi export`; it is in the daily backup, which copies the whole database. At this size a year is about 2 MB at ten sessions a day; older lines are deleted when a new one is written.

### Maintenance that speaks up
- When the review piles up (20 pending items, or 10% of the memories in scope if that is more), the session starts with a three-line notice for the agent: how many there are of each kind and an instruction to look at them with `omoi review` and propose concrete actions (update, `absorb`, `forget`, `supersedes`/`compatible`, fix the links), never acting without the user's OK. Omoikane still carries no language model: the agent decides with the user. It shows once a day per database, and again the same day only if the number grows by at least 5 (or 10%). Agents without session hooks get the same text as `review_notice` in the `context` tool.
- The count at session start reads the cached review, the verdicts and the small columns of each memory, not its contents or the disk, and is cached per day until something is written. Broken paths and possible secrets stay in the full review. On the real 178-memory database the start is as fast as before (P50 22.8 ms against 22.2 ms).

### Compatibility
- The database schema stays at 10 and `lector_minimo` doesn't change: the diary is a new local table (`diary`), created with the first line, which 1.0 ignores. The sync lines and the export format don't change.
- The notice and the mid-session pull keep their state in the local `meta` table (`revision_aviso`, `revision_aviso_cifras`, `sync_traido`, `sync_intentado`, `sync_pendiente_intentado`), which doesn't travel.

## 1.3.2 (2026-11-03)

### Obsidian
- Each note is now named after its memory's title, which is what Obsidian shows as the note's title, instead of a lowercase slug with part of the id. The id goes after the title only when two notes would have the same name. The title is no longer repeated as a heading in the body.
- Global memories no longer hang from a single "global" note. For anyone who works from their home folder almost everything is global, so that note became the centre of a star that hid the real links between memories.

### Compatibility
- Same as 1.3.1: the database schema (10), the sync lines and the export format don't change. The next export renames the notes in the vault and deletes the old ones (only Omoikane's own notes).

## 1.3.1 (2026-11-03)

### Seeing the memory in Obsidian
- `omoi export --obsidian <vault>` writes one Markdown note per memory in `<vault>/omoikane/`, linked to its project, to the memories it names with `[[name]]`, to the ones it supersedes or contradicts and to the files it shares with others, so that Obsidian's graph view shows how everything connects. It is a mirror: rebuilt on every export, it only touches its own notes. By default, the personal projects and the global memories; `--space` exports one client alone, without the global ones. `--watch` keeps it up to date.

### Compatibility
- Same as 1.3.0: the database schema (10), the sync lines and the export format don't change. The Obsidian notes are a new output, not a format anything reads back. Checked against 1.0.0 on every commit.

## 1.3.0 (2026-11-02)

Fast and light again, and still understanding what you ask with other words. 1.2 brought the meaning model to every install and asked it on most prompts; a review in five parts (speed, when to use it, weight, real value, GPU) showed it paid off only with large memories and cost too much in speed and weight. 1.3 keeps the quality and takes the cost back.

### Measured
On the public benchmark ([omoikane-bench](https://github.com/marcmayol/omoikane-bench), 250 questions written blind), interleaved, with 3,000 / 10,000 memories:

| | 1.3 | 1.2 | 1.3 with the meaning model off | engram 3.6 (best mode) |
|---|---|---|---|---|
| recall, P50 | **32 / 54 ms** | 99 / 126 ms | 27 / 31 ms | – |
| search, P50 | **64 / 64 ms** | 101 / 126 ms | 31 / 34 ms | 236 / 347 ms |
| right memory first, paraphrases (search) | 55 % / 53 % | 55 % / 53 % | 9 % / 8 % | 6 % / 4 % |
| right memory first, questions (search) | 89 % / 88 % | 89 % / 88 % | 85 % / 84 % | 71 % / 71 % |
| recall injects something on a question with no answer | 7.5 % / 15 % | 7.5 % / 15 % | 40 % / 70 % | – |
| recall brings the right memory, questions | 94 % / 94 % | 94 % / 94 % | 93 % / 94 % | – |
| computing the meaning vectors | 453 / 1,827 s | 730 / 2,437 s | – | – |

What got worse: recall no longer adds by itself a memory the words didn't find, so paraphrases in recall go from 29 % to 9-11 % (search still finds 53-55 % of them first). The first recall right after the meaning service starts takes ~0.2 s.

### Faster for everyone
- **Every `omoi` call no longer flushes the database's write-ahead log on exit.** On Windows, when the recall hook was the last process with the database open (the normal case without the meaning service), SQLite moved the log into the database and synced the disk on every prompt: recall took ~170-270 ms in 1.1 and 1.2 with the meaning model off, not the ~35 ms measured with another connection open. Now it takes ~30 ms. About once every ~240 prompts one call pays the flush (~0.5 s). The `-wal` file (up to ~4 MB) stays next to the database: Omoikane's own copies (`omoi backup`, the daily copy, `omoi export`) are unaffected, but a database copied by hand needs its `-wal` too.
- Faster process start on Windows (17.4 → 13.5 ms): the home folder comes from the standard library, and the TUI's libraries load only when the TUI opens.

### The meaning model: light and only when it helps
- **The meaning model comes in with the size of the memory.** Below 1,000 memories (every memory in the database counts, so the decision is the same from every folder) Omoikane works as 1.1 did: words and the light model, no download, no service. Once the memory passes 1,000, Omoikane downloads the model in the background, indexes the memories and says so once at the start of a session. The Claude Code plugin and the one-line installers no longer download it. `omoi model semantic --on` uses it with a small memory, `--off` never, `--auto` lets the size decide again; `omoi model semantic` and `omoi doctor` say whether it is in use and why. 1,000 comes from the measurements: with 1,000 memories the model already finds 36 % of paraphrases first in search (8 % without it) and takes recall noise from 30 % to 22.5 %; below that, recall doesn't gain and the download isn't worth it (`OMOIKANE_SEMANTIC_THRESHOLD` changes it).
- **Recall asks the meaning model only to keep quiet.** Only when the words already brought something, on a prompt of more than five words and at most 300 characters, and only to take out what isn't among the three memories closest in meaning. On 1,161 of the author's real prompts it is asked on 60; on the public benchmark (3,000 memories) recall injects something on 7.5 % of the questions with no answer, as in 1.2. It no longer adds a memory the words didn't find (search still finds paraphrases).
- **Preferences are never vetoed**: a preference applies without resembling the prompt ("open it in Creality Print" and the preference of not using Orca). On the author's real prompts, a quarter of the vetoed preferences were useful.
- **When the model doesn't answer in time**, recall goes on with words, as before, but it is no longer silent: `omoi doctor` shows how many times recall asked it and how many got no answer, with the last one. `OMOIKANE_TRAZA=1` writes every step of a recall to stderr.
- **Search can come back empty.** What only meaning brings, with no word in common with the query, needs a similarity of 0.35. With 1.2 a search never came back empty and often showed something unrelated first; now that happens on 6 % of the author's prompts instead of 21 %, with the same first results on the public benchmark.
- **A procedure needs more than one loose word.** "publish a post on LinkedIn" brought "Publish a release" because `publish` is in its `when:` line. Now a single word only brings it inside its own project, or with a word of its title or project ("publish the release", "publish omoikane"); a phrase from `when:` or two of its words still bring it anywhere.
- **Its own engine**: the meaning model runs on f16 weights read straight from the mapped file (AVX2), with a compiled tokenizer. The service is ready in ~26 ms instead of 1.4 s and uses ~13 MB of its own RAM instead of ~490 MB; a vector takes ~21 ms instead of ~42 (16 tokens). Same vectors (cosine 1.000000). CPUs without AVX2 keep using candle.
- **Indexing in batches that give way**: vectors are computed in batches that pause while a query is being served (a query during indexing: 66 ms instead of ~300), up to 3.8× faster per memory, with a RAM cap: `omoi model semantic --ram <MB>` (default 128 MB, minimum 80; `OMOIKANE_SEMANTIC_RAM` overrides it), shown by `omoi model semantic` and `omoi doctor`.
- **The service compares the vectors itself**, kept in memory, so recall and search no longer read every vector from the database on each call.

### Compatibility
- Same as 1.2.0: the database schema (10), the sync lines and the export format don't change. The recall counters go in the local `meta` table, and the compiled tokenizer (`tokenizer.omoi`) is generated locally next to the model; the published model files and their SHA-256 don't change. Checked against 1.0.0 on every commit.

## 1.2.0 (2026-11-01)

Omoikane understands what you ask with other words. Until 1.1, a question that didn't share words with the memory that answers it almost never found it, and engram 3.6 doesn't either. 1.2 adds a second model, EmbeddingGemma 300M, for meaning.

### Measured
On the public benchmark ([omoikane-bench](https://github.com/marcmayol/omoikane-bench), 250 questions written blind), with 3,000 and 10,000 memories:

| | 1.2 | 1.2 with the meaning model off (as 1.1) | engram 3.6, best mode |
|---|---|---|---|
| right memory first, paraphrases | **55 % / 53 %** | 9 % / 8 % | 6 % / 4 % |
| right memory first, questions | **89 % / 88 %** | 85 % / 84 % | 71 % / 71 % |
| right memory first, keywords | 96 % / 94 % | 94 % / 92 % | 88 % / 86 % |
| recall injects something on a question with no answer | **8 % / 15 %** | 40 % / 70 % | – |
| recall brings the right memory, questions | 94 % / 94 % | 93 % / 94 % | – |
| search, P50 | 101 / 126 ms | 37 / 45 ms | 205 / 337 ms |
| recall, P50 | 99 / 126 ms | 35 / 40 ms | – |

What it costs: about 60 ms more per search and per prompt, about 450 MB on disk, and computing each memory's vector once (about 0.25 s each on 8 CPU threads, in the background). Not measured yet at 100,000 memories.

### Added
- **The meaning model**: EmbeddingGemma 300M in pure Rust (candle), with no ONNX Runtime or anything else outside the binary. It gives the same vectors as Google's reference (cosine 0.999 or better, up to 2,048 tokens). It is installed in a compact format of about 450 MB, with its 262,144-token table in int8 read straight from disk, so it loads in 1.4 s. `omoi model install --semantic` downloads it (from [Hugging Face](https://huggingface.co/natzx94/embeddinggemma-300m-omoikane), or this repo's Releases if that fails) and checks every file's SHA-256; `--from` takes it from a folder, and converts the one sentence-transformers leaves. The Claude Code plugin and the one-line installers download it by themselves, once, unless it was turned off.
- **It lives in a service of its own**, one per user, that Omoikane starts by itself the first time it's needed (`127.0.0.1` only, with a token) and that closes after 30 minutes without use. Whoever asks never waits for it to load: without the service, everything works as in 1.1.
- **Vectors computed in the background**: the service computes the vectors a database is missing when it is idle, and every change tells it. They live in a local table that is not synced and that 1.0 ignores. `omoi doctor` shows how many memories have one.
- **Search joins words and meaning**: each candidate scores its similarity in meaning plus a share of its word score. Short queries (five words or fewer, keywords) give words more weight.
- **Recall uses meaning to keep quiet**: what the words bring stays out if it isn't among the three memories closest in meaning, and the closest one comes in when it clearly stands out from the second. Both thresholds are relative (a position and a lead, not a fixed similarity), because similarity changes with the language and with how people write: in the benchmark the right memory sits around 0.7; in real prompts in Spanish with typos, around 0.35. Checked by hand on the author's last 300 real prompts: 5 change, all for the better.
- `omoi model semantic --off` turns it off and closes its service: Omoikane goes back to the light model only, as in 1.1, faster and with less memory. `--on` turns it back on; `OMOIKANE_SEMANTIC=0` overrides both.

### Compatibility
- Same as 1.1.0: the database schema (10), the sync lines and the export format don't change. The meaning vectors are a new local table (`memory_sig`) that 1.0 opens and ignores; checked against 1.0.0 on every commit.

## 1.1.0 (2026-10-31)

Recall and search that hold up at 100,000 memories, a compatibility test against 1.0.0 on every commit, a public benchmark, and what a project needs to take contributions.

### Faster
- **Recall and search that scale**, measured interleaved, P50 of the whole process (about 12 ms of it is starting the process): recall 55 / 104 / 742 ms → 38 / 37 / 81 ms with 3,000 / 10,000 / 100,000 memories; search 54 / 100 / 691 → 40 / 46 / 112 ms; session start 48 / 92 / 731 → 27 / 27 / 67 ms. Same results as 1.0.0 on the benchmark corpus at the three scales, on the 250 blind questions and on a copy of a real database.
- How: indexes and a count per project and space so a scope is not read row by row, and an int8 copy of every vector with its exact error bound, so search only scores in full the memories that can make the top. They are local objects that 1.0 ignores and keeps up to date when it writes.

### Added
- **Public benchmark** in its own repository, [omoikane-bench](https://github.com/marcmayol/omoikane-bench): 3,000 notes from 15 openly licensed projects, 250 questions written blind, Omoikane and engram installed from their Releases, top-1/top-3, P50/P95, recall tokens per message, at 3,000, 10,000 and 100,000 memories. One command reproduces it.
- **CONTRIBUTING.md** (English and Spanish), **SECURITY.md** with private reporting, and issue and pull request templates.

### Changed
- README cut to a third; everything else moved to `docs/`, one file per topic, in English and Spanish.
- When another computer says it moved a project to a space and the general repository doesn't say which one, the notice now explains what to do if the project does belong to a client: join that client's repository first (`omoi sync join --space <space> <code>`), and then the notice names the space and the command that moves it.

### Checked on every commit
- **Compatibility CI** (`compat.yml`, on Windows, Linux and macOS): downloads `omoi` 1.0.0 from the v1.0.0 Release, checks its SHA-256, and runs `tests/compat.rs` against the binary of the commit. Both sync through the same git repository in both directions (memories, history, verdicts with their reason, trash and forgets, a space with its own repository, key rotation), 1.0 keeps and passes on fields and line types it doesn't know, 1.0 opens a database made by the commit, and each one imports the other's `omoi export`. The release workflow runs it too, before publishing.
- Release notes come from this file.
- Two tests that failed on some machines (directory order on ext4 vs NTFS, and an id prefix that wasn't unique on fast machines).

### Compatibility
- Same as 1.0.0: the database (schema 10), the sync lines and the `omoi export` format (version 2) don't change. Syncs and swaps exports with any 1.x, both ways; checked against 1.0.0 on every commit.

## 1.0.0 (2026-10-31)

The 0.20.0 work, published as 1.0. From here on, 1.x only adds.

### Added
- **Projects and spaces.** Schema 10 turns projects and spaces into tables. A project is found by its git `origin`, so clones, worktrees and moved folders are the same project. A space groups the projects of one client: from a project you see its memories, its space's and the global ones, never another space's. `omoi space add|list|assign|unassign` and `omoi projects list|move|merge|keep|prune`; `project` and `space` in `search`, `recent` and `remember`, still with the same 8 tools.
- **One repository per client.** `omoi sync init --space acme <url>` gives a space its own repository and key: it carries only that space, and accepts only lines of that space. Nothing of one client reaches another's repository or the general one.
- **Key rotation.** `omoi sync rotate` creates a new key, re-encrypts this computer's lines and gives the new code. Whoever only has the old key stops reading what's new. Every line carries the id of its key (`k2:…`; lines without a prefix are key 1, as before).
- **The space of a project travels.** Moving a project to a space reaches the other computers of the same person. A line that says a project is in another space never moves it: at most it pauses the project until the person decides here (`omoi projects keep` or `omoi projects move`), with a notice in `sync`, `sync status`, `doctor`, `review`, the web view and the session start.
- **Formats that 1.x can extend.** Unknown fields in sync and export lines are kept and passed on (`extra`). Lines of an unknown type are counted apart from unreadable ones and read again after updating. A repository can ask for a newer reader (`omoikane.format`, encrypted), and an older `omoi` then leaves it alone. A database records the oldest schema that can read it (`lector_minimo`).
- Copy of the database before migrating (`VACUUM INTO`), and an incremental detector of outdated memories.

### Fixed
- Isolation between people and between clients, reviewed in five independent passes with scripts against local git repositories: `dir:` keys always carry the person, forgets, verdicts and exports never cross from one space to another, a `project` line from someone else only pauses, and a client's repository can't claim a project in advance.

### Measured
- With 50,000 memories: `remember` 294 ms (0.19.1: 2.5 s), `update` 263 ms, `omoi sync` with no changes 1.98 s (same as 0.19.1), recall as before. 219 tests on Windows and Linux.

### Compatibility
- **Promise for all of 1.x:** the database, the sync lines and the `omoi export` format don't change in any way that breaks a 1.0. A 1.0 keeps and passes on what it doesn't understand, steps away from a repository that asks for a newer reader, and opens a database that only adds. The 8 tools and their parameters don't break. Anything a 1.0 would misread (a new scope, for example) raises `min_reader` and needs the newer version.
- **Opens** databases from any 0.x and migrates them to schema 10 on first use, after a copy. **Reads** sync repositories and exports from 0.x.
- **0.19.x and earlier** can't open a 1.0 database, and don't understand a repository after a key rotation or one with spaces. Update every computer that shares a repository.
