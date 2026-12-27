# Words of Home, Search or go to…, Settings (every section), Diagnostics and Earlier conversations
# (ScreensModule.md: Message catalogue entries; the ADR-102, -106, -108, -109, -112/113, -114 and -115
# amendments; the January 2026 amendment's Actions group). Each id is defined here only; the shell's
# own words are in screens.ftl. `{ $coordinator }` is filled from the brand.

# ---- Home --------------------------------------------------------------------------------------------
home-waiting = Esperando tu respuesta
home-running = En marcha ahora
home-since = Desde la última vez que miraste
home-all-workspaces = Todos los espacios de trabajo
home-nothing-running = Nada en marcha ahora
home-show-progress = Mostrar progreso
home-open-handover-link = Abrir un enlace de traspaso…
home-open-handover-link-hint = Pega el enlace del mensaje de Slack o del correo.
home-handover-link-following = ordin ahora sigue { $place }; el traspaso aparecerá cuando se pueda leer.

# ---- Search or go to… --------------------------------------------------------------------------------
search-go-to = Ir a
search-found = Encontrado en páginas y documentos
search-actions = Acciones
search-footer = ↑↓ para moverte · Intro para abrir · Esc para cerrar
search-other-workspace = Para usarlo aquí, añádelo a este espacio de trabajo.
search-action-home = Inicio
search-action-new-workspace = Nuevo espacio de trabajo
search-action-add-documents = Añadir documentos
search-action-summarise = Resumir
search-action-clear = Borrar
search-action-earlier-conversations = Conversaciones anteriores
search-action-settings = Ajustes

# ---- Settings: section names -------------------------------------------------------------------------
settings-section-sign-ins = Inicios de sesión
settings-section-agent-repositories = Repositorios de agentes
settings-section-email = Correo
settings-section-telegram = Telegram
settings-section-slack = Slack
settings-section-jira = Jira
settings-section-servers = Servidores
settings-section-dictation = Dictado
settings-section-how-ordin-talks = Cómo te habla { $coordinator }
settings-section-language = Idioma
settings-section-using-your-plan = Uso de tu plan
settings-section-notifications = Notificaciones
settings-section-history = Historial
settings-section-display = Pantalla
settings-section-code = Código
settings-section-what-ordin-remembers = Memoria
settings-section-knowledge-agents = Agentes de conocimiento
settings-section-diagnostics = Diagnóstico
settings-section-about = Actualizaciones

# ---- Settings: History and Display -------------------------------------------------------------------
settings-history-line = Conservar conversaciones e historial durante { $days } días
settings-history-invalid = Escribe un número entero de días, 1 o más.
settings-history-only-way = Es la única forma en que se eliminan las conversaciones anteriores. Nunca se eliminan una aprobación pendiente ni el trabajo que sigue en marcha.
settings-appearance = Apariencia: igual que este equipo / Claro / Oscuro

# ---- Settings: Sign-ins ------------------------------------------------------------------------------
signin-gitlab-paste-token = Pega un token de acceso de GitLab
signin-import-certificate = Importar un certificado…

# ---- Settings: Slack ---------------------------------------------------------------------------------
settings-slack-fixed = Cada publicación se te muestra antes de publicarse, salvo que hayas establecido una regla para ella.
settings-slack-signed-in = Has iniciado sesión en { $workspace } como { $name }.
settings-slack-sign-in = Iniciar sesión en Slack…
settings-slack-own-app = Conectar tu propia aplicación de Slack…
settings-slack-own-app-steps = Crea una aplicación en tu espacio de trabajo de Slack con esta descripción y luego pega aquí su ID de cliente.
settings-slack-not-approved = Tu espacio de trabajo de Slack necesita que un administrador apruebe las aplicaciones, así que ordin no puede conectarse. Los traspasos siguen yendo por correo.
settings-slack-rules = Se publica sin preguntar
settings-slack-rule-line = { $kind } en #{ $channel } · hasta { $cap } al día · { $state }
settings-slack-rule-off = Desactivar
settings-slack-rules-off-by-company = Tu configuración compartida pide que cada publicación de Slack se te muestre primero.
settings-slack-more-permissions = Para enviar a alguien un mensaje de Slack y encontrarlo por su dirección de correo, ordin necesita dos permisos más de Slack.

# ---- Settings: Jira ----------------------------------------------------------------------------------
settings-jira-intro = Conecta Jira para que ordin pueda leer las incidencias que enlaces y traspasar trabajo sobre ellas. ordin solo escribe en Jira cuando apruebas un traspaso.
settings-jira-site = Tu sitio de Jira, por ejemplo acme.atlassian.net
# SM-JS-2: the site field is empty, so nothing was sent.
settings-jira-site-needed = Escribe tu sitio de Jira, por ejemplo acme.atlassian.net.
settings-jira-email = La dirección de correo con la que inicias sesión en Jira
settings-jira-token = Token de API
settings-jira-token-guide = En tu cuenta de Atlassian, abre Seguridad, luego Tokens de API, crea un token y pégalo aquí. No necesitas permiso de nadie.
settings-jira-connect = Conectar
settings-jira-oauth = Iniciar sesión con Atlassian…
settings-jira-oauth-unavailable = Iniciar sesión con Atlassian todavía no está disponible en esta versión. Usa un token de API en su lugar.
settings-jira-connected = Conectado a { $site } como { $name }
settings-jira-disconnect = Desconectar Jira…
settings-jira-other-site = ordin ya está conectado a otro sitio de Jira. Desconéctalo primero.

# ---- Settings: Servers -------------------------------------------------------------------------------
server-connect = Conectar a un servidor…
server-address = Su dirección
server-code = El código de quien gestiona tu servidor de ordin
server-connect-verb = Conectar
server-code-failed = Ese código no funciona. Pide uno nuevo a quien gestiona tu servidor de ordin.
server-disconnect = Desconectar este equipo…
server-disconnect-title = ¿Desconectar este equipo de { $server }?
server-disconnect-body = El servidor sigue funcionando. Puedes volver a conectarte con un código nuevo.
server-remove = Quitar este servidor…
server-connect-again = Volver a conectar…
server-languages = Idiomas…
server-update-available = { $server } puede actualizarse a ordin { $version }.
server-update-button = Actualizar servidor…
server-update-confirm-title = ¿Actualizar { $server } a ordin { $version }?
server-update-confirm-body = El trabajo que se ejecuta en { $server } se detiene y se marca como interrumpido. El servidor se reinicia en menos de un minuto y luego continúa.
server-update-confirm-verb = Actualizar servidor
server-update-started = { $server } se está actualizando. Volverá en menos de un minuto.
server-update-notes = Novedades de esta versión

# ---- Settings: About and updates (ADR-114, ADR-072) --------------------------------------------------
about-version = Versión { $version }
about-check = Buscar actualizaciones
about-checking = Buscando actualizaciones…
about-up-to-date = ordin está actualizado.
about-downloading = Preparando ordin { $version }…
about-ready = ordin { $version } está listo.
about-could-not-check = ordin no pudo buscar actualizaciones. Inténtalo más tarde.
about-whats-new = Novedades
about-whats-new-none = No hay notas para esta versión.
update-ready-line = ordin { $version } está listo.
update-restart = Reiniciar para actualizar
update-later = Ahora no
update-restarting = Reiniciando para actualizar…
update-ask-administrator = ordin { $version } está disponible. Esta copia se instaló para todos los usuarios de este equipo, así que instala la nueva versión de la misma forma.
whats-new-title = Novedades de ordin { $version }
whats-new-got-it = Entendido

# ---- Settings: Knowledge agents (ADR-112, ADR-115) ---------------------------------------------------
knowledge-agents-intro = Un agente de conocimiento responde a partir del conocimiento de tu organización. Cuando la memoria propia de Ordin no basta, consulta a los agentes que conectes aquí. Solo se envía tu pregunta, nunca tu conversación ni tus archivos.
knowledge-agents-workspace = Para el espacio de trabajo
knowledge-agents-none = Este espacio de trabajo no está conectado a ningún agente de conocimiento. Funciona como siempre.
knowledge-agents-connect = Conectar un agente de conocimiento…
knowledge-agents-connect-title = Conectar un agente de conocimiento
knowledge-agents-address = La dirección del agente de conocimiento
knowledge-agents-address-help = Pide al equipo que lo gestiona su dirección. Inicias sesión con tu cuenta de trabajo.
knowledge-agents-connect-verb = Conectar
knowledge-agents-record-on = Este agente de conocimiento guarda un registro de las fuentes que usó cada respuesta, durante { $days } días. El registro nunca contiene tu pregunta ni tu nombre.
knowledge-agents-record-off = Este agente de conocimiento no guarda ningún registro de las fuentes que usaron sus respuestas.
knowledge-agents-connected = Conectado. Ordin preguntará a { $name } cuando su memoria propia no baste.
knowledge-agents-set-by-company = Fijado en tu configuración compartida
knowledge-agents-last-answered = Última respuesta: { $when }
knowledge-agents-never-answered = Todavía no se ha preguntado
knowledge-agents-details = Detalles
knowledge-agents-places = Lee { $count } lugares
knowledge-agents-as-of = Actualizado a { $when }
knowledge-agents-remove = Quitar
knowledge-agents-remove-confirm = ¿Dejar de preguntar a { $name }? Ordin responderá solo con la memoria de este espacio de trabajo.
knowledge-agents-removed = Quitado. Ordin ya no preguntará a { $name }.
knowledge-agents-sign-in-to-include = Inicia sesión en { $system } en ordin para incluir lo que puedas leer allí.
knowledge-agents-account-linked = { $system }: tu cuenta está vinculada.
knowledge-agents-account-refused = { $system } no aceptó el inicio de sesión de ordin para este agente de conocimiento.

# ---- Settings: Language (ADR-109) --------------------------------------------------------------------
language-picker-label = Idioma que usa ordin
language-follow-computer = Igual que este equipo
language-made-by-you = Creado por ti
language-imported = Importado
language-edit = Editar textos
language-export = Exportar…
language-import = Importar…
language-make = Crear un idioma nuevo…
language-yours = Tus idiomas
language-state-drafting = Redactando { $done } de { $total }
language-stop-drafting = Detener la redacción
language-state-needs-checking = Pendiente de revisión: { $count } { $count ->
    [one] mensaje de aprobación
   *[other] mensajes de aprobación
}
language-state-ready-to-use = Revisado: listo para usar
language-state-needs-changing = { $count } { $count ->
    [one] mensaje necesita
   *[other] mensajes necesitan
} cambios tras la actualización
language-state-in-english = { $count } { $count ->
    [one] mensaje
   *[other] mensajes
} todavía en inglés
language-ask-ordin-draft = Pedir a Ordin que los redacte
language-state-in-use = En uso
language-open = Abrir
language-screen-title = Textos: { $language }
language-use = Usar este idioma
language-use-check-first = Revisa antes los textos de aprobación
language-restore-all = Restaurar todo…
language-restore-all-verb = Restaurar todo
confirm-restore-all-title = ¿Restaurar todo { $language } a los textos con los que llegó ordin?
confirm-restore-all-body = Se eliminan tus { $count } cambios.
language-remove = Quitar este idioma…
language-remove-verb = Quitar
confirm-remove-language-title = ¿Quitar { $language }?
confirm-remove-language-body = Sus textos se borran de este equipo. Expórtalo antes si quizá lo quieras volver a usar.
language-search-label = Buscar texto
language-area-label = Parte de ordin
language-area-all = Todas las partes
language-only-needs-checking = Pendiente de revisión
language-only-in-english = En inglés
language-only-edited = Editado
language-only-needs-changing = Hay que cambiarlo
language-results = { $count } { $count ->
    [one] mensaje
   *[other] mensajes
}
language-shows-english = Se muestra en inglés
language-source-shipped = Incluido con ordin
language-source-edited = Editado por ti
language-source-drafted = Redactado por Ordin
language-source-imported = Importado
language-source-english = En inglés
language-approval-wording = Textos de aprobación
language-edit-message = Editar
language-restore = Restaurar
language-edit-label = Texto en { $language }
language-mark-checked = Marcar como revisado
language-mark-all-checked = Marcar todo lo mostrado como revisado
language-make-name = Nombre del idioma
language-make-tag = Código del idioma
language-make-tag-hint = Por ejemplo ja para japonés, o pt-BR para portugués de Brasil
language-make-estimate = Uso estimado: { $band }, unos { $min } a { $max } turnos del modelo, para { $count } mensajes.
language-make-no-estimate = { $count } mensajes por redactar.
language-band-light = ligero
language-band-medium = medio
language-band-heavy = intenso
language-make-review-line = Antes de usarlo, revisas los textos en las tarjetas de aprobación.
confirm-replace-language-title = ¿Reemplazar tu { $language }?
confirm-replace-language-body = Los textos del archivo sustituyen a los que tienes ahora.
language-replace-verb = Reemplazar
language-import-report = Se importaron { $stored } mensajes; { $unknown } no conocidos aquí se dejaron fuera; { $english } se muestran en inglés.
language-import-left-out = { $count } { $count ->
    [one] mensaje no superó las comprobaciones y se dejó
   *[other] mensajes no superaron las comprobaciones y se dejaron
} fuera.
language-show-which = Mostrar cuáles

# ---- Earlier conversations (ADR-108) -----------------------------------------------------------------
conv-picker-label = Conversación: { $name }
conv-picker-new = Nueva conversación
conv-picker-current = Actual
conv-picker-all = Todas las conversaciones anteriores ({ $count })
conv-picker-none = No hay conversaciones anteriores
conv-picker-date = { $date } · { $count } mensajes
conv-continue = Continuar esta conversación
conv-continue-waits = Espera a que termine el equipo
confirm-continue-title = ¿Continuar esta conversación?
confirm-continue-body = Ordin deja de trabajar desde la conversación actual y trabaja desde “{ $name }”. Se conservan ambas y no se elimina nada.
confirm-continue-verb = Continuar
conv-continued-line = Continuada { $time } · mensajes anteriores ({ $count })
conv-continued-show = Mostrar
conv-continued-hide = Ocultar
conv-continued-announce = Continuando “{ $name }”
conv-continued-from = Continuada { $time }
conv-item-moved = Movido a la conversación actual

# ---- Run again (Home) --------------------------------------------------------------------------------
progress-run-again = Ejecutar de nuevo…

# ---- Words the spec quotes as button or sentence text without giving them an id ----------------------
# SPEC-GAP-7: ScreensModule.md names these as **Save**, **Next**, **Keep it**, **Sign out**, **Allow…** and
# the https sentence of UI_KNOWLEDGE_ADDRESS_NOT_HTTPS but lists no message id. The ids below are proposals
# to be adopted by the spec; the text is the spec's own.
knowledge-agents-address-not-https = Usa una dirección que empiece por https://.
knowledge-agents-keep-it = Conservarlo
language-save = Guardar
language-make-next = Siguiente
settings-slack-sign-out = Cerrar sesión
settings-slack-allow = Permitir…
settings-show-more = Mostrar más
# **Ask Ordin about it** on an earlier conversation (step 9, Earlier conversations row) is quoted without an id.
conv-ask-about = Preguntar a { $coordinator } sobre ello


# ---- Catch-up of words (ScreensModule.md, New messages) ------------------------------
home-nothing-waiting = Nada está esperando tu respuesta
home-nothing-since = Nada nuevo desde la última vez que miraste
home-group-hosted-agents = Agentes alojados
home-group-no-workspace = No está en ningún espacio de trabajo
search-result-count = { $count ->
    [one] { $count } resultado
   *[other] { $count } resultados
}
search-no-results = Sin resultados
server-paste-line-hint = O pega aquí la línea que te dieron y deja el código vacío.
server-update-self-unavailable = Este servidor no puede actualizarse solo. Quien lo gestiona instala las versiones nuevas.
settings-slack-rule-kind-handover-notices = Avisos de traspaso
settings-slack-rule-kind-ordin-answers = Respuestas de Ordin
settings-slack-rule-state-on = activado
settings-slack-rule-state-off = desactivado
settings-set-by-company = Fijado en tu configuración compartida
settings-repos-locked = No se puede quitar
settings-repos-format-ordin = formato de ordin
settings-repos-format-apm = formato de APM
settings-repos-agent-count = { $count ->
    [one] 1 agente
   *[other] { $count } agentes
}
settings-repos-show-parts = Mostrar sus partes
settings-repos-rename = Cambiar nombre…
settings-repos-rename-field = Nombre nuevo para este repositorio de agentes
settings-repos-rename-verb = Cambiar nombre
settings-repos-remove = Quitar…
settings-repos-remove-title = ¿Quitar { $name }?
settings-repos-remove-body = ordin deja de leer este repositorio de agentes. Puedes volver a añadirlo más adelante.
settings-repos-remove-verb = Quitar
# CAT-MY-1: the person's own agent repository on this computer.
catalogue-my-agents = Mis agentes
settings-repos-add = Añadir un repositorio de agentes…
settings-repos-add-address = La dirección web del repositorio de agentes
settings-repos-add-look = Buscarlo
settings-repos-add-found = { $count ->
    [one] 1 agente encontrado · { $format }
   *[other] { $count } agentes encontrados · { $format }
}
settings-repos-add-name = Nombre que se muestra en ordin
settings-repos-add-cannot-publish = Puedes añadir agentes desde él, pero no puedes publicar en él.
settings-repos-add-verb = Añadir
settings-email-fixed = Cada correo se te muestra antes de enviarse. Esto no se puede desactivar.
settings-email-mailbox = Tu buzón
settings-email-signed-in-password = Has iniciado sesión con tu contraseña, guardada en el llavero de este equipo
settings-email-signed-in-account = Has iniciado sesión con tu cuenta de trabajo
settings-email-change-password = Cambiar contraseña
settings-email-sign-out = Cerrar sesión del correo
settings-email-check-refused = Tu servidor de correo no aceptó esta contraseña. Revísala e inténtalo de nuevo.
settings-email-check-not-secure = No se puede acceder de forma segura a tu servidor de correo, así que ordin no se ha conectado. Inténtalo más tarde.
settings-email-add-signature = Añadir mi firma
settings-email-signature = Tu firma
settings-email-foot-line = Indicar al final que lo redactó un agente
settings-email-foot-line-required = Exigido por tu configuración compartida
settings-email-check = Buscar correo nuevo
settings-email-check-every-15 = Cada 15 minutos
settings-email-check-on-open = Solo cuando abro el espacio de trabajo
settings-email-workspaces = Correo en tus espacios de trabajo
settings-telegram-fixed = Cada publicación se te muestra antes de publicarse. Esto no se puede desactivar.
settings-telegram-not-allowed = Tu configuración compartida no permite Telegram aquí.
settings-telegram-tools-off = Telegram no está disponible aquí.
settings-telegram-no-app = Telegram no está en este equipo. Instálalo para vincular aquí grupos de Telegram.
settings-telegram-no-bot = No hay ningún bot de Telegram configurado para ordin.
settings-telegram-bot = Tu bot: { $name } (@{ $username })
settings-telegram-admin-note = Tu bot solo ve los mensajes dirigidos a él en los grupos donde no es administrador.
settings-telegram-remove = Quitar Telegram
settings-telegram-set-up = Configurar Telegram
settings-telegram-key = La clave del bot
settings-telegram-connect = Conectar
settings-dictation-available = El dictado está listo en { $language }.
settings-dictation-needs-assets = El dictado se prepara la primera vez que lo uses.
settings-voice-fixed = Ordin siempre usa palabras sencillas y se mantiene breve. Elige cómo suena.
settings-voice-tone = Tono
settings-voice-tone-friendly = Amigable
settings-voice-tone-neutral = Neutro
settings-voice-tone-warm = Cercano
settings-voice-tone-direct = Directo
settings-voice-formality = Formalidad
settings-voice-formality-everyday = Cotidiano
settings-voice-formality-formal = Formal
settings-voice-length = Extensión
settings-voice-length-brief = Breve
settings-voice-length-shortest = Lo más corto
settings-voice-call-me = Llamarme
settings-voice-notes = Notas para Ordin
settings-voice-notes-example = Soy nuevo en compras; explica un término la primera vez que lo uses
settings-voice-notes-limit = Las notas cambian cómo explica Ordin, nunca lo que puede hacer
settings-voice-company-default = Lo que predetermina tu configuración compartida
settings-plan-today = Hoy
settings-plan-today-line = Hoy has usado { $share } del plan de un día normal.
settings-plan-details = Detalles
settings-plan-today-details = { $turns } turnos del modelo · { $percent } en modelos más pequeños · { $answered } respondidas por ordin sin el modelo
settings-plan-choice = Cómo usa Ordin tu plan
settings-plan-choice-save = Ahorrar en mi plan
settings-plan-choice-balanced = Equilibrado
settings-plan-choice-best = Mejores resultados
settings-plan-choice-save-line = Modelos más pequeños siempre que basten; pregunta antes de tareas de dificultad media o alta
settings-plan-choice-balanced-line = Ordin elige el modelo para cada paso; el más capaz solo donde hace falta
settings-plan-choice-best-line = Los modelos más capaces para conversar, planificar y redactar
settings-plan-choice-custom = Personalizado
settings-plan-without-model = Responder las peticiones sencillas sin el modelo
settings-plan-reuse = Reutilizar una respuesta cuando nada ha cambiado
settings-plan-only-needed = Dar a los agentes solo las partes que necesitan
settings-plan-continue-after-break = Tras una pausa de más de una hora, continuar desde un resumen
settings-plan-summarise = Resumir las conversaciones largas
settings-plan-summarise-early = Pronto (ahorra más)
settings-plan-summarise-nearly-full = Cuando la conversación casi esté llena
settings-plan-summarise-only-asked = Solo cuando lo pida
settings-plan-ask-before = Preguntar antes de un trabajo estimado como
settings-plan-ask-heavy = Intenso
settings-plan-ask-medium-or-heavy = Medio o intenso
settings-plan-ask-never = No preguntar nunca
settings-plan-agents-at-once = Agentes trabajando a la vez
settings-plan-more = Más opciones
settings-plan-show-usage = Mostrar el consumo en cada ejecución
settings-plan-thinking = Cuánto piensa Ordin antes
settings-plan-thinking-low = Menos
settings-plan-thinking-automatic = Lo decide Ordin
settings-plan-thinking-high = Más
settings-notify-intro = ordin muestra una notificación en tu equipo solo para lo que tengas activado aquí.
settings-notify-approvals = Aprobaciones pendientes de ti
settings-notify-finished-work = Tareas y equipos terminados
settings-notify-questions = Preguntas que paralizan el trabajo hasta que respondes
settings-notify-draft-reviews = Revisiones de tus borradores en GitHub
settings-notify-handovers = Traspasos hacia ti y devueltos a ti
settings-code-open-in = Abrir el código en
settings-code-no-ide = No se ha encontrado ningún IDE en este equipo.
settings-code-languages = Revisión de código por lenguaje
settings-code-on = Activado

# ---- Settings walk-through (ScreensModule.md, Settings walk-through amendment; amended January 2026 (user decision)) ----
settings-section-menu = Sección
settings-default = (predeterminado)
settings-saved = Guardado
signin-intro = Ordin los usa para leer y publicar tus documentos, código y mensajes. Tus contraseñas se quedan en el llavero de este equipo.
signin-service = { $name }, { $for }
signin-for-github = para tu biblioteca de agentes y tus documentos de GitHub
signin-for-gitlab = para repositorios y documentos de GitLab
signin-for-microsoft = para SharePoint y correo
signin-for-google = para el correo
signin-for-confluence = para tus páginas de Confluence
signin-for-slack = para traspasos y mensajes en Slack
signin-for-mail = para tu correo de trabajo
signin-for-oidc = para agentes de conocimiento y tus otros servicios de trabajo
signin-signed-in-until = Sesión iniciada hasta { $date }
signin-signed-out-of = Sesión cerrada en { $service }.
signin-gitlab-token-hint = Créalo en GitLab en Preferencias y luego en Tokens de acceso personal. Se guarda en el llavero de este equipo.
signin-gitlab-token-empty = Pega primero un token.
signin-gitlab-save = Guardar token
# SM-NS-2.6 (amended January 2026; user decision; Approved by the user January 2026): GitHub with no GitHub App in this build.
signin-github-paste-token = Pega un token de acceso personal de GitHub
signin-github-token-why = Esta copia de ordin se conecta a GitHub con un token que creas tú. No necesitas permiso de nadie.
signin-github-token-step-1 = En GitHub, abre Settings, luego Developer settings, después Personal access tokens, y elige Fine-grained tokens.
signin-github-token-step-2 = Genera un token nuevo. En Repository access, elige los repositorios que ordin puede usar: tu biblioteca de agentes, los repositorios que guardan tus documentos y los espacios de trabajo compartidos de tu equipo.
signin-github-token-step-3 = En Repository permissions, pon estos dos en Read and write: Contents y Pull requests. ordin necesita ambos para leer y publicar tus documentos y agentes y para seguir las revisiones de tus borradores. Luego genera el token y pégalo aquí.
signin-github-open-token-page = Abrir la página de tokens de GitHub
signin-github-token-hint = ordin comprueba el token con GitHub antes de guardarlo en el llavero de este equipo.
signin-github-token-empty = Pega primero un token.
signin-github-token-refused = GitHub no aceptó ese token. Comprueba que lo copiaste entero y que no ha caducado, o abre la página de tokens de GitHub y crea uno nuevo.
signin-github-save = Guardar token
signin-not-available = Todavía no disponible en esta versión
signin-row-show = Mostrar las formas de iniciar sesión en { $service }
signin-row-hide = Ocultar las formas de iniciar sesión en { $service }
signin-way-one-click = Con un clic
signin-way-token = Con un token
signin-way-ssh = Con una clave SSH
signin-github-ssh-why = Una clave SSH permite a ordin descargar y enviar tu trabajo a GitHub sin token. Algunas funciones, como las pull requests, siguen necesitando el token.
signin-github-ssh-choose = Clave SSH
signin-github-ssh-none = No usar clave SSH
signin-github-ssh-no-keys = Todavía no tienes claves SSH. Crea una aquí.
signin-github-ssh-create = Crear una clave nueva
signin-github-ssh-public = Tu clave pública
signin-github-ssh-add = Añade esta clave pública en la configuración de GitHub, en Claves SSH, y luego comprueba que funciona.
signin-github-ssh-open-page = Abrir la página de claves SSH de GitHub
signin-github-ssh-copy = Copiar la clave pública
signin-github-ssh-copied = Clave pública copiada.
signin-github-ssh-check = Comprobar que funciona
signin-github-ssh-checking = Comprobando con GitHub…
signin-github-ssh-works = Funciona. ordin usa esta clave para tus repositorios de GitHub.
signin-github-ssh-refused = GitHub no aceptó esta clave. Añade la clave pública en tu configuración de GitHub e inténtalo de nuevo. No se puede usar una clave protegida con contraseña.
signin-github-ssh-unreachable = ordin no pudo conectar con GitHub. Revisa tu conexión a internet e inténtalo de nuevo.
signin-hide = Ocultar
signin-mail-password-empty = Escribe primero tu contraseña.
signin-mail-sso-note = Tu servidor de correo usa tu cuenta de trabajo. Escribe tu dirección de correo y termina de iniciar sesión en tu navegador.
# SM-NS-2.11 (amended January 2026; user decision; Approved by the user January 2026): Confluence with an
# API token the person makes; confluence.connect_token and confluence.connect_with_jira.
signin-way-api-token = Con un token de API
signin-confluence-token-why = Conecta Confluence con un token de API que creas tú en tu cuenta de Atlassian. No necesitas permiso de nadie.
signin-confluence-site = Tu sitio de Confluence
signin-confluence-site-placeholder = https://your-site.atlassian.net
signin-confluence-site-needed = Escribe tu sitio de Confluence, por ejemplo https://your-site.atlassian.net.
signin-confluence-email = La dirección de correo con la que inicias sesión en Atlassian
signin-confluence-token-how = En la página de tokens de Atlassian, elige Crear token de API, ponle un nombre como ordin, y luego copia el token y pégalo abajo.
signin-confluence-open-token-page = Abrir la página de tokens de Atlassian
signin-confluence-token = Token de API
signin-confluence-token-hint = ordin comprueba el token con Confluence antes de guardarlo en el llavero de este equipo.
signin-confluence-token-empty = Pega primero un token.
signin-confluence-connect = Conectar
signin-confluence-use-jira = Usar mi inicio de sesión de Jira para { $site }
signin-confluence-connected = Conectado a { $site } como { $name }
signin-confluence-disconnect = Desconectar
signin-confluence-disconnected = Confluence desconectado y token eliminado del llavero de este equipo.
signin-confluence-replace-token = Reemplazar token…
signin-confluence-replace-why = Pega un nuevo token de API para { $site }. Tu sitio y tu correo se mantienen, y el token anterior se conserva hasta que Confluence acepte el nuevo.
signin-confluence-replace-save = Guardar token
signin-confluence-token-replaced = Se ha guardado el nuevo token de Confluence.
settings-email-not-signed-in = No has iniciado sesión: se pregunta la primera vez que un espacio de trabajo vincula el correo
settings-email-signed-out = Sesión cerrada del correo, y tu contraseña se elimina del llavero de este equipo. Los espacios de trabajo conservan sus vínculos de correo; no se lee nada hasta que vuelvas a iniciar sesión.
settings-email-signed-out-account = Sesión cerrada del correo. Los espacios de trabajo conservan sus vínculos de correo; no se lee nada hasta que vuelvas a iniciar sesión.
settings-email-workspaces-none = Ningún espacio de trabajo vincula el correo todavía. Añádelo desde “Añadir a este espacio de trabajo” de un espacio de trabajo.
settings-telegram-set-up-line = ordin publica a través de un bot de Telegram propio, así que las publicaciones salen del bot, nunca de ti. Tres pasos, una vez en este equipo.
settings-telegram-step-make = Crea tu bot
settings-telegram-step-make-line = En Telegram, abre un chat con @BotFather, el asistente de Telegram para crear bots. Envía /newbot y luego un nombre. BotFather responde con una clave.
# SM-SW-5 (amended January 2026 (user decision)): app.open_web_page { page: telegram_botfather }.
settings-telegram-open-botfather = Abrir BotFather en Telegram
settings-telegram-step-paste = Pega la clave que te envió BotFather
settings-telegram-key-hint = ordin la guarda en el llavero de este equipo. Nunca la pegues en un chat.
settings-telegram-key-empty = Pega primero la clave.
settings-telegram-step-group = Añade tu bot a un grupo
settings-telegram-step-group-line = Añade tu bot a un grupo de Telegram como administrador, para que pueda leer el grupo. Después vincula el grupo desde “Añadir a este espacio de trabajo” de un espacio de trabajo.
settings-telegram-removed = Telegram se ha quitado de ordin en este equipo, y la clave del bot se ha eliminado del llavero. Los espacios de trabajo conservan sus vínculos de Telegram; no se lee nada hasta que vuelvas a conectar.
settings-plan-today-over = Hoy has usado más de lo que corresponde al plan de un día normal.
settings-plan-share-small = una pequeña parte
settings-plan-share-tenth = alrededor de una décima parte
settings-plan-share-fifth = alrededor de una quinta parte
settings-plan-share-third = alrededor de un tercio
settings-plan-share-half = alrededor de la mitad
settings-plan-share-most = la mayor parte
settings-plan-choice-custom-line = Elegiste el modelo para cada tipo de trabajo en Más opciones.
settings-plan-without-model-line = Abrir, buscar, ir a y “Novedades” los hace ordin por sí mismo y no usan nada de tu plan.
settings-plan-reuse-line = La misma pregunta sobre las mismas versiones de los mismos documentos, durante 7 días, muestra la respuesta anterior, con Preguntar de nuevo. Nunca una acción ni un cambio.
settings-plan-only-needed-line = Los documentos y resultados largos se recortan a las partes que importan; un agente puede seguir leyendo el resto.
settings-plan-continue-after-break-line = Pasada una hora, el siguiente mensaje volvería a leer toda la conversación; un resumen cuesta menos.
settings-plan-summarise-line = Resumir ya es un mensaje grande, así que resumir pronto solo compensa en una conversación que sigue.
settings-plan-ask-before-line = Los equipos y tareas sobre muchos documentos muestran antes su uso estimado.
settings-plan-agents-at-once-line = Más a la vez termina antes y gasta tu plan más deprisa.
settings-plan-agents-fewer = Menos agentes a la vez
settings-plan-agents-more = Más agentes a la vez
settings-plan-show-usage-line = Cuánto de tu plan usó cada ejecución, en su progreso.
settings-plan-thinking-line = Pensar más da mejores respuestas a preguntas difíciles y gasta más de tu plan.
# Settings › Using your plan, its cards (amended January 2026; user decision; Approved by the user January 2026).
settings-plan-group-less = Formas de gastar menos
settings-plan-group-limits = Límites
settings-code-open-in-line = IDE encontrados en este equipo. Cada uno marcado aparece como “Abrir en …” en el grupo Código, en su repositorio y en cada archivo.
settings-code-languages-line = Dan al editor de código y a los agentes autocompletado, errores e ir a la definición. Todos los lenguajes se resaltan en el editor, con o sin asistente de idioma.
settings-code-no-languages = Ningún lenguaje tiene todavía revisión de código. Todos los lenguajes se siguen resaltando en el editor.
settings-code-on-for = Revisión de código para { $language }
settings-code-server-for = Asistente de idioma para { $language }
settings-code-helper-choose = Usar otro { $name }…
settings-code-helper-set-path = Usa { $path }
settings-code-helper-clear = Usar el que encuentre Ordin
settings-code-helper-checking = Comprobando…
settings-code-helper-ready = Listo · { $name } { $version } · respondió en { $seconds } s
settings-code-helper-not-installed = { $name } no está instalado.
settings-code-helper-install = Instalar
settings-code-helper-reinstall = Reinstalar
settings-code-helper-check-again = Comprobar de nuevo
settings-code-helper-cannot-install-go = Go no está en este ordenador, así que aún no se puede instalar { $name }.
settings-code-helper-cannot-install-rust = El instalador de Rust, rustup, no está en este ordenador, así que aún no se puede instalar { $name }.
settings-code-helper-cannot-install-typescript = Node.js no está en este ordenador, así que aún no se puede instalar { $name }.
settings-code-helper-get-go = Obtener Go
settings-code-helper-get-rust = Obtener rustup
settings-code-helper-get-typescript = Obtener Node.js
settings-code-helper-problem-no-answer = { $name } está instalado pero no respondió.
settings-code-helper-problem-version-unreadable = { $name } está instalado pero no se pudo leer su versión.
settings-code-helper-problem-version-untested = Esta versión de { $name } no es la que piden tus ajustes.
settings-code-helper-problem-path-invalid = El archivo que elegiste para { $name } no es un programa.
settings-code-helper-problem-typescript-missing = { $name } está instalado, pero TypeScript no. Elige Reinstalar o ejecuta `npm install -g typescript`.
settings-code-helper-installing = Instalando { $name }…
settings-code-helper-install-failed = No se pudo instalar { $name }.
settings-code-helper-show-details = Ver detalles
settings-code-helper-hide-details = Ocultar detalles
settings-code-helper-installed = { $name } está instalado.
settings-code-helper-more = Más
settings-code-helper-less = Menos
open-in-ide = Abrir en { $ide }
open-in-ide-menu = Abrir en un IDE
open-in-ide-opened = Se ha abierto { $name } en { $ide }.
settings-history-lower-title = ¿Quitar las conversaciones de más de { $days } días?
settings-history-lower-body = Se quitan de este equipo en la próxima limpieza, en menos de un día. Nunca se quitan una aprobación pendiente ni el trabajo que sigue en marcha.
settings-history-lower-verb = Quitar las conversaciones antiguas
settings-history-company-max = Tu configuración compartida conserva el historial como máximo { $days } días.
settings-history-saved = Guardado. Las conversaciones y el historial se conservan { $days } días.
settings-repos-intro = De dónde vienen los agentes de tu biblioteca de agentes.
settings-repos-none = Todavía no hay repositorios de agentes. Añade uno para traer sus agentes a tu biblioteca.
settings-repos-on = En { $host }
settings-repos-show-parts-needs-workspace = Abre un espacio de trabajo para ver las partes de un repositorio de agentes en el que publicas.
settings-repos-rename-title = Cambiar el nombre de { $name }
settings-repos-add-address-hint = Por ejemplo https://github.com/northwind/finance-agents
settings-repos-added = Se ha añadido { $name }. { $count ->
    [one] Su agente está
   *[other] Sus { $count } agentes están
} en tu biblioteca de agentes.
settings-slack-tools-off = Slack no está disponible aquí.
settings-slack-no-app = Tu configuración compartida no indica una aplicación de Slack para ordin.
settings-slack-sign-in-not-here = En este equipo no se ofrece iniciar sesión en Slack.
settings-slack-client-id = ID de cliente (en la página Basic Information de tu aplicación)
settings-slack-description = Descripción de la aplicación para copiar
settings-slack-copy = Copiar
settings-slack-copied = Copiado.
settings-slack-connect = Conectar
settings-jira-connected-site = Conectado a { $site }
settings-jira-disconnect-title = ¿Desconectar Jira?
settings-jira-disconnect-body = El token se elimina del llavero de este equipo. Las incidencias vinculadas se quedan en sus espacios de trabajo; no se lee nada hasta que vuelvas a conectar.
settings-jira-disconnect-verb = Desconectar
settings-jira-disconnected = Jira desconectado en este equipo y token eliminado del llavero. Las incidencias vinculadas se quedan en sus espacios de trabajo; no se lee nada hasta que vuelvas a conectar.
settings-jira-token-step-1 = Elige abajo Abrir la página de tokens de Atlassian e inicia sesión en tu cuenta de Atlassian. Si la página no se abre, elige Copiar la dirección y pégala en tu navegador.
settings-jira-token-step-2 = Elige Crear token de API, ponle un nombre como ordin y copia el token.
settings-jira-token-step-3 = Pega el token abajo. No necesitas permiso de nadie.
# SM-SW-11 (amended January 2026 (user decision)): app.open_web_page { page: atlassian_api_tokens }.
settings-jira-open-token-page = Abrir la página de tokens de Atlassian
settings-jira-copy-token-page = Copiar la dirección
settings-jira-token-page-copied = Copiado.
settings-jira-token-note = El token se guarda en el llavero de este equipo. ordin lo usa solo para leer las incidencias que vinculas y para traspasar trabajo tras tu aprobación.
server-none = Todavía no hay servidores. Conéctate a uno con el código de quien lo gestiona.
server-state-connected = Conectado
server-state-not-connected = No conectado
server-address-hint = Por ejemplo ordin.northwind-group.com.
server-connect-again-title = Volver a conectar con { $server }
server-remove-title = ¿Quitar { $server } de este equipo?
server-remove-body = Este equipo se desconecta de { $server } y lo olvida, junto con la clave que usaba para conectar. El servidor sigue funcionando. Para volver a conectar necesitas un código nuevo de quien lo gestiona.
server-remove-verb = Quitar
server-removed = { $server } se ha quitado de este equipo.
language-yours-none = Todavía no has creado ni importado ningún idioma.
language-export-pick = Elige un idioma para guardar sus textos en un archivo.
knowledge-agents-no-workspace = Abre o crea un espacio de trabajo para conectarle un agente de conocimiento.
settings-voice-call-me-hint = Se usa solo en los saludos. Déjalo vacío si no quieres nombre.
settings-voice-notes-count = { $count } de { $max }
settings-dictation-where = Empieza el dictado con el botón del micrófono en el cuadro de mensaje o en un campo de formulario. Tu voz se queda en este equipo y nunca se guarda; revisas las palabras antes de enviarlas.
about-title = Actualizaciones
# SM-NS-1.9 (amended January 2026; user decision; Approved by the user January 2026): Settings › Memory holds settings only.
settings-memory-intro = Elige cómo guarda, muestra y usa Ordin lo que recuerda. Para ver o cambiar los datos en sí, abre Lo que recuerda Ordin en la lista lateral.
settings-memory-group-keeps = Lo que guarda Ordin
settings-memory-keep = Cuando Ordin aprende algo en una conversación
settings-memory-keep-on-its-own = Guardarlo por su cuenta
settings-memory-keep-ask-first = Preguntarme primero
settings-memory-keep-hint = Con Preguntarme primero, los datos nuevos esperan en Por revisar hasta que los guardes.
settings-memory-sources = Aprender de
settings-memory-source-conversations = Conversaciones
settings-memory-source-conversations-hint = Lo que dicen tú, Ordin y sus agentes mientras trabajan juntos.
settings-memory-source-documents = Documentos
settings-memory-source-documents-hint = Archivos y páginas que Ordin y sus agentes leen por ti.
settings-memory-removal = Sugerir quitar los datos que no se usan durante
settings-memory-removal-faded = Mientras Ordin los considere útiles
settings-memory-removal-days = { $days } días
settings-memory-removal-hint = Ordin solo sugiere. No se quita nada a menos que elijas Olvidar.
settings-memory-group-shown = Cómo se muestra la memoria
settings-memory-group-by = Agrupar datos por
settings-memory-group-by-hint = Se usa en cada espacio de trabajo hasta que elijas otra agrupación allí.
settings-memory-page-size = Datos mostrados antes de Mostrar más
settings-memory-page-size-hint = Cuántos datos muestra cada grupo al principio.
settings-memory-details-open = Mostrar los detalles de cada dato de inmediato
settings-memory-details-open-hint = Si está desactivado, los detalles se mantienen cerrados hasta que los abras.
settings-memory-group-uses = Cómo usa Ordin la memoria
settings-memory-use-everywhere = Usar datos de otros espacios de trabajo
settings-memory-use-everywhere-hint = Los datos que elegiste recordar en todas partes se usan en todos los espacios de trabajo. Si está desactivado, cada espacio de trabajo usa solo sus propios datos.
settings-memory-say-which = Indicar qué datos usó una respuesta
settings-memory-say-which-hint = Ordin termina una respuesta nombrando los datos recordados en los que se basó. Empieza con la siguiente conversación.
signin-kind-github = GitHub
signin-kind-gitlab = GitLab
signin-kind-slack = Slack
signin-kind-confluence = Confluence
signin-kind-microsoft = Microsoft 365
signin-kind-google = Google
signin-kind-jira = Jira
signin-kind-oidc = Tu cuenta de trabajo
signin-kind-mail-server-single-sign-on = Correo de trabajo
signin-kind-mail-server-password = Correo de trabajo
signin-kind-mail-server-app-password = Correo de trabajo
signin-state-signed-in = Sesión iniciada
signin-state-needs-sign-in = Inicia sesión de nuevo para seguir usándolo
signin-state-signed-out = Se pide la primera vez que Ordin lo necesita
signin-expires = hasta { $date }
signin-sign-in = Iniciar sesión
signin-sign-out = Cerrar sesión
signin-browser-opened = Termina de iniciar sesión en tu navegador.
signin-microsoft-work-account = Inicia sesión con tu cuenta de trabajo o de centro educativo. Una cuenta personal de Microsoft no funciona aquí.
signin-device-code = Abre { $address } e introduce este código:
signin-copy-code = Copiar el código
signin-mail-title = Inicia sesión en tu correo de trabajo
signin-mail-password-note = Tu servidor de correo no usa inicio de sesión en el navegador, así que esta es la única contraseña que te pide ordin. Solo se envía a tu servidor de correo y se guarda en el llavero de este equipo.
signin-mail-address = Dirección de correo
signin-mail-address-hint = Se rellena desde tu cuenta de trabajo. Cámbiala solo si usas otra dirección para el correo.
signin-mail-app-password = Contraseña de aplicación
signin-mail-password = Contraseña
signin-show = Mostrar
signin-mail-keychain-note = ordin lo guarda en el llavero de este equipo y lo usa solo para llegar a tu servidor de correo.
signin-certificate-imported = Certificado { $name } importado. Es válido hasta { $date }.
diagnostics-journal-title = Eventos del registro
diagnostics-window-title = Esta ventana
diagnostics-support-export = Guardar registros para soporte…
diagnostics-support-note = El archivo contiene los registros de tus 20 ejecuciones más recientes y los registros de ordin del periodo que elijas. No contiene texto de documentos ni de conversaciones.
diagnostics-support-window = Hasta dónde se remonta el archivo
diagnostics-window-5 = Últimos 5 minutos
diagnostics-window-15 = Últimos 15 minutos
diagnostics-window-60 = Última hora
diagnostics-window-4320 = Últimos 3 días
diagnostics-support-nothing = Todavía no hay nada que guardar.
diagnostics-support-saved = Guardado en { $path }
diagnostics-clear = Borrar registros…
diagnostics-clear-title = ¿Borrar los registros de ordin?
diagnostics-clear-body = Esto elimina los archivos de registro de ordin y vacía la lista de eventos de abajo. Un archivo guardado para soporte sigue incluyendo eventos anteriores.
diagnostics-clear-verb = Borrar registros
diagnostics-clear-done = Registros borrados.
diagnostics-journal-none = No hay eventos que mostrar.
diagnostics-col-reference = Referencia
diagnostics-col-reference-hint = Un código corto para este evento. Indícaselo a soporte para que pueda encontrarlo.
diagnostics-col-time = Hora
diagnostics-col-level = Nivel
diagnostics-col-summary = Qué pasó
diagnostics-col-details = Detalles
diagnostics-line-more = Mostrar los detalles
diagnostics-line-less = Ocultar los detalles

# ---- Settings: Agents and models ---------------------------------------------------------------------
# SM-AGM-1 (amended January 2026; user decision; Approved by the user January 2026): the person's own
# choice of the tool that runs their agents, the model for each level and the effort for each kind of work.
settings-section-agents-and-models = Agentes y modelos
settings-agents-intro = Elige qué ejecuta tus agentes y cuánto esfuerzo les pones a pensar. Lo que dejes en el valor predeterminado sigue la elección de tu organización.
settings-agents-group-runs = Qué ejecuta tus agentes
settings-agents-runs-with = Ejecutar mis agentes con
settings-agents-runs-default = Igual que mi organización ({ $name })
settings-agents-runs-hint = Un cambio aquí se aplica la próxima vez que abras Ordin.
settings-agents-runs-now = Tus agentes se ejecutan ahora con { $name }.
settings-agents-name-claude-code = Claude Code
settings-agents-name-copilot = Copilot
settings-agents-state-needs-set-up = Hay que configurarlo
settings-agents-state-not-found = No se encuentra en este equipo
settings-agents-state-not-in-this-version = Todavía no disponible en esta versión
settings-agents-not-found = { $name } también puede ejecutar tus agentes, pero todavía no está en este equipo. Instálalo y luego vuelve a abrir Ordin para elegirlo aquí.
settings-agents-group-models = Modelos para { $name }
settings-agents-models-hint = Escribe el nombre del modelo que quieres usar. Deja un campo vacío para usar el predeterminado que se muestra en él.
settings-agents-level-smaller = Trabajo rápido y cotidiano
settings-agents-level-standard = La mayoría del trabajo
settings-agents-level-most-capable = El trabajo más difícil
settings-agents-model-placeholder-none = Elegido por { $name }
settings-agents-use-default = Usar el predeterminado
settings-agents-model-invalid = Usa solo letras, números, puntos, guiones y guiones bajos, hasta 100 caracteres.
settings-agents-group-effort = Esfuerzo para { $name }
settings-agents-effort-hint = Más esfuerzo da respuestas más cuidadosas, pero gasta más de tu plan. Si lo dejas decidir, se aplica tu elección de pensamiento en Uso de tu plan, cuando esté configurada.
settings-agents-effort-none = { $name } no ofrece ajuste de esfuerzo, así que decide por sí mismo.
settings-agents-helpers = Los ayudantes que inician tus agentes usan el mismo modelo y esfuerzo que el trabajo al que ayudan.
settings-agents-effort-default = Dejar que lo decida { $name }
settings-agents-kind-talking = Conversar contigo
settings-agents-kind-coordinating = Coordinar un equipo
settings-agents-kind-routine = Pasos rutinarios
settings-agents-kind-documents = Trabajar con documentos
settings-agents-kind-code = Trabajar con código
settings-agents-effort-low = Bajo
settings-agents-effort-medium = Medio
settings-agents-effort-high = Alto
settings-agents-effort-xhigh = Muy alto
settings-agents-effort-max = Máximo
# SM-FE-1.2 (amendment 2026-02-12; Approved by the user).
settings-memory-group-forget = Olvidar
settings-memory-forget-all = Olvidar todo en todos los espacios de trabajo…

# SM-AU-1, SM-AU-11, SM-AU-14 (amendments 2026-02-26 and 2026-12-13; Approved by the user).
settings-autonomy = Decisiones autónomas
settings-autonomy-switch = Dejar que Ordin decida las preguntas de los agentes según los principios de un espacio de trabajo
settings-autonomy-never = Ordin nunca decide aprobaciones, acciones que llegan a personas fuera de tu dominio de correo ni preguntas que te hace un flujo de trabajo.

# Ajustes › LeanIX (SM-LX-4, SM-LX-5).
settings-section-leanix = LeanIX
settings-section-architecture-register = Registros de arquitectura
settings-leanix-address = Dirección de LeanIX
settings-leanix-address-placeholder = https://xx-1.leanix.net/AcmeWs/dashboard
settings-leanix-address-hint = Copia la dirección de cualquier página de LeanIX que uses en tu navegador.
settings-leanix-first-connect = Puede que tu organización te envíe un correo diciendo que una aplicación nueva ha iniciado sesión en LeanIX. Es la ventana de inicio de sesión de Ordin.
settings-leanix-intro = Ordin abre LeanIX en una ventana para que inicies sesión como en tu navegador. Ordin nunca muestra tu acceso a LeanIX ni se lo da a un agente, usa LeanIX solo para las herramientas que permitas, y cada cambio espera tu aprobación.
settings-leanix-connect = Conectar LeanIX
settings-leanix-waiting = Esperando a que inicies sesión…
settings-leanix-waiting-line = Inicia sesión en LeanIX en la ventana que se ha abierto.
settings-leanix-connected = Conectado a { $workspace }
settings-leanix-sign-in-ended = Tu sesión de LeanIX ha terminado. Vuelve a iniciar sesión para continuar.
settings-leanix-sign-in-again = Volver a iniciar sesión
settings-leanix-disconnect = Desconectar…
settings-leanix-disconnect-title = ¿Desconectar LeanIX?
settings-leanix-disconnect-body = Los agentes pierden las herramientas de LeanIX hasta que vuelvas a conectar, y Ordin olvida tu sesión de LeanIX en este ordenador.
settings-leanix-disconnect-verb = Desconectar
settings-leanix-recent-changes = Cambios recientes
settings-leanix-no-changes = Aún no hay cambios.
settings-leanix-change-row = { $what } · { $state }
settings-leanix-change-kind-create-fact-sheet = Crear { $name }
settings-leanix-change-kind-change-fact-sheet = Cambiar { $name }
settings-leanix-change-kind-copy-report = Copiar { $name }
settings-leanix-change-state-waiting-for-you = Esperándote
settings-leanix-change-state-applying = Aplicándose
settings-leanix-change-state-applied = Aplicado
settings-leanix-change-state-rejected = Rechazado
settings-leanix-change-state-expired = Caducado
settings-leanix-change-state-refused = No aceptado
settings-leanix-change-state-not-sent = No enviado
settings-leanix-change-state-unknown-outcome = Desconocido
settings-leanix-change-refused = LeanIX no aceptó este cambio.
settings-leanix-change-unknown = ordin no puede saber si LeanIX hizo este cambio. Compruébalo en LeanIX antes de volver a pedirlo.
settings-leanix-try-again = Reintentar
