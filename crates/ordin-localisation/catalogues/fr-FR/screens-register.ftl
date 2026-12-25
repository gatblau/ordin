## Les écrans du registre d'architecture (ScreensModule.md SM-RG-1 à SM-RG-11). Affichés uniquement par une version
## avec l'option `register`.

tree-architecture = Architecture
tree-architecture-show = Afficher les vues d'architecture
tree-architecture-hide = Masquer les vues d'architecture
register-one-for-all = Le même registre dans tous vos espaces de travail.
register-heading = Registre d'architecture
register-tier-local = Votre brouillon
register-tier-shared = Partagé, révision { $revision }
register-tier-switch = Afficher
register-publish = Publier
register-publish-count = { $count ->
    [one] Publier 1 modification
   *[other] Publier { $count } modifications
}
register-menu = Autres actions
register-pull = Récupérer depuis le serveur de l'équipe
register-connect = Se connecter à une équipe…
register-declare = Déclarer un champ supplémentaire…
register-close = Fermer

## Element list and card
register-list = Éléments
register-filter = Filtrer par nom
register-col-name = Nom
register-col-type = Type
register-col-status = Statut
register-col-state = Brouillon
register-sort = Trier par { $column }
register-empty = Rien pour l'instant.
register-more = Afficher plus
register-state-new = Nouveau
register-state-clean = Publié
register-state-edited = Modifié
register-state-deleted = Supprimé
register-state-conflicting = Choix nécessaire
register-card = Élément
register-card-menu = Actions sur l'élément
register-show-dependencies = Afficher les dépendances
register-card-fields = Détails
register-card-extra = Champs supplémentaires
register-card-lifecycle = Cycle de vie
register-card-relations = Liens
register-card-links = Enregistrements liés
register-card-provenance = Origine : { $source }
register-source-local = vous
register-source-shared = l'équipe
register-source-connector = { $name }

## Core types
register-type-application = Application
register-type-it-component = Composant technologique
register-type-business-capability = Capacité métier
register-type-process = Processus
register-type-organisation = Organisation
register-type-data-object = Données
register-type-interface = Interface
register-type-provider = Fournisseur
register-type-technical-stack = Pile technique
register-type-initiative = Initiative
register-type-objective = Objectif
register-type-platform = Plateforme

## Values
register-status-active = Actif
register-status-archived = Archivé
register-phase-plan = Planification
register-phase-phase-in = Montée en charge
register-phase-active = Actif
register-phase-phase-out = Retrait progressif
register-phase-end-of-life = Fin de vie
register-criticality-none = Aucune criticité
register-criticality-low = Faible
register-criticality-medium = Moyenne
register-criticality-high = Élevée
register-criticality-mission-critical = Critique pour la mission
register-ring-adopt = Adopter
register-ring-trial = Essayer
register-ring-assess = Évaluer
register-ring-hold = Suspendre
register-quadrant-none = Aucun quadrant
register-quadrant-techniques = Techniques
register-quadrant-tools = Outils
register-quadrant-platforms = Plateformes
register-quadrant-languages-and-frameworks = Langages et frameworks
register-maturity-l0 = L0 Absent
register-maturity-l1 = L1 Initial
register-maturity-l2 = L2 Reproductible
register-maturity-l3 = L3 Défini
register-maturity-l4 = L4 Maîtrisé
register-maturity-l5 = L5 Optimisé

register-fit-poor = Faible
register-fit-insufficient = Insuffisant
register-fit-adequate = Adéquat
register-fit-excellent = Excellent

## Names of the fields
register-field-description = Description
register-field-status = Statut
register-field-subtype = Sous-type
register-field-owner-note = Responsable
register-field-criticality = Criticité
register-field-radar-ring = Anneau du radar
register-field-radar-quadrant = Quadrant du radar
register-field-radar-note = Note du radar
register-field-maturity-current = Maturité actuelle
register-field-maturity-target = Maturité cible
register-field-maturity-assessed-on = Maturité évaluée le
register-field-maturity-note = Note de maturité
register-field-business-fit = Adéquation métier
register-field-technical-fit = Adéquation technique
register-field-fit-assessed-on = Adéquation évaluée le
register-field-fit-note = Note d'adéquation
register-field-start = Début
register-field-end = Fin

## Relation graph and matrix
register-graph = Liens autour de { $name }
register-hops = Étapes
register-kind = Type de lien
register-kind-all = Tous les types
register-matrix = { $rows } par { $columns }
register-matrix-rows = Lignes
register-matrix-columns = Colonnes
register-matrix-relations = Relations
register-matrix-cell-shows = La cellule affiche
register-matrix-relation = Relation
register-matrix-no-value = Aucune valeur
register-matrix-not-related = Aucune relation
register-matrix-first-rows = Affichage des 200 premières lignes et 200 premières colonnes
register-matrix-first-cells = Affichage des 2 000 premières cellules
register-relation-supports = Soutient
register-relation-uses = Utilise
register-relation-provided-by = Fourni par
register-relation-consumed-by = Consommé par
register-relation-owns = Possède
register-relation-changes = Modifie
register-relation-contributes-to = Contribue à
register-relation-replaces = Remplace
register-relation-depends-on = Dépend de
register-relation-provides = Fournit
register-relation-groups = Regroupe
register-relation-accesses = Accède à
register-relation-creates = Crée
register-relation-carries = Transporte

## Landscape map
register-landscape = Carte du paysage
register-colour-by = Couleur selon
register-colour-criticality = Criticité
register-colour-application-count = Nombre d'applications
register-colour-it-component-count = Nombre de composants technologiques
register-colour-maturity-gap = Écart de maturité
register-not-assessed = Non évalué
register-class = De { $from } à { $to }

## Lifecycle timeline
register-timeline = Chronologie du cycle de vie

## Report figure
register-report = Rapport
register-report-inventory = Inventaire
register-report-completeness = Complétude
register-report-lifecycle-horizon = Fin prochaine
register-report-duplication = Capacités avec plus d'une application
register-figure-open = Afficher les éléments derrière { $label }

## Change set review
register-review = Modifications à publier
register-review-message = Ce qui a changé
register-review-none = Aucune modification locale.
register-keep-mine = Garder les miennes
register-take-theirs = Prendre les leurs
register-edit = Modifier
register-refused = { $count ->
    [one] Quelqu'un a publié des modifications plus récentes sur 1 élément. Récupérez-les, choisissez ce que vous gardez, puis publiez à nouveau.
   *[other] Quelqu'un a publié des modifications plus récentes sur { $count } éléments. Récupérez-les, choisissez ce que vous gardez, puis publiez à nouveau.
}

## Technology radar
register-radar = Radar technologique
register-as-of = Au
register-compare-with = Comparer avec
register-radar-none = { $count ->
    [one] 1 composant n'a pas d'anneau
   *[other] { $count } composants n'ont pas d'anneau
}
register-move-new = Nouveau
register-move-moved-in = Entré
register-move-moved-out = Sorti
register-move-unchanged = Inchangé

## Roadmap
register-roadmap = Feuille de route
register-from = Du
register-to = Au
register-show-objectives = Afficher les objectifs
register-no-objective = Aucun objectif
register-undated = Sans dates
register-replaces = { $new } remplace { $old }

## Maturity assessment
register-maturity = Évaluation de maturité
register-target = Cible { $level }
register-gap = Écart { $gap }
register-assessed = Évalué le { $date }
register-average = Moyenne par niveau
register-average-level = Niveau { $level } : score { $current }, écart { $gap }
register-trend = Tendance

## Application portfolio
register-portfolio = Portefeuille d'applications
register-portfolio-invest = Investir
register-portfolio-migrate = Migrer
register-portfolio-tolerate = Tolérer
register-portfolio-eliminate = Éliminer
register-portfolio-fit = { $fit } : { $level }
register-portfolio-truncated = Affichage des 2 000 premières applications

## Dependency map
register-dependencies = Dépendances de { $name }
register-steps = Étapes
register-downstream = Dépend de
register-upstream = Dont dépendent
register-distance = { $distance ->
    [one] 1 étape
   *[other] { $distance } étapes
}
register-spof = Point de défaillance unique
register-nearest = Affichage des 2 000 plus proches

## Declare an extra field
register-declare-title = Déclarer un champ supplémentaire
register-declare-type = Pour
register-declare-key = Nom dans le registre
register-declare-label = Libellé
register-declare-kind = Type de valeur
register-declare-values = Choix, un par ligne
register-declare-save = Déclarer
register-declare-cancel = Annuler
register-kind-string = Texte
register-kind-enum = Choix
register-kind-number = Nombre
register-kind-date = Date
register-kind-boolean = Oui ou non

## Agent access (SM-RG-4)
register-access = Registre d'architecture
register-access-none = Aucun accès
register-access-read = Lecture
register-access-read-and-edit = Lecture et modification de mon brouillon
register-access-read-edit-and-ask-to-publish = Lecture, modification et demande de publication
register-report-landscape = Paysage
register-report-changes = Modifications entre révisions
register-report-radar = Radar technologique
register-report-roadmap = Feuille de route
register-report-maturity-gap = Écarts de maturité
register-report-dependency-impact = Dépendances
register-report-portfolio = Portefeuille d'applications
register-report-matrix = Matrice

## Connecting to a team, newer revisions and choices
register-newer = Révision partagée plus récente : { $revision }
register-conflicts = { $count ->
    [one] 1 élément demande un choix.
   *[other] { $count } éléments demandent un choix.
}
register-conflicts-open = Choisir quoi garder
register-state-links = Liens modifiés
register-connect-title = Se connecter à une équipe
register-connect-choose = Vos équipes
register-connect-team = { $team } sur { $server }
register-connect-none = Aucun de vos serveurs d'équipe ne propose encore de registre partagé. Connectez un serveur d'équipe dans Paramètres, sous Serveurs, puis revenez ici.
register-connect-other = Tout votre brouillon devient les modifications à publier pour cette équipe.
register-connect-save = Se connecter
register-declaration-conflict = Quelqu'un a déclaré un champ supplémentaire autrement que vous. Déclarez-le à nouveau pour trancher.
register-conflict-deleted = Quelqu'un a supprimé cet élément, ou vous en avez supprimé un que d'autres ont modifié
register-conflict-link = Lien « { $kind } » : { $field }
register-conflict-mine = Le vôtre : { $value }
register-conflict-theirs = Le leur : { $value }
register-conflict-use = Utiliser ceci
