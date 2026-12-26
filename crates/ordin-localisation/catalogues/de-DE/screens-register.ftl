## Die Bildschirme des Architekturregisters (ScreensModule.md SM-RG-1 bis SM-RG-15). Wird nur von einem Build mit dem
## Schalter `register` angezeigt.

tree-architecture = Architektur
tree-architecture-show = Architekturansichten anzeigen
tree-architecture-hide = Architekturansichten ausblenden
register-one-for-all = Dasselbe Register in allen Ihren Arbeitsbereichen.
register-heading = Architekturregister
register-tier-local = Ihr Entwurf
register-tier-shared = Geteilt, Fassung { $revision }
register-tier-switch = Anzeigen
register-publish = Veröffentlichen
register-publish-count = { $count ->
    [one] 1 Änderung veröffentlichen
   *[other] { $count } Änderungen veröffentlichen
}
register-menu = Weitere Aktionen
register-pull = Vom Teamserver holen
register-connect = Mit einem Team verbinden…
register-declare = Zusätzliches Feld anlegen…
register-close = Schließen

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
register-edit = Bearbeiten
register-refused = { $count ->
    [one] Jemand hat neuere Änderungen an 1 Eintrag veröffentlicht. Holen Sie sie, wählen Sie, was behalten werden soll, und veröffentlichen Sie dann erneut.
   *[other] Jemand hat neuere Änderungen an { $count } Einträgen veröffentlicht. Holen Sie sie, wählen Sie, was behalten werden soll, und veröffentlichen Sie dann erneut.
}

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
register-trend = Entwicklung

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
register-declare-title = Zusatzfeld anlegen
register-declare-type = Für
register-declare-key = Name im Register
register-declare-label = Bezeichnung
register-declare-kind = Art des Werts
register-declare-values = Auswahlmöglichkeiten, eine pro Zeile
register-declare-save = Anlegen
register-declare-cancel = Abbrechen
register-kind-string = Text
register-kind-enum = Auswahl
register-kind-number = Zahl
register-kind-date = Datum
register-kind-boolean = Ja oder nein

## Agent access (SM-RG-4)
register-access = Architekturregister
register-access-none = Kein Zugriff
register-access-read = Lesen
register-access-read-and-edit = Lesen und meinen Entwurf bearbeiten
register-access-read-edit-and-ask-to-publish = Lesen, bearbeiten und um Veröffentlichung bitten
register-report-landscape = Landschaft
register-report-changes = Änderungen zwischen Fassungen
register-report-radar = Technologieradar
register-report-roadmap = Fahrplan
register-report-maturity-gap = Reifegradlücken
register-report-dependency-impact = Abhängigkeiten
register-report-portfolio = Anwendungsportfolio
register-report-matrix = Matrix

## Connecting to a team, newer revisions and choices
register-newer = Neuere geteilte Revision: { $revision }
register-conflicts = { $count ->
    [one] 1 Eintrag braucht eine Entscheidung.
   *[other] { $count } Einträge brauchen eine Entscheidung.
}
register-conflicts-open = Auswählen, was bleibt
register-state-links = Verknüpfungen geändert
register-connect-title = Mit einem Team verbinden
register-connect-choose = Ihre Teams
register-connect-team = { $team } auf { $server }
register-connect-none = Noch keiner Ihrer Teamserver bietet ein geteiltes Register an. Verbinden Sie in den Einstellungen unter Server einen Teamserver und kommen Sie dann zurück.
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
register-relation-save = Hinzufügen
register-relation-remove = Beziehung zu { $name } entfernen
register-delete-ask = { $name } löschen?
register-delete-links = { $count ->
    [0] Sie hat keine Beziehungen.
    [one] Die 1 Beziehung wird mit gelöscht.
   *[other] Die { $count } Beziehungen werden mit gelöscht.
}
register-delete-confirm = Löschen

## Views with nothing to draw yet (SM-RG-12)
register-empty-how = Zum Hinzufügen wählen Sie „Element hinzufügen…“ im ⋯-Menü dieses Bildschirms oder bitten Ordin darum.
register-inventory-empty = Im Register ist noch nichts. Jede Art von Element erscheint hier mit ihrer Anzahl.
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
register-overlap-applications-empty = Keine Fähigkeit wird von mehr als einer Anwendung unterstützt.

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
