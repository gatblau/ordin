# Wörter der Ansichten für Ingenieure und der festen Bildschirme (ScreensModule.md: Ansichten für Ingenieure, Check it,
# Was Ordin sich merkt, Wissen, Teamwissen, der Bildschirm des Slack-Kanals, die Jira-Teile und die
# Zeile zur automatischen Veröffentlichung). Andere Teile des Bildschirmmoduls behalten ihre Wörter in ihrer eigenen
# `screens-<area>.ftl`-Datei; eine ID ist in genau einer Datei definiert.
#
# IDs, die die Spezifikation aufführt, behalten deren Text. Die IDs unter der Überschrift „Hier gewählt“ stehen nicht
# in der Spezifikation (SPEC-GAP-6 der Ansichten für Ingenieure und der festen Ansichten): eine Bezeichnung oder ein
# Titel, den die Spezifikation zeichnet, aber nicht benennt.

## Ansichten für Ingenieure: die Frage zur Codeprüfung und die Zeile zu Problemen (SM-SF-2, SM-SF-3)

changes-problems-none = Keine neuen Probleme
changes-problems-count = { $count ->
    [one] { $count } neues Problem
   *[other] { $count } neue Probleme
}
changes-problems-unchecked = Nicht auf neue Probleme geprüft: Bei einigen geänderten Dateien gab es keine Codeprüfung.
changes-problems-unchecked-also = Bei einigen geänderten Dateien gab es keine Codeprüfung, daher können es noch mehr sein.
code-checking-label = Codeprüfung
code-checking-ask-title = Codeprüfung für { $project } einschalten?
# Sicherheit
code-checking-ask-body = Die Codeprüfung führt die eigenen Build-Skripte und Erweiterungen dieses Projekts auf Ihrem Computer aus. Schalten Sie sie nur ein, wenn Sie der Herkunft dieses Projekts vertrauen.
code-checking-yes = Einschalten
code-checking-no = Ausgeschaltet lassen
code-checking-turn-off = Ausschalten
code-checking-on = Die Codeprüfung ist für dieses Projekt eingeschaltet.
code-checking-off = Die Codeprüfung ist für dieses Projekt ausgeschaltet.
code-checking-unanswered = Die Codeprüfung wurde für dieses Projekt noch nicht eingeschaltet.
project-checks-title = Prüfbefehle
project-checks-none = Keine Prüfungen festgelegt
project-checks-add = Prüfbefehl hinzufügen
server-no-code-views = Codeansichten sind für Arbeitsbereiche auf einem Server noch nicht verfügbar.

## Check it (11 §5.30, UX-A63)

check-it = Check it
check-checked-by-ordin = Geprüft von Ordin
check-checked-at = Geprüft { $time }, gegen die verwendete Version
check-all-passed = Alle Prüfungen bestanden.

## Was Ordin sich merkt (ADR-111, SM-SF-4 bis SM-SF-6)

memory-tab-facts = Fakten
memory-tab-things = Dinge
memory-tab-to-check = Zu prüfen
memory-to-check-line = { $count ->
    [one] { $count } Eintrag wartet auf Ihre Prüfung
   *[other] { $count } Einträge warten auf Ihre Prüfung
}
memory-kind-happened = Etwas, das passiert ist
memory-kind-known = Etwas Bekanntes
memory-kind-summary = Eine Zusammenfassung
memory-true-since = Gilt seit { $date }
memory-true-between = Gilt von { $from } bis { $until }
memory-replaced = Ersetzt: „{ $statement }“
memory-fading = Verblasst — nicht verwendet seit { $date }
memory-scope-workspace = Dieser Arbeitsbereich
memory-scope-everywhere = Alle Arbeitsbereiche
memory-out-of-date = ist möglicherweise veraltet
memory-from-conversation = Aus unserem Gespräch
memory-from-agent = Von { $agent }
memory-from-an-agent = Von einem Agenten
memory-from-document = Aus { $source }
memory-from-page = Aus einer Wissensseite
memory-from-team = Von Ihrem Team
memory-from-you = Von Ihnen geschrieben
memory-correct = Korrigieren
memory-correct-label = Diesen Fakt korrigieren
memory-correct-save = Speichern
memory-correct-cancel = Abbrechen
memory-corrected = Korrigiert. Ordin verwendet die neue Formulierung.
memory-everywhere = Überall merken
memory-everywhere-done = In allen Arbeitsbereichen gemerkt.
memory-keep = Behalten
memory-kept = Behalten. Ordin wird dies weiterhin verwenden.
memory-history = Verlauf
memory-history-title = Wie sich dieser Fakt verändert hat
memory-history-version = { $statement } · { $when }
memory-made-from-count = { $count ->
    [one] Aus { $count } Fakt erstellt
   *[other] Aus { $count } Fakten erstellt
}
memory-forget-confirm = Diesen Fakt vergessen?
memory-forget-confirm-summaries = { $count ->
    [one] Damit wird auch { $count } daraus erstellte Zusammenfassung vergessen.
   *[other] Damit werden auch { $count } daraus erstellte Zusammenfassungen vergessen.
}
memory-forgotten = Vergessen. Ordin wird das nicht mehr verwenden.
memory-things-search = Ein Ding finden
memory-thing-counts = { $facts ->
    [one] { $facts } Fakt
   *[other] { $facts } Fakten
 } · { $links ->
    [one] { $links } Verknüpfung
   *[other] { $links } Verknüpfungen
 }
memory-thing-also-called = Auch genannt { $names }
memory-explained-in = Erklärt in { $page }
memory-open-page = Seite öffnen
memory-link-line = { $from } { $kind } { $to } · seit { $date }
memory-link-line-ended = { $from } { $kind } { $to } · von { $since } bis { $until }
memory-link-by-person = Von Ihnen festgelegt
memory-link-by-page = Von der Seite { $page }
memory-link-correct = Korrigieren
memory-link-correct-title = Diese Verknüpfung korrigieren
memory-link-correct-help = Beschreiben Sie in ein paar Worten, wie diese beiden Dinge zusammenhängen.
memory-link-forget = Vergessen
memory-link-forget-confirm = { $from } { $kind } { $to } vergessen? Die Fakten bleiben erhalten.
memory-thing-forget = Alles über dieses vergessen…
memory-thing-forget-confirm = Alles über { $thing } vergessen? Damit werden { $facts ->
    [one] { $facts } Fakt
   *[other] { $facts } Fakten
 } und { $links ->
    [one] { $links } Verknüpfung
   *[other] { $links } Verknüpfungen
 } vergessen.
memory-thing-forget-confirm-summaries = { $summaries ->
    [one] Damit wird auch { $summaries } daraus erstellte Zusammenfassung vergessen.
   *[other] Damit werden auch { $summaries } daraus erstellte Zusammenfassungen vergessen.
}
memory-thing-forget-verb = Alles davon vergessen
memory-thing-forgotten = Vergessen. Ordin wird nichts mehr über { $thing } verwenden.
memory-thing-count-changed = Etwas über { $thing } hat sich geändert, während Sie entschieden haben. Prüfen Sie die Zahlen erneut.
memory-same-as = Gleich wie…
memory-same-as-title = Welches Ding ist { $thing } dasselbe wie?
memory-same-as-help = Die beiden werden eins. { $thing } wird ein anderer Name für das von Ihnen gewählte Ding.
memory-same-as-verb = Zusammenführen
memory-same-as-done = { $merged } ist jetzt ein anderer Name für { $kept }.
memory-things-empty = Ordin hat in diesem Arbeitsbereich noch keine Dinge vermerkt. Sobald Ordin erfährt, wer oder was ein Fakt betrifft, erscheinen sie hier.
memory-remembered-by = Gemerkt von { $agent }
memory-remembered-by-ordin = Von Ordin gemerkt
memory-used = Was Ordin verwendet hat
memory-used-title = Was Ordin für diese Antwort verwendet hat
memory-used-gone = { $count ->
    [one] { $count } Eintrag wurde seitdem vergessen.
   *[other] { $count } Einträge wurden seitdem vergessen.
}
memory-used-page = { $page } › { $section }
memory-remembered-in-run = Während dieses Laufs gemerkt
memory-remembered-none = Während dieses Laufs wurde nichts gemerkt.
memory-held-title = Von Agenten geschrieben, wartet auf Sie
memory-held-intro = Ordin verwendet diese erst, wenn Sie sie behalten. Was Sie hier liegen lassen, wird nach 30 Tagen entfernt.
memory-held-by-agent = Geschrieben von { $agent }
memory-held-by-an-agent = Von einem Agenten geschrieben
memory-held-from-colleague = Aus einer Datei, die jemand aus dem Team geteilt hat
memory-held-about = Betrifft { $about }
memory-held-cites = Nennt als Quelle { $source }
memory-held-names = Namen
memory-held-links = Verknüpfungen
memory-held-link = { $from } { $kind } { $to }
memory-held-link-ended = { $from } { $kind } { $to } · nicht mehr zutreffend
memory-held-link-sure = { $percent } sicher
memory-held-needs-check = Kann persönliche Angaben enthalten. Wenn Sie es behalten, wird es erst mit Ihrem Team geteilt, nachdem Sie es geprüft haben.
memory-held-discard = Nicht behalten
memory-held-kept = Behalten. Ordin wird dies ab jetzt verwenden.
memory-held-discarded = Nicht behalten. Ordin wird das nicht verwenden.
memory-held-empty = Nichts von Agenten Geschriebenes wartet auf Sie.
memory-citations-title = Zu bestätigende Quellen
memory-citations-intro = Ein Agent hat die Quelle jedes Fakts unten genannt. Bis Sie sie bestätigen, bleibt der Fakt auf diesem Computer und wird nicht mit Ihrem Team geteilt.
memory-cited-by-agent = { $agent } sagt, dies stamme aus { $source } (Version { $version })
memory-cited-by-an-agent = Ein Agent sagt, dies stamme aus { $source } (Version { $version })
memory-citation-confirm = Quelle bestätigen
memory-citation-confirmed = Bestätigt. Dieser Fakt kann jetzt mit Ihrem Team geteilt werden.
memory-citations-empty = Keine Quellen warten darauf, von Ihnen bestätigt zu werden.
memory-citation-select = „{ $statement }“ auswählen
memory-citations-select-all = Alle auswählen
memory-citations-select-none = Keine auswählen
memory-citations-confirm-selected = Ausgewählte bestätigen ({ $count })
memory-citations-confirmed-count = { $count } Quellen bestätigt. Diese Fakten können jetzt mit Ihrem Team geteilt werden.

## Automatisches Veröffentlichen eines verknüpften Ordners (SM-SF-7)

confluence-auto-on = Ihre eigenen Änderungen hier werden automatisch in Confluence veröffentlicht.
confluence-auto-off = Änderungen hier werden nicht automatisch veröffentlicht. Sie warten unter „Zur Veröffentlichung bereit“, weil { $names } Programme ausführen kann, die diese Dateien ändern könnten.
confluence-auto-off-more = { $names } und { $count } weitere
confluence-auto-an-agent = ein Agent
confluence-auto-a-crew = eine Crew aus Agenten
confluence-auto-how-to-turn-on = Um wieder automatisch zu veröffentlichen, entziehen Sie ihnen den Zugriff auf diesen Ordner.

## Einen Ordner in Confluence veröffentlichen (SM-FP-1, SM-PC-2)

publish-confluence-find = Die Confluence-Seite finden, unter der veröffentlicht wird
publish-confluence-search = Suchen
publish-confluence-nothing = Keine Confluence-Seite passt dazu.
publish-confluence-waiting = Wartet auf Ihre Genehmigung, diesen Ordner in Confluence zu veröffentlichen.
publish-confluence-ready-heading = Zur Veröffentlichung bereit
publish-confluence-ready-none = Nichts wartet auf Veröffentlichung.

## Wissen: Seitenverknüpfungen (ADR-104)

knowledge-link-missing = Keine Seite namens { $name }
knowledge-links-in-title = Seiten, die hierher verlinken
knowledge-links-in-none = Noch keine andere Seite verlinkt hierher.
knowledge-links-out-title = Links auf dieser Seite
knowledge-links-truncated = { $count } weitere Links werden nicht aufgeführt.
knowledge-other-names = Auch genannt { $names }
knowledge-other-names-hint = Andere Namen für diese Seite, einer pro Zeile. Links mit diesen Namen finden diese Seite.
knowledge-tags-hint = Schlagwörter, durch Kommas getrennt
knowledge-name-in-use = „{ $name }“ ist bereits der Name einer anderen Seite und wird daher für diese nicht verwendet.
knowledge-title-in-use = Die Datei hat den Titel „{ $title }“, den bereits eine andere Seite hat. Diese Seite behält ihren Titel.
knowledge-suggestions-title = Vorschläge
knowledge-suggest-link = „{ $words }“ mit { $page } verknüpfen?
knowledge-suggest-duplicate = Diese Seite und { $page } haben fast den gleichen Namen. Sie behandeln womöglich dasselbe Thema.
knowledge-suggest-duplicate-text = Diese Seite und { $page } sagen sehr Ähnliches. Sie behandeln womöglich dasselbe Thema.
knowledge-renamed-links = Links auf { $count } anderen Seiten wurden auf den neuen Titel aktualisiert.
knowledge-filter-hint = Seiten filtern — z. B. tag:suppliers oder state:out-of-date
knowledge-not-adopted = { $count } Dateien im Wissensordner sind keine Seiten
knowledge-not-adopted-limit = Dieser Arbeitsbereich verwaltet bereits 500 Seiten.
knowledge-not-adopted-large = Die Datei ist zu lang, um sie als Seite zu übernehmen.
knowledge-not-adopted-header = Der Block am Anfang der Datei kann nicht gelesen werden.
knowledge-not-adopted-other-workspace = Es ist eine Kopie einer Seite, die zu einem anderen Arbeitsbereich gehört.

## Knowledge: embedded pages and links while typing (ADR-152)

knowledge-embed-from = Aus { $page }
knowledge-embed-open = Seite öffnen
knowledge-embed-truncated = Dieser Teil ist zu lang, um ihn hier zu zeigen. Öffnen Sie die Seite, um den Rest zu lesen.
knowledge-embed-section-missing = { $page } hat keine Überschrift namens { $section }
knowledge-embed-repeated = { $page } wird oben bereits gezeigt
knowledge-embed-not-shown = { $page } wird hier nicht gezeigt. Öffnen Sie die Seite, um sie zu lesen.
knowledge-link-none = Keine Seite mit diesem Namen
knowledge-link-count = { $count } passende Seiten

## Teamwissen (ADR-103, ADR-110)

team-share-dialog-pick = Einen Ordner in einem GitHub- oder GitLab-Repository auswählen
team-share-dialog-address = Oder die Adresse des Ordners aus GitHub oder GitLab einfügen
team-share-dialog-address-invalid = Fügen Sie die Adresse eines Ordners so ein, wie GitHub oder GitLab sie anzeigt.
team-share-dialog-history = Was Sie teilen, bleibt im Verlauf des Repositorys, auch nachdem Sie es löschen.
team-header = Teamwissen: { $folder }
team-available = { $facts ->
    [one] { $facts } neuer Fakt
   *[other] { $facts } neue Fakten
 } und { $pages ->
    [one] { $pages } Seite
   *[other] { $pages } Seiten
 } von { $people }
team-get = Das Gedächtnis und die Wissensseiten Ihres Teams abrufen
team-share = Ordins Gedächtnis und Wissensseiten mit Ihrem Team teilen
team-share-what = Fakten, Arten von Fakten, die Verknüpfungen zwischen ihnen, woher jeder Fakt stammt, und Wissensseiten. Ihre Gespräche und Ihre Dokumente selbst bleiben auf diesem Computer.
team-panel-label = Ihr Team
team-share-outcome = Ihr Anteil an { $facts ->
    [one] { $facts } Fakt
   *[other] { $facts } Fakten
 } und { $pages ->
    [one] { $pages } Seite
   *[other] { $pages } Seiten
 } wartet unter „Benötigt Sie“ auf Ihre Genehmigung.
team-get-outcome = { $facts ->
    [one] { $facts } Fakt
   *[other] { $facts } Fakten
 } und { $pages ->
    [one] { $pages } Seite
   *[other] { $pages } Seiten
 } von Ihrem Team erhalten.
team-nothing-to-share = Nichts Neues zum Teilen.
team-held-for-check = { $count ->
    [one] { $count } Fakt wartet darauf, dass Sie ihn prüfen
   *[other] { $count } Fakten warten darauf, dass Sie sie prüfen
}
team-check-keep = Behalten
team-not-taken-title = Nicht übernommen
team-not-taken-file = { $file } konnte nicht gelesen werden.
team-not-taken-fact = Ein geteilter Fakt wurde nicht übernommen: Er liest sich wie eine Anweisung oder verletzt eine Regel.
team-shared-by = Geteilt von { $name }, { $date }
team-cites-their-files = Nennt Dateien auf dem Computer von { $name }
team-folder-large = Der Ordner dieses Teams ist sehr groß; das Abrufen kann eine Weile dauern.
team-stop = Teilen mit dem Team beenden
team-stop-confirm = Teilen mit dem Team beenden? Alles bleibt hier und im Ordner des Teams so, wie es ist; Teilen und Abrufen werden nicht mehr angeboten.
team-stop-verb = Teilen beenden
team-busy-checking = Ihr Teamwissen wird geprüft…
team-busy-getting = Was das Team gelernt hat, wird abgerufen…
team-busy-sharing = Ihr Anteil wird vorbereitet…
team-also-reads = Liest außerdem
team-read-another = Das Wissen eines anderen Teams lesen…
team-read-dialog-intro = Agenten in diesem Arbeitsbereich verwenden das Wissen dieses Teams. Nichts daraus wird nach { $folder } geteilt, außer Sie übernehmen es.
team-read-verb = Lesen beginnen
team-stop-reading = Lesen beenden
team-stop-reading-confirm = Das Lesen von { $folder } beenden? Sein Wissen verlässt diesen Arbeitsbereich. Was Sie daraus übernommen haben, bleibt erhalten.
team-set-by-company = In Ihren gemeinsamen Einstellungen festgelegt
team-folder-counts = { $facts ->
    [one] { $facts } Fakt
   *[other] { $facts } Fakten
 } und { $pages ->
    [one] { $pages } Seite
   *[other] { $pages } Seiten
 }
team-folder-no-access = Sie können { $name } noch nicht öffnen.
team-folder-review-not-required = { $name } ist so eingestellt, dass eine Prüfung nötig ist, aber seine Änderungen werden nicht geprüft.
team-folder-review-cannot-tell = { $name } ist so eingestellt, dass eine Prüfung nötig ist, aber ordin kann mit Ihrem Zugriff seine Prüfregeln nicht sehen.
team-workspace-large = Dieser Arbeitsbereich enthält jetzt mehr als 100.000 Fakten. Suchen könnten langsamer werden; lesen Sie am besten nur die Teile eines Ordners, die Sie brauchen.
team-adopted-from = Übernommen aus { $folder }
team-changed-at-source = An seiner Quelle geändert, seit Sie es übernommen haben
team-removed-at-source = An seiner Quelle entfernt
team-from-folder = Aus { $folder }
team-read-only-page = Diese Seite gehört zum Ordner eines anderen Teams. Übernehmen Sie sie, um sie zu ändern.
team-no-own-folder = Dieser Arbeitsbereich liest Wissen, das Ihre gemeinsamen Einstellungen nennen, teilt aber nicht in einen Teamordner.

## Ein Team-Arbeitsbereich (ScreensModule.md SM-TW-1 bis SM-TW-12, ADR-121)

team-ws-share-whole = Den ganzen Arbeitsbereich teilen
team-ws-share-whole-line = Nur das Wissen dieses Arbeitsbereichs wird mit Ihrem Team geteilt.
team-ws-shared-with = Geteilt mit allen, die { $folder } öffnen können.
team-ws-share-title = { $workspace } als Team-Arbeitsbereich teilen
team-ws-results-label = Wo Ergebnisse gespeichert werden
team-ws-results-team-folder = Im Ordner des Teams
team-ws-preview-places = Orte, die alle verknüpfen werden, jeweils mit eigener Anmeldung: { $places }
team-ws-preview-no-places = Noch keine Orte verknüpft.
team-ws-preview-stays = Bleibt auf diesem Computer: { $names }
team-ws-preview-agents = Agenten
team-ws-agent-access = { $agent }, der { $access } kann
team-ws-preview-architecture = Die Architektur dieses Arbeitsbereichs
team-ws-preview-architecture-not = Die Architektur dieses Arbeitsbereichs ist nicht enthalten, weil ein anderer Arbeitsbereich sie auch verwendet. Sie können sie danach unter Architektur teilen.
team-ws-preview-knowledge = { $facts ->
    [one] 1 Fakt
   *[other] { $facts } Fakten
 } und { $pages ->
    [one] 1 Seite
   *[other] { $pages } Seiten
 }
team-ws-preview-register = Architekturregister: { $name }
team-ws-preview-results = Ergebnisse werden in { $place } gespeichert
team-ws-share-intro = Alle, die diesen Ordner öffnen können, können diesen Arbeitsbereich mit denselben Orten und Agenten öffnen, seine Ergebnisse sehen und sehen, was jede Person getan hat. Ihre Gespräche bleiben Ihre.
team-ws-share-verb = Teilen
team-ws-share-address = Die Adresse eines GitHub- oder GitLab-Repositorys
team-ws-share-address-hint = Ordin legt den Arbeitsbereich ganz oben im Repository ab. Ein Repository enthält einen Team-Arbeitsbereich.
team-ws-share-address-invalid = Fügen Sie die Adresse des Repositorys ein, etwa https://github.com/team/space oder git@github.com:team/space.git.
team-ws-share-looking = Das Repository wird geprüft…
team-ws-open-title = Einen Team-Arbeitsbereich öffnen
team-ws-open-address = Die Adresse des Ordners des Teams aus GitHub oder GitLab einfügen
team-ws-open-address-invalid = Die Adresse des Repositorys einfügen, etwa git@github.com:team/space.git, oder die Adresse eines Ordners, wie GitHub oder GitLab sie zeigt.
team-ws-open-continue = Weiter
team-ws-open-name = Name auf diesem Computer
team-ws-open-name-in-use = Ein anderer Arbeitsbereich hat diesen Namen bereits. Wählen Sie einen anderen.
team-ws-reach-no-access = Sie haben keinen Zugriff
team-ws-reach-sign-in = Zum Verknüpfen anmelden
team-ws-reach-not-set-up = Auf diesem Computer nicht eingerichtet
team-ws-reach-cannot-tell = Im Moment nicht prüfbar; ordin versucht es später erneut
team-ws-agent-already-here = Bereits auf diesem Computer
team-ws-agent-not-found = Nicht in Ihrer Agentenbibliothek, daher wird er nicht hinzugefügt
team-ws-open-intro = Beim Öffnen werden diese Orte mit Ihren eigenen Anmeldungen verknüpft, und diesen Agenten wird der gezeigte Zugriff gegeben. Ihre Gespräche bleiben Ihre.
team-ws-open-verb = Öffnen
# SM-TW-ER-1: a repository that holds no team workspace yet.
team-ws-start-intro = Dieses Repository enthält noch keinen Team-Arbeitsbereich. Starten Sie hier einen, dann kann jeder beitreten, der das Repository öffnen kann.
team-ws-start-verb = Team-Arbeitsbereich starten
team-ws-start-read-only = Dieses Repository enthält noch keinen Team-Arbeitsbereich, und Sie können es nur lesen. Bitten Sie jemanden, der es ändern kann, einen zu starten.
team-ws-busy-opening = Der Team-Arbeitsbereich wird geöffnet…
team-ws-header = Team-Arbeitsbereich: { $folder }
team-ws-proposed = Wartet auf Ihre Genehmigung zum Teilen
team-ws-place-no-access = { $place }: Sie haben keinen Zugriff
team-ws-place-removal-waits = { $place } wurde von Ihrem Team entfernt; es bleibt, bis Ihre Änderungen darin gesendet sind.
team-ws-place-waiting = { $place } ist im Moment nicht erreichbar; ordin versucht es später erneut.
team-ws-agent-not-here = { $agent } ist nicht auf diesem Computer.
team-ws-results-in = Ergebnisse werden in { $place } gespeichert
team-ws-change-results = Ändern…
team-ws-results-here-only = Ihre Ergebnisse bleiben auf diesem Computer: Sie können diesen Team-Arbeitsbereich lesen, aber nichts hinzufügen.
team-ws-unsent-results = { $count ->
    [one] 1 Ergebnis wartet darauf, geteilt zu werden
   *[other] { $count } Ergebnisse warten darauf, geteilt zu werden
 }
team-ws-grants-waiting = { $count ->
    [one] 1 Änderung Ihres Teams wartet auf Sie
   *[other] { $count } Änderungen Ihres Teams warten auf Sie
 }
team-ws-grants-review = Prüfen
team-ws-grant-new-agent = { $person } hat { $agent } hinzugefügt, der { $access } kann — Erlauben?
team-ws-grant-more-access = { $person } hat { $agent } mehr Zugriff gegeben: Er kann { $access } — Erlauben?
team-ws-access-change = { $places } lesen und ändern
team-ws-access-read = { $places } lesen
team-ws-access-and = { $first } und { $second }
team-ws-grant-left-out = Ausgelassen, weil Sie sie nicht öffnen können: { $places }
team-ws-grant-allow = Erlauben
team-ws-grant-decline = Nicht erlauben
team-ws-grant-allowed = Erlaubt. { $agent } kann verwenden, was Ihr Team ihm gegeben hat.
team-ws-grant-declined = Nicht erlaubt. Auf diesem Computer hat sich nichts geändert.
team-ws-activity-by = { $person } · { $agent }
team-ws-activity-you = Sie
team-ws-activity-untitled = Eine Aufgabe
team-ws-outcome-failed = Nicht abgeschlossen
team-ws-outcome-stopped = Angehalten
team-ws-result-not-here = Noch nicht auf diesem Computer. Rufen Sie das Gedächtnis und die Wissensseiten Ihres Teams ab, um es hierher zu holen.
team-ws-activity-replaced = Die Änderung von { $person } an { $subject } wurde durch das spätere Teilen von { $other } ersetzt.
team-ws-activity-not-shared = Noch nicht geteilt
team-ws-someone = Jemand
team-ws-says-it-was = (sagt, es war { $person })
team-ws-activity-more = Frühere anzeigen
team-ws-activity-empty = Hier noch nichts getan. Aufgaben, die Ihr Team in diesem Arbeitsbereich ausführt, erscheinen hier.
# SM-TS-1 to SM-TS-3: a team workspace through a team server.
team-ws-share-through = Teilen über
team-ws-share-through-repository = Das Repository des Teams
team-ws-share-through-server = Einen Teamserver
team-ws-pick-team = Wählen Sie ein Team
team-ws-share-intro-server = Alle in diesem Team können diesen Arbeitsbereich mit denselben Orten und Agenten öffnen, seine Ergebnisse sehen und sehen, was jede Person getan hat. Ihre Unterhaltungen bleiben Ihre.
team-ws-open-from-server = Wählen Sie einen Arbeitsbereich auf einem Teamserver
team-ws-open-address-or = Oder fügen Sie die Adresse des Teamordners von GitHub oder GitLab ein
team-ws-through-repository = Über das Repository des Teams geteilt
team-ws-through-server = Über den Teamserver { $server } geteilt
team-ws-move-to-server = Auf Teamserver verschieben…
team-ws-move-to-repository = In Repository verschieben…
team-ws-move-title = { $workspace } verschieben
team-ws-move-to-server-body = Alles, was das Team teilt, wird auf den Teamserver kopiert, und die Computer Ihres Teams folgen von selbst. Das Repository behält seine Kopie mit einem Hinweis, wohin der Arbeitsbereich verschoben wurde.
team-ws-move-to-repository-body = Alles, was das Team teilt, wird in das Repository kopiert, und die Computer Ihres Teams folgen von selbst, sobald sie es öffnen können. Der Teamserver behält seine Kopie, als verschoben gekennzeichnet.
team-ws-move-verb = Verschieben
team-ws-moving = Arbeitsbereich wird verschoben…
team-ws-moved = Verschoben. Die Computer Ihres Teams folgen von selbst.
team-server-team = { $team } · { $server }
team-server-role-owner = { $team }: Sie sind Eigentümer
team-server-role-member = { $team }: Sie sind Mitglied
team-server-role-reader = { $team }: Sie können lesen
knowledge-sources-open = Wissensquellen…
knowledge-sources-title = Wissensquellen von { $team }
knowledge-sources-intro = Der Server des Teams liest diese Orte. Alle im Team erhalten Antworten aus allen Quellen.
knowledge-sources-none = Es gibt noch keine Wissensquellen.
knowledge-source-reading = Wird zum ersten Mal gelesen
knowledge-source-ready = { $count ->
    [one] 1 Dokument
   *[other] { $count } Dokumente
  }
knowledge-source-refused = Lässt sich nicht mehr öffnen, daher wird nichts daraus in Antworten verwendet
knowledge-source-unreachable = Antwortet gerade nicht; Antworten verwenden das zuvor Gelesene
knowledge-source-left-out = { $count ->
    [one] 1 Dokument wurde ausgelassen
   *[other] { $count } Dokumente wurden ausgelassen
  }
knowledge-source-stated = { $person } hat angegeben, dass alle sie lesen dürfen, { $time }
knowledge-source-add = Quelle hinzufügen…
knowledge-source-add-title = Quelle für { $team } hinzufügen
knowledge-source-add-verb = Hinzufügen
knowledge-source-kind = Art
knowledge-source-kind-git = Git-Repository
knowledge-source-kind-confluence = Confluence-Bereich
knowledge-source-git-address = Adresse des Repositorys, beginnend mit https
knowledge-source-git-branch = Branch
knowledge-source-confluence-address = Adresse der Confluence-Site, beginnend mit https
knowledge-source-confluence-space = Schlüssel des Bereichs
knowledge-source-credential = Name der Anmeldung des Servers, falls die Quelle privat ist
knowledge-source-credential-hint = Wer den Server betreibt, fügt die Anmeldung dort hinzu und nennt Ihnen den Namen.
knowledge-source-everyone = Alle in diesem Team, jetzt und später, dürfen alles davon lesen
knowledge-source-remove = Entfernen…
knowledge-source-remove-named = { $source } entfernen…
knowledge-source-remove-title = { $source } entfernen?
knowledge-source-remove-body = Der Server des Teams löscht alles, was er daraus gelesen hat. An der Quelle selbst ändert sich nichts.
knowledge-source-remove-verb = Entfernen
team-ws-leave = Team-Arbeitsbereich verlassen
team-ws-leave-title = { $workspace } verlassen?
team-ws-leave-body = Er bleibt auf diesem Computer als Ihr eigener Arbeitsbereich, mit allem darin. Sie hören auf, mit dem Team zu teilen und dessen Geteiltes zu erhalten. Im Ordner des Teams ändert sich nichts.
team-ws-leave-verb = Verlassen
team-ws-left = Sie haben den Team-Arbeitsbereich verlassen. Alles ist noch da.
team-ws-error-folder-taken = Dieses Repository enthält bereits einen Team-Arbeitsbereich. Öffnen Sie ihn stattdessen mit Team-Arbeitsbereich öffnen….
team-ws-problem-results-no-access = Sie können den Ort, an dem das Team Ergebnisse speichert, nicht öffnen, daher bleiben Ihre Ergebnisse auf diesem Computer.
team-ws-problem-result-too-large = { $file } ist zu groß zum Teilen; es bleibt auf diesem Computer.
team-ws-problem-result-kept = Eine Kollegin oder ein Kollege hat ein Ergebnis mit demselben Namen gespeichert, daher werden beide behalten; Ihres heißt jetzt { $file }.
team-ws-problem-result-not-taken = Das { $file } eines Kollegen wurde nicht hierher geholt, weil Ihres denselben Namen hat. Benennen Sie Ihres um und rufen Sie dann das Gedächtnis und die Wissensseiten Ihres Teams erneut ab.
team-ws-problem-description = Die Einstellungen dieses Team-Arbeitsbereichs können nicht gelesen werden, daher wurden die neuesten Änderungen Ihres Teams daran nicht übernommen.
team-ws-problem-format-newer = Dieser Team-Arbeitsbereich braucht eine neuere Version von ordin, um die neuesten Änderungen Ihres Teams zu übernehmen.
team-ws-problem-name-in-use = Ihr Team hat diesen Arbeitsbereich umbenannt, aber ein anderer Arbeitsbereich hier hat diesen Namen bereits.

## Bildschirm des Slack-Kanals (ADR-102)

slack-link-kept-from = Nachrichten ab { $date }, als Sie ihn verknüpft haben
slack-link-older-not-read = Einige ältere Nachrichten wurden nicht gelesen.
slack-link-no-access = Sie sind nicht mehr in #{ $channel }, daher kann ordin ihn nicht lesen.
slack-ordin-reads = Ordin neue Nachrichten ansehen lassen
slack-ordin-reads-note = Ordin liest neue Nachrichten, während ordin geöffnet ist, und fragt Sie, bevor es etwas postet.
slack-message-instruction-note = Diese Nachricht bittet ordin, etwas zu tun. Sie wird nur als Information angezeigt.

## Jira-Teile (ADR-106)

jira-add-to-workspace = Jira-Vorgang…
jira-add-paste = Die Adresse des Vorgangs aus Jira einfügen
jira-add-search = Oder Ihre Jira-Vorgänge durchsuchen
jira-add-none = Keine Vorgänge passen.
jira-add-not-connected = Verbinden Sie Jira in den Einstellungen, um einen Vorgang zu verknüpfen.
handover-jira-issue-label = Welcher Vorgang?
handover-jira-issue-new = Ein neuer Vorgang wird in { $project } erstellt
handover-jira-use-existing = Einen vorhandenen Vorgang verwenden…
jira-item-changed = In Jira geändert, { $time }
jira-item-bring-in = Die neue Version übernehmen

## Hier gewählt (SPEC-GAP-6): Wörter, die die Spezifikation zeichnet, aber nicht mit einer ID benennt

engineering-editor-title = Code-Editor
engineering-changes-title = Ausstehende Änderungen
engineering-terminal-title = Terminal
engineering-terminal-tab = Terminal: { $repository }
engineering-settings-title = Projekteinstellungen
engineering-save = Speichern
engineering-editor-failed = Der Code-Editor konnte nicht geöffnet werden. Schließen Sie diese Datei und öffnen Sie sie erneut; wenn es dann immer noch fehlschlägt, starten Sie ordin neu.
engineering-discard-edits = Meine Änderungen verwerfen
engineering-keep-yours = Meine behalten
engineering-commit-message = Nachricht für diesen Commit
engineering-commit-and-push = Committen und pushen
engineering-check-remove = Entfernen
engineering-tests-passed = Tests bestanden
engineering-tests-failed = Tests fehlgeschlagen
check-running = Wird geprüft…
check-fix-it = Beheben
check-ask-ordin-to-fix = { $coordinator } bitten, es zu beheben
check-change-it-yourself = Selbst ändern
check-ask-ordin-text = Check it hat ein Problem mit { $subject } gefunden: { $finding } Können Sie es beheben?
check-asked-ordin = An Ordin gesendet; die Antwort steht im Gespräch.
# Die Befunde des Prüfers (Checker.md, Schritt 40, CHK-MSG-1); $part ist der Name des Teils.
check-part-invalid = { $part } besteht eine von ordins Prüfungen nicht.
check-parts-disagree = Zwei Teile dieses Agenten sagen Unterschiedliches über { $what }: { $part_a } und { $part_b }.
check-choose-packs = Wählen Sie, welche { $class } dieser Agent verwendet, wenn der Arbeitsbereich es nicht festlegt.
check-format-cannot-hold = Das Format { $format } kann { $what } nicht enthalten, daher würde es weggelassen.
check-no-place-in-agent = { $what } hat in einem ordin-Agenten keinen Platz.
check-whole-repository = Mit dem ganzen Repository { $repository } geprüft.
check-agent-would-not-pass = { $agent } würde seine Prüfungen nicht mehr bestehen: { $reason }
check-trust-needs-it-approval = { $tool } führt auf diesem Computer ein Programm aus, das die Richtlinie Ihrer Organisation nicht genehmigt hat.
check-tool-not-allowed = { $tool } gehört nicht zu den Werkzeugen, die Ihre Organisation erlaubt.
check-job-not-covered = Keine Aufgabe übernimmt die Arbeit „{ $job }“.
check-name-collision = Ein anderer Agent hier heißt bereits „{ $name }“.
check-task-name-not-verb = Die Aufgabe „{ $task }“ sollte nach dem benannt sein, was sie tut, mit einem Verb am Anfang, etwa „Zusammenfassen“.
check-task-form-invalid = Die Aufgabe „{ $task }“ kann ihr Formular nicht anzeigen: Ihre Felder oder der Text, der sie verwendet, passen nicht zusammen.
check-text-too-long = { $field } ist zu lang.
check-date-ambiguous = { $field } enthält ein Datum, das auf zwei Arten gelesen werden kann. Schreiben Sie es als 2026-01-31.
check-borrowed-unreachable = { $part } stammt aus einem Repository, das die Personen, die diesen Agenten verwenden, nicht erreichen können.
check-borrowed-apm-unsupported = { $count ->
    [one] Ein übernommener Teil
   *[other] { $count } übernommene Teile
} kann im APM-Format nicht beibehalten werden.
check-bare-command-name = Schreiben Sie den Befehl „{ $command }“ mit dem Namen seines Agenten davor, damit er nicht mit dem eines anderen Agenten verwechselt werden kann.
check-publish-gate-not-met = Dieser Agent kann noch nicht veröffentlicht werden: { $reason }
check-installed-part-gone = { $part } ist nicht mehr in seinem Repository.
check-installed-part-withdrawn = { $part } wurde zurückgezogen.
check-withdrawal-invalid = Die Rücknahme von { $part } kann nicht wie geschrieben vorgenommen werden.
check-agent-stops = { $agent } würde nicht mehr funktionieren.
check-vocabulary-term-cited = „{ $term }“ wird noch von { $parts } verwendet.
check-vocabulary-status-fixed = „{ $term }“ ist einer der festen Zustände von ordin und kann nicht ausgemustert werden.
check-lifecycle-invalid = { $part } hat einen Status, den ordin nicht kennt.
agents-made-of = Woraus { $agent } besteht
# SM-AG-1 bis SM-AG-3: einen Agenten entfernen sowie sein Update annehmen oder ablehnen.
agent-remove = { $agent } entfernen…
agent-remove-title = { $agent } aus diesem Arbeitsbereich entfernen?
agent-remove-body = { $agent } wird in diesem Arbeitsbereich nicht mehr funktionieren. Andere Arbeitsbereiche, die ihn verwenden, behalten ihn.
agent-remove-verb = Entfernen
agent-removed = { $agent } wurde aus diesem Arbeitsbereich entfernt.
agent-update-heading = Eine neue Version von { $agent } ist bereit.
agent-update = Aktualisieren
agent-update-decline = Nicht jetzt
agent-update-change-unknown = Etwas daran, was er tun darf, hat sich geändert.
may-do-tool-added = Er kann jetzt { $name } verwenden.
may-do-tool-removed = Er kann { $name } nicht mehr verwenden.
may-do-read-added = Er kann jetzt mehr lesen als zuvor.
may-do-read-removed = Er kann einiges, das er vorher lesen konnte, nicht mehr lesen.
may-do-connection-added = Er kann sich jetzt mit { $name } verbinden.
may-do-connection-removed = Er kann sich nicht mehr mit { $name } verbinden.
may-do-policy-changed = Was er ohne Nachfrage tun darf, hat sich geändert.
may-do-declaration-changed = Was er angibt zu tun, hat sich geändert.
may-do-authority-changed = Wie viel er selbst entscheiden darf, hat sich geändert.
fixed-show-more = Mehr anzeigen
fixed-back = Zurück
fixed-nothing-here = Hier noch nichts.
# SM-EM-1: die leeren Bildschirme Agenten und Wissen sagen, was zu tun ist.
agents-none-yet = Noch keine Agenten in diesem Arbeitsbereich. Bitten Sie Ordin, einen für die Arbeit zu finden.

## Die Agentenbibliothek (SM-AL-1 bis SM-AL-4)
library-title = Agentenbibliothek
library-browse = Die Agentenbibliothek durchsuchen
library-from = Von: { $from }
library-suggested = Ordin schlägt diesen vor
library-uses = Verwendet: { $uses }
library-add = Hinzufügen
library-adding = { $agent } wird hinzugefügt…
library-added = { $agent } wurde zu diesem Arbeitsbereich hinzugefügt. Sagen Sie Ordin im Gespräch, dass es loslegen soll.
library-already-added = Bereits zu diesem Arbeitsbereich hinzugefügt.
library-in-workspace = Zu diesem Arbeitsbereich hinzugefügt
library-unavailable = Dieser Agent kann für diesen Arbeitsbereich nicht eingerichtet werden.
library-needs-approval = Dieser Agent braucht eine Genehmigung in Ihren gemeinsamen Einstellungen, bevor er hinzugefügt werden kann.
library-unsafe = Dieser Agent konnte nicht sicher hinzugefügt werden.

## Wer welchen Ordner verwenden darf (SM-FA-1, SM-FA-2)
folder-access-heading = Was er verwenden kann
folder-access-agents-heading = Welche Agenten ihn verwenden können
folder-access-none = Kann nicht verwenden
folder-access-read = Kann lesen
folder-access-read-and-change = Kann lesen und ändern
knowledge-none-yet = Noch keine Seiten. Bitten Sie Ordin, eine zu schreiben, oder behalten Sie, was es lernt.
knowledge-title = Titel
knowledge-body = Seite
# Art und einzeilige Zusammenfassung der Seite (Open-Knowledge-Format `type` und `description`).
knowledge-type = Art der Seite
knowledge-type-explanation = Erklärung
knowledge-type-how-to = Anleitung
knowledge-type-decision = Entscheidung
knowledge-type-reference = Nachschlagewerk
knowledge-type-glossary = Glossar
knowledge-description = Zusammenfassung in einem Satz
knowledge-description-hint = Wird in Listen und Suchergebnissen angezeigt. Bis zu 200 Zeichen.
knowledge-details-show = Details der Seite anzeigen
knowledge-details-hide = Details der Seite ausblenden
knowledge-edit = Bearbeiten
knowledge-remove = Entfernen…
knowledge-remove-title = „{ $title }“ entfernen?
knowledge-remove-body = Die Seite verlässt diesen Arbeitsbereich und wird in den Papierkorb dieses Computers verschoben, wo Sie sie noch zurückholen können.
knowledge-remove-verb = Entfernen
knowledge-removed = „{ $title }“ entfernt.
# Das ⋯-Menü einer Wissensseite: Exportieren (ScreensModule.md SM-KN-3; im Januar 2026 geändert; Entscheidung des Nutzers;
# im Januar 2026 vom Nutzer genehmigt). Die Datei wird auf diesem Computer dort gespeichert, wo die Person es wählt.
knowledge-export-pdf = Als PDF exportieren…
knowledge-export-docx = Als Word exportieren…
knowledge-exported = „{ $title }“ wurde gespeichert.
knowledge-undo-remove = Rückgängig
knowledge-link-it = Verknüpfen
knowledge-dismiss = Verwerfen
knowledge-show-them = Anzeigen
team-error-unreachable = Das Wissen Ihres Teams ist im Moment nicht erreichbar.
team-error-sign-in = Melden Sie sich erneut an, um das Wissen Ihres Teams zu erreichen.
team-error-read-only = Sie können das Wissen dieses Teams lesen, aber nichts hinzufügen.
slack-open-in-slack = In Slack öffnen
slack-remove-from-workspace = Aus diesem Arbeitsbereich entfernen
slack-remove-confirm = Diesen Kanal aus dem Arbeitsbereich entfernen?
jira-add = Hinzufügen
jira-open-settings = Einstellungen › Jira öffnen

# ---- Nachtrag von Wörtern (ScreensModule.md, Neue Nachrichten) ------------------------------
memory-page-gone = Aus einer Seite, die nicht mehr hier ist
doc-glance = Geändert { $date } · { $who }
doc-origin-person = von Ihnen gespeichert
doc-origin-agent = von einem Agenten geändert
doc-origin-app = in { $app } geändert
doc-open-in-app = In seiner App öffnen
# SM-PDF-1 (im Januar 2026 geändert, Entscheidung des Nutzers): Eine PDF wird im Dokument Seite für Seite gezeichnet.
doc-pdf-loading = PDF wird geöffnet…
doc-pdf-failed = Dieses PDF kann hier nicht angezeigt werden. Öffnen Sie es über das ⋯-Menü in seiner App.
doc-pdf-page = Seite { $page } von { $total }
doc-pdf-zoom-in = Vergrößern
doc-pdf-zoom-out = Verkleinern
doc-pdf-zoom = { $percent } %
doc-pdf-more-pages = Nur die ersten { $shown } von { $total } Seiten werden angezeigt.
# SM-NS-4 (im Januar 2026 geändert, Entscheidung des Nutzers): wo das Dokument liegt, unter seinem Namen.
doc-location = In { $location }
# SM-PV-1: eine Vorschau der Art `none` (keine Miniaturansicht und kein Text für diese Art auf diesem Computer).
doc-no-preview = Für diese Dateiart gibt es keine Vorschau. Sie wird in ihrer eigenen App geöffnet.
# SM-HP-2: eine HTML-Datei, dargestellt als Seite oder als Quelltext.
doc-show-source = Quelltext anzeigen
doc-show-page = Seite anzeigen
# SM-DG-8: Der Betrachter konnte ein draw.io-Diagramm nicht zeichnen oder hat nicht innerhalb von 10 s geantwortet.
doc-diagram-not-drawn = Dieses Diagramm kann hier nicht gezeichnet werden. Es wird in seiner eigenen App geöffnet.
doc-no-editor = Kein Editor für diese Dateiart — in Ihrer üblichen App öffnen?
doc-open-usual-app = In Ihrer üblichen App öffnen
doc-cut = Nur der Anfang dieses Dokuments wird angezeigt.
doc-versions = Versionen
doc-version-line = Version { $version } · { $date } · { $who }
doc-restore = Wiederherstellen
doc-restore-title = Zur Version { $version } zurückkehren?
doc-restore-body = Das Dokument kehrt zu dieser Version zurück.
doc-published-as = Veröffentlicht als ({ $count })
doc-copy-kept = Auf dem neuesten Stand gehalten
doc-edit = Bearbeiten
doc-save = Speichern
doc-cancel = Abbrechen
# Der Editor für formatierten Text, überall dort, wo Personen Text schreiben (SM-NS-4.6; UX-Richtlinien, Schreiben).
editor-toolbar = Formatierung für { $name }
editor-heading = Überschrift
editor-bold = Fett
editor-italic = Kursiv
editor-bullets = Aufzählungsliste
editor-numbers = Nummerierte Liste
editor-link = Link
editor-quote = Zitat
editor-table = Tabelle
editor-undo = Rückgängig
editor-redo = Wiederholen
editor-placeholder = Mit dem Schreiben beginnen…
editor-kept = So behalten, wie es geschrieben wurde — dieser Teil kann hier nicht geändert werden
editor-link-address = Linkadresse
editor-link-apply = Übernehmen
editor-link-remove = Link entfernen
editor-link-cancel = Abbrechen
editor-link-invalid = Verwenden Sie eine Webadresse (https://…) oder eine E-Mail-Adresse.
# Der Tooltip einer Werkzeugschaltfläche mit Tastenkürzel: „Fett (⌘B)“ auf dem Mac, „Fett (Strg+B)“ sonst.
editor-tip = { $name } ({ $keys })
editor-heading-normal = Normaler Text
editor-heading-1 = Überschrift 1
editor-heading-2 = Überschrift 2
editor-heading-3 = Überschrift 3
editor-shortcuts = Tastenkombinationen
editor-shortcuts-close = Schließen
# Ein Mermaid-Diagramm im Editor (SM-MM-5, SM-MM-10).
editor-diagram = Diagramm
editor-diagram-tip = Klicken, um den Text des Diagramms zu ändern
editor-diagram-text = Diagrammtext
# Eine verknüpfte Confluence-Seite, bearbeitet in ihrem eigenen Format (SM-CE-7).
editor-kept-piece = Confluence { $name }
editor-diagram-unavailable = Dieses Diagramm kann hier nicht angezeigt werden.
doc-edit-not-exact = Diese Seite kann hier nicht bearbeitet werden, ohne Teile davon zu verändern. Bearbeiten Sie sie in Confluence.
edit-not-saved-format = Diese Seite konnte nicht als Confluence-Seite gespeichert werden. Nichts wurde gespeichert — machen Sie die letzte Änderung rückgängig und versuchen Sie es erneut.
# Den Editor verlassen (im Januar 2026 geändert, Entscheidung des Nutzers): Fertig speichert und kehrt zum Lesen zurück;
# Abbrechen kehrt ohne Speichern zurück und fragt vorher nach, wenn etwas geändert wurde. Escape ist Abbrechen.
edit-done = Fertig
edit-cancel = Abbrechen
edit-saving = Wird gespeichert…
edit-discard-title = Ihre Änderungen verwerfen?
edit-discard-verb = Verwerfen
edit-keep-editing = Weiter bearbeiten
doc-saved-not-sent = Von Ihnen geändert — noch nicht zurückgesendet
doc-send-back = Zurücksenden…
doc-send-back-summary = Was sich geändert hat
doc-send-back-send = Senden
doc-send-back-sent = Wartet auf Ihre Genehmigung, es zurückzusenden.
doc-discard-question = Ihre Änderungen verwerfen?
doc-discard-verb = Änderungen verwerfen
doc-keep-changing = Weiter ändern
doc-move-to-bin = In den Papierkorb verschieben…
doc-bin-title = „{ $name }“ in den Papierkorb verschieben?
doc-bin-body = Die Datei wird in den Papierkorb Ihres Computers verschoben, nicht in den Papierkorb dieser App, der nur Arbeitsbereiche auflistet. Sie können es direkt danach in der Baumansicht rückgängig machen.
doc-bin-verb = In den Papierkorb verschieben
workflow-imported-band = Importiert — noch nicht gespeichert
workflow-save-to-workspace = In diesem Arbeitsbereich speichern
workflow-discard = Verwerfen
workflow-imported-note-text = Aus einer Datei importiert
workflow-asks-for = Fragt nach
workflow-agents = Agenten
workflow-steps = Schritte
workflow-limits = Grenzen
workflow-versions = Versionen
workflow-agent-missing = Nicht in diesem Arbeitsbereich
workflow-agent-other-version = Eine andere Version ist hier installiert
workflow-version-line = Version { $version } · { $date } · { $note }
workflow-restore = Wiederherstellen
workflow-run = Ausführen…
workflow-change = Ändern
workflow-duplicate = Duplizieren…
workflow-export = Exportieren…
workflow-rename = Umbenennen…
workflow-remove = Entfernen…
workflow-run-missing-agent = Ein Agent, den dieser Workflow verwendet, ist nicht in diesem Arbeitsbereich.
workflow-rename-field = Neuer Name für den Workflow
workflow-rename-verb = Umbenennen
workflow-rename-empty = Geben Sie dem Workflow einen Namen.
workflow-renamed-from = Umbenannt von „{ $name }“.
workflow-copy-of = Kopie von { $name }
workflow-duplicate-to = Arbeitsbereich
workflow-duplicate-verb = Duplizieren
workflow-export-note = Die Datei enthält die Schritte, die Namen der Agenten und die Grenzen. Sie enthält keine Dokumente, Links, Ordnerzugriffe oder Verlauf.
workflow-remove-title = Den Workflow „{ $name }“ entfernen?
workflow-remove-body = Der Workflow und seine Versionen auf diesem Computer werden entfernt. Seine Agenten, seine früheren Läufe im Verlauf und jede bereits geteilte Kopie bleiben erhalten.
# SM-WF-2 bis SM-WF-5: Workflows im Baum und das Importieren einer Workflow-Datei.
tree-workflow = { $name }, Workflow
tree-workflow-shared = { $name }, Workflow, geteilt in { $origin }
workflow-shared-in = Geteilt in { $origin } — { $repository } › { $folder }
tree-workflow-draft = { $name }, Workflow, noch nicht gespeichert
tree-workflow-draft-mark = noch nicht gespeichert
workflow-import = Workflow importieren…
workflow-import-too-large = Diese Datei ist zu groß, um ein Workflow zu sein.
workflow-found = Workflows in verknüpften Repositorys…
workflow-move-up = Nach oben verschieben
workflow-move-down = Nach unten verschieben
workflow-remove-step = Schritt entfernen
workflow-change-note = Was sich geändert hat
workflow-saved-as = Gespeichert als Version { $version }
workflow-show-diagram = Als Diagramm anzeigen
workflow-show-list = Als Liste anzeigen
workflow-diagram-note = Zum Lesen. Die nummerierte Liste ist derselbe Workflow; ändern Sie ihn dort.
workflow-diagram-name = Diagramm des Workflows { $name }
workflow-diagram-carry-on = weiter
workflow-diagram-key = Legende des Diagramms
workflow-key-agent = Agentenschritt
workflow-key-ask = Fragt Sie zuerst
workflow-key-if = Wenn — entschieden von der Anwendung oder Ordin
workflow-key-me = Mich fragen — Ihre Antwort entscheidet
workflow-key-each = Für jeden
workflow-key-until = Wiederholen, bis
workflow-key-call = Einen anderen Workflow ausführen
workflow-uses-step = Ergebnis von Schritt { $step }
workflow-block-if = Wenn { $words }
workflow-block-ask-me = Mich fragen: { $words }
workflow-block-for-each = Für jedes Element in { $list } — höchstens { $max } Elemente
workflow-block-repeat = Wiederholen, bis „{ $words }“ — höchstens { $max } Mal
workflow-block-run = Den Workflow „{ $name }“ ausführen
workflow-check-list-has-items = die Liste enthält Elemente
workflow-check-step-failed = Schritt { $step } ist fehlgeschlagen
workflow-check-check-found-shortfall = die Prüfung hat etwas Fehlendes gefunden
workflow-check-document-changed = das Dokument hat sich geändert
workflow-uses = verwendet: { $uses }
workflow-uses-item = das Element
workflow-asks-first = Fragt Sie zuerst
workflow-ordin-checks = Ordin prüft das Ergebnis
workflow-if-fails-skip = Bei Fehlschlag: überspringen und weitermachen
workflow-if-fails-ask = Bei Fehlschlag: mich fragen
workflow-same-time = Gleichzeitig
workflow-decided-by-ordin = von Ordin entschieden, anhand dieser Worte
workflow-decided-by-app = von der Anwendung entschieden
workflow-path-empty = Mit dem nächsten Schritt weitermachen
workflow-add = Hinzufügen…
workflow-add-agent = Ein Agentenschritt — Ordin fragen
workflow-add-agent-ask = Einen Schritt zu diesem Workflow hinzufügen, der
workflow-add-if = Wenn… / sonst
workflow-add-ask-me = Mich fragen…
workflow-add-for-each = Für jedes…
workflow-add-repeat = Wiederholen, bis…
workflow-add-run = Einen anderen Workflow ausführen…
workflow-path-yes = Ja
workflow-path-otherwise = Sonst
workflow-decided-by = Entschieden von
workflow-add-choice = Eine Auswahl hinzufügen
workflow-remove-block = Block entfernen
workflow-remove-block-question = Diesen Block und die darin enthaltenen Schritte entfernen?
workflow-keep-block = Behalten
workflow-shared-band = Geteilt in { $origin } — { $repository } › { $folder }, Version vom { $date } von { $by }
workflow-changed-here = Hier geändert — noch nicht zurückgesendet.
workflow-send-back = Zurücksenden…
workflow-keep-own = Als meinen behalten
workflow-sent-back = Zur Genehmigung gesendet.
workflow-newer = Eine neuere Version ist in { $origin }.
workflow-newer-both = Sie haben es auch hier geändert. Die neuere Version zu verwenden, ersetzt Ihre Änderung.
workflow-use-newer = Die neuere Version verwenden
workflow-share = Teilen…
workflow-share-note = Teilen Sie es als Datei in einem Repository-Ordner. Jede Person, die das Repository öffnen kann, kann es zu ihrem eigenen Arbeitsbereich hinzufügen; ihr jeweiliges ordin prüft es vorher.
workflow-share-folder = Repository-Ordner
workflow-share-folder-line = { $origin } — { $repository } › { $folder }
workflow-share-verb = Teilen…
workflow-share-asks = Das Teilen braucht zuerst Ihre Genehmigung.
workflow-share-sent = Zur Genehmigung gesendet.
workflow-share-no-folder = Dieser Arbeitsbereich verknüpft keinen Repository-Ordner für Workflows.
workflow-found-title = Workflows in verknüpften Repositorys
workflow-found-where = { $origin } — { $repository } › { $folder }
workflow-found-company = Geteilte Workflows
workflow-found-changed = Geändert von { $by } am { $date }
workflow-found-add = Hinzufügen…
workflow-found-none = Keine Workflow-Dateien in den verknüpften Repositorys.
draft-agent-title = Agentenentwurf: { $name }
draft-band-draft = Entwurf — nur Sie können ihn sehen
draft-band-waiting = Wartet auf Prüfung auf GitHub
draft-band-changes-asked = Änderungen angefordert
draft-band-approved-not-signed = Auf GitHub genehmigt — noch nicht signiert
draft-band-published = Veröffentlicht
draft-next = Weiter
draft-next-fix = { $count ->
    [one] 1 Prüfung beheben
   *[other] { $count } Prüfungen beheben
}
draft-next-rehearse = Durchspielen
draft-try = Hier ausprobieren — nur Sie
draft-publish = Veröffentlichen…
draft-checked-line = Feste Regeln, immer dieselbe Antwort. Kein Agent entscheidet diese.
draft-passed = { $count } bestanden
draft-tidied = ordin hat { $count } Dinge im Wortlaut bereinigt
draft-what-it-is = Was es ist
draft-will = Er wird
draft-wont = Er wird nicht
draft-needs = Er braucht
draft-tasks = Seine Aufgaben
draft-publish-to = Veröffentlichen in
draft-discard = Verwerfen
draft-discard-title = Den Entwurf „{ $name }“ verwerfen?
draft-discard-body = Der Entwurf und seine Durchspielergebnisse werden gelöscht. Nichts wurde veröffentlicht, daher ist niemand anderes betroffen.
draft-rehearsal-result = { $passed } von { $total } Situationen bestanden
draft-expectation-met = Bestanden
draft-expectation-not-met = Fehlgeschlagen
draft-reviewer-opinion = Einschätzung des prüfenden Agenten — von einem Modell, daher besteht oder scheitert damit nichts
draft-send-change = Die Änderung senden…
draft-part-title = Teilentwurf: { $name }
draft-part-used-by = Eine Änderung daran ändert nach der Veröffentlichung { $count } Agenten: { $names }
draft-part-how-to-write = Wie man es schreibt
draft-part-changes-what = Ändert das, was der Teil tut?
draft-part-correction = Nein, es ist eine Korrektur
draft-part-yes = Ja
repo-parts-title = Teile von { $name }
repo-parts-switch = Agenten-Repository:
repo-tab-parts = Teile
repo-tab-words = Wörter
repo-tab-layout = Aufbau
repo-tab-health = Zustand
repo-apm-note = { $name } ist im APM-Format, daher kann ordin Teile daraus zurückziehen, aber nicht ändern.
repo-parts-search = Teile durchsuchen
repo-show-in-use = In Verwendung
repo-show-not-for-new = Nicht für neue Agenten
repo-show-withdrawn = Zurückgezogen
repo-state-current = In Verwendung
repo-state-not-for-new = Nicht für neue Agenten
repo-state-withdrawn = Zurückgezogen
repo-state-not-offered = Lesbar, nicht angeboten
repo-read-it = Lesen
repo-ask-about-part = Ordin zu diesem Teil fragen
repo-used-by = Verwendet von
repo-history = Verlauf dieses Teils
repo-more = Mehr
repo-withdraw = Zurückziehen…
repo-new-part = Neuer Teil…
repo-health-checked = Geprüft { $time }, nach der letzten Aktualisierung.
repo-health-unused = Von keinem Agenten verwendet
repo-health-look-alike = Sehen sich ähnlich
repo-health-shared-identifier = Gleicher Name in zwei Repositorys
repo-health-broken-reference = Verwendet einen Teil, der nicht gefunden werden kann
repo-health-used-deprecated = Verwendet, obwohl nicht für neue Agenten
repo-health-used-withdrawn = Verwendet, obwohl zurückgezogen
repo-health-uncited-term = Wörter, die kein Teil verwendet
repo-health-journey-not-offered = Lebenszyklen nicht angeboten
repo-health-line = Zustand schlägt vor; er entscheidet nichts.
withdraw-title = { $name } zurückziehen
withdraw-used-by = Diese Agenten hören auf jedem Computer, der sie verwendet, auf, sobald dies veröffentlicht ist:
withdraw-reason = Warum wird es zurückgezogen?
withdraw-replace = Ersetzen durch
withdraw-verb = Zurückziehen…
handover-screen-title = Übergeben an Sie: { $title }
handover-screen-from = Von { $name }, { $time }
handover-screen-stage = Phase: { $stage }
handover-screen-arrived = { $done } von { $total } übergeben.
handover-drafted-by-ordin = Von Ordin entworfen
handover-line-instruction = Diese Zeile bittet einen Agenten, etwas zu tun. Agenten werden ihr nicht folgen.
handover-results = Was übergeben wird
handover-checked-by = Geprüft von ordin bei { $name }
handover-accept = Annehmen und starten
handover-accept-question = Dafür einen neuen Arbeitsbereich starten oder einen vorhandenen verwenden?
handover-accept-new = Neuer Arbeitsbereich
handover-return = An { $name } zurückgeben…
handover-return-why = Warum geben Sie es zurück?
handover-return-option = { $name } — { $stage } (Runde { $round })
handover-take-back = Zurücknehmen…
handover-take-back-title = Die Übergabe an { $name } zurücknehmen?
handover-take-back-verb = Zurücknehmen
handover-remind = { $name } erinnern…
handover-state-draft = Entwurf
handover-state-sent = Wartet auf { $name }
handover-state-seen = Von { $name } gesehen
handover-state-accepted = Von { $name } angenommen
handover-state-sent-back = Von { $name } zurückgegeben
handover-state-taken-back = Zurückgenommen
lifecycle-title = Lebenszyklus: { $name }
lifecycle-readable-note = Zeigt die Übergaben an Orten, die Sie lesen können.
lifecycle-handover-count = { $count ->
    [one] 1 Übergabe
   *[other] { $count } Übergaben
}
lifecycle-you-are-here = Sie sind hier
lifecycle-stage-agent = Agent: { $agent }
lifecycle-stage-hands-over = Übergibt: { $what }
lifecycle-none = Dieser Arbeitsbereich folgt keiner Phase eines Lebenszyklus.
import-title = Einen Agenten oder einen Teil importieren
import-what-ordin-reads = In ordin erstellte Agenten, APM-Pakete sowie Einrichtungen für Claude Code und GitHub Copilot.
import-what = Was bringen Sie mit?
import-agent = Einen Agenten
import-part = Einen Teil
import-part-kind = Um welche Art Teil handelt es sich?
import-which-repository = Für welches Agenten-Repository ist es?
import-choose-folder = Ordner auswählen…
import-verb = Importieren
installed-files-title = Woraus { $agent } besteht
installed-files-note = Nur lesbar. ordin hat diese aus dem Agenten geschrieben; um sie zu ändern, ändern Sie den Agenten.
installed-files-tree = Die Dateien von { $agent }
installed-files-choose = Wählen Sie eine Datei zum Lesen aus.
installed-files-open-all = Alle Ordner öffnen
installed-files-close-all = Alle Ordner schließen
installed-files-copy = Text kopieren
installed-files-copied = Kopiert
installed-files-cut = Nur der Anfang dieser Datei wird angezeigt.
installed-files-details = Details
installed-files-show = Die installierten Dateien anzeigen
installed-files-hide-tree = Dateien ausblenden
installed-files-show-tree = Dateien anzeigen
email-link-note = Ordin und die Agenten, die Sie erlauben, können diese Nachrichten lesen. Ohne Sie wird nichts gesendet.
email-list-empty = Hier noch keine Nachrichten.
email-cc = Kopie
email-hidden-text = Diese Nachricht enthält verborgenen Text, der nicht angezeigt wird.
email-cut = Nur der Anfang dieser Nachricht wird angezeigt.
email-discard-body = Der Entwurf wird von diesem Computer gelöscht. Nichts wurde gesendet.
email-sent = Gesendet. Er liegt in Ihrem Ordner Gesendet.
email-not-sure = Nicht sicher, ob dies gesendet wurde. Es liegt nicht in Ihrem Ordner Gesendet, könnte aber trotzdem verschickt worden sein. Prüfen Sie in Ihrem Mailprogramm.
part-page-from = Von: { $name }
part-page-from-ordin = Von: ordin
part-page-details = Details
part-page-used-by = Verwendet von

# Teamwissen: übernehmen, beschreiben und die Abrufprüfung (ScreensModule.md, ADR-110-Tabelle)
team-item-elsewhere = { $file } ist bereits aus einem anderen Ordner hier, daher wurde es nicht erneut übernommen.
team-description-not-taken = Eine Ordnerbeschreibung wurde nicht verwendet: Sie liest sich wie eine Anweisung oder enthält womöglich persönliche Daten.
team-describe = Diesen Ordner beschreiben…
team-describe-help = Eine kurze Beschreibung hilft Personen und Agenten zu verstehen, was dieser Ordner enthält. Sie wird beim nächsten Teilen übermittelt.
team-adopt = In { $folder } übernehmen…
team-adopt-title = In { $folder } übernehmen
team-adopt-from = Aus { $folder }, geteilt von { $name }
team-adopt-help = Sie können zuerst den Text ändern, etwa um daraus eine Regel für alle zu machen. Er wird beim nächsten Teilen übermittelt.
team-adopt-verb = Übernehmen
team-adopted = Übernommen. Er wird beim nächsten Teilen übermittelt.
team-adopt-again = Erneut übernehmen
team-keep-as-is = So lassen, wie es ist
team-check-recall = Prüfen, wie gut ordin dieses Wissen findet
team-busy-checking-recall = Wird geprüft, wie gut ordin dieses Wissen findet…
team-recall-result = { $folder }: findet { $percent } % der erwarteten Fakten unter seinen ersten 5 Antworten, bei { $checks } Fragen
team-recall-no-checks = Noch kein Ordner hat Fragen zur Prüfung.

# Teilarten in einfachen Worten (IDs aus AgentModel.md; der Text wurde hier aus den eigenen Worten jeder ID gewählt)
part-kind-ability = Fähigkeit
part-kind-agent = Agent
part-kind-code-workflow = Code-Workflow
part-kind-group-of-abilities = Gruppe von Fähigkeiten
part-kind-hand-over = Übergabe
part-kind-language = Sprache
part-kind-lifecycle = Lebenszyklus
part-kind-memory-rules = Gedächtnisregeln
part-kind-not-offered = Nicht angeboten
part-kind-reference-material = Nachschlagematerial
part-kind-rehearsal-checks = Durchspielprüfungen
part-kind-result-must-hold = Ergebnis muss gelten
part-kind-role = Rolle
part-kind-rule = Regel
part-kind-task = Aufgabe
part-kind-tool = Werkzeug
part-kind-way-of-working = Arbeitsweise
part-kind-words = Wörter
part-kind-working-mode = Arbeitsmodus
part-kind-working-practice = Arbeitspraxis
part-kind-writing-guide = Schreibleitfaden
part-kind-writing-style = Schreibstil

## Fakten als Ding, Wort und Wert; Wörter; Konflikte; was Ordin gelesen hat; das Gedächtnisdiagramm
## (ScreensModule.md SM-SF-13 bis SM-SF-24).
memory-value-yes = ja
memory-value-no = nein
memory-older-note = Älterer Vermerk
memory-older-note-help = Vor der Zeit gespeichert, als Ordin jeden Fakt als Ding, Art von Fakt und Wert schrieb. Ordin verwendet ihn weiterhin.
# Gruppierung, Suche, Filter und Themen (ScreensModule.md SM-SF-27; im Januar 2026 geändert (Entscheidung des Nutzers; im Januar 2026 vom Nutzer genehmigt)).
memory-group-by = Gruppieren nach
memory-group-by-thing = Ding
memory-group-by-kind = Art von Fakt
memory-group-by-source = Quelle
memory-group-by-added-by = Hinzugefügt von
memory-group-by-topic = Thema
memory-group-title = { $name } ({ $count })
memory-group-no-thing = Nicht zu einem Ding gehörig
memory-group-no-topic = Kein Thema
memory-group-show-more = { $count } weitere anzeigen
memory-groups-show-more = Weitere Gruppen anzeigen
memory-added-by-you = Sie
memory-added-by-ordin = Ordin
memory-added-by-team = Ihr Team
memory-added-by-an-agent = Ein Agent
memory-facts-search = Fakten durchsuchen
memory-facts-search-loaded = Es werden die bisher geladenen { $count } Fakten durchsucht. Laden Sie weitere Fakten, um weiter zu suchen.
memory-facts-none-match = Keine Fakten passen.
memory-facts-load-more = Weitere Fakten laden
memory-filters = Nur anzeigen
memory-filter-conflicts = Hat Konflikte
memory-filter-out-of-date = Veraltet
memory-filter-older = Ältere Vermerke
memory-filter-workspace = Dieser Arbeitsbereich
memory-filter-everywhere = Überall
memory-filter-topic = Thema
memory-filter-topic-all = Alle Themen
memory-topic = Thema: { $topic }
memory-topic-none = Noch kein Thema
memory-topic-change = Thema ändern…
memory-topic-title = Thema von { $thing }
memory-topic-help = Eine kurze, einfache Bezeichnung, etwa Strategie, Personen, Finanzierung oder Lieferanten.
memory-topic-new = Ein neues Thema
memory-topic-clear = Kein Thema
memory-topic-save = Speichern
memory-topic-saved = Thema gespeichert.
memory-conflicts-with = Steht im Konflikt mit:
memory-keep-this = Diesen behalten
memory-keep-this-title = Diesen Fakt behalten?
memory-keep-this-body = Ordin wird „{ $other }“ nicht mehr verwenden. Sie können es weiterhin im Verlauf dieses Fakts sehen.
memory-keep-this-verb = Diesen behalten
memory-keep-this-done = Behalten. Ordin verwendet den anderen Fakt nicht mehr.
memory-correct-value-label = Neuer Wert für „{ $word }“
memory-correct-date-hint = Ein Jahr, ein Monat (2026-04) oder ein Tag (2026-04-15)
memory-tab-words = Arten von Fakten
memory-words-intro = Jede davon ist eine Art von Fakt, die Ordin speichern kann, etwa Preis, Lieferungen oder arbeitet für, wie in „Kestrel · liefert · Verpackung“. Ordin und Ihre Agenten fügen eine neue Art hinzu, wenn keine passt.
memory-word-object-thing = verweist auf ein Ding
memory-word-object-text = verweist auf Text
memory-word-object-number = verweist auf eine Zahl
memory-word-object-money = verweist auf einen Geldbetrag
memory-word-object-date = verweist auf ein Datum
memory-word-object-yes-no = verweist auf Ja oder Nein
memory-word-one = jeweils nur einer
memory-word-several = können mehrere sein
memory-word-by-seed = Eingebaut
memory-word-by-ordin = Von Ordin hinzugefügt
memory-word-by-agent = Von { $agent } hinzugefügt
memory-word-by-an-agent = Von einem Agenten hinzugefügt
memory-word-by-hosted-agent = Vom Agenten Ihrer Organisation hinzugefügt
memory-word-by-team = Von Ihrem Team
memory-word-by-you = Von Ihnen hinzugefügt
memory-word-count = { $count ->
    [one] Von 1 Fakt verwendet
   *[other] Von { $count } Fakten verwendet
}
memory-word-rename = Umbenennen
memory-word-renamed = Umbenannt. Fakten dieser Art zeigen den neuen Namen.
memory-word-merge = Zusammenführen in…
memory-word-merge-title = In eine andere Art von Fakt zusammenführen
memory-word-merge-body = { $count ->
    [one] Der eine Fakt dieser Art wird zur gewählten Art.
   *[other] Die { $count } Fakten dieser Art werden zur gewählten Art.
}
memory-word-merge-verb = Zusammenführen
# SM-SF-26 (im Januar 2026 geändert (Entscheidung des Nutzers)): unter einem Wort, dessen Bezeichnung eine Art von Vermerk benennt.
memory-word-not-a-kind = Keine Art von Fakt. Verwenden Sie „Zusammenführen in…“, um diese Fakten in eine bessere Art zu verschieben.
# SM-STN-5 (Plan 13, Phase 13): unter einem Wort, dessen Bezeichnung eine ausgesprochene Haltung benennt.
memory-word-a-stance = Eine ausgesprochene Haltung, keine Art von Fakt. Verwenden Sie „Zusammenführen in…“, um diese Fakten in eine bessere Art zu verschieben.
# SM-STN-4 (Plan 13, Phase 13): der Abschnitt Haltungen unter Arten von Fakten.
memory-stances-title = Haltungen
memory-stances-alike = „{ $a }“ und „{ $b }“ ähneln sich. Zusammenführen?
memory-stances-merge = Zusammenführen
memory-stances-not-alike = Nicht ähnlich
memory-stances-merged = Haltungen zusammengeführt.
memory-word-merged = { $count ->
    [one] Zusammengeführt. 1 Fakt ist jetzt von der anderen Art.
   *[other] Zusammengeführt. { $count } Fakten sind jetzt von der anderen Art.
}
memory-read-title = Was Ordin gelesen hat
memory-read-version = Ab Version { $version }
memory-read-empty = Ordin hat diese Seite noch nicht gelesen.
memory-summaries-title = Was Ordin zusammengefasst hat
memory-diagram-show = Als Diagramm anzeigen
memory-diagram-title = Diagramm dessen, was Ordin sich merkt
memory-diagram-intro = Jedes Kästchen ist etwas, das Ordin kennt. Jeder Pfeil ist ein Fakt, der zwei davon verbindet. Drücken Sie einen Pfeil, um zu sehen, woher Ordin es erfahren hat.
memory-diagram-left-out = { $shown } von { $total } Dingen werden angezeigt — suchen Sie, um auf eines zu zentrieren
memory-diagram-conflicts = { $word } (Konflikte)
memory-diagram-facts-title = Fakten über { $thing }
memory-diagram-centred = Zentriert auf { $thing }
memory-diagram-things-title = Dinge im Diagramm
memory-diagram-open-thing = { $thing } öffnen
memory-diagram-back = Zurück zur Liste
memory-diagram-fit = Einpassen
memory-thing-links-title = Verknüpfungen
workflow-export-all = Alle Workflows exportieren…
workflow-export-all-done = { $count ->
    [one] 1 Workflow nach { $folder } exportiert.
   *[other] { $count } Workflows nach { $folder } exportiert.
}
workflow-remove-all = Alle Workflows entfernen…
workflow-remove-all-title = { $count ->
    [one] Den 1 Workflow aus diesem Arbeitsbereich entfernen?
   *[other] Alle { $count } Workflows aus diesem Arbeitsbereich entfernen?
}
workflow-remove-all-body = Ihre Versionen und letzten Läufe werden ebenfalls entfernt. Geteilte Workflows bleiben in ihren Repositorys.
workflow-remove-all-confirm = Alle entfernen
workflow-remove-all-left = { $left ->
    [one] 1 Workflow wurde nicht entfernt.
   *[other] { $left } Workflows wurden nicht entfernt.
}
memory-diagram-fact-title = Der Fakt, den Sie gedrückt haben
memory-diagram-fact-close = Schließen
memory-diagram-retry = Erneut versuchen
memory-diagram-select-hint = Drücken Sie ein Kästchen oder einen Pfeil im Diagramm, um dessen Fakten hier zu sehen.
memory-diagram-not-drawn = Das Diagramm konnte nicht gezeichnet werden. Die Listen zeigen dieselben Fakten.
memory-fact-more = Details
memory-fact-less = Details ausblenden
memory-fact-conflict-mark = Steht im Konflikt mit einem anderen Fakt
## Die 26 Startwörter (MemoryService.md, das Startvokabular), angezeigt, solange ein Ort sie nicht umbenannt hat.
memory-term-works-for = arbeitet für
memory-term-works-for-meaning = Eine Organisation, für die das Subjekt arbeitet.
memory-term-member-of = Mitglied von
memory-term-member-of-meaning = Eine Gruppe oder Organisation, zu der das Subjekt gehört.
memory-term-owns = besitzt
memory-term-owns-meaning = Etwas, das dem Subjekt gehört.
memory-term-location = befindet sich in
memory-term-location-meaning = Ein Ort, an dem sich das Subjekt befindet oder an dem etwas geschieht.
memory-term-author = geschrieben von
memory-term-author-meaning = Die Person oder Organisation, die das Subjekt geschrieben hat.
memory-term-start-date = beginnt am
memory-term-start-date-meaning = Das Datum, an dem das Subjekt beginnt oder begonnen hat.
memory-term-end-date = endet am
memory-term-end-date-meaning = Das Datum, an dem das Subjekt endet oder geendet hat.
memory-term-price = Preis
memory-term-price-meaning = Was das Subjekt kostet.
memory-term-amount = Betrag
memory-term-amount-meaning = Ein Geldbetrag, für den das Subjekt ist, etwa eine Förderung oder eine Zahlung.
memory-term-number-of-employees = Anzahl der Beschäftigten
memory-term-number-of-employees-meaning = Wie viele Menschen das Subjekt beschäftigt.
memory-term-job-title = Berufsbezeichnung
memory-term-job-title-meaning = Die Berufsbezeichnung des Subjekts.
memory-term-parent-organization = Teil der Organisation
memory-term-parent-organization-meaning = Die größere Organisation, zu der das Subjekt gehört.
memory-term-sub-organization = umfasst Organisation
memory-term-sub-organization-meaning = Eine Organisation, die Teil des Subjekts ist.
memory-term-is-part-of = Teil von
memory-term-is-part-of-meaning = Etwas, dessen Teil das Subjekt ist.
memory-term-has-part = hat Teil
memory-term-has-part-meaning = Etwas, das Teil des Subjekts ist.
memory-term-about = handelt von
memory-term-about-meaning = Wovon das Subjekt, etwa ein Dokument, handelt.
memory-term-founding-date = gegründet am
memory-term-founding-date-meaning = Das Datum, an dem das Subjekt gegründet wurde.
memory-term-founder = gegründet von
memory-term-founder-meaning = Eine Person oder Organisation, die das Subjekt gegründet hat.
memory-term-employee = beschäftigt
memory-term-employee-meaning = Eine Person, die das Subjekt beschäftigt.
memory-term-member = hat Mitglied
memory-term-member-meaning = Eine Person oder Organisation, die zum Subjekt gehört.
memory-term-url = Webadresse
memory-term-url-meaning = Die Webadresse des Subjekts.
memory-term-legal-name = Rechtlicher Name
memory-term-legal-name-meaning = Der eingetragene Name des Subjekts.
memory-term-knows-about = kennt sich aus mit
memory-term-knows-about-meaning = Ein Thema, das das Subjekt kennt.
memory-term-manufacturer = hergestellt von
memory-term-manufacturer-meaning = Die Organisation, die das Subjekt herstellt.
memory-term-brand = Marke
memory-term-brand-meaning = Eine Marke, die das Subjekt trägt.
memory-term-prefers = bevorzugt
memory-term-prefers-meaning = Etwas, das das Subjekt, meist die Person, bevorzugt.

## „Veröffentlichen in…“ im Menü eines Dokuments (im Januar 2026 geändert; Entscheidung des Nutzers; SM-PUB-1, SM-PUB-2)

doc-menu-open = Öffnen
publish-to = Veröffentlichen in…
publish-to-destination = { $destination }…
publish-to-title = { $name } in { $destination } veröffentlichen
publish-to-body = Wählen Sie, wohin es in { $destination } kommt. Sie genehmigen es, bevor etwas veröffentlicht wird.
publish-to-find = Den Ort in { $destination } finden, unter dem veröffentlicht wird
publish-to-nothing = In { $destination } passt nichts dazu.
publish-to-choose = Wählen Sie zuerst einen Ort in { $destination }.
publish-to-verb = Veröffentlichen
publish-to-sent = { $name } wartet unter „Benötigt Sie“ auf Ihre Genehmigung, bevor es veröffentlicht wird.

## Die Übersicht der Dokumente (im Januar 2026 geändert; Entscheidung des Nutzers; SM-DS-4 bis SM-DS-6)

documents-recent-heading = Zuletzt geändert
documents-search-label = Dokumente dieses Arbeitsbereichs durchsuchen
documents-search-none = Kein Dokument passt dazu.
documents-recent-none = Noch keine Dokumente geändert.
documents-row-changed = { $place } · geändert { $date }
documents-row-changed-by = { $place } · geändert { $date } von { $who }

## Die Seite eines Agenten (im Januar 2026 geändert; Entscheidung des Nutzers; SM-AG-6 bis SM-AG-8)

agents-choose-in-tree = Wählen Sie unter Agenten in der Seitenleiste einen Agenten, um zu sehen, was er tut.
agent-page-what = Was er tut
agent-page-comes-with = Kommt mit: { $names }
agent-page-tasks = Letzte Aufgaben
agent-page-no-tasks = In diesem Arbeitsbereich hat er noch keine Aufgaben erledigt.
agent-page-task-line = { $date } · { $state }
agent-page-choices = Seine Entscheidungen
agent-page-no-choices = Er hat nichts zu entscheiden.
agent-page-choice-line = { $kind }: { $label }
agent-page-choice-fixed = { $kind }: { $label } (von seinem Ersteller festgelegt)
agent-page-unknown = Dieser Agent ist nicht mehr in diesem Arbeitsbereich.

## Die Interviews des Agenten-Baukastens (geändert am 2026-12-16; Entscheidung des Nutzers vom 2026-12-16; SM-AG-9, SM-AG-10)
# spec: ordin-desktop/components/ScreensModule#SM-AG-9
agent-page-interviews = Interviews
agent-page-no-interviews = Noch keine Interviews.
agent-page-interview-line = { $title } · { $status } · { $date }
agent-page-interview-interviewing = läuft
agent-page-interview-complete = abgeschlossen
agent-page-interview-stopped = angehalten
# spec: ordin-desktop/components/ScreensModule#SM-AB-15
agent-page-interview-ready = Bereit zum Hinzufügen
agent-page-interview-latest = Letzter Lauf: { $status }
agent-page-runs = Läufe
agent-page-run-line = { $date } · { $id } · { $operation } · { $status }
agent-page-run-open = Öffnen
agent-page-runs-show-all = Alle { $count } anzeigen
agent-page-runs-show-fewer = Weniger anzeigen
agent-page-other-runs = Weitere Läufe
agent-page-interview-section-empty = Noch nichts.
agent-page-interview-section-identity = Identität
agent-page-interview-section-responsibilities = Aufgaben
agent-page-interview-section-triggers-and-inputs = Auslöser und Eingaben
agent-page-interview-section-outputs = Ergebnisse
agent-page-interview-section-decisions = Entscheidungen
agent-page-interview-section-tools-and-systems = Werkzeuge und Systeme
agent-page-interview-section-hand-offs = Übergaben
agent-page-interview-section-rhythm = Rhythmus
agent-page-interview-section-success-measures = Erfolgskriterien
agent-page-interview-section-common-failures = Häufige Fehler
agent-page-interview-section-vocabulary = Vokabular
agent-page-interview-section-voice = Stimme
agent-page-interview-section-check-commands = Prüfbefehle
agent-page-interview-section-done-check = Fertig-Prüfung
agent-page-interview-section-references = Referenzen
agent-page-interview-section-templates = Vorlagen
# spec: ordin-desktop/components/ScreensModule#SM-AG-10
agent-page-interview-save = Als Datei speichern
agent-page-interview-saved = Gespeichert.

## Dashboards (im Januar 2026 geändert; Entscheidung des Nutzers; SM-DB-1 bis SM-DB-4)

dashboard-keep = Als Dashboard behalten…
dashboard-keep-title = { $title } als Dashboard behalten
dashboard-keep-body = Es erscheint in diesem Arbeitsbereich unter Dashboards. Aktualisieren erstellt es aus denselben Dokumenten neu.
dashboard-keep-name = Name
dashboard-keep-verb = Behalten
dashboard-kept = { $name } steht jetzt unter Dashboards.
dashboard-keep-not-found = Ordin kann nicht mehr finden, woher dieser Bericht stammt, daher kann er nicht behalten werden.
dashboard-keep-from-crew = Dieser Bericht stammt von einer Crew. Behalten Sie ihn stattdessen über den Workflow der Crew.
dashboard-keep-name-needed = Geben Sie dem Dashboard einen Namen mit bis zu 80 Zeichen.
dashboard-refresh = Aktualisieren
dashboard-refresh-started = { $name } wird neu erstellt. Er wird hier angezeigt, wenn er fertig ist.
dashboard-kept-on = Behalten am { $date }
dashboard-as-of = Stand { $time }
# spec: ordin-desktop/components/ScreensModule#SM-TW-SY-9
dashboard-refreshed-by = Aktualisiert von { $name }, Stand { $time }
dashboard-none-yet = Für dieses Dashboard wurde noch kein Bericht erstellt.
dashboard-gone = Dieses Dashboard ist nicht mehr in diesem Arbeitsbereich.

## Das Menü eines Dashboards: Aktualisieren, Exportieren und Entfernen (im Januar 2026 geändert; Entscheidung des Nutzers;
## im Januar 2026 vom Nutzer genehmigt; SM-DB-5 bis SM-DB-8)

dashboard-export = Exportieren
dashboard-export-pdf = PDF…
dashboard-export-pptx = PowerPoint…
dashboard-export-xlsx = Excel…
dashboard-export-docx = Word…
dashboard-add-to-presentation = An eine vorhandene PowerPoint anhängen…
dashboard-exported = { $name } wurde gespeichert.
dashboard-added-to-presentation = { $name } wurde ans Ende der Präsentation angehängt.
dashboard-added-as-copy = Die Präsentation war geöffnet oder konnte nicht geändert werden, daher wurde stattdessen eine Kopie mit { $name } gespeichert.
dashboard-remove = Entfernen…
dashboard-remove-title = { $name } entfernen?
dashboard-remove-body = Es verschwindet aus den Dashboards in diesem Arbeitsbereich. Die Berichte, die es zeigte, werden nicht gelöscht.
dashboard-remove-verb = Entfernen
dashboard-removed = { $name } wurde entfernt.
# Wörter in einer gespeicherten Dashboard-Datei und der Titel des Dateiauswahldialogs (OrdinDesktop.md DSK-DBX-1, DSK-DBX-2).
dashboard-export-figure = Kennzahl
dashboard-export-value = Wert
dashboard-export-unit = Einheit
dashboard-export-pick-presentation = Eine PowerPoint-Präsentation auswählen
dashboard-export-copy-name = { $presentation } mit { $dashboard }

## Diesen Ordner automatisch veröffentlichen… im Menü eines Ordners (im Januar 2026 geändert; Entscheidung des Nutzers; SM-FP-1)

publish-folder = Diesen Ordner automatisch veröffentlichen…
publish-folder-title = { $name } automatisch in Confluence veröffentlichen
publish-folder-body = Wählen Sie die Confluence-Seite, unter der er erscheint. Sie genehmigen die Verknüpfung zuerst. Danach werden Ihre eigenen Änderungen hier automatisch veröffentlicht; Änderungen von Ordin warten immer auf Ihre Genehmigung.
publish-folder-sent = Die Veröffentlichung von { $name } wartet auf Ihre Genehmigung.
# Der Dateidialog von minutes.import (OrdinDesktop.md DSK-MIN-2).
minutes-import-title = Ein Besprechungsprotokoll oder eine Aufnahme auswählen
minutes-import-filter = Protokolle und Aufnahmen
# SM-FE-1 bis SM-FE-3 (Änderung 2026-02-12; vom Nutzer genehmigt): alles vergessen, für einen Arbeitsbereich oder alle Arbeitsbereiche.
memory-forget-workspace = Alles in diesem Arbeitsbereich vergessen…
forget-everything-title-workspace = Alles in { $name } vergessen?
forget-everything-title-all = Alles in allen Arbeitsbereichen vergessen?
forget-everything-nothing = Ordin merkt sich hier noch nichts.
forget-everything-body = Ordin vergisst { $facts ->
    [one] den einen Fakt
   *[other] alle { $facts } Fakten
 }, die es sich merkt.
forget-everything-to-check = { $count ->
    [one] Der Fakt, der auf Ihre Prüfung wartet, wird ebenfalls vergessen.
   *[other] Die { $count } Fakten, die auf Ihre Prüfung warten, werden ebenfalls vergessen.
 }
forget-everything-everywhere = { $count ->
    [one] Dazu gehört 1 Fakt, den Sie für alle Arbeitsbereiche gemerkt haben; er verlässt auch Ihre anderen Arbeitsbereiche.
   *[other] Dazu gehören { $count } Fakten, die Sie für alle Arbeitsbereiche gemerkt haben; sie verlassen auch Ihre anderen Arbeitsbereiche.
 }
forget-everything-keeps = Wissensseiten, Linkwörter und Ihre Gedächtniseinstellungen bleiben erhalten. Ordin liest die Seiten direkt danach neu. Dies kann nicht rückgängig gemacht werden.
forget-everything-type-name = Zur Bestätigung { $name } eingeben
forget-everything-type-all = Zur Bestätigung „{ $phrase }“ eingeben
forget-everything-all-phrase = alle Arbeitsbereiche
forget-everything-confirm = Alles vergessen
forget-everything-done = { $facts ->
    [one] 1 Fakt vergessen.
   *[other] { $facts } Fakten vergessen.
 }

# SM-WF-16: eine Seite, und „Ausführen“ führt aus.
workflow-run-now = Ausführen
workflow-version-of = Version { $version }
workflow-run-needs-input = Füllen Sie zuerst „{ $label }“ aus.
workflow-what-happens = Was passiert, wenn Sie ihn ausführen
workflow-happens-agents = { $agents ->
    [one] Ein Agent arbeitet
    *[other] { $agents } Agenten arbeiten
   } durch { $steps ->
    [one] einen Schritt
    *[other] { $steps } Schritte
   }: { $names }.
workflow-happens-together = Die Schritte { $steps } laufen gleichzeitig.
workflow-happens-limits = Hält nach { $minutes } Minuten oder { $rounds } Runden an.
workflow-happens-asks = Fragt Sie vor Schritt { $steps }.
workflow-happens-estimate = { $band } — etwa { $percent } % einer typischen Tagesnutzung.
workflow-input-required = erforderlich
workflow-limits-summary = Grenzen · { $band }
workflow-limits-summary-plain = Grenzen
workflow-limit-minutes = Nach { $minutes } Minuten anhalten
workflow-limit-rounds = Nach { $rounds } Runden anhalten — eine Runde ist ein Schritt eines Agenten
workflow-limit-failures = Mich fragen, wenn derselbe Agent { $count } Mal fehlschlägt
workflow-limit-lower = Senken
workflow-limit-raise = Erhöhen
workflow-limit-at-maximum = Das ist die höchstmögliche Grenze.
workflow-estimate-basis = Basierend auf { $steps } gespeicherten Schritten und { $checks } Prüfungen durch Ordin.
workflow-estimate-details = Details
workflow-history-summary = Verlauf · { $versions ->
    [one] 1 Version
    *[other] { $versions } Versionen
   }
workflow-started = Gestartet. Sein Fortschritt wird angezeigt.

## A team workspace stays in step by itself (ScreensModule.md SM-TW-SY-1 to SM-TW-SY-8, ADR-141)
team-sync-now = Jetzt mit dem Team abgleichen
team-sync-in-step = Mit Ihrem Team abgeglichen { $ago }
team-sync-in-step-never = Noch nicht mit Ihrem Team abgeglichen
team-sync-syncing = Wird abgeglichen…
team-sync-waiting-network = Warten auf das Netzwerk
team-sync-paused = Angehalten
team-sync-push-refused = Sie können dem Repository dieses Teams keine Änderungen hinzufügen. Bitten Sie die verantwortliche Person, Ihnen Änderungen zu erlauben.
team-docs-folder-joined = { $name } gehört jetzt zum Arbeitsbereich des Teams.
team-docs-folder-left-here = { $count ->
        [one] Eine Datei ist auf diesem Computer geblieben.
       *[other] { $count } Dateien sind auf diesem Computer geblieben.
    }
team-docs-folder-dismiss = Ausblenden
team-sync-read-only = Sie können diesen Arbeitsbereich lesen; Ihre Änderungen bleiben auf diesem Computer
team-sync-needs-approval = Der Abgleich mit dem Team ist aus.
team-sync-keep-in-step = Abgleich einschalten
team-sync-sign-in = Melden Sie sich erneut an, um mit Ihrem Team abzugleichen
team-sync-pause = Abgleich anhalten
team-sync-resume = Abgleich fortsetzen
team-ws-copy-folder = { $folder } für Ihr Team kopieren
team-ws-copy-folder-size = { $files } Dateien, { $size }
team-ws-copy-folder-too-large = { $folder } ist größer als 500 MB und bleibt deshalb auf diesem Computer.
team-ws-copy-folder-some-stay = { $count } Dateien sind größer als 50 MB und bleiben auf diesem Computer.
team-ws-folder-offer = { $folder } liegt nur auf diesem Computer. Für Ihr Team kopieren?
team-ws-folder-copy = In den Teamordner kopieren
team-ws-folder-keep = Auf diesem Computer behalten
team-ws-register-offer = Ihr Team teilt hier ein Architekturregister: { $name }.
team-ws-register-instead = Dieser Arbeitsbereich verwendet { $now }. Stattdessen wird { $name } verwendet. { $now } bleibt in den Einstellungen.
team-ws-register-use = Verwenden
team-ws-register-not-now = Nicht jetzt
team-ws-problem-document-too-large = { $file } ist zu groß zum Teilen; es bleibt auf diesem Computer.
team-ws-problem-workflow-not-taken = Der Workflow { $name } konnte nicht hierher übernommen werden; er ist auf diesem Computer unverändert.
team-ws-change-page-changed = hat die Seite geändert
team-ws-change-workflow-changed = hat den Workflow geändert
team-ws-change-workflow-removed = hat den Workflow entfernt
team-ws-change-document-changed = hat das Dokument geändert
team-ws-change-document-removed = hat das Dokument entfernt
team-ws-change-dashboard-changed = hat das Dashboard geändert
team-ws-change-dashboard-removed = hat das Dashboard entfernt
team-ws-change-minutes-changed = hat das Protokoll geändert
team-ws-change-minutes-removed = hat das Protokoll entfernt
team-ws-change-principles-changed = hat die Grundsätze und Grenzen geändert
team-ws-change-register-changed = hat geändert, welches Architekturregister der Arbeitsbereich verwendet

# SM-AU-2, SM-AU-3, SM-AU-4, SM-AU-12, SM-AU-14 (amendments 2026-02-26 and 2026-12-13; Approved by the user).
tree-principles = Grundsätze…
principles-title = Grundsätze — { $workspace }
principles-about = Was Ordin bevorzugen soll, wenn es in diesem Arbeitsbereich für Sie entscheidet.
principles-about-register = Regeln für Ihre Systeme stehen unter „Architekturgrundsätze“.
principles-switch = Ordin anhand dieser Grundsätze entscheiden lassen
principles-switch-guidelines = Ohne Grundsätze nutzt Ordin seine eingebauten Richtlinien.
principles-team-shared = Ihr Team teilt diese Grundsätze und Grenzen. Ob Ordin für Sie entscheidet, bleibt Ihre eigene Wahl.
principles-list = Grundsätze
principles-list-hint = Was Ordin bevorzugen soll, das Wichtigste zuerst.
boundaries-list = Grenzen
boundaries-list-hint = Was Ordin nie wählen darf.
principles-add = Grundsatz hinzufügen
boundaries-add = Grenze hinzufügen
principles-move-up = Nach oben
principles-move-down = Nach unten
principles-remove = Entfernen
principles-save = Speichern
principles-leave = Änderungen an den Grundsätzen speichern?
principles-discard = Verwerfen
principles-cancel = Abbrechen

# LeanIX-Berechtigung eines Agenten (SM-LX-2).
agent-leanix-access = LeanIX-Zugriff…
agent-leanix-access-title = LeanIX-Zugriff für { $agent }
agent-leanix-access-save = Speichern
agent-leanix-none = Kein Zugriff
agent-leanix-choice-read = LeanIX lesen
agent-leanix-choice-read-and-change = LeanIX lesen und Änderungen anfragen
agent-leanix-read = LeanIX: lesen
agent-leanix-read-and-change = LeanIX: lesen und Änderungen anfragen
