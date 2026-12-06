# Words of first start (ScreensModule.md, amendment January 2026 "First start, Add to this workspace
# and removing a link", SM-FS-1 to SM-FS-5). Each step's message is `setup-step-<kind with _ as ->` and
# each Setup Assistant result code's message is `<code lower-cased, _ as ->` (crates/ordin-setup/src/checks.rs).
# Each id is defined here only.

# ---- Getting ready ----------------------------------------------------------------------------------
setup-getting-ready = Preparando todo…
setup-move-title = ¿Mover ordin a tu carpeta Aplicaciones?
setup-move-line = Irá a la carpeta Aplicaciones de tu carpeta personal. No hace falta ser administrador. Cualquier copia anterior de ahí va a la Papelera.
setup-move-line-main = Irá a la carpeta Aplicaciones. Cualquier copia anterior de ordin va a la Papelera, para que solo quede esta.
setup-move-older-stays = Queda una copia anterior de ordin en { $folder }, porque tu cuenta no puede cambiar esa carpeta. Arrástrala a la Papelera en el Finder, para que el Dock y Spotlight abran esta.
setup-move-do = Mover ordin
setup-move-later = Ahora no
setup-move-moving = Moviendo ordin…
setup-progress-count = { $done } de { $total } hechos
setup-sends-to = Para hacer el trabajo, Ordin envía lo que lee a { $harness }. Tus documentos se quedan donde están.

# ---- A step's state, for a screen reader --------------------------------------------------------------
setup-step-state-waiting = Pendiente:
setup-step-state-running = En curso:
setup-step-state-done = Hecho:
setup-step-state-needs-you = Necesita tu atención:
setup-step-state-failed = No funcionó:

# ---- The steps ---------------------------------------------------------------------------------------
setup-step-company-settings = Comprobando tu configuración compartida
setup-step-harness = Comprobando que { $harness } está en este ordenador
setup-step-harness-sign-in = Iniciando tu sesión en { $harness }
setup-step-tokens = Comprobando tus inicios de sesión
setup-step-agent-repositories = Conectando la biblioteca de agentes compartida
setup-step-agent-folders = Preparando las carpetas de tus agentes
setup-step-programs = Comprobando los programas que usa ordin
setup-step-craft-apps = Comprobando las aplicaciones compartidas
# Only in the start checks on the desktop (ScreensModule.md SM-FS-8).
setup-step-second-install = Buscando otra copia de ordin
# Only while the person chooses the assistant (ScreensModule.md SM-FS-12).
setup-step-harness-choice = Eligiendo tu asistente

# ---- Which assistant (ScreensModule.md SM-FS-10 to SM-FS-12) -----------------------------------------
setup-choose-heading = ¿Qué asistente debe usar ordin?
setup-choose-note = Los dos están en este ordenador. Puedes cambiarlo más tarde en Ajustes › Agentes y modelos.
setup-choose-signed-in = Sesión iniciada
setup-choose-sign-in-next = Iniciarás sesión después
setup-choose-pick-first = Elige un asistente
setup-choose-use = Usar { $harness }
setup-choose-restarting = Reiniciando ordin con { $harness }…

# ---- Signing in --------------------------------------------------------------------------------------
setup-sign-in = Iniciar sesión en { $harness }
setup-sign-in-note = Abre la página de inicio de sesión de { $harness } en tu navegador. Es el único inicio de sesión que hace falta ahora.
setup-signing-in = Esperando a que inicies sesión en tu navegador…

# ---- Actions -----------------------------------------------------------------------------------------
setup-try-again = Intentar de nuevo
# Claude Code is not on this computer: the person installs it and checks again (ScreensModule.md SM-FS-9).
setup-install-claude-code = Instalar Claude Code
setup-check-again = Comprobar de nuevo

# ---- Harness names -----------------------------------------------------------------------------------
harness-claude-code = Claude Code
harness-copilot = GitHub Copilot

# ---- Results -----------------------------------------------------------------------------------------
setup-no-profile-address = ordin no puede acceder a tu configuración compartida.
setup-profile-unreachable = Ahora mismo no se puede consultar tu configuración compartida. ordin sigue con la última que tiene.
setup-harness-missing = Claude Code todavía no está en este ordenador. Instálalo y elige Comprobar de nuevo.
setup-harness-untested = Esta versión de Claude Code todavía no se ha probado con ordin. Instala una versión probada e inténtalo de nuevo.
setup-harness-missing-copilot = GitHub Copilot todavía no está en este ordenador. Instálalo y elige Comprobar de nuevo.
setup-harness-untested-copilot = Esta versión de GitHub Copilot todavía no se ha probado con ordin. Instala una versión probada e inténtalo de nuevo.
setup-harness-check-failed = No se pudo comprobar Claude Code.
setup-no-harness-access = Todavía no tienes acceso a Claude.
setup-sign-in-timeout = El inicio de sesión no se completó a tiempo.
setup-sign-in-on-server = Inicia sesión en el ordenador en el que se ejecuta este servidor.
setup-no-ready-harness = ordin necesita Claude Code, con la sesión iniciada, antes de poder arrancar.
setup-catalogue-failed = Ahora mismo no se puede acceder a la biblioteca de agentes compartida.
setup-agent-folder-failed = No se pudieron preparar las carpetas de tus agentes.
setup-program-refused = Este ordenador ha bloqueado un programa que necesita ordin. Revisa los ajustes de seguridad del ordenador e inténtalo de nuevo.
setup-program-damaged = Un programa que necesita ordin está dañado.
setup-program-failed = No se pudo preparar un programa que necesita ordin.
setup-craft-app-failed = No se pudo preparar una de las aplicaciones compartidas.
# The second-install result (ScreensModule.md SM-UP-9, SM-FS-8).
setup-second-install = ordin también está instalado en { $folder }. Elimina una copia, porque las actualizaciones solo llegan a la copia instalada para ti.
# The answers of setup.choose_harness (ScreensModule.md SM-FS-11, SM-FS-12).
setup-no-choice-pending = Esa pregunta ya se ha respondido.
setup-harness-not-offered = Ese asistente ya no está disponible. Elige de nuevo.
setup-choice-not-saved = ordin no pudo guardar tu elección. Inténtalo de nuevo.
