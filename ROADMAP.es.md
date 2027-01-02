# Hoja de ruta

Hacia dónde va Omoikane, qué no va a hacer y por qué. No hay fechas: una versión sale cuando está medida y probada en Windows, Linux y macOS. Lo que cambió de verdad cada versión está en el [CHANGELOG](CHANGELOG.md). Los mismos puntos están en el [tablero del proyecto](https://github.com/users/marcmayol/projects/1).

[Read in English](ROADMAP.md)

## Cómo entra algo

- Una idea se mide antes de salir. Varias se descartaron porque, en conversaciones reales, no arreglaban nada (ver [Descartado](#descartado)).
- La 1.x no se rompe: cada versión lee las bases y sincroniza con todas las 1.x anteriores. La CI lo comprueba en cada commit contra un binario 1.0.0 fijo.
- El recall corre en cada mensaje, así que tiene un presupuesto (unos 30 ms). Lo que costaría más ahí va a otro sitio: la revisión, un proceso de fondo o una orden explícita.
- ¿Quieres algo? Abre una issue con lo que probaste y lo que te faltó. [CONTRIBUTING.es.md](CONTRIBUTING.es.md) explica cómo probar un cambio.

## Ahora: memorias verificadas que los agentes no pueden cambiar

Hecho en la **1.23.0**, apagado de fábrica: con `omoi verify --protect on`, lo que un agente quiera cambiar en una memoria que verificaste espera como propuesta hasta que la aceptas o la rechazas. El siguiente paso es usarlo unas semanas en una base real y decidir si va encendido para todos. Si lo enciendes, [una issue](https://github.com/marcmayol/omoikane/issues) contando qué te estorbó ayuda a decidirlo. El detalle, en [docs/saving.es.md](docs/saving.es.md).

## Lo siguiente

Huecos conocidos, sin orden fijo:

- Una carpeta sin remoto de git que ya se sincronizó por el repositorio general antes de entrar en el espacio de un cliente conserva su clave de siempre, así que dos carpetas con el mismo nombre en dos clientes siguen pausándose la una a la otra en ese caso (se resuelve con `omoi projects keep`). Las que entran en un espacio antes de salir del equipo ya llevan el espacio en la clave desde la 1.9.0.
- Mientras un equipo siga en una versión anterior a la 1.9.0, la misma carpeta de un cliente puede quedar como dos proyectos (`omoi projects merge` los junta).
- Saber si Grok Build pasa las variables de entorno de Omoikane a su servidor MCP. No está documentado ni probado.

## Más adelante, quizá

- Una imagen de Docker, solo si Omoikane llega a tener una parte de servidor. Hoy no hay servidor: la sincronización va por tu propio repositorio git, y los hooks y el MCP corren junto al agente, así que un contenedor no aporta nada. Antes podría llegar un Dockerfile para reproducir [omoikane-bench](https://github.com/marcmayol/omoikane-bench).
- Reconocer un nombre de proyecto con dos letras vecinas intercambiadas («Omokiane» por Omoikane). Hoy Omoikane acepta una letra cambiada, de más o de menos, y el intercambio cuenta como dos. En una base real de 526 memorias no apareció ninguno. Falta contarlos en mensajes reales, y solo entra si los hay.
- Encontrar una trampa por su mensaje de error, aunque el que pegas lleve otros números, rutas o direcciones.
- Saber que la función que nombra una memoria ya no existe. Hoy Omoikane mira si cambió el fichero, no lo que hay dentro.
- Dejar fuera del recall automático lo que un agente solo dedujo. Hoy pesa menos y llega marcado. Hay que medirlo con mensajes reales: puede quitar más memorias buenas que malas.
- Paquetes de memorias de oficio para compartir (Android, Rust, WordPress…), con la versión y el SHA-256 fijados. Solo si alguien los pide.

## Descartado

Decidido que no, con el motivo:

- **Un servidor, un demonio o una nube.** Un binario y un fichero SQLite; la sincronización va por un repositorio git tuyo.
- **Entornos externos** (Python, Node, ONNX Runtime). Cero dependencias es un principio: el modelo de significado corre en Rust puro.
- **Que los agentes verifiquen memorias.** Solo una persona puede marcar una memoria como verificada, desde su terminal o desde la vista web. No hay herramienta MCP para eso, a propósito.
- **Un glosario por proyecto** (sinónimos para ampliar la consulta). En 280 mensajes reales arregló 0 y rompió 0.
- **Aprender entre proyectos** (traer memorias de otros proyectos). En 168 mensajes reales ayudó una vez y en el resto metió ruido.
- **Un clon entero de Obsidian** (plugins de la comunidad, lienzo, su propio formato de ficheros). El cerebro cubre leer, enlazar y editar tus memorias; quien quiera además Obsidian tiene `omoi export --obsidian` y `omoi import --obsidian`.
- **Guardar los mensajes del usuario.** En 30 días de conversaciones reales, 0 preguntas necesitaban un mensaje anterior que las memorias no respondieran ya.
- **Un resumen por sesión.** En 151 actualizaciones de estado reales, lo que se quedaba fuera de los resúmenes no volvió a hacer falta nunca.

## Publicado

| Versión | Fecha | Qué trajo |
|---|---|---|
| 1.24.1 | 2027-01-02 | Una memoria olvidada con datos muy anidados ya no falta en la copia de `omoi export` y se puede restaurar; menos ejecuciones repetidas y fallidas en la CI |
| 1.24.0 | 2027-01-01 | `omoi export` dice qué memorias llevan lo que parece un secreto o texto oculto antes de que compartas la copia; el modelo de significado se prueba en la CI en los tres sistemas; las dependencias se revisan cada día por si tienen fallos de seguridad conocidos |
| 1.23.1 | 2026-12-23 | Las claves sin forma propia (Twilio, Datadog, Cloudflare, Heroku, Algolia) se tapan cuando la frase, la línea de antes o el título las nombra |
| 1.23.0 | 2026-12-23 | `forget` dice qué deja atrás (enlaces rotos, memorias que vuelven a valer, skills), antes o después de hacerlo; `omoi verify --protect on` impide que los agentes cambien las memorias que verificaste: lo que quieren cambiar espera como propuesta hasta que la aceptas o la rechazas |
| 1.22.2 | 2026-12-21 | Omoikane entiende la evidencia aunque el agente la mande con otra forma (`type` por `kind`, texto suelto…) y, si no puede, dice qué falta; un `status` al que se le van añadiendo entradas enseña la última y no la más vieja, y uno demasiado largo pide que lo reescriban |
| 1.22.1 | 2026-12-07 | Revisar y «Redactar» también miran lo que una memoria guarda bajo campos que esta versión no conoce, y la sincronización ya no los envía con el secreto; los tests del plugin corren también en Windows |
| 1.22.0 | 2026-12-06 | Codex trae las memorias de los ficheros que toca un parche; Copilot y Gemini pasan las variables de Omoikane al servidor MCP; Revisar y doctor encuentran secretos que solo quedan en el historial; los tests del plugin corren en la CI |
| 1.21.0 | 2026-12-06 | Versión de seguridad: arreglos de una auditoría de seguridad completa y de una segunda revisión de código (los espacios de clientes separados en importaciones, skills, papelera y paso a global; instalación con firma en todas partes; recall y terminal seguros; cabeceras del panel; entorno del MCP de Codex) |
| 1.20.6 | 2026-12-06 | Arreglos de una revisión externa: la copia diaria que falla se reintenta y nunca borra la buena, la exportación a Obsidian respeta las notas que no puede leer, el cambio de binario en Windows es más seguro, los instaladores comprueban la firma de la Release y `setup` repara una entrada MCP cuyo `omoi` se movió |
| 1.20.5 | 2026-12-05 | Vigencia en el tiempo: `valid_from` / `valid_until` en una memoria, `search --as-of` para «qué valía el día X», un recall que deja de ofrecer lo que ya no vale, y las memorias de periodos distintos se guardan como historia y no como duplicadas |
| 1.20.1 | 2026-12-04 | El grafo del segundo cerebro en 3D: arrastrar gira la nube y solo se mueve cuando la mueves tú; un botón pasa del 3D al mapa plano y vuelve |
| 1.20.0 | 2026-12-04 | Un aviso al empezar la sesión cuando la memoria da una versión del proyecto más vieja que su etiqueta de git más nueva |
| 1.19.0 | 2026-12-04 | Las cuentas de cada búsqueda y de cada recall (tokens, candidatas, lo que se quedó fuera y por qué), `search --explain`, `omoi diff` entre dos fechas, el recall ya no pierde la tercera memoria relevante, benchmarks públicos (LongMemEval, LoCoMo) en BENCHMARK.es.md, `cargo binstall omoikane` |
| 1.18.0 | 2026-12-03 | Tu segundo cerebro: `omoi brain` abre el grafo con una memoria al lado, editar título y texto desde el panel (con vista previa, borradores que no se pierden e historial), `[[enlaces]]` que mueven el grafo, grafo local de 1 a 3 saltos, posiciones guardadas y controles de fuerzas |
| 1.17.0 | 2026-12-02 | Guardar antes de compactar: cerca del umbral de autocompact el agente de Claude Code guarda lo que aprendió la sesión; tras compactar, lo que apartó PreCompact vuelve a la misma sesión en todos los agentes |
| 1.16.1 | 2026-11-29 | El resto del código en inglés: argumentos y salida de los ejemplos, el código de la vista web, la ayuda en inglés, el plugin de OpenCode, los mensajes de los tests y los workflows |
| 1.16.0 | 2026-11-29 | Página Grafo en la vista web: memorias, proyectos, oficios, etiquetas, ficheros y webs en un mapa, con filtros y un deslizador hacia atrás en el tiempo; cada memoria dice qué otras comparten con ella un fichero o una web |
| 1.15.1 | 2026-11-25 | Restos del cambio al inglés: workflows, nombres antiguos en comentarios, `assets/fonts` |
| 1.15.0 | 2026-11-24 | Todo el código en inglés, nombres y comentarios, para que cualquiera lo pueda revisar; mismo comportamiento y formatos |
| 1.14.1 | 2026-11-24 | Nombres del código solo en ASCII (sin `ñ`), y el compilador lo exige |
| 1.14.0 | 2026-11-21 | La memoria contradicha queda en espera hasta que la persona dice cuál vale (sección Contradicciones en la web, `decisions` con `contradiction`); la fecha de revisión dice qué mirar y sale al empezar la sesión |
| 1.13.0 | 2026-11-21 | Cada memoria dice en qué se basa (`evidence`: user-said, code-read, tested, doc, inferred); lo que solo dedujo un agente pesa menos y llega marcado; botón Hacer skill en la vista web |
| 1.12.1 | 2026-11-18 | Partir desde Revisar una memoria demasiado larga (botón Partir) |
| 1.12.0 | 2026-11-18 | Lo que se arregla solo: los estados viejos con otro más nuevo van a la papelera, las decisiones se cierran cuando su tarea está resuelta; menos avisos falsos; página Papelera, botones Ejecutar y Quitar el enlace en la vista web |
| 1.11.0 | 2026-11-17 | Las memorias de un fichero llegan cuando el agente lo abre (`omoi recall --file-open`), no solo cuando el mensaje lo nombra |
| 1.10.1 | 2026-11-17 | La procedencia como `sources` de OKF, las etiquetas en un solo vocabulario (`omoi tags`) |
| 1.10.0 | 2026-11-16 | Las memorias se convierten en skills del repositorio (`omoi skill`) que saben cuándo se quedan atrás, memorias aplicadas en el diario de sesiones |
| 1.9.0 | 2026-11-10 | Papelera y espacios en la interfaz de terminal, lo editado en Obsidian vuelve, carpetas con el mismo nombre en dos clientes, copias cifradas con la clave de cada cliente, la traza en la procedencia, revisión 3,6 veces más rápida con 50.000 memorias, guardia de rendimiento en la CI |
| 1.8.6 | 2026-11-08 | Enlace directo para verificar una memoria, verificaciones que sobreviven al cambio de claves, oficios duplicados, contraseñas escritas a mano redactadas, tiempo máximo en las descargas |
| 1.8.5 | 2026-11-08 | Memorias verificadas por una persona, exportar e importar OKF, código que cambió bajo una memoria, procedencia |
| 1.8.0 | 2026-11-07 | Oficios (memoria por stack), nombres de proyecto que toleran erratas, fechas de revisión, memorias con clave |
| 1.7.0 | 2026-11-06 | Agentes sin nadie delante (CI, servidores), vista por cliente, muchos agentes sobre una misma base |
| 1.6.0 | 2026-11-06 | Decisiones abiertas, historial por fichero, recall desde tu propia documentación |
| 1.5.0 | 2026-11-05 | Recetas propuestas a partir de pasos repetidos |
| 1.4.0 | 2026-11-04 | Los cambios llegan a mitad de sesión, subagentes, diario de sesiones, mantenimiento que avisa |
| 1.3.0 | 2026-11-02 | Rápida otra vez: motor propio para el modelo de significado, cargado solo cuando ayuda |
| 1.2.0 | 2026-11-01 | Entiende preguntas hechas con otras palabras (EmbeddingGemma 300M, Rust puro) |
| 1.1.0 | 2026-10-31 | Benchmark público, comprobación de compatibilidad con la 1.0 en cada commit |
| 1.0.0 | 2026-10-31 | Primera versión estable |
