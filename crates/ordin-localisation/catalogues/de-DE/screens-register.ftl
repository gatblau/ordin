## Die Bildschirme des Architekturregisters (ScreensModule.md SM-RG-1 bis SM-RG-15). Wird nur von einem Build mit dem
## Schalter `register` angezeigt.

tree-architecture = Architektur
tree-architecture-show = Architekturansichten anzeigen
tree-architecture-hide = Architekturansichten ausblenden
register-heading = Architektur
register-tier-local = Ihr Entwurf
register-tier-shared = Geteilt, Stand: { $when }
register-tier-shared-never = Geteilt, noch nicht veröffentlicht
register-moment = { $day }, { $time }
register-tier-switch = Anzeigen
register-publish = Veröffentlichen
register-publish-open = Veröffentlichen…
register-publish-count = { $count ->
    [one] 1 Änderung veröffentlichen
   *[other] { $count } Änderungen veröffentlichen
}
register-menu = Weitere Aktionen
register-choose-one = Ein Register auswählen…
register-finish-first = Speichern oder verwerfen Sie zuerst, was hier geöffnet ist.
register-pull = Änderungen Ihres Teams holen

## Element list and card
register-list = Elemente
register-filter = Nach Name filtern
register-col-name = Name
register-col-type = Art
register-col-status = Status
register-col-state = Entwurf
register-sort = Sortieren nach { $column }
register-empty = Hier ist noch nichts.
register-more = Mehr anzeigen
register-state-new = Neu
register-state-clean = Veröffentlicht
register-state-edited = Geändert
register-state-deleted = Gelöscht
register-state-conflicting = Braucht eine Auswahl
register-card = Eintrag
register-card-menu = Aktionen für den Eintrag
register-show-dependencies = Abhängigkeiten anzeigen
register-card-fields = Details
register-card-extra = Zusatzfelder
register-card-lifecycle = Lebenszyklus
register-card-relations = Verknüpfungen
register-card-links = Verknüpfte Datensätze
register-card-provenance = Herkunft: { $source }
register-source-local = Sie
register-source-shared = das Team
register-source-connector = { $name }

## Core types
register-type-application = Anwendung
register-type-it-component = Technologiekomponente
register-type-business-capability = Geschäftsfähigkeit
register-type-process = Prozess
register-type-organisation = Organisation
register-type-data-object = Daten
register-type-interface = Schnittstelle
register-type-provider = Lieferant
register-type-technical-stack = Technologie-Stack
register-type-initiative = Initiative
register-type-objective = Ziel
register-type-platform = Plattform

## Values
register-status-active = Aktiv
register-status-archived = Archiviert
register-phase-plan = Planung
register-phase-phase-in = Einführung
register-phase-active = Aktiv
register-phase-phase-out = Auslaufen
register-phase-end-of-life = Ende der Lebensdauer
register-criticality-none = Keine Kritikalität
register-criticality-low = Niedrig
register-criticality-medium = Mittel
register-criticality-high = Hoch
register-criticality-mission-critical = Geschäftskritisch
register-ring-adopt = Übernehmen
register-ring-trial = Testen
register-ring-assess = Bewerten
register-ring-hold = Zurückstellen
register-quadrant-none = Kein Quadrant
register-quadrant-techniques = Verfahren
register-quadrant-tools = Werkzeuge
register-quadrant-platforms = Plattformen
register-quadrant-languages-and-frameworks = Sprachen und Frameworks
register-maturity-l0 = L0 Nicht vorhanden
register-maturity-l1 = L1 Anfänglich
register-maturity-l2 = L2 Wiederholbar
register-maturity-l3 = L3 Definiert
register-maturity-l4 = L4 Gesteuert
register-maturity-l5 = L5 Optimierend

register-fit-poor = Schlecht
register-fit-insufficient = Unzureichend
register-fit-adequate = Angemessen
register-fit-excellent = Hervorragend

## Names of the fields
register-field-description = Beschreibung
register-field-status = Status
register-field-subtype = Untertyp
register-field-owner-note = Verantwortlich
register-field-criticality = Kritikalität
register-field-radar-ring = Radar-Ring
register-field-radar-quadrant = Radar-Quadrant
register-field-radar-note = Radar-Notiz
register-field-maturity-current = Aktueller Reifegrad
register-field-maturity-target = Zielreifegrad
register-field-maturity-assessed-on = Reifegrad bewertet am
register-field-maturity-note = Reifegradnotiz
register-field-business-fit = Fachliche Passung
register-field-technical-fit = Technische Passung
register-field-fit-assessed-on = Passung bewertet am
register-field-fit-note = Passungsnotiz
register-field-start = Beginn
register-field-end = Ende

## Relation graph and matrix
register-graph = Verknüpfungen rund um { $name }
register-hops = Schritte
register-kind = Art der Verknüpfung
register-kind-all = Alle Arten
register-matrix = { $rows } nach { $columns }
register-matrix-rows = Zeilen
register-matrix-columns = Spalten
register-matrix-relations = Beziehungen
register-matrix-cell-shows = Zelle zeigt
register-matrix-relation = Beziehung
register-matrix-no-value = Kein Wert
register-matrix-not-related = Keine Beziehung
register-matrix-first-rows = Angezeigt werden die ersten 200 Zeilen und 200 Spalten
register-matrix-first-cells = Angezeigt werden die ersten 2.000 Zellen
register-relation-supports = Unterstützt
register-relation-uses = Nutzt
register-relation-provided-by = Bereitgestellt von
register-relation-consumed-by = Genutzt von
register-relation-owns = Besitzt
register-relation-changes = Ändert
register-relation-contributes-to = Trägt bei zu
register-relation-replaces = Ersetzt
register-relation-depends-on = Hängt ab von
register-relation-provides = Stellt bereit
register-relation-groups = Gruppiert
register-relation-accesses = Greift zu auf
register-relation-creates = Erzeugt
register-relation-carries = Trägt
register-relation-improves = Verbessert
register-relation-waits-for = Wartet auf

## Landscape map
register-landscape = Landschaftskarte
register-colour-by = Farbe nach
register-colour-criticality = Kritikalität
register-colour-application-count = Anzahl der Anwendungen
register-colour-it-component-count = Anzahl der Technologiekomponenten
register-colour-maturity-gap = Reifegradlücke
register-not-assessed = Nicht bewertet
register-class = { $from } bis { $to }

## Lifecycle timeline
register-timeline = Zeitleiste des Lebenszyklus

## Report figure
register-report = Bericht
register-report-inventory = Bestand
register-report-completeness = Vollständigkeit
register-report-lifecycle-horizon = Bald endend
register-report-duplication = Fähigkeiten mit mehr als einer Anwendung
register-figure-open = Die Einträge hinter { $label } anzeigen

## Change set review
register-review = Änderungen zum Veröffentlichen
register-review-message = Was sich geändert hat
register-review-none = Keine lokalen Änderungen.
register-keep-mine = Meine behalten
register-take-theirs = Die der anderen übernehmen
register-take-deletion = Auch hier entfernen
register-edit = Bearbeiten
register-refused = { $count ->
    [one] 1 Eintrag wurde von Ihrem Team geändert, seit Sie ihn zuletzt geholt haben. Es wurde nichts veröffentlicht.
   *[other] { $count } Einträge wurden von Ihrem Team geändert, seit Sie sie zuletzt geholt haben. Es wurde nichts veröffentlicht.
}
register-refused-problems = Wegen dieser Einträge wurde nichts veröffentlicht:
register-replaces-unreadable = Die geteilte Fassung lässt sich nicht lesen. Ihre tritt an ihre Stelle.

## Technology radar
register-radar = Technologieradar
register-as-of = Stand
register-compare-with = Vergleichen mit
register-radar-none = { $count ->
    [one] 1 Komponente hat keinen Ring
   *[other] { $count } Komponenten haben keinen Ring
}
register-move-new = Neu
register-move-moved-in = Neu aufgenommen
register-move-moved-out = Entfernt
register-move-unchanged = Unverändert

## Roadmap
register-roadmap = Fahrplan
register-from = Von
register-to = Bis
register-show-objectives = Ziele anzeigen
register-no-objective = Kein Ziel
register-undated = Ohne Datum
register-replaces = { $new } ersetzt { $old }

## Maturity assessment
register-maturity = Reifegradbewertung
register-target = Ziel { $level }
register-gap = Lücke { $gap }
register-assessed = Bewertet am { $date }
register-average = Durchschnitt je Stufe
register-average-level = Stufe { $level }: Wert { $current }, Lücke { $gap }

## Application portfolio
register-portfolio = Anwendungsportfolio
register-portfolio-invest = Investieren
register-portfolio-migrate = Migrieren
register-portfolio-tolerate = Tolerieren
register-portfolio-eliminate = Ausmustern
register-portfolio-fit = { $fit }: { $level }
register-portfolio-truncated = Die ersten 2.000 Anwendungen werden angezeigt

## Dependency map
register-dependencies = Abhängigkeiten von { $name }
register-steps = Schritte
register-downstream = Hängt ab von
register-upstream = Wird genutzt von
register-distance = { $distance ->
    [one] 1 Schritt
   *[other] { $distance } Schritte
}
register-spof = Einzelner Ausfallpunkt
register-nearest = Die nächsten 2.000 werden angezeigt

## Declare an extra field
register-declare-type = Für
register-declare-key = Name im Register
register-declare-label = Bezeichnung
register-declare-kind = Art des Werts
register-declare-values = Auswahlmöglichkeiten, eine pro Zeile
register-kind-string = Text
register-kind-enum = Auswahl
register-kind-number = Zahl
register-kind-date = Datum
register-kind-boolean = Ja oder nein

## Agent access (SM-RG-4)
register-access = Architektur
register-access-none = Kein Zugriff
register-access-read = Lesen
register-access-read-and-edit = Lesen und meinen Entwurf bearbeiten
register-access-read-edit-and-ask-to-publish = Lesen, bearbeiten und um Veröffentlichung bitten
register-report-landscape = Landschaft
register-report-changes = Änderungen im Zeitverlauf
register-report-radar = Technologieradar
register-report-roadmap = Fahrplan
register-report-maturity-gap = Reifegradlücken
register-report-dependency-impact = Abhängigkeiten
register-report-portfolio = Anwendungsportfolio
register-report-matrix = Matrix

## Connecting to a team, news and choices
register-newer = Ihr Team hat Änderungen veröffentlicht.
register-newer-get = Holen
register-confirming = Ordin prüft gerade, ob Ihre letzten Änderungen angekommen sind.
register-conflicts = { $count ->
    [one] 1 Eintrag braucht eine Entscheidung.
   *[other] { $count } Einträge brauchen eine Entscheidung.
}
register-conflicts-open = Auswählen, was bleibt
register-state-links = Verknüpfungen geändert
register-connect-choose = Ihre Teams
register-connect-team = { $team } auf { $server }
register-connect-none = Keiner Ihrer Teamserver bietet bisher ein geteiltes Register an.
register-connect-other = Ihr ganzer Entwurf wird zu den Änderungen, die Sie für dieses Team veröffentlichen.
register-connect-save = Verbinden
register-declaration-conflict = Jemand hat ein zusätzliches Feld anders angelegt als Sie. Legen Sie das Feld noch einmal an, um das zu klären.
register-conflict-deleted = Jemand hat diesen Eintrag gelöscht, oder Sie haben einen gelöscht, den andere geändert haben
register-conflict-link = Verknüpfung „{ $kind }“: { $field }
register-conflict-mine = Ihrer: { $value }
register-conflict-theirs = Der andere: { $value }
register-conflict-use = Das verwenden

## Adding and changing (SM-RG-13)
register-add-element = Element hinzufügen…
register-edit-element = Bearbeiten…
register-add-relation = Beziehung hinzufügen…
register-delete-element = Löschen…
register-card-close = Eintrag schließen
register-add-title = Element hinzufügen
register-edit-title = { $name } bearbeiten
register-form-save = Speichern
register-form-cancel = Abbrechen
register-form-basics = Grundlagen
register-form-parent = Teil von
register-form-top-level = Keines, es steht auf der obersten Ebene
register-form-model-hint = Eine Geschäftsfähigkeit auf der obersten Ebene, zu der andere gehören, ist ein Fähigkeitsmodell.
register-form-tags = Schlagwörter, durch Kommas getrennt
register-form-lifecycle = Lebenszyklus
register-form-none = Keine
register-form-yes = Ja
register-form-no = Nein
register-form-choose = Auswählen…
register-relation-kind = Beziehung
register-relation-other = Anderes Element
register-relation-out = { $name } – { $kind } – { $type }
register-relation-in = { $type } – { $kind } – { $name }
register-relation-remove = Beziehung zu { $name } entfernen
register-delete-ask = { $name } löschen?
register-delete-links = { $count ->
    [0] Sie hat keine Beziehungen.
    [one] Die 1 Beziehung wird mit gelöscht.
   *[other] Die { $count } Beziehungen werden mit gelöscht.
}
register-delete-confirm = Löschen

## Views with nothing to draw yet (SM-RG-12)
register-empty-how = Zum Hinzufügen wählen Sie „Element zu … hinzufügen“ im Menü ⋯ von Architektur oder bitten Ordin darum.
register-inventory-empty = Hier ist noch nichts. Jede Art von Element erscheint hier mit ihrer Anzahl.
register-landscape-empty = Noch keine Geschäftsfähigkeiten. Jede erscheint hier als Kasten mit den Anwendungen, die sie unterstützen.
register-portfolio-empty = Noch keine Anwendung hat zugleich eine fachliche und eine technische Passung. Jede, die beides hat, erscheint hier in ihrem Quadranten.
register-matrix-empty = Eine der beiden Arten hat noch keine Elemente, daher gibt es nichts zu vergleichen.
register-radar-empty = Hier hat noch keine Technologie einen Radar-Ring. Geben Sie einer Technologiekomponente einen Ring und einen Quadranten, dann erscheint sie hier, ob eine Anwendung sie nutzt oder nicht.
register-roadmap-empty = In diesem Zeitraum gibt es keine Initiativen. Eine Initiative mit Beginn und Ende erscheint hier als Balken.
register-maturity-empty = Noch keine Fähigkeit hat einen Reifegrad. Jede mit einem Wert erscheint hier mit Zielwert und Abstand.
register-maturity-how = Um eine zu bewerten, wählen Sie sie unten aus und dann Bearbeiten… in ihrem Eintrag.
register-dependencies-empty = Noch keine Abhängigkeiten. Anwendungen und Technik, die voneinander abhängen, erscheinen hier, durch Linien verbunden.
register-dependencies-none = Nichts hängt davon ab, und es hängt von nichts ab.
register-dependencies-how = Um eine Abhängigkeit hinzuzufügen, öffnen Sie den Eintrag eines Elements und wählen Sie im ⋯-Menü Beziehung hinzufügen….
register-overlap-empty = Noch nichts zu vergleichen. Diese Übersicht braucht Fähigkeiten, die Anwendungen, die sie unterstützen, und die Technik, die diese Anwendungen nutzen.
register-overlap-how = Um diese Verbindungen hinzuzufügen, öffnen Sie den Eintrag eines Elements und wählen Sie im ⋯-Menü Beziehung hinzufügen….
register-overlap-applications-empty = Noch nichts zu vergleichen. Diese Übersicht braucht Fähigkeiten und die Anwendungen, die sie unterstützen.

## Inventory, landscape map and matrix
register-group-business = Geschäft
register-group-applications = Anwendungen und Daten
register-group-technology = Technik
register-figure-count = { $label }: { $count }. Sie anzeigen
register-archived-count = { $count } archiviert
register-inventory-unused = Noch keine: { $types }
register-landscape-applications = Anwendungen, die { $name } unterstützen
register-count-applications = { $count ->
    [1] 1 Anwendung
   *[other] { $count } Anwendungen
}
register-count-components = { $count ->
    [1] 1 Komponente
   *[other] { $count } Komponenten
}
register-landscape-no-applications = Keine Anwendungen
register-and-more = und { $count } weitere
register-matrix-all = Alle

## Capability models and technology families (SM-RG-14)
register-model = Fähigkeitsmodell
register-model-all = Alle
register-family = Technologiefamilie
register-family-all = Alle
register-family-hint = Für einen Radar je Familie fügen Sie einen Technologie-Stack hinzu, zum Beispiel Daten, und verknüpfen die Technologiekomponenten, die er zusammenfasst.
register-radar-not-in-use = Noch nicht in Gebrauch

## Roadmap and maturity
register-objectives-all = Alle
register-today = Heute
register-maturity-assessed-count = bewertete Fähigkeiten
register-maturity-mean = Durchschnittswert
register-maturity-mean-gap = durchschnittlicher Abstand

## Dependency map screen
register-dependency-map = Abhängigkeitskarte
register-start-from = Ausgehen von
register-dependencies-read = Was davon abhängt, steht links; wovon es abhängt, steht rechts. Jeder Pfeil zeigt auf das, worauf man sich stützt.
register-dependencies-links = { $count ->
    [one] Die 1 Verbindung in Worten
   *[other] Die { $count } Verbindungen in Worten
}

## Overlap heat map
register-overlap = Überschneidungs-Heatmap
register-overlap-of = Anzeigen
register-overlap-technologies = Technologien
register-overlap-applications = Anwendungen
register-overlap-read = Jede Zahl gibt an, wie viele verschiedene Technologien einer Familie die Anwendungen hinter einer Fähigkeit nutzen. Zwei oder mehr sind eine Überschneidung.
register-overlap-read-applications = Jede Zahl gibt an, wie viele Anwendungen eine Fähigkeit unterstützen. Zwei oder mehr sind eine Überschneidung.
register-overlap-key = { $count ->
    [1] 1, keine Überschneidung
    [4] 4 oder mehr: Überschneidung
   *[other] { $count }: Überschneidung
}
register-overlap-no-family = Ohne Familie
register-overlap-cell = { $capability }, { $family }: { $count ->
    [one] 1 Technologie
   *[other] { $count } Technologien
}
register-overlap-nothing = Keine
register-overlap-truncated = Es wird der erste Teil der Übersicht angezeigt
register-report-technology-overlap = Technologie-Überschneidung

## Target architectures (SM-RG-16, SM-RG-17)
register-targets = Zielbilder
register-targets-all = Alle Zielbilder
register-targets-empty = Ein Zielbild beschreibt, wie ein Teil Ihrer Landschaft bis zu einem Termin aussehen soll. Legen Sie eins an, um zu sehen, was noch zu tun ist.
register-targets-how = Um eins anzulegen, wählen Sie das Plus oben auf diesem Bildschirm oder bitten Ordin, eins zu entwerfen.
register-target-one = Zielbild
register-target-add = Zielbild hinzufügen…
register-target-add-title = Zielbild hinzufügen
register-target-date = Zu erreichen bis
register-target-scope = Was es abdeckt
register-target-objectives = Ziele, denen es dient
register-target-leads-to = Eine Etappe auf dem Weg zu
register-target-state = Stand des Zielbilds
register-target-state-draft = Entwurf
register-target-state-agreed = Vereinbart
register-target-state-superseded = Ersetzt
register-target-fixed = Dieses Zielbild ist vereinbart, daher steht fest, was es verlangt. Setzen Sie es zurück auf Entwurf, um den Rest zu ändern.
register-target-agree = Als vereinbart markieren
register-target-redraft = Zurück auf Entwurf setzen
register-target-supersede = Als ersetzt markieren
register-target-stages = Etappen
register-target-done-of = { $done } von { $total } erledigt
register-target-counts = { $done } erledigt · { $planned } geplant · { $open } nicht geplant
register-target-timing = Probleme mit dem Zeitplan
register-timing-initiative-undated = { $other } ist für { $name } ausgewählt, hat aber kein Start- oder kein Enddatum.
register-timing-initiative-late = { $other } ist für { $name } ausgewählt, endet aber nach { $date }.
register-timing-dependent-left = { $name } soll ausgemustert werden, aber { $other } hängt noch davon ab.
register-timing-replacement-gap = { $name } endet, bevor { $other }, das es ersetzt, in Gebrauch genommen wird.
register-target-unassigned = Initiativen, die keinem vereinbarten Zielbild dienen
register-target-delete-lines = { $count ->
    [0] Es hat keine Zeilen.
    [one] Seine 1 Zeile wird mit gelöscht.
   *[other] Seine { $count } Zeilen werden mit gelöscht.
}
register-show-archived = Archivierte anzeigen
register-planning-archive = Archivieren
register-planning-review-on = Erneut ansehen am
register-review-on = Prüfung am { $date }
register-review-due = Prüfung war am { $date } fällig
register-planning-truncated = Die ersten 2.000 jeder Liste werden angezeigt
register-pick-none = Noch nichts zur Auswahl.

## The lines of a target (SM-RG-17)
register-lines-empty = Dieses Zielbild hat noch keine Zeilen. Jede Zeile legt fest, was mit einem Eintrag geschehen soll: behalten, einführen, ändern, ersetzen oder ausmustern.
register-lines-how = Um eine anzulegen, wählen Sie im ⋯-Menü des Zielbilds „Zeile hinzufügen…“.
register-line-add = Zeile hinzufügen…
register-line-add-title = Zeile hinzufügen
register-line-outcome = Was geschehen soll
register-outcome-keep = Behalten
register-outcome-introduce = Einführen
register-outcome-change = Ändern
register-outcome-replace = Ersetzen
register-outcome-retire = Ausmustern
register-line-about = Worum es in der Zeile geht
register-line-about-element = Ein Element Ihrer Architektur
register-line-about-relation = Eine Beziehung zwischen zwei Elementen
register-line-about-proposed = Noch nicht in Ihrer Architektur
register-line-item = Eintrag
register-line-replaced-by = Ersetzt durch
register-line-replacement = Ersatz
register-line-with = mit { $name }
register-line-wanted = Zu erreichender Reifegrad
register-line-note = Notiz
register-line-no-draft = Kein Zielbild ist ein Entwurf, daher kann keines eine neue Zeile aufnehmen. Legen Sie auf dem Bildschirm Zielbilder eins an.
register-line-met = Erledigt
register-line-planned = Geplant
register-line-not-planned = Nicht geplant
register-reason-no-dates = Keine Daten erfasst
register-reason-gone = Nicht mehr in Ihrer Architektur
register-line-initiatives = Initiativen
register-line-initiatives-title = Initiativen für { $name }
register-line-initiatives-hint = Die Zeile gilt als geplant, sobald Sie eine Initiative auswählen, die sie umsetzt.
register-line-suggested = Vorschlag: Sie ändert diesen Eintrag bereits
register-line-suggestions = { $count ->
    [one] 1 Vorschlag
   *[other] { $count } Vorschläge
}
register-line-choose = Initiativen auswählen…
register-line-done = Als erledigt markieren…
register-line-done-title = { $name } als erledigt markieren
register-line-done-on = Erledigt am
register-line-done-note = Was erledigt wurde
register-line-register = In Ihre Architektur übernehmen…
register-line-remove = Zeile entfernen

## Roadmap of a target (SM-RG-19)
register-roadmap-outside = Außerhalb dieser Daten: { $names }
register-roadmap-target-empty = Keine für dieses Zielbild gewählte Initiative fällt in diesen Zeitraum.
register-roadmap-target-how = Wählen Sie Initiativen für seine Zeilen auf dem Bildschirm Zielbilder oder erweitern Sie den Zeitraum.

## Reference patterns (SM-RG-18)
register-patterns = Referenzmuster
register-patterns-all = Alle Muster
register-patterns-empty = Ein Referenzmuster legt fest, welche Teile eine Anwendung einer bestimmten Art haben sollte. Legen Sie eins an, um zu sehen, welche Anwendungen davon abweichen.
register-patterns-how = Um eins anzulegen, wählen Sie das Plus oben auf diesem Bildschirm oder bitten Ordin, eins zu entwerfen.
register-pattern-add = Muster hinzufügen…
register-pattern-add-title = Muster hinzufügen
register-pattern-roles = { $count ->
    [one] 1 Rolle
   *[other] { $count } Rollen
}
register-pattern-followers = { $count ->
    [0] Keine Anwendung folgt ihm
    [one] 1 Anwendung folgt ihm
   *[other] { $count } Anwendungen folgen ihm
}
register-pattern-roles-heading = Rollen
register-roles-empty = Fügen Sie für jeden Teil, den eine Anwendung dieser Art braucht, einen Baustein hinzu und verbinden Sie die Bausteine dann.
register-pattern-applications = Anwendungen, die ihm folgen
register-pattern-no-applications = Noch keine Anwendung folgt diesem Muster.
register-pattern-archived = Dieses Muster ist archiviert, daher werden Anwendungen nicht dagegen geprüft.
register-pattern-follow = Anwendung hinzufügen…
register-pattern-follow-title = Anwendung zu { $name } hinzufügen
register-pattern-unfollow = Aus diesem Muster entfernen
register-pattern-delete-with = Seine Rollen, die Anwendungen, die ihm folgen, und deren Ausnahmen werden mit gelöscht. Die Anwendungen selbst bleiben erhalten.
register-role-add = Baustein hinzufügen…
register-role-add-title = Baustein hinzufügen
register-role-remove = Baustein entfernen
register-role-need = Benötigt
register-role-required = Erforderlich
register-role-optional = Optional
register-role-expects = Besetzt durch
register-role-approved = Genehmigt
register-role-family-hint = Ein anderes Mitglied derselben Gruppe gilt als nicht genehmigt. Ohne Gruppe gilt es als fehlend.
register-role-met = Erfüllt
register-role-not-approved = Nicht genehmigt
register-role-missing = Fehlt
register-role-not-used = Nicht verwendet
register-role-exception = Ausnahme bis { $date }
register-role-no-elements = Kein Element besetzt diese Rolle.
register-role-of = { $role } von { $pattern }
register-role-to-target = Zu einem Zielbild hinzufügen…
register-exception-record = Ausnahme erfassen…
register-exception-remove = Ausnahme entfernen
register-exception-title = Ausnahme: { $role } für { $application }
register-exception-reason = Begründung
register-exception-ends = Akzeptiert bis

## A pattern as a picture (SM-RG-21, SM-RG-22)
register-pattern-picture = Bild von { $name }
register-pattern-show-for = Anzeigen für
register-pattern-show-itself = Das Muster
register-block-kind = Art des Bausteins
register-block-application = Die Anwendung
register-block-application-inside = die Anwendung
register-block-service = Dienst
register-block-screen = Bildschirm
register-block-data-store = Datenspeicher
register-block-queue = Warteschlange
register-block-gateway = Gateway
register-block-sign-in = Anmeldung
register-block-outside = Externes System
register-block-apart = Noch nicht verbunden
register-block-connect = Verbinden mit…
register-block-move = Verschieben
register-block-moving = { $name } steht in Spalte { $column }, Zeile { $row }. Die Pfeiltasten verschieben den Baustein, die Eingabetaste behält den Platz bei und Escape setzt ihn zurück.
register-block-remove-ask = Baustein { $name } entfernen?
register-block-remove-with = Mit entfernt: { $items }.
register-count-links = { $count ->
    [one] 1 Verbindung
   *[other] { $count } Verbindungen
}
register-count-exceptions = { $count ->
    [one] 1 Ausnahme
   *[other] { $count } Ausnahmen
}
register-link-calls = ruft auf
register-link-sends-events = sendet Ereignisse an
register-link-stores-in = speichert Daten in
register-link-runs-on = läuft auf
register-link-words-calls = { $from } → { $to }: ruft auf
register-link-words-sends-events = { $from } → { $to }: sendet Ereignisse an
register-link-words-stores-in = { $from } → { $to }: speichert Daten in
register-link-words-runs-on = { $from } → { $to }: läuft auf
register-link-labelled = { $words } ({ $label })
register-links-in-words = Verbindungen in Worten
register-link-add-title = Zwei Bausteine verbinden
register-link-edit-title = Verbindung ändern
register-link-from = Von
register-link-to = Zu
register-link-how = Wie
register-link-label = Beschriftung
register-link-turn = Umdrehen
register-link-remove = Verbindung entfernen
register-picture-tidy = Aufräumen
register-picture-drag = Ziehen Sie einen Baustein, um ihn zu verschieben. Ziehen Sie vom Rand eines Bausteins zu einem anderen, um sie zu verbinden.
register-picture-legend = Bedeutung der Formen und Linien
register-zoom-in = Vergrößern
register-zoom-out = Verkleinern
register-zoom-fit = Einpassen
register-enlarge = Vergrößern
register-enlarge-close = Schließen

## A target as a picture (SM-RG-23)
register-target-picture = Bild von { $name }
register-target-show = Anzeigen
register-target-show-today = Heute
register-target-show-target = Ziel
register-target-show-both = Beides
register-target-show-context = Zeigen, womit sie verbunden sind
register-target-first = Die ersten 150 Einträge werden angezeigt
register-target-column-business = Geschäft
register-target-column-applications = Anwendungen
register-target-column-technology = Daten und Technologie
register-target-outcome-keep = Behalten
register-target-outcome-introduce = Neu
register-target-outcome-change = Ändern
register-target-outcome-replace = Ersetzt
register-target-outcome-retire = Stillgelegt
register-target-outcome-done = { $outcome } · Erledigt
register-target-new-replaces = Neu, ersetzt { $name }
register-target-context = Nicht Teil dieses Zielbilds
register-target-link = { $from } → { $to }: { $kind }
register-target-taken-over = Übernommen von { $name }
register-target-taken = Übernommen vom ersetzten Eintrag
register-target-only-today = Nur heute
register-target-only-target = Nur im Zielbild
register-in-words = In Worten

## The roadmap's order and frames (SM-RG-25)
register-roadmap-show-changes = Zeigen, was jede ändert
register-roadmap-changes = { $count ->
    [one] Ändert 1 Eintrag
   *[other] Ändert { $count } Einträge
}
register-also-changed = Wird auch geändert von { $names }
register-waits-for = Wartet auf { $name }
register-waits-clash = Beginnt, bevor { $name } endet
register-waits-undated = Wartet auf { $name }, ohne Enddatum
register-waits-outside = Wartet auf { $name }, außerhalb dieses Zeitraums
register-initiative-waits = Wartet auf…
register-initiative-changes = Hinzufügen, was sie ändert…
register-relation-ends-before = Muss enden vor

## The history of a maturity score (SM-RG-26)
register-maturity-key-target = Ziel
register-maturity-key-earlier = Frühere Bewertung
register-maturity-up = Gestiegen von { $level } seit { $date }
register-maturity-down = Gesunken von { $level } seit { $date }
register-maturity-first = Erstmals bewertet am { $date }
register-maturity-history = Früher: { $scores }

## Settings › Architecture register (SM-RG-27)
register-settings-team = Ihr Team
register-settings-alone = Ihr Register liegt nur auf diesem Computer.
register-settings-connected = Verbunden mit { $team } auf { $server }.
register-settings-connected-away = Verbunden mit einem Team, dessen Server gerade nicht erreichbar ist.
register-settings-change = Team wechseln…
register-settings-no-server = Verbinden Sie zuerst einen Teamserver.
register-settings-open-servers = Server öffnen
register-settings-fields = Eigene Felder, die jeder Eintrag dieser Art enthalten kann.
register-field-add = Feld hinzufügen…
register-field-add-title = Feld hinzufügen
register-field-values = Auswahlmöglichkeiten
register-field-values-held = Bisherige Auswahl: { $values }
register-field-values-more = Weitere Auswahlmöglichkeiten, eine pro Zeile
register-field-use = Verwendung
register-field-used = { $count ->
    [0] Nicht verwendet
    [one] Von 1 Eintrag verwendet
   *[other] Von { $count } Einträgen verwendet
}
register-field-remove = Entfernen…
register-field-remove-title = Feld { $name } entfernen?
register-field-remove-body = Kein Eintrag verwendet es, daher ändert sich sonst nichts.
register-field-remove-verb = Feld entfernen
register-form-extra-hint = Eigene Felder können Sie unter Einstellungen › Architekturregister hinzufügen.

## Sharing with a team, without a server (SM-RG-63, SM-RG-67, SM-RG-68)
register-unread = { $count ->
    [one] 1 geteilter Eintrag konnte nicht gelesen werden.
   *[other] { $count } geteilte Einträge konnten nicht gelesen werden.
}
register-unread-title = Geteilte Einträge, die nicht gelesen werden konnten
register-unread-why = Warum
register-unread-back = Zurück zu Architektur
register-unread-hint = Die letzte gute Fassung bleibt erhalten, sofern es eine gibt. Um einen Eintrag zu ersetzen, ändern Sie ihn hier und veröffentlichen Sie ihn, oder fragen Sie die Person, die die Datei geändert hat.
register-shared-here = In diesem Arbeitsbereich geteilt
register-sharing = Teilen mit Ihrem Team
register-sharing-alone = Dieses Register liegt nur auf diesem Computer.
register-sharing-place = Geteilt in { $place }.
register-sharing-as-of = Stand: { $when }.
register-sharing-never = Noch nicht veröffentlicht.
register-sharing-read-only = Sie können es lesen, aber nicht ändern.
register-sharing-change = Ort ändern…
register-sharing-stop = Teilen beenden…
register-sharing-stop-title = { $name } nicht mehr teilen?
register-sharing-stop-body = Es bleibt mit allen Einträgen auf diesem Computer. Das Register Ihres Teams bleibt, wie es ist.
register-sharing-stop-verb = Teilen beenden
register-share = Mit Ihrem Team teilen…
register-share-title = { $name } mit Ihrem Team teilen
register-team-share-title = Diese Architektur mit Ihrem Team teilen
register-team-share-what = Sie wird in { $place } abgelegt, dem Repository dieses Team-Arbeitsbereichs, und wie der übrige Arbeitsbereich mit Ihrem Team auf gleichem Stand gehalten. Alle, die das Repository öffnen können, können sie lesen.
register-team-share-verb = Teilen
register-only-here = Nur auf diesem Computer. Ihr Team kann sie nicht sehen.
register-only-here-waits = Vorerst nur auf diesem Computer. Ordin verbindet sie gerade mit dem Repository Ihres Teams.
register-on-its-way = { $count ->
    [one] 1 Änderung ist auf dem Weg zu Ihrem Team.
   *[other] { $count } Änderungen sind auf dem Weg zu Ihrem Team.
}
register-held = { $count ->
    [one] 1 Änderung konnte nicht zu Ihrem Team gelangen.
   *[other] { $count } Änderungen konnten nicht zu Ihrem Team gelangen.
}
register-held-open = Anzeigen, welche
register-team-share-gets = Sie erhalten, was dort ist, und Ihr Team erhält Ihres.
register-unseen = { $count ->
    [one] 1 Änderung, die Ihr Team noch nicht sieht.
   *[other] { $count } Änderungen, die Ihr Team noch nicht sieht.
}
register-team-share-also = Sie wird auch in { $workspaces } verwendet. Ihr Team wird alles darin sehen, auch was dort hinzugefügt wurde.
register-share-address = Wo Ihr Team es aufbewahrt
register-share-address-hint = Die Adresse eines Repositorys auf GitHub oder GitLab. Ordin legt das Register dort ganz oben im Ordner architecture-register ab. Ein Repository enthält ein geteiltes Register, und alle, die das Repository öffnen können, können es lesen.
register-share-known = Repositorys der Team-Arbeitsbereiche
register-share-look = Nachsehen
register-share-working = Das Register wird geholt. Das erste Mal kann es einige Minuten dauern.
register-share-empty = { $place } enthält noch kein Register. Ihres wird dort sein, sobald Sie veröffentlichen.
register-share-holds = { $count ->
    [one] An diesem Ort liegt das Register { $name } mit 1 Eintrag.
   *[other] An diesem Ort liegt das Register { $name } mit { $count } Einträgen.
}
register-share-gets = { $count ->
    [0] Sie erhalten sie.
    [one] Sie erhalten sie. Ihr eigener Eintrag bleibt, damit Sie ihn veröffentlichen können.
   *[other] Sie erhalten sie. Ihre eigenen { $count } Einträge bleiben, damit Sie sie veröffentlichen können.
}
register-share-offer = Den Personen anbieten, die { $workspace } öffnen

## Export, import and delete (SM-RG-28)
register-export = Exportieren…
register-export-title = Ihre Architektur exportieren
register-export-name = { $register } { $date }
register-export-file = Dateiname
register-export-hint = Die Datei enthält Ihr ganzes Register in lesbarer Form. Bewahren Sie sie auf wie jedes andere Ihrer Dokumente.
register-export-draft = Sie enthält Ihren Entwurf, nicht das gemeinsame Register.
register-export-verb = Exportieren
register-export-done = { $count ->
    [one] 1 Eintrag in { $file } gespeichert.
   *[other] { $count } Einträge in { $file } gespeichert.
}
register-import = Importieren…
register-import-title = Registerdatei importieren
register-import-made = Die Datei wurde am { $date } erstellt.
register-import-counts = { $added } neu · { $changed } geändert · { $same } gleich
register-import-update = { $count ->
    [one] Auch den geänderten Eintrag aktualisieren
   *[other] Auch die { $count } geänderten Einträge aktualisieren
}
register-import-keeps = Ein Import löscht nichts.
register-import-new = Neu
register-import-changed = Geändert
register-import-refused = { $count ->
    [one] 1 Eintrag kann nicht importiert werden
   *[other] { $count } Einträge können nicht importiert werden
}
register-import-verb = { $count ->
    [one] 1 Eintrag importieren
   *[other] { $count } Einträge importieren
}
register-import-done = { $count ->
    [one] 1 Eintrag importiert.
   *[other] { $count } Einträge importiert.
}
register-import-show = Änderungen anzeigen
register-delete-many = Löschen…
register-delete-title = Aus { $register } löschen
register-delete-which = Was gelöscht wird
register-delete-scope-items = Ausgewählte Einträge
register-delete-scope-kinds = Ganze Arten
register-delete-scope-everything = Alles
register-delete-all-shown = Alle angezeigten auswählen
register-delete-counts = Löscht { $items }
register-delete-count-elements = { $count ->
    [one] 1 Element
   *[other] { $count } Elemente
}
register-delete-count-relations = { $count ->
    [one] 1 Beziehung
   *[other] { $count } Beziehungen
}
register-delete-count-planning = { $count ->
    [one] 1 Teil von Zielbildern und Mustern
   *[other] { $count } Teile von Zielbildern und Mustern
}
register-delete-count-fields = { $count ->
    [one] 1 Zusatzfeld
   *[other] { $count } Zusatzfelder
}
register-delete-nothing = Es gibt nichts zu löschen.
register-delete-choose = Es ist noch nichts ausgewählt.
register-delete-too-many = Wählen Sie höchstens 2.000 Einträge auf einmal oder ganze Arten.
register-delete-export = Zuerst exportieren…
register-delete-team = Das Register Ihres Teams ändert sich erst, wenn Sie veröffentlichen.
register-delete-team-in-step = Es wird auch für Ihr Team gelöscht.
register-delete-stale = Das Register hat sich inzwischen geändert. Dies sind die neuen Zahlen.
register-delete-verb = { $count ->
    [one] 1 Eintrag löschen
   *[other] { $count } Einträge löschen
}
register-delete-ask-many = { $count ->
    [one] 1 Eintrag aus { $register } löschen?
   *[other] { $count } Einträge aus { $register } löschen?
}
register-delete-type = Um alles zu löschen, geben Sie { $count } ein
register-delete-done = { $count ->
    [one] 1 Eintrag gelöscht.
   *[other] { $count } Einträge gelöscht.
}
register-publish-part = Veröffentlicht { $part } von { $total } Änderungen. Veröffentlichen Sie erneut für den Rest.

## The register as a PDF (SM-RG-29)
register-save-pdf = Als PDF speichern…
register-save-report = Architekturbericht als PDF speichern…
register-pdf-saving = PDF wird gespeichert…
register-pdf-saved = In { $file } gespeichert.
register-save-png = Als PNG speichern…
register-save-drawio = Für draw.io speichern…
register-picture-too-large = Dieses Bild ist zu groß für PNG. Speichern Sie es für draw.io oder als PDF.
register-pdf-nothing = Hier gibt es noch nichts zu speichern.
register-doc-applications = Anwendungen
register-doc-technology = Technologie
register-doc-group = Gruppe
register-doc-number = Anzahl
register-doc-place = Richtung und Entfernung
register-doc-landscape-says = Jeder Kasten ist eine Fähigkeit mit den Anwendungen, die sie unterstützen. Ein Kasten in einem anderen gehört zu ihm.
register-doc-radar-says = Jede Nummer ist eine Technologiekomponente, die in der Tabelle darunter genannt ist. Die Ringe reichen von „Übernehmen“ in der Mitte bis „Zurückstellen“ am Rand.
register-doc-portfolio-says = Jede Markierung ist eine Anwendung mit ihrer Nummer aus der Tabelle darunter. Ihre Form zeigt die Kritikalität.
register-doc-overlap-says = Jedes Feld enthält seine Zahl. Die Farbe zeigt, ob es 1, 2 bis 3 oder 4 und mehr sind. Die Tabelle darunter enthält dieselben Zahlen.
register-doc-roadmap-says = Jeder Rahmen ist eine Initiative mit dem, was sie ändert. Ein Pfeil führt von einer Initiative zu einer, die auf sie wartet.
register-doc-maturity-says = Der Balken ist die jetzige Bewertung, die doppelte Marke das Ziel und die hohle Marke eine frühere Bewertung.
register-doc-picture-says = Die Blöcke und Verbindungen des Bildes sind darunter in Worten aufgeführt.

## Targets and patterns among the changes to publish (SM-RG-20)
register-change-target = Zielbild: { $name }
register-change-target-line = Zeile des Zielbilds: { $outcome } { $name }
register-change-pattern = Muster: { $name }
register-change-pattern-role = Rolle im Muster: { $name }
register-change-pattern-following = Folgt einem Muster: { $application } folgt { $pattern }
register-change-pattern-exception = Musterausnahme: { $role } für { $application }
register-change-pattern-link = Verbindung: { $from } zu { $to }
register-change-principle = Grundsatz: { $name }
register-change-principle-assessment = Bewertung eines Grundsatzes: { $element }, { $principle }
register-change-principle-exception = Grundsatzausnahme: { $element }, { $principle }

## The register file and the PDF (DSK-RG-4, DSK-RG-5)
register-import-pick = Eine Registerdatei auswählen
register-import-filter = Registerdateien
register-pdf-part = { $part } von { $parts }

## DSK-RG-7
register-first-name = Meine Architektur

## Named registers (SM-RG-31 to SM-RG-33, SM-RG-37)
register-also-in = Auch verwendet in { $workspaces }
register-used-in = Verwendet in { $workspaces }
register-unused = In keinem Arbeitsbereich verwendet
register-workspaces-away = { $count ->
    [one] 1 Arbeitsbereich, der archiviert oder im Papierkorb ist
   *[other] { $count } Arbeitsbereiche, die archiviert oder im Papierkorb sind
}
register-elements = { $count ->
    [one] 1 Element
   *[other] { $count } Elemente
}
register-first-question = Welches Register verwendet dieser Arbeitsbereich?
register-first-hint = Alles, was Sie hier hinzufügen oder ändern, geht in das Register, das Sie wählen. Sie können das später ändern.
register-first-new = Ein neues Register
register-first-use = Dieses Register verwenden
register-registers = Register wechseln…
register-registers-title = Register wechseln
register-registers-moves = Änderungen in diesem Arbeitsbereich gehen künftig an { $name }. Die Agenten hier behalten ihre Zugriffsstufe, für dieses Register.
register-registers-hint = Wählen Sie ein Register, um sein Team und seine zusätzlichen Felder zu sehen.
register-registers-empty = Sie haben noch kein Register. Ein neues ist leer, und jeder Arbeitsbereich kann es verwenden.
register-registers-elements = Elemente
register-registers-workspaces = Arbeitsbereiche
register-new = Neues Register…
register-new-title = Neues Register
register-rename = Umbenennen…
register-rename-title = { $name } umbenennen
register-team-taken = Verwendet von { $name }
register-delete-register-title = { $name } löschen
register-delete-register-verb = Dieses Register löschen
register-delete-register-unpublished = { $count ->
    [one] 1 Änderung ist nicht veröffentlicht.
   *[other] { $count } Änderungen sind nicht veröffentlicht.
}
register-delete-register-team = Das Register Ihres Teams bleibt, wie es ist.
register-delete-register-type = Geben Sie zum Löschen { $name } ein

## Copying from another register, and which register a page is for (SM-RG-50 to SM-RG-53)
register-copy = Aus einem anderen Register kopieren…
register-copy-title = In { $register } kopieren
register-copy-verb = Kopieren
register-copy-from = Von
register-copy-choose = Register auswählen
register-copy-chosen = { $count ->
    [0] Noch nichts ausgewählt.
    [one] 1 ausgewählt. Daraus wird ein neuer Eintrag in { $register }, auch wenn es dort schon einen mit demselben Namen gibt. Spätere Änderungen an der einen Seite erreichen die andere nicht.
   *[other] { $count } ausgewählt. Daraus werden neue Einträge in { $register }, auch wenn es dort schon einen mit demselben Namen gibt. Spätere Änderungen an der einen Seite erreichen die andere nicht.
}
register-copy-most = Höchstens 100 auf einmal
register-copy-no-patterns = Dieses Register hat keine Referenzmuster.
register-copy-no-principles = Dieses Register hat keine Architekturgrundsätze.
register-copy-no-elements = Dieses Register hat keine Elemente.
register-copied = { $count ->
    [one] 1 Eintrag in { $register } kopiert.
   *[other] { $count } Einträge in { $register } kopiert.
}
register-left-out = Weggelassen, weil es zu { $register } gehört:
register-left-field = { $on }: das zusätzliche Feld { $name }
register-left-approved = { $on }: das freigegebene Element { $name }
register-left-family = { $on }: die Familie { $name }
register-left-parent = { $on }: das übergeordnete Element { $name }
register-left-objective = { $on }: das Ziel { $name }
register-left-pattern = { $on }: das Referenzmuster { $name }
register-left-initiative = { $on }: die Initiative { $name }
register-left-clash = { $on }: der Konflikt mit { $name }
register-left-assessments = { $count ->
    [one] { $on }: 1 Bewertung
   *[other] { $on }: { $count } Bewertungen
}
register-left-exceptions = { $count ->
    [one] { $on }: 1 Ausnahme
   *[other] { $on }: { $count } Ausnahmen
}
register-import-from = Aus dem Register { $register }
register-import-into = In { $register }
register-pdf-title = { $view } · { $register }
register-access-for = Für die Architektur dieses Arbeitsbereichs.

## Architecture principles (SM-RG-38 to SM-RG-41)
register-principles = Architekturgrundsätze
register-principles-about = Regeln dafür, wie Ihre Architektur gebaut und geändert wird. Was Ordin in diesem Arbeitsbereich für Sie entscheidet, legen Sie im Menü des Arbeitsbereichs unter „Grundsätze…“ fest.
register-principles-all = Alle Grundsätze
register-principles-empty = Ein Architekturgrundsatz ist eine Regel, die Ihre Systeme einhalten sollen.
register-principles-how = Legen Sie einen an, um zu sehen, welche das tun.
register-principles-many = Sie haben { $count } vereinbarte Grundsätze. 10 bis 20 lassen sich leichter anwenden.
register-principles-show-retired = Zurückgezogene anzeigen
register-principles-in-agreed = Vereinbart ({ $count })
register-principles-in-draft = Entwürfe ({ $count })
register-principles-in-retired = Zurückgezogen ({ $count })
register-principles-order = Reihenfolge
register-principles-must-first = Muss zuerst
register-principles-should-first = Soll zuerst
register-principle-add = Grundsatz hinzufügen…
register-principle-add-title = Grundsatz hinzufügen
register-principle-one = Grundsatz
register-principle-area = Bereich
register-principle-area-general = Allgemein
register-principle-area-business = Geschäft
register-principle-area-product = Produkt
register-principle-area-application = Anwendung
register-principle-area-data = Daten
register-principle-area-technology = Technologie
register-principle-area-security = Sicherheit
register-principle-area-governance = Steuerung
register-principle-strength = Verbindlichkeit
register-principle-strength-must = Muss
register-principle-strength-should = Soll
register-principle-strength-must-says = Muss: Eine Abweichung braucht eine Ausnahme
register-principle-strength-should-says = Soll: Eine Abweichung braucht eine Begründung
register-principle-state = Stand des Grundsatzes
register-principle-state-draft = Entwurf
register-principle-state-agreed = Vereinbart
register-principle-state-retired = Zurückgezogen
register-principle-agreed-on = Vereinbart am { $date }
register-principle-statement = Aussage
register-principle-why = Warum
register-principle-practice = Was das in der Praxis bedeutet
register-principle-lines = Eins pro Zeile
register-principle-test = Wie er geprüft wird
register-principle-applies = Gilt für
register-principle-tags = Nur mit diesen Schlagwörtern
register-principle-tags-hint = Durch Kommas getrennt
register-principle-more = Mehr
register-principle-code = Kürzel
register-principle-sources = Quellen
register-principle-objectives = Ziele, denen er dient
register-principle-objectives-none = Hier gibt es noch keine Ziele.
register-principle-objectives-how = Ziele sind Elemente Ihrer Architektur. Um ein neues anzulegen, wählen Sie „Element hinzufügen…“ im Menü ⋯ von Architektur, mit dem Typ Ziel.
register-principle-patterns = Muster, die ihn umsetzen
register-principle-initiatives = Initiativen, die ihn umsetzen
register-principle-clashes = Steht im Konflikt mit
register-principle-clash-note = Wie das zu lösen ist
register-principle-clash-add = Konflikt hinzufügen
register-principle-clash-remove = Diesen Konflikt entfernen
register-principle-guidance = Nur Orientierung
register-principle-guidance-says = Nur Orientierung. Ihre Systeme werden nicht dagegen geprüft.
register-principle-fixed = Dieser Grundsatz ist vereinbart. Setzen Sie ihn auf Entwurf zurück, um seinen Wortlaut zu bearbeiten.
register-principle-same-code = Dasselbe Kürzel wie { $names }
register-principle-count-departs = { $count ->
    [one] 1 weicht ab
   *[other] { $count } weichen ab
}
register-principle-count-departs-explained = { $count ->
    [one] 1 weicht begründet ab
   *[other] { $count } weichen begründet ab
}
register-principle-count-accepted = { $count } akzeptiert
register-principle-count-not-assessed = { $count } nicht bewertet
register-principle-count-not-relevant = { $count } nicht relevant
register-principle-count-follows = { $count ->
    [one] 1 hält ihn ein
   *[other] { $count } halten ihn ein
}
register-principle-by-agent = { $count ->
    [one] 1 davon wurde von einem Agenten bewertet
   *[other] { $count } davon wurden von einem Agenten bewertet
}
register-principle-stand = Wie Ihre Systeme dastehen
register-principle-show = Anzeigen
register-principle-show-departures = Abweichungen
register-principle-show-not-assessed = Nicht bewertet
register-principle-show-all = Alle
register-principle-none-fit = In Ihrer Architektur gibt es nichts, wofür dieser Grundsatz gilt.
register-principle-none-shown = Hier gibt es nichts anzuzeigen.
register-principle-first = Die ersten 2.000 werden angezeigt.
register-principle-not-yet = Die Prüfung beginnt, wenn der Grundsatz vereinbart ist.
register-principle-col-item = Element
register-principle-col-result = Ergebnis
register-principle-col-note = Notiz oder Begründung
register-principle-col-date = Datum
register-principle-result-follows = Hält ihn ein
register-principle-result-not-relevant = Nicht relevant
register-principle-result-accepted = Akzeptiert bis { $date }
register-principle-result-departs = Weicht ab
register-principle-result-departs-explained = Weicht begründet ab
register-principle-result-not-assessed = Nicht bewertet
register-principle-exception-ended = Ausnahme endete am { $date }
register-principle-agent = Von einem Agenten
register-principle-earlier = Für einen früheren Wortlaut abgegeben
register-principle-suggested = Vorschlag: hält ihn ein, weil { $pattern } erfüllt ist
register-principle-twice = Zweimal bewertet
register-principle-assessed-on = Bewertet am { $date }
register-principle-changed-on = Element zuletzt geändert am { $date }
register-principle-agree = Als vereinbart markieren
register-principle-to-draft = Auf Entwurf zurücksetzen
register-principle-retire = Als zurückgezogen markieren
register-count-assessments = { $count ->
    [one] 1 Bewertung
   *[other] { $count } Bewertungen
}
register-assess = Bewerten…
register-assess-title = { $element } bewerten: { $principle }
register-assess-follows = Als eingehalten bestätigen
register-assess-confirm = Bestätigen
register-assess-remove = Bewertung entfernen
register-assess-remove-second = Die zweite entfernen
register-exception-edit = Ausnahme bearbeiten…
register-principle-exception-title = Ausnahme für { $element }: { $principle }
register-principle-exception-ends = Letzter Tag
register-principle-exception-initiative = Initiative, die sie beendet
register-principle-departs-from = Weicht ab von { $principle }

## Architecture principles elsewhere (SM-RG-42)
register-card-principles = Grundsätze
register-card-serving = Grundsätze, die ihm dienen
register-departures = Abweichungen von Grundsätzen
register-departure = { $element } weicht ab von { $principle }.

## Import from LeanIX (SM-CI-1 to SM-CI-7)
register-leanix = Aus LeanIX importieren…
register-leanix-title = Aus LeanIX importieren
register-leanix-what = Kopiert Elemente aus Ihrem LeanIX-Arbeitsbereich { $workspace } in { $register }. In LeanIX wird nichts geändert.
register-leanix-which = Was übernommen wird
register-leanix-read = LeanIX lesen
register-leanix-settings = Einstellungen öffnen
register-leanix-starting = LeanIX wird gelesen…
register-leanix-reading = { $types } werden gelesen: { $read } von { $total }
register-leanix-reading-types = { $types } werden gelesen
register-leanix-stop = Anhalten
register-leanix-types-application = Anwendungen
register-leanix-types-it-component = Technologiekomponenten
register-leanix-types-business-capability = Geschäftsfähigkeiten
register-leanix-types-organisation = Organisationen
register-leanix-types-data-object = Daten
register-leanix-types-interface = Schnittstellen
register-leanix-types-provider = Lieferanten
register-leanix-types-technical-stack = Technologie-Stacks
register-leanix-types-initiative = Initiativen
register-leanix-types-objective = Ziele
register-leanix-types-platform = Plattformen
register-leanix-first = Die ersten { $shown } von { $total }.
register-leanix-both = Auf beiden Seiten geändert
register-leanix-both-hint = Sie und LeanIX haben diese Werte geändert. Ihrer bleibt, sofern Sie nicht den von LeanIX wählen.
register-leanix-theirs = Der von LeanIX: { $value }
register-leanix-theirs-all = Überall den Wert von LeanIX verwenden
register-leanix-mine-all = Alle meine Werte behalten
register-leanix-gone = Nicht mehr in LeanIX
register-leanix-gone-hint = Diese bleiben in Ihrem Register, sofern Sie sie nicht ankreuzen.
register-leanix-gone-access = Ein Element kann auch fehlen, weil Sie es in LeanIX nicht sehen dürfen.
register-leanix-gone-all = Alle diese ebenfalls löschen
register-leanix-link = Verknüpfung: { $name }
register-leanix-deleted = Hier früher gelöscht
register-leanix-deleted-hint = Sie haben diese gelöscht. Sie kommen nur zurück, wenn Sie sie ankreuzen.
register-leanix-deleted-all = Alle diese zurückholen
register-leanix-rows = Neu und geändert
register-leanix-not = Nicht übernommen
register-leanix-valid-from = Gültig ab
register-leanix-valid-to = Gültig bis
register-leanix-not-type-not-in-leanix = { $name }: Ihr LeanIX-Arbeitsbereich hat diesen Typ nicht.
register-leanix-not-type-has-no-place = { $count ->
    [one] { $name }: 1 Element. Ihr Register hat diesen Typ nicht.
   *[other] { $name }: { $count } Elemente. Ihr Register hat diesen Typ nicht.
}
register-leanix-not-parent-has-no-place = { $count ->
    [one] { $name }: 1 Element ist in LeanIX Teil eines anderen. Ihr Register hält das für diesen Typ nicht fest.
   *[other] { $name }: { $count } Elemente sind in LeanIX Teil eines anderen. Ihr Register hält das für diesen Typ nicht fest.
}
register-leanix-not-other-end-not-here = { $count ->
    [one] { $name }: 1 Verknüpfung führt zu einem Element, das hier nicht vorhanden ist.
   *[other] { $name }: { $count } Verknüpfungen führen zu Elementen, die hier nicht vorhanden sind.
}
register-leanix-not-value-unknown = { $count ->
    [one] { $name }: 1 Element hat einen Wert, den Ihr Register nicht kennt.
   *[other] { $name }: { $count } Elemente haben einen Wert, den Ihr Register nicht kennt.
}
register-leanix-not-shortened = { $count ->
    [one] { $name }: 1 Text war zu lang und ist gekürzt.
   *[other] { $name }: { $count } Texte waren zu lang und sind gekürzt.
}
register-leanix-not-relations = { $count ->
    [one] Verknüpfungen 1 weiterer Art, die Ihr Register nicht hat.
   *[other] Verknüpfungen { $count } weiterer Arten, die Ihr Register nicht hat.
}
register-leanix-same-name = { $count ->
    [one] 1 neues Element heißt wie ein Element, das Sie bereits haben. Es wird daneben hinzugefügt.
   *[other] { $count } neue Elemente heißen wie ein Element, das Sie bereits haben. Sie werden daneben hinzugefügt.
}
register-leanix-count-items = { $count ->
    [one] 1 Element
   *[other] { $count } Elemente
}
register-leanix-count-links = { $count ->
    [one] 1 Verknüpfung
   *[other] { $count } Verknüpfungen
}
register-leanix-ask = { $count ->
    [one] 1 Element importieren und das Angekreuzte löschen?
   *[other] { $count } Elemente importieren und das Angekreuzte löschen?
}
register-leanix-kept = { $count ->
    [one] An 1 Stelle haben Sie Ihren eigenen Wert behalten.
   *[other] An { $count } Stellen haben Sie Ihren eigenen Wert behalten.
}
register-leanix-deletes = Löscht { $items } aus Ihrem Entwurf.
register-leanix-done = Fertig
register-leanix-in-step = Diese Änderungen gehen dann wie der übrige Arbeitsbereich an Ihr Team.
register-leanix-from = Aus LeanIX, gelesen am { $date }.
register-leanix-differs = In LeanIX steht unter „{ $field }“ etwas anderes:
