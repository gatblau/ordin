# Words of the engineering views and the fixed screens (ScreensModule.md: Engineering views, Check it,
# What Ordin remembers, Knowledge, Team knowledge, the Slack channel screen, the Jira pieces and the
# automatic-publishing line). Other parts of the screens module keep their words in their own
# `screens-<area>.ftl` file; an id is defined in exactly one file.
#
# Ids the spec lists keep the spec's text. The ids under the heading "Chosen here" are not in the spec
# (SPEC-GAP-6 of the engineering and fixed views): a label or title the spec draws but does not name.

## Engineering views: the code-checking question and the problems line (SM-SF-2, SM-SF-3)

changes-problems-none = Ningún problema nuevo
changes-problems-count = { $count ->
    [one] { $count } problema nuevo
   *[other] { $count } problemas nuevos
}
changes-problems-unchecked = No se ha comprobado si hay problemas nuevos: algunos archivos modificados no tenían comprobación de código.
changes-problems-unchecked-also = Algunos archivos modificados no tenían comprobación de código, así que puede haber más.
code-checking-label = Comprobación de código
code-checking-ask-title = ¿Activar la comprobación de código para { $project }?
# safety
code-checking-ask-body = La comprobación de código ejecuta en tu ordenador los scripts de compilación y los complementos propios de este proyecto. Actívala solo si confías en el origen del proyecto.
code-checking-yes = Activar
code-checking-no = Dejar desactivada
code-checking-turn-off = Desactivar
code-checking-on = La comprobación de código está activada para este proyecto.
code-checking-off = La comprobación de código está desactivada para este proyecto.
code-checking-unanswered = No has activado la comprobación de código para este proyecto.
project-checks-title = Comandos de comprobación
project-checks-none = No hay comprobaciones definidas
project-checks-add = Añadir un comando de comprobación
server-no-code-views = Las vistas de código todavía no están disponibles para los espacios de trabajo en un servidor.

## Check it (11 §5.30, UX-A63)

check-it = Revisar
check-checked-by-ordin = Revisado por ordin
check-checked-at = Revisado el { $time }, con la versión en uso
check-all-passed = Todas las comprobaciones se han superado.

## What Ordin remembers (ADR-111, SM-SF-4 to SM-SF-6)

memory-tab-facts = Hechos
memory-tab-things = Cosas
memory-tab-to-check = Por revisar
memory-to-check-line = { $count ->
    [one] { $count } elemento esperando tu revisión
   *[other] { $count } elementos esperando tu revisión
}
memory-kind-happened = Algo que ocurrió
memory-kind-known = Algo conocido
memory-kind-summary = Un resumen
memory-true-since = Vigente desde { $date }
memory-true-between = Vigente del { $from } al { $until }
memory-replaced = Sustituido «{ $statement }»
memory-fading = Perdiendo vigencia: no se usa desde { $date }
memory-scope-workspace = Este espacio de trabajo
memory-scope-everywhere = Todos los espacios de trabajo
memory-out-of-date = puede estar desactualizado
memory-from-conversation = De nuestra conversación
memory-from-agent = De { $agent }
memory-from-an-agent = De un agente
memory-from-document = De { $source }
memory-from-page = De una página de conocimiento
memory-from-team = De tu equipo
memory-from-you = Escrito por ti
memory-correct = Corregir
memory-correct-label = Corregir este hecho
memory-correct-save = Guardar
memory-correct-cancel = Cancelar
memory-corrected = Corregido. Ordin usará la nueva redacción.
memory-everywhere = Recordar en todas partes
memory-everywhere-done = Recordado en todos los espacios de trabajo.
memory-keep = Conservar
memory-kept = Conservado. Ordin seguirá usándolo.
memory-history = Historial
memory-history-title = Cómo ha cambiado este hecho
memory-history-version = { $statement } · { $when }
memory-made-from-count = { $count ->
    [one] Creado a partir de { $count } hecho
   *[other] Creado a partir de { $count } hechos
}
memory-forget-confirm = ¿Olvidar este hecho?
memory-forget-confirm-summaries = { $count ->
    [one] Esto también olvida { $count } resumen creado a partir de él.
   *[other] Esto también olvida { $count } resúmenes creados a partir de él.
}
memory-forgotten = Olvidado. Ordin no volverá a usarlo.
memory-things-search = Buscar una cosa
memory-thing-counts = { $facts ->
    [one] { $facts } hecho
   *[other] { $facts } hechos
 } · { $links ->
    [one] { $links } enlace
   *[other] { $links } enlaces
 }
memory-thing-also-called = También llamado { $names }
memory-explained-in = Explicado en { $page }
memory-open-page = Abrir la página
memory-link-line = { $from } { $kind } { $to } · desde el { $date }
memory-link-line-ended = { $from } { $kind } { $to } · del { $since } al { $until }
memory-link-by-person = Indicado por ti
memory-link-by-page = De la página { $page }
memory-link-correct = Corregir
memory-link-correct-title = Corregir este enlace
memory-link-correct-help = Di en pocas palabras cómo se relacionan estas dos cosas.
memory-link-forget = Olvidar
memory-link-forget-confirm = ¿Olvidar que { $from } { $kind } { $to }? Los hechos se conservan.
memory-thing-forget = Olvidar todo sobre esto…
memory-thing-forget-confirm = ¿Olvidar todo sobre { $thing }? Esto olvida { $facts ->
    [one] { $facts } hecho
   *[other] { $facts } hechos
 } y { $links ->
    [one] { $links } enlace
   *[other] { $links } enlaces
 }.
memory-thing-forget-confirm-summaries = { $summaries ->
    [one] También olvida { $summaries } resumen creado a partir de ellos.
   *[other] También olvida { $summaries } resúmenes creados a partir de ellos.
}
memory-thing-forget-verb = Olvidar todo
memory-thing-forgotten = Olvidado. Ordin no volverá a usar nada sobre { $thing }.
memory-thing-count-changed = Algo sobre { $thing } ha cambiado mientras decidías. Vuelve a comprobar las cifras.
memory-same-as = Es lo mismo que…
memory-same-as-title = ¿Qué cosa es { $thing } la misma que?
memory-same-as-help = Las dos pasan a ser una. { $thing } pasa a ser otro nombre de la que elijas.
memory-same-as-verb = Unirlas
memory-same-as-done = { $merged } es ahora otro nombre de { $kept }.
memory-things-empty = Ordin todavía no ha anotado cosas en este espacio de trabajo. Cuando sepa de quién o de qué trata un hecho, aparecerán aquí.
memory-remembered-by = Recordado por { $agent }
memory-remembered-by-ordin = Recordado por Ordin
memory-used = Lo que usó Ordin
memory-used-title = Lo que usó Ordin para esta respuesta
memory-used-gone = { $count ->
    [one] { $count } elemento se olvidó después.
   *[other] { $count } elementos se olvidaron después.
}
memory-used-page = { $page } › { $section }
memory-remembered-in-run = Recordado durante esta ejecución
memory-remembered-none = No se recordó nada durante esta ejecución.
memory-held-title = Escrito por agentes, esperando tu decisión
memory-held-intro = Ordin no usa esto hasta que lo conserves. Lo que dejes aquí se elimina después de 30 días.
memory-held-by-agent = Escrito por { $agent }
memory-held-by-an-agent = Escrito por un agente
memory-held-from-colleague = De un archivo que compartió un compañero
memory-held-about = Sobre { $about }
memory-held-cites = Dice que procede de { $source }
memory-held-names = Nombres
memory-held-links = Enlaces
memory-held-link = { $from } { $kind } { $to }
memory-held-link-ended = { $from } { $kind } { $to } · ya no es cierto
memory-held-link-sure = { $percent } de seguridad
memory-held-needs-check = Puede contener datos personales. Si lo conservas, no se comparte con tu equipo hasta que lo revises.
memory-held-discard = No conservar
memory-held-kept = Conservado. Ordin lo usará a partir de ahora.
memory-held-discarded = No conservado. Ordin no lo usará.
memory-held-empty = Nada de lo escrito por agentes está esperando tu decisión.
memory-citations-title = Fuentes por confirmar
memory-citations-intro = Un agente indicó la fuente de cada hecho de abajo. Hasta que la confirmes, el hecho se queda en este ordenador y no se comparte con tu equipo.
memory-cited-by-agent = { $agent } dice que esto procede de { $source } (versión { $version })
memory-cited-by-an-agent = Un agente dice que esto procede de { $source } (versión { $version })
memory-citation-confirm = Confirmar fuente
memory-citation-confirmed = Confirmado. Este hecho ya se puede compartir con tu equipo.
memory-citations-empty = No hay fuentes esperando tu confirmación.
memory-citation-select = Seleccionar «{ $statement }»
memory-citations-select-all = Seleccionar todo
memory-citations-select-none = No seleccionar nada
memory-citations-confirm-selected = Confirmar seleccionados ({ $count })
memory-citations-confirmed-count = { $count } fuentes confirmadas. Estos hechos ya se pueden compartir con tu equipo.

## Automatic publishing of a linked folder (SM-SF-7)

confluence-auto-on = Tus cambios aquí se publican en Confluence automáticamente.
confluence-auto-off = Los cambios aquí no se publican automáticamente. Esperan en «Listo para publicar», porque { $names } puede ejecutar programas que podrían cambiar estos archivos.
confluence-auto-off-more = { $names } y { $count } más
confluence-auto-an-agent = un agente
confluence-auto-a-crew = un equipo de agentes
confluence-auto-how-to-turn-on = Para volver a publicar automáticamente, quita su acceso a esta carpeta.

## Publishing a folder to Confluence (SM-FP-1, SM-PC-2)

publish-confluence-find = Busca la página de Confluence donde publicar
publish-confluence-search = Buscar
publish-confluence-nothing = Ninguna página de Confluence coincide con eso.
publish-confluence-waiting = Esperando tu aprobación para publicar esta carpeta en Confluence.
publish-confluence-ready-heading = Listo para publicar
publish-confluence-ready-none = No hay nada esperando para publicarse.

## Knowledge: page links (ADR-104)

knowledge-link-missing = No hay ninguna página llamada { $name }
knowledge-links-in-title = Páginas que enlazan aquí
knowledge-links-in-none = Ninguna otra página enlaza aquí todavía.
knowledge-links-out-title = Enlaces en esta página
knowledge-links-truncated = No se muestran { $count } enlaces más.
knowledge-other-names = También llamada { $names }
knowledge-other-names-hint = Otros nombres de esta página, uno por línea. Los enlaces que usen estos nombres llevan a esta página.
knowledge-tags-hint = Etiquetas, separadas por comas
knowledge-name-in-use = «{ $name }» ya es el nombre de otra página, así que no se usa para esta.
knowledge-title-in-use = El archivo tenía el título «{ $title }», que ya tiene otra página. Esta página mantiene su título.
knowledge-suggestions-title = Sugerencias
knowledge-suggest-link = ¿Enlazar «{ $words }» con { $page }?
knowledge-suggest-duplicate = Esta página y { $page } tienen casi el mismo nombre. Puede que traten el mismo tema.
knowledge-suggest-duplicate-text = Esta página y { $page } dicen casi lo mismo. Puede que traten el mismo tema.
knowledge-renamed-links = Los enlaces de { $count } otras páginas se han actualizado al nuevo título.
knowledge-filter-hint = Filtrar páginas — prueba tag:suppliers o state:out-of-date
knowledge-not-adopted = { $count } archivos de la carpeta de conocimiento no son páginas
knowledge-not-adopted-limit = Este espacio de trabajo ya guarda 500 páginas.
knowledge-not-adopted-large = El archivo es demasiado largo para guardarlo como página.
knowledge-not-adopted-header = No se puede leer el bloque del principio del archivo.
knowledge-not-adopted-other-workspace = Es una copia de una página que pertenece a otro espacio de trabajo.

## Knowledge: embedded pages and links while typing (ADR-152)

knowledge-embed-from = De { $page }
knowledge-embed-open = Abrir la página
knowledge-embed-truncated = Esta parte es demasiado larga para mostrarla aquí. Abra la página para leer el resto.
knowledge-embed-section-missing = { $page } no tiene ningún encabezado llamado { $section }
knowledge-embed-repeated = { $page } ya se muestra más arriba
knowledge-embed-not-shown = { $page } no se muestra aquí. Ábrala para leerla.
knowledge-link-none = Ninguna página con ese nombre
knowledge-link-count = { $count } páginas coinciden

## Team knowledge (ADR-103, ADR-110)

team-share-dialog-pick = Elige una carpeta de un repositorio de GitHub o GitLab
team-share-dialog-address = O pega la dirección de la carpeta tal como la muestra GitHub o GitLab
team-share-dialog-address-invalid = Pega la dirección de una carpeta tal como la muestra GitHub o GitLab.
team-share-dialog-history = Lo que compartes se queda en el historial del repositorio, incluso si lo borras.
team-header = Conocimiento del equipo: { $folder }
team-available = { $facts ->
    [one] { $facts } hecho nuevo
   *[other] { $facts } hechos nuevos
 } y { $pages ->
    [one] { $pages } página
   *[other] { $pages } páginas
 } de { $people }
team-get = Obtener la memoria y las páginas de conocimiento de tu equipo
team-share = Compartir la memoria y las páginas de conocimiento de Ordin con tu equipo
team-share-what = Hechos, tipos de hecho, los enlaces entre ellos, de dónde procede cada hecho y las páginas de conocimiento. Tus conversaciones y tus propios documentos se quedan en este ordenador.
team-panel-label = Tu equipo
team-share-outcome = Tu parte de { $facts ->
    [one] { $facts } hecho
   *[other] { $facts } hechos
 } y { $pages ->
    [one] { $pages } página
   *[other] { $pages } páginas
 } está esperando tu aprobación en Necesita tu atención.
team-get-outcome = Se han recibido { $facts ->
    [one] { $facts } hecho
   *[other] { $facts } hechos
 } y { $pages ->
    [one] { $pages } página
   *[other] { $pages } páginas
 } de tu equipo.
team-nothing-to-share = No hay nada nuevo que compartir.
team-held-for-check = { $count ->
    [one] { $count } hecho espera a que lo revises
   *[other] { $count } hechos esperan a que los revises
}
team-check-keep = Conservarlo
team-not-taken-title = No incorporado
team-not-taken-file = No se pudo leer { $file }.
team-not-taken-fact = Un hecho compartido no se incorporó: parece una instrucción o incumple una regla.
team-shared-by = Compartido por { $name }, { $date }
team-cites-their-files = Cita archivos del ordenador de { $name }
team-folder-large = La carpeta de este equipo es muy grande; obtenerla puede tardar un rato.
team-stop = Dejar de compartir con el equipo
team-stop-confirm = ¿Dejar de compartir con el equipo? Todo se queda como está aquí y en la carpeta del equipo; ya no se ofrecen Compartir ni Obtener.
team-stop-verb = Dejar de compartir
team-busy-checking = Revisando el conocimiento de tu equipo…
team-busy-getting = Obteniendo lo que el equipo ha aprendido…
team-busy-sharing = Preparando lo que compartes…
team-also-reads = También lee
team-read-another = Leer el conocimiento de otro equipo…
team-read-dialog-intro = Los agentes de este espacio de trabajo usarán el conocimiento de este equipo. Nada de él se comparte con { $folder } a menos que lo adoptes.
team-read-verb = Empezar a leer
team-stop-reading = Dejar de leer
team-stop-reading-confirm = ¿Dejar de leer { $folder }? Su conocimiento sale de este espacio de trabajo. Lo que adoptaste de él se queda.
team-set-by-company = Fijado en tu configuración compartida
team-folder-counts = { $facts ->
    [one] { $facts } hecho
   *[other] { $facts } hechos
 } y { $pages ->
    [one] { $pages } página
   *[other] { $pages } páginas
 }
team-folder-no-access = Todavía no puedes abrir { $name }.
team-folder-review-not-required = { $name } está configurado para necesitar revisión, pero sus cambios no se revisan.
team-folder-review-cannot-tell = { $name } está configurado para necesitar revisión, pero Ordin no puede ver sus reglas de revisión con tu acceso.
team-workspace-large = Este espacio de trabajo ya tiene más de 100.000 hechos. Las búsquedas pueden ir más lentas; considera leer solo las partes de una carpeta que necesites.
team-adopted-from = Adoptado de { $folder }
team-changed-at-source = Cambiado en su origen desde que lo adoptaste
team-removed-at-source = Eliminado en su origen
team-from-folder = De { $folder }
team-read-only-page = Esta página pertenece a la carpeta de otro equipo. Adóptala para cambiarla.
team-no-own-folder = Este espacio de trabajo lee el conocimiento que nombra tu configuración compartida, pero no lo comparte en una carpeta de equipo.

## A team workspace (ScreensModule.md SM-TW-1 to SM-TW-12, ADR-121)

team-ws-share-whole = Compartir todo el espacio de trabajo
team-ws-share-whole-line = Solo el conocimiento de este espacio de trabajo se comparte con tu equipo.
team-ws-shared-with = Compartido con todos los que pueden abrir { $folder }.
team-ws-share-title = Compartir { $workspace } como espacio de trabajo de equipo
team-ws-results-label = Dónde se guardan los resultados
team-ws-results-team-folder = En la carpeta del equipo
team-ws-preview-places = Lugares que todos enlazarán, cada uno con su propio inicio de sesión: { $places }
team-ws-preview-no-places = Todavía no hay lugares enlazados.
team-ws-preview-stays = Se queda en este ordenador: { $names }
team-ws-preview-agents = Agentes
team-ws-agent-access = { $agent }, que puede { $access }
team-ws-preview-architecture = La arquitectura de este espacio de trabajo
team-ws-preview-architecture-not = La arquitectura de este espacio de trabajo no se incluye, porque otro espacio de trabajo también la usa. Puedes compartirla después en Arquitectura.
team-ws-preview-knowledge = { $facts ->
    [one] 1 hecho
   *[other] { $facts } hechos
 } y { $pages ->
    [one] 1 página
   *[other] { $pages } páginas
 }
team-ws-preview-register = Registro de arquitectura: { $name }
team-ws-preview-results = Los resultados se guardarán en { $place }
team-ws-share-intro = Todos los que pueden abrir esta carpeta podrán abrir este espacio de trabajo con los mismos lugares y agentes, ver sus resultados y ver lo que hizo cada persona. Tus conversaciones siguen siendo tuyas.
team-ws-share-verb = Compartir
team-ws-share-address = La dirección de un repositorio de GitHub o GitLab
team-ws-share-address-hint = Ordin guarda el espacio de trabajo en la raíz del repositorio. Un repositorio contiene un solo espacio de trabajo de equipo.
team-ws-share-address-invalid = Pega la dirección del repositorio, como https://github.com/team/space o git@github.com:team/space.git.
team-ws-share-looking = Consultando el repositorio…
team-ws-open-title = Abrir un espacio de trabajo de equipo
team-ws-open-address = Pega la dirección de la carpeta del equipo de GitHub o GitLab
team-ws-open-address-invalid = Pega la dirección del repositorio, como git@github.com:team/space.git, o la dirección de una carpeta tal como la muestra GitHub o GitLab.
team-ws-open-continue = Continuar
team-ws-open-name = Nombre en este ordenador
team-ws-open-name-in-use = Ya hay otro espacio de trabajo con este nombre. Elige otro.
team-ws-reach-no-access = No tienes acceso
team-ws-reach-sign-in = Inicia sesión para enlazar esto
team-ws-reach-not-set-up = No configurado en este ordenador
team-ws-reach-cannot-tell = No se puede comprobar ahora; Ordin lo intentará más tarde
team-ws-agent-already-here = Ya está en este ordenador
team-ws-agent-not-found = No está en tu biblioteca de agentes, así que no se añadirá
team-ws-open-intro = Al abrir, se enlazan estos lugares con tus propios inicios de sesión y se dan a estos agentes los accesos que se muestran. Tus conversaciones siguen siendo tuyas.
team-ws-open-verb = Abrir
# SM-TW-ER-1: a repository that holds no team workspace yet.
team-ws-start-intro = Este repositorio aún no contiene un espacio de trabajo de equipo. Crea uno aquí y cualquiera que pueda abrir el repositorio podrá unirse.
team-ws-start-verb = Crear espacio de trabajo de equipo
team-ws-start-read-only = Este repositorio aún no contiene un espacio de trabajo de equipo y solo puedes leerlo. Pide a alguien que pueda modificarlo que cree uno.
team-ws-busy-opening = Abriendo el espacio de trabajo de equipo…
team-ws-header = Espacio de trabajo de equipo: { $folder }
team-ws-proposed = Esperando tu aprobación para compartir
team-ws-place-no-access = { $place }: no tienes acceso
team-ws-place-removal-waits = Tu equipo quitó { $place }; se mantiene hasta que se envíen tus cambios en él.
team-ws-place-waiting = No se puede acceder a { $place } ahora; Ordin lo intentará más tarde.
team-ws-agent-not-here = { $agent } no está en este ordenador.
team-ws-results-in = Los resultados se guardan en { $place }
team-ws-change-results = Cambiar…
team-ws-results-here-only = Tus resultados se quedan en este ordenador: puedes leer este espacio de trabajo de equipo, pero no añadir nada.
team-ws-unsent-results = { $count ->
    [one] 1 resultado espera para compartirse
   *[other] { $count } resultados esperan para compartirse
 }
team-ws-grants-waiting = { $count ->
    [one] 1 cambio de tu equipo espera por ti
   *[other] { $count } cambios de tu equipo esperan por ti
 }
team-ws-grants-review = Revisar
team-ws-grant-new-agent = { $person } añadió { $agent }, que puede { $access }. ¿Permitir?
team-ws-grant-more-access = { $person } dio a { $agent } más acceso: ahora puede { $access }. ¿Permitir?
team-ws-access-change = leer y cambiar { $places }
team-ws-access-read = leer { $places }
team-ws-access-and = { $first }, y { $second }
team-ws-grant-left-out = Se omiten porque no puedes abrirlos: { $places }
team-ws-grant-allow = Permitir
team-ws-grant-decline = No permitir
team-ws-grant-allowed = Permitido. { $agent } puede usar lo que le dio tu equipo.
team-ws-grant-declined = No permitido. Nada cambió en este ordenador.
team-ws-activity-by = { $person } · { $agent }
team-ws-activity-you = Tú
team-ws-activity-untitled = Una tarea
team-ws-outcome-failed = No terminó
team-ws-outcome-stopped = Detenido
team-ws-result-not-here = Todavía no está en este ordenador. Obtén la memoria y las páginas de conocimiento de tu equipo para traerlo aquí.
team-ws-activity-replaced = El cambio de { $person } en { $subject } fue sustituido por el envío posterior de { $other }
team-ws-activity-not-shared = Todavía no compartido
team-ws-someone = Alguien
team-ws-says-it-was = (dice que fue { $person })
team-ws-activity-more = Mostrar anteriores
team-ws-activity-empty = Todavía no hay nada hecho aquí. Las tareas que tu equipo ejecute en este espacio de trabajo aparecerán aquí.
# SM-TS-1 to SM-TS-3: a team workspace through a team server.
team-ws-share-through = Compartir mediante
team-ws-share-through-repository = El repositorio del equipo
team-ws-share-through-server = Un servidor de equipo
team-ws-pick-team = Elige un equipo
team-ws-share-intro-server = Todas las personas de este equipo pueden abrir este espacio de trabajo con los mismos lugares y agentes, ver sus resultados y ver lo que ha hecho cada una. Tus conversaciones siguen siendo tuyas.
team-ws-open-from-server = Elige un espacio de trabajo de un servidor de equipo
team-ws-open-address-or = O pega la dirección de la carpeta del equipo de GitHub o GitLab
team-ws-through-repository = Compartido mediante el repositorio del equipo
team-ws-through-server = Compartido mediante el servidor de equipo { $server }
team-ws-move-to-server = Mover a un servidor de equipo…
team-ws-move-to-repository = Mover a un repositorio…
team-ws-move-title = Mover { $workspace }
team-ws-move-to-server-body = Todo lo que comparte el equipo se copia al servidor de equipo, y los ordenadores de tu equipo lo siguen solos. El repositorio conserva su copia, con una nota que indica adónde fue el espacio de trabajo.
team-ws-move-to-repository-body = Todo lo que comparte el equipo se copia al repositorio, y los ordenadores de tu equipo lo siguen solos en cuanto puedan abrirlo. El servidor de equipo conserva su copia, marcada como movida.
team-ws-move-verb = Mover
team-ws-moving = Moviendo el espacio de trabajo…
team-ws-moved = Movido. Los ordenadores de tu equipo lo siguen solos.
team-server-team = { $team } · { $server }
team-server-role-owner = { $team }: eres propietario
team-server-role-member = { $team }: eres miembro
team-server-role-reader = { $team }: puedes leer
knowledge-sources-open = Fuentes de conocimiento…
knowledge-sources-title = Fuentes de conocimiento de { $team }
knowledge-sources-intro = El servidor del equipo lee estos lugares. Todo el equipo recibe respuestas de todos ellos.
knowledge-sources-none = Todavía no hay fuentes de conocimiento.
knowledge-source-reading = Leyéndose por primera vez
knowledge-source-ready = { $count ->
    [one] 1 documento
   *[other] { $count } documentos
  }
knowledge-source-refused = Ya no se puede abrir, así que no se usa nada de ella en las respuestas
knowledge-source-unreachable = No responde en este momento; las respuestas usan lo leído antes
knowledge-source-left-out = { $count ->
    [one] Se ha omitido 1 documento
   *[other] Se han omitido { $count } documentos
  }
knowledge-source-stated = { $person } indicó que todos pueden leerla, { $time }
knowledge-source-add = Añadir una fuente…
knowledge-source-add-title = Añadir una fuente para { $team }
knowledge-source-add-verb = Añadir
knowledge-source-kind = Tipo
knowledge-source-kind-git = Repositorio de Git
knowledge-source-kind-confluence = Espacio de Confluence
knowledge-source-git-address = Dirección del repositorio, que empieza por https
knowledge-source-git-branch = Rama
knowledge-source-confluence-address = Dirección del sitio de Confluence, que empieza por https
knowledge-source-confluence-space = Clave del espacio
knowledge-source-credential = Nombre del inicio de sesión del servidor, si es privada
knowledge-source-credential-hint = Quien gestiona el servidor añade allí el inicio de sesión y te dice su nombre.
knowledge-source-everyone = Todas las personas de este equipo, ahora y más adelante, pueden leerla entera
knowledge-source-remove = Quitar…
knowledge-source-remove-named = Quitar { $source }…
knowledge-source-remove-title = ¿Quitar { $source }?
knowledge-source-remove-body = El servidor del equipo borra todo lo que leyó de ella. En la propia fuente no cambia nada.
knowledge-source-remove-verb = Quitar
team-ws-leave = Salir del espacio de trabajo de equipo
team-ws-leave-title = ¿Salir de { $workspace }?
team-ws-leave-body = Se queda en este ordenador como tu propio espacio de trabajo, con todo lo que contiene. Dejas de compartir con el equipo y de recibir lo que comparten. No cambia nada en la carpeta del equipo.
team-ws-leave-verb = Salir
team-ws-left = Has salido del espacio de trabajo de equipo. Todo sigue aquí.
team-ws-error-folder-taken = Este repositorio ya contiene un espacio de trabajo de equipo. Ábrelo con Abrir un espacio de trabajo de equipo… en su lugar.
team-ws-problem-results-no-access = No puedes abrir el lugar donde el equipo guarda los resultados, así que tus resultados se quedan en este ordenador.
team-ws-problem-result-too-large = { $file } es demasiado grande para compartirse; se queda en este ordenador.
team-ws-problem-result-kept = Un compañero guardó un resultado con el mismo nombre, así que se conservan ambos; el tuyo ahora es { $file }.
team-ws-problem-result-not-taken = No se trajo el { $file } de un compañero porque el tuyo tiene el mismo nombre. Cambia el nombre del tuyo y vuelve a obtener la memoria y las páginas de conocimiento de tu equipo.
team-ws-problem-description = No se pueden leer los ajustes de este espacio de trabajo de equipo, así que los últimos cambios de tu equipo no se incorporaron.
team-ws-problem-format-newer = Este espacio de trabajo de equipo necesita una versión más reciente de ordin para incorporar los últimos cambios de tu equipo.
team-ws-problem-name-in-use = Tu equipo renombró este espacio de trabajo, pero otro espacio de trabajo de aquí ya tiene ese nombre.

## Slack channel screen (ADR-102)

slack-link-kept-from = Mensajes del { $date }, cuando lo enlazaste
slack-link-older-not-read = No se leyeron algunos mensajes antiguos.
slack-link-no-access = Ya no estás en #{ $channel }, así que Ordin no puede leerlo.
slack-ordin-reads = Dejar que Ordin lea los mensajes nuevos
slack-ordin-reads-note = Ordin lee los mensajes nuevos mientras Ordin está abierto y te pregunta antes de publicar.
slack-message-instruction-note = Este mensaje pide a ordin que haga algo. Se muestra solo como información.

## Jira pieces (ADR-106)

jira-add-to-workspace = Incidencia de Jira…
jira-add-paste = Pega la dirección de la incidencia desde Jira
jira-add-search = O busca tus incidencias de Jira
jira-add-none = Ninguna incidencia coincide.
jira-add-not-connected = Conecta Jira en Ajustes para enlazar una incidencia.
handover-jira-issue-label = ¿Qué incidencia?
handover-jira-issue-new = Se creará una incidencia nueva en { $project }
handover-jira-use-existing = Usar una incidencia existente…
jira-item-changed = Cambiado en Jira, { $time }
jira-item-bring-in = Traer la versión nueva

## Chosen here (SPEC-GAP-6): words the spec draws but gives no id for

engineering-editor-title = Editor de código
engineering-changes-title = Cambios pendientes
engineering-terminal-title = Terminal
engineering-terminal-tab = Terminal: { $repository }
engineering-settings-title = Ajustes del proyecto
engineering-save = Guardar
engineering-editor-failed = No se pudo abrir el editor de código. Cierra este archivo y vuelve a abrirlo; si sigue fallando, reinicia ordin.
engineering-discard-edits = Descartar mis cambios
engineering-keep-yours = Conservar el mío
engineering-commit-message = Mensaje para esta confirmación
engineering-commit-and-push = Confirmar y subir
engineering-check-remove = Quitar
engineering-tests-passed = Pruebas superadas
engineering-tests-failed = Pruebas fallidas
check-running = Comprobando…
check-fix-it = Corregirlo
check-ask-ordin-to-fix = Pedir a { $coordinator } que lo corrija
check-change-it-yourself = Cambiarlo tú mismo
check-ask-ordin-text = Revisar encontró un problema con { $subject }: { $finding } ¿Puedes corregirlo?
check-asked-ordin = Enviado a Ordin; la respuesta está en la conversación.
# The Checker's findings (Checker.md step 40, CHK-MSG-1); $part is the part's name.
check-part-invalid = { $part } no supera una de las comprobaciones de ordin.
check-parts-disagree = Dos partes de este agente dicen cosas distintas sobre { $what }: { $part_a } y { $part_b }.
check-choose-packs = Elige qué { $class } usa este agente cuando el espacio de trabajo no lo indica.
check-format-cannot-hold = El formato { $format } no puede contener { $what }, así que se omitiría.
check-no-place-in-agent = { $what } no tiene cabida en un agente de ordin.
check-whole-repository = Comprobado con todo el repositorio { $repository }.
check-agent-would-not-pass = { $agent } ya no superaría sus comprobaciones: { $reason }
check-trust-needs-it-approval = { $tool } ejecuta un programa en este ordenador que la política de tu organización no ha aprobado.
check-tool-not-allowed = { $tool } no es una de las herramientas que permite tu organización.
check-job-not-covered = Ninguna tarea hace el trabajo «{ $job }».
check-name-collision = Ya hay otro agente aquí llamado «{ $name }».
check-task-name-not-verb = La tarea «{ $task }» debería llamarse según lo que hace, empezando por un verbo como «Resumir».
check-task-form-invalid = La tarea «{ $task }» no puede mostrar su formulario: sus campos o el texto que los usa no coinciden.
check-text-too-long = { $field } es demasiado largo.
check-date-ambiguous = { $field } tiene una fecha que se puede leer de dos formas. Escríbela como 2026-01-31.
check-borrowed-unreachable = { $part } viene de un repositorio al que no pueden acceder las personas que usan este agente.
check-borrowed-apm-unsupported = { $count ->
    [one] Una parte prestada no se puede conservar en el formato APM.
   *[other] { $count } partes prestadas no se pueden conservar en el formato APM.
}
check-bare-command-name = Escribe el comando «{ $command }» con el nombre de su agente delante, para que no se confunda con el de otro agente.
check-publish-gate-not-met = Este agente todavía no se puede publicar: { $reason }
check-installed-part-gone = { $part } ya no está en su repositorio.
check-installed-part-withdrawn = Se ha retirado { $part }.
check-withdrawal-invalid = La retirada de { $part } no se puede hacer tal como está escrita.
check-agent-stops = { $agent } dejaría de funcionar.
check-vocabulary-term-cited = «{ $term }» lo siguen usando { $parts }.
check-vocabulary-status-fixed = «{ $term }» es uno de los estados fijos de ordin y no se puede retirar.
check-lifecycle-invalid = { $part } tiene un estado que ordin no reconoce.
agents-made-of = De qué está hecho { $agent }
# SM-AG-1 to SM-AG-3: remove an agent, and accept or decline its update.
agent-remove = Quitar { $agent }…
agent-remove-title = ¿Quitar { $agent } de este espacio de trabajo?
agent-remove-body = { $agent } dejará de funcionar en este espacio de trabajo. Los demás espacios de trabajo que lo usen lo conservan.
agent-remove-verb = Quitar
agent-removed = { $agent } se ha quitado de este espacio de trabajo.
agent-update-heading = Hay una versión nueva de { $agent } lista.
agent-update = Actualizar
agent-update-decline = Ahora no
agent-update-change-unknown = Algo sobre lo que puede hacer ha cambiado.
may-do-tool-added = Ahora puede usar { $name }.
may-do-tool-removed = Ya no puede usar { $name }.
may-do-read-added = Ahora puede leer más que antes.
may-do-read-removed = Ya no puede leer parte de lo que antes podía.
may-do-connection-added = Ahora puede conectarse a { $name }.
may-do-connection-removed = Ya no puede conectarse a { $name }.
may-do-policy-changed = Ha cambiado lo que puede hacer sin preguntar.
may-do-declaration-changed = Ha cambiado lo que dice que hace.
may-do-authority-changed = Ha cambiado cuánto puede decidir.
fixed-show-more = Mostrar más
fixed-back = Atrás
fixed-nothing-here = Todavía no hay nada aquí.
# SM-EM-1: the empty Agents and Knowledge screens say what to do.
agents-none-yet = Todavía no hay agentes en este espacio de trabajo. Pídele a Ordin que busque uno para el trabajo.

## The agent library (SM-AL-1 to SM-AL-4)
library-title = Biblioteca de agentes
library-browse = Explorar la biblioteca de agentes
library-from = De: { $from }
library-suggested = Ordin sugiere este
library-uses = Usa: { $uses }
library-add = Añadirlo
library-adding = Añadiendo { $agent }…
library-added = { $agent } se ha añadido a este espacio de trabajo. Dile a Ordin en la conversación que siga adelante.
library-already-added = Ya añadido a este espacio de trabajo.
library-in-workspace = Añadido a este espacio de trabajo
library-unavailable = Este agente no se puede configurar para este espacio de trabajo.
library-needs-approval = Este agente necesita aprobación en tu configuración compartida antes de poder añadirse.
library-unsafe = No se pudo añadir este agente de forma segura.

## Who may use which folder (SM-FA-1, SM-FA-2)
folder-access-heading = Lo que puede usar
folder-access-agents-heading = Qué agentes pueden usarla
folder-access-none = No puede usar
folder-access-read = Puede leer
folder-access-read-and-change = Puede leer y cambiar
knowledge-none-yet = Todavía no hay páginas. Pídele a Ordin que escriba una, o guarda lo que aprenda.
knowledge-title = Título
knowledge-body = Contenido
# The page's kind and one-sentence summary (Open Knowledge Format `type` and `description`).
knowledge-type = Tipo de página
knowledge-type-explanation = Explicación
knowledge-type-how-to = Cómo hacerlo
knowledge-type-decision = Decisión
knowledge-type-reference = Referencia
knowledge-type-glossary = Glosario
knowledge-description = Resumen en una frase
knowledge-description-hint = Se muestra en las listas y los resultados de búsqueda. Hasta 200 caracteres.
knowledge-details-show = Mostrar los detalles de la página
knowledge-details-hide = Ocultar los detalles de la página
knowledge-edit = Editar
knowledge-remove = Quitar…
knowledge-remove-title = ¿Quitar “{ $title }”?
knowledge-remove-body = La página sale de este espacio de trabajo y pasa a la Papelera de este ordenador, desde donde aún puedes recuperarla.
knowledge-remove-verb = Quitar
knowledge-removed = Se ha quitado “{ $title }”.
# A knowledge page's ⋯ menu: Export (ScreensModule.md SM-KN-3; amended January 2026; user decision; Approved by
# the user January 2026). The file is saved on this computer where the person chooses.
knowledge-export-pdf = Exportar como PDF…
knowledge-export-docx = Exportar como Word…
knowledge-exported = “{ $title }” se ha guardado.
knowledge-undo-remove = Deshacer
knowledge-link-it = Enlazarla
knowledge-dismiss = Descartar
knowledge-show-them = Mostrarlas
team-error-unreachable = No se puede acceder ahora al conocimiento de tu equipo.
team-error-sign-in = Inicia sesión de nuevo para acceder al conocimiento de tu equipo.
team-error-read-only = Puedes leer el conocimiento de este equipo, pero no añadir nada.
slack-open-in-slack = Abrir en Slack
slack-remove-from-workspace = Quitar de este espacio de trabajo
slack-remove-confirm = ¿Quitar este canal del espacio de trabajo?
jira-add = Añadir
jira-open-settings = Abrir Ajustes › Jira

# ---- Catch-up of words (ScreensModule.md, New messages) ------------------------------
memory-page-gone = De una página que ya no está aquí
doc-glance = Cambiado el { $date } · { $who }
doc-origin-person = guardado por ti
doc-origin-agent = cambiado por un agente
doc-origin-app = cambiado en { $app }
doc-open-in-app = Abrir en su aplicación
# SM-PDF-1 (amended January 2026, user decision): a PDF is drawn in the page, page by page.
doc-pdf-loading = Abriendo el PDF…
doc-pdf-failed = Este PDF no se puede mostrar aquí. Ábrelo en su aplicación desde su menú ⋯.
doc-pdf-page = Página { $page } de { $total }
doc-pdf-zoom-in = Acercar
doc-pdf-zoom-out = Alejar
doc-pdf-zoom = { $percent }%
doc-pdf-more-pages = Solo se muestran las primeras { $shown } de { $total } páginas.
# SM-NS-4 (amended January 2026, user decision): where the document lives, under its name.
doc-location = En { $location }
# SM-PV-1: a preview of kind `none` (no thumbnail and no text for this kind on this computer).
doc-no-preview = No hay vista previa de este tipo de archivo. Se abre en su propia aplicación.
# SM-HP-2: an HTML file drawn as a page, or as its source.
doc-show-source = Mostrar el código fuente
doc-show-page = Mostrar la página
# SM-DG-8: the viewer could not draw a draw.io diagram, or did not answer within 10 s.
doc-diagram-not-drawn = Este diagrama no se puede dibujar aquí. Se abre en su propia aplicación.
doc-no-editor = No hay editor para este tipo de archivo. ¿Abrirlo en tu aplicación habitual?
doc-open-usual-app = Abrir en tu aplicación habitual
doc-cut = Solo se muestra el principio de este documento.
doc-versions = Versiones
doc-version-line = Versión { $version } · { $date } · { $who }
doc-restore = Restaurar
doc-restore-title = ¿Volver a la versión { $version }?
doc-restore-body = El documento vuelve a esta versión.
doc-published-as = Publicado como ({ $count })
doc-copy-kept = Copia mantenida al día
doc-edit = Editar
doc-save = Guardar
doc-cancel = Cancelar
# The what-you-see editor used wherever a person writes formatted text (SM-NS-4.6; UX guidelines, Writing).
editor-toolbar = Formato para { $name }
editor-heading = Título
editor-bold = Negrita
editor-italic = Cursiva
editor-bullets = Lista con viñetas
editor-numbers = Lista numerada
editor-link = Enlace
editor-quote = Cita
editor-table = Tabla
editor-undo = Deshacer
editor-redo = Rehacer
editor-placeholder = Empieza a escribir…
editor-kept = Se conserva tal como se escribió — esta parte no se puede cambiar aquí
editor-link-address = Dirección del enlace
editor-link-apply = Aplicar
editor-link-remove = Quitar enlace
editor-link-cancel = Cancelar
editor-link-invalid = Usa una dirección web (https://…) o una dirección de correo.
# A toolbar button's tooltip with its shortcut: "Bold (⌘B)" on a Mac, "Bold (Ctrl+B)" elsewhere.
editor-tip = { $name } ({ $keys })
editor-heading-normal = Texto normal
editor-heading-1 = Título 1
editor-heading-2 = Título 2
editor-heading-3 = Título 3
editor-shortcuts = Atajos de teclado
editor-shortcuts-close = Cerrar
# A Mermaid diagram in the editor (SM-MM-5, SM-MM-10).
editor-diagram = Diagrama
editor-diagram-tip = Haz clic para cambiar el texto del diagrama
editor-diagram-text = Texto del diagrama
# A linked Confluence page edited in its own format (SM-CE-7).
editor-kept-piece = Confluence { $name }
editor-diagram-unavailable = Este diagrama no se puede mostrar aquí.
doc-edit-not-exact = Esta página no se puede editar aquí sin cambiar partes de ella. Edítala en Confluence.
edit-not-saved-format = Esta página no se pudo guardar como página de Confluence. No se guardó nada: deshaz el último cambio e inténtalo de nuevo.
# Leaving the editor (amended January 2026, user decision): Done saves and goes back to reading; Cancel goes
# back without saving, asking first when something was changed. Escape is Cancel.
edit-done = Listo
edit-cancel = Cancelar
edit-saving = Guardando…
edit-discard-title = ¿Descartar tus cambios?
edit-discard-verb = Descartar
edit-keep-editing = Seguir editando
doc-saved-not-sent = Cambiado por ti; aún no enviado de vuelta
doc-send-back = Enviar de vuelta…
doc-send-back-summary = Qué cambió
doc-send-back-send = Enviar
doc-send-back-sent = Esperando tu aprobación para enviarlo de vuelta.
doc-discard-question = ¿Descartar tus cambios?
doc-discard-verb = Descartar cambios
doc-keep-changing = Seguir cambiando
doc-move-to-bin = Mover a la Papelera…
doc-bin-title = ¿Mover “{ $name }” a la Papelera?
doc-bin-body = El archivo va a la papelera de tu ordenador (o a la Papelera del sistema), no a la de esta aplicación, que solo lista espacios de trabajo. Puedes deshacerlo justo después en el árbol.
doc-bin-verb = Mover a la Papelera
workflow-imported-band = Importado: todavía no guardado
workflow-save-to-workspace = Guardar en este espacio de trabajo
workflow-discard = Descartar
workflow-imported-note-text = Importado desde un archivo
workflow-asks-for = Pide
workflow-agents = Agentes
workflow-steps = Pasos
workflow-limits = Límites
workflow-versions = Versiones
workflow-agent-missing = No está en este espacio de trabajo
workflow-agent-other-version = Hay otra versión instalada aquí
workflow-version-line = Versión { $version } · { $date } · { $note }
workflow-restore = Restaurar
workflow-run = Ejecutar…
workflow-change = Cambiar
workflow-duplicate = Duplicar…
workflow-export = Exportar…
workflow-rename = Renombrar…
workflow-remove = Quitar…
workflow-run-missing-agent = Un agente que usa este flujo no está en este espacio de trabajo.
workflow-rename-field = Nuevo nombre para el flujo
workflow-rename-verb = Renombrar
workflow-rename-empty = Pon un nombre al flujo.
workflow-renamed-from = Renombrado desde “{ $name }”.
workflow-copy-of = Copia de { $name }
workflow-duplicate-to = Espacio de trabajo
workflow-duplicate-verb = Duplicar
workflow-export-note = El archivo contiene los pasos, los nombres de los agentes y los límites. No contiene documentos, enlaces, acceso a carpetas ni historial.
workflow-remove-title = ¿Quitar el flujo “{ $name }”?
workflow-remove-body = El flujo y sus versiones de este equipo se eliminan. Sus agentes, sus ejecuciones anteriores del historial y cualquier copia ya compartida se mantienen.
# SM-WF-2 to SM-WF-5: workflows in the tree, and importing a workflow file.
tree-workflow = { $name }, flujo
tree-workflow-shared = { $name }, flujo, compartido en { $origin }
workflow-shared-in = Compartido en { $origin } — { $repository } › { $folder }
tree-workflow-draft = { $name }, flujo, sin guardar todavía
tree-workflow-draft-mark = sin guardar todavía
workflow-import = Importar flujo…
workflow-import-too-large = Este archivo es demasiado grande para ser un flujo.
workflow-found = Flujos en repositorios vinculados…
workflow-move-up = Subir
workflow-move-down = Bajar
workflow-remove-step = Quitar paso
workflow-change-note = Qué ha cambiado
workflow-saved-as = Guardado como versión { $version }
workflow-show-diagram = Mostrar como diagrama
workflow-show-list = Mostrar como lista
workflow-diagram-note = Para leer. La lista numerada es el mismo flujo; cámbialo ahí.
workflow-diagram-name = Diagrama del flujo { $name }
workflow-diagram-carry-on = continuar
workflow-diagram-key = Leyenda del diagrama
workflow-key-agent = Paso de agente
workflow-key-ask = Te pregunta primero
workflow-key-if = Si — lo decide la aplicación o Ordin
workflow-key-me = Pregúntame — tu respuesta decide
workflow-key-each = Para cada uno
workflow-key-until = Repetir hasta
workflow-key-call = Ejecutar otro flujo
workflow-uses-step = resultado del paso { $step }
workflow-block-if = Si { $words }
workflow-block-ask-me = Pregúntame: { $words }
workflow-block-for-each = Para cada elemento de { $list } — como máximo { $max } elementos
workflow-block-repeat = Repetir hasta “{ $words }” — como máximo { $max } veces
workflow-block-run = Ejecutar el flujo “{ $name }”
workflow-check-list-has-items = la lista tiene elementos
workflow-check-step-failed = el paso { $step } ha fallado
workflow-check-check-found-shortfall = la comprobación ha encontrado algo que falta
workflow-check-document-changed = el documento ha cambiado
workflow-uses = usa: { $uses }
workflow-uses-item = el elemento
workflow-asks-first = Te pregunta primero
workflow-ordin-checks = Ordin comprueba el resultado
workflow-if-fails-skip = Si falla: saltarlo y continuar
workflow-if-fails-ask = Si falla: pregúntame
workflow-same-time = A la vez
workflow-decided-by-ordin = lo decide Ordin, a partir de estas palabras
workflow-decided-by-app = lo decide la aplicación
workflow-path-empty = Continuar con el siguiente paso
workflow-add = Añadir…
workflow-add-agent = Un paso de agente — pregúntale a Ordin
workflow-add-agent-ask = Añade un paso a este flujo que
workflow-add-if = Si… / si no
workflow-add-ask-me = Pregúntame…
workflow-add-for-each = Para cada uno…
workflow-add-repeat = Repetir hasta…
workflow-add-run = Ejecutar otro flujo…
workflow-path-yes = Sí
workflow-path-otherwise = Si no
workflow-decided-by = Lo decide
workflow-add-choice = Añadir una opción
workflow-remove-block = Quitar bloque
workflow-remove-block-question = ¿Quitar este bloque y los pasos que contiene?
workflow-keep-block = Mantenerlo
workflow-shared-band = Compartido en { $origin } — { $repository } › { $folder }, versión de { $date } por { $by }
workflow-changed-here = Cambiado aquí — aún no enviado de vuelta.
workflow-send-back = Enviar de vuelta…
workflow-keep-own = Mantenerlo como mío
workflow-sent-back = Enviado para tu aprobación.
workflow-newer = Hay una versión más reciente en { $origin }.
workflow-newer-both = Tú también lo has cambiado aquí. Usar la versión más reciente sustituye tu cambio.
workflow-use-newer = Usar la versión más reciente
workflow-share = Compartir…
workflow-share-note = Compártelo como archivo en una carpeta de repositorio. Cualquiera que pueda abrir el repositorio puede añadirlo a su propio espacio de trabajo; el Ordin de cada persona lo revisa antes.
workflow-share-folder = Carpeta del repositorio
workflow-share-folder-line = { $origin } — { $repository } › { $folder }
workflow-share-verb = Compartir…
workflow-share-asks = Compartir pide tu aprobación antes.
workflow-share-sent = Enviado para tu aprobación.
workflow-share-no-folder = Este espacio de trabajo no vincula ninguna carpeta de repositorio para flujos.
workflow-found-title = Flujos en repositorios vinculados
workflow-found-where = { $origin } — { $repository } › { $folder }
workflow-found-company = Flujos compartidos
workflow-found-changed = Cambiado por { $by } el { $date }
workflow-found-add = Añadir…
workflow-found-none = No hay archivos de flujo en los repositorios vinculados.
draft-agent-title = Borrador de agente: { $name }
draft-band-draft = Borrador — solo tú puedes verlo
draft-band-waiting = Esperando revisión en GitHub
draft-band-changes-asked = Se han pedido cambios
draft-band-approved-not-signed = Aprobado en GitHub — aún sin firmar
draft-band-published = Publicado
draft-next = Siguiente
draft-next-fix = { $count ->
    [one] Corregir 1 comprobación
   *[other] Corregir { $count } comprobaciones
}
draft-next-rehearse = Ensayar
draft-try = Probarlo aquí — solo tú
draft-publish = Publicar…
draft-checked-line = Reglas fijas, la misma respuesta siempre. Ningún agente decide estas.
draft-passed = { $count } superadas
draft-tidied = ordin ha pulido { $count } cosas en la redacción
draft-what-it-is = Qué es
draft-will = Hará
draft-wont = No hará
draft-needs = Necesita
draft-tasks = Sus tareas
draft-publish-to = Publicar en
draft-discard = Descartar
draft-discard-title = ¿Descartar el borrador “{ $name }”?
draft-discard-body = El borrador y los resultados de sus ensayos se eliminan. No se ha publicado nada, así que nadie más se ve afectado.
draft-rehearsal-result = { $passed } de { $total } situaciones superadas
draft-expectation-met = Superada
draft-expectation-not-met = Fallida
draft-reviewer-opinion = Opinión del agente revisor — viene de un modelo, así que no aprueba ni suspende nada
draft-send-change = Enviar el cambio…
draft-part-title = Borrador de parte: { $name }
draft-part-used-by = Cambiarla cambia { $count } agentes una vez publicada: { $names }
draft-part-how-to-write = Cómo escribirla
draft-part-changes-what = ¿Cambia lo que hace la parte?
draft-part-correction = No, es una corrección
draft-part-yes = Sí
repo-parts-title = Partes de { $name }
repo-parts-switch = Repositorio de agentes:
repo-tab-parts = Partes
repo-tab-words = Palabras
repo-tab-layout = Diseño
repo-tab-health = Estado
repo-apm-note = { $name } está en formato APM, así que ordin puede retirar partes de él pero no cambiarlas.
repo-parts-search = Buscar en las partes
repo-show-in-use = En uso
repo-show-not-for-new = No para agentes nuevos
repo-show-withdrawn = Retirada
repo-state-current = En uso
repo-state-not-for-new = No para agentes nuevos
repo-state-withdrawn = Retirada
repo-state-not-offered = Leída, no ofrecida
repo-read-it = Leerla
repo-ask-about-part = Preguntar a Ordin sobre esta parte
repo-used-by = Usada por
repo-history = Historial de esta parte
repo-more = Más
repo-withdraw = Retirar…
repo-new-part = Nueva parte…
repo-health-checked = Revisado { $time }, después de la última actualización.
repo-health-unused = No la usa ningún agente
repo-health-look-alike = Se parecen
repo-health-shared-identifier = Mismo nombre en dos repositorios
repo-health-broken-reference = Usa una parte que no se encuentra
repo-health-used-deprecated = Se usa aunque no es para agentes nuevos
repo-health-used-withdrawn = Se usa aunque está retirada
repo-health-uncited-term = Palabras que ninguna parte usa
repo-health-journey-not-offered = Ciclos de vida no ofrecidos
repo-health-line = El estado sugiere; no decide nada.
withdraw-title = Retirar { $name }
withdraw-used-by = Estos agentes se detendrán en cada equipo que los use una vez publicado esto:
withdraw-reason = ¿Por qué se retira?
withdraw-replace = Sustituir por
withdraw-verb = Retirar…
handover-screen-title = Traspasado a ti: { $title }
handover-screen-from = De { $name }, { $time }
handover-screen-stage = Etapa: { $stage }
handover-screen-arrived = { $done } de { $total } traspasados.
handover-drafted-by-ordin = Redactado por Ordin
handover-line-instruction = Esta línea pide a un agente que haga algo. Los agentes no la seguirán.
handover-results = Qué se traspasa
handover-checked-by = Revisado por el ordin de { $name }
handover-accept = Aceptar e iniciar
handover-accept-question = ¿Iniciar un espacio de trabajo nuevo para esto o usar uno que ya tengas?
handover-accept-new = Espacio de trabajo nuevo
handover-return = Devolver a { $name }…
handover-return-why = ¿Por qué lo devuelves?
handover-return-option = { $name } — { $stage } (ronda { $round })
handover-take-back = Recuperarlo…
handover-take-back-title = ¿Recuperar el traspaso a { $name }?
handover-take-back-verb = Recuperarlo
handover-remind = Recordar a { $name }…
handover-state-draft = Borrador
handover-state-sent = Esperando a { $name }
handover-state-seen = Visto por { $name }
handover-state-accepted = Aceptado por { $name }
handover-state-sent-back = Devuelto por { $name }
handover-state-taken-back = Recuperado
lifecycle-title = Ciclo de vida: { $name }
lifecycle-readable-note = Muestra los traspasos en los lugares que puedes leer.
lifecycle-handover-count = { $count ->
    [one] 1 traspaso
   *[other] { $count } traspasos
}
lifecycle-you-are-here = Estás aquí
lifecycle-stage-agent = Agente: { $agent }
lifecycle-stage-hands-over = Traspasa: { $what }
lifecycle-none = Este espacio de trabajo no sigue ninguna etapa de un ciclo de vida.
import-title = Importar un agente o una parte
import-what-ordin-reads = Agentes creados en ordin, paquetes APM y configuraciones de Claude Code y GitHub Copilot.
import-what = ¿Qué vas a importar?
import-agent = Un agente
import-part = Una parte
import-part-kind = ¿Qué tipo de parte es?
import-which-repository = ¿Para qué repositorio de agentes es?
import-choose-folder = Elegir una carpeta…
import-verb = Importar
installed-files-title = De qué está hecho { $agent }
installed-files-note = Solo lectura. ordin las generó a partir del agente; para cambiarlas, cambia el agente.
installed-files-tree = Los archivos de { $agent }
installed-files-choose = Elige un archivo para leerlo.
installed-files-open-all = Abrir todas las carpetas
installed-files-close-all = Cerrar todas las carpetas
installed-files-copy = Copiar el texto
installed-files-copied = Copiado
installed-files-cut = Solo se muestra el inicio de este archivo.
installed-files-details = Detalles
installed-files-show = Mostrar los archivos instalados
installed-files-hide-tree = Ocultar los archivos
installed-files-show-tree = Mostrar los archivos
email-link-note = Ordin y los agentes que permitas pueden leer estos mensajes. Nada se envía sin ti.
email-list-empty = Todavía no hay mensajes aquí.
email-cc = Cc
email-hidden-text = Este mensaje contiene texto oculto, que no se muestra.
email-cut = Solo se muestra el inicio de este mensaje.
email-discard-body = El borrador se elimina de este equipo. No se ha enviado nada.
email-sent = Enviado. Está en tu carpeta de enviados.
email-not-sure = No está claro que se haya enviado. No está en tu carpeta de enviados, pero puede que sí se haya enviado. Revísalo en tu aplicación de correo.
part-page-from = De: { $name }
part-page-from-ordin = De: ordin
part-page-details = Detalles
part-page-used-by = Usada por

# Team knowledge: adopt, describe and the recall check (ScreensModule.md, ADR-110 table)
team-item-elsewhere = { $file } ya está aquí desde otra carpeta, así que no se ha vuelto a incorporar.
team-description-not-taken = No se ha usado la descripción de la carpeta: parece una instrucción o puede contener datos personales.
team-describe = Describir esta carpeta…
team-describe-help = Una descripción breve ayuda a las personas y a los agentes a saber qué contiene esta carpeta. Se comparte la próxima vez que compartas.
team-adopt = Adoptar en { $folder }…
team-adopt-title = Adoptar en { $folder }
team-adopt-from = De { $folder }, compartido por { $name }
team-adopt-help = Puedes cambiar antes el texto, por ejemplo para convertirlo en una regla para todos. Se comparte la próxima vez que compartas.
team-adopt-verb = Adoptar
team-adopted = Adoptado. Se comparte la próxima vez que compartas.
team-adopt-again = Adoptar de nuevo
team-keep-as-is = Mantener tal cual
team-check-recall = Comprobar lo bien que ordin encuentra este conocimiento
team-busy-checking-recall = Comprobando lo bien que ordin encuentra este conocimiento…
team-recall-result = { $folder }: encuentra el { $percent } % de los hechos esperados entre sus 5 primeras respuestas, en { $checks } preguntas
team-recall-no-checks = Ninguna carpeta tiene aún preguntas que comprobar.

# Part kinds in plain words (ids from AgentModel.md; text chosen here, from each id's own words)
part-kind-ability = Habilidad
part-kind-agent = Agente
part-kind-code-workflow = Flujo de código
part-kind-group-of-abilities = Grupo de habilidades
part-kind-hand-over = Traspaso
part-kind-language = Idioma
part-kind-lifecycle = Ciclo de vida
part-kind-memory-rules = Reglas de memoria
part-kind-not-offered = No ofrecida
part-kind-reference-material = Material de referencia
part-kind-rehearsal-checks = Comprobaciones de ensayo
part-kind-result-must-hold = El resultado debe cumplirse
part-kind-role = Rol
part-kind-rule = Regla
part-kind-task = Tarea
part-kind-tool = Herramienta
part-kind-way-of-working = Forma de trabajar
part-kind-words = Palabras
part-kind-working-mode = Modo de trabajo
part-kind-working-practice = Práctica de trabajo
part-kind-writing-guide = Guía de redacción
part-kind-writing-style = Estilo de redacción

## Facts as a thing, a word and a value; words; conflicts; what Ordin read; the memory diagram
## (ScreensModule.md SM-SF-13 to SM-SF-24).
memory-value-yes = sí
memory-value-no = no
memory-older-note = Nota anterior
memory-older-note-help = Se guardó antes de que Ordin escribiera cada hecho como una cosa, un tipo de hecho y un valor. Ordin lo sigue usando.
# Grouping, search, filters and topics (ScreensModule.md SM-SF-27; amended January 2026 (user decision; Approved by the user January 2026)).
memory-group-by = Agrupar por
memory-group-by-thing = Cosa
memory-group-by-kind = Tipo de hecho
memory-group-by-source = Origen
memory-group-by-added-by = Añadido por
memory-group-by-topic = Tema
memory-group-title = { $name } ({ $count })
memory-group-no-thing = No es sobre una cosa
memory-group-no-topic = Sin tema
memory-group-show-more = Mostrar { $count } más
memory-groups-show-more = Mostrar más grupos
memory-added-by-you = Tú
memory-added-by-ordin = Ordin
memory-added-by-team = Tu equipo
memory-added-by-an-agent = Un agente
memory-facts-search = Buscar hechos
memory-facts-search-loaded = Buscando entre los { $count } hechos cargados hasta ahora. Carga más hechos para buscar más allá.
memory-facts-none-match = Ningún hecho coincide.
memory-facts-load-more = Cargar más hechos
memory-filters = Mostrar solo
memory-filter-conflicts = Con conflictos
memory-filter-out-of-date = Desfasados
memory-filter-older = Notas anteriores
memory-filter-workspace = Este espacio de trabajo
memory-filter-everywhere = En todas partes
memory-filter-topic = Tema
memory-filter-topic-all = Todos los temas
memory-topic = Tema: { $topic }
memory-topic-none = Todavía sin tema
memory-topic-change = Cambiar tema…
memory-topic-title = Tema de { $thing }
memory-topic-help = Una etiqueta breve y sencilla, como Estrategia, Personas, Financiación o Proveedores.
memory-topic-new = Un tema nuevo
memory-topic-clear = Sin tema
memory-topic-save = Guardar
memory-topic-saved = Tema guardado.
memory-conflicts-with = Entra en conflicto con:
memory-keep-this = Mantener este
memory-keep-this-title = ¿Mantener este hecho?
memory-keep-this-body = Ordin dejará de usar “{ $other }”. Aún puedes verlo en el historial de este hecho.
memory-keep-this-verb = Mantener este
memory-keep-this-done = Mantenido. Ordin ya no usa el otro hecho.
memory-correct-value-label = Nuevo valor para “{ $word }”
memory-correct-date-hint = Un año, un mes (2026-04) o un día (2026-04-15)
memory-tab-words = Tipos de hecho
memory-words-intro = Cada uno es un tipo de hecho que Ordin puede guardar, por ejemplo precio, suministros o trabaja para, como en “Kestrel · suministra · embalaje”. Ordin y tus agentes añaden un tipo nuevo cuando ninguno encaja.
memory-word-object-thing = enlaza con una cosa
memory-word-object-text = enlaza con un texto
memory-word-object-number = enlaza con un número
memory-word-object-money = enlaza con una cantidad de dinero
memory-word-object-date = enlaza con una fecha
memory-word-object-yes-no = enlaza con sí o no
memory-word-one = uno a la vez
memory-word-several = puede tener varios
memory-word-by-seed = Incluido de serie
memory-word-by-ordin = Añadido por Ordin
memory-word-by-agent = Añadido por { $agent }
memory-word-by-an-agent = Añadido por un agente
memory-word-by-hosted-agent = Añadido por el agente de tu organización
memory-word-by-team = De tu equipo
memory-word-by-you = Añadido por ti
memory-word-count = { $count ->
    [one] Usado por 1 hecho
   *[other] Usado por { $count } hechos
}
memory-word-rename = Renombrar
memory-word-renamed = Renombrado. Los hechos de este tipo muestran el nombre nuevo.
memory-word-merge = Fusionar con…
memory-word-merge-title = Fusionar con otro tipo de hecho
memory-word-merge-body = { $count ->
    [one] El 1 hecho de este tipo pasará a ser del tipo que elijas.
   *[other] Los { $count } hechos de este tipo pasarán a ser del tipo que elijas.
}
memory-word-merge-verb = Fusionar
# SM-SF-26 (amended January 2026 (user decision)): under a word whose label names a kind of note.
memory-word-not-a-kind = No es un tipo de hecho. Usa Fusionar con… para pasar estos hechos a un tipo mejor.
# SM-STN-5 (plan 13 Phase 13): under a word whose label names a stated position.
memory-word-a-stance = Una postura declarada, no un tipo de hecho. Usa Fusionar con… para pasar estos hechos a un tipo mejor.
# SM-STN-4 (plan 13 Phase 13): the Stances section of Kinds of fact.
memory-stances-title = Posturas
memory-stances-alike = “{ $a }” y “{ $b }” se parecen. ¿Fusionarlos?
memory-stances-merge = Fusionar
memory-stances-not-alike = No se parecen
memory-stances-merged = Posturas fusionadas.
memory-word-merged = { $count ->
    [one] Fusionado. 1 hecho ahora es del otro tipo.
   *[other] Fusionado. { $count } hechos ahora son del otro tipo.
}
memory-read-title = Lo que leyó Ordin
memory-read-version = Desde la versión { $version }
memory-read-empty = Ordin todavía no ha leído esta página.
memory-summaries-title = Lo que resumió Ordin
memory-diagram-show = Mostrar como diagrama
memory-diagram-title = Diagrama de lo que recuerda Ordin
memory-diagram-intro = Cada recuadro es algo que Ordin conoce. Cada flecha es un hecho que une dos de ellos. Pulsa una flecha para ver dónde lo aprendió Ordin.
memory-diagram-left-out = Mostrando { $shown } de { $total } cosas; busca para centrarte en una
memory-diagram-conflicts = { $word } (Conflictos)
memory-diagram-facts-title = Hechos sobre { $thing }
memory-diagram-centred = Centrado en { $thing }
memory-diagram-things-title = Cosas en el diagrama
memory-diagram-open-thing = Abrir { $thing }
memory-diagram-back = Volver a la lista
memory-diagram-fit = Ajustar
memory-thing-links-title = Enlaces
workflow-export-all = Exportar todos los flujos…
workflow-export-all-done = { $count ->
    [one] Exportado 1 flujo a { $folder }.
   *[other] Exportados { $count } flujos a { $folder }.
}
workflow-remove-all = Quitar todos los flujos…
workflow-remove-all-title = { $count ->
    [one] ¿Quitar el 1 flujo de este espacio de trabajo?
   *[other] ¿Quitar los { $count } flujos de este espacio de trabajo?
}
workflow-remove-all-body = También se eliminan sus versiones y últimas ejecuciones. Los flujos compartidos se mantienen en sus repositorios.
workflow-remove-all-confirm = Quitar todos
workflow-remove-all-left = { $left ->
    [one] 1 flujo no se ha quitado.
   *[other] { $left } flujos no se han quitado.
}
memory-diagram-fact-title = El hecho que pulsaste
memory-diagram-fact-close = Cerrar
memory-diagram-retry = Intentar de nuevo
memory-diagram-select-hint = Pulsa un recuadro o una flecha del diagrama para ver aquí sus hechos.
memory-diagram-not-drawn = No se ha podido dibujar el diagrama. Las listas muestran los mismos hechos.
memory-fact-more = Detalles
memory-fact-less = Ocultar detalles
memory-fact-conflict-mark = Entra en conflicto con otro hecho
## The 26 seed words (MemoryService.md, the vocabulary's seed), drawn while a place has not renamed them.
memory-term-works-for = trabaja para
memory-term-works-for-meaning = Una organización para la que trabaja el sujeto.
memory-term-member-of = miembro de
memory-term-member-of-meaning = Un grupo u organización al que pertenece el sujeto.
memory-term-owns = posee
memory-term-owns-meaning = Algo que posee el sujeto.
memory-term-location = ubicado en
memory-term-location-meaning = Un lugar donde está el sujeto, o donde ocurre.
memory-term-author = escrito por
memory-term-author-meaning = La persona u organización que escribió el sujeto.
memory-term-start-date = empieza el
memory-term-start-date-meaning = La fecha en que empieza o empezó el sujeto.
memory-term-end-date = termina el
memory-term-end-date-meaning = La fecha en que termina o terminó el sujeto.
memory-term-price = precio
memory-term-price-meaning = Lo que cuesta el sujeto.
memory-term-amount = importe
memory-term-amount-meaning = Una cantidad de dinero para la que es el sujeto, como una subvención o un pago.
memory-term-number-of-employees = número de empleados
memory-term-number-of-employees-meaning = Cuántas personas emplea el sujeto.
memory-term-job-title = cargo
memory-term-job-title-meaning = El cargo del sujeto.
memory-term-parent-organization = parte de la organización
memory-term-parent-organization-meaning = La organización más grande a la que pertenece el sujeto.
memory-term-sub-organization = incluye la organización
memory-term-sub-organization-meaning = Una organización que forma parte del sujeto.
memory-term-is-part-of = parte de
memory-term-is-part-of-meaning = Algo de lo que el sujeto es parte.
memory-term-has-part = tiene como parte
memory-term-has-part-meaning = Algo que es parte del sujeto.
memory-term-about = trata sobre
memory-term-about-meaning = De qué trata el sujeto, como un documento.
memory-term-founding-date = fundado el
memory-term-founding-date-meaning = La fecha en que se fundó el sujeto.
memory-term-founder = fundado por
memory-term-founder-meaning = Una persona u organización que fundó el sujeto.
memory-term-employee = emplea a
memory-term-employee-meaning = Una persona a la que emplea el sujeto.
memory-term-member = tiene miembro
memory-term-member-meaning = Una persona u organización que pertenece al sujeto.
memory-term-url = dirección web
memory-term-url-meaning = La dirección web del sujeto.
memory-term-legal-name = nombre legal
memory-term-legal-name-meaning = El nombre registrado del sujeto.
memory-term-knows-about = conoce sobre
memory-term-knows-about-meaning = Un tema que conoce el sujeto.
memory-term-manufacturer = fabricado por
memory-term-manufacturer-meaning = La organización que fabrica el sujeto.
memory-term-brand = marca
memory-term-brand-meaning = Una marca que lleva el sujeto.
memory-term-prefers = prefiere
memory-term-prefers-meaning = Algo que prefiere el sujeto, normalmente la persona.

## Publish to… in a document's menu (amended January 2026; user decision; SM-PUB-1, SM-PUB-2)

doc-menu-open = Abrir
publish-to = Publicar en…
publish-to-destination = { $destination }…
publish-to-title = Publicar { $name } en { $destination }
publish-to-body = Elige dónde va dentro de { $destination }. Lo apruebas antes de que se publique nada.
publish-to-find = Busca el lugar de { $destination } bajo el que publicar
publish-to-nothing = Nada de { $destination } coincide con eso.
publish-to-choose = Elige primero un lugar de { $destination }.
publish-to-verb = Publicar
publish-to-sent = { $name } espera tu aprobación en «Necesita tu atención» antes de publicarse.

## The Documents overview (amended January 2026; user decision; SM-DS-4 to SM-DS-6)

documents-recent-heading = Modificados recientemente
documents-search-label = Buscar en los documentos de este espacio de trabajo
documents-search-none = Ningún documento coincide con eso.
documents-recent-none = Todavía no se ha modificado ningún documento.
documents-row-changed = { $place } · modificado el { $date }
documents-row-changed-by = { $place } · modificado el { $date } por { $who }

## The page of one agent (amended January 2026; user decision; SM-AG-6 to SM-AG-8)

agents-choose-in-tree = Elige un agente en Agentes, en el árbol lateral, para ver qué hace.
agent-page-what = Qué hace
agent-page-comes-with = Viene con: { $names }
agent-page-tasks = Tareas recientes
agent-page-no-tasks = Todavía no ha hecho ninguna tarea en este espacio de trabajo.
agent-page-task-line = { $date } · { $state }
agent-page-choices = Sus opciones
agent-page-no-choices = No tiene opciones que elegir.
agent-page-choice-line = { $kind }: { $label }
agent-page-choice-fixed = { $kind }: { $label } (fijada por su creador)
agent-page-unknown = Este agente ya no está en este espacio de trabajo.

## Las entrevistas del Creador de agentes (modificado el 2026-12-16; decisión del usuario del 2026-12-16; SM-AG-9, SM-AG-10)
# spec: ordin-desktop/components/ScreensModule#SM-AG-9
agent-page-interviews = Entrevistas
agent-page-no-interviews = Aún no hay entrevistas.
agent-page-interview-line = { $title } · { $status } · { $date }
agent-page-interview-interviewing = en curso
agent-page-interview-complete = completa
agent-page-interview-stopped = detenida
# spec: ordin-desktop/components/ScreensModule#SM-AB-15
agent-page-interview-ready = Listo para añadir
agent-page-interview-latest = Última ejecución: { $status }
agent-page-runs = Ejecuciones
agent-page-run-line = { $date } · { $id } · { $operation } · { $status }
agent-page-run-open = Abrir
agent-page-runs-show-all = Ver las { $count }
agent-page-runs-show-fewer = Ver menos
agent-page-other-runs = Otras ejecuciones
agent-page-interview-section-empty = Nada todavía.
agent-page-interview-section-identity = Identidad
agent-page-interview-section-responsibilities = Responsabilidades
agent-page-interview-section-triggers-and-inputs = Desencadenantes y entradas
agent-page-interview-section-outputs = Resultados
agent-page-interview-section-decisions = Decisiones
agent-page-interview-section-tools-and-systems = Herramientas y sistemas
agent-page-interview-section-hand-offs = Traspasos
agent-page-interview-section-rhythm = Ritmo
agent-page-interview-section-success-measures = Medidas de éxito
agent-page-interview-section-common-failures = Fallos habituales
agent-page-interview-section-vocabulary = Vocabulario
agent-page-interview-section-voice = Voz
agent-page-interview-section-check-commands = Comandos de comprobación
agent-page-interview-section-done-check = Comprobación de terminado
agent-page-interview-section-references = Referencias
agent-page-interview-section-templates = Plantillas
# spec: ordin-desktop/components/ScreensModule#SM-AG-10
agent-page-interview-save = Guardar como archivo
agent-page-interview-saved = Guardado.

## Dashboards (amended January 2026; user decision; SM-DB-1 to SM-DB-4)

dashboard-keep = Guardar como panel…
dashboard-keep-title = Guardar { $title } como panel
dashboard-keep-body = Aparece en Paneles de este espacio de trabajo. Actualizar lo vuelve a crear a partir de los mismos documentos.
dashboard-keep-name = Nombre
dashboard-keep-verb = Guardar
dashboard-kept = { $name } ya está en Paneles.
dashboard-keep-not-found = Ordin ya no encuentra de dónde viene este informe, así que no se puede guardar.
dashboard-keep-from-crew = Este informe viene de un equipo de agentes. Guárdalo desde el flujo del equipo.
dashboard-keep-name-needed = Pon al panel un nombre de hasta 80 caracteres.
dashboard-refresh = Actualizar
dashboard-refresh-started = { $name } se está volviendo a crear. Aparecerá aquí cuando esté lista.
dashboard-kept-on = Guardado el { $date }
dashboard-as-of = A fecha de { $time }
# spec: ordin-desktop/components/ScreensModule#SM-TW-SY-9
dashboard-refreshed-by = Actualizado por { $name }, a fecha de { $time }
dashboard-none-yet = Todavía no se ha creado ningún informe para este panel.
dashboard-gone = Este panel ya no está en este espacio de trabajo.

## A dashboard's menu: Refresh, Export and Remove (amended January 2026; user decision; Approved by the
## user January 2026; SM-DB-5 to SM-DB-8)

dashboard-export = Exportar
dashboard-export-pdf = PDF…
dashboard-export-pptx = PowerPoint…
dashboard-export-xlsx = Excel…
dashboard-export-docx = Word…
dashboard-add-to-presentation = Añadir a una presentación de PowerPoint existente…
dashboard-exported = Se ha guardado { $name }.
dashboard-added-to-presentation = Se ha añadido { $name } al final de la presentación.
dashboard-added-as-copy = La presentación estaba abierta o no se podía cambiar, así que se ha guardado una copia con { $name } añadido.
dashboard-remove = Quitar…
dashboard-remove-title = ¿Quitar { $name }?
dashboard-remove-body = Sale de Paneles de este espacio de trabajo. Los informes que mostraba no se eliminan.
dashboard-remove-verb = Quitar
dashboard-removed = Se ha quitado { $name }.
# Words inside a saved dashboard file, and the file chooser's title (OrdinDesktop.md DSK-DBX-1, DSK-DBX-2).
dashboard-export-figure = Cifra
dashboard-export-value = Valor
dashboard-export-unit = Unidad
dashboard-export-pick-presentation = Elige una presentación de PowerPoint
dashboard-export-copy-name = { $presentation } con { $dashboard }

## Publish this folder automatically… in a folder menu (amended January 2026; user decision; SM-FP-1)

publish-folder = Publicar esta carpeta automáticamente…
publish-folder-title = Publicar { $name } en Confluence automáticamente
publish-folder-body = Elige la página de Confluence bajo la que irá. Primero apruebas el enlace. Después, tus propios cambios aquí se publican automáticamente; los cambios de Ordin siempre esperan tu aprobación.
publish-folder-sent = La publicación de { $name } espera tu aprobación.
# The file dialog of minutes.import (OrdinDesktop.md DSK-MIN-2).
minutes-import-title = Elige una transcripción o grabación de reunión
minutes-import-filter = Transcripciones y grabaciones
# SM-FE-1 to SM-FE-3 (amendment 2026-02-12; Approved by the user): forget everything, for one workspace or every workspace.
memory-forget-workspace = Olvidar todo en este espacio de trabajo…
forget-everything-title-workspace = ¿Olvidar todo en { $name }?
forget-everything-title-all = ¿Olvidar todo en todos los espacios de trabajo?
forget-everything-nothing = Ordin todavía no recuerda nada aquí.
forget-everything-body = Ordin olvida { $facts ->
    [one] el único hecho
   *[other] los { $facts } hechos
 } que recuerda.
forget-everything-to-check = { $count ->
    [one] El hecho que espera tu revisión también se elimina.
   *[other] Los { $count } hechos que esperan tu revisión también se eliminan.
 }
forget-everything-everywhere = { $count ->
    [one] Incluye 1 hecho que elegiste recordar en todas partes; también sale de tus otros espacios de trabajo.
   *[other] Incluye { $count } hechos que elegiste recordar en todas partes; también salen de tus otros espacios de trabajo.
 }
forget-everything-keeps = Las páginas de conocimiento, las palabras de enlace y tus ajustes de memoria se mantienen. Ordin vuelve a leer las páginas justo después. Esto no se puede deshacer.
forget-everything-type-name = Escribe { $name } para confirmar
forget-everything-type-all = Escribe “{ $phrase }” para confirmar
forget-everything-all-phrase = todos los espacios de trabajo
forget-everything-confirm = Olvidar todo
forget-everything-done = { $facts ->
    [one] Se ha olvidado 1 hecho.
   *[other] Se han olvidado { $facts } hechos.
 }

# SM-WF-16: one page, and Run runs.
workflow-run-now = Ejecutar
workflow-version-of = Versión { $version }
workflow-run-needs-input = Rellena primero “{ $label }”.
workflow-what-happens = Qué pasa al ejecutarlo
workflow-happens-agents = { $agents ->
    [one] Trabaja un agente
    *[other] Trabajan { $agents } agentes
   } a través de { $steps ->
    [one] un paso
    *[other] { $steps } pasos
   }: { $names }.
workflow-happens-together = Los pasos { $steps } se ejecutan a la vez.
workflow-happens-limits = Se detiene tras { $minutes } minutos o { $rounds } rondas.
workflow-happens-asks = Te pregunta antes del paso { $steps }.
workflow-happens-estimate = { $band } — aproximadamente el { $percent } % del uso de un día normal.
workflow-input-required = obligatorio
workflow-limits-summary = Límites · { $band }
workflow-limits-summary-plain = Límites
workflow-limit-minutes = Detener tras { $minutes } minutos
workflow-limit-rounds = Detener tras { $rounds } rondas — una ronda es un paso de un agente
workflow-limit-failures = Pregúntame si el mismo agente falla { $count } veces
workflow-limit-lower = Bajar
workflow-limit-raise = Subir
workflow-limit-at-maximum = Este es el límite máximo.
workflow-estimate-basis = Basado en { $steps } pasos guardados y en { $checks } comprobaciones de Ordin.
workflow-estimate-details = Detalles
workflow-history-summary = Historial · { $versions ->
    [one] 1 versión
    *[other] { $versions } versiones
   }
workflow-started = Iniciado. Su progreso está abierto.

## A team workspace stays in step by itself (ScreensModule.md SM-TW-SY-1 to SM-TW-SY-8, ADR-141)
team-sync-now = Sincronizar ahora con el equipo
team-sync-in-step = Sincronizado con tu equipo { $ago }
team-sync-in-step-never = Aún sin sincronizar con tu equipo
team-sync-syncing = Sincronizando…
team-sync-waiting-network = Esperando a la red
team-sync-paused = En pausa
team-sync-push-refused = No puedes añadir cambios al repositorio de este equipo. Pide a quien lo administra que te deje hacer cambios.
team-docs-folder-joined = { $name } ahora forma parte del espacio de trabajo del equipo.
team-docs-folder-left-here = { $count ->
        [one] Un archivo se quedó en este ordenador.
       *[other] { $count } archivos se quedaron en este ordenador.
    }
team-docs-folder-dismiss = Descartar
team-sync-read-only = Puedes leer este espacio de trabajo; tus cambios se quedan en este ordenador
team-sync-needs-approval = La sincronización con el equipo está desactivada.
team-sync-keep-in-step = Activar la sincronización
team-sync-sign-in = Inicia sesión de nuevo para sincronizar con tu equipo
team-sync-pause = Pausar la sincronización
team-sync-resume = Reanudar la sincronización
team-ws-copy-folder = Copiar { $folder } para tu equipo
team-ws-copy-folder-size = { $files } archivos, { $size }
team-ws-copy-folder-too-large = { $folder } ocupa más de 500 MB, así que se queda en este ordenador.
team-ws-copy-folder-some-stay = { $count } archivos ocupan más de 50 MB y se quedan en este ordenador.
team-ws-folder-offer = { $folder } solo está en este ordenador. ¿Copiarlo para tu equipo?
team-ws-folder-copy = Copiar a la carpeta del equipo
team-ws-folder-keep = Dejar en este ordenador
team-ws-register-offer = Tu equipo comparte aquí un registro de arquitectura: { $name }.
team-ws-register-instead = Este espacio de trabajo usa { $now }. Usará { $name } en su lugar. { $now } se queda en Ajustes.
team-ws-register-use = Usarlo
team-ws-register-not-now = Ahora no
team-ws-problem-document-too-large = { $file } es demasiado grande para compartirse; se queda en este ordenador.
team-ws-problem-workflow-not-taken = No se pudo traer aquí el flujo de trabajo { $name }; sigue igual en este ordenador.
team-ws-change-page-changed = cambió la página
team-ws-change-workflow-changed = cambió el flujo de trabajo
team-ws-change-workflow-removed = quitó el flujo de trabajo
team-ws-change-document-changed = cambió el documento
team-ws-change-document-removed = quitó el documento
team-ws-change-dashboard-changed = cambió el panel
team-ws-change-dashboard-removed = eliminó el panel
team-ws-change-minutes-changed = cambió el acta
team-ws-change-minutes-removed = eliminó el acta
team-ws-change-principles-changed = cambió los principios y los límites
team-ws-change-register-changed = cambió qué registro de arquitectura usa el espacio de trabajo

# SM-AU-2, SM-AU-3, SM-AU-4, SM-AU-12, SM-AU-14 (amendments 2026-02-26 and 2026-12-13; Approved by the user).
tree-principles = Principios…
principles-title = Principios — { $workspace }
principles-about = Lo que Ordin debe priorizar cuando decide por ti en este espacio de trabajo.
principles-about-register = Las reglas para tus sistemas están en Principios de arquitectura.
principles-switch = Dejar que Ordin decida con estos principios
principles-switch-guidelines = Sin principios, Ordin usa sus pautas integradas.
principles-team-shared = Tu equipo comparte estos principios y límites. Que Ordin decida por ti sigue siendo tu elección.
principles-list = Principios
principles-list-hint = Lo que Ordin debe priorizar, lo más importante primero.
boundaries-list = Límites
boundaries-list-hint = Lo que Ordin nunca debe elegir.
principles-add = Añadir un principio
boundaries-add = Añadir un límite
principles-move-up = Subir
principles-move-down = Bajar
principles-remove = Quitar
principles-save = Guardar
principles-leave = ¿Guardar los cambios en los principios?
principles-discard = Descartar
principles-cancel = Cancelar

# Permiso de LeanIX de un agente (SM-LX-2).
agent-leanix-access = Acceso a LeanIX…
agent-leanix-access-title = Acceso a LeanIX de { $agent }
agent-leanix-access-save = Guardar
agent-leanix-none = Sin acceso
agent-leanix-choice-read = Leer LeanIX
agent-leanix-choice-read-and-change = Leer LeanIX y pedir cambios
agent-leanix-read = LeanIX: lectura
agent-leanix-read-and-change = LeanIX: lectura y peticiones de cambio
