# Words of the desktop shell: the side rail, the tree, the tabs, the conversation panel, the
# confirmation and quit dialogs and the error line (ScreensModule.md, Message catalogue entries).
# Other parts of the screens module keep their words in their own `screens-<area>.ftl` file; an id is
# defined in exactly one file. `{ $product }` and `{ $coordinator }` are filled from the brand.

rail-home = Inicio
rail-home-count = Inicio, { $count } sin leer
rail-search = Buscar o ir a…
rail-language = Idioma
rail-language-settings = Ajustes de idioma…
# SM-TS-1: the side rail's Text size button and its menu; $percent is the size in use.
rail-text-size = Tamaño del texto, { $percent } %
rail-text-size-menu = Tamaño del texto
text-size-percent = { $percent } %
text-size-default = Tamaño predeterminado
rail-new-workspace = Nuevo espacio de trabajo
rail-new-workspace-create = Crear
# SM-TW-3: under New workspace, on this computer only (ADR-121).
rail-open-team-workspace = Abrir un espacio de trabajo de equipo…
rail-collapse-all = Contraer todo
rail-expand = Desplegar
rail-workspaces = Espacios de trabajo
rail-resize = Cambiar el tamaño del panel lateral
pane-rail-collapse = Ocultar el panel lateral
pane-rail-restore = Mostrar el panel lateral
pane-conversation-collapse = Ocultar la conversación
pane-conversation-restore = Mostrar la conversación
pane-agent-work = Trabajar con agentes: conversación amplia y panel lateral plegado
pane-focus-screen = Centrarse en esta pantalla
pane-focus-screen-waiting = Centrarse en esta pantalla · { $count } esperando tu respuesta
agent-runs-heading = Trabajo de agentes en este espacio de trabajo
agent-runs-open = Abrir
agent-runs-title = Trabajo de agentes
agent-runs-list = Trabajo de agentes en { $name }
agent-runs-show = Mostrar el trabajo de agentes
agent-runs-hide = Ocultar el trabajo de agentes
agent-runs-none-code = No hay tareas de programación en curso.
code-task-new = Nueva tarea de programación…
code-task-title = Nueva tarea de programación
code-task-what = ¿Qué debe hacer?
code-task-hint = Cada tarea trabaja en su propia copia. Hasta tres a la vez.
code-task-start = Empezar
rail-settings = Ajustes
rail-server-on = En { $server }
rail-server-not-connected = Sin conexión · actualizado a las { $time }

tree-documents = Documentos
tree-own-folder = Documentos
# SM-LF-8: the own folder's root row in the Move dialog and the folder pickers.
tree-documents-root = Documentos
tree-memory-clear = Borrar memoria…
tree-folder-empty = Aquí no hay nada todavía
# SM-DS-2: the Documents screen of a workspace with no place linked yet.
documents-no-places = Todavía no hay documentos vinculados a este espacio de trabajo. Usa Añadir a este espacio de trabajo para vincular una carpeta, un sitio o un espacio.
tree-agents = Agentes
tree-agent-made-of = De qué está hecho
tree-workflows = Flujos de trabajo
tree-dashboards = Paneles
tree-email = Correo
tree-telegram = Telegram
tree-slack = Slack
tree-running = En ejecución ahora
tree-knowledge = Conocimiento
tree-wiki = Wiki
tree-knowledge-group-show = Mostrar Wiki y Memoria
tree-knowledge-group-hide = Ocultar Wiki y Memoria
tree-knowledge-old = Puede que una página esté desactualizada
# SM-KT-2: the unfolded Knowledge row.
tree-knowledge-show = Mostrar las páginas
tree-knowledge-hide = Ocultar las páginas
tree-show-all = Mostrar todo…
tree-knowledge-none = Todavía no hay páginas.
tree-node-menu = Acciones para { $name }
tree-memory = Memoria
# SM-TW-7, SM-TW-8: a team workspace's activity (ADR-121).
tree-team-activity = Actividad del equipo
# SM-TW-13 (amended January 2026, user decision): entries of a workspace's ⋯ menu; `tree-shared` is also
# the accessible name of a team workspace's icon on its row.
tree-share = Compartir con tu equipo…
tree-shared = Compartido con tu equipo
# A document's or folder's ⋯ menu (amended January 2026, user decision): each asks Ordin in the conversation.
tree-add-to-knowledge = Añadir a la wiki
tree-add-to-memory = Añadir a la memoria
tree-ask-text-knowledge = Escribe una página de conocimiento a partir de “{ $title }”.
tree-ask-text-memory = Añade a la memoria los datos de “{ $title }”.

screen-settings = Ajustes
screen-diagnostics = Diagnóstico
screen-approval = Aprobación
screen-document = Documento
screen-run = Progreso
run-screen-asked = Pedido: { $brief }
run-screen-waiting-sub-agents = Esperando a que terminen { $n } de sus propios agentes.
run-screen-show-all = Mostrar todo
run-screen-show-less = Mostrar menos
run-screen-show-request = Mostrar el pedido completo
run-screen-hide-request = Ocultar el pedido completo
run-screen-no-message = No dejó ningún mensaje.
run-screen-try-again = Inténtalo de nuevo
run-steer = Mensaje solo para este trabajo
run-steer-send = Enviar
run-screen-waiting = Todavía no ha empezado nada: primero la conversación necesita tu respuesta.
screen-crew = Progreso del equipo de agentes
screen-team-activity = Actividad del equipo
# SM-TF-1 to SM-TF-8: a task's form (ADR-119).
screen-task-form = Tarea
task-form-gone = Esta tarea ya no está disponible.
task-form-close = Cerrar
task-form-unreadable = Esta tarea no se puede iniciar desde aquí. Pídesela a Ordin en la conversación.
task-form-details-label = ¿Qué debe hacer el agente?
task-form-cancel = Cancelar
task-form-optional = (opcional)
task-form-required-mark = (obligatorio)
task-form-choose-document = Elige un documento…
task-form-chosen-document = { $file }, en { $folder } de { $place }
task-form-chosen-document-top = { $file }, en { $place }
task-form-browser-title = Elige un documento
task-form-browser-search = Buscar por nombre de archivo
task-form-browser-none = Ningún archivo tiene ese nombre.
task-form-browser-empty = Esta carpeta está vacía.
task-form-step-up = Uno más
task-form-step-down = Uno menos
task-form-change-document = Elige otro
task-form-add-document = Añadir
task-form-remove-document = Quitar { $name }
task-form-documents-count = { $count } de { $max } documentos
task-form-no-choice = Ninguno
task-form-access = Cuando empiece esta tarea, { $agent } podrá leer { $folders }, para esta tarea y para las siguientes.
task-form-required = Rellena este campo para empezar.
task-form-required-document = Elige un documento para empezar.
task-form-required-documents = Elige al menos dos documentos para empezar.
task-form-too-long = Es demasiado largo. Mantenlo en { $max } caracteres como máximo.
task-form-not-a-number = Escribe un número, como 2 o 3,5.
task-form-not-a-whole-number = Escribe un número entero, como 2.
task-form-not-a-date = Escribe una fecha completa.
task-form-too-few-documents = Este campo admite dos o más documentos.
task-form-too-many-documents = Elige como máximo { $max } documentos.
task-form-not-a-choice = Elige una de las opciones.
task-form-document-gone = { $name } ya no está en este espacio de trabajo. Elige otro documento.
task-form-changed = Esta tarea ha cambiado desde que se abrió el formulario. Revisa los campos e inténtalo de nuevo.
task-form-starting = Empezando…
task-form-started = Iniciado. { $agent } está trabajando en { $task }.
task-form-sent = Enviado. El trabajo ha empezado.
screen-unknown = Página

# HS-TW-1, HS-TW-2: a colleague's added agent or access, waiting in Needs you.
needs-you-team-grant = { $person } ha añadido { $agent } — ¿permitirlo?
needs-you-team-grant-unconfirmed = Alguien ha añadido { $agent } — ¿permitirlo? (dice que era { $person })
needs-you-team-grant-gone = Esto ya se ha respondido.
needs-you-team-sync-sign-in = Vuelve a iniciar sesión para que { $workspace } siga al día con tu equipo

conv-needs-you = Necesita tu atención
# A turn that ended with no reply (ScreensModule.md SM-RF-1).
conv-turn-failed = Ordin no ha podido dar una respuesta esta vez. Inténtalo de nuevo; si vuelve a pasar, elige Guardar registros para soporte… en Ajustes › Diagnóstico.
conv-header-conversation = Conversación
conv-resize = Cambiar el tamaño de la conversación
conv-send = Enviar
conv-message-too-long = Este mensaje tiene { NUMBER($count) } caracteres. El máximo es { NUMBER($max) }. Acórtalo o envíalo por partes.
# SM-AB-1: encima del mensaje de un agente cuyo nombre no se conoce.
conv-agent-speaker = Agente
# SM-AB-2: la barra encima del cuadro de mensaje mientras un agente lleva la conversación.
conv-talking-to = Hablando con { $agent }
conv-back-to-ordin = Volver a { $coordinator }
# SM-AB-3: el cuadro de mensaje mientras un agente lleva la conversación.
conv-answer-agent = Responder a { $agent }…
# SM-AB-5: la construcción de un agente.
builder-run-title = Construyendo un agente
builder-run-round = Ronda { $round } de { $cap }
builder-run-status-drafting = En redacción
builder-run-status-reviewing = En revisión
builder-run-status-passed = Superado
builder-run-status-stopped = Detenido
builder-run-status-abandoned = Abandonado
builder-stop-round-cap = Se han usado todas las rondas y algunas comprobaciones siguen fallando.
builder-stop-repeated-failure = La misma comprobación ha fallado dos veces seguidas.
builder-stop-missing-fact = Falta un dato que solo tú puedes dar.
builder-stop-reviewer-unavailable = El revisor no respondió a tiempo.
builder-stop-person-refused = Decidiste no seguir.
builder-stop-incomplete-description = La descripción aún no está terminada.
builder-stop-authority-conflict = La descripción dice dos cosas distintas sobre lo que puede hacer el agente.
builder-run-verdicts = Comprobaciones
builder-verdict-pass = Supera
builder-verdict-fail = Falla
builder-run-failing = Siguen fallando
builder-run-waived = Dispensada
builder-waive = Dispensar
builder-waive-title = ¿Dispensar esta comprobación?
builder-waive-body = El agente se aceptará sin ella.
builder-run-read-report = Leer el informe
builder-run-report = Informe
# SM-AB-6: la propuesta de una mejora.
builder-proposals = Cambios propuestos
builder-proposal-applied = Aplicado
builder-proposal-cannot = No se puede: { $reason }
builder-apply-ticked = Aplicar los cambios marcados
# SM-AB-11: a passed build or fix is added to My agents.
builder-add-to-my-agents = Añadir a «Mis agentes»
builder-run-newer = Una ejecución más reciente, { $run }, ha superado las comprobaciones. Añade el agente desde esa ejecución.
builder-adding = Añadiéndolo a «Mis agentes»…
builder-added = { $agent } está en «Mis agentes» y en este espacio de trabajo.
builder-added-finish = { $agent } está en «Mis agentes». Termina de añadirlo en su página.
# SM-AB-14: Show in folder on a run whose folder is not on disk yet.
builder-run-folder-missing = La carpeta de esta ejecución todavía no existe. Aparece cuando el constructor escribe los primeros archivos del agente.
# SM-AB-5: the agent builder's runs under its node in the tree, each opening its run screen.
builder-runs = Ejecuciones del constructor
builder-operation-build = Construir un agente
builder-operation-build-skill = Construir una habilidad
builder-operation-review = Revisar un agente
builder-operation-fix = Reparar un agente
builder-operation-import = Traer un agente
builder-operation-improve = Mejorar un agente
builder-operation-add-skill = Añadir una habilidad
# SM-CV-1: read before the person's own message in the conversation (screen readers).
conv-you-said = Has dicho
conv-summarise = Resumir
conv-clear = Borrar
conv-earlier = Anteriores
conv-earlier-name = Conversaciones anteriores
conv-earlier-count = Anteriores ({ $count })
conv-earlier-label = Conversaciones anteriores ({ $count })
# The working line below the last item while Ordin works on a turn (ScreensModule.md SM-WK-1).
ordin-working = Ordin está trabajando…
ordin-working-for = Ordin está trabajando… { $seconds } s
# $doing is one of the ordin-doing-* phrases (OrdinHost.md OH-WK-1).
ordin-working-doing = Ordin está { $doing }… { $seconds } s
# SM-WK-4: what Ordin's run waits for, in place of the working line.
ordin-waiting-sign-in = Esperando a que inicies sesión en { $harness }
ordin-waiting-sign-in-action = Iniciar sesión
ordin-waiting-approval = Esperando tu aprobación en «Necesita tu atención»
ordin-waiting-elsewhere = Esperando la decisión en Slack
# Shown when new items arrive while the person has scrolled up to read (SM-SCR-1).
conv-jump-newest = Mensajes nuevos ↓
conv-tab-close = Cerrar pestaña · la conversación se conserva

## Icon-only buttons (ScreensModule.md amendment *Icons*, SM-IC-3): accessible name and tooltip.
screen-tab-close = Cerrar { $title }
screen-tab-menu = Acciones de la pestaña { $title }
screen-tab-menu-close = Cerrar
screen-tab-menu-close-others = Cerrar las demás
screen-tab-menu-close-right = Cerrar las pestañas de la derecha
screen-tab-menu-close-all = Cerrar todas
conv-tab-close-named = Cerrar la pestaña de la conversación con { $name }
conv-hide = Ocultar la conversación
message-dictate = Dictar
message-dictate-tip = Habla en lugar de escribir
more-actions-for = Más acciones para { $name }
more-actions-tip = Más acciones

card-close = Cerrar
card-open = Abrir
card-waiting = Esperando tu respuesta

home-new = nuevo

confirm-cancel = Cancelar
confirm-clear-title = ¿Borrar esta conversación?
confirm-clear-body = Ordin olvida lo que se dijo aquí y empieza una conversación nueva. Esta sigue disponible en Conversaciones anteriores. Resumir mantiene esta conversación en curso. Lo que hayas escrito en el cuadro de mensaje se elimina.
confirm-clear-box-title = ¿Borrar lo que has escrito?
confirm-clear-box-body = Aquí no hay mensajes que borrar. Lo que has escrito en el cuadro de mensaje se elimina.

quit-title = ¿Salir de { $product }?
quit-body = { $count } agentes siguen trabajando. Se detienen ahora; lo que hayan escrito hasta ahora se conserva.
quit-verb = Salir
quitting = Cerrando { $product }…
quitting-sessions = Cerrando { $product }: deteniendo las sesiones de los agentes, espera, por favor…

error-try-again = Inténtalo de nuevo
error-sign-in-again = Vuelve a iniciar sesión
error-reference = Referencia { $reference }
error-needs-newer-version = Esto necesita una versión más reciente de ordin.

server-waiting-for = Esperando a { $server }
server-cannot-reach = No se puede acceder a { $server } en este momento. ordin seguirá intentándolo mientras esté abierto.
server-ended = Este ordenador ya no está conectado a { $server }.
server-version-server-older = { $server } es más antiguo que ordin. Algunas cosas no funcionarán hasta que se actualice.
server-version-desktop-older = Actualiza ordin en este ordenador para usar { $server }.

# ---- Catch-up of words (ScreensModule.md, New messages) ------------------------------
screen-handover = Traspaso

# ---- Run-state labels (ScreensModule.md, rules from the HLD: run state table; `state-<stored state>`, underscores as hyphens) ----
# `paused` has three labels by condition in the table, so it has no plain id; its three ids follow (SM-RS-3).
state-queued = En espera para empezar
state-running = Trabajando
state-stopped-at-limit = Detenido: ha alcanzado su límite
state-failed = No se ha podido terminar
state-interrupted = Interrumpido
state-no-reply = Sin respuesta todavía
state-abandoned = No se usa (equipo detenido)
state-completed = Terminado
state-cancelled = Detenido
state-paused-approval = Esperando tu respuesta
state-paused-slack = Esperando tu respuesta en Slack
state-paused-closed = En pausa mientras ordin estaba cerrado
# The states only a crew run has (SM-RS-6).
state-starting = Empezando
state-finished = Terminado
state-escalated = Devuelto a ti
state-killed = Detenido


## Add to this workspace and removing a link (ScreensModule.md amendment January 2026, SM-AW-1 to SM-AW-4, SM-RL-1, SM-RL-2).
add-title = Añadir a este espacio de trabajo
add-intro = No se copia nada. Ordin guarda un enlace a donde están las cosas y solo las lee hasta que apruebes un cambio.
add-sharepoint = SharePoint
add-sharepoint-line = Sitios y bibliotecas de SharePoint, normalmente de Word y PowerPoint
add-confluence = Confluence
add-confluence-line = Espacios y árboles de páginas
add-local = Este ordenador
add-local-line = Una carpeta de este ordenador
add-code = Un repositorio de código en este ordenador
add-code-line = Una carpeta que contiene un repositorio Git; aparece en Código
# A code repository on GitHub (ScreensModule.md SM-CL-8)
add-github = Un repositorio de código en GitHub
add-github-line = Obtén una copia desde su dirección de GitHub y elige la rama; aparece en Código
add-github-title = Obtener un repositorio de GitHub
add-github-address-label = Dirección del repositorio
add-github-address-placeholder = https://github.com/propietario/nombre
add-github-show-branches = Mostrar ramas
add-github-found = Encontrado: { $repository }
add-github-branch-label = Rama
add-github-branch-default = (predeterminada)
add-github-branches-truncated = Solo se muestran las primeras 5.000 ramas.
add-github-destination = Se guardará en { $path }
add-github-choose-folder = Elegir otra carpeta…
add-github-get = Obtener repositorio
add-github-getting = Obteniendo { $repository } en { $branch }…
add-github-stop = Detener
add-github-stopped = Detenido. No se ha guardado nada.
add-github-existing = { $path } ya tenía este repositorio, así que se ha vinculado tal cual.
add-github-sign-in-line = Este repositorio necesita que inicies sesión en GitHub.
add-email = Correo…
add-email-line = Mensajes de los remitentes que elijas, o una carpeta de tu buzón
add-linked = Vinculado
add-search-label = Busca un sitio, una biblioteca, un espacio o una página
add-search-none = No se ha encontrado nada para “{ $query }”. Prueba con otras palabras.
add-add = Añadir
add-back = Atrás
add-sign-in-microsoft = Inicia sesión con Microsoft
add-sign-in-confluence = Inicia sesión en Confluence
add-sign-in-line = Inicia sesión una vez con tu cuenta de trabajo para que Ordin pueda acceder; se abrirá tu navegador. ordin guarda el inicio de sesión en este ordenador.
add-sign-in-reason = Para listar los lugares que puedes añadir a este espacio de trabajo
add-confluence-not-configured = Confluence todavía no está configurado en este ordenador.
add-open-settings = Abrir Ajustes
add-choose-folder = Elegir una carpeta…
add-onedrive-open = Usar una carpeta que sincroniza OneDrive
add-onedrive-title = SharePoint a través de OneDrive
add-onedrive-line = OneDrive puede mantener una biblioteca de SharePoint en tu ordenador, y ordin la lee desde ahí. No necesitas iniciar sesión en Microsoft en ordin.
add-onedrive-step-1 = Abre la biblioteca de SharePoint en tu navegador web.
add-onedrive-step-2 = Selecciona Sincronizar. OneDrive añade la biblioteca a tu ordenador.
add-onedrive-step-3 = Elige aquí esa carpeta. En un Mac está dentro de tu carpeta de OneDrive, en la barra lateral del Finder; en Windows, dentro del nombre de tu organización en el Explorador de archivos.
add-onedrive-choose = Elegir la carpeta sincronizada…
add-added = Añadido
add-added-line = { $name } está vinculado a este espacio de trabajo.
add-reading = Leyendo { $read } de { $listed } documentos…
add-show-documents = Mostrar documentos
add-more = Añadir otra cosa
tree-add = Añadir a este espacio de trabajo…
tree-add-documents = Añadir documentos…
conv-delete = Eliminar…
conv-delete-title = ¿Eliminar “{ $name }”?
conv-delete-body = La conversación y sus mensajes se eliminan de este ordenador. No se puede deshacer. Las páginas que Ordin guardó a partir de ella se conservan.
conv-delete-verb = Eliminar
conv-deleted = “{ $name }” eliminado.
tree-bin-done = “{ $name }” movido a la papelera de tu ordenador.
tree-bin-undo = Deshacer
show-in-finder = Mostrar en el Finder
show-in-folder = Mostrar en la carpeta
move-to = Mover a…
move-title = Mover { $name }
move-verb = Mover aquí
move-clash = Ya hay algo llamado { $name } ahí.
move-keep-both = Conservar ambos
move-done = { $name } movido a { $folder }.
# Folders in the tree (ScreensModule.md SM-FO-13)
folder-open = Abrir
# A new document in the tree (SM-ND-1, SM-ND-2)
doc-new = Nuevo documento…
doc-new-name = Nombre del nuevo documento en { $folder }
doc-new-creates = Se creará { $name }
folder-new = Nueva carpeta…
folder-new-title = Nueva carpeta en { $folder }
folder-create = Crear
folder-rename-item = Cambiar nombre…
folder-rename-title = Cambiar el nombre de { $name }
folder-rename = Cambiar nombre
folder-bin = Mover a la papelera…
folder-bin-confirm = ¿Mover { $name } y todo lo que contiene a la papelera?
# SM-LF-7: the question when links are filed in the folder or below it.
folder-bin-confirm-links = ¿Mover { $name } y todo lo que contiene a la papelera? { $links ->
    [one] El enlace se mueve a { $parent }.
   *[other] Los { $links } enlaces se mueven a { $parent }.
  }
# SM-LF-6: a folder row's item that opens Add to workspace for that folder.
folder-add-link = Añadir enlace…
folder-binned = { $name } y { $count } archivos movidos a la papelera.
# SM-GR-8: a group of the own folder whose name is taken, and a group with no folder sent to the Bin.
group-exists = Ya hay una carpeta llamada { $name } aquí.
group-binned = { $name } movido a la papelera.
folder-undo = Deshacer
folder-pick-title = Elige una carpeta
folder-name = Nombre
files-add = Añadir archivos…
files-add-here = Añadir aquí
files-added = Se han añadido { $count } archivos a { $folder }.
add-copy-files = Copiar archivos desde este ordenador…
knowledge-new-page = Nueva página…
knowledge-new-title = Nueva página de la wiki
knowledge-folder = Carpeta
knowledge-folder-top = Nivel superior
knowledge-folder-change = Cambiar…
knowledge-create = Crear página
folder-choose = Elegir
tree-remove-link = Quitar de este espacio de trabajo…
tree-link-page-not-read = Esta página todavía no se ha leído. Inténtalo de nuevo dentro de un momento.
remove-link-title = ¿Quitar “{ $name }” de este espacio de trabajo?
remove-link-body = Tus documentos se quedan donde están. Los agentes de este espacio de trabajo ya no podrán usarlos.
remove-link-verb = Quitar
remove-link-done = Se ha quitado el enlace a “{ $name }”. Los documentos no se han tocado donde están.
# Removing a downloaded copy's link (ScreensModule.md SM-CL-8)
remove-copy-label = La copia que descargó Ordin
remove-copy-keep = Conservar la copia en este ordenador
remove-copy-delete = Mover la copia a la papelera
remove-copy-unsaved = La copia tiene { $files } archivos modificados, { $commits } commits que no están en GitHub y { $stashes } stash. Irán a la papelera con ella.
remove-copy-deleted = “{ $name }” se ha quitado y su copia se ha movido a la papelera.
remove-copy-kept = “{ $name }” se ha quitado, pero se ha conservado su copia:
jira-remove-line = Nada en Jira cambia.
# Getting memory ready (ScreensModule.md amendment 2026-01-28, SM-MD-1 to SM-MD-6).
memory-models-title = Preparando la memoria
memory-models-ask = Para recordar cosas por ti, Ordin necesita una descarga única de { $size } MB desde { $host }.
memory-models-download = Descargar
memory-models-resume = Continuar la descarga
memory-models-not-now = Ahora no
memory-models-progress = Descargando { $received } de { $size } MB…
memory-models-stop = Detener
memory-models-checking = Comprobando la descarga…
memory-models-ready = La memoria está lista.
memory-models-try-again = Inténtalo de nuevo
# Renaming, archiving and the Bin for workspaces (ScreensModule.md, amendment January 2026, SM-WS-2 to SM-WS-8).
ws-rename = Cambiar nombre…
ws-rename-field = Nuevo nombre para el espacio de trabajo
ws-rename-verb = Cambiar nombre
ws-renamed = El espacio de trabajo se ha renombrado como “{ $name }”.
ws-show-heading = Mostrar en este espacio de trabajo
ws-show-here = Solo en este ordenador
ws-show-minutes-busy = Se está trabajando en una grabación o un archivo
ws-show-connected = Conectado. Desconéctalo primero.
ws-show-knowledge-hidden = Ordin sigue recordando y sigue usando lo que contiene.
function-not-shown = { $name } no se muestra en este espacio de trabajo.
function-show = Mostrar
ws-archive = Archivar
ws-archived = “{ $name }” archivado. Está en Archivados, debajo de tus espacios de trabajo.
ws-restore = Restaurar
ws-restored = “{ $name }” restaurado.
ws-remove = Quitar espacio de trabajo…
ws-bin-title = ¿Mover este espacio de trabajo a la papelera?
ws-bin-body = Irá a la papelera, con sus enlaces, su conversación y su historial. Desde allí puedes restaurarlo. Tus documentos se quedan donde están.
ws-bin-unsent = { $count ->
    [one] También se lleva un cambio pendiente de devolver
   *[other] También se llevan { $count } cambios pendientes de devolver
  }: { $documents }.
ws-bin-verb = Mover a la papelera
ws-binned = “{ $name }” movido a la papelera. Tus documentos siguen donde estaban.
ws-undo = Deshacer
rail-archived = Archivados
rail-archived-count = Archivados, { $count }
rail-bin = Papelera
rail-bin-count = Papelera, { $count }
archived-title = Espacios de trabajo archivados
archived-lead = Espacios de trabajo que has archivado. Restaura uno para volver a trabajar en él.
archived-none = No hay ningún espacio de trabajo archivado.
bin-title = Papelera
bin-lead = Espacios de trabajo que has eliminado. Cada uno conserva sus enlaces, su conversación, su historial y los cambios pendientes de devolver hasta que vacíes la papelera. Tus documentos nunca se han movido. Un documento que envíes a la papelera va a la papelera o a la Papelera de tu ordenador, no a esta.
bin-removed-on = Eliminado el { $date }
bin-restore = Restaurar
bin-delete = Eliminar ahora…
bin-empty = Vaciar papelera…
bin-none = La papelera está vacía.
bin-restored = “{ $name }” restaurado, con su conversación, su historial y los cambios pendientes de devolver.
bin-delete-title = ¿Eliminar “{ $name }” ahora?
bin-delete-body = Se eliminan sus enlaces, su conversación y su historial. Tus documentos se quedan donde están. No se puede deshacer.
bin-delete-unsent = { $count ->
    [one] Un cambio pendiente de devolver
   *[other] { $count } cambios pendientes de devolver
  } { $count ->
    [one] se pierde
   *[other] se pierden
  }: { $documents }.
bin-delete-verb = Eliminar
bin-deleted = “{ $name }” eliminado.
bin-empty-title = ¿Vaciar la papelera?
bin-empty-body = { $count ->
    [one] Un espacio de trabajo se elimina
   *[other] { $count } espacios de trabajo se eliminan
  }, con sus enlaces, conversación e historial: { $names }. Tus documentos se quedan donde están. No se puede deshacer.
bin-empty-verb = Vaciar papelera
bin-emptied = Papelera vaciada: { $count ->
    [one] un espacio de trabajo eliminado
   *[other] { $count } espacios de trabajo eliminados
  }.

## El grupo Código del árbol lateral (ScreensModule.md SM-CG-1 a SM-CG-4)
tree-code = Código
code-row-waiting = { $count } { $count ->
    [one] cambio espera
   *[other] cambios esperan
} tu revisión
code-open-changes = Revisar cambios
code-open-terminal = Abrir terminal
code-open-settings = Ajustes del proyecto
code-open-in-editor = Abrir en el editor
code-copy-path = Copiar ruta

## Los elementos de la fase 8 del grupo Código, el selector Documentos · Código y un documento del repositorio (ScreensModule.md SM-CG-1, SM-CG-3, SM-CG-5, SM-CG-6)
code-row-both-changed = { $count } { $count ->
    [one] cambio espera
   *[other] cambios esperan
} — tú y el agente cambiasteis este archivo
# SM-CT-3: el nombre accesible de la marca Git de una fila de Código (M, A, R, C).
code-row-git-modified = Cambiado
code-row-git-new = Nuevo
code-row-git-renamed = Renombrado
code-row-git-conflicted = En conflicto
code-check-documents = Comprobar el código con los documentos
code-show-as-document = Mostrar como documento
code-show-in-code = Mostrar en Código
# SM-MK-3, SM-MK-4: a Makefile's targets above the code editor.
makefile-targets = Objetivos
makefile-run = Ejecutar
makefile-run-target = Ejecutar { $target }
makefile-unsaved = Ejecuta el Makefile guardado
# SM-CP-1 to SM-CP-9: the Commit pane in the side rail, and a file's diff.
commit-open = Confirmar…
commit-pane-title = Confirmar
commit-pane-close = Cerrar el panel Confirmar
commit-pane-resize = Cambiar el tamaño del panel Confirmar
commit-pane-count = { $chosen } de { $total } { $total ->
    [one] archivo
   *[other] archivos
}
commit-pane-review-first = Un cambio de un agente en este archivo espera tu revisión.
commit-pane-nothing = No hay nada que confirmar
commit-pane-message = Mensaje de confirmación
commit-pane-commit = Confirmar
commit-pane-commit-push = Confirmar y subir
commit-pane-committing = Confirmando…
commit-pane-done = { $count ->
    [one] Confirmado { $count } archivo
   *[other] Confirmados { $count } archivos
}
commit-pane-pushed = { $count ->
    [one] Confirmado y subido { $count } archivo
   *[other] Confirmados y subidos { $count } archivos
}
commit-pane-not-pushed = { $count ->
    [one] Confirmado { $count } archivo, sin subir
   *[other] Confirmados { $count } archivos, sin subir
}
code-row-git-deleted = Eliminado
file-diff-title = Cambios en un archivo
code-also-in-code = También { $path } en Código
code-check-question = ¿El código coincide con los documentos de este espacio de trabajo?

## Coding runs and workflows that commit (ScreensModule.md SM-CG-7 to SM-CG-9)
run-group-heading = { $request }
code-settings = Ajustes de código…
code-settings-commit = Los flujos de trabajo pueden confirmar en su propia rama de { $repository }
code-settings-commit-title = ¿Permitir que los flujos de trabajo confirmen en { $repository }?
code-settings-commit-body = Cada flujo de trabajo sigue necesitando activar su propio «Confirmar al terminar». Solo confirma en una rama propia, después de que pasen sus comprobaciones. Subir los cambios siempre te lo pregunta.
code-settings-commit-verb = Permitir que confirmen
code-settings-commit-off = Los flujos de trabajo ya no confirman en { $repository }.
workflow-commit-when-finishes = Confirmar al terminar
workflow-commit-not-allowed = No permitido en este espacio de trabajo
workflow-step-changes-code = Cambia código en { $repository }
workflow-step-repository = Repositorio
workflow-step-repository-none = Ninguno — este paso no cambia código
workflow-code-review-at-end = Revisas los cambios de código al final
workflow-code-commits-to-branch = Confirma en su propia rama, { $branch }
workflow-commit-checks-failed = Las comprobaciones fallaron, así que no se confirmó nada. Los cambios te esperan en Cambios pendientes.
changes-branch-line = { $workflow } confirmó en { $branch }
changes-bring-in = Traer
changes-push-branch = Subir…
changes-remove-branch = Quitar rama…
changes-remove-branch-title = ¿Quitar la rama { $branch }?
changes-remove-branch-body = Sus confirmaciones se quitan de este ordenador. No cambia nada en GitHub ni en GitLab.
changes-remove-branch-verb = Quitar rama
# SM-FBR-1 to SM-FBR-8: a coding run on a feature branch, watched live and finished from Changes waiting (ADR-136).
editor-changed-on-disk = Este archivo ha cambiado en el disco.
editor-reload = Volver a cargar
editor-reload-confirm = ¿Volver a cargar el archivo? Se pierden tus cambios sin guardar.
changes-run-branch = En { $branch }, a partir de { $base }
changes-run-interrupted = Interrumpida: lo que hizo hasta ahora se conserva.
changes-undo = Deshacer este cambio
changes-merge = Fusionar en { $base }
changes-discard = Descartar
changes-discard-confirm = ¿Descartar todo lo de { $branch }? No se puede deshacer.
changes-discard-yours = Tus cambios en { $files } también se pierden.
changes-merge-conflict = Estos archivos cambiaron en los dos lados. Resuélvelos y después confirma desde el panel Confirmar.
changes-wait-for-run = Espera a que termine { $run }.
code-tree-changed-both = Cambiado por ti y por el agente
agent-runs-waiting = Empieza cuando termine { $run }
approval-place-branch = { $repository } (rama { $branch })
commit-pane-title-branch = Confirmar en { $branch }
# El aviso de memoria (ScreensModule.md SM-MW-1; ADR-147).
memory-high-agent = Ordin está usando mucha memoria ({ $total } MB). La mayor parte es del agente { $agent } ({ $mb } MB).
memory-high-helper = Ordin está usando mucha memoria ({ $total } MB). La mayor parte es de un programa que Ordin inició, { $name } ({ $mb } MB). Si sigue creciendo, Ordin lo detiene antes de que tu ordenador se quede sin memoria.
memory-high-ordin = Ordin está usando mucha memoria ({ $total } MB). Si sales de Ordin y lo vuelves a abrir, se libera.
memory-stopped-agent = Tu ordenador se estaba quedando sin memoria, así que Ordin detuvo el agente { $agent } ({ $mb } MB).
memory-stopped-helper = Tu ordenador se estaba quedando sin memoria, así que Ordin detuvo { $name } ({ $mb } MB).
memory-stop-agent = Detener el agente
memory-hide = Ocultar
