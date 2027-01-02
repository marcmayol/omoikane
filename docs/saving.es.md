# Qué es una memoria y cómo se guarda

[English](saving.md) · [Volver al README](../README.es.md)

## Modelo de memoria

Una memoria es un párrafo que el agente querría leer antes de volver a tocar algo.

| campo | quién lo pone |
|---|---|
| `title`, `content`, `kind` (`fact` · `decision` · `gotcha` · `preference` · `procedure`) | el agente |
| `paths`, `tags`, `pinned`, `space` o `trade` | el agente, si quiere |
| `project`, `source`, fechas, estadísticas de recall, historial de versiones | Omoikane |

Cada `kind` cambia cómo se recupera: las preferencias y lo fijado se inyectan siempre; los gotcha salen cuando el prompt o los ficheros coinciden; hechos y decisiones, por relevancia; las recetas, enteras, cuando el mensaje dice una de las palabras de su `when:`. Una memoria con la etiqueta `status` dice en qué punto se quedó el trabajo de un proyecto: al empezar sesión sale la última de cada proyecto con parte de su contenido, para que «sigamos con X» no obligue a buscar.

Una memoria es de su proyecto, de un espacio (todos los proyectos de un cliente), de un oficio (todos los proyectos de un stack, de cualquier cliente: ver [sync-and-spaces.es.md](sync-and-spaces.es.md#oficios-lo-que-enseña-un-stack-para-todos-los-proyectos-de-ese-stack)) o global.

## Guarda sin duplicados

Cada memoria tiene un tipo que decide cuándo vuelve: `fact` y `decision` por relevancia, `gotcha` también por sus ficheros, `preference` siempre y `procedure` entera cuando la pides. Antes de guardar mira si ya existe algo casi igual. Si lo hay, no la guarda y dice cuál actualizar; si solo se parece, la guarda y enseña las relacionadas. Avisa cuando pasa de los 6.000 caracteres que cuentan para el recall y cuando deja anticuada a otra. Las rutas se guardan relativas al repositorio, así que valen en cualquier equipo.

Cuando un programa lleva una sola memoria sobre algo y la reescribe (el perfil de un proyecto, el estado de una herramienta), puede guardarla con una clave: `omoi remember … --key kumi-perfil` (o `key` en el `remember` del MCP). Si en el mismo proyecto, espacio o ámbito global ya hay una con esa clave, la actualiza y deja el texto anterior en su historial; si no, la crea. No busca duplicadas, y dos procesos que guardan la misma clave a la vez dejan una sola memoria. Dos equipos que crean la misma clave antes de sincronizar acaban con dos memorias con esa clave en el mismo nivel. Manda una, la misma en todos los equipos: la que cambió más tarde (si empatan, la de id mayor). Leer la clave, `--resolve` y `remember --key` usan esa, y la otra no sale como capa. Después de `sync` (o de `omoi import <fichero>`) la otra queda marcada como sustituida por ella, así que la revisión propone olvidarla; no se borra nada, y `sync --json` las cuenta en `duplicate_keys`. `omoi get --key kumi-perfil` (o `get` con `key`) la lee: la del proyecto, si no la de su espacio, y si no la global. La clave es una etiqueta, `topic:<clave>`; si una clave nueva se parece a otra que ya hay (`kumi_perfil` junto a `kumi-perfil`), avisa.

Una clave puede vivir en cuatro niveles, una memoria por nivel: el proyecto (por defecto), su espacio (`--space`), un oficio (`--trade web`, una global con la etiqueta `trade:web`) y global (`--global`). `omoi get --key <clave> --resolve --json` (o `get` con `key` y `resolve`) devuelve todas las que ve este proyecto, de la más concreta a la más general (proyecto, espacio, oficio, global), cada una con su `scope` (`project`, `space`, `trade:web` —el nombre del oficio tras los dos puntos, varios separados por comas— o `global`: compara los oficios por el prefijo, no con `== "trade"`) y sus `data`, sin juntarlas: las combina quien las lee. Los datos van con `--data '<JSON>'` (o `data` en el MCP), aparte del texto como los de cualquier memoria: fuera de la búsqueda y del recall, viajan con la sincronización y Omoikane no los interpreta. Guardar otra vez el mismo texto y los mismos datos no cambia nada; cambiar solo los datos no crea versión, y guardar la clave sin `--data` conserva los que tenía. Con `--trade`, `--for client|personal` hace también su propio nivel. Una `preference` guardada sin `--space`, `--trade`, `--global` ni `--dir` es global, como toda preferencia: `omoi remember -k preference --key x …` desde un proyecto crea o actualiza la `x` global, no la del proyecto (usa otro tipo, o `--dir`, para una del proyecto). Una clave de oficio pasa por el aviso de fugas como cualquier memoria de oficio, con su clave y sus datos, así que la propia clave no puede nombrar un proyecto (`kumi-ruta` nombra Kumi; `megafactoria-ruta`, no): cada fuga de `trade_leaks` dice en qué `field` la encontró (`title`, `content`, `paths`, `tag`, `key`, `data` o `answer`).

El ejemplo es la ruta de Kumi por sus factorías. La ruta por defecto de la factoría web es una memoria de oficio, el cliente X siempre añade seo-geo tras web, y un proyecto de X va sin SEO:

```
omoi remember -k fact -t "Ruta de la factoría web" --trade web --key kumi-ruta --data '{"ruta":["web"],"tests":["web","cyber"]}'
omoi remember -k fact -t "Ruta del cliente X" --space=cliente-x --key kumi-ruta --data '{"ruta":["web","seo-geo"]}'
omoi remember -k fact -t "Ruta de disney-countdown" --key kumi-ruta --data '{"ruta":["web"]}' "Sin SEO: es una cuenta atrás familiar."
omoi get --key kumi-ruta --resolve --json
```

Desde disney-countdown, la última orden devuelve tres capas, `project`, `space` y `trade:web`, en ese orden. Desde otro proyecto del cliente X, `space` y `trade:web`; desde uno del cliente Y, nunca la del cliente X.

## Guarda cuando se lo pides

`/omoikane` hace que el agente guarde en ese momento. Repasa la sesión, guarda lo que valga y aún no esté guardado (decisiones con su motivo, trampas con sus ficheros, preferencias, recetas) y pone al día la memoria `status` del proyecto. Con texto detrás, como en `/omoikane el deploy va por ssh`, guarda eso con tus palabras. Termina con una línea por memoria guardada o cambiada.

## Decisiones que te esperan

Cuando una decisión es tuya y el agente no puede preguntarte en ese momento, la guarda como `decision` con la etiqueta `open` (la pregunta, las opciones, lo que asumió mientras tanto) y sigue trabajando. Si el trabajo no puede seguir sin tu respuesta, porque no hay nada seguro que asumir o equivocarse costaría deshacerlo, añade también la etiqueta `blocking` y para esa parte. Sin ella, la decisión es para después. Cada sesión empieza con las abiertas, primero las bloqueantes y marcadas. En la vista web, **Proyectos** y **Panorama** dicen cuáles son bloqueantes, y al contestar una ahí se quitan las dos etiquetas.

`omoi decisions` las enseña, las bloqueantes primero (`--blocking` para solo esas; `--project`, `--space`, `--all` y `--json` como en `recent`), y los agentes tienen la herramienta `decisions`. Desde el proyecto de un cliente nunca enseña las de otro. Un programa que reparte trabajo, como la central de una factoría de agentes, puede mirarlo antes de empezar una tarea en un repositorio:

```sh
omoi --dir ~/trabajo/acme-web decisions --blocking --json
```

```json
[
  {
    "id": "01M6B2Q8XKTE4R7N0VZC3HJ5WD",
    "title": "¿Borrar las cuentas sin uso en 12 meses?",
    "content": "Opciones: borrarlas o solo anonimizarlas. Asumido mientras tanto: no se borra nada.",
    "priority": "blocking",
    "project": "/home/ana/trabajo/acme-web",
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

`priority` es `blocking` o `later`. Es una etiqueta, así que no cambian ni el esquema ni la sincronización, y una versión anterior ve una decisión abierta de las de siempre.

Una decisión tiene tres estados, todos en sus etiquetas, así que el texto queda limpio: abierta y bloqueante (`open` + `blocking`), abierta para después (`open`) y resuelta (`resolved`, con la respuesta al final del contenido). `omoi decisions --resolve <id> --answer "…"` resuelve una: añade `Answer (2026-11-07): …`, quita `open` y `blocking`, pone `resolved` y guarda la versión anterior en su historial (la herramienta `decisions` acepta `resolve` y `answer`, y la vista web hace lo mismo). `--tag` deja en la lista solo las decisiones que lleven además otras etiquetas, como la de la tarea que las abrió.

## Listar por etiqueta, y datos para programas

`omoi list --tag <etiqueta>` devuelve todas las memorias con esa etiqueta del proyecto, de su espacio y globales, de la más nueva a la más vieja, sin búsqueda, ranking ni umbral (`--tag` otra vez para varias, todas obligatorias; `--kind`, `-n`, `--project`, `--space`, `--all`, `--json`). Un programa que guarda algo con una etiqueta lo encuentra siempre; `search` ordena por palabras y podía dejarlo fuera. Los agentes tienen lo mismo con `recent` y `tags`.

Las etiquetas son un solo vocabulario. Los agentes tienden a inventar variantes de una etiqueta que ya existe (`ideas` junto a `idea`, `tests` junto a `test`, `Code-Review` junto a `code_review`), y cada variante parte en dos el `list --tag`. Desde la 1.10.1, cuando `remember` (herramienta o CLI) recibe una etiqueta que aún no existe donde va la memoria pero es variante de una que sí (las mismas letras sin contar mayúsculas, acentos, `-`, `_` ni un plural `-s`/`-es`), guarda la que ya existe y lo dice (`tags_merged` en la respuesta de la herramienta). Las etiquetas propias de Omoikane (`open`, `blocking`, `status`, `draft`, las que llevan `:`) no se cambian ni se usan como destino, y lo importado y lo sincronizado conserva sus etiquetas tal cual. `omoi tags` lista las parejas de variantes que ya hay en la base, con cuántas memorias lleva cada una, y `omoi tags --merge ideas idea` cambia una por otra en todas las memorias de aquí, con cada cambio en su historial.

Una memoria también puede llevar datos para programas: cualquier JSON de hasta 64 KB y 100 niveles de anidamiento, con `--data '<json>'` en `remember` y `update` (`--no-data` los quita) o `data` en las herramientas. `get`, `list --json` y `decisions --json` los devuelven como `data`. Nunca se buscan ni entran en el recall, así que no llenan el contexto del agente, y lo que parezca un secreto se tapa como en el contenido. Cambiar solo los datos no añade una versión. Viajan con la sincronización y con `omoi export` como un campo `data` de la línea de la memoria: de la 1.0 a la 1.7 no lo conocen, pero lo guardan y lo reenvían tal cual, también después de editar la memoria.

Así lo usa la central de Kumi (`kumi.py`), con el texto sin marcas:

```python
def omoi(*args, entrada=None):
    r = subprocess.run(["omoi", *args], input=entrada, capture_output=True, text=True)
    return json.loads(r.stdout) if r.returncode == 0 and r.stdout.strip() else None

# El perfil del proyecto: una memoria con su etiqueta y sus datos, que se encuentra siempre.
def perfil_leer(raiz):
    ms = omoi("--dir", raiz, "list", "--tag", "kumi-perfil", "--kind", "decision", "--json") or []
    return {**ms[0]["data"], "id": ms[0]["id"]} if ms and ms[0].get("data") else None

def perfil_guardar(raiz, perfil, previa_id=None):
    if previa_id:
        omoi("--dir", raiz, "update", previa_id, "--data", json.dumps(perfil), "--json")
    else:
        omoi("--dir", raiz, "remember", "--json", "-k", "decision", "-t", "Kumi: perfil del proyecto",
             "--tag", "kumi", "--tag", "kumi-perfil", "--data", json.dumps(perfil), "--force",
             "Decisiones de Marc para que Kumi trabaje este proyecto.")
# `--force` solo se salta la búsqueda de duplicadas. Nunca deja pasar una memoria de oficio (`--trade`)
# por el aviso de fugas: para eso está `--allow-leaks`, para un falso positivo que alguien ha mirado,
# nunca por defecto.

# La cola: una decisión bloqueante de una tarea, lo que mira la puerta y la aprobación.
def decision(raiz, tarea, titulo, texto, bloqueante=True):
    tags = ["--tag", "kumi", "--tag", f"tarea:{tarea}", "--tag", "open"] + (["--tag", "blocking"] if bloqueante else [])
    return (omoi("--dir", raiz, "remember", "--json", "-k", "decision", "-t", titulo, *tags, "--force", texto) or {}).get("id")

def bloqueantes_abiertas(raiz, tarea):
    return omoi("--dir", raiz, "decisions", "--blocking", "--tag", f"tarea:{tarea}", "--json") or []

def cerrar(raiz, mem_id, respuesta):
    omoi("--dir", raiz, "decisions", "--resolve", mem_id, "--answer", respuesta, "--json")
```

## Guarda aunque el agente se olvide

Al cerrar o compactar una sesión, Omoikane lee la conversación y aparta lo que quizá valga la pena guardar: lo que respondiste a las preguntas del agente (con la pregunta), tus preferencias y correcciones, y el último commit o publicación. La sesión siguiente en ese proyecto lo recibe una vez, y el agente guarda lo que valga con tus palabras; la pestaña Revisar también lo enseña. Nada que parezca un secreto ni lo que ya está guardado. Son propuestas, y caducan a los 7 días si nadie las guarda.

En Claude Code lee también los subagentes de la sesión. De cada uno que haya terminado aparta su informe final con lo que se le encargó, porque el agente principal lo lee una vez y casi nunca lo guarda. Uno que sigue trabajando se salta, igual que uno con algo que parezca un secreto, y lo ya guardado no se vuelve a proponer.

Lee la conversación de Claude Code, Codex, Gemini CLI, Qwen Code, Copilot CLI, Cursor, Kiro, OpenCode y Grok Build (`omoi setup <agente>` añade los hooks de cierre); no la de Antigravity, que la guarda en un formato binario sin documentar. En los agentes sin recall al empezar, como Grok, lo apartado llega con la herramienta `context`.

## Verificada por una persona

Casi todo lo que hay en la memoria lo escriben agentes. Cuando revises una y esté bien, márcala: `omoi verify <id>` (te la enseña y pregunta) o **Verificar** en la memoria, en la vista web. Guarda quién y cuándo (`--by <nombre>`; por defecto tu nombre en la sincronización, `OMOIKANE_AUTHOR` o el usuario del sistema). El recall la marca `[decision, verified]`, y la búsqueda, `get`, `list --json`, `recent` y `context` llevan `verified: {by, at}`. Al agente se le dice que se fíe más de una verificada que de otra sin verificar que diga lo contrario. `omoi verify <id> --unverify` la quita.

Un agente no puede verificar nada. No hay herramienta MCP para eso, `remember` y `update` no hacen caso de un campo `verified`, y las herramientas por HTTP (`/tools/…`) son las del MCP. `omoi verify` pregunta en una terminal y, fuera de ella, sin `--yes` se niega; dentro de la shell de un agente se niega siempre: las variables que ponen los agentes al lanzar una orden, como `CLAUDECODE`, `CLAUDE_CODE_ENTRYPOINT`, `AI_AGENT`, `AGENT`, `GEMINI_CLI`, `CODEX_SANDBOX`, `CURSOR_AGENT`, `OPENCODE`, `CLINE_ACTIVE`, `COPILOT_AGENT` o `WINDSURF_CASCADE_TERMINAL` (la lista entera es `AGENT_ENV_VARS`, en `src/verified.rs`). La configuración que una persona tiene en su propia terminal (`CLAUDE_CODE_USE_BEDROCK`, `AIDER_*`, `CURSOR_TRACE_ID`) no cuenta. El botón de la web va por su propia ruta, `POST /api/verify`, que pide el `Origin` de la vista y un token que `omoi serve` genera cada vez que arranca y solo mete dentro de la página: un `curl` con un `Origin` inventado se lleva un 403.

Las verificaciones también llegan por otros caminos, todos tuyos. Importar un bundle OKF (`omoi import --okf`) conserva las de un bundle que exportaste de esta misma base, si el texto sigue siendo el que verificaste, y las del bundle de otro solo con `--trust-verified` ([memory-care.es.md](memory-care.es.md#bundles-okf)). `omoi import <fichero>` conserva las que hiciste tú (tu copia de seguridad, o lo exportado en otro de tus equipos que comparte tu repositorio general de sincronización) y las de otra persona solo con `--trust-verified`. Los dos se niegan a verificar dentro de la shell de un agente: las memorias entran sin verificar y la importación lo dice. La sincronización trae las que hiciste en tus otros equipos: viajan por tu propio repositorio cifrado y son tu confianza. El repositorio del espacio de un cliente lo comparten otras personas, y cualquiera puede escribir cualquier nombre en el `by` de una verificación, así que el nombre no decide nada: cada verificación que haces lleva una firma (un HMAC del id de la memoria, quién, cuándo y la huella del texto) con tu **clave de verificaciones**, que sale de la clave de tu repositorio general (el personal) y por eso es la misma en todos tus equipos y nadie más la conoce. Sin repositorio general, es una clave aleatoria de esa base, que no sale de ella. Una verificación que llega por el repositorio de un espacio sin tu firma (la de otra persona, aunque lleve tu nombre en `by`, o una copiada de otra memoria) no cuenta como verificada en tu equipo, aunque se queda en la memoria para los demás; `omoi sync --json` las cuenta en `sellos_ajenos`. Para que tus verificaciones cuenten en tus otros equipos a través de un espacio, únelos también a tu repositorio general. Cambiar la clave de ese repositorio no las deja de contar: tras `omoi sync rotate`, `join`, `init` o `sync off`, las claves de verificaciones que tuvo la base se quedan apuntadas en ella y siguen comprobando tus verificaciones de antes, el equipo vuelve a firmar con la clave vigente las que tiene por tuyas (la siguiente sincronización las lleva, y así las acepta un equipo que solo tiene la clave nueva), y una verificación que este equipo había tomado por de otra persona se vuelve a mirar con las claves que tiene ahora (un equipo que recibe el código nuevo tras una rotación ve enseguida las verificaciones firmadas con él). Tras `sync off`, lo que verificas ahí se firma con la clave propia de esa base y cuenta ahí y en ningún otro sitio, como sin repositorio general. Un repositorio general al que te uniste con `--another-person` no da clave de verificaciones: su clave la tiene también la otra persona, así que sus verificaciones por un espacio no cuentan como tuyas, ni las tuyas como suyas. Un equipo que se unió así al general de un compañero con la 1.8.5 no lo tiene apuntado: ejecuta `omoi sync off` y vuelve a unirte con `--another-person`, que olvida las claves de verificaciones apuntadas de ese repositorio; `omoi sync forget-seal-keys` olvida todas las apuntadas (las tuyas firmadas solo con una de ellas dejan de contar ahí hasta que las vuelvas a verificar).

Nada de esto es una frontera de seguridad. Un agente con shell que se proponga saltárselo puede (también podría editar la base, o cargar la página web para leer su token); lo que se busca es que nada de lo que un agente hace normalmente acabe en «verificada».

Cambiar el texto quita la verificación: respondiste de ese texto, no del siguiente. `update` lo dice (`unverified` en la respuesta) para que el agente te avise. Las etiquetas, las rutas, fijarla o moverla no la tocan. La marca lleva una huella del tipo, el título y el contenido, así que un cambio hecho por una versión anterior a la 1.8.5 (que conserva la marca sin entenderla) también la deja sin verificar. Además apunta cuándo perdió la verificación, como `omoi verify --unverify`: una verificación vieja que vuelva con el texto de antes (desde otro de tus equipos que aún no había visto el cambio, o en un fichero que importes) no cuenta.

### Protegerlas de los agentes

De fábrica, un agente puede reescribir u olvidar una memoria verificada; te enteras porque la respuesta lo dice. Con `omoi verify --protect on`, no puede. La opción viene apagada, solo la cambias tú (se niega en la shell de un agente, como `omoi verify`) y vale para la base de este equipo. `omoi verify --protect status` dice cómo está.

Con ella encendida, cuando un agente toca una memoria que verificaste:

| Qué hace | Qué pasa |
|---|---|
| Un título, un texto o un tipo nuevo, o `forget` | Queda como **propuesta**. No cambia nada hasta que decidas |
| Un texto nuevo junto con cualquier otro cambio | Se rechaza: el texto tiene que venir solo |
| Marcarla como sustituida o contradicha, o resolver una contradicción en su contra | Se rechaza |
| Moverla a otro proyecto o espacio, cambiar su oficio, su clave `topic:` o su vigencia, o abrir o resolver una decisión | Se rechaza |
| Mover o juntar un proyecto, o cambiarlo de espacio, si una verificada se movería o dejaría de verse | Se rechaza |
| Usar su clave `topic:` en otra memoria del mismo sitio, o `remember` con esa clave | Se rechaza |
| Etiquetas corrientes, rutas, datos, evidencia, fecha de revisión, o fijarla | Se aplica, como siempre |

Un rechazo no escribe nada, tampoco el resto de lo que el agente pidió en la misma llamada. Tú, en tu terminal o en la vista web, cambias tus memorias como siempre. En la shell de un agente, `omoi tui` y `omoi import` no arrancan mientras haya una memoria protegida. La limpieza automática tampoco toca las protegidas.

Las propuestas las decides en **Revisar**, en la vista web, con el cambio a la vista, o con `omoi proposals`:

```
omoi proposals                                  # las que esperan, con su diff
omoi proposals accept <id> <n> [--verify]       # aplicarla; con --verify respondes también del texto nuevo
omoi proposals reject <id> <n> --reason "…"     # dejar la memoria como está
```

Aceptar sin `--verify` deja la memoria sin verificar y, por tanto, sin proteger. Si después de la propuesta cambió el título, el texto o el tipo de la memoria, o se movió o cambió de oficio, la propuesta queda caducada y solo se puede rechazar. Si el agente vuelve a proponer algo que rechazaste, Omoikane se lo dice, con tu motivo. El agente ve cuántas esperan al empezar la sesión y en `context`, para recordártelo; no puede aceptarlas. Una propuesta hecha desde el proyecto de un cliente solo se ve desde el espacio de ese cliente y desde tu carpeta de usuario.

Hay dos cosas que no cubre. Las versiones anteriores a la 1.23 no hacen caso de la opción. Y la sincronización trae lo que ya se decidió en tus otros equipos: un olvido, un texto nuevo o un veredicto de uno de ellos se aplica aquí aunque sea sobre una verificada. Enciende la opción en cada equipo donde la quieras. Si una sincronización trae otra memoria con la misma clave `topic:` que una protegida, y más nueva, Omoikane no elige: la pareja sale en Revisar. Las propuestas no viajan: las decides en el equipo donde se hicieron.

Cuando toca revisar (Revisar, `omoi review`), en cada grupo salen primero las decisiones y las trampas sin verificar, y lo verificado al final.

**En Kumi.** Lo que aprueba la persona queda verificado; lo que propone el aprendiz, no. `kumi.py` lo hace después de que la persona apruebe en Kumi, nunca desde dentro de la sesión del aprendiz:

```python
def aprobar(raiz, mem_id, respuesta, quien="Marc"):
    omoi("--dir", raiz, "decisions", "--resolve", mem_id, "--answer", respuesta, "--json")
    omoi("--dir", raiz, "verify", mem_id, "--by", quien, "--yes", "--json")
```

Igual con una regla aprobada (una `preference` o una `procedure`): `verify` en cuanto está guardada con las palabras de la persona. Si el propio `kumi.py` corre dentro de la shell de un agente, tiene que lanzar `omoi` sin esas variables, a propósito: es el camino de la persona.

Cuando la aprobación pasó por un agente, Kumi no quita esas variables (así un agente no verifica nunca) y deja la memoria sin verificar, con la nota «sin sello (aprobado a través de un agente)». A cambio manda a la persona un aviso con el enlace de la memoria, `http://127.0.0.1:7438/#/memoria/<id>` (o lanza `omoi serve --open --memory <id>`), que abre su panel en la vista web: la persona la lee y pulsa **Verificar** ([reference.es.md](reference.es.md#la-ves-y-la-ordenas-tú)).

## De dónde salió cada memoria

Cada memoria nueva guarda la sesión del agente y el commit en que se escribió: `get` enseña `escrita en session … · commit … (rama)`, `history` también, y el JSON lleva `provenance: {session, commit, branch}`. La sesión sale de `OMOIKANE_SESSION` o de `CLAUDE_CODE_SESSION_ID`, que Claude Code pone en su shell y en sus servidores MCP; si no hay, de la única sesión que los hooks apuntaron en ese proyecto en las últimas 12 horas (con dos a la vez no adivina). El commit es el HEAD del proyecto, leído de `.git` sin lanzar `git` (con worktrees y `packed-refs`). Es la de cuando se escribió: cambiarla después no la toca. Las memorias de oficio no la llevan (nada de un proyecto va a todos los clientes; al promover una a un oficio se le quita). Las globales y las de un espacio solo llevan la sesión: el commit y la rama serían los de la carpeta en la que estabas, quizá la de un cliente (`feature/acme-…`), y esas memorias se ven desde otros proyectos. Al mover una memoria a lo global también se quitan, y `get`, la vista web y `omoi export` nunca los enseñan en una memoria sin proyecto. Cuesta entre 0,4 y 0,5 ms por guardado.

Si el agente trabaja dentro de una traza, la memoria la guarda también. Quien lanza al agente (una CI, una fábrica de agentes) puede pasarle `TRACEPARENT`, el estándar W3C Trace Context que usa OpenTelemetry. Claude Code lo pasa a su shell y a sus servidores MCP, así que Omoikane apunta su `trace_id` y su `span_id`: `get` enseña `trace <trace_id>/<span_id>` y el JSON lleva los dos. Desde la traza de una ejecución llegas a las memorias que dejó, y desde una memoria al paso exacto que la escribió. Son ids aleatorios sin nada del proyecto, así que también los guardan las memorias globales y las de un espacio. Un `TRACEPARENT` mal formado se ignora.

## En qué se basa cada memoria

La procedencia dice dónde se escribió una memoria; la **evidencia**, en qué se basa. El agente no puntúa lo seguro que está (un modelo que puntúa su propia certeza se inclina hacia lo que parece más útil): dice qué vio, con un tipo cerrado y un detalle que una persona pueda leer.

| Tipo | Qué es | Detalle |
|---|---|---|
| `user-said` | Lo dijiste tú | Tus palabras, citadas |
| `code-read` | Leído en el código | El fichero (y la línea) |
| `tested` | Comprobado al ejecutarlo | Qué se ejecutó y qué salió |
| `doc` | Leído en documentación o en una web | Qué dice; la URL en `url` |
| `inferred` | Lo dedujo el agente | De qué |

`remember` y `update` aceptan `evidence: [{kind, detail, url}]`; la CLI, `--evidence TIPO:DETALLE`, que se puede repetir (`--evidence "tested:cargo test, 83 passed"`, `--evidence "doc:https://… lo que dice"`). `update` la añade a la que ya tenía, sin versión nueva: cuando el agente comprueba algo que solo había deducido, añade `tested` y la memoria deja de ser una suposición. Un detalle vacío se rechaza, un secreto dentro se tapa como en el contenido, y las repetidas cuentan una vez (10 como mucho).

Una memoria que se basa solo en `inferred` sale un poco por detrás al buscar (×0,85) y llega marcada `[fact, inferred]` en el recall, para que el siguiente agente la compruebe antes de fiarse. Si la verificó una persona, no se penaliza. `get` la enseña en `se basa en`, el JSON lleva `evidence` y las respuestas de las herramientas `based_on` (sus tipos); la vista web la muestra en el panel de la memoria y pone un `?` junto al título de lo que solo dedujo un agente. Las memorias sin evidencia (todo lo de antes de la 1.13, lo importado) se quedan como están. Las de oficio no la llevan: un fichero o una cita serían del proyecto. Viaja con la sincronización y en `omoi export` (`omoikane.evidence`, firmada).

## No guarda secretos

Si un token, una clave privada o una contraseña se cuela en una memoria, se cambia por `[redacted:<tipo>]` antes de guardarla, y la respuesta se lo dice al agente. Lo que se guardó antes sale en Revisar con un botón para redactarlo, historial incluido, y nada de eso sale del equipo al sincronizar. Desde la 1.22.0 Revisar avisa también cuando el texto está limpio pero el secreto sigue en una versión anterior, en el motivo de un cambio o en los datos o las evidencias de la memoria («Secretos en el historial»); el mismo botón lo limpia todo. `OMOIKANE_REDACT=0` apaga la redacción; mientras está apagada, `omoi doctor` lo dice.

Desde la 1.23.0 reconoce también las claves de DigitalOcean, Supabase, age, New Relic, Riot, Square, NuGet, Mailchimp, Dynatrace, Amazon MWS y Braintree, los webhooks de Discord, Teams y Zapier y la firma (`sig=`) de las URL de Azure.

Algunas claves no tienen forma propia: las de Twilio o Heroku son iguales que un hash o un id. Desde la 1.23.1 se tapan cuando lo dicen las palabras de alrededor («el token de Twilio es …», `Authorization: Bearer …`, `CLOUDFLARE_KEY=…` o el título de la memoria). Si hay más cerca una palabra que dice que es otra cosa («commit», «hash», «id»), se quedan. Una clave sin contexto puede pasar inadvertida, porque se parece a un hash o un id. Escribir su nombre junto al valor ayuda a detectarla, pero no garantiza que se tape.

## Texto que no se ve

Un texto puede llevar caracteres que nadie ve y el agente sí lee: etiquetas Unicode, controles de dirección, ristras de selectores, caracteres de ancho cero o códigos de terminal. Con ellos, una memoria de un espacio compartido o copiada de una web puede esconder una orden. Desde la 1.23.0 Omoikane los quita de lo que le da al agente (el recall, las respuestas de las herramientas, la documentación del proyecto) y de lo que imprime `omoi`, y una línea aparte dice cuántos quitó. Lo que necesitan los idiomas y los emojis se queda.

La memoria guardada no cambia. Si puede estar escondiendo algo, sale en Revisar en «Con texto oculto»: mírala y pídele al agente que guarde otra vez el texto, que él recibe ya limpio. Mientras los lleve, `omoi skill` no escribe una skill con ella.

## Historial con motivo

Cambiar una memoria guarda la versión anterior y, si el agente lo dice, por qué cambió. `omoi history` las enseña todas.

**Lo que queda fuera.** Un agente rellena los huecos de lo que le pides: «que el login sea seguro» puede acabar con un doble factor que nadie pidió. Cuando decidas qué entra y qué no, guárdalo como `decision`, con lo que queda fuera escrito tal cual: «El login es email y contraseña, con recuperar contraseña y entrar con Google. Sin doble factor por ahora: no lo pide nadie y complica el alta». Las decisiones vuelven por relevancia: cuando un mensaje hable del login, el agente la tendrá delante antes de ponerse a añadir cosas. Escríbela con las palabras que usarías al pedirlo («seguridad del login», «doble factor»): son las que la traen de vuelta. Si cambias de idea, `update` con el motivo y la versión anterior se queda en el historial.

## Recetas y memorias conectadas

**Recetas.** Una memoria de tipo `procedure` es algo que se repite (publicar una versión, desplegar): pasos numerados y una línea `when: publica, release`. Cuando un mensaje la pide, vuelve entera («publica la 0.14.1» trae la lista entera), y el agente la corrige cuando un paso falla o cambia.

**Recetas propuestas.** Omoikane también propone recetas. Al cerrar cada sesión apunta, en una tabla local, los pasos que funcionaron: el programa y su subcomando, como `cargo test` o `git tag`, sin lo que solo mira (y, en Claude Code, sin lo que falló). Cuando una secuencia de tres pasos o más, con dos programas distintos al menos, ya ha salido en cinco sesiones y ninguna receta tuya la nombra, la aparta para la sesión siguiente. El agente te pregunta si es un procedimiento que sigues y, si le dices que sí, la guarda como receta con sus pasos y su línea `when:`. Cada secuencia se propone una sola vez, y como mucho una por sesión. Repasando 115 sesiones reales salieron dos, `git fetch → git tag → gh release` y `git fetch → gh issue → gh pr`, que es mirar si te han contestado en tus PR.

**Memorias conectadas.** `[[nombre]]` en una memoria la enlaza con la que lleva esa etiqueta, y los enlaces viajan con las notas. Cuando se recuerda una memoria, puede venir con ella una trampa o una preferencia enlazada; los enlaces rotos salen en Revisar y la página de cada proyecto dibuja sus conexiones.

## De memoria a skill del repositorio

Una memoria vuelve cuando el recall la trae. Una **skill** la carga el propio agente cuando su descripción encaja con la tarea, y al hacer commit llega a todo el equipo y a todos los agentes, tengan Omoikane o no. `omoi skill <id>` (o la herramienta `skill`: «hazla skill») escribe la memoria como `.agents/skills/<nombre>/SKILL.md`, que leen Codex, Cursor, Gemini CLI, Copilot, OpenCode y otros, y como `.claude/skills/<nombre>/SKILL.md` para Claude Code (`--to agents` o `--to claude` para solo una). El nombre sale del título; la descripción, que decide cuándo la carga el agente, es el título más las palabras `when:` de una receta, o los ficheros de los que habla la memoria. Encajan mejor las recetas y las convenciones que sirven para muchas tareas; una trampa puntual está mejor en la memoria.

No hace falta buscar ids. `omoi skill` a secas lista las skills del repositorio y, debajo, las memorias que **podrían ser skills**, cada una con la orden exacta: las recetas del proyecto y las memorias que el agente aplicó en 2 sesiones o más, primero las más aplicadas, sin las que ya son skill ni las que parecen llevar un secreto (`--suggest` para solo esas; el agente las pide con `skill` y `suggest: true`). Y en vez del id valen unas palabras de su título: `omoi skill "publicar versión"` coge la memoria con más de ellas en el título, dice cuál ha cogido y, si dos empatan, las lista con su id en vez de adivinar.

Cada fichero lleva el id de la memoria y una huella de lo generado, así que Omoikane sabe qué pasó después. `omoi skill` sin id lista las skills del repositorio: *al día*, *desfasada* (la memoria cambió después: `omoi skill --refresh` las regenera), *editada a mano* (no se toca; `--force` la sustituye) o *huérfana* (su memoria ya no existe). Un fichero con ese nombre que no es de Omoikane no se pisa nunca: la skill nueva lleva el final del id en el nombre. Una memoria que parece llevar un secreto no se escribe, porque el fichero va a acabar en un commit. `--dry-run` dice lo que escribiría. Omoikane no hace commit: lo haces tú.

**Desde la vista web.** Una memoria de un proyecto tiene **Hacer skill** en su panel: escribe los dos ficheros en el repositorio de ese proyecto y dice qué hizo con cada uno (creada, puesta al día, igual, o saltada y por qué). Tampoco hace commit. Como Verificar, solo funciona desde la propia página (`POST /api/skill` pide el token de la vista), porque escribe ficheros.

