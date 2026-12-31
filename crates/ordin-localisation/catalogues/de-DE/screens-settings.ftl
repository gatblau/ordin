# Wörter von Start, Suche oder Gehe zu…, Einstellungen (jeder Abschnitt), Diagnose und Frühere Gespräche
# (ScreensModule.md: Einträge des Nachrichtenkatalogs; die Änderungen ADR-102, -106, -108, -109, -112/113, -114 und -115;
# die Gruppe Aktionen der Änderung vom Januar 2026). Jede ID ist nur hier definiert. Die eigenen Wörter der Shell stehen
# in screens.ftl. `{ $coordinator }` wird aus der Marke eingesetzt.

# ---- Start --------------------------------------------------------------------------------------------
home-waiting = Wartet auf Sie
home-running = Läuft gerade
home-since = Seit Sie zuletzt nachgesehen haben
home-all-workspaces = Alle Arbeitsbereiche
home-nothing-running = Im Moment läuft nichts
home-show-progress = Fortschritt anzeigen
home-open-handover-link = Übergabelink öffnen…
home-open-handover-link-hint = Fügen Sie den Link aus der Slack-Nachricht oder der E-Mail ein.
home-handover-link-following = ordin folgt jetzt { $place }; die Übergabe erscheint, sobald sie lesbar ist.

# ---- Suchen oder wechseln zu… --------------------------------------------------------------------------
search-go-to = Wechseln zu
search-found = Gefunden in Seiten und Dokumenten
search-actions = Aktionen
search-footer = ↑↓ zum Wechseln · Eingabe zum Öffnen · Esc zum Schließen
search-other-workspace = Um das hier zu verwenden, fügen Sie es diesem Arbeitsbereich hinzu.
search-action-home = Start
search-action-new-workspace = Neuer Arbeitsbereich
search-action-add-documents = Dokumente hinzufügen
search-action-summarise = Zusammenfassen
search-action-clear = Leeren
search-action-earlier-conversations = Frühere Gespräche
search-action-settings = Einstellungen

# ---- Einstellungen: Abschnittsnamen -------------------------------------------------------------------
settings-section-sign-ins = Anmeldungen
settings-section-agent-repositories = Agent-Repositories
settings-section-email = E-Mail
settings-section-telegram = Telegram
settings-section-slack = Slack
settings-section-jira = Jira
settings-section-servers = Server
settings-section-dictation = Diktat
settings-section-how-ordin-talks = Wie { $coordinator } mit Ihnen spricht
settings-section-language = Sprache
settings-section-using-your-plan = Nutzung Ihres Plans
settings-section-notifications = Benachrichtigungen
settings-section-history = Verlauf
settings-section-display = Anzeige
settings-section-code = Code
settings-section-what-ordin-remembers = Gedächtnis
settings-section-knowledge-agents = Wissensagenten
settings-section-diagnostics = Diagnose
settings-section-about = Updates

# ---- Einstellungen: Verlauf und Anzeige -------------------------------------------------------------------
settings-history-line = Gespräche und Verlauf { $days } Tage lang aufbewahren
settings-history-invalid = Geben Sie eine ganze Zahl von Tagen ein, 1 oder mehr.
settings-history-only-way = Nur so werden frühere Gespräche entfernt. Eine noch wartende Freigabe und laufende Arbeit werden nie entfernt.
settings-appearance = Darstellung: Wie dieser Computer / Hell / Dunkel

# ---- Einstellungen: Anmeldungen ------------------------------------------------------------------------
signin-gitlab-paste-token = Ein GitLab-Zugriffstoken einfügen
signin-import-certificate = Zertifikat importieren…

# ---- Einstellungen: Slack ---------------------------------------------------------------------------
settings-slack-fixed = Jeder Beitrag wird Ihnen angezeigt, bevor er gesendet wird, sofern Sie dafür keine Regel festgelegt haben.
settings-slack-signed-in = Angemeldet bei { $workspace } als { $name }.
settings-slack-sign-in = Bei Slack anmelden…
settings-slack-own-app = Eigene Slack-App verbinden…
settings-slack-own-app-steps = Erstellen Sie in Ihrem Slack-Arbeitsbereich anhand dieser Beschreibung eine App und fügen Sie hier deren Client-ID ein.
settings-slack-not-approved = Ihr Slack-Arbeitsbereich benötigt einen Administrator, der Apps freigibt, daher kann ordin keine Verbindung herstellen. Übergaben laufen weiterhin per E-Mail.
settings-slack-rules = Ohne Nachfrage gesendet
settings-slack-rule-line = { $kind } in #{ $channel } · bis zu { $cap } pro Tag · { $state }
settings-slack-rule-off = Ausschalten
settings-slack-rules-off-by-company = Ihre gemeinsamen Einstellungen verlangen, dass jeder Slack-Beitrag Ihnen zuerst angezeigt wird.
settings-slack-more-permissions = Damit ordin Ihnen eine Slack-Nachricht senden und Personen anhand ihrer E-Mail-Adresse finden kann, benötigt es zwei weitere Slack-Berechtigungen.

# ---- Einstellungen: Jira ----------------------------------------------------------------------------------
settings-jira-intro = Verbinden Sie Jira, damit ordin die Vorgänge lesen kann, die Sie verknüpfen, und Arbeit darüber übergeben kann. ordin schreibt nur dann in Jira, wenn Sie eine Übergabe freigeben.
settings-jira-site = Ihre Jira-Site, zum Beispiel acme.atlassian.net
# SM-JS-2: Das Feld für die Site ist leer, daher wurde nichts gesendet.
settings-jira-site-needed = Geben Sie Ihre Jira-Site ein, zum Beispiel acme.atlassian.net.
settings-jira-email = Die E-Mail-Adresse, mit der Sie sich bei Jira anmelden
settings-jira-token = API-Token
settings-jira-token-guide = Öffnen Sie in Ihrem Atlassian-Konto „Sicherheit“, dann „API-Tokens“, erstellen Sie ein Token und fügen Sie es hier ein. Sie benötigen dafür keine Genehmigung.
settings-jira-connect = Verbinden
settings-jira-oauth = Mit Atlassian anmelden…
settings-jira-oauth-unavailable = Die Anmeldung mit Atlassian ist in dieser Version noch nicht verfügbar. Verwenden Sie stattdessen ein API-Token.
settings-jira-connected = Verbunden mit { $site } als { $name }
settings-jira-disconnect = Jira-Verbindung trennen…
settings-jira-other-site = ordin ist bereits mit einer anderen Jira-Site verbunden. Trennen Sie diese zuerst.

# ---- Einstellungen: Server -------------------------------------------------------------------------------
server-connect = Mit einem Server verbinden…
server-address = Seine Adresse
server-code = Der Code von der Person, die Ihren ordin-Server betreibt
server-connect-verb = Verbinden
server-code-failed = Dieser Code hat nicht funktioniert. Fordern Sie bei der Person, die Ihren ordin-Server betreibt, einen neuen an.
server-disconnect = Diesen Computer trennen…
server-disconnect-title = Diesen Computer von { $server } trennen?
server-disconnect-body = Der Server läuft weiter. Sie können sich mit einem neuen Code wieder verbinden.
server-remove = Diesen Server entfernen…
server-connect-again = Erneut verbinden…
server-languages = Sprachen…
server-update-available = { $server } kann auf ordin { $version } aktualisiert werden.
server-update-button = Server aktualisieren…
server-update-confirm-title = { $server } auf ordin { $version } aktualisieren?
server-update-confirm-body = Auf { $server } laufende Arbeit wird angehalten und als unterbrochen markiert. Der Server startet innerhalb einer Minute neu und setzt die Arbeit dann fort.
server-update-confirm-verb = Server aktualisieren
server-update-started = { $server } wird aktualisiert. Er ist in einer Minute wieder da.
server-update-notes = Neuerungen in dieser Version

# ---- Einstellungen: Über und Updates (ADR-114, ADR-072) --------------------------------------------------
about-version = Version { $version }
about-check = Nach Updates suchen
about-checking = Suche nach Updates…
about-up-to-date = ordin ist auf dem neuesten Stand.
about-downloading = ordin { $version } wird vorbereitet…
about-ready = ordin { $version } ist bereit.
about-could-not-check = ordin konnte nicht nach Updates suchen. Versuchen Sie es später erneut.
about-whats-new = Neuerungen
about-whats-new-none = Zu dieser Version gibt es keine Hinweise.
update-ready-line = ordin { $version } ist bereit.
update-restart = Zum Aktualisieren neu starten
update-later = Nicht jetzt
update-restarting = Neustart zum Aktualisieren…
update-ask-administrator = ordin { $version } ist verfügbar. Diese Kopie wurde für alle auf diesem Computer installiert; installieren Sie die neue Version daher auf dieselbe Weise.
whats-new-title = Neuerungen in ordin { $version }
whats-new-got-it = Verstanden

# ---- Einstellungen: Wissensagenten (ADR-112, ADR-115) ---------------------------------------------------
knowledge-agents-intro = Ein Wissensagent antwortet mit dem Wissen Ihrer Organisation. Wenn das eigene Gedächtnis von Ordin nicht ausreicht, fragt es die Agenten, die Sie hier verbinden. Gesendet wird nur Ihre Frage, nie Ihr Gespräch oder Ihre Dateien.
knowledge-agents-workspace = Für Arbeitsbereich
knowledge-agents-none = Dieser Arbeitsbereich ist mit keinem Wissensagenten verbunden. Er arbeitet wie bisher.
knowledge-agents-connect = Wissensagent verbinden…
knowledge-agents-connect-title = Wissensagent verbinden
knowledge-agents-address = Die Adresse des Wissensagenten
knowledge-agents-address-help = Fragen Sie das Team, das ihn betreibt, nach seiner Adresse. Sie melden sich mit Ihrem Arbeitskonto an.
knowledge-agents-connect-verb = Verbinden
knowledge-agents-record-on = Dieser Wissensagent führt { $days } Tage lang ein Protokoll darüber, welche Quellen seine Antworten verwendet haben. Das Protokoll enthält nie Ihre Frage oder Ihren Namen.
knowledge-agents-record-off = Dieser Wissensagent führt kein Protokoll darüber, welche Quellen seine Antworten verwendet haben.
knowledge-agents-connected = Verbunden. Ordin fragt { $name }, wenn das eigene Gedächtnis nicht ausreicht.
knowledge-agents-set-by-company = In Ihren gemeinsamen Einstellungen festgelegt
knowledge-agents-last-answered = Zuletzt beantwortet { $when }
knowledge-agents-never-answered = Noch nicht gefragt
knowledge-agents-details = Details
knowledge-agents-places = Liest { $count } Orte
knowledge-agents-as-of = Aktuell Stand { $when }
knowledge-agents-remove = Entfernen
knowledge-agents-remove-confirm = { $name } nicht mehr fragen? Ordin antwortet dann nur noch aus dem eigenen Gedächtnis dieses Arbeitsbereichs.
knowledge-agents-removed = Entfernt. Ordin fragt { $name } nicht mehr.
knowledge-agents-sign-in-to-include = Melden Sie sich in ordin bei { $system } an, um einzuschließen, was Sie dort lesen können.
knowledge-agents-account-linked = { $system }: Ihr Konto ist verknüpft.
knowledge-agents-account-refused = { $system } hat die Anmeldung von ordin für diesen Wissensagenten nicht akzeptiert.

# ---- Einstellungen: Sprache (ADR-109) --------------------------------------------------------------------
language-picker-label = Sprache, die ordin verwendet
language-follow-computer = Wie dieser Computer
language-made-by-you = Von Ihnen erstellt
language-imported = Importiert
language-edit = Wortlaut bearbeiten
language-export = Exportieren…
language-import = Importieren…
language-make = Neue Sprache erstellen…
language-yours = Ihre Sprachen
language-state-drafting = Entwurf { $done } von { $total }
language-stop-drafting = Entwurf beenden
language-state-needs-checking = Prüfung nötig: { $count } { $count ->
    [one] Freigabe-Meldung
   *[other] Freigabe-Meldungen
}
language-state-ready-to-use = Geprüft — einsatzbereit
language-state-needs-changing = { $count } { $count ->
    [one] Meldung muss
   *[other] Meldungen müssen
} nach dem Update geändert werden
language-state-in-english = { $count } { $count ->
    [one] Meldung
   *[other] Meldungen
} noch auf Englisch
language-ask-ordin-draft = Ordin bitten, sie zu entwerfen
language-state-in-use = In Gebrauch
language-open = Öffnen
language-screen-title = Wortlaut: { $language }
language-use = Diese Sprache verwenden
language-use-check-first = Prüfen Sie zuerst den Freigabetext
language-restore-all = Alle wiederherstellen…
language-restore-all-verb = Alle wiederherstellen
confirm-restore-all-title = Alle Texte von { $language } auf den Stand zurücksetzen, mit dem ordin ausgeliefert wurde?
confirm-restore-all-body = Ihre { $count } Änderungen werden entfernt.
language-remove = Diese Sprache entfernen…
language-remove-verb = Entfernen
confirm-remove-language-title = { $language } entfernen?
confirm-remove-language-body = Der Wortlaut wird von diesem Computer gelöscht. Exportieren Sie ihn vorher, wenn Sie ihn vielleicht noch einmal brauchen.
language-search-label = Wortlaut suchen
language-area-label = Teil von ordin
language-area-all = Alle Teile
language-only-needs-checking = Prüfung nötig
language-only-in-english = Auf Englisch
language-only-edited = Bearbeitet
language-only-needs-changing = Muss geändert werden
language-results = { $count } { $count ->
    [one] Meldung
   *[other] Meldungen
}
language-shows-english = Wird auf Englisch angezeigt
language-source-shipped = Mit ordin ausgeliefert
language-source-edited = Von Ihnen bearbeitet
language-source-drafted = Von Ordin entworfen
language-source-imported = Importiert
language-source-english = Auf Englisch
language-approval-wording = Freigabetext
language-edit-message = Bearbeiten
language-restore = Wiederherstellen
language-edit-label = Wortlaut auf { $language }
language-mark-checked = Als geprüft markieren
language-mark-all-checked = Alle angezeigten als geprüft markieren
language-make-name = Name der Sprache
language-make-tag = Sprachcode
language-make-tag-hint = Zum Beispiel ja für Japanisch oder pt-BR für Portugiesisch, wie es in Brasilien gesprochen wird
language-make-estimate = Geschätzte Nutzung: { $band }, etwa { $min } bis { $max } Modellzüge für { $count } Meldungen.
language-make-no-estimate = { $count } Meldungen zu entwerfen.
language-band-light = gering
language-band-medium = mittel
language-band-heavy = hoch
language-make-review-line = Bevor Sie sie verwenden, prüfen Sie den Wortlaut auf den Freigabekarten.
confirm-replace-language-title = Ihre { $language } ersetzen?
confirm-replace-language-body = Der Wortlaut in der Datei ersetzt den Wortlaut, den Sie jetzt haben.
language-replace-verb = Ersetzen
language-import-report = { $stored } Meldungen importiert; { $unknown } hier unbekannte wurden ausgelassen; { $english } werden auf Englisch angezeigt.
language-import-left-out = { $count } { $count ->
    [one] Meldung hat die Prüfungen nicht bestanden und wurde
   *[other] Meldungen haben die Prüfungen nicht bestanden und wurden
} ausgelassen.
language-show-which = Welche anzeigen

# ---- Frühere Gespräche (ADR-108) -----------------------------------------------------------------------
conv-picker-label = Gespräch: { $name }
conv-picker-new = Neues Gespräch
conv-picker-current = Aktuell
conv-picker-all = Alle früheren Gespräche ({ $count })
conv-picker-none = Keine früheren Gespräche
conv-picker-date = { $date } · { $count } Nachrichten
conv-continue = Dieses Gespräch fortsetzen
conv-continue-waits = Wartet, bis das Team fertig ist
confirm-continue-title = Dieses Gespräch fortsetzen?
confirm-continue-body = Ordin hört auf, am aktuellen Gespräch zu arbeiten, und arbeitet stattdessen mit „{ $name }“. Beide bleiben erhalten, nichts wird gelöscht.
confirm-continue-verb = Fortsetzen
conv-continued-line = Fortgesetzt { $time } · frühere Nachrichten ({ $count })
conv-continued-show = Anzeigen
conv-continued-hide = Ausblenden
conv-continued-announce = „{ $name }“ wird fortgesetzt
conv-continued-from = Fortgesetzt { $time }
conv-item-moved = In das aktuelle Gespräch verschoben

# ---- Erneut ausführen (Start) --------------------------------------------------------------------------
progress-run-again = Erneut ausführen…

# ---- Wörter, die die Spezifikation als Schaltflächen- oder Satztext zitiert, ohne ihnen eine ID zu geben ----------
# SPEC-GAP-7: ScreensModule.md nennt diese als **Speichern**, **Weiter**, **Behalten**, **Abmelden**, **Erlauben…** und den
# https-Satz von UI_KNOWLEDGE_ADDRESS_NOT_HTTPS, führt aber keine Nachrichten-ID auf. Die IDs unten sind Vorschläge für die
# Spezifikation; der Text stammt aus der Spezifikation selbst.
knowledge-agents-address-not-https = Verwenden Sie eine Adresse, die mit https:// beginnt.
knowledge-agents-keep-it = Behalten
language-save = Speichern
language-make-next = Weiter
settings-slack-sign-out = Abmelden
settings-slack-allow = Erlauben…
settings-show-more = Mehr anzeigen
# **Ask Ordin about it** bei einem früheren Gespräch (Schritt 9, Zeile Frühere Gespräche) wird ohne ID zitiert.
conv-ask-about = { $coordinator } dazu fragen


# ---- Nachholen von Wörtern (ScreensModule.md, Neue Nachrichten) ------------------------------
home-nothing-waiting = Nichts wartet auf Sie
home-nothing-since = Seit Ihrem letzten Blick nichts Neues
home-group-hosted-agents = Gehostete Agenten
home-group-no-workspace = Nicht in einem Arbeitsbereich
search-result-count = { $count ->
    [one] { $count } Treffer
   *[other] { $count } Treffer
}
search-no-results = Keine Treffer
server-paste-line-hint = Oder fügen Sie hier die eine Zeile ein, die Sie erhalten haben, und lassen Sie den Code leer.
server-update-self-unavailable = Dieser Server kann sich nicht selbst aktualisieren. Wer ihn betreibt, installiert neue Versionen.
settings-slack-rule-kind-handover-notices = Übergabehinweise
settings-slack-rule-kind-ordin-answers = Antworten von Ordin
settings-slack-rule-state-on = an
settings-slack-rule-state-off = aus
settings-set-by-company = In Ihren gemeinsamen Einstellungen festgelegt
settings-repos-locked = Kann nicht entfernt werden
settings-repos-format-ordin = ordin-Format
settings-repos-format-apm = APM-Format
settings-repos-agent-count = { $count ->
    [one] 1 Agent
   *[other] { $count } Agenten
}
settings-repos-show-parts = Seine Teile anzeigen
settings-repos-rename = Umbenennen…
settings-repos-rename-field = Neuer Name für dieses Agent-Repository
settings-repos-rename-verb = Umbenennen
settings-repos-remove = Entfernen…
settings-repos-remove-title = { $name } entfernen?
settings-repos-remove-body = ordin liest dieses Agent-Repository nicht mehr. Sie können es später wieder hinzufügen.
settings-repos-remove-verb = Entfernen
# CAT-MY-1: the person's own agent repository on this computer.
catalogue-my-agents = Meine Agenten
settings-repos-add = Agent-Repository hinzufügen…
settings-repos-add-address = Die Webadresse des Agent-Repositorys
settings-repos-add-look = Nachschlagen
settings-repos-add-found = { $count ->
    [one] 1 Agent gefunden · { $format }
   *[other] { $count } Agenten gefunden · { $format }
}
settings-repos-add-name = In ordin angezeigter Name
settings-repos-add-cannot-publish = Sie können Agenten daraus hinzufügen, aber nicht dorthin veröffentlichen.
settings-repos-add-verb = Hinzufügen
settings-email-fixed = Jede E-Mail wird Ihnen angezeigt, bevor sie gesendet wird. Dies kann nicht ausgeschaltet werden.
settings-email-mailbox = Ihr Postfach
settings-email-signed-in-password = Mit Ihrem Passwort angemeldet, im Schlüsselbund dieses Computers gespeichert
settings-email-signed-in-account = Mit Ihrem Arbeitskonto angemeldet
settings-email-change-password = Passwort ändern
settings-email-sign-out = Von E-Mail abmelden
settings-email-check-refused = Ihr Mailserver hat dieses Passwort nicht akzeptiert. Prüfen Sie es und versuchen Sie es erneut.
settings-email-check-not-secure = Ihr Mailserver ist nicht sicher erreichbar, daher hat ordin keine Verbindung hergestellt. Versuchen Sie es später erneut.
settings-email-add-signature = Meine Signatur hinzufügen
settings-email-signature = Ihre Signatur
settings-email-foot-line = Am Ende angeben, dass ein Agent den Entwurf erstellt hat
settings-email-foot-line-required = Durch Ihre gemeinsamen Einstellungen vorgeschrieben
settings-email-check = Auf neue E-Mails prüfen
settings-email-check-every-15 = Alle 15 Minuten
settings-email-check-on-open = Nur wenn ich den Arbeitsbereich öffne
settings-email-workspaces = E-Mail in Ihren Arbeitsbereichen
settings-telegram-fixed = Jeder Beitrag wird Ihnen angezeigt, bevor er gesendet wird. Dies kann nicht ausgeschaltet werden.
settings-telegram-not-allowed = Ihre gemeinsamen Einstellungen erlauben Telegram hier nicht.
settings-telegram-tools-off = Telegram ist hier nicht verfügbar.
settings-telegram-no-app = Telegram ist auf diesem Computer nicht installiert. Installieren Sie es, um hier Telegram-Gruppen zu verknüpfen.
settings-telegram-no-bot = Für ordin ist kein Telegram-Bot eingerichtet.
settings-telegram-bot = Ihr Bot: { $name } (@{ $username })
settings-telegram-admin-note = Ihr Bot sieht nur Nachrichten, die an ihn gerichtet sind, in Gruppen, in denen er kein Administrator ist.
settings-telegram-remove = Telegram entfernen
settings-telegram-set-up = Telegram einrichten
settings-telegram-key = Der Schlüssel des Bots
settings-telegram-connect = Verbinden
settings-dictation-available = Diktat ist in { $language } bereit.
settings-dictation-needs-assets = Diktat wird beim ersten Gebrauch vorbereitet.
settings-voice-fixed = Ordin verwendet immer einfache Wörter und hält sich kurz. Wählen Sie, wie es klingt.
settings-voice-tone = Tonfall
settings-voice-tone-friendly = Freundlich
settings-voice-tone-neutral = Neutral
settings-voice-tone-warm = Herzlich
settings-voice-tone-direct = Direkt
settings-voice-formality = Förmlichkeit
settings-voice-formality-everyday = Umgangssprachlich
settings-voice-formality-formal = Förmlich
settings-voice-length = Länge
settings-voice-length-brief = Knapp
settings-voice-length-shortest = Am knappsten
settings-voice-call-me = Anrede
settings-voice-notes = Hinweise für Ordin
settings-voice-notes-example = Ich bin neu im Einkauf; erklären Sie einen Begriff beim ersten Mal
settings-voice-notes-limit = Hinweise ändern, wie Ordin erklärt, nie, was es darf
settings-voice-company-default = Standard aus Ihren gemeinsamen Einstellungen
settings-plan-today = Heute
settings-plan-today-line = Heute haben Sie { $share } des Plans für einen typischen Tag genutzt.
settings-plan-details = Details
settings-plan-today-details = { $turns } Modellzüge · { $percent } mit kleineren Modellen · { $answered } von ordin ohne das Modell beantwortet
settings-plan-choice = Wie Ordin Ihren Plan nutzt
settings-plan-choice-save = Meinen Plan schonen
settings-plan-choice-balanced = Ausgewogen
settings-plan-choice-best = Beste Ergebnisse
settings-plan-choice-save-line = Kleinere Modelle, wo sie die Aufgabe erfüllen; fragt vor mittelschwerer oder aufwendiger Arbeit
settings-plan-choice-balanced-line = Ordin wählt das Modell für jeden Schritt; das leistungsstärkste nur dort, wo es darauf ankommt
settings-plan-choice-best-line = Die leistungsstärksten Modelle zum Sprechen, Planen und Schreiben
settings-plan-choice-custom = Benutzerdefiniert
settings-plan-without-model = Einfache Anfragen ohne das Modell beantworten
settings-plan-reuse = Eine Antwort wiederverwenden, wenn sich nichts geändert hat
settings-plan-only-needed = Agenten nur die Teile geben, die sie brauchen
settings-plan-continue-after-break = Nach einer Pause von mehr als einer Stunde mit einer Zusammenfassung fortfahren
settings-plan-summarise = Lange Gespräche zusammenfassen
settings-plan-summarise-early = Früh (spart am meisten)
settings-plan-summarise-nearly-full = Wenn das Gespräch fast voll ist
settings-plan-summarise-only-asked = Nur wenn ich darum bitte
settings-plan-ask-before = Vorher fragen bei Arbeit, die geschätzt wird als
settings-plan-ask-heavy = Aufwendig
settings-plan-ask-medium-or-heavy = Mittel oder aufwendig
settings-plan-ask-never = Nie fragen
settings-plan-agents-at-once = Gleichzeitig arbeitende Agenten
settings-plan-more = Weitere Optionen
settings-plan-show-usage = Nutzung bei jedem Lauf anzeigen
settings-plan-thinking = Wie viel Ordin vorher nachdenkt
settings-plan-thinking-low = Weniger
settings-plan-thinking-automatic = Ordin entscheidet
settings-plan-thinking-high = Mehr
settings-notify-intro = ordin zeigt auf Ihrem Computer nur Benachrichtigungen für das, was hier eingeschaltet ist.
settings-notify-approvals = Freigaben, die auf Sie warten
settings-notify-finished-work = Abgeschlossene Aufgaben und Teams
settings-notify-questions = Fragen, die die Arbeit anhalten, bis Sie antworten
settings-notify-draft-reviews = Prüfungen Ihrer Entwürfe auf GitHub
settings-notify-handovers = Übergaben an Sie und zurückgegebene Übergaben
settings-code-open-in = Code öffnen in
settings-code-no-ide = Auf diesem Computer wurde keine IDE gefunden.
settings-code-languages = Codeprüfung nach Sprache
settings-code-on = An

# ---- Einstellungen-Rundgang (ScreensModule.md, Änderung Einstellungen-Rundgang; im Januar 2026 geändert (Entscheidung der Nutzerin bzw. des Nutzers)) ----
settings-section-menu = Abschnitt
settings-default = (Standard)
settings-saved = Gespeichert
signin-intro = Ordin nutzt diese, um Ihre Dokumente, Ihren Code und Ihre Nachrichten zu lesen und zu veröffentlichen. Ihre Passwörter bleiben im Schlüsselbund dieses Computers.
signin-service = { $name }, { $for }
signin-for-github = für Ihre Agentenbibliothek und GitHub-Dokumente
signin-for-gitlab = für GitLab-Repositories und Dokumente
signin-for-microsoft = für SharePoint und E-Mail
signin-for-google = für E-Mail
signin-for-confluence = für Ihre Confluence-Seiten
signin-for-slack = für Übergaben und Nachrichten in Slack
signin-for-mail = für Ihre Arbeits-E-Mail
signin-for-oidc = für Wissensagenten und Ihre anderen Arbeitsdienste
signin-signed-in-until = Angemeldet bis { $date }
signin-signed-out-of = Abgemeldet von { $service }.
signin-gitlab-token-hint = Erstellen Sie eines in GitLab unter Einstellungen, dann Persönliche Zugriffstoken. Es wird im Schlüsselbund dieses Computers gespeichert.
signin-gitlab-token-empty = Fügen Sie zuerst ein Token ein.
signin-gitlab-save = Token speichern
# SM-NS-2.6 (im Januar 2026 geändert; Entscheidung der Nutzerin bzw. des Nutzers; von der Nutzerin bzw. dem Nutzer im Januar 2026 genehmigt): GitHub ohne GitHub-App in diesem Build.
signin-github-paste-token = Ein persönliches GitHub-Zugriffstoken einfügen
signin-github-token-why = Diese Kopie von ordin verbindet sich mit GitHub über ein Token, das Sie selbst erstellen. Sie benötigen dafür keine Genehmigung.
signin-github-token-step-1 = Öffnen Sie auf GitHub die Einstellungen, dann Entwicklereinstellungen, dann Persönliche Zugriffstoken, und wählen Sie Fine-grained tokens.
signin-github-token-step-2 = Erzeugen Sie ein neues Token. Wählen Sie unter Repository-Zugriff die Repositories, die ordin nutzen darf: Ihre Agentenbibliothek, die Repositories mit Ihren Dokumenten und die gemeinsamen Arbeitsbereiche Ihres Teams.
signin-github-token-step-3 = Setzen Sie unter Repository-Berechtigungen diese beiden auf Read and write: Contents und Pull requests. ordin braucht beide, um Ihre Dokumente und Agenten zu lesen und zu veröffentlichen und Prüfungen Ihrer Entwürfe zu verfolgen. Erzeugen Sie dann das Token und fügen Sie es hier ein.
signin-github-open-token-page = GitHubs Token-Seite öffnen
signin-github-token-hint = ordin prüft das Token bei GitHub, bevor es im Schlüsselbund dieses Computers gespeichert wird.
signin-github-token-empty = Fügen Sie zuerst ein Token ein.
signin-github-token-refused = GitHub hat dieses Token nicht akzeptiert. Prüfen Sie, ob Sie alles kopiert haben und es nicht abgelaufen ist, oder öffnen Sie GitHubs Token-Seite und erstellen Sie ein neues.
signin-github-save = Token speichern
signin-not-available = In dieser Version noch nicht verfügbar
signin-row-show = Die Anmeldemöglichkeiten für { $service } anzeigen
signin-row-hide = Die Anmeldemöglichkeiten für { $service } ausblenden
signin-way-one-click = Mit einem Klick
signin-way-token = Mit einem Token
signin-way-ssh = Mit einem SSH-Schlüssel
signin-github-ssh-why = Ein SSH-Schlüssel lässt ordin Ihre Arbeit auf GitHub ohne Token abrufen und senden. Einige Funktionen, etwa Pull Requests, brauchen weiterhin das Token.
signin-github-ssh-choose = SSH-Schlüssel
signin-github-ssh-none = Keinen SSH-Schlüssel verwenden
signin-github-ssh-no-keys = Sie haben noch keine SSH-Schlüssel. Erstellen Sie hier einen.
signin-github-ssh-create = Neuen Schlüssel erstellen
signin-github-ssh-public = Ihr öffentlicher Schlüssel
signin-github-ssh-add = Fügen Sie diesen öffentlichen Schlüssel in Ihren GitHub-Einstellungen unter SSH-Schlüssel hinzu und prüfen Sie dann, ob er funktioniert.
signin-github-ssh-open-page = GitHubs Seite für SSH-Schlüssel öffnen
signin-github-ssh-copy = Öffentlichen Schlüssel kopieren
signin-github-ssh-copied = Öffentlicher Schlüssel kopiert.
signin-github-ssh-check = Funktion prüfen
signin-github-ssh-checking = Prüfung bei GitHub…
signin-github-ssh-works = Es funktioniert. ordin verwendet diesen Schlüssel für Ihre GitHub-Repositories.
signin-github-ssh-refused = GitHub hat diesen Schlüssel nicht akzeptiert. Fügen Sie den öffentlichen Schlüssel in Ihren GitHub-Einstellungen hinzu und versuchen Sie es erneut. Ein Schlüssel, der durch eine Passphrase geschützt ist, kann nicht verwendet werden.
signin-github-ssh-unreachable = ordin konnte GitHub nicht erreichen. Prüfen Sie Ihre Internetverbindung und versuchen Sie es erneut.
signin-hide = Ausblenden
signin-mail-password-empty = Geben Sie zuerst Ihr Passwort ein.
signin-mail-sso-note = Ihr Mailserver nutzt Ihr Arbeitskonto. Geben Sie Ihre E-Mail-Adresse ein und schließen Sie die Anmeldung dann in Ihrem Browser ab.
# SM-NS-2.11 (im Januar 2026 geändert; Entscheidung der Nutzerin bzw. des Nutzers; von der Nutzerin bzw. dem Nutzer im Januar 2026 genehmigt): Confluence mit einem API-Token, das die Person selbst erstellt; confluence.connect_token und confluence.connect_with_jira.
signin-way-api-token = Mit einem API-Token
signin-confluence-token-why = Verbinden Sie Confluence mit einem API-Token, das Sie selbst in Ihrem Atlassian-Konto erstellen. Sie benötigen dafür keine Genehmigung.
signin-confluence-site = Ihre Confluence-Site
signin-confluence-site-placeholder = https://ihre-site.atlassian.net
signin-confluence-site-needed = Geben Sie Ihre Confluence-Site ein, zum Beispiel https://ihre-site.atlassian.net.
signin-confluence-email = Die E-Mail-Adresse, mit der Sie sich bei Atlassian anmelden
signin-confluence-token-how = Wählen Sie auf Atlassians Token-Seite „API-Token erstellen“, geben Sie ihm einen Namen wie ordin, kopieren Sie das Token und fügen Sie es unten ein.
signin-confluence-open-token-page = Atlassians Token-Seite öffnen
signin-confluence-token = API-Token
signin-confluence-token-hint = ordin prüft das Token bei Confluence, bevor es im Schlüsselbund dieses Computers gespeichert wird.
signin-confluence-token-empty = Fügen Sie zuerst ein Token ein.
signin-confluence-connect = Verbinden
signin-confluence-use-jira = Meine Jira-Anmeldung für { $site } verwenden
signin-confluence-connected = Verbunden mit { $site } als { $name }
signin-confluence-disconnect = Trennen
signin-confluence-disconnected = Confluence getrennt und das Token aus dem Schlüsselbund dieses Computers gelöscht.
signin-confluence-replace-token = Token ersetzen…
signin-confluence-replace-why = Fügen Sie ein neues API-Token für { $site } ein. Ihre Site und E-Mail-Adresse bleiben gleich; das alte Token wird aufbewahrt, bis Confluence das neue akzeptiert.
signin-confluence-replace-save = Token speichern
signin-confluence-token-replaced = Das neue Confluence-Token wurde gespeichert.
settings-email-not-signed-in = Nicht angemeldet — wird beim ersten Verknüpfen von E-Mail in einem Arbeitsbereich abgefragt
settings-email-signed-out = Von E-Mail abgemeldet; Ihr Passwort wurde aus dem Schlüsselbund dieses Computers entfernt. Arbeitsbereiche behalten ihre E-Mail-Verknüpfungen; nichts wird gelesen, bis Sie sich erneut anmelden.
settings-email-signed-out-account = Von E-Mail abgemeldet. Arbeitsbereiche behalten ihre E-Mail-Verknüpfungen; nichts wird gelesen, bis Sie sich erneut anmelden.
settings-email-workspaces-none = Noch kein Arbeitsbereich verknüpft E-Mail. Fügen Sie sie über „Diesem Arbeitsbereich hinzufügen“ in einem Arbeitsbereich hinzu.
settings-telegram-set-up-line = ordin sendet über einen eigenen Telegram-Bot, daher kommen die Beiträge vom Bot, nie von Ihnen. Drei Schritte, einmal auf diesem Computer.
settings-telegram-step-make = Bot erstellen
settings-telegram-step-make-line = Öffnen Sie in Telegram einen Chat mit @BotFather, dem eigenen Hilfsprogramm von Telegram zum Erstellen von Bots. Senden Sie /newbot, dann einen Namen. BotFather antwortet mit einem Schlüssel.
# SM-SW-5 (im Januar 2026 geändert (Entscheidung der Nutzerin bzw. des Nutzers)): app.open_web_page { page: telegram_botfather }.
settings-telegram-open-botfather = BotFather in Telegram öffnen
settings-telegram-step-paste = Fügen Sie den Schlüssel ein, den BotFather Ihnen geschickt hat
settings-telegram-key-hint = ordin bewahrt ihn im Schlüsselbund dieses Computers auf. Fügen Sie ihn nie in einen Chat ein.
settings-telegram-key-empty = Fügen Sie zuerst den Schlüssel ein.
settings-telegram-step-group = Fügen Sie Ihren Bot einer Gruppe hinzu
settings-telegram-step-group-line = Fügen Sie Ihren Bot als Administrator einer Telegram-Gruppe hinzu, damit er die Gruppe lesen kann. Verknüpfen Sie die Gruppe dann über „Diesem Arbeitsbereich hinzufügen“ in einem Arbeitsbereich.
settings-telegram-removed = Telegram wurde auf diesem Computer aus ordin entfernt und der Schlüssel des Bots aus dem Schlüsselbund gelöscht. Arbeitsbereiche behalten ihre Telegram-Verknüpfungen; nichts wird gelesen, bis Sie sich erneut verbinden.
settings-plan-today-over = Heute haben Sie mehr als den Plan für einen typischen Tag genutzt.
settings-plan-share-small = ein kleiner Teil
settings-plan-share-tenth = etwa ein Zehntel
settings-plan-share-fifth = etwa ein Fünftel
settings-plan-share-third = etwa ein Drittel
settings-plan-share-half = etwa die Hälfte
settings-plan-share-most = das meiste
settings-plan-choice-custom-line = Sie haben das Modell für jede Art von Arbeit unter Weitere Optionen gewählt.
settings-plan-without-model-line = Öffnen, Suchen, Wechseln zu und „Was gibt es Neues“ erledigt ordin selbst und nutzt keinen Teil Ihres Plans.
settings-plan-reuse-line = Dieselbe Frage zu denselben Versionen derselben Dokumente zeigt innerhalb von 7 Tagen die frühere Antwort, mit „Erneut fragen“. Nie eine Aktion oder eine Änderung.
settings-plan-only-needed-line = Lange Dokumente und lange Ergebnisse werden auf die wichtigen Teile gekürzt; ein Agent kann den Rest weiterhin lesen.
settings-plan-continue-after-break-line = Nach einer Stunde würde die nächste Nachricht das ganze Gespräch erneut lesen; eine Zusammenfassung kostet weniger.
settings-plan-summarise-line = Das Zusammenfassen ist selbst eine große Nachricht, daher lohnt es sich früh nur bei einem Gespräch, das weitergeht.
settings-plan-ask-before-line = Teams und Aufgaben über viele Dokumente zeigen zuerst ihre geschätzte Nutzung.
settings-plan-agents-at-once-line = Mehr gleichzeitig ist schneller fertig, nutzt Ihren Plan aber schneller auf.
settings-plan-agents-fewer = Weniger Agenten gleichzeitig
settings-plan-agents-more = Mehr Agenten gleichzeitig
settings-plan-show-usage-line = Wie viel von Ihrem Plan jeder Lauf genutzt hat, steht in seinem Fortschritt.
settings-plan-thinking-line = Mehr Nachdenken liefert bessere Antworten auf schwierige Fragen und nutzt mehr von Ihrem Plan.
# Einstellungen › Nutzung Ihres Plans, seine Karten (im Januar 2026 geändert; Entscheidung der Nutzerin bzw. des Nutzers; von der Nutzerin bzw. dem Nutzer im Januar 2026 genehmigt).
settings-plan-group-less = Wege, weniger zu nutzen
settings-plan-group-limits = Grenzen
settings-code-open-in-line = Auf diesem Computer gefundene IDEs. Jede angehakte erscheint als „Öffnen in …“ bei der Gruppe Code, bei ihrem Repository und bei jeder Datei.
settings-code-languages-line = Sie geben dem Code-Editor und den Agenten Vervollständigung, Fehler und Gehe-zu-Definition. Jede Sprache wird im Editor mit oder ohne Helfer hervorgehoben.
settings-code-no-languages = Noch keine Sprache hat eine Codeprüfung. Jede Sprache wird trotzdem im Editor hervorgehoben.
settings-code-on-for = Codeprüfung für { $language }
settings-code-server-for = Sprachhelfer für { $language }
settings-code-helper-choose = Ein anderes { $name } verwenden…
settings-code-helper-set-path = Verwendet { $path }
settings-code-helper-clear = Den von Ordin gefundenen verwenden
settings-code-helper-checking = Prüfung…
settings-code-helper-ready = Bereit · { $name } { $version } · antwortete in { $seconds } s
settings-code-helper-not-installed = { $name } ist nicht installiert.
settings-code-helper-install = Installieren
settings-code-helper-reinstall = Neu installieren
settings-code-helper-check-again = Erneut prüfen
settings-code-helper-cannot-install-go = Go selbst ist auf diesem Computer nicht vorhanden, daher kann { $name } noch nicht installiert werden.
settings-code-helper-cannot-install-rust = Rusts Installationsprogramm rustup ist auf diesem Computer nicht vorhanden, daher kann { $name } noch nicht installiert werden.
settings-code-helper-cannot-install-typescript = Node.js ist auf diesem Computer nicht vorhanden, daher kann { $name } noch nicht installiert werden.
settings-code-helper-get-go = Go herunterladen
settings-code-helper-get-rust = rustup herunterladen
settings-code-helper-get-typescript = Node.js herunterladen
settings-code-helper-problem-no-answer = { $name } ist installiert, hat aber nicht geantwortet.
settings-code-helper-problem-version-unreadable = { $name } ist installiert, aber seine Version konnte nicht gelesen werden.
settings-code-helper-problem-version-untested = Diese Version von { $name } ist nicht die, die Ihre Einstellungen verlangen.
settings-code-helper-problem-path-invalid = Die Datei, die Sie für { $name } gewählt haben, ist kein Programm.
settings-code-helper-problem-typescript-missing = { $name } ist installiert, aber TypeScript selbst nicht. Wählen Sie Neu installieren oder führen Sie `npm install -g typescript` aus.
settings-code-helper-installing = { $name } wird installiert…
settings-code-helper-install-failed = Die Installation von { $name } hat nicht funktioniert.
settings-code-helper-show-details = Details anzeigen
settings-code-helper-hide-details = Details ausblenden
settings-code-helper-installed = { $name } ist installiert.
settings-code-helper-more = Mehr
settings-code-helper-less = Weniger
open-in-ide = In { $ide } öffnen
open-in-ide-menu = In einer IDE öffnen
open-in-ide-opened = { $name } in { $ide } geöffnet.
settings-history-lower-title = Gespräche entfernen, die älter als { $days } Tage sind?
settings-history-lower-body = Sie werden beim nächsten Aufräumen, innerhalb eines Tages, von diesem Computer entfernt. Eine noch wartende Freigabe und laufende Arbeit werden nie entfernt.
settings-history-lower-verb = Ältere Gespräche entfernen
settings-history-company-max = Ihre gemeinsamen Einstellungen bewahren den Verlauf höchstens { $days } Tage lang auf.
settings-history-saved = Gespeichert. Gespräche und Verlauf werden { $days } Tage lang aufbewahrt.
settings-repos-intro = Woher die Agenten in Ihrer Agentenbibliothek stammen.
settings-repos-none = Noch keine Agent-Repositories. Fügen Sie eines hinzu, um seine Agenten in Ihre Bibliothek zu holen.
settings-repos-on = Auf { $host }
settings-repos-show-parts-needs-workspace = Öffnen Sie einen Arbeitsbereich, um die Teile eines Agent-Repositorys zu sehen, in die Sie veröffentlichen.
settings-repos-rename-title = { $name } umbenennen
settings-repos-add-address-hint = Zum Beispiel https://github.com/northwind/finance-agents
settings-repos-added = { $name } hinzugefügt. { $count ->
    [one] Sein Agent ist
   *[other] Seine { $count } Agenten sind
} jetzt in Ihrer Agentenbibliothek.
settings-slack-tools-off = Slack ist hier nicht verfügbar.
settings-slack-no-app = Ihre gemeinsamen Einstellungen benennen keine Slack-App für ordin.
settings-slack-sign-in-not-here = Die Anmeldung bei Slack wird auf diesem Computer nicht angeboten.
settings-slack-client-id = Client-ID (auf der Seite „Basic Information“ Ihrer App)
settings-slack-description = Zu kopierende App-Beschreibung
settings-slack-copy = Kopieren
settings-slack-copied = Kopiert.
settings-slack-connect = Verbinden
settings-jira-connected-site = Verbunden mit { $site }
settings-jira-disconnect-title = Jira trennen?
settings-jira-disconnect-body = Das Token wird aus dem Schlüsselbund dieses Computers gelöscht. Verknüpfte Vorgänge bleiben in ihren Arbeitsbereichen; nichts wird gelesen, bis Sie sich erneut verbinden.
settings-jira-disconnect-verb = Trennen
settings-jira-disconnected = Jira auf diesem Computer getrennt und das Token aus dem Schlüsselbund gelöscht. Verknüpfte Vorgänge bleiben in ihren Arbeitsbereichen; nichts wird gelesen, bis Sie sich erneut verbinden.
settings-jira-token-step-1 = Wählen Sie unten „Atlassians Token-Seite öffnen“ und melden Sie sich bei Ihrem Atlassian-Konto an. Öffnet sich die Seite nicht, wählen Sie „Adresse kopieren“ und fügen Sie sie in Ihren Browser ein.
settings-jira-token-step-2 = Wählen Sie „API-Token erstellen“, geben Sie ihm einen Namen wie ordin und kopieren Sie das Token.
settings-jira-token-step-3 = Fügen Sie das Token unten ein. Sie benötigen dafür keine Genehmigung.
# SM-SW-11 (im Januar 2026 geändert (Entscheidung der Nutzerin bzw. des Nutzers)): app.open_web_page { page: atlassian_api_tokens }.
settings-jira-open-token-page = Atlassians Token-Seite öffnen
settings-jira-copy-token-page = Adresse kopieren
settings-jira-token-page-copied = Kopiert.
settings-jira-token-note = Das Token wird im Schlüsselbund dieses Computers aufbewahrt. ordin verwendet es nur, um die Vorgänge zu lesen, die Sie verknüpfen, und um Arbeit nach Ihrer Freigabe zu übergeben.
server-none = Noch keine Server. Verbinden Sie sich mit einem Server über den Code von der Person, die ihn betreibt.
server-state-connected = Verbunden
server-state-not-connected = Nicht verbunden
server-address-hint = Zum Beispiel ordin.northwind-group.com.
server-connect-again-title = Erneut mit { $server } verbinden
server-remove-title = { $server } von diesem Computer entfernen?
server-remove-body = Dieser Computer trennt { $server } und vergisst ihn samt dem Schlüssel, mit dem er verbunden war. Der Server läuft weiter. Zum erneuten Verbinden brauchen Sie einen neuen Code von der Person, die ihn betreibt.
server-remove-verb = Entfernen
server-removed = { $server } wurde von diesem Computer entfernt.
language-yours-none = Sie haben noch keine Sprache erstellt oder importiert.
language-export-pick = Wählen Sie eine Sprache, um ihren Wortlaut als Datei zu speichern.
knowledge-agents-no-workspace = Öffnen oder erstellen Sie einen Arbeitsbereich, um einen Wissensagenten damit zu verbinden.
settings-voice-call-me-hint = Wird nur in Begrüßungen verwendet. Leer lassen für keinen Namen.
settings-voice-notes-count = { $count } von { $max }
settings-dictation-where = Starten Sie das Diktat mit der Mikrofontaste im Nachrichtenfeld oder in einem Formularfeld. Ihre Sprache bleibt auf diesem Computer und wird nie gespeichert; Sie prüfen die Wörter, bevor Sie senden.
about-title = Updates
# SM-NS-1.9 (im Januar 2026 geändert; Entscheidung der Nutzerin bzw. des Nutzers; von der Nutzerin bzw. dem Nutzer im Januar 2026 genehmigt): Einstellungen › Gedächtnis enthält nur Einstellungen.
settings-memory-intro = Wählen Sie, wie Ordin sich merkt, was es sich merkt, es anzeigt und nutzt. Um die Fakten selbst zu sehen oder zu ändern, öffnen Sie in der Seitenliste „Was Ordin sich merkt“.
settings-memory-group-keeps = Was Ordin behält
settings-memory-keep = Wenn Ordin in einem Gespräch etwas erfährt
settings-memory-keep-on-its-own = Von selbst behalten
settings-memory-keep-ask-first = Vorher fragen
settings-memory-keep-hint = Bei „Vorher fragen“ warten neue Fakten unter „Zu prüfen“, bis Sie sie behalten.
settings-memory-sources = Lernen aus
settings-memory-source-conversations = Gespräche
settings-memory-source-conversations-hint = Was Sie, Ordin und seine Agenten bei der gemeinsamen Arbeit sagen.
settings-memory-source-documents = Dokumente
settings-memory-source-documents-hint = Dateien und Seiten, die Ordin und seine Agenten für Sie lesen.
settings-memory-removal = Entfernen vorschlagen für Fakten, die nicht genutzt wurden
settings-memory-removal-faded = Solange Ordin sie für nützlich hält
settings-memory-removal-days = seit { $days } Tagen
settings-memory-removal-hint = Ordin schlägt nur vor. Nichts wird entfernt, solange Sie nicht „Vergessen“ wählen.
settings-memory-group-shown = Wie das Gedächtnis angezeigt wird
settings-memory-group-by = Fakten gruppieren nach
settings-memory-group-by-hint = Wird in jedem Arbeitsbereich verwendet, bis Sie dort eine andere Gruppierung wählen.
settings-memory-page-size = Fakten, die vor „Mehr anzeigen“ gezeigt werden
settings-memory-page-size-hint = Wie viele Fakten jede Gruppe zunächst zeigt.
settings-memory-details-open = Details jedes Fakts sofort anzeigen
settings-memory-details-open-hint = Wenn aus, bleiben die Details geschlossen, bis Sie sie öffnen.
settings-memory-group-uses = Wie Ordin das Gedächtnis nutzt
settings-memory-use-everywhere = Fakten in anderen Arbeitsbereichen verwenden
settings-memory-use-everywhere-hint = Fakten, die Sie überall merken lassen, werden in jedem Arbeitsbereich verwendet. Wenn aus, nutzt jeder Arbeitsbereich nur seine eigenen Fakten.
settings-memory-say-which = Angeben, welche Fakten eine Antwort genutzt hat
settings-memory-say-which-hint = Ordin beendet eine Antwort, indem es die gemerkten Fakten nennt, auf die es sich gestützt hat. Gilt ab dem nächsten Gespräch.
signin-kind-github = GitHub
signin-kind-gitlab = GitLab
signin-kind-slack = Slack
signin-kind-confluence = Confluence
signin-kind-microsoft = Microsoft 365
signin-kind-google = Google
signin-kind-jira = Jira
signin-kind-oidc = Ihr Arbeitskonto
signin-kind-mail-server-single-sign-on = Arbeits-E-Mail
signin-kind-mail-server-password = Arbeits-E-Mail
signin-kind-mail-server-app-password = Arbeits-E-Mail
signin-state-signed-in = Angemeldet
signin-state-needs-sign-in = Erneut anmelden, um es weiter zu nutzen
signin-state-signed-out = Wird beim ersten Bedarf von Ordin abgefragt
signin-expires = bis { $date }
signin-sign-in = Anmelden
signin-sign-out = Abmelden
signin-browser-opened = Schließen Sie die Anmeldung in Ihrem Browser ab.
signin-microsoft-work-account = Melden Sie sich mit Ihrem Arbeits- oder Schulkonto an. Ein privates Microsoft-Konto funktioniert hier nicht.
signin-device-code = Öffnen Sie { $address } und geben Sie diesen Code ein:
signin-copy-code = Code kopieren
signin-mail-title = Bei Ihrer Arbeits-E-Mail anmelden
signin-mail-password-note = Ihr Mailserver nutzt keine Anmeldung im Browser, daher ist dies das einzige Passwort, das ordin abfragt. Es geht nur an Ihren Mailserver und wird im Schlüsselbund dieses Computers gespeichert.
signin-mail-address = E-Mail-Adresse
signin-mail-address-hint = Aus Ihrem Arbeitskonto ausgefüllt. Ändern Sie sie nur, wenn Sie für E-Mail eine andere Adresse nutzen.
signin-mail-app-password = App-Passwort
signin-mail-password = Passwort
signin-show = Anzeigen
signin-mail-keychain-note = ordin bewahrt dies im Schlüsselbund dieses Computers auf und nutzt es nur, um Ihren Mailserver zu erreichen.
signin-certificate-imported = Zertifikat { $name } importiert. Es ist gültig bis { $date }.
diagnostics-journal-title = Journalereignisse
diagnostics-window-title = Dieses Fenster
diagnostics-support-export = Protokolle für den Support speichern…
diagnostics-support-note = Die Datei enthält die Datensätze Ihrer neuesten 20 Läufe und die Protokolle von ordin für den von Ihnen gewählten Zeitraum. Sie enthält keinen Dokument- oder Gesprächstext.
diagnostics-support-window = Wie weit die Datei zurückreicht
diagnostics-window-5 = Letzte 5 Minuten
diagnostics-window-15 = Letzte 15 Minuten
diagnostics-window-60 = Letzte Stunde
diagnostics-window-4320 = Letzte 3 Tage
diagnostics-support-nothing = Es gibt noch nichts zu speichern.
diagnostics-support-saved = Gespeichert unter { $path }
diagnostics-clear = Protokolle löschen…
diagnostics-clear-title = ordin-Protokolle löschen?
diagnostics-clear-body = Dies löscht die Protokolldateien von ordin und leert die Ereignisliste unten. Eine für den Support gespeicherte Datei enthält weiterhin frühere Ereignisse.
diagnostics-clear-verb = Protokolle löschen
diagnostics-clear-done = Protokolle gelöscht.
diagnostics-journal-none = Keine Ereignisse zum Anzeigen.
diagnostics-col-reference = Referenz
diagnostics-col-reference-hint = Ein kurzer Code für dieses Ereignis. Nennen Sie ihn dem Support, damit er es finden kann.
diagnostics-col-time = Zeit
diagnostics-col-level = Stufe
diagnostics-col-summary = Was geschah
diagnostics-col-details = Details
diagnostics-line-more = Details anzeigen
diagnostics-line-less = Details ausblenden

# ---- Einstellungen: Agenten und Modelle ---------------------------------------------------------------
# SM-AGM-1 (im Januar 2026 geändert; Entscheidung der Nutzerin bzw. des Nutzers; von der Nutzerin bzw. dem Nutzer im Januar 2026 genehmigt): die eigene Wahl des Werkzeugs, das die Agenten ausführt, des Modells für jede Stufe und des Aufwands für jede Art von Arbeit.
settings-section-agents-and-models = Agenten und Modelle
settings-agents-intro = Wählen Sie, was Ihre Agenten ausführt und wie sehr sie nachdenken. Alles, was Sie auf dem Standard lassen, folgt der Wahl Ihrer Organisation.
settings-agents-group-runs = Was Ihre Agenten ausführt
settings-agents-runs-with = Meine Agenten ausführen mit
settings-agents-runs-default = Wie meine Organisation ({ $name })
settings-agents-runs-hint = Eine Änderung hier gilt ab dem nächsten Öffnen von Ordin.
settings-agents-runs-now = Ihre Agenten laufen jetzt mit { $name }.
settings-agents-name-claude-code = Claude Code
settings-agents-name-copilot = Copilot
settings-agents-state-needs-set-up = Muss eingerichtet werden
settings-agents-state-not-found = Auf diesem Computer nicht gefunden
settings-agents-state-not-in-this-version = In dieser Version noch nicht verfügbar
settings-agents-not-found = { $name } kann Ihre Agenten ebenfalls ausführen, ist auf diesem Computer aber noch nicht installiert. Installieren Sie es und öffnen Sie Ordin dann erneut, um es hier zu wählen.
settings-agents-group-models = Modelle für { $name }
settings-agents-models-hint = Geben Sie den Namen des Modells ein, das Sie verwenden möchten. Lassen Sie ein Feld leer, um den darin angezeigten Standard zu verwenden.
settings-agents-level-smaller = Schnelle Alltagsarbeit
settings-agents-level-standard = Die meiste Arbeit
settings-agents-level-most-capable = Die schwierigste Arbeit
settings-agents-model-placeholder-none = Von { $name } gewählt
settings-agents-use-default = Standard verwenden
settings-agents-model-invalid = Verwenden Sie nur Buchstaben, Ziffern, Punkte, Bindestriche und Unterstriche, bis zu 100 Zeichen.
settings-agents-group-effort = Aufwand für { $name }
settings-agents-effort-hint = Mehr Aufwand liefert sorgfältigere Antworten, nutzt aber mehr von Ihrem Plan. Wenn Sie es entscheiden lassen, gilt Ihre Denkstufe unter Nutzung Ihres Plans, sobald sie gesetzt ist.
settings-agents-effort-none = { $name } bietet keine Aufwandseinstellung, daher entscheidet es selbst.
settings-agents-helpers = Helfer, die Ihre Agenten starten, verwenden dasselbe Modell und denselben Aufwand wie die Arbeit, bei der sie helfen.
settings-agents-effort-default = { $name } entscheiden lassen
settings-agents-kind-talking = Gespräch mit Ihnen
settings-agents-kind-coordinating = Koordinieren eines Teams
settings-agents-kind-routine = Routineschritte
settings-agents-kind-documents = Arbeit an Dokumenten
settings-agents-kind-code = Arbeit an Code
settings-agents-effort-low = Niedrig
settings-agents-effort-medium = Mittel
settings-agents-effort-high = Hoch
settings-agents-effort-xhigh = Sehr hoch
settings-agents-effort-max = Höchste
# SM-FE-1.2 (Änderung 2026-02-12; von der Nutzerin bzw. dem Nutzer genehmigt).
settings-memory-group-forget = Vergessen
settings-memory-forget-all = Alles in jedem Arbeitsbereich vergessen…

# SM-AU-1, SM-AU-11, SM-AU-14 (amendments 2026-02-26 and 2026-12-13; Approved by the user).
settings-autonomy = Eigenständige Entscheidungen
settings-autonomy-switch = Ordin Fragen von Agenten anhand der Grundsätze eines Arbeitsbereichs entscheiden lassen
settings-autonomy-never = Ordin entscheidet nie über Genehmigungen, Aktionen, die Personen außerhalb Ihrer E-Mail-Domain erreichen, oder Fragen, die Ihnen ein Workflow stellt.

# Einstellungen › LeanIX (SM-LX-4, SM-LX-5).
settings-section-leanix = LeanIX
settings-section-architecture-register = Architekturregister
settings-leanix-address = LeanIX-Adresse
settings-leanix-address-placeholder = https://xx-1.leanix.net/AcmeWs/dashboard
settings-leanix-address-hint = Kopieren Sie die Adresse einer beliebigen LeanIX-Seite, die Sie im Browser verwenden.
settings-leanix-first-connect = Ihre Organisation schickt Ihnen vielleicht eine E-Mail, dass sich eine neue App bei LeanIX angemeldet hat. Das ist das Anmeldefenster von Ordin.
settings-leanix-intro = Ordin öffnet LeanIX in einem Fenster, damit Sie sich wie im Browser anmelden können. Ordin zeigt Ihren LeanIX-Zugang nie an und gibt ihn keinem Agenten, nutzt LeanIX nur für die Werkzeuge, die Sie erlauben, und jede Änderung wartet auf Ihre Zustimmung.
settings-leanix-connect = LeanIX verbinden
settings-leanix-waiting = Warten auf Ihre Anmeldung…
settings-leanix-waiting-line = Melden Sie sich im geöffneten Fenster bei LeanIX an.
settings-leanix-connected = Verbunden mit { $workspace }
settings-leanix-sign-in-ended = Ihre LeanIX-Anmeldung ist abgelaufen. Melden Sie sich erneut an, um weiterzumachen.
settings-leanix-sign-in-again = Erneut anmelden
settings-leanix-disconnect = Trennen…
settings-leanix-disconnect-title = LeanIX trennen?
settings-leanix-disconnect-body = Agenten verlieren die LeanIX-Werkzeuge, bis Sie wieder verbinden, und Ordin vergisst Ihre LeanIX-Anmeldung auf diesem Computer.
settings-leanix-disconnect-verb = Trennen
settings-leanix-recent-changes = Letzte Änderungen
settings-leanix-no-changes = Noch keine Änderungen.
settings-leanix-change-row = { $what } · { $state }
settings-leanix-change-kind-create-fact-sheet = { $name } anlegen
settings-leanix-change-kind-change-fact-sheet = { $name } ändern
settings-leanix-change-kind-copy-report = { $name } kopieren
settings-leanix-change-state-waiting-for-you = Wartet auf Sie
settings-leanix-change-state-applying = Wird ausgeführt
settings-leanix-change-state-applied = Ausgeführt
settings-leanix-change-state-rejected = Abgelehnt
settings-leanix-change-state-expired = Abgelaufen
settings-leanix-change-state-refused = Nicht angenommen
settings-leanix-change-state-not-sent = Nicht gesendet
settings-leanix-change-state-unknown-outcome = Unbekannt
settings-leanix-change-refused = LeanIX hat diese Änderung nicht angenommen.
settings-leanix-change-unknown = ordin kann nicht feststellen, ob LeanIX diese Änderung ausgeführt hat. Prüfen Sie es in LeanIX, bevor Sie erneut fragen.
settings-leanix-try-again = Erneut versuchen
