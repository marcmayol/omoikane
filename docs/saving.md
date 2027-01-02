# What a memory is and how it gets saved

[Español](saving.es.md) · [Back to the README](../README.md)

## Memory model

A memory is one paragraph the agent would want to read before touching something again.

| field | who sets it |
|---|---|
| `title`, `content`, `kind` (`fact` · `decision` · `gotcha` · `preference` · `procedure`) | the agent |
| `paths`, `tags`, `pinned`, `space` or `trade` | the agent, optionally |
| `project`, `source`, timestamps, recall stats, version history | Omoikane |

Each `kind` changes how it is recalled: preferences and pinned memories are always injected; gotchas come up when the prompt or the files match; facts and decisions by relevance; procedures, whole, when the message says one of their `when:` words. A memory tagged `status` says where the work on a project was left: at session start the latest one of each project comes with part of its content, so "let's carry on with X" needs no searching.

A memory belongs to its project, to a space (all of one client's projects), to a trade (every project of one stack, of any client: see [sync-and-spaces.md](sync-and-spaces.md#trades-what-one-stack-teaches-for-every-project-of-that-stack)) or is global.

## It saves without duplicates

Every memory has a kind that decides when it comes back: `fact` and `decision` by relevance, `gotcha` also by its files, `preference` always, and `procedure` whole when you ask for it. Before saving it checks whether something almost the same already exists. If so, it doesn't save and says which one to update; if it is only similar, it saves and shows the related ones. It warns when a memory goes past the 6,000 characters that count for recall and when it makes another one outdated. Paths are stored relative to the repository, so they work on any computer.

When a program keeps one memory about something and rewrites it (a project's profile, the state of a tool), it can save it with a key: `omoi remember … --key kumi-profile` (or `key` in the MCP `remember`). If a memory with that key already exists in the same project, space or global scope, it is updated, keeping the previous text in its history; if not, it is created. There is no duplicate check, and two processes saving the same key at once still leave a single memory. Two computers that each create the same key before syncing end up with two memories with that key at the same level. One of them rules, the same one on every computer: the one changed last (on a tie, the larger id). Reading the key, `--resolve` and `remember --key` use it, and the other one doesn't show as a layer. After `sync` (or `omoi import <file>`) the other one is marked superseded by it, so the review proposes forgetting it; nothing is deleted, and `sync --json` counts them in `duplicate_keys`. `omoi get --key kumi-profile` (or `get` with `key`) reads it: the project's, else its space's, else the global one. The key is a tag, `topic:<key>`; a new key that looks like an existing one (`kumi_profile` next to `kumi-profile`) gets a warning.

A key can live at four levels, one memory per level: the project (the default), its space (`--space`), a trade (`--trade web`, a global memory tagged `trade:web`) and global (`--global`). `omoi get --key <key> --resolve --json` (or `get` with `key` and `resolve`) returns every one this project sees, most specific first (project, space, trade, global), each with its `scope` (`project`, `space`, `trade:web` —the trade's name after the colon, several joined with commas— or `global`: compare trades with a prefix, not with `== "trade"`) and its `data`, without merging them: whoever reads them combines them. Data goes with `--data '<JSON>'` (or `data` in the MCP), kept apart from the text like any memory's data: out of search and recall, it travels with sync and Omoikane doesn't interpret it. Saving the same text and data again changes nothing; changing only the data creates no new version, and saving the key without `--data` keeps the data it had. With `--trade`, `--for client|personal` makes its own level too. A `preference` saved without `--space`, `--trade`, `--global` or `--dir` is global, like any preference: `omoi remember -k preference --key x …` run inside a project creates or updates the global `x`, not the project's (use another kind, or `--dir`, for a project-level one). A trade key goes through the leak check like any trade memory, with its key and its data, so the key itself can't name a project (`kumi-route` names Kumi; `megafactory-route` doesn't): each leak in `trade_leaks` says in which `field` it was found (`title`, `content`, `paths`, `tag`, `key`, `data` or `answer`).

Kumi's route through its factories is the example. The web factory's default route is a trade memory, client X always adds seo-geo after web, and one of X's projects skips SEO:

```
omoi remember -k fact -t "Web factory route" --trade web --key kumi-route --data '{"route":["web"],"tests":["web","cyber"]}'
omoi remember -k fact -t "Client X route" --space=client-x --key kumi-route --data '{"route":["web","seo-geo"]}'
omoi remember -k fact -t "disney-countdown route" --key kumi-route --data '{"route":["web"]}' "No SEO: a family countdown."
omoi get --key kumi-route --resolve --json
```

From disney-countdown the last command returns three layers, `project`, `space` and `trade:web`, in that order. From another project of client X, `space` and `trade:web`; from a project of client Y, never client X's.

## It saves when you ask

`/omoikane` makes the agent save right then. It goes over the session, saves what is worth keeping and isn't saved yet (decisions with their reason, gotchas with their files, preferences, procedures) and brings the project's `status` memory up to date. With text after it, as in `/omoikane deploys go over ssh`, it saves that, in your words. It ends with one line per memory saved or changed.

## Decisions that wait for you

When a decision is yours and the agent can't ask you right then, it saves it as kind `decision` with the tag `open` (the question, the options, what it assumed meanwhile) and keeps working. If the work can't go on without your answer, because there is no safe assumption or a wrong guess would be costly to undo, it also adds the tag `blocking` and stops that part. Without it, the decision is for later. Every session starts with the open ones, the blocking ones first and marked. In the web view, **Projects** and **Overview** say which are blocking, and answering one there drops both tags.

`omoi decisions` lists them, blocking first (`--blocking` for only those; `--project`, `--space`, `--all` and `--json` as in `recent`), and agents have the `decisions` tool. From a client's project it never shows another client's. A program that hands out work, such as the dispatcher of an agent factory, can check before starting a task on a repository:

```sh
omoi --dir ~/work/acme-web decisions --blocking --json
```

```json
[
  {
    "id": "01M6B2Q8XKTE4R7N0VZC3HJ5WD",
    "title": "Delete accounts inactive for 12 months?",
    "content": "Options: delete, or only anonymise. Assumed meanwhile: nothing is deleted.",
    "priority": "blocking",
    "project": "/home/ana/work/acme-web",
    "project_key": "github.com/acme/web",
    "space": "acme",
    "global": false,
    "tags": ["blocking", "open"],
    "paths": ["src/accounts/cleanup.ts"],
    "source": "claude-code",
    "created_at": "2026-11-07T09:12:40.120Z",
    "updated_at": "2026-11-07T09:12:40.120Z"
  }
]
```

`priority` is `blocking` or `later`. It is a tag, so neither the schema nor sync change, and an older version sees an ordinary open decision.

A decision has three states, all in its tags, so the text stays clean: open and blocking (`open` + `blocking`), open for later (`open`), and resolved (`resolved`, with the answer at the end of its content). `omoi decisions --resolve <id> --answer "…"` resolves one: it appends `Answer (2026-11-07): …`, drops `open` and `blocking`, adds `resolved` and keeps the previous version in its history (the `decisions` tool takes `resolve` and `answer`, and the web view does the same). `--tag` narrows the list to the decisions that carry other tags too, such as the task that opened them.

## Listing by tag, and data for programs

`omoi list --tag <tag>` returns every memory with that tag in the project, its space and the global ones, newest first, with no search, ranking or threshold (`--tag` again for several, all required; `--kind`, `-n`, `--project`, `--space`, `--all`, `--json`). A program that saves something under a tag finds it every time; `search` ranks by words and could leave it out. Agents get the same with `recent` and `tags`.

Tags stay one vocabulary. Agents tend to invent variants of a tag that already exists (`ideas` next to `idea`, `tests` next to `test`, `Code-Review` next to `code_review`), and each variant splits `list --tag` in two. Since 1.10.1, when `remember` (tool or CLI) gets a tag that doesn't exist yet where the memory goes but is a variant of one that does (same letters ignoring case, accents, `-`, `_` and a plural `-s`/`-es`), it saves the existing one and says so (`tags_merged` in the tool's answer). Omoikane's own tags (`open`, `blocking`, `status`, `draft`, the ones with `:`) are never changed nor used as a target, and imports and sync keep tags exactly as they come. `omoi tags` lists the pairs of variants already in the database, with how many memories carry each, and `omoi tags --merge ideas idea` replaces one with the other in every memory here, each change kept in its history.

A memory can also carry data for programs: any JSON up to 64 KB and 100 levels of nesting, with `--data '<json>'` in `remember` and `update` (`--no-data` removes it) or `data` in the tools. `get`, `list --json` and `decisions --json` return it as `data`. It is never searched or recalled, so it doesn't fill the agent's context, and what looks like a secret in it is redacted as in the content. Changing only the data doesn't add a version. It travels with sync and `omoi export` as a `data` field of the memory's line: versions from 1.0 to 1.7 don't know it, but they keep it and send it on unchanged, even after editing the memory.

This is how Kumi's dispatcher (`kumi.py`) uses it, with the text free of markers:

```python
def omoi(*args, entrada=None):
    r = subprocess.run(["omoi", *args], input=entrada, capture_output=True, text=True)
    return json.loads(r.stdout) if r.returncode == 0 and r.stdout.strip() else None

# The project profile: a memory with a tag and its data, found every time.
def perfil_leer(raiz):
    ms = omoi("--dir", raiz, "list", "--tag", "kumi-perfil", "--kind", "decision", "--json") or []
    return {**ms[0]["data"], "id": ms[0]["id"]} if ms and ms[0].get("data") else None

def perfil_guardar(raiz, perfil, previa_id=None):
    if previa_id:
        omoi("--dir", raiz, "update", previa_id, "--data", json.dumps(perfil), "--json")
    else:
        omoi("--dir", raiz, "remember", "--json", "-k", "decision", "-t", "Kumi: project profile",
             "--tag", "kumi", "--tag", "kumi-perfil", "--data", json.dumps(perfil), "--force",
             "Marc's decisions for how Kumi works on this project.")
# `--force` only skips the duplicate check. It never lets a trade memory (`--trade`) through the leak
# check: that takes `--allow-leaks`, for a false positive someone has looked at, never by default.

# The queue: a blocking decision for a task, the risk gate's check, and the approval.
def decision(raiz, tarea, titulo, texto, bloqueante=True):
    tags = ["--tag", "kumi", "--tag", f"tarea:{tarea}", "--tag", "open"] + (["--tag", "blocking"] if bloqueante else [])
    return (omoi("--dir", raiz, "remember", "--json", "-k", "decision", "-t", titulo, *tags, "--force", texto) or {}).get("id")

def bloqueantes_abiertas(raiz, tarea):
    return omoi("--dir", raiz, "decisions", "--blocking", "--tag", f"tarea:{tarea}", "--json") or []

def cerrar(raiz, mem_id, respuesta):
    omoi("--dir", raiz, "decisions", "--resolve", mem_id, "--answer", respuesta, "--json")
```

## It saves even when the agent forgets to

When a session ends or compacts, Omoikane reads the conversation and sets aside what may be worth keeping: your answers to the agent's questions (with the question), your preferences and corrections, and the last commit or release. The next session in that project gets them once, and the agent saves the ones worth it in your words; the Review tab lists them too. Nothing that looks like a secret, nothing already saved. They are proposals, and they expire after 7 days if nobody saves them.

In Claude Code it also reads the session's subagents. For each one that finished, it sets aside its final report with what it was asked to do, because the main agent reads it once and hardly ever saves it. One still working is skipped, as is one with something that looks like a secret, and what is already saved isn't proposed again.

It reads the conversation of Claude Code, Codex, Gemini CLI, Qwen Code, Copilot CLI, Cursor, Kiro, OpenCode and Grok Build (`omoi setup <agent>` adds the end-of-session hooks); not Antigravity, whose conversations are stored in an undocumented binary format. In agents with no recall at session start, such as Grok, what was set aside arrives through the `context` tool.

## Verified by a person

Agents write almost everything in the memory. When you check one and it is right, mark it: `omoi verify <id>` (it shows the memory and asks), or **Verify** on the memory in the web view. It keeps who and when (`--by <name>`; by default your sync name, `OMOIKANE_AUTHOR`, or the system user). The recall marks it `[decision, verified]`, and search, `get`, `list --json`, `recent` and `context` carry `verified: {by, at}`. The agent is told to trust a verified memory over an unverified one that disagrees. `omoi verify <id> --unverify` removes it.

An agent can't verify anything. There is no MCP tool for it, `remember` and `update` ignore a `verified` field, and the HTTP tools (`/tools/…`) are the MCP ones. `omoi verify` asks in a terminal and refuses elsewhere without `--yes`, and it always refuses inside a coding agent's shell: the variables agents set when they run a command, such as `CLAUDECODE`, `CLAUDE_CODE_ENTRYPOINT`, `AI_AGENT`, `AGENT`, `GEMINI_CLI`, `CODEX_SANDBOX`, `CURSOR_AGENT`, `OPENCODE`, `CLINE_ACTIVE`, `COPILOT_AGENT` or `WINDSURF_CASCADE_TERMINAL` (the full list is `AGENT_ENV_VARS` in `src/verified.rs`). Configuration a person keeps in their own terminal (`CLAUDE_CODE_USE_BEDROCK`, `AIDER_*`, `CURSOR_TRACE_ID`) doesn't count. The web button goes through its own route, `POST /api/verify`, which wants the view's `Origin` and a token that `omoi serve` makes on each run and puts only inside the page: a `curl` with a made-up `Origin` gets a 403.

Verifications also arrive by other ways, all of them yours: importing an OKF bundle (`omoi import --okf`) keeps the ones in a bundle you exported from this same database, as long as the text is still the one you verified, and those in someone else's bundle only with `--trust-verified` ([memory-care.md](memory-care.md#okf-bundles)); `omoi import <file>` keeps the ones you made (your backup, or an export from another of your computers that shares your general sync repository) and someone else's only with `--trust-verified`. Both refuse to verify inside an agent's shell: the memories come in unverified and the import says so. Sync brings the verifications you made on your other computers: they travel through your own encrypted repository, and they are your trust. A client's space repository is shared with other people, and anyone there can write any name in a verification's `by`, so the name decides nothing: each verification you make carries a signature (an HMAC of the memory's id, who, when and the fingerprint of the text) with your **verification key**, which comes from the key of your general (personal) sync repository and is therefore the same on all your computers and unknown to anyone else. Without a general repository, it is a random key of that database, which never leaves it. A verification that arrives through a space repository without your signature (someone else's, even one with your name in `by`, or one copied from another memory) doesn't count as verified on your computer, though it stays in the memory for the others; `omoi sync --json` counts them in `sellos_ajenos`. For your verifications to count on your other computers through a space, join your general repository on them too. Changing that repository's key keeps them counting: after `omoi sync rotate`, `join`, `init` or `sync off`, the verification keys this database had stay noted locally and still check your old verifications, the computer re-signs the ones it holds as yours with the current key (the next sync carries them, so a computer that only has the new key accepts them), and a verification this computer had taken for someone else's is checked again with the keys it has now (a computer that receives the new code after a rotation sees at once the verifications signed with it). After `sync off`, what you verify there is signed with that database's own key and counts there and nowhere else, as without a general repository. A general repository joined with `--another-person` gives no verification key: the other person has its key too, so their verifications through a space don't count as yours, nor yours as theirs. A computer that joined a teammate's general repository that way with 1.8.5 isn't marked as such: run `omoi sync off` and join again with `--another-person`, which forgets the noted verification keys of that repository; `omoi sync forget-seal-keys` forgets every noted key (yours signed only with one of them stop counting there until you verify them again).

None of this is a security boundary. An agent with a shell that sets out to get around it can (it could also edit the database, or load the web page to read its token): the point is that nothing an agent normally does ends in "verified".

Changing the text removes the verification: you vouched for that text, not the next one. `update` says so (`unverified` in the answer) so the agent can tell you. Tags, paths, pinning or moving it don't touch it. The mark carries a fingerprint of the kind, title and content, so a change made by a version from before 1.8.5 (which keeps the mark without understanding it) also leaves it unverified. It also records when it lost the verification, as `omoi verify --unverify` does: an old verification that comes back with the old text (from another of your computers that hadn't seen the change yet, or in a file you import) doesn't count.

### Protecting them from agents

By default an agent can still rewrite or forget a verified memory; you find out because the answer says so. With `omoi verify --protect on`, it can't. The option is off when you install Omoikane, only you can change it (it refuses inside an agent's shell, like `omoi verify`), and it applies to this computer's database only. `omoi verify --protect status` says how it is.

With it on, when an agent touches a memory you verified:

| What it does | What happens |
|---|---|
| A new title, text or kind, or `forget` | It is left as a **proposal**. Nothing changes until you decide |
| A new text together with any other change | Refused: the text has to come on its own |
| Marking it as superseded or contradicted, or deciding a contradiction against it | Refused |
| Moving it to another project or space, changing its trade, its `topic:` key or when it holds, or opening or resolving a decision | Refused |
| Moving or merging a project, or changing its space, if a verified memory would move or stop being seen | Refused |
| Using its `topic:` key for another memory in the same place, or `remember` with that key | Refused |
| Ordinary tags, paths, data, evidence, a review date, pinning it | Goes through, as always |

A refusal writes nothing, not even the rest of what the agent asked for in the same call. You, in your own terminal or in the web view, change your memories as always. In an agent's shell, `omoi tui` and `omoi import` don't run while there is a protected memory. The automatic cleanup leaves the protected ones alone too.

You decide the proposals in **Review** in the web view, with the change as a diff, or with `omoi proposals`:

```
omoi proposals                                  # the ones waiting, with their diff
omoi proposals accept <id> <n> [--verify]       # apply it; with --verify, you also vouch for the new text
omoi proposals reject <id> <n> --reason "…"     # leave the memory as it is
```

Accepting without `--verify` leaves the memory unverified, and so unprotected. If its title, text or kind changed after the proposal, or it was moved or changed trade, the proposal is out of date and can only be rejected. If the agent proposes again something you rejected, it is told so, with your reason. The agent sees how many are waiting when the session starts and in `context`, to remind you; it can't accept them. A proposal made from one client's project is only seen from that client's space and from your home folder.

Two things it doesn't cover. Versions before 1.23 ignore the option. And sync brings what was already decided on your other computers: a forget, a new text or a verdict from one of them applies here even if it is about a verified memory. Turn the option on in each computer where you want it. If a sync brings another memory with the same `topic:` key as a protected one, and newer, Omoikane doesn't choose: the pair goes to Review. Proposals don't travel: you decide them on the computer where they were made.

When it's time to review (Review, `omoi review`), unverified decisions and gotchas come first in each group, and verified memories last.

**In Kumi.** What the person approves is verified; what the apprentice proposes isn't. `kumi.py` runs, after the person approves in Kumi and never from inside the apprentice's session:

```python
def aprobar(raiz, mem_id, respuesta, quien="Marc"):
    omoi("--dir", raiz, "decisions", "--resolve", mem_id, "--answer", respuesta, "--json")
    omoi("--dir", raiz, "verify", mem_id, "--by", quien, "--yes", "--json")
```

The same for an approved rule (a `preference` or a `procedure`): `verify` once it is saved with the person's wording. If `kumi.py` itself runs inside an agent's shell, it has to start `omoi` without those variables, on purpose: that is the person's path.

When the approval went through an agent, Kumi doesn't clear those variables (so an agent never verifies) and leaves the memory unverified, noting "no seal (approved through an agent)". It sends the person a notice with the memory's link instead, `http://127.0.0.1:7438/#/memoria/<id>` (or runs `omoi serve --open --memory <id>`), which opens its panel in the web view: the person reads it and presses **Verify** ([reference.md](reference.md#see-it-and-tidy-it-up)).

## Where each memory came from

Each new memory keeps the agent session and the commit it was written in: `get` shows `written in session … · commit … (branch)`, `history` too, and the JSON carries `provenance: {session, commit, branch}`. The session comes from `OMOIKANE_SESSION`, or from `CLAUDE_CODE_SESSION_ID`, which Claude Code sets for its shell and its MCP servers; otherwise, the only session the hooks registered in that project in the last 12 hours (with two at once it doesn't guess). The commit is the project's HEAD, read from `.git` without running `git` (worktrees and `packed-refs` included). It is the provenance of when the memory was written: later changes don't touch it. Trade memories don't carry it (nothing of a project goes to every client; promoting one to a trade removes it). Global memories and a space's own memories carry only the session: the commit and branch would be those of the folder you were in, maybe a client's (`feature/acme-…`), and those memories are seen from other projects. Moving a memory to global drops them too, and `get`, the web view and `omoi export` never show them for a memory without a project. It costs 0.4 to 0.5 ms per save.

If the agent runs inside a trace, the memory also keeps it. Whoever launches the agent (a CI job, an agent factory) can pass `TRACEPARENT`, the W3C Trace Context standard that OpenTelemetry uses. Claude Code passes it on to its shell and to its MCP servers, so Omoikane saves its `trace_id` and `span_id`: `get` shows `trace <trace_id>/<span_id>` and the JSON carries both. From a run's trace you get to the memories it left, and from a memory to the exact step that wrote it. They are random ids with nothing of the project in them, so global memories and a space's memories keep them too. A malformed `TRACEPARENT` is ignored.

## What each memory is based on

Provenance says where a memory was written; **evidence** says what it rests on. The agent doesn't score how sure it is (a model that rates its own certainty leans towards whatever seems more useful): it says what it saw, with a closed kind and a detail a person can read.

| Kind | What it is | Detail |
|---|---|---|
| `user-said` | You said it | Your words, quoted |
| `code-read` | Read in the code | The file (and line) |
| `tested` | Checked by running it | What ran and what came out |
| `doc` | Read in documentation or on a web page | What it says; the URL in `url` |
| `inferred` | The agent worked it out | From what |

`remember` and `update` take `evidence: [{kind, detail, url}]`; the CLI takes `--evidence KIND:DETAIL`, repeatable (`--evidence "tested:cargo test, 83 passed"`, `--evidence "doc:https://… what it says"`). `update` adds to what the memory had, without a new version: when the agent checks something it had only worked out, it adds `tested` and the memory stops being just a guess. A detail with nothing in it is refused, a secret in it is redacted like the content, and repeated ones count once (at most 10).

A memory based only on `inferred` ranks a little lower in search (×0.85) and comes back marked `[fact, inferred]` in the recall, so the next agent checks it before relying on it. One a person verified isn't penalised. `get` lists the evidence under `based on`, the JSON carries `evidence` and the tools' answers `based_on` (its kinds); the web view shows it in the memory's panel and a `?` next to the title of what an agent only worked out. Memories without evidence (everything before 1.13, imports) are left as they are. Trade memories don't take it: a file or a quote would be the project's. It travels with sync and in `omoi export` (`omoikane.evidence`, signed).

## It doesn't keep secrets

If a token, a private key or a password slips into a memory, it becomes `[redacted:<type>]` before it is saved, and the reply tells the agent. What was saved before shows in Review with a button to redact it, history included, and none of it leaves the computer when syncing. Since 1.22.0 Review also warns when the text is clean but the secret is still in an earlier version, the reason of a change, or the memory's data or evidence («Secrets in the history»); the same button cleans all of it. `OMOIKANE_REDACT=0` turns redaction off; `omoi doctor` says so while it is off.

Since 1.23.0 it also knows the keys of DigitalOcean, Supabase, age, New Relic, Riot, Square, NuGet, Mailchimp, Dynatrace, Amazon MWS and Braintree, the webhooks of Discord, Teams and Zapier, and the signature (`sig=`) of Azure URLs.

Some keys have no shape of their own: Twilio's or Heroku's are the same as a hash or an id. Since 1.23.1 they are redacted when the words around them say what they are («the Twilio token is …», `Authorization: Bearer …`, `CLOUDFLARE_KEY=…`, or the memory's title). If a closer word says it is something else («commit», «hash», «id»), they stay. A key without context may go undetected, because it resembles a hash or an id. Writing its name next to the value helps, but does not guarantee it is redacted.

## Text nobody sees

A text can carry characters nobody sees and the agent does read: Unicode tags, direction controls, runs of selectors, zero-width characters or terminal codes. With them, a memory from a shared space or copied from a web page can hide an order. Since 1.23.0 Omoikane leaves them out of what it gives the agent (the recall, the tools' answers, the project's documentation) and of what `omoi` prints, and a separate line says how many it left out. What languages and emoji need stays.

The stored memory doesn't change. If it may be hiding something, it shows in Review under "With hidden text": look at it and ask the agent to save the text again, since it gets it clean. While the memory has them, `omoi skill` doesn't write a skill from it.

## History with reasons

Changing a memory keeps the previous version and, if the agent says so, why it changed. `omoi history` shows them all.

**What stays out.** An agent fills the gaps in what you ask for: "make the login secure" can end with a second factor nobody asked for. When you decide what goes in and what doesn't, save it as a `decision`, with what stays out written plainly: "Login is email and password, with password recovery and sign-in with Google. No second factor for now: nobody asks for it and it makes signing up harder." Decisions come back by relevance: when a message is about the login, the agent has it in front of it before it starts adding things. Write it with the words you would use when asking ("login security", "second factor"): those are what bring it back. If you change your mind, `update` it with the reason; the previous version stays in its history.

## Procedures and linked memories

**Procedures.** A memory of kind `procedure` is a recipe you repeat (publishing a release, a deploy): numbered steps and a line `when: publish, release`. When a message asks for it, it comes back whole ("publish 0.14.1" brings the whole checklist), and the agent updates it when a step fails or changes.

**Proposed recipes.** Omoikane also proposes recipes. When each session ends it notes, in a local table, the steps that worked: the program and its subcommand, like `cargo test` or `git tag`, leaving out what only looks around (and, in Claude Code, what failed). When a sequence of three or more steps, with at least two different programs, has come up in five sessions and none of your recipes names it, it is set aside for the next session. The agent asks you whether it is a procedure you follow and, if you say yes, saves it as a recipe with its steps and its `when:` line. Each sequence is proposed once, and at most one per session. Replaying 115 real sessions it came up with two, `git fetch → git tag → gh release` and `git fetch → gh issue → gh pr`: checking whether anyone answered on your PRs.

**Linked memories.** `[[name]]` in a memory links it to the one tagged with that name, and the links travel with the notes. When a memory is recalled, a linked gotcha or preference can come along with it; broken links show up in Review, and each project page draws its connections.

## From memory to repository skill

A memory comes back when the recall brings it. A **skill** is loaded by the agent itself whenever its description matches the task, and once it is committed it reaches the whole team and every agent, with or without Omoikane installed. `omoi skill <id>` (or the `skill` tool: "make it a skill") writes the memory as `.agents/skills/<name>/SKILL.md`, which Codex, Cursor, Gemini CLI, Copilot, OpenCode and others read, and as `.claude/skills/<name>/SKILL.md` for Claude Code (`--to agents` or `--to claude` for just one). The name comes from the title; the description, which decides when the agent loads it, is the title plus the `when:` words of a procedure, or the files the memory is about. Procedures and conventions that apply to many tasks fit best; a one-off gotcha is better left in memory.

You don't need to look up ids. `omoi skill` on its own lists the repository's skills and, below them, the memories that **could be skills**, each with the exact command: the project's procedures and the memories the agent applied in 2 sessions or more, most applied first, leaving out the ones that already are skills or look like they hold a secret (`--suggest` for just those; the agent gets them with `skill` and `suggest: true`). And instead of the id you can give a few words of its title: `omoi skill "publish release"` takes the memory whose title has the most of them, says which one it took, and if two tie it lists them with their ids instead of guessing.

Each file carries the memory's id and a fingerprint of what was generated, so Omoikane knows what happened to it afterwards. `omoi skill` with no id lists the repository's skills: *up to date*, *outdated* (the memory changed since: `omoi skill --refresh` regenerates them), *edited by hand* (left alone; `--force` replaces it) or *orphan* (its memory is gone). A file with that name that isn't from Omoikane is never overwritten: the new skill takes the end of the id in its name. A memory that looks like it holds a secret isn't written, because the file is about to end up in a commit. `--dry-run` says what it would write. Omoikane never commits: you do.

**From the web view.** A project's memory has **Make skill** in its panel: it writes both files in that project's repository and says what it did with each (created, updated, unchanged, or skipped and why). It never commits either. Like Verify, it only runs from the page itself (`POST /api/skill` asks for the view token), because it writes files.

