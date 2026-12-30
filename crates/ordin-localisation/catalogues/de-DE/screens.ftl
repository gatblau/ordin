# Wörter der Desktop-Shell: die Seitenleiste, der Baum, die Tabs, das Gesprächsfenster, die Bestätigungs- und
# Beenden-Dialoge sowie die Fehlerzeile (ScreensModule.md, Nachrichtenkatalog-Einträge). Andere Teile des Screens-Moduls
# führen ihre Wörter in einer eigenen Datei `screens-<bereich>.ftl`; eine ID ist in genau einer Datei definiert.
# `{ $product }` und `{ $coordinator }` werden aus der Marke eingesetzt.

rail-home = Start
rail-home-count = Start, { $count } neu
rail-search = Suchen oder wechseln zu…
rail-language = Sprache
rail-language-settings = Spracheinstellungen…
# SM-TS-1: die Schaltfläche Textgröße der Seitenleiste und ihr Menü; $percent ist die verwendete Größe.
rail-text-size = Textgröße, { $percent }%
rail-text-size-menu = Textgröße
text-size-percent = { $percent }%
text-size-default = Standardgröße
rail-new-workspace = Neuer Arbeitsbereich
rail-new-workspace-create = Erstellen
# SM-TW-3: unter Neuer Arbeitsbereich, nur auf diesem Computer (ADR-121).
rail-open-team-workspace = Einen Team-Arbeitsbereich öffnen…
rail-collapse-all = Alle einklappen
rail-expand = Ausklappen
rail-workspaces = Arbeitsbereiche
rail-resize = Seitenleiste in der Größe ändern
pane-rail-collapse = Seitenleiste ausblenden
pane-rail-restore = Seitenleiste anzeigen
pane-conversation-collapse = Gespräch ausblenden
pane-conversation-restore = Gespräch anzeigen
pane-agent-work = Arbeit mit Agenten: ein breites Gespräch, die Seitenleiste eingeklappt
pane-focus-screen = Auf diesen Bildschirm konzentrieren
pane-focus-screen-waiting = Auf diesen Bildschirm konzentrieren · { $count } warten auf Sie
agent-runs-heading = Agentenarbeit in diesem Arbeitsbereich
agent-runs-open = Öffnen
agent-runs-title = Agentenarbeit
agent-runs-list = Agentenarbeit in { $name }
agent-runs-show = Agentenarbeit anzeigen
agent-runs-hide = Agentenarbeit ausblenden
agent-runs-none-code = Keine Programmieraufgaben laufen.
code-task-new = Neue Programmieraufgabe…
code-task-title = Neue Programmieraufgabe
code-task-what = Was soll sie tun?
code-task-hint = Jede Aufgabe arbeitet an ihrer eigenen Kopie. Bis zu drei laufen gleichzeitig.
code-task-start = Starten
rail-settings = Einstellungen
rail-server-on = Auf { $server }
rail-server-not-connected = Nicht verbunden · Stand { $time }

tree-documents = Dokumente
tree-own-folder = Dokumente
# SM-LF-8: die Stammzeile des eigenen Ordners im Dialog Verschieben und in den Ordnerauswahlen.
tree-documents-root = Dokumente
tree-memory-clear = Gedächtnis leeren…
tree-folder-empty = Hier ist noch nichts
# SM-DS-2: der Bildschirm Dokumente eines Arbeitsbereichs, dem noch kein Ort verknüpft ist.
documents-no-places = Diesem Arbeitsbereich sind noch keine Dokumente verknüpft. Verwenden Sie „Diesem Arbeitsbereich hinzufügen“, um einen Ordner, eine Site oder einen Space zu verknüpfen.
tree-agents = Agenten
tree-agent-made-of = Woraus er besteht
tree-workflows = Workflows
tree-dashboards = Dashboards
tree-email = E-Mail
tree-telegram = Telegram
tree-slack = Slack
tree-running = Läuft gerade
tree-knowledge = Wissen
tree-wiki = Wiki
tree-knowledge-group-show = Wiki und Gedächtnis anzeigen
tree-knowledge-group-hide = Wiki und Gedächtnis ausblenden
tree-knowledge-old = Eine Seite ist möglicherweise veraltet
# SM-KT-2: die aufgeklappte Zeile Wissen.
tree-knowledge-show = Seiten anzeigen
tree-knowledge-hide = Seiten ausblenden
tree-show-all = Alle anzeigen…
tree-knowledge-none = Noch keine Seiten.
tree-node-menu = Aktionen für { $name }
tree-memory = Gedächtnis
# SM-TW-7, SM-TW-8: die Aktivität eines Team-Arbeitsbereichs (ADR-121).
tree-team-activity = Team-Aktivität
# SM-TW-13 (im Januar 2026 geändert, Entscheidung der Nutzerin bzw. des Nutzers): Einträge im ⋯-Menü eines Arbeitsbereichs;
# `tree-shared` ist auch der zugängliche Name des Symbols eines Team-Arbeitsbereichs in dessen Zeile.
tree-share = Mit Ihrem Team teilen…
tree-shared = Mit Ihrem Team geteilt
# Das ⋯-Menü eines Dokuments oder Ordners (im Januar 2026 geändert, Entscheidung der Nutzerin bzw. des Nutzers): jeder Eintrag fragt Ordin im Gespräch.
tree-add-to-knowledge = Zum Wiki hinzufügen
tree-add-to-memory = Zum Gedächtnis hinzufügen
tree-ask-text-knowledge = Schreiben Sie eine Wissensseite aus „{ $title }“.
tree-ask-text-memory = Fügen Sie die Fakten aus „{ $title }“ dem Gedächtnis hinzu.

screen-settings = Einstellungen
screen-diagnostics = Diagnose
screen-approval = Freigabe
screen-document = Dokument
screen-run = Fortschritt
run-screen-asked = Gefragt: { $brief }
run-screen-waiting-sub-agents = Wartet, bis { $n } seiner eigenen Agenten fertig sind.
run-screen-show-all = Alle anzeigen
run-screen-show-less = Weniger anzeigen
run-screen-show-request = Vollständige Anfrage anzeigen
run-screen-hide-request = Vollständige Anfrage ausblenden
run-screen-no-message = Es wurde keine Nachricht hinterlassen.
run-screen-try-again = Erneut versuchen
run-steer = Nachricht nur für diesen Lauf
run-steer-send = Senden
run-screen-waiting = Noch nichts gestartet: Das Gespräch braucht zuerst Sie.
screen-crew = Teamfortschritt
screen-team-activity = Team-Aktivität
# SM-TF-1 bis SM-TF-8: das Formular einer Aufgabe (ADR-119).
screen-task-form = Aufgabe
task-form-gone = Diese Aufgabe ist nicht mehr verfügbar.
task-form-close = Schließen
task-form-unreadable = Diese Aufgabe kann von hier aus nicht gestartet werden. Fragen Sie stattdessen Ordin im Gespräch.
task-form-details-label = Was soll der Agent tun?
task-form-cancel = Abbrechen
task-form-optional = (optional)
task-form-required-mark = (erforderlich)
task-form-choose-document = Dokument wählen…
task-form-chosen-document = { $file }, in { $folder } von { $place }
task-form-chosen-document-top = { $file }, in { $place }
task-form-browser-title = Ein Dokument wählen
task-form-browser-search = Nach Dateiname suchen
task-form-browser-none = Keine Datei hat diesen Namen.
task-form-browser-empty = Dieser Ordner ist leer.
task-form-step-up = Eins mehr
task-form-step-down = Eins weniger
task-form-change-document = Anderes wählen
task-form-add-document = Hinzufügen
task-form-remove-document = { $name } entfernen
task-form-documents-count = { $count } von { $max } Dokumenten
task-form-no-choice = Keine
task-form-access = Wenn diese Aufgabe startet, kann { $agent } { $folders } lesen, für diese und spätere Aufgaben.
task-form-required = Füllen Sie dies aus, um zu starten.
task-form-required-document = Wählen Sie ein Dokument, um zu starten.
task-form-required-documents = Wählen Sie mindestens zwei Dokumente, um zu starten.
task-form-too-long = Das ist zu lang. Halten Sie es auf höchstens { $max } Zeichen.
task-form-not-a-number = Geben Sie eine Zahl ein, etwa 2 oder 3,5.
task-form-not-a-whole-number = Geben Sie eine ganze Zahl ein, etwa 2.
task-form-not-a-date = Geben Sie ein vollständiges Datum ein.
task-form-too-few-documents = Dieses Feld nimmt zwei oder mehr Dokumente.
task-form-too-many-documents = Wählen Sie höchstens { $max } Dokumente.
task-form-not-a-choice = Wählen Sie eine der Optionen.
task-form-document-gone = { $name } ist nicht mehr in diesem Arbeitsbereich. Wählen Sie ein anderes Dokument.
task-form-changed = Diese Aufgabe hat sich geändert, seit das Formular geöffnet wurde. Prüfen Sie die Felder und versuchen Sie es erneut.
task-form-starting = Wird gestartet…
task-form-started = Gestartet. { $agent } arbeitet an { $task }.
task-form-sent = Gesendet. Die Arbeit hat begonnen.
screen-unknown = Seite

# HS-TW-1, HS-TW-2: eine von einer Kollegin oder einem Kollegen hinzugefügte Agentin bzw. ein Agent oder ein Zugriff, die im Bereich Wartet auf Sie liegen.
needs-you-team-grant = { $person } hat { $agent } hinzugefügt — erlauben?
needs-you-team-grant-unconfirmed = Jemand hat { $agent } hinzugefügt — erlauben? (sagt, es war { $person })
needs-you-team-grant-gone = Dies wurde bereits beantwortet.
needs-you-team-sync-sign-in = Melden Sie sich erneut an, damit { $workspace } mit Ihrem Team Schritt hält

conv-needs-you = Wartet auf Sie
# Ein Zug, der ohne Antwort endete (ScreensModule.md SM-RF-1).
conv-turn-failed = Ordin konnte diesmal keine Antwort erhalten. Versuchen Sie es erneut; tritt es wieder auf, wählen Sie in den Einstellungen unter Diagnose „Protokolle für den Support speichern…“.
conv-header-conversation = Gespräch
conv-resize = Gespräch in der Größe ändern
conv-send = Senden
conv-message-too-long = Diese Nachricht hat { NUMBER($count) } Zeichen. Höchstens { NUMBER($max) } sind möglich. Kürzen Sie sie oder senden Sie sie in Teilen.
# SM-AB-1: über der Nachricht eines Agenten, dessen Name nicht bekannt ist.
conv-agent-speaker = Agent
# SM-AB-2: die Leiste über dem Nachrichtenfeld, solange ein Agent das Gespräch führt.
conv-talking-to = Sie sprechen mit { $agent }
conv-back-to-ordin = Zurück zu { $coordinator }
# SM-AB-3: das Nachrichtenfeld, solange ein Agent das Gespräch führt.
conv-answer-agent = { $agent } antworten…
# SM-AB-5: ein Agentenbau.
builder-run-title = Ein Agent wird gebaut
builder-run-round = Runde { $round } von { $cap }
builder-run-status-drafting = Im Entwurf
builder-run-status-reviewing = Wird geprüft
builder-run-status-passed = Bestanden
builder-run-status-stopped = Angehalten
builder-run-status-abandoned = Abgebrochen
builder-stop-round-cap = Alle Runden sind verbraucht, und einige Prüfungen schlagen noch fehl.
builder-stop-repeated-failure = Dieselbe Prüfung ist zweimal hintereinander fehlgeschlagen.
builder-stop-missing-fact = Es fehlt eine Angabe, die nur Sie machen können.
builder-stop-reviewer-unavailable = Der Prüfer hat nicht rechtzeitig geantwortet.
builder-stop-person-refused = Sie haben sich entschieden, nicht weiterzumachen.
builder-stop-incomplete-description = Die Beschreibung ist noch nicht fertig.
builder-stop-authority-conflict = Die Beschreibung sagt zwei verschiedene Dinge darüber, was der Agent darf.
builder-run-verdicts = Prüfungen
builder-verdict-pass = Bestanden
builder-verdict-fail = Fehlgeschlagen
builder-run-failing = Schlagen noch fehl
builder-run-waived = Erlassen
builder-waive = Erlassen
builder-waive-title = Diese Prüfung erlassen?
builder-waive-body = Der Agent wird ohne sie angenommen.
builder-run-read-report = Bericht lesen
builder-run-report = Bericht
# SM-AB-6: der Vorschlag einer Verbesserung.
builder-proposals = Vorgeschlagene Änderungen
builder-proposal-applied = Übernommen
builder-proposal-cannot = Nicht möglich: { $reason }
builder-apply-ticked = Angehakte Änderungen übernehmen
# SM-AB-11: a passed build or fix is added to My agents.
builder-add-to-my-agents = Zu „Meine Agenten“ hinzufügen
builder-run-newer = Ein neuerer Durchlauf, { $run }, ist bestanden. Fügen Sie den Agenten aus diesem Durchlauf hinzu.
builder-adding = Wird zu „Meine Agenten“ hinzugefügt …
builder-added = { $agent } ist in „Meine Agenten“ und in diesem Arbeitsbereich.
builder-added-finish = { $agent } ist in „Meine Agenten“. Schließen Sie das Hinzufügen auf seiner Seite ab.
# SM-AB-14: Show in folder on a run whose folder is not on disk yet.
builder-run-folder-missing = Der Ordner dieses Laufs existiert noch nicht. Er entsteht, sobald der Agentenbauer die ersten Dateien des Agenten schreibt.
# SM-AB-5: the agent builder's runs under its node in the tree, each opening its run screen.
builder-runs = Läufe des Agentenbauers
builder-operation-build = Agent bauen
builder-operation-build-skill = Fähigkeit bauen
builder-operation-review = Agent prüfen
builder-operation-fix = Agent reparieren
builder-operation-import = Agent übernehmen
builder-operation-improve = Agent verbessern
builder-operation-add-skill = Fähigkeit hinzufügen
# SM-CV-1: wird vor der eigenen Nachricht der Person im Gespräch vorgelesen (Bildschirmleser).
conv-you-said = Sie haben geschrieben
conv-summarise = Zusammenfassen
conv-clear = Leeren
conv-earlier = Frühere
conv-earlier-name = Frühere Gespräche
conv-earlier-count = Frühere ({ $count })
conv-earlier-label = Frühere Gespräche ({ $count })
# Die Arbeitszeile unter dem letzten Eintrag, während Ordin an einem Zug arbeitet (ScreensModule.md SM-WK-1).
ordin-working = Ordin arbeitet…
ordin-working-for = Ordin arbeitet… { $seconds } s
# $doing ist eine der Phrasen ordin-doing-* (OrdinHost.md OH-WK-1).
ordin-working-doing = Ordin { $doing }… { $seconds } s
# SM-WK-4: what Ordin's run waits for, in place of the working line.
ordin-waiting-sign-in = Wartet darauf, dass Sie sich bei { $harness } anmelden
ordin-waiting-sign-in-action = Anmelden
ordin-waiting-approval = Wartet auf Ihre Freigabe unter „Wartet auf Sie“
ordin-waiting-elsewhere = Wartet auf die Entscheidung in Slack
# Erscheint, wenn neue Einträge eintreffen, während die Person nach oben gescrollt hat, um zu lesen (SM-SCR-1).
conv-jump-newest = Neue Nachrichten ↓
conv-tab-close = Tab schließen · das Gespräch bleibt erhalten

## Symbolschaltflächen ohne Text (ScreensModule.md, Änderung Symbole, SM-IC-3): zugänglicher Name und Tooltip.
screen-tab-close = { $title } schließen
screen-tab-menu = Tab-Aktionen für { $title }
screen-tab-menu-close = Schließen
screen-tab-menu-close-others = Andere schließen
screen-tab-menu-close-right = Tabs rechts davon schließen
screen-tab-menu-close-all = Alle schließen
conv-tab-close-named = Den Gesprächstab für { $name } schließen
conv-hide = Gespräch ausblenden
message-dictate = Diktieren
message-dictate-tip = Stattdessen sprechen
more-actions-for = Weitere Aktionen für { $name }
more-actions-tip = Weitere Aktionen

card-close = Schließen
card-open = Öffnen
card-waiting = Wartet auf Sie

home-new = neu

confirm-cancel = Abbrechen
confirm-clear-title = Dieses Gespräch leeren?
confirm-clear-body = Ordin vergisst, was hier gesagt wurde, und beginnt ein neues Gespräch. Dieses bleibt unter Frühere Gespräche lesbar. „Zusammenfassen“ führt dagegen dieses Gespräch weiter. Was Sie in das Nachrichtenfeld eingegeben haben, wird entfernt.
confirm-clear-box-title = Ihre Eingabe leeren?
confirm-clear-box-body = Hier gibt es keine Nachrichten zu leeren. Was Sie in das Nachrichtenfeld eingegeben haben, wird entfernt.

quit-title = { $product } beenden?
quit-body = { $count } Agenten arbeiten noch. Sie werden jetzt beendet; was sie bisher geschrieben haben, bleibt erhalten.
quit-verb = Beenden
quitting = { $product } wird geschlossen…
quitting-sessions = { $product } wird geschlossen — Agenten-Sitzungen werden beendet, bitte warten…

error-try-again = Erneut versuchen
error-sign-in-again = Erneut anmelden
error-reference = Referenz { $reference }
error-needs-newer-version = Dafür wird eine neuere Version von ordin benötigt.

server-waiting-for = Warten auf { $server }
server-cannot-reach = { $server } ist gerade nicht erreichbar. ordin versucht es weiter, solange es geöffnet ist.
server-ended = Dieser Computer ist nicht mehr mit { $server } verbunden.
server-version-server-older = { $server } ist älter als ordin. Einige Funktionen funktionieren erst, wenn er aktualisiert wurde.
server-version-desktop-older = Aktualisieren Sie ordin auf diesem Computer, um { $server } zu nutzen.

# ---- Nachholen von Wörtern (ScreensModule.md, Neue Nachrichten) ------------------------------
screen-handover = Übergabe

# ---- Bezeichnungen der Ausführungszustände (ScreensModule.md, Regeln aus dem HLD: Tabelle der Ausführungszustände; `state-<gespeicherter Zustand>`, Unterstriche als Bindestriche) ----
# `paused` hat in der Tabelle je nach Bedingung drei Bezeichnungen, daher hat es keine einfache ID; seine drei IDs folgen (SM-RS-3).
state-queued = Wartet auf Start
state-running = Arbeitet
state-stopped-at-limit = Angehalten — Grenze erreicht
state-failed = Nicht abgeschlossen
state-interrupted = Unterbrochen
state-no-reply = Noch keine Antwort
state-abandoned = Nicht genutzt (angehaltenes Team)
state-completed = Fertig
state-cancelled = Angehalten
state-paused-approval = Wartet auf Sie
state-paused-slack = Wartet in Slack auf Sie
state-paused-closed = Pausiert, während ordin geschlossen war
# Die Zustände, die nur ein Teamlauf hat (SM-RS-6).
state-starting = Startet
state-finished = Fertig
state-escalated = An Sie zurückgegeben
state-killed = Angehalten


## Diesem Arbeitsbereich hinzufügen und Entfernen einer Verknüpfung (ScreensModule.md, Änderung Januar 2026, SM-AW-1 bis SM-AW-4, SM-RL-1, SM-RL-2).
add-title = Diesem Arbeitsbereich hinzufügen
add-intro = Nichts wird kopiert. Ordin behält eine Verknüpfung zu dem Ort, an dem die Dinge liegen, und liest sie nur, bis Sie eine Änderung freigeben.
add-sharepoint = SharePoint
add-sharepoint-line = SharePoint-Sites und Bibliotheken, typischerweise Word und PowerPoint
add-confluence = Confluence
add-confluence-line = Spaces und Seitenbäume
add-local = Dieser Computer
add-local-line = Ein Ordner auf diesem Computer
add-code = Ein Code-Repository auf diesem Computer
add-code-line = Ein Ordner, der ein Git-Repository enthält; er erscheint unter Code
# Ein Code-Repository auf GitHub (ScreensModule.md SM-CL-8)
add-github = Ein Code-Repository auf GitHub
add-github-line = Holen Sie sich eine Kopie über seine GitHub-Adresse und wählen Sie den Branch; es erscheint unter Code
add-github-title = Ein Repository von GitHub holen
add-github-address-label = Repository-Adresse
add-github-address-placeholder = https://github.com/owner/name
add-github-show-branches = Branches anzeigen
add-github-found = { $repository } gefunden
add-github-branch-label = Branch
add-github-branch-default = (Standard)
add-github-branches-truncated = Es werden nur die ersten 5 000 Branches aufgelistet.
add-github-destination = Es wird gespeichert in { $path }
add-github-choose-folder = Anderen Ordner wählen…
add-github-get = Repository holen
add-github-getting = { $repository } auf { $branch } wird geholt…
add-github-stop = Anhalten
add-github-stopped = Angehalten. Nichts wurde gespeichert.
add-github-existing = { $path } hatte dieses Repository bereits, daher wurde es unverändert verknüpft.
add-github-sign-in-line = Für dieses Repository müssen Sie sich bei GitHub anmelden.
add-email = E-Mail…
add-email-line = Nachrichten von den Absendern, die Sie wählen, oder ein Ordner in Ihrem Postfach
add-linked = Verknüpft
add-search-label = Eine Site, Bibliothek, einen Space oder eine Seite suchen
add-search-none = Nichts gefunden für „{ $query }“. Versuchen Sie andere Begriffe.
add-add = Hinzufügen
add-back = Zurück
add-sign-in-microsoft = Mit Microsoft anmelden
add-sign-in-confluence = Bei Confluence anmelden
add-sign-in-line = Melden Sie sich einmal mit Ihrem Arbeitskonto an, damit Ordin darauf zugreifen kann; Ihr Browser öffnet sich. ordin bewahrt die Anmeldung auf diesem Computer auf.
add-sign-in-reason = Um die Orte aufzulisten, die Sie diesem Arbeitsbereich hinzufügen können
add-confluence-not-configured = Confluence ist auf diesem Computer noch nicht eingerichtet.
add-open-settings = Einstellungen öffnen
add-choose-folder = Einen Ordner wählen…
add-onedrive-open = Einen Ordner verwenden, den OneDrive synchronisiert
add-onedrive-title = SharePoint über OneDrive
add-onedrive-line = OneDrive kann eine SharePoint-Bibliothek auf Ihrem Computer halten, und ordin liest sie von dort. In ordin müssen Sie sich nicht bei Microsoft anmelden.
add-onedrive-step-1 = Öffnen Sie die SharePoint-Bibliothek in Ihrem Webbrowser.
add-onedrive-step-2 = Wählen Sie Synchronisieren. OneDrive fügt die Bibliothek Ihrem Computer hinzu.
add-onedrive-step-3 = Wählen Sie hier diesen Ordner. Auf dem Mac liegt er unter Ihrem OneDrive-Ordner in der Finder-Seitenleiste; unter Windows liegt er im Explorer unter dem Namen Ihrer Organisation.
add-onedrive-choose = Den synchronisierten Ordner wählen…
add-added = Hinzugefügt
add-added-line = { $name } ist diesem Arbeitsbereich verknüpft.
add-reading = { $read } von { $listed } Dokumenten werden gelesen…
add-show-documents = Dokumente anzeigen
add-more = Etwas anderes hinzufügen
tree-add = Diesem Arbeitsbereich hinzufügen…
tree-add-documents = Dokumente hinzufügen…
conv-delete = Löschen…
conv-delete-title = „{ $name }“ löschen?
conv-delete-body = Das Gespräch und seine Nachrichten werden von diesem Computer gelöscht. Dies kann nicht rückgängig gemacht werden. Seiten, die Ordin daraus behalten hat, bleiben erhalten.
conv-delete-verb = Löschen
conv-deleted = „{ $name }“ gelöscht.
tree-bin-done = „{ $name }“ in den Papierkorb Ihres Computers verschoben.
tree-bin-undo = Rückgängig
show-in-finder = Im Finder anzeigen
show-in-folder = Im Ordner anzeigen
move-to = Verschieben nach…
move-title = { $name } verschieben
move-verb = Hierher verschieben
move-clash = Dort gibt es bereits etwas namens { $name }.
move-keep-both = Beide behalten
move-done = { $name } nach { $folder } verschoben.
# Ordner im Baum (ScreensModule.md SM-FO-13)
folder-open = Öffnen
# A new document in the tree (SM-ND-1, SM-ND-2)
doc-new = Neues Dokument…
doc-new-name = Name des neuen Dokuments in { $folder }
doc-new-creates = Erstellt { $name }
folder-new = Neuer Ordner…
folder-new-title = Neuer Ordner in { $folder }
folder-create = Erstellen
folder-rename-item = Umbenennen…
folder-rename-title = { $name } umbenennen
folder-rename = Umbenennen
folder-bin = In den Papierkorb verschieben…
folder-bin-confirm = { $name } und alles darin in den Papierkorb verschieben?
# SM-LF-7: die Frage, wenn Verknüpfungen im Ordner oder darunter abgelegt sind.
folder-bin-confirm-links = { $name } und alles darin in den Papierkorb verschieben? Seine { $links } { $links ->
    [one] Verknüpfung wird verschoben
   *[other] Verknüpfungen werden verschoben
  } nach { $parent }.
# SM-LF-6: der Eintrag einer Ordnerzeile, der Diesem Arbeitsbereich hinzufügen für diesen Ordner öffnet.
folder-add-link = Verknüpfung hinzufügen…
folder-binned = { $name } und { $count } Dateien in den Papierkorb verschoben.
# SM-GR-8: eine Gruppe des eigenen Ordners, deren Name schon vergeben ist, und eine Gruppe ohne Ordner, die in den Papierkorb verschoben wird.
group-exists = Hier gibt es bereits einen Ordner namens { $name }.
group-binned = { $name } in den Papierkorb verschoben.
folder-undo = Rückgängig
folder-pick-title = Einen Ordner wählen
folder-name = Name
files-add = Dateien hinzufügen…
files-add-here = Hier hinzufügen
files-added = { $count } Dateien zu { $folder } hinzugefügt.
add-copy-files = Dateien von diesem Computer kopieren…
knowledge-new-page = Neue Seite…
knowledge-new-title = Neue Wiki-Seite
knowledge-folder = Ordner
knowledge-folder-top = Oberste Ebene
knowledge-folder-change = Ändern…
knowledge-create = Seite erstellen
folder-choose = Wählen
tree-remove-link = Aus diesem Arbeitsbereich entfernen…
tree-link-page-not-read = Diese Seite wurde noch nicht gelesen. Versuchen Sie es gleich noch einmal.
remove-link-title = „{ $name }“ aus diesem Arbeitsbereich entfernen?
remove-link-body = Ihre Dokumente bleiben, wo sie sind. Agenten in diesem Arbeitsbereich können sie nicht mehr nutzen.
remove-link-verb = Entfernen
remove-link-done = Die Verknüpfung zu „{ $name }“ wurde entfernt. Die Dokumente bleiben dort unverändert, wo sie liegen.
# Entfernen der Verknüpfung einer heruntergeladenen Kopie (ScreensModule.md SM-CL-8)
remove-copy-label = Die Kopie, die Ordin heruntergeladen hat
remove-copy-keep = Die Kopie auf diesem Computer behalten
remove-copy-delete = Die Kopie in den Papierkorb verschieben
remove-copy-unsaved = Die Kopie hat { $files } geänderte Dateien, { $commits } Commits, die nicht auf GitHub sind, und { $stashes } Stashes. Sie werden mit ihr in den Papierkorb verschoben.
remove-copy-deleted = „{ $name }“ entfernt und seine Kopie in den Papierkorb verschoben.
remove-copy-kept = „{ $name }“ entfernt, aber seine Kopie behalten:
jira-remove-line = In Jira ändert sich nichts.
# Gedächtnis vorbereiten (ScreensModule.md, Änderung 2026-01-28, SM-MD-1 bis SM-MD-6).
memory-models-title = Gedächtnis wird vorbereitet
memory-models-ask = Damit Ordin sich Dinge für Sie merken kann, benötigt es einmalig einen Download von { $size } MB von { $host }.
memory-models-download = Herunterladen
memory-models-resume = Download fortsetzen
memory-models-not-now = Nicht jetzt
memory-models-progress = { $received } von { $size } MB werden heruntergeladen…
memory-models-stop = Anhalten
memory-models-checking = Download wird geprüft…
memory-models-ready = Das Gedächtnis ist bereit.
memory-models-try-again = Erneut versuchen
# Umbenennen, Archivieren und Papierkorb für Arbeitsbereiche (ScreensModule.md, Änderung Januar 2026, SM-WS-2 bis SM-WS-8).
ws-rename = Umbenennen…
ws-rename-field = Neuer Name für den Arbeitsbereich
ws-rename-verb = Umbenennen
ws-renamed = Arbeitsbereich in „{ $name }“ umbenannt.
ws-show-heading = In diesem Arbeitsbereich anzeigen
ws-show-here = Nur auf diesem Computer
ws-show-minutes-busy = Eine Aufnahme oder eine Datei wird gerade bearbeitet
ws-show-connected = Verbunden. Trennen Sie die Verbindung zuerst.
ws-show-knowledge-hidden = Ordin merkt sich weiterhin Dinge und nutzt, was darin steht.
function-not-shown = { $name } wird in diesem Arbeitsbereich nicht angezeigt.
function-show = Anzeigen
ws-archive = Archivieren
ws-archived = „{ $name }“ archiviert. Er befindet sich unter Archiviert, unterhalb Ihrer Arbeitsbereiche.
ws-restore = Wiederherstellen
ws-restored = „{ $name }“ wiederhergestellt.
ws-remove = Arbeitsbereich entfernen…
ws-bin-title = Diesen Arbeitsbereich in den Papierkorb verschieben?
ws-bin-body = Er wird mit seinen Verknüpfungen, seinem Gespräch und seinem Verlauf in den Papierkorb verschoben. Von dort können Sie ihn wiederherstellen. Ihre Dokumente bleiben, wo sie sind.
ws-bin-unsent = Außerdem betrifft es { $count } { $count ->
    [one] Änderung
   *[other] Änderungen
  }, die noch nicht zurückgesendet sind: { $documents }.
ws-bin-verb = In den Papierkorb verschieben
ws-binned = „{ $name }“ in den Papierkorb verschoben. Ihre Dokumente liegen, wo sie waren.
ws-undo = Rückgängig
rail-archived = Archiviert
rail-archived-count = Archiviert, { $count }
rail-bin = Papierkorb
rail-bin-count = Papierkorb, { $count }
archived-title = Archivierte Arbeitsbereiche
archived-lead = Arbeitsbereiche, die Sie archiviert haben. Stellen Sie einen wieder her, um wieder darin zu arbeiten.
archived-none = Kein Arbeitsbereich ist archiviert.
bin-title = Papierkorb
bin-lead = Arbeitsbereiche, die Sie entfernt haben. Jeder behält seine Verknüpfungen, sein Gespräch, seinen Verlauf und nicht zurückgesendete Änderungen, bis Sie den Papierkorb leeren. Ihre Dokumente wurden nie verschoben. Ein Dokument, das Sie in den Papierkorb verschieben, landet im Papierkorb Ihres Computers, nicht in diesem.
bin-removed-on = Entfernt am { $date }
bin-restore = Wiederherstellen
bin-delete = Jetzt löschen…
bin-empty = Papierkorb leeren…
bin-none = Der Papierkorb ist leer.
bin-restored = „{ $name }“ wiederhergestellt, mit seinem Gespräch, seinem Verlauf und nicht zurückgesendeten Änderungen.
bin-delete-title = „{ $name }“ jetzt löschen?
bin-delete-body = Seine Verknüpfungen, sein Gespräch und sein Verlauf werden gelöscht. Ihre Dokumente bleiben, wo sie sind. Dies kann nicht rückgängig gemacht werden.
bin-delete-unsent = { $count } { $count ->
    [one] Änderung
   *[other] Änderungen
  } noch nicht zurückgesendet { $count ->
    [one] ist
   *[other] sind
  } verloren: { $documents }.
bin-delete-verb = Löschen
bin-deleted = „{ $name }“ gelöscht.
bin-empty-title = Papierkorb leeren?
bin-empty-body = { $count ->
    [one] Ein Arbeitsbereich wird
   *[other] { $count } Arbeitsbereiche werden
  } gelöscht, mit ihren Verknüpfungen, Gesprächen und Verläufen: { $names }. Ihre Dokumente bleiben, wo sie sind. Dies kann nicht rückgängig gemacht werden.
bin-empty-verb = Papierkorb leeren
bin-emptied = Papierkorb geleert: { $count ->
    [one] ein Arbeitsbereich
   *[other] { $count } Arbeitsbereiche
  } gelöscht.

## Die Gruppe Code im seitlichen Baum (ScreensModule.md SM-CG-1 bis SM-CG-4)
tree-code = Code
code-row-waiting = { $count } { $count ->
    [one] Änderung
   *[other] Änderungen
} warten auf Ihre Prüfung
code-open-changes = Änderungen prüfen
code-open-terminal = Terminal öffnen
code-open-settings = Projekteinstellungen
code-open-in-editor = Im Editor öffnen
code-copy-path = Pfad kopieren

## Die Phase-8-Einträge der Gruppe Code und ein Repository-Dokument (ScreensModule.md SM-CG-1, SM-CG-3, SM-CG-5, SM-CG-6)
code-row-both-changed = { $count } { $count ->
    [one] Änderung
   *[other] Änderungen
} warten — Sie und der Agent haben diese Datei beide geändert
# SM-CT-3: der zugängliche Name des Git-Kennzeichens einer Code-Zeile (M, A, R, C).
code-row-git-modified = Geändert
code-row-git-new = Neu
code-row-git-renamed = Umbenannt
code-row-git-conflicted = Konflikt
code-check-documents = Den Code mit den Dokumenten abgleichen
code-show-as-document = Als Dokument anzeigen
code-show-in-code = Im Code anzeigen
# SM-MK-3, SM-MK-4: a Makefile's targets above the code editor.
makefile-targets = Ziele
makefile-run = Ausführen
makefile-run-target = { $target } ausführen
makefile-unsaved = Führt das gespeicherte Makefile aus
# SM-CP-1 to SM-CP-9: the Commit pane in the side rail, and a file's diff.
commit-open = Committen…
commit-pane-title = Commit
commit-pane-close = Commit-Bereich schließen
commit-pane-resize = Größe des Commit-Bereichs ändern
commit-pane-count = { $chosen } von { $total } { $total ->
    [one] Datei
   *[other] Dateien
}
commit-pane-review-first = Die Änderung eines Agenten an dieser Datei wartet auf Ihre Prüfung.
commit-pane-nothing = Nichts zu committen
commit-pane-message = Commit-Nachricht
commit-pane-commit = Committen
commit-pane-commit-push = Committen und pushen
commit-pane-committing = Wird committet…
commit-pane-done = { $count } { $count ->
    [one] Datei
   *[other] Dateien
} committet
commit-pane-pushed = { $count } { $count ->
    [one] Datei
   *[other] Dateien
} committet und gepusht
commit-pane-not-pushed = { $count } { $count ->
    [one] Datei
   *[other] Dateien
} committet, nicht gepusht
code-row-git-deleted = Gelöscht
file-diff-title = Änderungen an einer Datei
code-also-in-code = Auch { $path } im Code
code-check-question = Entspricht der Code den Dokumenten in diesem Arbeitsbereich?

## Programmierläufe und Workflows, die committen (ScreensModule.md SM-CG-7 bis SM-CG-9)
run-group-heading = { $request }
code-settings = Code-Einstellungen…
code-settings-commit = Workflows dürfen in { $repository } in ihren eigenen Branch committen
code-settings-commit-title = Workflows in { $repository } committen lassen?
code-settings-commit-body = Jeder Workflow braucht weiterhin seine eigene Option „Committen, wenn er fertig ist“. Er committet nur in einen eigenen Branch, nachdem seine Prüfungen bestanden sind. Pushen fragt immer nach.
code-settings-commit-verb = Workflows committen lassen
code-settings-commit-off = Workflows committen in { $repository } nicht mehr.
workflow-commit-when-finishes = Committen, wenn er fertig ist
workflow-commit-not-allowed = In diesem Arbeitsbereich nicht erlaubt
workflow-step-changes-code = Ändert Code in { $repository }
workflow-step-repository = Repository
workflow-step-repository-none = Keines — dieser Schritt ändert keinen Code
workflow-code-review-at-end = Sie prüfen die Codeänderungen am Ende
workflow-code-commits-to-branch = Committet in seinen eigenen Branch, { $branch }
workflow-commit-checks-failed = Die Prüfungen sind fehlgeschlagen, daher wurde nichts committet. Die Änderungen warten unter Wartende Änderungen auf Sie.
changes-branch-line = { $workflow } hat in { $branch } committet
changes-bring-in = Übernehmen
changes-push-branch = Pushen…
changes-remove-branch = Branch entfernen…
changes-remove-branch-title = Den Branch { $branch } entfernen?
changes-remove-branch-body = Seine Commits werden von diesem Computer entfernt. Auf GitHub oder GitLab ändert sich nichts.
changes-remove-branch-verb = Branch entfernen
# SM-FBR-1 to SM-FBR-8: a coding run on a feature branch, watched live and finished from Changes waiting (ADR-136).
editor-changed-on-disk = Diese Datei wurde auf der Festplatte geändert.
editor-reload = Neu laden
editor-reload-confirm = Die Datei neu laden? Ihre ungespeicherten Änderungen gehen verloren.
changes-run-branch = Auf { $branch }, ausgehend von { $base }
changes-run-interrupted = Unterbrochen – was bisher erledigt wurde, bleibt erhalten.
changes-undo = Diese Änderung rückgängig machen
changes-merge = In { $base } zusammenführen
changes-discard = Verwerfen
changes-discard-confirm = Alles auf { $branch } verwerfen? Das lässt sich nicht rückgängig machen.
changes-discard-yours = Ihre Änderungen an { $files } gehen ebenfalls verloren.
changes-merge-conflict = Diese Dateien wurden auf beiden Seiten geändert. Lösen Sie die Konflikte und committen Sie dann im Commit-Bereich.
changes-wait-for-run = Wartet, bis { $run } fertig ist.
code-tree-changed-both = Von Ihnen und dem Agenten geändert
agent-runs-waiting = Startet, wenn { $run } fertig ist
approval-place-branch = { $repository } (Branch { $branch })
commit-pane-title-branch = Commit auf { $branch }
# Der Speicherhinweis (ScreensModule.md SM-MW-1; ADR-147).
memory-high-agent = Ordin verwendet viel Arbeitsspeicher ({ $total } MB). Das meiste davon gehört dem Agenten { $agent } ({ $mb } MB).
memory-high-helper = Ordin verwendet viel Arbeitsspeicher ({ $total } MB). Das meiste davon gehört einem Programm, das Ordin gestartet hat: { $name } ({ $mb } MB). Wächst es weiter, beendet Ordin es, bevor Ihr Computer keinen Speicher mehr hat.
memory-high-ordin = Ordin verwendet viel Arbeitsspeicher ({ $total } MB). Beenden Sie Ordin und öffnen Sie es erneut, um ihn freizugeben.
memory-stopped-agent = Ihr Computer hatte fast keinen Speicher mehr, daher hat Ordin den Agenten { $agent } beendet ({ $mb } MB).
memory-stopped-helper = Ihr Computer hatte fast keinen Speicher mehr, daher hat Ordin { $name } beendet ({ $mb } MB).
memory-stop-agent = Agenten stoppen
memory-hide = Ausblenden
