# Worte des ersten Starts (ScreensModule.md, Änderung Januar 2026 „Erster Start, Zu diesem Arbeitsbereich hinzufügen
# und Verknüpfung entfernen“, SM-FS-1 bis SM-FS-5). Die Nachricht jedes Schritts ist `setup-step-<Art mit _ als ->`,
# und die Nachricht jedes Ergebniscodes des Einrichtungsassistenten ist `<Code in Kleinbuchstaben, _ als ->`
# (crates/ordin-setup/src/checks.rs). Jede Kennung ist nur hier definiert.

# ---- Vorbereitung ----------------------------------------------------------------------------------
setup-getting-ready = Wir bereiten alles für Sie vor…
setup-move-title = ordin in Ihren Programmordner verschieben?
setup-move-line = Es kommt in den Programmordner in Ihrem Benutzerordner. Dafür sind keine Administratorrechte nötig. Eine ältere Kopie dort wird in den Papierkorb verschoben.
setup-move-line-main = Es kommt in den Programmordner. Eine ältere Kopie von ordin wird in den Papierkorb verschoben, sodass nur diese bleibt.
setup-move-older-stays = Eine ältere Kopie von ordin bleibt in { $folder }, weil Ihr Konto diesen Ordner nicht ändern kann. Ziehen Sie sie im Finder in den Papierkorb, damit das Dock und die Spotlight-Suche diese öffnen.
setup-move-do = ordin verschieben
setup-move-later = Nicht jetzt
setup-move-moving = ordin wird verschoben…
setup-progress-count = { $done } von { $total } erledigt
setup-sends-to = Für die Arbeit sendet Ordin, was es liest, an { $harness }. Ihre Dokumente bleiben dort, wo sie liegen.

# ---- Zustand eines Schritts, für ein Vorlesegerät --------------------------------------------------------------
setup-step-state-waiting = Noch nicht:
setup-step-state-running = In Arbeit:
setup-step-state-done = Erledigt:
setup-step-state-needs-you = Braucht Sie:
setup-step-state-failed = Hat nicht funktioniert:

# ---- Die Schritte ---------------------------------------------------------------------------------------
setup-step-company-settings = Ihre gemeinsamen Einstellungen werden geprüft
setup-step-harness = Es wird geprüft, ob { $harness } auf diesem Computer vorhanden ist
setup-step-harness-sign-in = Sie werden bei { $harness } angemeldet
setup-step-tokens = Ihre Anmeldungen werden geprüft
setup-step-agent-repositories = Die gemeinsame Agenten-Bibliothek wird verbunden
setup-step-agent-folders = Die Ordner Ihrer Agenten werden vorbereitet
setup-step-programs = Die Programme, die ordin verwendet, werden geprüft
setup-step-craft-apps = Die gemeinsamen Apps werden geprüft
# Nur bei den Startprüfungen auf dem Desktop (ScreensModule.md SM-FS-8).
setup-step-second-install = Es wird nach einer weiteren Kopie von ordin gesucht
# Nur während die Person den Assistenten wählt (ScreensModule.md SM-FS-12).
setup-step-harness-choice = Ihr Assistent wird gewählt

# ---- Welcher Assistent (ScreensModule.md SM-FS-10 bis SM-FS-12) -----------------------------------------
setup-choose-heading = Welchen Assistenten soll ordin verwenden?
setup-choose-note = Beide sind auf diesem Computer vorhanden. Sie können dies später unter Einstellungen › Agenten und Modelle ändern.
setup-choose-signed-in = Angemeldet
setup-choose-sign-in-next = Sie melden sich als Nächstes an
setup-choose-pick-first = Wählen Sie einen Assistenten
setup-choose-use = { $harness } verwenden
setup-choose-restarting = ordin wird mit { $harness } neu gestartet…

# ---- Anmelden --------------------------------------------------------------------------------------
setup-sign-in = Bei { $harness } anmelden
setup-sign-in-note = Öffnet die Anmeldeseite von { $harness } in Ihrem Browser. Dies ist die einzige Anmeldung, die jetzt nötig ist.
setup-signing-in = Warten auf Ihre Anmeldung im Browser…

# ---- Aktionen -----------------------------------------------------------------------------------------
setup-try-again = Erneut versuchen
# Claude Code ist nicht auf diesem Computer: die Person installiert es und prüft erneut (ScreensModule.md SM-FS-9).
setup-install-claude-code = Claude Code installieren
setup-check-again = Erneut prüfen

# ---- Namen der Assistenten -----------------------------------------------------------------------------
harness-claude-code = Claude Code
harness-copilot = GitHub Copilot

# ---- Ergebnisse -----------------------------------------------------------------------------------------
setup-no-profile-address = ordin kann Ihre gemeinsamen Einstellungen nicht erreichen.
setup-profile-unreachable = Ihre gemeinsamen Einstellungen sind im Moment nicht erreichbar. ordin arbeitet mit den zuletzt gespeicherten weiter.
setup-harness-missing = Claude Code ist auf diesem Computer noch nicht vorhanden. Installieren Sie es und wählen Sie dann Erneut prüfen.
setup-harness-untested = Diese Version von Claude Code wurde mit ordin noch nicht geprüft. Installieren Sie eine geprüfte Version und versuchen Sie es erneut.
setup-harness-missing-copilot = GitHub Copilot ist auf diesem Computer noch nicht vorhanden. Installieren Sie es und wählen Sie dann Erneut prüfen.
setup-harness-untested-copilot = Diese Version von GitHub Copilot wurde mit ordin noch nicht geprüft. Installieren Sie eine geprüfte Version und versuchen Sie es erneut.
setup-harness-check-failed = Claude Code konnte nicht geprüft werden.
setup-no-harness-access = Sie haben noch keinen Zugang zu Claude.
setup-sign-in-timeout = Die Anmeldung wurde nicht rechtzeitig abgeschlossen.
setup-sign-in-on-server = Melden Sie sich auf dem Computer an, auf dem dieser Server läuft.
setup-no-ready-harness = ordin braucht Claude Code, angemeldet, bevor es starten kann.
setup-catalogue-failed = Die gemeinsame Agenten-Bibliothek ist im Moment nicht erreichbar.
setup-agent-folder-failed = Die Ordner Ihrer Agenten konnten nicht vorbereitet werden.
setup-program-refused = Dieser Computer hat ein Programm gestoppt, das ordin braucht. Prüfen Sie die Sicherheitseinstellungen des Computers und versuchen Sie es erneut.
setup-program-damaged = Ein Programm, das ordin braucht, ist beschädigt.
setup-program-failed = Ein Programm, das ordin braucht, konnte nicht eingerichtet werden.
setup-craft-app-failed = Eine der gemeinsamen Apps konnte nicht eingerichtet werden.
# Das Ergebnis der zweiten Installation (ScreensModule.md SM-UP-9, SM-FS-8).
setup-second-install = ordin ist außerdem in { $folder } installiert. Entfernen Sie eine Kopie, denn Aktualisierungen erreichen nur die Kopie, die für Sie installiert ist.
# Die Antworten von setup.choose_harness (ScreensModule.md SM-FS-11, SM-FS-12).
setup-no-choice-pending = Diese Frage wurde bereits beantwortet.
setup-harness-not-offered = Dieser Assistent steht nicht mehr zur Verfügung. Wählen Sie erneut.
setup-choice-not-saved = ordin konnte Ihre Wahl nicht speichern. Versuchen Sie es erneut.
