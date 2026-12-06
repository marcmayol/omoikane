# Agentes

[English](agents.md) · [Volver al README](../README.es.md)

## Claude Code

Con el plugin, Claude Code lo hace solo: recibe 9 herramientas (`remember`, `search`, `get`, `update`, `forget`, `history`, `context`, `recent`, `decisions`) y, en cada mensaje, se le inyectan las memorias que de verdad tienen que ver (o ninguna). El plugin es un mod de Claude Code: ejecuta el binario directamente, sin servidor MCP ni scripts de shell, igual en Windows, macOS y Linux. Cualquier otro cliente MCP puede usar `omoi mcp` directamente.

## Otros agentes

`omoi setup <agente>` registra el servidor MCP, el recall automático donde el agente lo permite y un párrafo en su fichero de instrucciones. Antes enseña lo que va a cambiar (`--dry-run` para solo mirar), guarda una copia de cada fichero que toca (`<fichero>.antes-de-omoikane`) y no hace nada dos veces.

| Agente | Herramientas (MCP) | Recall automático | Guarda al cerrar | Probado |
|---|---|---|---|---|
| Claude Code | sí (el plugin) | al empezar y en cada mensaje | sí | sí |
| OpenCode | sí | en cada mensaje (un plugin pequeño) | sí (el plugin) | sí, 1.19.5; el entorno de su servidor MCP, 1.14.41 |
| Codex CLI | sí | al empezar, en cada mensaje y antes de cada parche, con las memorias de los ficheros que cambia (aprueba los hooks una vez con `/hooks`) | sí | según su documentación; el entorno de su servidor MCP, probado |
| Gemini CLI | sí | al empezar y en cada mensaje | sí | según su documentación |
| Qwen Code | sí | al empezar y en cada mensaje | sí | según su documentación |
| Kiro | sí | al empezar y en cada mensaje | sí | según su documentación |
| Cursor | sí | solo al empezar (su hook del mensaje no deja añadir contexto) | sí | según su documentación |
| GitHub Copilot (CLI y VS Code) | sí | solo al empezar (su documentación dice que la salida del hook del mensaje se descarta) | sí | según su documentación |
| Antigravity CLI | sí | solo al empezar (no tiene evento de mensaje) | no (guarda las conversaciones en un formato binario sin documentar) | según su documentación |
| Grok Build | sí | no (sus hooks de inicio y de mensaje descartan lo que devuelven; las instrucciones le piden llamar a `context` al empezar) | sí | según su documentación |
| Windsurf / Devin Desktop, Kimi Code, Pi, Amp, Kilo Code | sí | no (sus hooks no pueden añadir contexto, o no está documentado) | no | según su documentación |

## Órdenes en cada agente

`omoi setup` añade también dos órdenes en los agentes que admiten órdenes de usuario: `/omoikane`, que hace guardar al agente, y `/omoikane-web`, que abre la vista web. Son Gemini CLI, Qwen Code, Codex (`/prompts:omoikane` y `/prompts:omoikane-web`), Cursor, OpenCode, Kiro, Windsurf, Pi, Kilo Code y Grok Build. En esos agentes una orden es un texto para el modelo, así que es el agente quien ejecuta `omoi serve --open` y puede pedir permiso antes. Una `/omoikane` de antes, que abría la vista web, pasa a ser la que guarda.

## Variables de entorno del servidor MCP

Los hooks se ejecutan con el entorno del agente, pero algunos agentes arrancan los servidores MCP con un entorno recortado. Si apuntas Omoikane a otra base con `OMOIKANE_DB` u `OMOIKANE_HOME` y el agente no las pasa, los hooks usan esa base y `remember` usa `~/.omoikane`. `omoi setup` se encarga de los agentes que se sabe que filtran. Solo escribe nombres de variables o referencias a ellas, nunca rutas, y nunca los secretos de la sincronización. Comprobado en diciembre de 2026:

| Agente | ¿Pasa `OMOIKANE_DB` / `OMOIKANE_HOME`? | Qué hace `omoi setup` | Cómo se comprobó |
|---|---|---|---|
| Codex CLI | no: solo una lista corta de variables del sistema | `env_vars` en `[mcp_servers.omoikane]` (1.21) | probado con Codex 0.174 |
| GitHub Copilot CLI | no: `PATH` y unas pocas variables del sistema ([documentación](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers)) | `"env": {"OMOIKANE_DB": "${OMOIKANE_DB:-}", …}` (1.22) | su documentación |
| Gemini CLI | sí, menos los nombres que parecen secretos (`OMOIKANE_AUTHOR`, por `AUTH`); en GitHub Actions, solo las permitidas | las añade a `security.environmentVariableRedaction.allowed` (1.22) | su código ([`environmentSanitization.ts`](https://github.com/google-gemini/gemini-cli/blob/8ba1fdb293b6647f5f66a0a2fe91cb590d16b6f6/packages/core/src/services/environmentSanitization.ts)) |
| OpenCode | sí | nada | probado con OpenCode 1.14.41 (`opencode mcp list` con un `XDG_CONFIG_HOME` temporal y un servidor de prueba que escribe su entorno en un fichero) |
| Qwen Code | sí (solo quita sus propios tokens) | nada | su código ([`mcp-client.ts`](https://github.com/QwenLM/qwen-code/blob/4a8f0abbf890c45d9d4d7a4093ddb4ef2da0e31c/packages/core/src/tools/mcp-client.ts#L2836-L2858)) |
| Kimi Code | sí | nada | su código ([`client-stdio.ts`](https://github.com/MoonshotAI/kimi-code/blob/c2dcfe7280189f02561ee1f488958d3681ec792c/packages/agent-core-v2/src/mcpCore/client-stdio.ts#L400-L412)) |
| Pi | sí | nada | su código ([`stdio.ts`](https://github.com/earendil-works/pi/blob/2989ae11897a5071c915e56f7ba0d2bbff36be50/packages/mcp/src/transports/stdio.ts#L100)) |
| Kilo Code | sí (solo quita sus propias variables) | nada | su código ([`mcp/index.ts`](https://github.com/Kilo-Org/kilocode/blob/3865681e8c84c2b985ebcfb0edbd7e4600a64428/packages/opencode/src/mcp/index.ts#L455-L466)) |
| Grok Build | sí | nada | su código ([`servers.rs`](https://github.com/xai-org/grok-build/blob/2bdd1d6a6369de0e8c68132ea4539e9abd9e14a8/crates/codegen/xai-grok-mcp/src/servers.rs#L4771-L4778)) |
| Cursor | sin comprobar: no está documentado; hay usuarios que cuentan que la CLI no pasa las variables de la terminal y que no expande `${env:NOMBRE}` | nada (una referencia que la CLI no expande llegaría como texto) | [documentación](https://docs.grok.com/build/agents-window/mcp), [foro](https://forum.cursor.com/t/cursor-cli-mcp-error-problem/154877) |
| Kiro | sin comprobar: no está documentado, y se cuenta que arranca los servidores con un entorno mínimo; solo expande `${NOMBRE}` con los nombres aprobados en su configuración | nada | [documentación](https://kiro.dev/docs/mcp/configuration/), [issue](https://github.com/kirodotdev/Kiro/issues/10118) |
| Windsurf / Devin Desktop | sin comprobar: no está documentado | nada | [documentación](https://docs.devin.ai/cli/extensibility/mcp/configuration.md) |
| Antigravity | sin comprobar: no está documentado, y no expande referencias en `env` | nada | [documentación](https://antigravity.google/docs/mcp), [issue](https://github.com/google-antigravity/antigravity-cli/issues/233) |
| Amp | sin comprobar: la documentación de sus runners da a entender que las pasa | nada | [documentación](https://ampcode.com/docs/cli/runners) |

Una configuración que ya existía recibe estos cambios con `omoi setup <agente>` o al instalarse la versión nueva. Con los agentes «sin comprobar», si usas `OMOIKANE_DB` u `OMOIKANE_HOME`, comprueba que `remember` escribe en la base que esperas (`omoi doctor` desde la terminal del agente dice qué base usan los hooks). Si el agente pasa una referencia sin expandir (`${OMOIKANE_DB}`), `omoi` toma la variable como no puesta.
