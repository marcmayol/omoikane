//! `omoi setup <agent>` for the agents that aren't Claude Code: registers the MCP server, the recall
//! hooks where the agent supports them and a paragraph in its instructions file. Each change is
//! computed beforehand (to show it or do a dry run), doesn't repeat what's already there and keeps a copy
//! of the original file (`.antes-de-omoikane`) the first time it touches it.
//!
//! What each one supports (official documentation, October 2026):
//! - Codex: MCP in `~/.codex/config.toml`, hooks like Claude Code's in `~/.codex/hooks.json`
//!   (they have to be approved once with `/hooks`), instructions in `~/.codex/AGENTS.md`. Codex
//!   starts MCP servers with a short list of system variables, so the server entry names Omoikane's in
//!   `env_vars` (checked with Codex 0.174: without it, `OMOIKANE_DB` reached the hooks but not the
//!   `remember` tool). Its `PreToolUse` hook for `apply_patch` brings the memories of the files the
//!   patch touches (1.22; shell commands don't say which files they read, so they are left out).
//! - Which agents filter the MCP server's environment (1.22, December 2026): Codex and Copilot CLI pass on
//!   only a few system variables (`env_vars` in Codex, `${NAME:-}` references in Copilot's `env`); Gemini
//!   CLI drops names that look secret (`OMOIKANE_AUTHOR`) and, on GitHub Actions, every name not in
//!   `security.environmentVariableRedaction.allowed`, where setup adds Omoikane's. OpenCode (tested,
//!   1.14.41), Qwen Code, Kimi Code, Pi, Kilo Code and Grok Build pass on the whole environment (their
//!   source code). Cursor, Kiro, Windsurf, Antigravity and Amp don't document it (docs/agents.md).
//! - Gemini CLI: MCP and hooks (`SessionStart`, `BeforeAgent`) in `~/.gemini/settings.json`,
//!   instructions in `~/.gemini/GEMINI.md`.
//! - Cursor: MCP in `~/.cursor/mcp.json`; its `sessionStart` hook can add context, the per-prompt
//!   one can't, so the recall only goes at the start.
//! - OpenCode: MCP in `opencode.json`; it has no command hooks, but TypeScript plugins: a
//!   small one passes each prompt through `omoi recall`. Instructions in `AGENTS.md`.
//! - Qwen Code (derived from Gemini CLI): MCP and hooks like Claude Code's in `~/.qwen/settings.json`,
//!   instructions in `~/.qwen/QWEN.md`.
//! - Kiro: MCP in `~/.kiro/settings/mcp.json`, instructions in `~/.kiro/steering/`, hooks in
//!   `~/.kiro/hooks/` (their output is plain text and the prompt arrives in `USER_PROMPT`).
//! - Copilot (CLI and VS Code, which reads the same files): MCP in `~/.copilot/mcp-config.json`,
//!   instructions in `~/.copilot/copilot-instructions.md`, `SessionStart` hook in
//!   `~/.copilot/hooks/` with `additionalContext` at the very top. The per-prompt one doesn't: its documentation
//!   says that output is discarded.
//! - Antigravity CLI: MCP in `~/.gemini/config/mcp_config.json`, instructions in
//!   `~/.gemini/config/AGENTS.md`, `SessionStart` hook in `~/.gemini/config/hooks.json`
//!   (`injectSteps`); it has no prompt event.
//! - Grok Build (`grok`): MCP in `~/.grok/config.toml`, instructions in `~/.grok/rules/omoikane.md`
//!   (it loads them in every project), commands in `~/.grok/commands/*.md` and hooks in
//!   `~/.grok/hooks/`. Its `SessionStart` and its `UserPromptSubmit` discard the output, so no
//!   automatic recall; `SessionEnd` and `PreCompact` do work for setting aside at the end.
//! - Windsurf (Devin Desktop), Kimi Code, Pi, Amp and Kilo Code: MCP and instructions. Their hooks can't
//!   add context (or it isn't documented), so no automatic recall.
//!
//! When the session closes or compacts (Phase 7.5), `omoi recall --session-end` sets aside candidates from the
//! conversation: Codex (`SessionEnd` with `timeout: 3`, which defaults to 1 s, and `PreCompact`), Gemini
//! (`SessionEnd`, `PreCompress`), Qwen (`SessionEnd`, `PreCompact`), Cursor (`sessionEnd`,
//! `preCompact`), Copilot (`SessionEnd`, with no path: `omoi` finds it by the id), Kiro (`Stop`, only
//! with the id) and Grok (`SessionEnd`, `PreCompact`, also only with the id). In OpenCode, the plugin (with `session.idle` every 10 min and `session.compacted`).
//! Antigravity doesn't: it stores conversations in protobuf.
//!
//! The `/omoikane` (saves what was learned) and `/omoikane-web` (opens the web view) commands, where there are documented user commands: Gemini
//! (`~/.gemini/commands/*.toml`), Qwen (`~/.qwen/commands/*.md`), Codex (`~/.codex/prompts/*.md`,
//! deprecated in favour of skills but they work, as `/prompts:omoikane`), Cursor
//! (`~/.cursor/commands/*.md`), OpenCode (`~/.config/opencode/commands/*.md`), Kiro
//! (`~/.kiro/prompts/*.md`), Windsurf (`~/.codeium/windsurf/global_workflows/*.md`), Pi
//! (`~/.pi/agent/prompts/*.md`), Kilo (`~/.config/kilo/commands/*.md`) and Grok (`~/.grok/commands/*.md`). Without it: Copilot (there is no
//! documented user folder), Kimi (only skills and plugins), Amp (removed commands in favour of
//! skills) and Antigravity (its workflows stopped working). In all of them it is a text for the model,
//! which starts `omoi serve --open` with its terminal.

use crate::recall;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const AGENTS: &[&str] = &["codex", "gemini", "cursor", "opencode", "qwen", "kiro", "copilot", "windsurf", "antigravity", "kimi", "pi", "amp", "kilo", "grok"];

const BEGIN_MARK: &str = "<!-- omoikane -->";
const END_MARK: &str = "<!-- /omoikane -->";
const INSTRUCTIONS: &str = "## Long-term memory (Omoikane)\n\nYou have the `omoikane` memory tools (MCP). At the start of a session, call `context`. Before working on something, `search` it. When you learn something worth knowing next time (a non-obvious trap, a decision and its reasons, how the user wants things done), save it with `remember`, short and in the user's language. If `remember` says it's a duplicate, `update` that memory instead. When a memory changes what you do, say so in one line with its id.";

/// A file that changes: which one, why and how it ends up.
#[derive(Debug)]
pub struct FileChange {
    pub file: PathBuf,
    pub what: String,
    pub content: String,
    /// Delete the file instead of writing it (the command with its old name).
    pub delete: bool,
}

/// The home folder; `OMOIKANE_SETUP_HOME` changes it (for the tests).
fn home() -> Result<PathBuf> {
    let h = match std::env::var_os("OMOIKANE_SETUP_HOME") {
        Some(h) => PathBuf::from(h),
        None => std::env::home_dir().context(tr!("can't find the home folder", "no se encuentra la carpeta personal"))?,
    };
    // A network home folder isn't looked at (see `project::is_local_path`).
    crate::project::require_local(&h)?;
    Ok(h)
}

/// A folder from an environment variable (`XDG_CONFIG_HOME`, `GROK_HOME`, `APPDATA`), if it's set, isn't
/// overridden by `OMOIKANE_SETUP_HOME` (the tests) and is on this computer.
fn from_env_var(v: &str) -> Option<PathBuf> {
    std::env::var_os(v).filter(|x| !x.is_empty() && std::env::var_os("OMOIKANE_SETUP_HOME").is_none()).map(PathBuf::from).and_then(crate::project::local)
}

/// The binary that gets registered: the one running, with forward slashes (valid in Windows
/// and Unix shells) and quoted in the hook commands.
fn binary_path() -> Result<String> {
    Ok(std::env::current_exe()?.to_string_lossy().replace('\\', "/"))
}

/// Which shell runs the agent's hooks on Windows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shell {
    /// Gemini CLI and Codex use PowerShell on Windows.
    Powershell,
    /// Not documented (Cursor).
    Unknown,
}

/// `s` as one word for a POSIX shell: in single quotes, which expand nothing.
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// `s` run as a program by PowerShell: a literal string (single quotes expand nothing) after the
/// call operator `&`, without which a quoted path followed by arguments isn't run.
fn ps_call(s: &str) -> String {
    format!("& '{}'", s.replace('\'', "''"))
}

/// The binary at the start of a hook command, always quoted for the shell that runs it: PowerShell
/// on Windows for the agents that document it, `sh` on the others. A Windows agent whose shell isn't
/// documented (Cursor, Kiro, Antigravity) gets the path as is when it holds nothing a shell reads
/// (valid in cmd, PowerShell and bash alike), or in double quotes otherwise.
fn command_prefix(omoi: &str, shell: Shell) -> String {
    if !cfg!(windows) {
        sh_quote(omoi)
    } else if shell == Shell::Powershell {
        ps_call(omoi)
    } else if omoi.bytes().all(|b| b.is_ascii_alphanumeric() || b"/\\:._-".contains(&b)) {
        omoi.to_string()
    } else {
        format!("\"{omoi}\"")
    }
}

/// For a field only PowerShell uses (Copilot has one for bash and another for PowerShell).
fn powershell_prefix(omoi: &str) -> String {
    ps_call(omoi)
}

/// Whether a hook's command line runs `omoi … recall`: its program (the first word, unquoted, after
/// PowerShell's `&`) is an `omoi` binary and `recall` is one of its arguments. Text that merely
/// mentions both words (another tool's command, a matcher, a comment) is not Omoikane's hook.
fn runs_omoi_recall(command: &str) -> bool {
    let c = command.trim_start();
    let c = c.strip_prefix('&').map(str::trim_start).unwrap_or(c);
    let (program, rest) = match c.chars().next() {
        Some(q @ ('"' | '\'')) => match c[1..].find(q) {
            Some(end) => (&c[1..1 + end], &c[2 + end..]),
            None => return false,
        },
        _ => c.split_at(c.find(char::is_whitespace).unwrap_or(c.len())),
    };
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program).to_ascii_lowercase();
    (name == "omoi" || name == "omoi.exe") && rest.split_whitespace().next() == Some("recall")
}

/// Whether a Claude-style hook entry (`{matcher?, hooks:[{type, command}]}`) holds a command hook that
/// runs `omoi … recall`.
fn is_recall_entry(entry: &Value) -> bool {
    entry["hooks"]
        .as_array()
        .is_some_and(|hs| hs.iter().any(|h| h["type"] == "command" && h["command"].as_str().is_some_and(runs_omoi_recall)))
}

fn read_json(f: &Path) -> Result<Value> {
    if !f.exists() {
        return Ok(json!({}));
    }
    let t = std::fs::read_to_string(f)?;
    // PowerShell saves UTF-8 with a BOM.
    let t = t.strip_prefix('\u{feff}').unwrap_or(&t);
    if t.trim().is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(t).with_context(|| {
        tr!(
            "{} isn't plain JSON (comments aren't supported): fix it or move it away first",
            "{} no es JSON normal (no se admiten comentarios): arréglalo o apártalo antes",
            f.display()
        )
    })
}

fn object_at<'a>(v: &'a mut Value, key: &str) -> Result<&'a mut serde_json::Map<String, Value>> {
    if !v.get(key).is_some_and(Value::is_object) {
        v[key] = json!({});
    }
    v[key].as_object_mut().context("objeto")
}

/// Adds a hook entry (`{matcher?, hooks:[{type, command}]}`) if no hook of the event
/// already runs `omoi … recall`.
fn claude_style_hook(root: &mut Value, event: &str, matcher: Option<&str>, command: &str) -> Result<bool> {
    let hooks = object_at(root, "hooks")?;
    let list = hooks.entry(event).or_insert_with(|| json!([]));
    let Some(list) = list.as_array_mut() else { bail!("hooks.{event} isn't a list") };
    if list.iter().any(is_recall_entry) {
        return Ok(false);
    }
    let mut entry = json!({ "hooks": [{ "type": "command", "command": command }] });
    if let Some(m) = matcher {
        entry["matcher"] = json!(m);
    }
    list.push(entry);
    Ok(true)
}

/// Like `claude_style_hook`, with a timeout in seconds.
fn timed_hook(root: &mut Value, event: &str, matcher: Option<&str>, command: &str, secs: u64) -> Result<bool> {
    let added = claude_style_hook(root, event, matcher, command)?;
    if added && let Some(e) = root["hooks"][event].as_array_mut().and_then(|l| l.last_mut()) {
        e["hooks"][0]["timeout"] = json!(secs);
    }
    Ok(added)
}

/// The change to a JSON file, if `f` changes something.
fn json_change(file: PathBuf, what: String, f: &dyn Fn(&mut Value) -> Result<bool>) -> Result<Option<FileChange>> {
    let mut j = read_json(&file)?;
    Ok(if f(&mut j)? { Some(FileChange { content: pretty(&j)?, file, what, delete: false }) } else { None })
}

fn pretty(v: &Value) -> Result<String> {
    Ok(serde_json::to_string_pretty(v)? + "\n")
}

/// The instructions paragraph, between marks so it can be changed or removed.
fn with_instructions(f: &Path) -> Result<Option<String>> {
    let current = if f.exists() { std::fs::read_to_string(f)? } else { String::new() };
    if current.contains(BEGIN_MARK) {
        return Ok(None);
    }
    let sep = if current.is_empty() || current.ends_with("\n\n") { "" } else if current.ends_with('\n') { "\n" } else { "\n\n" };
    Ok(Some(format!("{current}{sep}{BEGIN_MARK}\n{INSTRUCTIONS}\n{END_MARK}\n")))
}

/// What would have to change for `agent` (empty if everything is done).
pub fn plan(agent: &str) -> Result<Vec<FileChange>> {
    let h = home()?;
    let omoi = binary_path()?;
    let mut v = Vec::new();
    match agent {
        "codex" => {
            let d = h.join(".codex");
            if let Some(c) = json_change(d.join("hooks.json"), tr!("recall hooks (approve them once with /hooks)", "hooks del recall (apruébalos una vez con /hooks)"), &|j| {
                let a = claude_style_hook(j, "SessionStart", Some("startup|resume|clear|compact"), &format!("{} recall --session-start", command_prefix(&omoi, Shell::Powershell)))?;
                let b = claude_style_hook(j, "UserPromptSubmit", None, &format!("{} recall", command_prefix(&omoi, Shell::Powershell)))?;
                // On close (1 s by default in Codex: the maximum, 3, is requested) and on compaction (7.5).
                let on_close = format!("{} recall --session-end", command_prefix(&omoi, Shell::Powershell));
                let c = timed_hook(j, "SessionEnd", None, &on_close, 3)?;
                let e = timed_hook(j, "PreCompact", None, &on_close, 10)?;
                // Before a patch (1.22): the memories of the files it changes. Codex sends the patch
                // in `tool_input.command`; shell commands are left out (see `recall::files_of`).
                let f = timed_hook(j, "PreToolUse", Some(recall::CODEX_PATCH_TOOL), &format!("{} recall --file-open", command_prefix(&omoi, Shell::Powershell)), 5)?;
                Ok(a || b || c || e || f)
            })? {
                v.push(c);
            }
            // Codex starts the MCP server with only a few system variables: it has to be told to pass on
            // Omoikane's, which the hooks already see (1.21).
            mcp_toml(&mut v, d.join("config.toml"), &omoi, crate::environment::FORWARDED_VARS)?;
            if let Some(c) = with_instructions(&d.join("AGENTS.md"))? {
                v.push(FileChange { file: d.join("AGENTS.md"), what: tr!("instructions", "instrucciones"), content: c, delete: false });
            }
            // Codex shows them as `/prompts:omoikane` and `/prompts:omoikane-web`.
            commands_in(&mut v, d.join("prompts"), Format::Md(true), &omoi);
        }
        "gemini" => {
            let d = h.join(".gemini");
            if let Some(c) = json_change(d.join("settings.json"), tr!("MCP server and recall hooks", "servidor MCP y hooks del recall"), &|j| {
                let servers = object_at(j, "mcpServers")?;
                let a = put_server(servers, json!({ "command": omoi, "args": ["mcp"] }));
                let b = claude_style_hook(j, "SessionStart", Some("*"), &format!("{} recall --session-start --format gemini", command_prefix(&omoi, Shell::Powershell)))?;
                let c = claude_style_hook(j, "BeforeAgent", Some("*"), &format!("{} recall --format gemini", command_prefix(&omoi, Shell::Powershell)))?;
                let on_close = format!("{} recall --session-end", command_prefix(&omoi, Shell::Powershell));
                let e = claude_style_hook(j, "SessionEnd", Some("*"), &on_close)?;
                let f = claude_style_hook(j, "PreCompress", Some("*"), &on_close)?;
                // Gemini starts MCP servers with its secret redaction always on: a name with `AUTH`
                // (`OMOIKANE_AUTHOR`) is dropped, and on GitHub Actions every name not allowed (1.22).
                let g = gemini_allowed_vars(j, crate::environment::FORWARDED_VARS)?;
                Ok(a || b || c || e || f || g)
            })? {
                v.push(c);
            }
            if let Some(c) = with_instructions(&d.join("GEMINI.md"))? {
                v.push(FileChange { file: d.join("GEMINI.md"), what: tr!("instructions", "instrucciones"), content: c, delete: false });
            }
            commands_in(&mut v, d.join("commands"), Format::Toml, &omoi);
        }
        "cursor" => {
            let d = h.join(".cursor");
            if let Some(c) = json_change(d.join("mcp.json"), tr!("MCP server", "servidor MCP"), &|j| {
                let servers = object_at(j, "mcpServers")?;
                Ok(put_server(servers, json!({ "type": "stdio", "command": omoi, "args": ["mcp"] })))
            })? {
                v.push(c);
            }
            if let Some(c) = json_change(d.join("hooks.json"), tr!("recall at session start (Cursor can't add context per prompt), and setting aside at the end", "recall al empezar la sesión (Cursor no deja añadir contexto en cada mensaje) y apartar al cerrar"), &|j| {
                if j.get("version").is_none() {
                    j["version"] = json!(1);
                }
                let hooks = object_at(j, "hooks")?;
                let o = command_prefix(&omoi, Shell::Unknown);
                let mut changed = false;
                for (event, command) in [
                    ("sessionStart", format!("{o} recall --session-start --format cursor")),
                    ("sessionEnd", format!("{o} recall --session-end")),
                    ("preCompact", format!("{o} recall --session-end")),
                ] {
                    let list = hooks.entry(event).or_insert_with(|| json!([]));
                    let Some(list) = list.as_array_mut() else { bail!("hooks.{event} isn't a list") };
                    if !list.iter().any(|e| e["command"].as_str().is_some_and(runs_omoi_recall)) {
                        list.push(json!({ "command": command }));
                        changed = true;
                    }
                }
                Ok(changed)
            })? {
                v.push(c);
            }
            commands_in(&mut v, d.join("commands"), Format::Md(false), &omoi);
        }
        "opencode" => {
            let d = from_env_var("XDG_CONFIG_HOME").map_or_else(|| h.join(".config").join("opencode"), |x| x.join("opencode"));
            if let Some(c) = json_change(d.join("opencode.json"), tr!("MCP server", "servidor MCP"), &|j| {
                let servers = object_at(j, "mcp")?;
                Ok(put_server(servers, json!({ "type": "local", "command": [omoi, "mcp"], "enabled": true })))
            })? {
                v.push(c);
            }
            let plugin = d.join("plugins").join("omoikane.ts");
            let new_plugin = opencode_plugin(&omoi);
            let current = std::fs::read_to_string(&plugin).ok();
            // Only if there's none or it's an earlier one from Omoikane (it carries its header, in English or, as
            // earlier versions wrote it, in Spanish): someone else's isn't touched.
            if current.as_deref().is_none_or(|t| (t.starts_with("// Omoikane: automatic recall in OpenCode") || t.starts_with("// Omoikane: recall automático en OpenCode")) && t != new_plugin) {
                v.push(FileChange { file: plugin, what: tr!("plugin: recall on each prompt and setting aside at the end", "plugin: recall en cada mensaje y apartar al cerrar"), content: new_plugin, delete: false });
            }
            if let Some(c) = with_instructions(&d.join("AGENTS.md"))? {
                v.push(FileChange { file: d.join("AGENTS.md"), what: tr!("instructions", "instrucciones"), content: c, delete: false });
            }
            commands_in(&mut v, d.join("commands"), Format::Md(true), &omoi);
        }
        "qwen" => {
            let d = h.join(".qwen");
            if let Some(c) = json_change(d.join("settings.json"), tr!("MCP server and recall hooks", "servidor MCP y hooks del recall"), &|j| {
                let servers = object_at(j, "mcpServers")?;
                let a = put_server(servers, json!({ "command": omoi, "args": ["mcp"] }));
                let b = claude_style_hook(j, "SessionStart", Some("startup|resume|clear|compact"), &format!("{} recall --session-start", command_prefix(&omoi, Shell::Powershell)))?;
                let c = claude_style_hook(j, "UserPromptSubmit", None, &format!("{} recall", command_prefix(&omoi, Shell::Powershell)))?;
                let on_close = format!("{} recall --session-end", command_prefix(&omoi, Shell::Powershell));
                let e = claude_style_hook(j, "SessionEnd", None, &on_close)?;
                let f = claude_style_hook(j, "PreCompact", None, &on_close)?;
                Ok(a || b || c || e || f)
            })? {
                v.push(c);
            }
            instructions_in(&mut v, d.join("QWEN.md"))?;
            commands_in(&mut v, d.join("commands"), Format::Md(true), &omoi);
        }
        "kiro" => {
            let d = h.join(".kiro");
            mcp_in(&mut v, d.join("settings").join("mcp.json"), "mcpServers", json!({ "command": omoi, "args": ["mcp"] }))?;
            instructions_in(&mut v, d.join("steering").join("omoikane.md"))?;
            let o = command_prefix(&omoi, Shell::Unknown);
            let all_hooks = [
                json!({ "name": "omoikane-session", "trigger": "SessionStart", "action": { "type": "command", "command": format!("{o} recall --session-start --format plain") }, "timeout": 30 }),
                json!({ "name": "omoikane-prompt", "trigger": "UserPromptSubmit", "action": { "type": "command", "command": format!("{o} recall --format plain") }, "timeout": 30 }),
                // Kiro only gives `session_id`: `omoi` looks for the conversation in ~/.kiro/sessions/cli (7.5).
                json!({ "name": "omoikane-end", "trigger": "Stop", "action": { "type": "command", "command": format!("{o} recall --session-end") }, "timeout": 30 }),
            ];
            if let Some(c) = json_change(d.join("hooks").join("omoikane.json"), tr!("recall hooks and setting aside at the end", "hooks del recall y apartar al cerrar"), &|j| {
                if j.get("version").is_none() {
                    j["version"] = json!("v1");
                }
                if !j.get("hooks").is_some_and(Value::is_array) {
                    j["hooks"] = json!([]);
                }
                let list = j["hooks"].as_array_mut().context("hooks")?;
                let mut changed = false;
                for h in &all_hooks {
                    if !list.iter().any(|x| x["name"] == h["name"]) {
                        list.push(h.clone());
                        changed = true;
                    }
                }
                Ok(changed)
            })? {
                v.push(c);
            }
            commands_in(&mut v, d.join("prompts"), Format::Md(false), &omoi);
        }
        "copilot" => {
            let d = h.join(".copilot");
            // Copilot passes on to MCP servers only `PATH` and a few system variables: Omoikane's
            // are referenced in `env` so they keep the session's value (1.22).
            let entry = json!({ "type": "local", "command": omoi, "args": ["mcp"], "tools": ["*"] });
            if let Some(c) = json_change(d.join("mcp-config.json"), tr!("MCP server, with the OMOIKANE_* variables the hooks see", "servidor MCP, con las variables OMOIKANE_* que ven los hooks"), &|j| {
                let servers = object_at(j, "mcpServers")?;
                let a = put_server(servers, entry.clone());
                let b = servers.get_mut("omoikane").is_some_and(|e| with_env_references(e, crate::environment::FORWARDED_VARS));
                Ok(a || b)
            })? {
                v.push(c);
            }
            instructions_in(&mut v, d.join("copilot-instructions.md"))?;
            let hook = |args: &str| {
                json!([{
                    "type": "command",
                    "bash": format!("{} {args}", sh_quote(&omoi)),
                    "powershell": format!("{} {args}", powershell_prefix(&omoi)),
                    "timeoutSec": 30,
                }])
            };
            let (start, end) = (hook("recall --session-start --format copilot"), hook("recall --session-end"));
            if let Some(c) = json_change(d.join("hooks").join("omoikane.json"), tr!("recall at session start and setting aside at the end", "recall al empezar la sesión y apartar al cerrar"), &|j| {
                if j.get("version").is_none() {
                    j["version"] = json!(1);
                }
                let hooks = object_at(j, "hooks")?;
                let mut changed = false;
                for (event, h) in [("SessionStart", &start), ("SessionEnd", &end)] {
                    if !hooks.contains_key(event) {
                        hooks.insert(event.into(), h.clone());
                        changed = true;
                    }
                }
                Ok(changed)
            })? {
                v.push(c);
            }
        }
        "windsurf" => {
            let entry = json!({ "command": omoi, "args": ["mcp"] });
            // The current documentation (Devin Desktop) and Windsurf's usual path: both.
            mcp_in(&mut v, system_config_dir(&h).join("devin").join("mcp_config.json"), "mcpServers", entry.clone())?;
            mcp_in(&mut v, h.join(".codeium").join("windsurf").join("mcp_config.json"), "mcpServers", entry)?;
            instructions_in(&mut v, h.join(".codeium").join("windsurf").join("memories").join("global_rules.md"))?;
            commands_in(&mut v, h.join(".codeium").join("windsurf").join("global_workflows"), Format::Md(true), &omoi);
        }
        "antigravity" => {
            let d = h.join(".gemini").join("config");
            mcp_in(&mut v, d.join("mcp_config.json"), "mcpServers", json!({ "command": omoi, "args": ["mcp"] }))?;
            instructions_in(&mut v, d.join("AGENTS.md"))?;
            if let Some(c) = json_change(d.join("hooks.json"), tr!("recall at session start", "recall al empezar la sesión"), &|j| {
                if j.get("omoikane").is_some() {
                    return Ok(false);
                }
                j["omoikane"] = json!({ "enabled": true, "SessionStart": [{
                    "command": format!("{} recall --session-start --format antigravity", command_prefix(&omoi, Shell::Unknown)),
                    "timeout": 30,
                }]});
                Ok(true)
            })? {
                v.push(c);
            }
        }
        "kimi" => {
            mcp_in(&mut v, h.join(".kimi-code").join("mcp.json"), "mcpServers", json!({ "command": omoi, "args": ["mcp"] }))?;
            instructions_in(&mut v, h.join(".kimi-code").join("AGENTS.md"))?;
        }
        "pi" => {
            let d = h.join(".pi").join("agent");
            mcp_in(&mut v, d.join("mcp.json"), "mcpServers", json!({ "command": omoi, "args": ["mcp"] }))?;
            instructions_in(&mut v, d.join("AGENTS.md"))?;
            commands_in(&mut v, d.join("prompts"), Format::Md(true), &omoi);
        }
        "amp" => {
            let d = h.join(".config").join("amp");
            mcp_in(&mut v, d.join("settings.json"), "amp.mcpServers", json!({ "command": omoi, "args": ["mcp"] }))?;
            instructions_in(&mut v, d.join("AGENTS.md"))?;
        }
        "kilo" => {
            let d = h.join(".config").join("kilo");
            let rules = d.join("omoikane.md");
            let rules_path = rules.to_string_lossy().replace('\\', "/");
            if let Some(c) = json_change(d.join("kilo.jsonc"), tr!("MCP server and instructions", "servidor MCP e instrucciones"), &|j| {
                let servers = object_at(j, "mcp")?;
                let a = put_server(servers, json!({ "type": "local", "command": [omoi, "mcp"], "enabled": true }));
                if !j.get("instructions").is_some_and(Value::is_array) {
                    j["instructions"] = json!([]);
                }
                let list = j["instructions"].as_array_mut().context("instructions")?;
                let b = !list.iter().any(|x| x.as_str() == Some(rules_path.as_str()));
                if b {
                    list.push(json!(rules_path));
                }
                Ok(a || b)
            })? {
                v.push(c);
            }
            instructions_in(&mut v, rules)?;
            commands_in(&mut v, d.join("commands"), Format::Md(true), &omoi);
        }
        "grok" => {
            let d = grok_folder(&h);
            // Whether Grok filters the MCP server's environment isn't documented, nor whether it accepts
            // Codex's `env_vars`: an unknown key could make it reject the file.
            mcp_toml(&mut v, d.join("config.toml"), &omoi, &[])?;
            instructions_in(&mut v, d.join("rules").join("omoikane.md"))?;
            // On close (1.5 s by default in Grok) and on compaction (7.5); on Windows it runs them with PowerShell.
            let on_close = format!("{} recall --session-end", command_prefix(&omoi, Shell::Powershell));
            if let Some(c) = json_change(d.join("hooks").join("omoikane.json"), tr!("setting aside at the end of the session", "apartar al cerrar la sesión"), &|j| {
                let a = timed_hook(j, "SessionEnd", None, &on_close, 3)?;
                let b = timed_hook(j, "PreCompact", None, &on_close, 10)?;
                Ok(a || b)
            })? {
                v.push(c);
            }
            commands_in(&mut v, d.join("commands"), Format::Md(true), &omoi);
        }
        other => bail!(tr!(
            "unknown agent «{other}»: claude, {}",
            "agente «{other}» desconocido: claude, {}",
            AGENTS.join(", ")
        )),
    }
    Ok(v)
}

/// The agents that already have Omoikane on this computer: their MCP file names it. The automatic
/// update adds to them whatever the new version brings (7.6).
pub fn configured() -> Vec<&'static str> {
    let Ok(h) = home() else { return Vec::new() };
    let opencode = from_env_var("XDG_CONFIG_HOME").map_or_else(|| h.join(".config").join("opencode"), |x| x.join("opencode"));
    let files: [(&str, Vec<PathBuf>); 14] = [
        ("codex", vec![h.join(".codex").join("config.toml")]),
        ("gemini", vec![h.join(".gemini").join("settings.json")]),
        ("cursor", vec![h.join(".cursor").join("mcp.json")]),
        ("opencode", vec![opencode.join("opencode.json")]),
        ("qwen", vec![h.join(".qwen").join("settings.json")]),
        ("kiro", vec![h.join(".kiro").join("settings").join("mcp.json")]),
        ("copilot", vec![h.join(".copilot").join("mcp-config.json")]),
        ("windsurf", vec![h.join(".codeium").join("windsurf").join("mcp_config.json"), system_config_dir(&h).join("devin").join("mcp_config.json")]),
        ("antigravity", vec![h.join(".gemini").join("config").join("mcp_config.json")]),
        ("kimi", vec![h.join(".kimi-code").join("mcp.json")]),
        ("pi", vec![h.join(".pi").join("agent").join("mcp.json")]),
        ("amp", vec![h.join(".config").join("amp").join("settings.json")]),
        ("kilo", vec![h.join(".config").join("kilo").join("kilo.jsonc")]),
        ("grok", vec![grok_folder(&h).join("config.toml")]),
    ];
    files
        .into_iter()
        .filter(|(_, fs)| fs.iter().any(|f| std::fs::read_to_string(f).is_ok_and(|t| t.contains("omoikane"))))
        .map(|(a, _)| a)
        .collect()
}

/// Adds to an MCP entry's `env` a reference to each variable of `forward` that it doesn't set already,
/// as `${NAME:-}` (Copilot and VS Code expand it from their own environment, and to nothing if it isn't
/// set; `omoi` takes an empty value, or one left unexpanded, as not set). Nothing if `env` isn't an object.
fn with_env_references(entry: &mut Value, forward: &[&str]) -> bool {
    if !entry.is_object() || entry.get("env").is_some_and(|e| !e.is_object()) {
        return false;
    }
    let env = entry.as_object_mut().and_then(|o| o.entry("env").or_insert_with(|| json!({})).as_object_mut());
    let Some(env) = env else { return false };
    let mut changed = false;
    for n in forward {
        if !env.contains_key(*n) {
            env.insert((*n).to_string(), json!(format!("${{{n}:-}}")));
            changed = true;
        }
    }
    changed
}

/// Adds the names of `forward` that are missing to Gemini's `security.environmentVariableRedaction.allowed`
/// (compared without case, as Gemini does). The rest of `security` is left as it is; if some level
/// isn't an object, nothing is touched.
fn gemini_allowed_vars(j: &mut Value, forward: &[&str]) -> Result<bool> {
    let mut at = &mut *j;
    for key in ["security", "environmentVariableRedaction"] {
        let Some(o) = at.as_object_mut() else { return Ok(false) };
        at = o.entry(key).or_insert_with(|| json!({}));
    }
    let Some(o) = at.as_object_mut() else { return Ok(false) };
    let Some(list) = o.entry("allowed").or_insert_with(|| json!([])).as_array_mut() else { return Ok(false) };
    let mut changed = false;
    for n in forward {
        if !list.iter().any(|x| x.as_str().is_some_and(|x| x.eq_ignore_ascii_case(n))) {
            list.push(json!(n));
            changed = true;
        }
    }
    Ok(changed)
}

/// Grok Build's folder: `GROK_HOME` or `~/.grok`.
fn grok_folder(h: &Path) -> PathBuf {
    from_env_var("GROK_HOME").unwrap_or_else(|| h.join(".grok"))
}

/// The MCP server in a `config.toml` with `[mcp_servers.<name>]` (Codex and Grok). `forward` are the
/// variables the agent must pass on to the server (`env_vars`, Codex), empty if it passes on all of them.
fn mcp_toml(v: &mut Vec<FileChange>, toml: PathBuf, omoi: &str, forward: &[&str]) -> Result<()> {
    let current = if toml.exists() { std::fs::read_to_string(&toml)? } else { String::new() };
    // Also if it's already there as an inline table (`omoikane = {…}` inside `[mcp_servers]`):
    // repeating it would leave the file unreadable.
    if !toml_has_server(&current) {
        let sep = if current.is_empty() || current.ends_with('\n') { "" } else { "\n" };
        let env = if forward.is_empty() { String::new() } else { format!("env_vars = {}\n", toml_list(forward)) };
        let content = format!("{current}{sep}\n[mcp_servers.omoikane]\ncommand = {}\nargs = [\"mcp\"]\n{env}", toml_string(omoi));
        v.push(FileChange { file: toml, what: tr!("MCP server", "servidor MCP"), content, delete: false });
        return Ok(());
    }
    let repaired = repair_toml_command(&current, omoi);
    let base = repaired.as_deref().unwrap_or(&current);
    let with_env = with_toml_env_vars(base, forward);
    let what = match (&repaired, &with_env) {
        (Some(_), _) => tr!("MCP server (its omoi no longer exists)", "servidor MCP (su omoi ya no existe)"),
        (None, Some(_)) => tr!(
            "MCP server: it sees the same OMOIKANE_* variables as the hooks",
            "servidor MCP: ve las mismas variables OMOIKANE_* que los hooks"
        ),
        (None, None) => return Ok(()),
    };
    let content = with_env.or(repaired).unwrap_or_default();
    v.push(FileChange { file: toml, what, content, delete: false });
    Ok(())
}

/// A TOML list of strings: `["A", "B"]`.
fn toml_list(items: &[&str]) -> String {
    format!("[{}]", items.iter().map(|s| toml_string(s)).collect::<Vec<_>>().join(", "))
}

/// The `config.toml` with `env_vars` in `[mcp_servers.omoikane]` holding every name of `forward`, if
/// something is missing. Codex starts MCP servers with only a few system variables (`PATH`,
/// `USERPROFILE`, `APPDATA`…) plus the ones `env_vars` names, and skips those that aren't set: without
/// it, `omoi mcp` doesn't see the session's `OMOIKANE_DB` and writes to `~/.omoikane` while the hooks
/// write elsewhere. A missing key is added after the table's last key; a one-line list of the
/// user's is completed, keeping its names; a list spread over several lines, or a server written as
/// an inline table, is left as it is.
fn with_toml_env_vars(current: &str, forward: &[&str]) -> Option<String> {
    if forward.is_empty() {
        return None;
    }
    let lines: Vec<&str> = current.split_inclusive('\n').collect();
    let start = lines.iter().position(|l| l.trim() == "[mcp_servers.omoikane]")?;
    let end = lines[start + 1..].iter().position(|l| l.trim_start().starts_with('[')).map_or(lines.len(), |i| start + 1 + i);
    let key_of = |l: &str| l.split_once('=').map(|(k, _)| k.trim().to_string());
    let newline = if current.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    if let Some(i) = (start + 1..end).find(|&i| key_of(lines[i]).as_deref() == Some("env_vars")) {
        let value = lines[i].split_once('=').map(|(_, v)| v.trim()).unwrap_or("");
        // Only a list that opens and closes on this line, with plain strings.
        let inner = value.strip_prefix('[')?.strip_suffix(']')?;
        let mut names: Vec<String> = Vec::new();
        for item in inner.split(',').map(str::trim).filter(|x| !x.is_empty()) {
            let name = item.strip_prefix('"').and_then(|x| x.strip_suffix('"')).or_else(|| item.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')))?;
            names.push(name.to_string());
        }
        let missing: Vec<&str> = forward.iter().copied().filter(|f| !names.iter().any(|n| n == f)).collect();
        if missing.is_empty() {
            return None;
        }
        let all: Vec<&str> = names.iter().map(String::as_str).chain(missing).collect();
        let end_of_line = if lines[i].ends_with("\r\n") { "\r\n" } else if lines[i].ends_with('\n') { "\n" } else { "" };
        let indent = &lines[i][..lines[i].len() - lines[i].trim_start().len()];
        out[i] = format!("{indent}env_vars = {}{end_of_line}", toml_list(&all));
    } else {
        // After the table's last line with content (not after the blank lines or comments before the next
        // one); that is also the end of a value spread over several lines, like `args = [\n"mcp"\n]`.
        let last = (start + 1..end).rev().find(|&i| !lines[i].trim().is_empty() && !lines[i].trim_start().starts_with('#')).unwrap_or(start);
        if !out[last].ends_with('\n') {
            out[last].push_str(newline);
        }
        out.insert(last + 1, format!("env_vars = {}{newline}", toml_list(forward)));
    }
    Some(out.concat())
}

/// Whether a `config.toml` already defines the `omoikane` MCP server: the table
/// `[mcp_servers.omoikane]` (or a subtable of it), the key `omoikane` inside `[mcp_servers]`, or the dotted
/// key `mcp_servers.omoikane` before any table. A key named `omoikane` in any other table isn't it.
fn toml_has_server(toml: &str) -> bool {
    // The name with its optional quotes, as TOML allows (`"omoikane"`, `'omoikane'`).
    let is_name = |k: &str| matches!(k.trim(), "omoikane" | "\"omoikane\"" | "'omoikane'");
    let key_of = |line: &str| line.split_once('=').map(|(k, _)| k.trim().to_string());
    let mut table: Option<String> = None;
    for line in toml.lines() {
        let t = line.trim();
        if t.starts_with('#') || t.is_empty() {
            continue;
        }
        if let Some(h) = t.strip_prefix('[') {
            let h = h.trim_start_matches('[');
            let name = h.split(']').next().unwrap_or("").trim();
            let parts: Vec<&str> = name.split('.').map(str::trim).collect();
            if parts.len() >= 2 && parts[0] == "mcp_servers" && is_name(parts[1]) {
                return true;
            }
            table = Some(parts.join("."));
            continue;
        }
        let Some(key) = key_of(t) else { continue };
        let parts: Vec<&str> = key.split('.').map(str::trim).collect();
        let found = match table.as_deref() {
            // Before any table: `mcp_servers.omoikane = {…}` or `mcp_servers.omoikane.command = …`.
            None => parts.len() >= 2 && parts[0] == "mcp_servers" && is_name(parts[1]),
            Some("mcp_servers") => is_name(parts[0]),
            Some(_) => false,
        };
        if found {
            return true;
        }
    }
    false
}

/// The `config.toml` with the `command` of `[mcp_servers.omoikane]` pointing to `omoi`, if the one
/// there is a path that no longer exists. Only that line changes; the rest of the file stays as it is.
fn repair_toml_command(current: &str, omoi: &str) -> Option<String> {
    let mut inside = false;
    let mut changed = false;
    let mut out = String::with_capacity(current.len());
    for line in current.split_inclusive('\n') {
        let t = line.trim();
        if t.starts_with('[') {
            inside = t == "[mcp_servers.omoikane]";
        } else if inside
            && !changed
            && let Some(value) = t.strip_prefix("command").map(str::trim_start).and_then(|r| r.strip_prefix('='))
        {
            let value = value.trim();
            let path = if let Some(x) = value.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
                Some(x.replace("\\\\", "\\").replace("\\\"", "\""))
            } else {
                value.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')).map(str::to_string)
            };
            if path.as_deref().is_some_and(missing_path) {
                let end = if line.ends_with("\r\n") { "\r\n" } else if line.ends_with('\n') { "\n" } else { "" };
                out.push_str(&format!("command = {}{end}", toml_string(omoi)));
                changed = true;
                continue;
            }
        }
        out.push_str(line);
    }
    changed.then_some(out)
}

/// Puts Omoikane's MCP server in `servers` if it isn't there, or if the one there points to an
/// `omoi` that no longer exists (moved, reinstalled elsewhere): that one can't start, and leaving it
/// would leave the agent without memory while `setup` says all is well. One that works is left as it is.
fn put_server(servers: &mut serde_json::Map<String, Value>, entry: Value) -> bool {
    if servers.get("omoikane").is_some_and(|cur| !missing_binary(cur)) {
        return false;
    }
    servers.insert("omoikane".into(), entry);
    true
}

/// Whether an MCP entry (`"command": "…"` or `"command": ["…", "mcp"]`) runs a path that isn't there.
fn missing_binary(entry: &Value) -> bool {
    let c = &entry["command"];
    c.as_str().or_else(|| c.get(0).and_then(Value::as_str)).is_some_and(missing_path)
}

/// A command written as a path (not a bare name looked up in the PATH) whose file doesn't exist.
fn missing_path(command: &str) -> bool {
    (command.contains('/') || command.contains('\\')) && !Path::new(command).exists()
}

/// Registers the MCP server as `entry` under `root` (`mcpServers`, `mcp`, `amp.mcpServers`…).
fn mcp_in(v: &mut Vec<FileChange>, file: PathBuf, root: &str, entry: Value) -> Result<()> {
    let root = root.to_string();
    if let Some(c) = json_change(file, tr!("MCP server", "servidor MCP"), &move |j| {
        let servers = object_at(j, &root)?;
        Ok(put_server(servers, entry.clone()))
    })? {
        v.push(c);
    }
    Ok(())
}

fn instructions_in(v: &mut Vec<FileChange>, file: PathBuf) -> Result<()> {
    if let Some(c) = with_instructions(&file)? {
        v.push(FileChange { file, what: tr!("instructions", "instrucciones"), content: c, delete: false });
    }
    Ok(())
}

/// The name of the command that opens the web view. Up to 0.9 it was `/omoikane`, which sounded like
/// «Omoikane, note this down»: since 0.15 that name is the command that saves.
pub const WEB_COMMAND: &str = "omoikane-web";
/// The command that makes the agent save what it learned in the session.
pub const SAVE_COMMAND: &str = "omoikane";

/// What the `/omoikane-web` command does: in these agents a command is a text for the model, so it
/// asks it to start the web view with its terminal.
fn web_command_text(omoi: &str) -> String {
    let o = if omoi.contains(' ') { format!("\"{omoi}\"") } else { omoi.to_string() };
    format!(
        "Open the Omoikane memory view in the browser: run `{o} serve --open` in the background with your shell tool. It keeps serving while the session lasts, so don't wait for it to finish; if a server is already running, it just opens the browser. Then tell the user the view is at http://127.0.0.1:7438/ (all their memories: search, filters, history, pin, move, forget)."
    )
}

const WEB_COMMAND_DESCRIPTION: &str = "Open the Omoikane memory view in the browser";

/// What the `/omoikane` command does. Whatever the user writes after it reaches the model with the text
/// (agents append it at the end when the command doesn't place it), so `$ARGUMENTS` isn't needed.
/// It's the same text the Claude Code mod sends (`hooks/omoikane.ts`).
pub const SAVE_COMMAND_TEXT: &str = "Save to Omoikane now, with its `remember` and `update` tools. If the user wrote something after the command, that is what to save: one memory, in their words. Otherwise go over this session and save what is worth knowing next time and is not saved yet: decisions and their reasons (kind decision), non-obvious traps with the files they affect (gotcha), how the user wants things done (preference), steps they repeat (procedure), and how something works (fact); a decision that is the user's to make and still unanswered goes as kind decision with the tag `open` (the question, the options, what you assumed meanwhile), plus the tag `blocking` if the work can't go on without the answer; a trap of the stack itself that would help any project of the same trade (android, web, wordpress…), with nothing of this project or its client in it, goes with `trade` instead of in the project. `search` first, and `update` a memory instead of saving a near copy. Then update the project's memory tagged `status` (or save one) with where the work was left: what is done and what is next. Write each memory in the language the user writes to you in. Finish with one short line per memory saved or updated, or say that nothing new was worth saving.";

const SAVE_COMMAND_DESCRIPTION: &str = "Save to Omoikane what this session learned (or what you write after it)";

/// The format each agent's commands are written in: Markdown (with `description` at the top, if supported)
/// or Gemini's and Qwen's TOML.
enum Format {
    Md(bool),
    Toml,
}

fn command_file(fmt: &Format, description: &str, body: &str) -> String {
    match fmt {
        Format::Md(true) => format!("---\ndescription: {description}\n---\n\n{body}\n"),
        Format::Md(false) => format!("{body}\n"),
        Format::Toml => format!("description = {}\nprompt = {}\n", toml_string(description), toml_string(body)),
    }
}

/// The two commands in `folder`, if they don't exist yet: `/omoikane` saves and `/omoikane-web` opens the web
/// view. A `/omoikane` from before 0.15, which opened the web view and was written by Omoikane, is replaced
/// by the one that saves; one the user wrote isn't touched.
fn commands_in(v: &mut Vec<FileChange>, folder: PathBuf, fmt: Format, omoi: &str) {
    let ext = if matches!(fmt, Format::Toml) { "toml" } else { "md" };
    let web = command_file(&fmt, WEB_COMMAND_DESCRIPTION, &web_command_text(omoi));
    own_file(v, folder.join(format!("{WEB_COMMAND}.{ext}")), tr!("/omoikane-web command (opens the web view)", "orden /omoikane-web (abre la vista web)"), web);
    let file = folder.join(format!("{SAVE_COMMAND}.{ext}"));
    let save = command_file(&fmt, SAVE_COMMAND_DESCRIPTION, SAVE_COMMAND_TEXT);
    if std::fs::read_to_string(&file).is_ok_and(|t| t.contains(WEB_COMMAND_DESCRIPTION)) {
        let what = tr!("/omoikane command: now it saves (it used to open the web view)", "orden /omoikane: ahora guarda (antes abría la vista web)");
        v.push(FileChange { file, what, content: save, delete: false });
    } else {
        own_file(v, file, tr!("/omoikane command (saves what the session learned)", "orden /omoikane (guarda lo aprendido en la sesión)"), save);
    }
}

/// A whole file that belongs only to Omoikane (if it doesn't exist yet).
fn own_file(v: &mut Vec<FileChange>, file: PathBuf, what: String, content: String) {
    if !file.exists() {
        v.push(FileChange { file, what, content, delete: false });
    }
}

/// The Windows configuration folder (`%APPDATA%`), or `~/.config` on the others.
fn system_config_dir(h: &Path) -> PathBuf {
    if cfg!(windows)
        && let Some(a) = from_env_var("APPDATA")
    {
        return a;
    }
    h.join(".config")
}

fn toml_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Where the OpenCode plugin leaves a session's conversation for `omoi recall --session-end`: a folder
/// of the user's own under Omoikane's (not the shared temporary folder), or `None` without one.
fn opencode_transcripts() -> Option<PathBuf> {
    crate::environment::home().map(|h| h.join("opencode-transcripts"))
}

/// OpenCode plugin: with each prompt, `omoi recall` with the user's text; whatever it returns goes
/// into that turn's system prompt (`experimental.chat.system.transform`). Tested with
/// OpenCode 1.19.5: adding it as a new part of the message makes the server fail (its part ids
/// have their own format) and changing the text in `chat.message` no longer reaches the model.
fn opencode_plugin(omoi: &str) -> String {
    let js = |s: &str| serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into());
    let folder = opencode_transcripts().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    let (omoi, folder) = (js(omoi), js(&folder));
    format!(
        r#"// Omoikane: automatic recall in OpenCode. Created by `omoi setup opencode`; delete it to remove it.
import {{ chmod, mkdir, mkdtemp, rm, writeFile }} from "node:fs/promises"
import {{ tmpdir }} from "node:os"
import {{ join }} from "node:path"

const OMOI = {omoi}
// The user's own folder for the conversation while `omoi` reads it (private, 0700); without it, a
// private folder of the system's temporary one.
const TRANSCRIPTS = {folder}
const pending = new Map()

// 7.5: when the session goes idle (at most once every 10 min) and when it is compacted, the conversation
// goes to `omoi recall --session-end` as neutral JSONL ({{role, text}}), to set aside what is worth it.
// The file is only readable by the user (0600) and is deleted as soon as `omoi` returns, also on error.
const setAside = new Map()
async function setAsideSession($, client, directory, id) {{
  let folder, file
  try {{
    const r = await client.session.messages({{ path: {{ id }} }})
    const messages = Array.isArray(r) ? r : (r?.data ?? [])
    const lines = messages.map((m) => JSON.stringify({{
      role: m.info?.role,
      text: (m.parts ?? []).filter((p) => p.type === "text" && !p.synthetic).map((p) => p.text).join("\n"),
    }}))
    if (TRANSCRIPTS) {{
      await mkdir(TRANSCRIPTS, {{ recursive: true, mode: 0o700 }})
      await chmod(TRANSCRIPTS, 0o700).catch(() => {{}})
      folder = TRANSCRIPTS
    }} else {{
      folder = await mkdtemp(join(tmpdir(), "omoikane-opencode-"))
    }}
    file = join(folder, `${{String(id).replace(/[^A-Za-z0-9_-]/g, "_")}}-${{crypto.randomUUID()}}.jsonl`)
    await writeFile(file, lines.join("\n"), {{ mode: 0o600, flag: "wx" }})
    const event = JSON.stringify({{ session_id: id, cwd: directory, transcript_path: file }})
    await $`${{OMOI}} recall --session-end < ${{new Response(event)}}`.quiet().nothrow()
  }} catch {{
    // The worst case is setting nothing aside this time.
  }} finally {{
    if (file) await rm(file, {{ force: true }}).catch(() => {{}})
    if (folder && folder !== TRANSCRIPTS) await rm(folder, {{ recursive: true, force: true }}).catch(() => {{}})
  }}
}}

export const Omoikane = async ({{ $, client, directory }}) => ({{
  event: async ({{ event }}) => {{
    const id = event?.properties?.sessionID ?? event?.properties?.info?.id
    if (!id) return
    const now = Date.now()
    if (event.type === "session.compacted" || (event.type === "session.idle" && now - (setAside.get(id) ?? 0) > 10 * 60 * 1000)) {{
      setAside.set(id, now)
      await setAsideSession($, client, directory, id)
    }}
  }},
  "chat.message": async (input, output) => {{
    const prompt = output.parts.filter((p) => p.type === "text" && !p.synthetic).map((p) => p.text).join(" ")
    if (!prompt.trim()) return
    const event = JSON.stringify({{ session_id: input.sessionID, cwd: directory, prompt }})
    try {{
      const out = await $`${{OMOI}} recall < ${{new Response(event)}}`.quiet().nothrow().text()
      const context = out.trim() ? JSON.parse(out)?.hookSpecificOutput?.additionalContext : undefined
      if (context) pending.set(input.sessionID, context)
      else pending.delete(input.sessionID)
    }} catch {{
      // A recall that fails must not get in the way of the message.
    }}
  }},
  "experimental.chat.system.transform": async (input, output) => {{
    const context = input.sessionID && pending.get(input.sessionID)
    // It holds for every request of the turn (OpenCode also asks for the session title, and the
    // rounds with tools); the next message replaces it.
    // It is appended to the last block: with some providers, a system block added separately didn't
    // reach the model.
    if (context && output.system.length) output.system[output.system.length - 1] += "\n\n" + context
    else if (context) output.system.push(context)
  }},
}})
"#
    )
}

/// Writes the changes, with a copy of the original the first time.
pub fn apply(changes: &[FileChange]) -> Result<()> {
    for c in changes {
        if c.delete {
            std::fs::remove_file(&c.file).with_context(|| format!("{}", c.file.display()))?;
            continue;
        }
        if let Some(d) = c.file.parent() {
            std::fs::create_dir_all(d)?;
        }
        if c.file.exists() {
            let backup = c.file.with_file_name(format!("{}.antes-de-omoikane", c.file.file_name().unwrap_or_default().to_string_lossy()));
            if !backup.exists() {
                std::fs::copy(&c.file, &backup)?;
            }
        }
        std::fs::write(&c.file, &c.content).with_context(|| format!("{}", c.file.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1.21: the binary is always quoted for the shell that runs it, not only when it has spaces.
    #[test]
    fn command_prefix_per_shell() {
        if cfg!(windows) {
            assert_eq!(command_prefix("C:/x/omoi.exe", Shell::Powershell), "& 'C:/x/omoi.exe'");
            assert_eq!(command_prefix("C:/Mis cosas/omoi.exe", Shell::Powershell), "& 'C:/Mis cosas/omoi.exe'");
            assert_eq!(command_prefix("C:/O'Brien/omoi.exe", Shell::Powershell), "& 'C:/O''Brien/omoi.exe'");
            assert_eq!(command_prefix("C:/x/omoi.exe", Shell::Unknown), "C:/x/omoi.exe");
            assert_eq!(command_prefix("C:/Mis cosas/omoi.exe", Shell::Unknown), "\"C:/Mis cosas/omoi.exe\"");
            assert_eq!(command_prefix("C:/a$b/omoi.exe", Shell::Unknown), "\"C:/a$b/omoi.exe\"");
        } else {
            for shell in [Shell::Powershell, Shell::Unknown] {
                assert_eq!(command_prefix("/usr/bin/omoi", shell), "'/usr/bin/omoi'");
                assert_eq!(command_prefix("/home/a b/$x/omoi", shell), "'/home/a b/$x/omoi'");
                assert_eq!(command_prefix("/home/o'b/omoi", shell), "'/home/o'\\''b/omoi'");
            }
        }
        assert_eq!(powershell_prefix("C:/x/omoi.exe"), "& 'C:/x/omoi.exe'");
        assert_eq!(sh_quote("C:/x/omoi.exe"), "'C:/x/omoi.exe'");
        // What it writes is recognised as Omoikane's hook again.
        for shell in [Shell::Powershell, Shell::Unknown] {
            assert!(runs_omoi_recall(&format!("{} recall --session-end", command_prefix("C:/Mis cosas/omoi.exe", shell))));
        }
    }

    /// 1.21 (Codex 19): only a command hook whose program is `omoi` and whose first argument is
    /// `recall` counts as installed; another entry that merely mentions both words doesn't.
    #[test]
    fn a_decoy_hook_does_not_count_as_installed() {
        for ok in ["omoi recall", "C:/x/omoi.exe recall --session-start", "\"C:/Mis cosas/omoi.exe\" recall", "& 'C:/a b/omoi.exe' recall --format gemini", "'/usr/bin/omoi' recall", "/usr/bin/omoi recall"] {
            assert!(runs_omoi_recall(ok), "{ok}");
        }
        for bad in ["echo omoi recall", "notify-send 'recall omoi'", "omoikane recall", "omoi search recall", "\"omoi recall", "/opt/omoi-helper recall"] {
            assert!(!runs_omoi_recall(bad), "{bad}");
        }
        let mut root = json!({ "hooks": { "UserPromptSubmit": [
            { "matcher": "omoi recall", "hooks": [{ "type": "command", "command": "echo hi" }] },
            { "hooks": [{ "type": "command", "command": "logger 'omoi did a recall'" }] },
            { "hooks": [{ "type": "prompt", "command": "omoi recall" }] },
        ]}});
        assert!(claude_style_hook(&mut root, "UserPromptSubmit", None, "omoi recall").unwrap(), "the decoys don't stop it");
        assert!(!claude_style_hook(&mut root, "UserPromptSubmit", None, "omoi recall").unwrap(), "once added, it isn't repeated");
        assert_eq!(root["hooks"]["UserPromptSubmit"].as_array().unwrap().len(), 4);
    }

    /// 1.21 (Codex 15): only `[mcp_servers.omoikane]`, `omoikane = ...` inside `[mcp_servers]` or the
    /// dotted key before any table count; an `omoikane` key in another table doesn't.
    #[test]
    fn the_toml_server_is_looked_for_in_its_table() {
        for yes in [
            "[mcp_servers.omoikane]\ncommand = \"omoi\"\n",
            "[mcp_servers.\"omoikane\"]\ncommand = \"omoi\"\n",
            "[mcp_servers.omoikane.env]\nX = \"1\"\n",
            "[mcp_servers]\nomoikane = { command = \"omoi\", args = [\"mcp\"] }\n",
            "[mcp_servers]\n  omoikane={ command = \"omoi\" }\n",
            "mcp_servers.omoikane = { command = \"omoi\" }\n[other]\n",
        ] {
            assert!(toml_has_server(yes), "{yes}");
        }
        for no in [
            "[other]\nomoikane = \"x\"\n",
            "[mcp_servers.other]\nomoikane = true\n",
            "[profiles.omoikane]\nmodel = \"o3\"\n",
            "# [mcp_servers.omoikane]\nomoikane_x = 1\n",
            "[mcp_servers]\nomoikane_old = { command = \"x\" }\n",
            "[[mcp_servers_list]]\nomoikane = 1\n",
        ] {
            assert!(!toml_has_server(no), "{no}");
        }
        let t = crate::common::TempDir::new("agents-toml-decoy");
        let f = t.join("config.toml");
        std::fs::write(&f, "[other]\nomoikane = \"x\"\n").unwrap();
        let mut v = Vec::new();
        mcp_toml(&mut v, f, "omoi", &[]).unwrap();
        assert_eq!(v.len(), 1);
        assert!(v[0].content.contains("[mcp_servers.omoikane]"), "{}", v[0].content);
    }

    /// 1.21 (N01, Codex 12): the OpenCode plugin no longer writes the conversation to the shared
    /// temporary folder; it uses a private file and deletes it once `omoi` returns, also when running it
    /// fails. Run with Node when it is there (the plugin only uses `node:` modules, which Bun also has).
    #[test]
    fn the_opencode_plugin_deletes_the_conversation() {
        let plugin = opencode_plugin("omoi");
        assert!(!plugin.contains("TMPDIR") && !plugin.contains("process.env.TEMP") && !plugin.contains("\"/tmp\""));
        assert!(plugin.contains("mode: 0o600") && plugin.contains("finally"));
        assert!(plugin.starts_with("// Omoikane: automatic recall in OpenCode"), "setup still recognises and updates it");
        if std::process::Command::new("node").arg("--version").output().is_err() {
            eprintln!("node isn't installed: the plugin isn't run");
            return;
        }
        let t = crate::common::TempDir::new("agents-opencode");
        let folder = t.join("transcripts");
        let baked = serde_json::to_string(&opencode_transcripts().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()).unwrap();
        let plugin = plugin.replacen(&format!("const TRANSCRIPTS = {baked}"), &format!("const TRANSCRIPTS = {}", serde_json::to_string(&folder.to_string_lossy()).unwrap()), 1);
        std::fs::write(t.join("plugin.mjs"), plugin).unwrap();
        // A fake `$` that, when `omoi` runs, records what the file held and its mode; the second time it fails.
        let driver = r#"
import { Omoikane } from "./plugin.mjs"
import { readFileSync, statSync, existsSync, readdirSync } from "node:fs"
const seen = []
let calls = 0
const $ = (strings, ...values) => ({
  quiet() { return this },
  async nothrow() {
    calls++
    const e = JSON.parse(await values[1].text())
    seen.push({ text: readFileSync(e.transcript_path, "utf8"), mode: statSync(e.transcript_path).mode & 0o777, path: e.transcript_path })
    if (calls === 2) throw new Error("omoi failed")
  },
})
const client = { session: { messages: async () => [{ info: { role: "user" }, parts: [{ type: "text", text: "secret" }] }] } }
const p = await Omoikane({ $, client, directory: "/x" })
await p.event({ event: { type: "session.compacted", properties: { sessionID: "ses/../1" } } })
await p.event({ event: { type: "session.compacted", properties: { sessionID: "ses2" } } })
console.log(JSON.stringify({ seen, left: readdirSync(process.argv[2]), gone: seen.every((s) => !existsSync(s.path)) }))
"#;
        std::fs::write(t.join("driver.mjs"), driver).unwrap();
        let o = std::process::Command::new("node").arg(t.join("driver.mjs")).arg(&folder).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let r: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(r["seen"].as_array().unwrap().len(), 2, "{r}");
        assert!(r["seen"][0]["text"].as_str().unwrap().contains("secret"));
        assert!(r["seen"][0]["path"].as_str().unwrap().starts_with(&*folder.to_string_lossy()), "{r}");
        if cfg!(unix) {
            assert_eq!(r["seen"][0]["mode"], 0o600);
        }
        assert_eq!(r["gone"], true, "{r}");
        assert_eq!(r["left"], json!([]), "nothing is left, also after a failure");
    }

    /// 1.21 (Codex hook test): Codex's MCP server entry names Omoikane's variables in `env_vars`, also
    /// in a `config.toml` an earlier version wrote, without touching the rest of the file; a one-line list
    /// of the user's is completed, and what can't be edited safely is left alone.
    #[test]
    fn codex_mcp_server_forwards_omoikane_variables() {
        let fwd = &["OMOIKANE_HOME", "OMOIKANE_DB"];
        // What 1.20 wrote, with the user's server after it.
        let old = "model = \"o3\"\n\n[mcp_servers.omoikane]\ncommand = \"omoi\"\nargs = [\"mcp\"]\n\n[mcp_servers.other]\ncommand = \"x\"\n";
        let new = with_toml_env_vars(old, fwd).expect("added");
        assert_eq!(new, old.replace("args = [\"mcp\"]\n", "args = [\"mcp\"]\nenv_vars = [\"OMOIKANE_HOME\", \"OMOIKANE_DB\"]\n"));
        assert_eq!(with_toml_env_vars(&new, fwd), None, "once is enough");
        assert!(toml_has_server(&new));
        // CRLF, the table at the end of the file with no final newline, and a value over several lines.
        let crlf = "[mcp_servers.omoikane]\r\ncommand = \"omoi\"\r\nargs = [\r\n  \"mcp\",\r\n]";
        assert_eq!(with_toml_env_vars(crlf, fwd).unwrap(), format!("{crlf}\r\nenv_vars = [\"OMOIKANE_HOME\", \"OMOIKANE_DB\"]\r\n"));
        // Before a subtable of its own, not inside it.
        let sub = "[mcp_servers.omoikane]\ncommand = \"omoi\"\n# a comment\n\n[mcp_servers.omoikane.env]\nX = \"1\"\n";
        assert_eq!(with_toml_env_vars(sub, fwd).unwrap(), sub.replace("command = \"omoi\"\n", "command = \"omoi\"\nenv_vars = [\"OMOIKANE_HOME\", \"OMOIKANE_DB\"]\n"));
        // The user's own list is completed, keeping their names.
        let own = "[mcp_servers.omoikane]\ncommand = \"omoi\"\n  env_vars = ['MY_VAR', \"OMOIKANE_DB\"]\n";
        assert_eq!(with_toml_env_vars(own, fwd).unwrap(), "[mcp_servers.omoikane]\ncommand = \"omoi\"\n  env_vars = [\"MY_VAR\", \"OMOIKANE_DB\", \"OMOIKANE_HOME\"]\n");
        // Left alone: a list over several lines, one with tables (`{ name, source }`), an inline server.
        for keep in [
            "[mcp_servers.omoikane]\ncommand = \"omoi\"\nenv_vars = [\n  \"A\",\n]\n",
            "[mcp_servers.omoikane]\ncommand = \"omoi\"\nenv_vars = [{ name = \"A\", source = \"local\" }]\n",
            "[mcp_servers]\nomoikane = { command = \"omoi\", args = [\"mcp\"] }\n",
        ] {
            assert_eq!(with_toml_env_vars(keep, fwd), None, "{keep}");
        }
        assert_eq!(with_toml_env_vars(old, &[]), None, "Grok: nothing to forward");
        // Through `mcp_toml`: a new file gets it, Grok's doesn't.
        let t = crate::common::TempDir::new("agents-toml-env");
        let mut v = Vec::new();
        mcp_toml(&mut v, t.join("codex.toml"), "omoi", fwd).unwrap();
        mcp_toml(&mut v, t.join("grok.toml"), "omoi", &[]).unwrap();
        assert!(v[0].content.ends_with("args = [\"mcp\"]\nenv_vars = [\"OMOIKANE_HOME\", \"OMOIKANE_DB\"]\n"), "{}", v[0].content);
        assert!(!v[1].content.contains("env_vars"), "{}", v[1].content);
        // A moved `omoi` and the missing list are fixed in the same change.
        let gone = "[mcp_servers.omoikane]\ncommand = \"C:/no-existe/omoi.exe\"\nargs = [\"mcp\"]\n";
        std::fs::write(t.join("both.toml"), gone).unwrap();
        let mut v = Vec::new();
        mcp_toml(&mut v, t.join("both.toml"), "D:/new/omoi.exe", fwd).unwrap();
        assert_eq!(v.len(), 1);
        assert!(v[0].content.contains("command = \"D:/new/omoi.exe\"") && v[0].content.contains("env_vars = ["), "{}", v[0].content);
        // What is forwarded: where the database is, never the sync secrets.
        let all = crate::environment::FORWARDED_VARS;
        assert!(all.contains(&"OMOIKANE_DB") && all.contains(&"OMOIKANE_HOME") && all.contains(&"OMOIKANE_MODELS"));
        assert!(!all.iter().any(|v| v.contains("SYNC_CODE") || v.contains("SYNC_URL") || v.contains("TOKEN")));
    }

    /// 1.20.6: an MCP entry whose `omoi` was moved is repaired; one that works, or a bare name
    /// looked up in the PATH, is left alone, and so is the rest of the user's file.
    #[test]
    fn a_server_pointing_to_a_missing_omoi_is_repaired() {
        let gone = "C:/no-existe/omoi-viejo/omoi.exe";
        let toml = format!("model = \"o3\"\r\n\r\n[mcp_servers.omoikane]\r\ncommand = \"{gone}\"\r\nargs = [\"mcp\"]\r\n\r\n[mcp_servers.otro]\r\ncommand = \"/no/existe/otro\"\r\n");
        let fixed = repair_toml_command(&toml, "D:/nuevo/omoi.exe").expect("repaired");
        assert_eq!(fixed, toml.replace(&format!("command = \"{gone}\""), "command = \"D:/nuevo/omoi.exe\""));
        assert!(fixed.contains("command = \"/no/existe/otro\""), "another server isn't touched");
        let here = std::env::current_exe().unwrap().to_string_lossy().replace('\\', "/");
        assert_eq!(repair_toml_command(&format!("[mcp_servers.omoikane]\ncommand = '{here}'\n"), "x"), None);
        assert_eq!(repair_toml_command("[mcp_servers.omoikane]\ncommand = \"omoi\"\n", "x"), None);

        let mut servers = serde_json::Map::new();
        servers.insert("omoikane".into(), json!({ "command": [gone, "mcp"] }));
        assert!(put_server(&mut servers, json!({ "command": "nuevo" })));
        assert_eq!(servers["omoikane"]["command"], "nuevo");
        servers.insert("omoikane".into(), json!({ "command": "omoi", "args": ["mcp", "--extra"] }));
        assert!(!put_server(&mut servers, json!({ "command": "nuevo" })), "a working one is the user's");
    }
}
