# Wörter des Block-Renderers und der Genehmigungskarte (ScreensModule.md: Schritt 6 Einen Block zeichnen, Schritt 7
# Genehmigungskarten, Einträge des Nachrichtenkatalogs und die Änderung von Januar 2026 SM-SF-1, SM-SF-6, SM-SF-8).
# Jede Kennung ist nur hier definiert; die eigenen Wörter der Oberfläche stehen in screens.ftl. `{ $coordinator }` und
# `{ $product }` werden aus der Marke gefüllt (ADR-041).
#
# Die `block-`-Kennungen unten sind hier nach dem Muster von SA-I18N-00 gewählt: Schritt 6 zitiert ihren Wortlaut im Fließtext
# (etwa „Frag Ordin dazu“, „Mehr anzeigen“), nennt aber keine Kennung, daher gehören die Kennungen zu dieser Datei.
# SPEC-GAP-1: Ergänzen Sie sie in der Nachrichtentabelle der Spezifikation.

# ---- Genehmigungskarte (11 §5.5). Jede `approval-`-Kennung ist Sicherheitstext (ADR-109). -------------------------
approval-from-ordin = Von { $product } – aus der Aktion erstellt, nicht von einem Agenten geschrieben
approval-where = Wo:
approval-affects = Betrifft:
approval-changes = Änderungen:
approval-reject = Ablehnen
approval-not-now = Nicht jetzt
approval-last-line = Außerhalb von { $product } wird nichts gesendet oder geändert, bis Sie sich entscheiden.
approval-show-whole = Die ganze Nachricht anzeigen
approval-verb-read-start = { $verb } – Sie haben den Anfang gelesen
approval-decided-on = Entschieden auf { $place }, { $time }
approval-decided-in = Entschieden in { $chat }, { $time }
approval-outside-company = Außerhalb Ihrer E-Mail-Domain
approval-affects-version = Version { $version }

# Sicherheit
approval-bound-version-heading = { $name } – die Version, die diese Genehmigung abdeckt
# Sicherheit
approval-bound-version-note = Änderungen an dieser Datei, die nach dem Erstellen der Karte vorgenommen wurden, sind nicht enthalten.
# Sicherheit
approval-bound-version-cut = Nur der Anfang dieser Datei wird angezeigt.
# Sicherheit
approval-bound-version-unavailable = { $product } kann die genaue Version, die diese Genehmigung abdeckt, nicht anzeigen. Lehnen Sie die Karte ab, wenn Sie sie zuerst sehen müssen.

# Sicherheit
approval-approve-needs-version = Genehmigen ist deaktiviert, weil { $product } die genaue Version, die diese Genehmigung abdeckt, nicht anzeigen kann. Sie können sie trotzdem ablehnen.

# Sicherheit
card-decided = Genehmigt: { $verb }.

# ScreensModule.md SM-TA-1, SM-TA-2.
card-approve-for-task = Für diese Aufgabe genehmigen
# Sicherheit
card-decided-for-task = Für diese Aufgabe genehmigt: { $verb }. Ordin fragt dafür nicht erneut, bis die Aufgabe endet.

# ScreensModule.md SM-FD-3, SM-FD-4.
card-fold = { $approved } genehmigt · { $declined } abgelehnt
card-fold-approved = { $approved } genehmigt
card-fold-declined = { $declined } abgelehnt
card-declined = Abgelehnt: { $verb }.

# ---- Blöcke (11 §5.15) ----------------------------------------------------------------------------------
block-cannot-show = Dieser Teil kann nicht angezeigt werden.
report-as-of = Stand { $time }
report-sources = Woher diese Zahlen stammen
report-show-as-table = Als Tabelle anzeigen
telegram-message-instruction-note = Diese Nachricht bittet { $product }, etwas zu tun. Sie wird nur als Information angezeigt.

# `memory-cited-by-agent`, `memory-cited-by-an-agent` (SM-SF-6) und `slack-message-instruction-note` sind
# in screens-fixed.ftl definiert, das zuerst da war; die Blöcke verwenden sie von dort.

# Aktionen, die jede Art anbieten darf.
block-ask-about-this = Fragen Sie { $coordinator } dazu
block-ask-about-these = Fragen Sie { $coordinator } dazu
block-ask-about-agent = Fragen Sie { $coordinator } zu diesem Agenten
block-ask-why = Fragen Sie { $coordinator }, warum
block-ask-more-changes = Weitere Änderungen anfragen
block-review = Prüfen
block-show-more = Mehr anzeigen
block-close-preview = Ausblenden
block-not-now = Nicht jetzt

# Was die Person mit diesen Aktionen sendet (in der Unterhaltung als eigene Nachricht der Person geschrieben).
block-ask-text-this = Erzählen Sie mir mehr über „{ $title }“.
block-ask-text-these = Erzählen Sie mir mehr über diese Dokumente.
block-ask-text-agent = Erzählen Sie mir mehr über den Agenten „{ $agent }“.
block-ask-text-figures = Erzählen Sie mir mehr über diese Zahlen.
block-ask-text-more-changes = Ich hätte gern weitere Änderungen daran.
block-ask-text-progress = Wie läuft es?
block-ask-text-why = Warum kann „{ $title }“ nicht angezeigt werden?
block-reply-text = Entwerfen Sie eine Antwort auf die Nachricht von { $sender } in #{ $channel }.
block-reply-email-text = Entwerfen Sie eine Antwort auf die E-Mail von { $sender }.
block-reply-reference = Verweis auf die Nachricht: { $id }

# Titel von Blöcken ohne eigenen Titel (Registerkartentitel und einzeilige Karten).
block-title-preview = Ein Dokument
block-title-document = Ein Dokument
block-title-changes = Änderungen
block-title-key-figures = Kennzahlen
block-title-offer = Etwas zu entscheiden
block-title-crew-plan = Eine Crew aus Agenten

# Dateien und Anhänge.
block-file-unnamed = Eine Datei
block-attachments = Anhänge
block-file-saved = Gespeichert.
block-save-file = Datei speichern
block-save-attachment = Anhang speichern
block-no-messages = Noch keine Nachrichten.

# Frage und Formular.
block-answer-other = Etwas anderes
block-answer-send = Antworten
# SM-DIS-1: eine wartende Frage oder ein Formular zurückstellen, ohne es zu beantworten.
block-skip = Überspringen
block-dismiss = Ausblenden
block-filled-by-ordin = Ausgefüllt von { $coordinator }

# Tabellen, Zahlen und Quellen.
block-table-search = Diese Tabelle durchsuchen
block-table-no-rows = Keine Zeilen passen.
block-figure-up = { $percent } höher als { $against }
block-figure-down = { $percent } niedriger als { $against }
block-figure-same = Unverändert gegenüber { $against }
block-figure-was = { $against }: { $value }
block-source-documents = { $documents }
block-source-document = { $name } (Version { $version })
block-source-company-system = { $system }, gelesen am { $date } um { $time }
block-source-earlier-result = Ein früheres Ergebnis
block-source-worked-out = Von { $agent } aus { $files } errechnet

# Änderungen.
block-changes-before = Vorher
block-changes-after = Nachher
block-changes-removed = entfernt
block-changes-added = hinzugefügt

# Chat-Listen.
block-reply-with-ordin = Mit { $coordinator } antworten
block-open-in-slack = In Slack öffnen
block-thread-replies = { $count ->
    [one] 1 Antwort
   *[other] { $count } Antworten
}

# E-Mail.
block-email-from = Von
block-email-to = An
block-email-send = Senden…
block-email-edit = Bearbeiten
block-email-save-to-drafts = In E-Mail-Entwürfen speichern
block-email-saved-to-drafts = In Ihren E-Mail-Entwürfen gespeichert.
block-email-discard = Verwerfen
block-email-discard-title = Diesen Entwurf verwerfen?
block-email-drafted-by = Entworfen von { $agent }
block-email-drafted-by-an-agent = Von einem Agenten entworfen

# Angebote, Checklisten, Agenten, Crews, Gedächtnis.
block-offer-save-question = Als Workflow speichern, damit Sie ihn erneut ausführen können?
block-offer-save-question-named = „{ $name }“ speichern, damit Sie es erneut ausführen können?
block-workflow-saved = Den Workflow „{ $name }“ gespeichert.
block-offer-update-question = Den Workflow mit den diesmaligen Änderungen aktualisieren?
block-offer-update-question-named = „{ $name }“ mit den diesmaligen Änderungen aktualisieren?
block-offer-save = Als Workflow speichern…
block-offer-update = Den Workflow aktualisieren…
block-publish-checked = Geprüfte Elemente veröffentlichen…
block-agent-search = Die Agenten durchsuchen
access-can-read-and-change = { $agent } kann { $folder } lesen und ändern
access-can-read = { $agent } kann { $folder } lesen
block-agent-none = Keine Agenten passen.
block-estimate-light = Geringe Nutzung
block-estimate-medium = Mittlere Nutzung
block-estimate-heavy = Hohe Nutzung
block-estimate-turns = etwa { $min } bis { $max } Runden
block-estimate-day = etwa { $percent } der üblichen Tagesnutzung
block-estimate-ask-first = { $coordinator } fragt, bevor es Arbeit dieser Größe beginnt.
block-crew-members-heading = Agenten in dieser Crew
block-crew-member = { $agent }: { $role }
block-crew-agent-unknown = Ein Agent
block-crew-limits-heading = Grenzen
block-crew-limit-rounds = Runden: bis zu { $count }
block-crew-limit-time = Zeit: bis zu { $minutes } Min.
block-crew-limit-requests = Anfragen: bis zu { $count }
block-crew-limit-running = Agenten gleichzeitig: bis zu { $count }
block-crew-limit-repeat = Gleicher Fehler erlaubt: { $count } Mal
block-crew-approval-points = Fragt Sie zuerst: { $points }
block-crew-start = Starten
block-crew-started = Gestartet
block-crew-not-startable = Dieser Plan kann nicht gestartet werden.
block-open-knowledge = Wissen öffnen

# ---- Fortschritt in drei Ebenen (11 §5.4): dieselben Wörter überall, wo Fortschritt angezeigt wird --------------------
progress-now = Jetzt: { $sentence } – Schritt { $n } von { $total }
progress-waiting = Wartet auf Sie: { $what }
progress-running-for = Läuft seit { $minutes } Min.
progress-last-checked = zuletzt geprüft vor { $seconds } Sekunden
progress-step-done = erledigt
progress-step-now = jetzt
progress-step-next = als Nächstes
progress-step-skipped = übersprungen
progress-plan-changed = Plan geändert: { $what }
progress-show-what-happened = Anzeigen, was passiert ist
progress-no-activity = Erledigt – der Agent meldet für diesen Schritt keine Aktivität
progress-count-of = Bearbeitete Elemente: { $done } von { $total }
progress-count-so-far = Bisher ausgeführte Aktionen: { $done }
progress-count-percent = Bearbeitete Elemente: { $done } von { $total } · { $percent } %
progress-running-for-seconds = Läuft seit { $seconds } s
progress-doing = Gerade: { $line }
progress-member-now = { $agent }: { $sentence }
progress-stop-note = Stoppen – bisher geschriebene Dateien bleiben erhalten
progress-every-week = Jede Woche…

# ---- Bereit zum Veröffentlichen (SM-SF-8) -----------------------------------------------------------------------
ready-kind-changed = Seit der Veröffentlichung geändert

# Der scrollbare Bereich einer Markdown-Tabelle (ScreensModule.md SM-MT-5, SM-MT-7).
markdown-table = Tabelle

# Ein Mermaid-Diagramm in einem Markdown-Dokument und die Zeile, wenn es nicht gezeichnet werden kann (ScreensModule.md SM-MM-3, SM-MM-7, SM-MM-10).
markdown-diagram = Diagramm
markdown-diagram-failed = Dieses Diagramm kann nicht gezeichnet werden. Sein Text wird unten angezeigt.

# ---- Die Änderungen einer Aufgabe rückgängig machen (ScreensModule.md SM-UR-1 bis SM-UR-6) -------------------------------
run-change-changed = geändert
run-change-created = neu
run-change-deleted = gelöscht
run-change-not-undoable = { $reason }
run-undo = Diese Änderungen rückgängig machen…
run-undo-too-many = Der Agent hat zu viele Dateien geändert, um sie hier rückgängig zu machen.
run-undo-done = Diese Änderungen wurden rückgängig gemacht.
run-undo-title = Die Änderungen, die { $agent } an { $count } Dateien vorgenommen hat, rückgängig machen?
run-undo-title-unnamed = Die Änderungen des Agenten an { $count } Dateien rückgängig machen?
run-undo-body = Geänderte Dateien werden auf ihren Stand vor dem Start zurückgesetzt, neue Dateien wandern in den Papierkorb, und gelöschte Dateien kehren zurück. Alles, was seit dem Ende geändert wurde, bleibt, wie es ist.
run-undo-body-some-kept = { $kept } der geänderten Dateien können nicht rückgängig gemacht werden und bleiben, wie sie sind.
run-undo-verb = Änderungen rückgängig machen
run-undone = { $count ->
    [one] Eine Datei wiederhergestellt.
   *[other] { $count } Dateien wiederhergestellt.
}
run-undone-skipped = { $skipped } blieb, wie es war:
run-undone-skipped-file = { $file }: { $reason }

# SM-AU-5 to SM-AU-7, SM-AU-10 (amendment 2026-02-26; Approved by the user 2026-02-26).
choice-note-label = Entscheidung von Ordin
choice-chosen = Ordin hat { $chosen } für { $member } gewählt
choice-question = Frage: { $question }
choice-because = Weil: { $principle }
choice-not-chosen = Nicht gewählt: { $options }
choice-change = Anders entscheiden
choice-other = Etwas anderes…
choice-send = Senden
choice-told = An { $member } gesendet: { $choice }
choice-redone = { $member } macht diesen Schritt mit Ihrer Wahl noch einmal
choice-closed = Dieser Schritt ist abgeschlossen, daher kann die Entscheidung nicht mehr geändert werden.
question-recommended = Empfohlen
