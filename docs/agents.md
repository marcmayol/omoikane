# Agents

[Español](agents.es.md) · [Back to the README](../README.md)

## Claude Code

Once the plugin is in, Claude Code does it by itself: it gets 9 tools (`remember`, `search`, `get`, `update`, `forget`, `history`, `context`, `recent`, `decisions`), and on every prompt the memories that really relate to it are injected automatically (or nothing). The plugin is a Claude Code mod: it runs the binary directly, with no MCP server and no shell scripts, the same on Windows, macOS and Linux. Any other MCP client can use `omoi mcp` directly.

## Other agents

`omoi setup <agent>` registers the MCP server, the automatic recall where the agent allows it, and a short paragraph in its instructions file. It shows what it will change first (`--dry-run` to only look), keeps a copy of every file it touches (`<file>.antes-de-omoikane`) and does nothing twice.

| Agent | Tools (MCP) | Automatic recall | Saves at session end | Tested |
|---|---|---|---|---|
| Claude Code | yes (the plugin) | session start and every prompt | yes | yes |
| OpenCode | yes | every prompt (a small plugin) | yes (the plugin) | yes, 1.19.5; the environment of its MCP server, 1.14.41 |
| Codex CLI | yes | session start, every prompt and before each patch, with the memories of the files it changes (approve the hooks once with `/hooks`) | yes | from its docs; the environment of its MCP server, tested |
| Gemini CLI | yes | session start and every prompt | yes | from its docs |
| Qwen Code | yes | session start and every prompt | yes | from its docs |
| Kiro | yes | session start and every prompt | yes | from its docs |
| Cursor | yes | session start only (its prompt hook can't add context) | yes | from its docs |
| GitHub Copilot (CLI and VS Code) | yes | session start only (its docs say prompt-hook output is dropped) | yes | from its docs |
| Antigravity CLI | yes | session start only (no prompt event) | no (its conversations are in an undocumented binary format) | from its docs |
| Grok Build | yes | no (its session-start and prompt hooks discard what they return; the instructions ask it to call `context` at the start) | yes | from its docs |
| Windsurf / Devin Desktop, Kimi Code, Pi, Amp, Kilo Code | yes | no (their hooks can't add context, or it isn't documented) | no | from their docs |

## Commands in each agent

`omoi setup` also adds two commands in the agents that support user commands: `/omoikane`, which makes the agent save, and `/omoikane-web`, which opens the web view. Those are Gemini CLI, Qwen Code, Codex (`/prompts:omoikane` and `/prompts:omoikane-web`), Cursor, OpenCode, Kiro, Windsurf, Pi, Kilo Code and Grok Build. In those agents a command is a prompt, so the agent runs `omoi serve --open` itself and may ask before doing it. An older `/omoikane`, which opened the web view, becomes the one that saves.

## Environment variables of the MCP server

The hooks run with the agent's environment, but some agents start MCP servers with a reduced one. If you point Omoikane at another database with `OMOIKANE_DB` or `OMOIKANE_HOME` and the agent doesn't pass them on, the hooks use that database and `remember` uses `~/.omoikane`. `omoi setup` handles the agents known to filter. It writes only variable names or references, never paths, and never the sync secrets. Checked in December 2026:

| Agent | Passes `OMOIKANE_DB` / `OMOIKANE_HOME` on? | What `omoi setup` does | How it was checked |
|---|---|---|---|
| Codex CLI | no: only a short list of system variables | `env_vars` in `[mcp_servers.omoikane]` (1.21) | tested with Codex 0.174 |
| GitHub Copilot CLI | no: `PATH` and a few system variables ([docs](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers)) | `"env": {"OMOIKANE_DB": "${OMOIKANE_DB:-}", …}` (1.22) | its documentation |
| Gemini CLI | yes, except names that look secret (`OMOIKANE_AUTHOR`, because of `AUTH`), and on GitHub Actions only the allowed ones | adds them to `security.environmentVariableRedaction.allowed` (1.22) | its source code ([`environmentSanitization.ts`](https://github.com/google-gemini/gemini-cli/blob/8ba1fdb293b6647f5f66a0a2fe91cb590d16b6f6/packages/core/src/services/environmentSanitization.ts)) |
| OpenCode | yes | nothing | tested with OpenCode 1.14.41 (`opencode mcp list` with a temporary `XDG_CONFIG_HOME` and a test server that writes its environment to a file) |
| Qwen Code | yes (only its own tokens are removed) | nothing | its source code ([`mcp-client.ts`](https://github.com/QwenLM/qwen-code/blob/4a8f0abbf890c45d9d4d7a4093ddb4ef2da0e31c/packages/core/src/tools/mcp-client.ts#L2836-L2858)) |
| Kimi Code | yes | nothing | its source code ([`client-stdio.ts`](https://github.com/MoonshotAI/kimi-code/blob/c2dcfe7280189f02561ee1f488958d3681ec792c/packages/agent-core-v2/src/mcpCore/client-stdio.ts#L400-L412)) |
| Pi | yes | nothing | its source code ([`stdio.ts`](https://github.com/earendil-works/pi/blob/2989ae11897a5071c915e56f7ba0d2bbff36be50/packages/mcp/src/transports/stdio.ts#L100)) |
| Kilo Code | yes (only its own variables are removed) | nothing | its source code ([`mcp/index.ts`](https://github.com/Kilo-Org/kilocode/blob/3865681e8c84c2b985ebcfb0edbd7e4600a64428/packages/opencode/src/mcp/index.ts#L455-L466)) |
| Grok Build | yes | nothing | its source code ([`servers.rs`](https://github.com/xai-org/grok-build/blob/2bdd1d6a6369de0e8c68132ea4539e9abd9e14a8/crates/codegen/xai-grok-mcp/src/servers.rs#L4771-L4778)) |
| Cursor | not checked: not documented; users report that the CLI doesn't pass the shell's variables, and that the CLI doesn't expand `${env:NAME}` | nothing (a reference the CLI doesn't expand would arrive as text) | [docs](https://docs.grok.com/build/agents-window/mcp), [forum](https://forum.cursor.com/t/cursor-cli-mcp-error-problem/154877) |
| Kiro | not checked: not documented, and reported to start servers with a minimal environment; it only expands `${NAME}` for names approved in its settings | nothing | [docs](https://kiro.dev/docs/mcp/configuration/), [issue](https://github.com/kirodotdev/Kiro/issues/10118) |
| Windsurf / Devin Desktop | not checked: not documented | nothing | [docs](https://docs.devin.ai/cli/extensibility/mcp/configuration.md) |
| Antigravity | not checked: not documented, and it doesn't expand references in `env` | nothing | [docs](https://antigravity.google/docs/mcp), [issue](https://github.com/google-antigravity/antigravity-cli/issues/233) |
| Amp | not checked: its runner documentation implies it passes them on | nothing | [docs](https://ampcode.com/docs/cli/runners) |

An existing configuration gets these changes with `omoi setup <agent>` or when the new version installs. With the agents marked "not checked", if you use `OMOIKANE_DB` or `OMOIKANE_HOME`, check that `remember` writes to the database you expect (`omoi doctor` from the agent's terminal shows which database the hooks use). If the agent passes a reference without expanding it (`${OMOIKANE_DB}`), `omoi` treats the variable as not set.
