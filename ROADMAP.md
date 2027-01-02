# Roadmap

Where Omoikane is going, what it won't do and why. There are no dates: a version ships when it is measured and tested on Windows, Linux and macOS. What each version actually changed is in the [CHANGELOG](CHANGELOG.md). The same items are on the [project board](https://github.com/users/marcmayol/projects/1).

[Leer en español](ROADMAP.es.md)

## How things get in

- An idea gets measured before it ships. Several were dropped because, on real conversations, they fixed nothing (see [Not planned](#not-planned)).
- 1.x doesn't break: every version reads the databases and syncs with every earlier 1.x. The CI checks this on each commit against a fixed 1.0.0 binary.
- Recall runs on every prompt, so it has a budget (around 30 ms). Anything that would cost more there goes elsewhere: the review, a background job, or an explicit command.
- Want something? Open an issue saying what you tried and what was missing. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to test a change.

## Now: verified memories that agents can't change

Done in **1.23.0**, off by default: with `omoi verify --protect on`, what an agent wants to change in a memory you verified waits as a proposal you accept or reject. The next step is using it for a few weeks on a real database and deciding whether it should be on for everyone. If you turn it on, [an issue](https://github.com/marcmayol/omoikane/issues) saying what got in your way helps decide. Details in [docs/saving.md](docs/saving.md#protecting-them-from-agents).

## Next

Known gaps, in no fixed order:

- A folder without a git remote that was already synced through the general repository before going into a client's space keeps its old key, so two folders with the same name at two clients still pause each other in that case (`omoi projects keep` settles it). Folders that go into a space before leaving the computer carry the space in their key since 1.9.0.
- While a computer is still on a version before 1.9.0, the same client folder can show up as two projects (`omoi projects merge` joins them).
- Whether Grok Build passes Omoikane's environment variables on to its MCP server. It isn't documented and hasn't been tested.

## Later, maybe

- A Docker image, only if Omoikane ever gets a server side. Today there is no server: sync goes through your own git repository, and the hooks and MCP run next to the agent, so a container adds nothing. A Dockerfile to reproduce [omoikane-bench](https://github.com/marcmayol/omoikane-bench) could come earlier.
- Recognizing a project name with two neighbouring letters swapped (“Omokiane” for Omoikane). Today Omoikane accepts one letter changed, added or missing, and a swap counts as two. In a real database of 526 memories there wasn't a single case. Real prompts are still to be counted, and it only goes in if it shows up there.
- Finding a trap by its error message, even when the pasted one has other numbers, paths or addresses.
- Knowing that the function a memory names no longer exists. Today Omoikane looks at whether the file changed, not at what is inside.
- Leaving out of the automatic recall what an agent only inferred. Today it ranks lower and comes marked. To be measured on real prompts: it may take out more good memories than bad ones.
- Packs of trade memories to share (Android, Rust, WordPress…), with their version and SHA-256 pinned. Only if someone asks for them.

## Not planned

Decided against, with the reason:

- **A server, a daemon or a cloud.** One binary and one SQLite file; sync goes through a git repository you own.
- **External runtimes** (Python, Node, ONNX Runtime). Zero dependencies is a principle: the meaning model runs in pure Rust.
- **Agents verifying memories.** Only a person can mark a memory as verified, from their own terminal or the web view. There is no MCP tool for it, on purpose.
- **A glossary per project** (synonyms to widen the query). On 280 real prompts it fixed 0 and broke 0.
- **Learning across projects** (recalling other projects' memories). On 168 real prompts it helped once and added noise the rest.
- **A full Obsidian clone** (community plugins, canvas, its own file format). The brain covers reading, linking and editing your memories; anyone who wants Obsidian too has `omoi export --obsidian` and `omoi import --obsidian`.
- **Saving the user's prompts.** Over 30 days of real conversations, 0 questions needed an earlier prompt that the memories didn't already answer.
- **A summary per session.** In 151 real status updates, the items dropped from summaries were never needed again.

## Shipped

| Version | Date | What it brought |
|---|---|---|
| 1.24.1 | 2027-01-02 | A forgotten memory with very deeply nested data is no longer missing from the `omoi export` copy, and can be restored; fewer repeated and failed CI runs |
| 1.24.0 | 2027-01-01 | `omoi export` says which memories hold what looks like a secret or hidden text before you share the copy; the meaning model is tested in CI on the three systems; dependencies checked for known vulnerabilities every day |
| 1.23.1 | 2026-12-23 | Keys with no shape of their own (Twilio, Datadog, Cloudflare, Heroku, Algolia) are redacted when the sentence, the line before or the title names them |
| 1.23.0 | 2026-12-23 | `forget` says what it leaves behind (broken links, memories that hold again, skills), before or after doing it; `omoi verify --protect on` keeps agents from changing the memories you verified: what they want to change waits as a proposal you accept or reject |
| 1.22.2 | 2026-12-21 | Evidence is understood in the shapes agents really send (`type` for `kind`, plain text…), and an error says what is missing; a `status` kept by adding entries shows the latest one instead of the oldest, and one that is too long asks to be rewritten |
| 1.22.1 | 2026-12-07 | Review and «Redact» also look at what a memory keeps under fields this version doesn't know, and sync no longer sends them with the secret; the plugin's tests also run on Windows |
| 1.22.0 | 2026-12-06 | Codex brings the memories of the files a patch touches; Copilot and Gemini pass Omoikane's variables to the MCP server; Review and doctor find secrets left only in the history; the plugin's tests run in CI |
| 1.21.0 | 2026-12-06 | Security release: fixes from a full security audit and a second code review (client spaces kept apart in imports, skills, trash and global moves; signed installs everywhere; safe recall and terminal output; panel headers; Codex MCP environment) |
| 1.20.6 | 2026-12-06 | Fixes from an outside review: a daily backup that fails is retried and never deletes the good copy, the Obsidian export keeps notes it can't read, a safer binary swap on Windows, release signatures checked when installing, and setup repairs an MCP entry whose `omoi` moved |
| 1.20.5 | 2026-12-05 | Validity in time: `valid_from` / `valid_until` on a memory, `search --as-of` for "what held on day X", recall that stops offering what no longer holds, and memories of different periods kept as history instead of duplicates |
| 1.20.1 | 2026-12-04 | The second brain's graph in 3D: dragging turns the cloud, which only moves when you move it, and a button switches between 3D and the flat map |
| 1.20.0 | 2026-12-04 | A warning at session start when the memory gives an older version of the project than its newest git tag |
| 1.19.0 | 2026-12-04 | The numbers behind each search and recall (tokens, candidates, what was left out and why), `search --explain`, `omoi diff` between two dates, the recall no longer loses the third relevant memory, public benchmarks (LongMemEval, LoCoMo) in BENCHMARK.md, `cargo binstall omoikane` |
| 1.18.0 | 2026-12-03 | Your second brain: `omoi brain` opens the graph with a memory beside it, editing title and text from the panel (with preview, drafts kept and the history), `[[links]]` that move the graph, local graph of 1 to 3 hops, saved positions and force sliders |
| 1.17.0 | 2026-12-02 | Saving before the context is compacted: near the autocompact threshold Claude Code's agent saves what the session learned; after compacting, what PreCompact set aside goes back to the same session in every agent |
| 1.16.1 | 2026-11-29 | The rest of the code in English: example arguments and output, the web view's code, English help placeholders, the OpenCode plugin, test messages and workflows |
| 1.16.0 | 2026-11-29 | Graph page in the web view: memories, projects, trades, tags, files and sites on one map, with filters and a slider back in time; each memory lists the others that share a file or a site with it |
| 1.15.1 | 2026-11-25 | Leftovers of the rename: workflows, stale names in comments, `assets/fonts` |
| 1.15.0 | 2026-11-24 | The whole code base in English, names and comments, so anyone can review it; same behaviour and formats |
| 1.14.1 | 2026-11-24 | ASCII-only identifiers in the code (no more `ñ`), enforced by the compiler |
| 1.14.0 | 2026-11-21 | A contradicted memory waits on hold until the user says which holds (Contradictions section in the web view, `decisions` with `contradiction`); a review date says what to check and shows up at the start of the session |
| 1.13.0 | 2026-11-21 | Each memory says what it is based on (`evidence`: user-said, code-read, tested, doc, inferred); what an agent only worked out ranks lower and comes back marked; Make skill button in the web view |
| 1.12.1 | 2026-11-18 | Split a memory that is too long from Review (Split button) |
| 1.12.0 | 2026-11-18 | What fixes itself: old statuses with a newer one go to the trash, decisions close when their task is resolved; fewer false warnings; Trash page, Run buttons and Remove the link in the web view |
| 1.11.0 | 2026-11-17 | Memories tied to a file arrive when the agent opens that file (`omoi recall --file-open`), not only when the prompt names it |
| 1.10.1 | 2026-11-17 | Provenance as OKF `sources`, tags kept to one vocabulary (`omoi tags`) |
| 1.10.0 | 2026-11-16 | Memories become repository skills (`omoi skill`) that know when they fell behind, applied memories in the session diary |
| 1.9.0 | 2026-11-10 | Trash and spaces in the terminal viewer, Obsidian edits come back, same-name folders at two clients, encrypted copies with each client's key, the trace in the provenance, review 3.6 times faster at 50,000 memories, a speed guard in CI |
| 1.8.6 | 2026-11-08 | A direct link to verify a memory, verifications that survive key changes, trade duplicates, hand-written passwords redacted, download time limits |
| 1.8.5 | 2026-11-08 | Memories verified by a person, OKF export and import, code that changed under a memory, provenance |
| 1.8.0 | 2026-11-07 | Trades (memory per stack), project names that tolerate typos, review dates, key-based memories |
| 1.7.0 | 2026-11-06 | Agents with nobody at the keyboard (CI, servers), overview by client, many agents on one database |
| 1.6.0 | 2026-11-06 | Open decisions, file history, recall from your own docs |
| 1.5.0 | 2026-11-05 | Proposed recipes from repeated steps |
| 1.4.0 | 2026-11-04 | Changes arrive mid-session, subagents, session diary, maintenance that speaks up |
| 1.3.0 | 2026-11-02 | Fast again: own engine for the meaning model, loaded only when it helps |
| 1.2.0 | 2026-11-01 | Understands questions asked with other words (EmbeddingGemma 300M, pure Rust) |
| 1.1.0 | 2026-10-31 | Public benchmark, compatibility check against 1.0 on every commit |
| 1.0.0 | 2026-10-31 | First stable version |
