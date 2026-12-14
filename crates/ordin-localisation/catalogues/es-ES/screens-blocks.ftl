# Words of the block renderer and the approval card (ScreensModule.md: step 6 Drawing a block, step 7
# Approval cards, Message catalogue entries, and the January 2026 amendment SM-SF-1, SM-SF-6, SM-SF-8).
# Each id is defined here only; the shell's own words are in screens.ftl. `{ $coordinator }` and
# `{ $product }` are filled from the brand (ADR-041).
#
# The `block-` ids below are chosen here under SA-I18N-00's pattern: step 6 quotes their wording in prose
# (for example "Ask Ordin about this", "Show more") but lists no id, so the ids are this file's.
# SPEC-GAP-1: add them to the spec's message table.

# ---- Approval card (11 §5.5). Every `approval-` id is safety wording (ADR-109). -------------------------
approval-from-ordin = De { $product }: se genera a partir de la acción, no lo escribe un agente
approval-where = Dónde:
approval-affects = Afecta a:
approval-changes = Cambia:
approval-reject = Rechazar
approval-not-now = Ahora no
approval-last-line = Nada se envía ni se cambia fuera de { $product } hasta que tú lo decidas.
approval-show-whole = Ver el mensaje completo
approval-verb-read-start = { $verb } — ya has leído el inicio
approval-decided-on = Decidido en { $place }, { $time }
approval-decided-in = Decidido en { $chat }, { $time }
approval-outside-company = Fuera de tu dominio de correo
approval-affects-version = versión { $version }

# safety
approval-bound-version-heading = { $name }: la versión que cubre esta aprobación
# safety
approval-bound-version-note = No se incluyen los cambios hechos en este archivo después de crear la tarjeta.
# safety
approval-bound-version-cut = Solo se muestra el inicio de este archivo.
# safety
approval-bound-version-unavailable = { $product } no puede mostrar la versión exacta que cubre esta aprobación. Rechaza la tarjeta si necesitas verla antes.

# safety
approval-approve-needs-version = Aprobar está desactivado porque { $product } no puede mostrar la versión exacta que cubre esta aprobación. Aun así puedes rechazarla.

# safety
card-decided = Aprobado: { $verb }.

# ScreensModule.md SM-TA-1, SM-TA-2.
card-approve-for-task = Aprobar para esta tarea
# safety
card-decided-for-task = Aprobado para esta tarea: { $verb }. Ordin no volverá a preguntar por esto hasta que acabe la tarea.

# ScreensModule.md SM-FD-3, SM-FD-4.
card-fold = { $approved } aprobados · { $declined } rechazados
card-fold-approved = { $approved } aprobados
card-fold-declined = { $declined } rechazados
card-declined = Rechazado: { $verb }.

# ---- Blocks (11 §5.15) ----------------------------------------------------------------------------------
block-cannot-show = Esta parte no se puede mostrar.
report-as-of = a fecha de { $time }
report-sources = De dónde salen estas cifras
report-show-as-table = Mostrar como tabla
telegram-message-instruction-note = Este mensaje pide a { $product } que haga algo. Se muestra solo como información.

# `memory-cited-by-agent`, `memory-cited-by-an-agent` (SM-SF-6) and `slack-message-instruction-note` are
# defined in screens-fixed.ftl, which was there first; the blocks use them from there.

# Actions every kind may offer.
block-ask-about-this = Preguntar a { $coordinator } sobre esto
block-ask-about-these = Preguntar a { $coordinator } sobre estos
block-ask-about-agent = Preguntar a { $coordinator } sobre este agente
block-ask-why = Preguntar a { $coordinator } por qué
block-ask-more-changes = Pedir más cambios
block-review = Revisar
block-show-more = Mostrar más
block-close-preview = Ocultar
block-not-now = Ahora no

# What the person sends with those actions (written in the conversation as the person's own message).
block-ask-text-this = Cuéntame más sobre “{ $title }”.
block-ask-text-these = Cuéntame más sobre estos documentos.
block-ask-text-agent = Cuéntame más sobre el agente “{ $agent }”.
block-ask-text-figures = Cuéntame más sobre estas cifras.
block-ask-text-more-changes = Me gustaría más cambios en esto.
block-ask-text-progress = ¿Cómo va esto?
block-ask-text-why = ¿Por qué no se puede mostrar “{ $title }”?
block-reply-text = Redacta una respuesta al mensaje de { $sender } en #{ $channel }.
block-reply-email-text = Redacta una respuesta al correo de { $sender }.
block-reply-reference = Referencia del mensaje: { $id }

# Titles of blocks that carry none (tab titles and one-line cards).
block-title-preview = Un documento
block-title-document = Un documento
block-title-changes = Cambios
block-title-key-figures = Cifras clave
block-title-offer = Algo que decidir
block-title-crew-plan = Un equipo de agentes

# Files and attachments.
block-file-unnamed = Un archivo
block-attachments = Adjuntos
block-file-saved = Guardado.
block-save-file = Guardar archivo
block-save-attachment = Guardar adjunto
block-no-messages = Todavía no hay mensajes.

# Question and form.
block-answer-other = Otra cosa
block-answer-send = Responder
# SM-DIS-1: set a waiting question or form aside without answering it.
block-skip = Omitir
block-dismiss = Descartar
block-filled-by-ordin = Rellenado por { $coordinator }

# Tables, figures and sources.
block-table-search = Buscar en esta tabla
block-table-no-rows = Ninguna fila coincide.
block-figure-up = Sube un { $percent } respecto a { $against }
block-figure-down = Baja un { $percent } respecto a { $against }
block-figure-same = Sin cambios respecto a { $against }
block-figure-was = { $against }: { $value }
block-source-documents = { $documents }
block-source-document = { $name } (versión { $version })
block-source-company-system = { $system }, leído el { $date } a las { $time }
block-source-earlier-result = Un resultado anterior
block-source-worked-out = Calculado por { $agent } a partir de { $files }

# Changes.
block-changes-before = Antes
block-changes-after = Después
block-changes-removed = eliminado
block-changes-added = añadido

# Chat lists.
block-reply-with-ordin = Responder con { $coordinator }
block-open-in-slack = Abrir en Slack
block-thread-replies = { $count ->
    [one] 1 respuesta
   *[other] { $count } respuestas
}

# Email.
block-email-from = De
block-email-to = Para
block-email-send = Enviar…
block-email-edit = Editar
block-email-save-to-drafts = Guardar en borradores del correo
block-email-saved-to-drafts = Guardado en tus borradores del correo.
block-email-discard = Descartar
block-email-discard-title = ¿Descartar este borrador?
block-email-drafted-by = Redactado por { $agent }
block-email-drafted-by-an-agent = Redactado por un agente

# Offers, checklists, agents, crews, memory.
block-offer-save-question = ¿Guardar esto como flujo de trabajo para poder volver a ejecutarlo?
block-offer-save-question-named = ¿Guardar “{ $name }” para poder volver a ejecutarlo?
block-workflow-saved = Flujo de trabajo “{ $name }” guardado.
block-offer-update-question = ¿Actualizar el flujo de trabajo con lo que ha cambiado esta vez?
block-offer-update-question-named = ¿Actualizar “{ $name }” con lo que ha cambiado esta vez?
block-offer-save = Guardar como flujo de trabajo…
block-offer-update = Actualizar el flujo de trabajo…
block-publish-checked = Publicar los elementos marcados…
block-agent-search = Buscar agentes
access-can-read-and-change = { $agent } puede leer y cambiar { $folder }
access-can-read = { $agent } puede leer { $folder }
block-agent-none = Ningún agente coincide.
block-estimate-light = Uso ligero
block-estimate-medium = Uso medio
block-estimate-heavy = Uso intenso
block-estimate-turns = unos { $min } a { $max } turnos
block-estimate-day = unos { $percent } del uso de un día normal
block-estimate-ask-first = { $coordinator } pregunta antes de empezar un trabajo de este tamaño.
block-crew-members-heading = Agentes de este equipo
block-crew-member = { $agent }: { $role }
block-crew-agent-unknown = Un agente
block-crew-limits-heading = Límites
block-crew-limit-rounds = Rondas: hasta { $count }
block-crew-limit-time = Tiempo: hasta { $minutes } min
block-crew-limit-requests = Peticiones: hasta { $count }
block-crew-limit-running = Agentes a la vez: hasta { $count }
block-crew-limit-repeat = Mismo fallo permitido: { $count } veces
block-crew-approval-points = Te pregunta primero: { $points }
block-crew-start = Iniciar
block-crew-started = Iniciado
block-crew-not-startable = Este plan no se puede iniciar.
block-open-knowledge = Abrir Conocimiento

# ---- Progress in three layers (11 §5.4): the same words everywhere progress is shown --------------------
progress-now = Ahora: { $sentence }, paso { $n } de { $total }
progress-waiting = Esperando por ti: { $what }
progress-running-for = Lleva en marcha { $minutes } min
progress-last-checked = última comprobación hace { $seconds } segundos
progress-step-done = hecho
progress-step-now = ahora
progress-step-next = siguiente
progress-step-skipped = omitido
progress-plan-changed = El plan ha cambiado: { $what }
progress-show-what-happened = Mostrar qué ha pasado
progress-no-activity = Hecho: el agente no informa de actividad en este paso
progress-count-of = Elementos revisados: { $done } de { $total }
progress-count-so-far = Acciones realizadas hasta ahora: { $done }
progress-count-percent = Elementos revisados: { $done } de { $total } · { $percent }%
progress-running-for-seconds = Lleva en marcha { $seconds } s
progress-doing = Haciendo: { $line }
progress-member-now = { $agent }: { $sentence }
progress-stop-note = Detener: los archivos escritos hasta ahora se conservan
progress-every-week = Cada semana…

# ---- Ready to publish (SM-SF-8) -----------------------------------------------------------------------
ready-kind-changed = Cambiado desde que se publicó

# A Markdown table's scrolling region (ScreensModule.md SM-MT-5, SM-MT-7).
markdown-table = Tabla

# A Mermaid diagram in a Markdown document, and the line when it cannot be drawn (ScreensModule.md SM-MM-3, SM-MM-7, SM-MM-10).
markdown-diagram = Diagrama
markdown-diagram-failed = Este diagrama no se puede dibujar. Su texto se muestra abajo.

# ---- Undo the changes a task made (ScreensModule.md SM-UR-1 to SM-UR-6) -------------------------------
run-change-changed = modificado
run-change-created = nuevo
run-change-deleted = eliminado
run-change-not-undoable = { $reason }
run-undo = Deshacer estos cambios…
run-undo-too-many = El agente cambió demasiados archivos para deshacerlos aquí.
run-undo-done = Estos cambios se han deshecho.
run-undo-title = ¿Deshacer los cambios que { $agent } hizo en { $count } archivos?
run-undo-title-unnamed = ¿Deshacer los cambios del agente en { $count } archivos?
run-undo-body = Los archivos modificados vuelven a como estaban antes de empezar, los archivos nuevos van a la Papelera y los archivos eliminados vuelven. Lo que se haya cambiado desde que terminó se deja como está.
run-undo-body-some-kept = { $kept } de los archivos que cambió no se pueden deshacer y se quedan como están.
run-undo-verb = Deshacer cambios
run-undone = { $count ->
    [one] Se ha restaurado 1 archivo.
   *[other] Se han restaurado { $count } archivos.
}
run-undone-skipped = { $skipped } sin tocar:
run-undone-skipped-file = { $file }: { $reason }

# SM-AU-5 to SM-AU-7, SM-AU-10 (amendment 2026-02-26; Approved by the user 2026-02-26).
choice-note-label = Decisión que tomó Ordin
choice-chosen = Ordin eligió { $chosen } para { $member }
choice-question = Pregunta: { $question }
choice-because = Porque: { $principle }
choice-not-chosen = No elegido: { $options }
choice-change = Elegir otra cosa
choice-other = Otra cosa…
choice-send = Enviar
choice-told = Enviado a { $member }: { $choice }
choice-redone = { $member } está repitiendo este paso con tu elección
choice-closed = Este paso ha terminado, así que la decisión ya no se puede cambiar.
question-recommended = Recomendado
