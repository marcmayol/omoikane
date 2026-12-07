<p align="center"><img src="assets/banner.png" alt="Omoikane" width="100%"></p>

# Omoikane

*Memoria eterna, viva y ultrarrápida.*

**Memoria local para agentes de programación. Un binario, un fichero SQLite, y el agente no tiene que acordarse de buscar.**

En los benchmarks públicos LongMemEval y LoCoMo empata con mnem y MemPalace o los supera, con el mismo modelo para todos ([las cifras](#medido)).

<p align="center"><img src="assets/demo.gif" alt="Omoikane recuerda una trampa guardada en una sesión nueva, y calla cuando nada tiene que ver" width="100%"></p>

[English](README.md)

> Omoikane (思兼, «el que reúne pensamientos») es el kami al que los demás dioses consultan cuando hay que decidir: recuerda todo lo que se sabe y lo junta. Eso es lo que hace este programa por un agente.

## Qué lo hace distinto

Tu agente aprende cosas en cada sesión: un bug que solo sale en Windows, por qué se eligieron ULID, que quieres los commits cortos y en inglés. Se cierra la sesión y se pierde todo. Omoikane lo guarda como memorias cortas y tipadas en un SQLite local, y hace lo demás solo.

- **Recuerda solo, y casi siempre calla.** Cuando lo que escribes tiene que ver con algo guardado, un hook le pasa al agente esa memoria en unos 35 ms (con una memoria grande, el modelo de significado la revisa en los pocos mensajes en que las palabras encontraron algo, y baja el ruido). Si no tiene que ver, no le pasa nada, y así fue en el 93 % de los mensajes reales. Cuando el agente abre un fichero por su cuenta, le llegan con él las trampas de ese fichero. Y al cerrar la sesión guarda lo que al agente se le olvidó.
- **Entiende lo que preguntas, aunque lo digas con otras palabras**, en 101 idiomas, con tildes o sin ellas. En el [benchmark público](https://github.com/marcmayol/omoikane-bench) (250 preguntas escritas a ciegas), la memoria buena sale la primera en el 89 % de las preguntas y en el 55 % de las paráfrasis; engram 3.6, en el 71 % y el 6 %.
- **Nada se pierde.** Sin duplicados, con historial y motivo, lo viejo marcado, los secretos tachados, una papelera desde la que todo vuelve y una copia de la base cada día. Cada memoria dice en qué se basa (lo dijiste tú, leído en el código, probado, documentación o solo deducido por un agente), y lo que solo dedujo un agente llega marcado. Si dos memorias se contradicen, la vieja espera hasta que digas cuál vale.
- **De ti solo a una empresa entera.** La misma memoria en todos tus equipos y con compañeros, por un repositorio git tuyo y cifrada. Los espacios separan las memorias de cada cliente, y los oficios llevan lo que enseña un stack (Android, web, WordPress…) a todos los proyectos de ese stack.
- **15 agentes, una sola memoria.** Claude Code, Codex, Gemini CLI, Cursor, Copilot, OpenCode y los demás; `omoi setup <agente>` deja cada uno listo. Dos están probados a mano, el resto según su documentación.
- **De memoria a skill del equipo.** `omoi skill` convierte una memoria en una skill del repositorio (`.agents/skills` y `.claude/skills`) que cargan todos los agentes, y avisa cuando se queda atrás de la memoria. En la vista web es un botón, **Hacer skill**.
- **Tu segundo cerebro.** `omoi brain` lo abre en el navegador: el grafo de todo con una memoria al lado para leerla, seguir sus `[[enlaces]]` y editarla, con su historial. Sin Obsidian ni otra herramienta.
- **Verla como un grafo.** La vista web dibuja toda la memoria en un mapa, como Obsidian: memorias, proyectos, oficios, etiquetas, ficheros y webs, filtrados por tipo o proyecto y hacia atrás en el tiempo. Los ficheros y las webs salen de lo que dice cada memoria; no los adivina ningún modelo.
- **Un binario y ningún servidor.** 10 herramientas MCP, SQLite dentro, ni Python, ni Node, ni Docker. Funciona sin internet, y en Windows igual que en Linux y macOS.

## Instalación

En Claude Code (2.1.310 o más nuevo), dos comandos y nada más:

```text
/plugin marketplace add marcmayol/drac-plugins
/plugin install omoikane@drac
```

La actualización automática viene apagada. `omoi setup claude` y los instaladores de una línea preguntan si la quieres (si no contestas, se queda apagada) y, si dices que sí, encienden también la del plugin; `omoi upgrade --on` la enciende cuando quieras. Para la del plugin, si solo has usado los dos comandos de arriba: `/plugin` → **Marketplaces** → **drac** → **Enable auto-update** (Claude Code la deja apagada en los marketplaces de terceros).

En la primera sesión el plugin descarga de las Releases de este repo el binario `omoi` de tu sistema (comprobando la firma Ed25519 de la Release y su SHA-256; si no cuadran, no instala nada) en `~/.omoikane/bin` y después, en segundo plano y una sola vez, el modelo de embeddings ligero (~150 MB); mientras llega, la búsqueda va por palabras. El de significado (EmbeddingGemma, ~450 MB) solo llega cuando la memoria pasa de 1.000 memorias: entonces Omoikane lo descarga solo y lo dice. `omoi model semantic --on` lo trae antes, `--off` nunca. Cuando el plugin se actualiza, baja el binario de su misma versión. Binarios compilados: Windows x64, Linux x64/ARM64 (glibc 2.35 o más nueva), macOS Apple Silicon e Intel; en cualquier otro, `cargo install omoikane` y el plugin usa el `omoi` del PATH (o pon `OMOIKANE_BIN`). Si prefieres no ejecutar un binario que no has compilado tú, haz lo mismo: `cargo install omoikane` lo compila desde el código publicado en crates.io.

Con [cargo-binstall](https://github.com/cargo-bins/cargo-binstall), `cargo binstall omoikane` deja en `~/.cargo/bin` el binario de la Release en unos segundos, sin compilar.

**Sin Claude Code**, o para usar `omoi` desde la terminal u otro cliente MCP, instala el binario con una línea:

**Windows** (PowerShell)
```powershell
irm https://raw.githubusercontent.com/marcmayol/omoikane/master/install.ps1 | iex
```

**Linux y macOS**
```sh
curl -fsSL https://raw.githubusercontent.com/marcmayol/omoikane/master/install.sh | sh
```

O `cargo install omoikane`. Los instaladores también añaden el plugin si Claude Code está instalado (`OMOIKANE_NO_SETUP=1` para no hacerlo, `OMOIKANE_NO_MODEL=1` para no bajar el modelo). Comprueban la firma Ed25519 de la Release con OpenSSL 3 o con Node, y no instalan si no tienen ninguno de los dos; `OMOIKANE_INSECURE_SKIP_SIGNATURE=1` instala igualmente solo con el checksum, y lo avisa.

## Estable desde la 1.0

Durante toda la 1.x, la base, la línea de sincronización y el formato de `omoi export` no cambian de forma que rompa nada: una 1.3 y una 1.0 sincronizan entre sí, y un equipo con la 1.0 guarda y vuelve a enviar lo que no entiende de una versión más nueva. Las herramientas MCP y sus parámetros tampoco se rompen; solo se añaden cosas. Si algún día hace falta romper algo, será la 2.0, con migración y aviso.

Versión 1.22.1, en crates.io y en las Releases, con integración continua en Windows, Linux y macOS. Se usa a diario en Windows, Linux y macOS (Apple Silicon). Cómo funciona está en [docs/](docs/), lo que cambia en cada versión, en el [CHANGELOG](CHANGELOG.md), y hacia dónde va, en la [hoja de ruta](ROADMAP.es.md).

## Medido

Con 137 notas reales y preguntas escritas a ciegas por otro agente, que nunca se usaron para ajustar:

| | |
|---|---|
| memoria correcta la primera / entre las tres primeras | 90 % / 97 % |
| búsqueda, mediana | 43 ms (50 ms con 3.183 memorias, igual de precisa) |
| mensajes reales a los que se les inyecta algo | 7 % de 300 |
| hook del recall | 15-26 ms |
| modelo de embeddings ([potion-multilingual-128M](https://huggingface.co/minishlab/potion-multilingual-128M), int8) | abre en 2,7 ms; 13 MB por proceso |

El método completo y todos los números: [BENCHMARK.es.md](BENCHMARK.es.md). El benchmark público y reproducible (3.000 notas de proyectos abiertos, 250 preguntas escritas a ciegas) está en [omoikane-bench](https://github.com/marcmayol/omoikane-bench).

En benchmarks públicos de memoria, midiendo solo la recuperación (R@1 / R@5), junto a mnem y MemPalace ejecutados en el mismo PC con el mismo modelo, EmbeddingGemma 300M:

| | Omoikane, con el modelo de significado | mnem / MemPalace |
|---|---|---|
| LongMemEval, 500 preguntas | 0,916 / 0,984 | 0,896 / 0,986 |
| LoCoMo, 1.986, por turno | 0,716 / 0,925 | 0,672 / 0,915 |
| LoCoMo, 1.986, por sesión entera | 0,582 / 0,850 | 0,425 / 0,754 |

Empate en LongMemEval y por delante en LoCoMo (cifras de MemPalace; las de mnem difieren en 0,001 como mucho). Cómo se midió, y sus números publicados con MiniLM: [BENCHMARK.es.md](BENCHMARK.es.md).

## Documentación

- [Recall y búsqueda](docs/recall.es.md): cuándo habla y cuándo calla, lo que se queda viejo, la búsqueda en 101 idiomas y qué tiene frente a CLAUDE.md.
- [Qué es una memoria y cómo se guarda](docs/saving.es.md): tipos, duplicados, `/omoikane`, guardar al cerrar la sesión, secretos, recetas y enlaces.
- [Que siga siendo cierta y no se pierda](docs/memory-care.es.md): lo desfasado, veredictos, juntar, fechas de revisión, historial, papelera, export, Obsidian en los dos sentidos, bundles OKF, copia diaria e importar de engram.
- [Sincronización, proyectos y espacios](docs/sync-and-spaces.es.md): compartir entre equipos y con compañeros, el cifrado, un espacio por cliente y los oficios.
- [Agentes](docs/agents.es.md): el plugin de Claude Code, `omoi setup` y qué funciona en cada uno de los 15 agentes.
- [Agentes sin nadie delante](docs/unattended.es.md): CI, servidores y contenedores, configurados por variables de entorno, con un ejemplo de GitHub Actions.
- [Terminal, vista web, HTTP y actualizaciones](docs/reference.es.md): la CLI, la TUI y la vista web, la API HTTP, la actualización automática y las variables de entorno.

## Stack

Rust · [rusqlite](https://crates.io/crates/rusqlite) (SQLite + FTS5 incluidos) · [sqlite-vec](https://github.com/asg017/sqlite-vec) · [model2vec-rs](https://github.com/MinishLab/model2vec-rs) · [rmcp](https://github.com/modelcontextprotocol/rust-sdk)

## Contribuir

Las issues y los pull requests son bienvenidos: lee antes [CONTRIBUTING.es.md](CONTRIBUTING.es.md) (las reglas que mantienen estable la 1.x y cómo probar). Los problemas de seguridad van por el aviso privado: [SECURITY.md](SECURITY.md).

## Licencia

MIT · Marc Mayol
