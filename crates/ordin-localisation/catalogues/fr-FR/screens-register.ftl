## Les écrans du registre d'architecture (ScreensModule.md SM-RG-1 à SM-RG-15). Affichés uniquement par une version
## avec l'option `register`.

tree-architecture = Architecture
tree-architecture-show = Afficher les vues d'architecture
tree-architecture-hide = Masquer les vues d'architecture
register-heading = Architecture
register-tier-local = Votre brouillon
register-tier-shared = Partagé, au { $when }
register-tier-shared-never = Partagé, pas encore publié
register-moment = { $day }, { $time }
register-tier-switch = Afficher
register-publish = Publier
register-publish-open = Publier…
register-publish-count = { $count ->
    [one] Publier 1 modification
   *[other] Publier { $count } modifications
}
register-menu = Autres actions
register-choose-one = Choisir un registre…
register-finish-first = Enregistrez ou annulez d'abord ce qui est ouvert ici.
register-pull = Récupérer les modifications de votre équipe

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
register-relation-improves = Améliore
register-relation-waits-for = Attend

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
register-take-deletion = Le supprimer aussi ici
register-edit = Modifier
register-refused = { $count ->
    [one] 1 élément a été modifié par votre équipe depuis que vous l'avez récupéré. Rien n'a été publié.
   *[other] { $count } éléments ont été modifiés par votre équipe depuis que vous les avez récupérés. Rien n'a été publié.
}
register-refused-problems = Rien n'a été publié, à cause de ces éléments :
register-replaces-unreadable = La copie partagée ne peut pas être lue. La vôtre prend sa place.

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
register-declare-type = Pour
register-declare-key = Nom dans le registre
register-declare-label = Libellé
register-declare-kind = Type de valeur
register-declare-values = Choix, un par ligne
register-kind-string = Texte
register-kind-enum = Choix
register-kind-number = Nombre
register-kind-date = Date
register-kind-boolean = Oui ou non

## Agent access (SM-RG-4)
register-access = Architecture
register-access-none = Aucun accès
register-access-read = Lecture
register-access-read-and-edit = Lecture et modification de mon brouillon
register-access-read-edit-and-ask-to-publish = Lecture, modification et demande de publication
register-report-landscape = Paysage
register-report-changes = Modifications dans le temps
register-report-radar = Radar technologique
register-report-roadmap = Feuille de route
register-report-maturity-gap = Écarts de maturité
register-report-dependency-impact = Dépendances
register-report-portfolio = Portefeuille d'applications
register-report-matrix = Matrice

## Connecting to a team, news and choices
register-newer = Votre équipe a publié des modifications.
register-newer-get = Les récupérer
register-confirming = Ordin vérifie si vos dernières modifications sont bien arrivées.
register-conflicts = { $count ->
    [one] 1 élément demande un choix.
   *[other] { $count } éléments demandent un choix.
}
register-conflicts-open = Choisir quoi garder
register-state-links = Liens modifiés
register-connect-choose = Vos équipes
register-connect-team = { $team } sur { $server }
register-connect-none = Aucun de vos serveurs d'équipe ne propose encore de registre partagé.
register-connect-other = Tout votre brouillon devient les modifications à publier pour cette équipe.
register-connect-save = Se connecter
register-declaration-conflict = Quelqu'un a déclaré un champ supplémentaire autrement que vous. Déclarez-le à nouveau pour trancher.
register-conflict-deleted = Quelqu'un a supprimé cet élément, ou vous en avez supprimé un que d'autres ont modifié
register-conflict-link = Lien « { $kind } » : { $field }
register-conflict-mine = Le vôtre : { $value }
register-conflict-theirs = Le leur : { $value }
register-conflict-use = Utiliser ceci

## Adding and changing (SM-RG-13)
register-add-element = Ajouter un élément…
register-edit-element = Modifier…
register-add-relation = Ajouter une relation…
register-delete-element = Supprimer…
register-card-close = Fermer l'élément
register-add-title = Ajouter un élément
register-edit-title = Modifier { $name }
register-form-save = Enregistrer
register-form-cancel = Annuler
register-form-basics = Informations de base
register-form-parent = Fait partie de
register-form-top-level = Aucun : il est au premier niveau
register-form-model-hint = Une capacité au premier niveau, avec d'autres qui en font partie, est un modèle de capacités.
register-form-tags = Étiquettes, séparées par des virgules
register-form-lifecycle = Cycle de vie
register-form-none = Aucun
register-form-yes = Oui
register-form-no = Non
register-form-choose = Choisir…
register-relation-kind = Relation
register-relation-other = Autre élément
register-relation-out = { $name } – { $kind } – { $type }
register-relation-in = { $type } – { $kind } – { $name }
register-relation-remove = Retirer la relation avec { $name }
register-delete-ask = Supprimer { $name } ?
register-delete-links = { $count ->
    [0] Il n'a aucune relation.
    [one] Sa 1 relation est supprimée avec lui.
   *[other] Ses { $count } relations sont supprimées avec lui.
}
register-delete-confirm = Supprimer

## Views with nothing to draw yet (SM-RG-12)
register-empty-how = Pour en ajouter un, choisissez Ajouter un élément… dans le menu ⋯ d'Architecture, ou demandez à Ordin de le faire.
register-inventory-empty = Rien ici pour l'instant. Chaque type d'élément apparaît ici avec son nombre.
register-landscape-empty = Aucune capacité métier pour l'instant. Chacune apparaît ici sous forme de case, avec les applications qui la soutiennent.
register-portfolio-empty = Aucune application n'a encore à la fois une adéquation métier et une adéquation technique. Chacune qui en a une apparaît ici dans son quadrant.
register-matrix-empty = L'un des deux types n'a encore aucun élément, il n'y a donc rien à comparer.
register-radar-empty = Aucune technologie n'a encore d'anneau radar ici. Donnez à un composant technologique un anneau et un quadrant : il apparaît ici, qu'une application l'utilise ou non.
register-roadmap-empty = Aucune initiative sur ces dates. Une initiative avec une date de début et de fin apparaît ici sous forme de barre.
register-maturity-empty = Aucune capacité n'a encore de score de maturité. Chacune qui en a un apparaît ici avec sa cible et son écart.
register-maturity-how = Pour en noter une, choisissez-la ci-dessous, puis Modifier… dans son élément.
register-dependencies-empty = Aucune dépendance pour l'instant. Les applications et technologies qui dépendent les unes des autres apparaissent ici, reliées par des lignes.
register-dependencies-none = Rien ne dépend de cet élément, et il ne dépend de rien.
register-dependencies-how = Pour ajouter une dépendance, ouvrez l'élément et choisissez Ajouter une relation… dans son menu ⋯.
register-overlap-empty = Rien à comparer pour l'instant. Cette carte a besoin de capacités, des applications qui les soutiennent et de la technologie utilisée par ces applications.
register-overlap-how = Pour ajouter ces liens, ouvrez l'élément et choisissez Ajouter une relation… dans son menu ⋯.
register-overlap-applications-empty = Rien à comparer pour l'instant. Cette carte a besoin de capacités et des applications qui les soutiennent.

## Inventory, landscape map and matrix
register-group-business = Métier
register-group-applications = Applications et données
register-group-technology = Technologie
register-figure-count = { $label } : { $count }. Les afficher
register-archived-count = { $count } archivés
register-inventory-unused = Aucun pour l'instant : { $types }
register-landscape-applications = Applications qui soutiennent { $name }
register-count-applications = { $count ->
    [1] 1 application
   *[other] { $count } applications
}
register-count-components = { $count ->
    [1] 1 composant
   *[other] { $count } composants
}
register-landscape-no-applications = Aucune application
register-and-more = et { $count } de plus
register-matrix-all = Tous

## Capability models and technology families (SM-RG-14)
register-model = Modèle de capacités
register-model-all = Tous
register-family = Famille technologique
register-family-all = Toutes
register-family-hint = Pour un radar par famille, ajoutez une pile technique, comme Données, et reliez les composants technologiques qu'elle regroupe.
register-radar-not-in-use = Pas encore utilisé

## Roadmap and maturity
register-objectives-all = Tous
register-today = Aujourd'hui
register-maturity-assessed-count = capacités évaluées
register-maturity-mean = score moyen
register-maturity-mean-gap = écart moyen

## Dependency map screen
register-dependency-map = Carte des dépendances
register-start-from = Partir de
register-dependencies-read = Ce qui en dépend est à gauche ; ce dont il dépend est à droite. Chaque flèche pointe vers ce sur quoi on s'appuie.
register-dependencies-links = { $count ->
    [one] Le lien 1 en mots
   *[other] Les { $count } liens en mots
}

## Overlap heat map
register-overlap = Carte de chaleur des chevauchements
register-overlap-of = Afficher
register-overlap-technologies = Technologies
register-overlap-applications = Applications
register-overlap-read = Chaque nombre indique combien de technologies différentes d'une famille utilisent les applications derrière une capacité. Deux ou plus, c'est un chevauchement.
register-overlap-read-applications = Chaque nombre indique combien d'applications soutiennent une capacité. Deux ou plus, c'est un chevauchement.
register-overlap-key = { $count ->
    [1] 1, pas de chevauchement
    [4] 4 ou plus : chevauchement
   *[other] { $count } : chevauchement
}
register-overlap-no-family = Sans famille
register-overlap-cell = { $capability }, { $family } : { $count ->
    [one] 1 technologie
   *[other] { $count } technologies
}
register-overlap-nothing = Aucune
register-overlap-truncated = Affichage de la première partie de la carte
register-report-technology-overlap = Chevauchement des technologies

## Target architectures (SM-RG-16, SM-RG-17)
register-targets = Architectures cibles
register-targets-all = Toutes les cibles
register-targets-empty = Une architecture cible décrit comment une partie de votre paysage doit se présenter à une date donnée. Ajoutez-en une pour voir ce qui reste à faire.
register-targets-how = Pour en ajouter une, choisissez le plus en haut de cet écran, ou demandez à Ordin de la rédiger.
register-target-one = Cible
register-target-add = Ajouter une cible…
register-target-add-title = Ajouter une cible
register-target-date = À atteindre d'ici le
register-target-scope = Ce qu'elle couvre
register-target-objectives = Objectifs qu'elle sert
register-target-leads-to = Une étape vers
register-target-state = État de la cible
register-target-state-draft = Brouillon
register-target-state-agreed = Validée
register-target-state-superseded = Remplacée
register-target-fixed = Cette cible est validée, donc ce qu'elle demande est figé. Repassez-la en brouillon pour modifier le reste.
register-target-agree = Marquer comme validée
register-target-redraft = Repasser en brouillon
register-target-supersede = Marquer comme remplacée
register-target-stages = Étapes
register-target-done-of = { $done } sur { $total } faites
register-target-counts = { $done } faites · { $planned } planifiées · { $open } non planifiées
register-target-timing = Problèmes de calendrier
register-timing-initiative-undated = { $other } est choisie pour { $name }, mais il lui manque une date de début ou de fin.
register-timing-initiative-late = { $other } est choisie pour { $name }, mais elle se termine après le { $date }.
register-timing-dependent-left = { $name } doit être retiré, mais { $other } en dépend encore.
register-timing-replacement-gap = { $name } se termine avant que { $other }, qui le remplace, ne soit en service.
register-target-unassigned = Initiatives qui ne servent à aucune cible validée
register-target-delete-lines = { $count ->
    [0] Elle n'a aucune ligne.
    [one] Sa 1 ligne est supprimée avec elle.
   *[other] Ses { $count } lignes sont supprimées avec elle.
}
register-show-archived = Afficher les archivés
register-planning-archive = Archiver
register-planning-review-on = Revoir le
register-review-on = À revoir le { $date }
register-review-due = À revoir depuis le { $date }
register-planning-truncated = Affichage des 2 000 premiers de chaque liste
register-pick-none = Rien à choisir pour le moment.

## The lines of a target (SM-RG-17)
register-lines-empty = Cette cible n'a pas encore de lignes. Chaque ligne indique ce qu'il faut faire d'un élément : le garder, l'introduire, le modifier, le remplacer ou le retirer.
register-lines-how = Pour en ajouter une, choisissez Ajouter une ligne… dans le menu ⋯ de la cible.
register-line-add = Ajouter une ligne…
register-line-add-title = Ajouter une ligne
register-line-outcome = Ce qu'il faut faire
register-outcome-keep = Garder
register-outcome-introduce = Introduire
register-outcome-change = Modifier
register-outcome-replace = Remplacer
register-outcome-retire = Retirer
register-line-about = Ce que concerne la ligne
register-line-about-element = Un élément de votre architecture
register-line-about-relation = Une relation entre deux éléments
register-line-about-proposed = Pas encore dans votre architecture
register-line-item = Élément
register-line-replaced-by = Remplacé par
register-line-replacement = Remplacement
register-line-with = avec { $name }
register-line-wanted = Maturité à atteindre
register-line-note = Note
register-line-no-draft = Aucune cible n'est un brouillon, donc aucune ne peut recevoir une nouvelle ligne. Ajoutez-en une sur l'écran Architectures cibles.
register-line-met = Faite
register-line-planned = Planifiée
register-line-not-planned = Non planifiée
register-reason-no-dates = Aucune date enregistrée
register-reason-gone = Plus dans votre architecture
register-line-initiatives = Initiatives
register-line-initiatives-title = Initiatives pour { $name }
register-line-initiatives-hint = La ligne est comptée comme planifiée dès que vous choisissez une initiative qui la réalise.
register-line-suggested = Suggestion : elle modifie déjà cet élément
register-line-suggestions = { $count ->
    [one] 1 suggestion
   *[other] { $count } suggestions
}
register-line-choose = Choisir des initiatives…
register-line-done = Marquer comme faite…
register-line-done-title = Marquer comme faite : { $name }
register-line-done-on = Faite le
register-line-done-note = Ce qui a été fait
register-line-register = Ajouter à votre architecture…
register-line-remove = Supprimer la ligne

## Roadmap of a target (SM-RG-19)
register-roadmap-outside = En dehors de ces dates : { $names }
register-roadmap-target-empty = Aucune initiative choisie pour cette cible ne tombe dans ces dates.
register-roadmap-target-how = Choisissez des initiatives pour ses lignes sur l'écran Architectures cibles, ou élargissez les dates.

## Reference patterns (SM-RG-18)
register-patterns = Modèles de référence
register-patterns-all = Tous les modèles
register-patterns-empty = Un modèle de référence indique quelles parties une application d'un type donné doit avoir. Ajoutez-en un pour voir quelles applications s'en écartent.
register-patterns-how = Pour en ajouter un, choisissez le plus en haut de cet écran, ou demandez à Ordin de le rédiger.
register-pattern-add = Ajouter un modèle…
register-pattern-add-title = Ajouter un modèle
register-pattern-roles = { $count ->
    [one] 1 rôle
   *[other] { $count } rôles
}
register-pattern-followers = { $count ->
    [0] Aucune application ne le suit
    [one] 1 application le suit
   *[other] { $count } applications le suivent
}
register-pattern-roles-heading = Rôles
register-roles-empty = Ajoutez un bloc pour chaque partie dont une application de ce type a besoin, puis reliez-les.
register-pattern-applications = Applications qui le suivent
register-pattern-no-applications = Aucune application ne suit encore ce modèle.
register-pattern-archived = Ce modèle est archivé, donc les applications ne sont plus vérifiées par rapport à lui.
register-pattern-follow = Ajouter une application…
register-pattern-follow-title = Ajouter une application à { $name }
register-pattern-unfollow = Retirer de ce modèle
register-pattern-delete-with = Ses rôles, les applications qui le suivent et leurs exceptions sont supprimés avec lui. Les applications elles-mêmes restent.
register-role-add = Ajouter un bloc…
register-role-add-title = Ajouter un bloc
register-role-remove = Supprimer le bloc
register-role-need = Nécessaire
register-role-required = Requis
register-role-optional = Facultatif
register-role-expects = Assuré par
register-role-approved = Approuvé
register-role-family-hint = Un autre membre du même groupe compte comme non approuvé. Sans groupe, il compte comme manquant.
register-role-met = Satisfait
register-role-not-approved = Non approuvé
register-role-missing = Manquant
register-role-not-used = Non utilisé
register-role-exception = Exception jusqu'au { $date }
register-role-no-elements = Aucun élément n'assure ce rôle.
register-role-of = { $role } de { $pattern }
register-role-to-target = Ajouter à une cible…
register-exception-record = Enregistrer une exception…
register-exception-remove = Supprimer l'exception
register-exception-title = Exception : { $role } pour { $application }
register-exception-reason = Motif
register-exception-ends = Accepté jusqu'au

## A pattern as a picture (SM-RG-21, SM-RG-22)
register-pattern-picture = Image de { $name }
register-pattern-show-for = Afficher pour
register-pattern-show-itself = Le modèle
register-block-kind = Type de bloc
register-block-application = L'application
register-block-application-inside = l'application
register-block-service = Service
register-block-screen = Écran
register-block-data-store = Stockage de données
register-block-queue = File d'attente
register-block-gateway = Passerelle
register-block-sign-in = Connexion
register-block-outside = Système externe
register-block-apart = Pas encore relié
register-block-connect = Relier à…
register-block-move = Déplacer
register-block-moving = { $name } est dans la colonne { $column }, ligne { $row }. Les flèches le déplacent, Entrée le garde là et Échap le remet à sa place.
register-block-remove-ask = Supprimer le bloc { $name } ?
register-block-remove-with = Seront aussi supprimés : { $items }.
register-count-links = { $count ->
    [one] 1 liaison
   *[other] { $count } liaisons
}
register-count-exceptions = { $count ->
    [one] 1 exception
   *[other] { $count } exceptions
}
register-link-calls = appelle
register-link-sends-events = envoie des événements à
register-link-stores-in = stocke des données dans
register-link-runs-on = s'exécute sur
register-link-words-calls = { $from } appelle { $to }
register-link-words-sends-events = { $from } envoie des événements à { $to }
register-link-words-stores-in = { $from } stocke des données dans { $to }
register-link-words-runs-on = { $from } s'exécute sur { $to }
register-link-labelled = { $words } ({ $label })
register-links-in-words = Liaisons en mots
register-link-add-title = Relier deux blocs
register-link-edit-title = Modifier une liaison
register-link-from = De
register-link-to = Vers
register-link-how = Comment
register-link-label = Libellé
register-link-turn = Inverser le sens
register-link-remove = Supprimer la liaison
register-picture-tidy = Ranger
register-picture-drag = Faites glisser un bloc pour le déplacer. Faites glisser depuis le bord d'un bloc vers un autre pour les relier.
register-picture-legend = Signification des formes et des lignes
register-zoom-in = Zoom avant
register-zoom-out = Zoom arrière
register-zoom-fit = Ajuster
register-enlarge = Agrandir
register-enlarge-close = Fermer

## A target as a picture (SM-RG-23)
register-target-picture = Image de { $name }
register-target-show = Afficher
register-target-show-today = Aujourd'hui
register-target-show-target = Cible
register-target-show-both = Les deux
register-target-show-context = Afficher ce à quoi ils sont reliés
register-target-first = Affichage des 150 premiers éléments
register-target-column-business = Métier
register-target-column-applications = Applications
register-target-column-technology = Données et technologie
register-target-outcome-keep = Conserver
register-target-outcome-introduce = Nouveau
register-target-outcome-change = Modifier
register-target-outcome-replace = Remplacé
register-target-outcome-retire = Retiré
register-target-outcome-done = { $outcome } · Terminé
register-target-new-replaces = Nouveau, remplace { $name }
register-target-context = Ne fait pas partie de cette cible
register-target-link = { $from } → { $to } : { $kind }
register-target-taken-over = Repris de { $name }
register-target-taken = Repris de ce qui est remplacé
register-target-only-today = Seulement aujourd'hui
register-target-only-target = Seulement dans la cible
register-in-words = En mots

## The roadmap's order and frames (SM-RG-25)
register-roadmap-show-changes = Afficher ce que chacune modifie
register-roadmap-changes = { $count ->
    [one] Modifie 1 élément
   *[other] Modifie { $count } éléments
}
register-also-changed = Aussi modifié par { $names }
register-waits-for = Attend { $name }
register-waits-clash = Commence avant la fin de { $name }
register-waits-undated = Attend { $name }, qui n'a pas de date de fin
register-waits-outside = Attend { $name }, hors de ces dates
register-initiative-waits = Attend…
register-initiative-changes = Ajouter ce qu'elle modifie…
register-relation-ends-before = Doit finir avant

## The history of a maturity score (SM-RG-26)
register-maturity-key-target = Cible
register-maturity-key-earlier = Note précédente
register-maturity-up = En hausse depuis { $level }, le { $date }
register-maturity-down = En baisse depuis { $level }, le { $date }
register-maturity-first = Première évaluation le { $date }
register-maturity-history = Avant : { $scores }

## Settings › Architecture register (SM-RG-27)
register-settings-team = Votre équipe
register-settings-alone = Votre registre se trouve uniquement sur cet ordinateur.
register-settings-connected = Connecté à { $team } sur { $server }.
register-settings-connected-away = Connecté à une équipe dont le serveur est injoignable pour le moment.
register-settings-change = Changer d'équipe…
register-settings-no-server = Connectez d'abord un serveur d'équipe.
register-settings-open-servers = Ouvrir Serveurs
register-settings-fields = Vos propres champs, que chaque élément de ce type peut contenir.
register-field-add = Ajouter un champ…
register-field-add-title = Ajouter un champ
register-field-values = Choix
register-field-values-held = Choix actuels : { $values }
register-field-values-more = D'autres choix, un par ligne
register-field-use = Utilisation
register-field-used = { $count ->
    [0] Non utilisé
    [one] Utilisé par 1 élément
   *[other] Utilisé par { $count } éléments
}
register-field-remove = Supprimer…
register-field-remove-title = Supprimer le champ { $name } ?
register-field-remove-body = Aucun élément ne l'utilise, donc rien d'autre ne change.
register-field-remove-verb = Supprimer le champ
register-form-extra-hint = Vous pouvez ajouter vos propres champs dans Paramètres › Registres d'architecture.

## Sharing with a team, without a server (SM-RG-63, SM-RG-67, SM-RG-68)
register-unread = { $count ->
    [one] 1 élément partagé n'a pas pu être lu.
   *[other] { $count } éléments partagés n'ont pas pu être lus.
}
register-unread-title = Éléments partagés qui n'ont pas pu être lus
register-unread-why = Pourquoi
register-unread-back = Retour à Architecture
register-unread-hint = Leur dernière version valide est conservée lorsqu'elle existe. Pour en remplacer une, modifiez l'élément ici et publiez-le, ou demandez à la personne qui a modifié le fichier.
register-shared-here = Partagé dans cet espace de travail
register-sharing = Partage avec votre équipe
register-sharing-alone = Ce registre reste uniquement sur cet ordinateur.
register-sharing-place = Partagé dans { $place }.
register-sharing-as-of = Au { $when }.
register-sharing-never = Pas encore publié.
register-sharing-read-only = Vous pouvez le lire, mais pas le modifier.
register-sharing-change = Changer de lieu…
register-sharing-stop = Arrêter le partage…
register-sharing-stop-title = Arrêter le partage de { $name } ?
register-sharing-stop-body = Il reste sur cet ordinateur avec tous ses éléments. Le registre de votre équipe reste tel quel.
register-sharing-stop-verb = Arrêter le partage
register-share = Partager avec votre équipe…
register-share-title = Partager { $name } avec votre équipe
register-team-share-title = Partager cette architecture avec votre équipe
register-team-share-what = Elle sera conservée dans { $place }, le dépôt de cet espace de travail d'équipe, et tenue à jour avec votre équipe comme le reste de l'espace de travail. Toute personne qui peut ouvrir le dépôt peut la lire.
register-team-share-verb = Partager
register-only-here = Uniquement sur cet ordinateur. Votre équipe ne peut pas la voir.
register-only-here-waits = Pour l'instant, uniquement sur cet ordinateur. Ordin la connecte au dépôt de votre équipe.
register-on-its-way = { $count ->
    [one] 1 modification est en route vers votre équipe.
   *[other] { $count } modifications sont en route vers votre équipe.
}
register-held = { $count ->
    [one] 1 modification n'a pas pu parvenir à votre équipe.
   *[other] { $count } modifications n'ont pas pu parvenir à votre équipe.
}
register-held-open = Voir lesquelles
register-team-share-gets = Vous recevrez ce qui s'y trouve et votre équipe recevra ce qui est à vous.
register-unseen = { $count ->
    [one] 1 modification que votre équipe ne voit pas encore.
   *[other] { $count } modifications que votre équipe ne voit pas encore.
}
register-team-share-also = Elle est aussi utilisée dans { $workspaces }. Votre équipe verra tout ce qu'elle contient, y compris ce qui y a été ajouté.
register-share-address = Où votre équipe le conserve
register-share-address-hint = L'adresse d'un dépôt sur GitHub ou GitLab. Ordin range le registre dans le dossier architecture-register, à la racine du dépôt. Un dépôt contient un seul registre partagé, et toutes les personnes qui peuvent ouvrir le dépôt pourront le lire.
register-share-known = Dépôts des espaces de travail de votre équipe
register-share-look = Vérifier
register-share-working = Récupération du registre. La première fois, cela peut prendre quelques minutes.
register-share-empty = { $place } ne contient pas encore de registre. Le vôtre y figurera lorsque vous publierez.
register-share-holds = { $count ->
    [one] Ce lieu contient le registre { $name }, avec 1 élément.
   *[other] Ce lieu contient le registre { $name }, avec { $count } éléments.
}
register-share-gets = { $count ->
    [0] Vous les recevrez.
    [one] Vous les recevrez. Votre propre élément reste, et vous pourrez le publier.
   *[other] Vous les recevrez. Vos { $count } éléments restent, et vous pourrez les publier.
}
register-share-offer = Le proposer aux personnes qui ouvrent { $workspace }

## Export, import and delete (SM-RG-28)
register-export = Exporter…
register-export-title = Exporter votre architecture
register-export-name = { $register } { $date }
register-export-file = Nom du fichier
register-export-hint = Le fichier contient tout votre registre sous une forme lisible. Conservez-le comme n’importe lequel de vos documents.
register-export-draft = Il contient votre brouillon, pas le registre partagé.
register-export-verb = Exporter
register-export-done = { $count ->
    [one] 1 élément enregistré dans { $file }.
   *[other] { $count } éléments enregistrés dans { $file }.
}
register-import = Importer…
register-import-title = Importer un fichier de registre
register-import-made = Le fichier a été créé le { $date }.
register-import-counts = { $added } nouveaux · { $changed } modifiés · { $same } identiques
register-import-update = { $count ->
    [one] Mettre aussi à jour l’élément modifié
   *[other] Mettre aussi à jour les { $count } éléments modifiés
}
register-import-keeps = Une importation ne supprime rien.
register-import-new = Nouveaux
register-import-changed = Modifiés
register-import-refused = { $count ->
    [one] 1 élément ne peut pas être importé
   *[other] { $count } éléments ne peuvent pas être importés
}
register-import-verb = { $count ->
    [one] Importer 1 élément
   *[other] Importer { $count } éléments
}
register-import-done = { $count ->
    [one] 1 élément importé.
   *[other] { $count } éléments importés.
}
register-import-show = Afficher les modifications
register-delete-many = Supprimer…
register-delete-title = Supprimer de { $register }
register-delete-which = Que supprimer
register-delete-scope-items = Éléments choisis
register-delete-scope-kinds = Types entiers
register-delete-scope-everything = Tout
register-delete-all-shown = Choisir tous ceux qui sont affichés
register-delete-counts = Supprime { $items }
register-delete-count-elements = { $count ->
    [one] 1 élément
   *[other] { $count } éléments
}
register-delete-count-relations = { $count ->
    [one] 1 relation
   *[other] { $count } relations
}
register-delete-count-planning = { $count ->
    [one] 1 partie de cibles et de modèles
   *[other] { $count } parties de cibles et de modèles
}
register-delete-count-fields = { $count ->
    [one] 1 champ supplémentaire
   *[other] { $count } champs supplémentaires
}
register-delete-nothing = Il n’y a rien à supprimer.
register-delete-choose = Rien n’est encore choisi.
register-delete-too-many = Choisissez au plus 2 000 éléments à la fois, ou choisissez des types entiers.
register-delete-export = Exporter d’abord…
register-delete-team = Le registre de votre équipe ne change pas tant que vous n’avez pas publié.
register-delete-team-in-step = C'est aussi supprimé pour votre équipe.
register-delete-stale = Le registre a changé entre-temps. Voici les nouveaux nombres.
register-delete-verb = { $count ->
    [one] Supprimer 1 élément
   *[other] Supprimer { $count } éléments
}
register-delete-ask-many = { $count ->
    [one] Supprimer 1 élément de { $register } ?
   *[other] Supprimer { $count } éléments de { $register } ?
}
register-delete-type = Pour tout supprimer, saisissez { $count }
register-delete-done = { $count ->
    [one] 1 élément supprimé.
   *[other] { $count } éléments supprimés.
}
register-publish-part = Publie { $part } modifications sur { $total }. Publiez à nouveau pour le reste.

## The register as a PDF (SM-RG-29)
register-save-pdf = Enregistrer en PDF…
register-save-report = Enregistrer le rapport d'architecture en PDF…
register-pdf-saving = Enregistrement du PDF…
register-pdf-saved = Enregistré dans { $file }.
register-save-png = Enregistrer en PNG…
register-save-drawio = Enregistrer pour draw.io…
register-picture-too-large = Cette image est trop grande pour être enregistrée en PNG. Enregistrez-la pour draw.io ou en PDF.
register-pdf-nothing = Il n’y a encore rien à enregistrer ici.
register-doc-applications = Applications
register-doc-technology = Technologie
register-doc-group = Groupe
register-doc-number = Nombre
register-doc-place = Direction et distance
register-doc-landscape-says = Chaque boîte est une capacité, avec les applications qui la soutiennent. Une boîte dans une autre en fait partie.
register-doc-radar-says = Chaque numéro est un composant technologique, nommé dans le tableau ci-dessous. Les anneaux vont d’adopter, au centre, à suspendre, au bord.
register-doc-portfolio-says = Chaque repère est une application, avec son numéro dans le tableau ci-dessous. Sa forme indique sa criticité.
register-doc-overlap-says = Chaque case contient son nombre. Sa couleur indique si c'est 1, 2 à 3, ou 4 et plus. Le tableau ci-dessous contient les mêmes nombres.
register-doc-roadmap-says = Chaque cadre est une initiative avec ce qu’elle change. Une flèche va d’une initiative à une autre qui l’attend.
register-doc-maturity-says = La barre est le score actuel, la marque double est la cible et la marque creuse est un score antérieur.
register-doc-picture-says = Les blocs et les liaisons de l’image sont énumérés en mots en dessous.

## Targets and patterns among the changes to publish (SM-RG-20)
register-change-target = Cible : { $name }
register-change-target-line = Ligne de cible : { $outcome } { $name }
register-change-pattern = Modèle : { $name }
register-change-pattern-role = Rôle de modèle : { $name }
register-change-pattern-following = Suit un modèle : { $application } suit { $pattern }
register-change-pattern-exception = Exception de modèle : { $role } pour { $application }
register-change-pattern-link = Liaison : { $from } vers { $to }
register-change-principle = Principe : { $name }
register-change-principle-assessment = Évaluation de principe : { $element }, { $principle }
register-change-principle-exception = Exception de principe : { $element }, { $principle }

## The register file and the PDF (DSK-RG-4, DSK-RG-5)
register-import-pick = Choisissez un fichier de registre
register-import-filter = Fichiers de registre
register-pdf-part = { $part } sur { $parts }

## DSK-RG-7
register-first-name = Mon architecture

## Named registers (SM-RG-31 to SM-RG-33, SM-RG-37)
register-also-in = Aussi utilisé dans { $workspaces }
register-used-in = Utilisé dans { $workspaces }
register-unused = Utilisé dans aucun espace de travail
register-workspaces-away = { $count ->
    [one] 1 espace de travail archivé ou dans la corbeille
   *[other] { $count } espaces de travail archivés ou dans la corbeille
}
register-elements = { $count ->
    [one] 1 élément
   *[other] { $count } éléments
}
register-first-question = Quel registre cet espace de travail utilise-t-il ?
register-first-hint = Tout ce que vous ajoutez ou modifiez ici va dans le registre que vous choisissez. Vous pourrez changer cela plus tard.
register-first-new = Un nouveau registre
register-first-use = Utiliser ce registre
register-registers = Changer de registre…
register-registers-title = Changer de registre
register-registers-moves = Les modifications faites dans cet espace de travail iront dans { $name }. Les agents d'ici gardent leur niveau d'accès, pour ce registre.
register-registers-hint = Choisissez un registre pour voir son équipe et ses champs supplémentaires.
register-registers-empty = Vous n'avez pas encore de registre. Un nouveau registre est vide, et tout espace de travail peut l'utiliser.
register-registers-elements = Éléments
register-registers-workspaces = Espaces de travail
register-new = Nouveau registre…
register-new-title = Nouveau registre
register-rename = Renommer…
register-rename-title = Renommer { $name }
register-team-taken = Utilisée par { $name }
register-delete-register-title = Supprimer { $name }
register-delete-register-verb = Supprimer ce registre
register-delete-register-unpublished = { $count ->
    [one] 1 modification n'est pas publiée.
   *[other] { $count } modifications ne sont pas publiées.
}
register-delete-register-team = Le registre de votre équipe reste tel quel.
register-delete-register-type = Pour le supprimer, saisissez { $name }

## Copying from another register, and which register a page is for (SM-RG-50 to SM-RG-53)
register-copy = Copier depuis un autre registre…
register-copy-title = Copier dans { $register }
register-copy-verb = Copier
register-copy-from = Depuis
register-copy-choose = Choisissez un registre
register-copy-chosen = { $count ->
    [0] Rien n’est encore choisi.
    [one] 1 choisi. Il devient un nouvel élément de { $register }, même s’il en contient déjà un du même nom. Les modifications ultérieures de l’un n’atteignent pas l’autre.
   *[other] { $count } choisis. Ils deviennent de nouveaux éléments de { $register }, même s’il en contient déjà un du même nom. Les modifications ultérieures de l’un n’atteignent pas l’autre.
}
register-copy-most = 100 au maximum à la fois
register-copy-no-patterns = Ce registre n’a pas de modèles de référence.
register-copy-no-principles = Ce registre n'a pas de principes d'architecture.
register-copy-no-elements = Ce registre n’a pas d’éléments.
register-copied = { $count ->
    [one] 1 élément copié dans { $register }.
   *[other] { $count } éléments copiés dans { $register }.
}
register-left-out = Laissé de côté, car cela appartient à { $register } :
register-left-field = { $on } : le champ supplémentaire { $name }
register-left-approved = { $on } : l’élément approuvé { $name }
register-left-family = { $on } : la famille { $name }
register-left-parent = { $on } : l’élément parent { $name }
register-left-objective = { $on } : l’objectif { $name }
register-left-pattern = { $on } : le modèle de référence { $name }
register-left-initiative = { $on } : l’initiative { $name }
register-left-clash = { $on } : le conflit avec { $name }
register-left-assessments = { $count ->
    [one] { $on } : 1 évaluation
   *[other] { $on } : { $count } évaluations
}
register-left-exceptions = { $count ->
    [one] { $on } : 1 exception
   *[other] { $on } : { $count } exceptions
}
register-import-from = Du registre { $register }
register-import-into = Dans { $register }
register-pdf-title = { $view } · { $register }
register-access-for = Pour l'architecture de cet espace de travail.

## Architecture principles (SM-RG-38 to SM-RG-41)
register-principles = Principes d'architecture
register-principles-about = Des règles sur la façon dont votre architecture est construite et modifiée. Ce qu'Ordin décide pour vous dans cet espace de travail se règle dans Principes…, dans le menu de l'espace de travail.
register-principles-all = Tous les principes
register-principles-empty = Un principe d'architecture est une règle que vos systèmes doivent suivre.
register-principles-how = Ajoutez-en un pour voir lesquels la suivent.
register-principles-many = Vous avez { $count } principes validés. Un ensemble de 10 à 20 est plus facile à appliquer.
register-principles-show-retired = Afficher les retirés
register-principles-in-agreed = Validés ({ $count })
register-principles-in-draft = Brouillons ({ $count })
register-principles-in-retired = Retirés ({ $count })
register-principles-order = Ordre
register-principles-must-first = Obligatoires d'abord
register-principles-should-first = Recommandés d'abord
register-principle-add = Ajouter un principe…
register-principle-add-title = Ajouter un principe
register-principle-one = Principe
register-principle-area = Domaine
register-principle-area-general = Général
register-principle-area-business = Métier
register-principle-area-product = Produit
register-principle-area-application = Application
register-principle-area-data = Données
register-principle-area-technology = Technologie
register-principle-area-security = Sécurité
register-principle-area-governance = Gouvernance
register-principle-strength = Force
register-principle-strength-must = Obligatoire
register-principle-strength-should = Recommandé
register-principle-strength-must-says = Obligatoire : un écart demande une exception
register-principle-strength-should-says = Recommandé : un écart demande un motif
register-principle-state = État du principe
register-principle-state-draft = Brouillon
register-principle-state-agreed = Validé
register-principle-state-retired = Retiré
register-principle-agreed-on = Validé le { $date }
register-principle-statement = Énoncé
register-principle-why = Pourquoi
register-principle-practice = Ce que cela signifie en pratique
register-principle-lines = Un par ligne
register-principle-test = Comment le vérifier
register-principle-applies = S'applique à
register-principle-tags = Seulement avec ces étiquettes
register-principle-tags-hint = Séparées par des virgules
register-principle-more = Plus
register-principle-code = Code
register-principle-sources = Sources
register-principle-objectives = Objectifs qu'il sert
register-principle-objectives-none = Il n'y a pas encore d'objectifs ici.
register-principle-objectives-how = Les objectifs sont des éléments de votre architecture. Pour en créer un, choisissez Ajouter un élément… dans le menu ⋯ d'Architecture, avec le type Objectif.
register-principle-patterns = Modèles qui le mettent en pratique
register-principle-initiatives = Initiatives qui font le travail
register-principle-clashes = En conflit avec
register-principle-clash-note = Comment le régler
register-principle-clash-add = Ajouter un conflit
register-principle-clash-remove = Supprimer ce conflit
register-principle-guidance = Simple orientation
register-principle-guidance-says = Simple orientation. Vos systèmes ne seront pas vérifiés par rapport à lui.
register-principle-fixed = Ce principe est validé. Repassez-le en brouillon pour modifier sa formulation.
register-principle-same-code = Même code que { $names }
register-principle-count-departs = { $count ->
    [one] 1 s'écarte
   *[other] { $count } s'écartent
}
register-principle-count-departs-explained = { $count ->
    [one] 1 s'écarte avec un motif
   *[other] { $count } s'écartent avec un motif
}
register-principle-count-accepted = { $count ->
    [one] { $count } accepté
   *[other] { $count } acceptés
}
register-principle-count-not-assessed = { $count ->
    [one] { $count } non évalué
   *[other] { $count } non évalués
}
register-principle-count-not-relevant = { $count ->
    [one] { $count } non concerné
   *[other] { $count } non concernés
}
register-principle-count-follows = { $count ->
    [one] 1 le suit
   *[other] { $count } le suivent
}
register-principle-by-agent = { $count ->
    [one] 1 d'entre eux a été évalué par un agent
   *[other] { $count } d'entre eux ont été évalués par un agent
}
register-principle-stand = Où en sont vos systèmes
register-principle-show = Afficher
register-principle-show-departures = Écarts
register-principle-show-not-assessed = Non évalués
register-principle-show-all = Tous
register-principle-none-fit = Rien dans votre architecture n'est d'un type auquel ce principe s'applique.
register-principle-none-shown = Rien à afficher ici.
register-principle-first = Affichage des 2 000 premiers.
register-principle-not-yet = La vérification commence quand le principe est validé.
register-principle-col-item = Élément
register-principle-col-result = Résultat
register-principle-col-note = Note ou motif
register-principle-col-date = Date
register-principle-result-follows = Le suit
register-principle-result-not-relevant = Non concerné
register-principle-result-accepted = Accepté jusqu'au { $date }
register-principle-result-departs = S'écarte
register-principle-result-departs-explained = S'écarte, avec un motif
register-principle-result-not-assessed = Non évalué
register-principle-exception-ended = L'exception a pris fin le { $date }
register-principle-agent = Par un agent
register-principle-earlier = Faite pour une formulation antérieure
register-principle-suggested = Suggestion : le suit, car il respecte { $pattern }
register-principle-twice = Évalué deux fois
register-principle-assessed-on = Évalué le { $date }
register-principle-changed-on = Dernière modification de l'élément le { $date }
register-principle-agree = Marquer comme validé
register-principle-to-draft = Repasser en brouillon
register-principle-retire = Marquer comme retiré
register-count-assessments = { $count ->
    [one] 1 évaluation
   *[other] { $count } évaluations
}
register-assess = Évaluer…
register-assess-title = Évaluer { $element } : { $principle }
register-assess-follows = Confirmer qu'il le suit
register-assess-confirm = Confirmer
register-assess-remove = Supprimer l'évaluation
register-assess-remove-second = Supprimer la seconde
register-exception-edit = Modifier l'exception…
register-principle-exception-title = Exception pour { $element } : { $principle }
register-principle-exception-ends = Dernier jour
register-principle-exception-initiative = Initiative qui y met fin
register-principle-departs-from = S'écarte de { $principle }

## Architecture principles elsewhere (SM-RG-42)
register-card-principles = Principes
register-card-serving = Principes qui le servent
register-departures = Écarts par rapport aux principes
register-departure = { $element } s'écarte de { $principle }.

## Import from LeanIX (SM-CI-1 to SM-CI-7)
register-leanix = Importer depuis LeanIX…
register-leanix-title = Importer depuis LeanIX
register-leanix-what = Copie des éléments de votre espace de travail LeanIX { $workspace } dans { $register }. Rien n’est modifié dans LeanIX.
register-leanix-which = Ce qui est importé
register-leanix-read = Lire LeanIX
register-leanix-settings = Ouvrir les paramètres
register-leanix-starting = Lecture de LeanIX…
register-leanix-reading = Lecture : { $types }, { $read } sur { $total }
register-leanix-reading-types = Lecture : { $types }
register-leanix-stop = Arrêter
register-leanix-types-application = applications
register-leanix-types-it-component = composants technologiques
register-leanix-types-business-capability = capacités métier
register-leanix-types-organisation = organisations
register-leanix-types-data-object = données
register-leanix-types-interface = interfaces
register-leanix-types-provider = fournisseurs
register-leanix-types-technical-stack = piles techniques
register-leanix-types-initiative = initiatives
register-leanix-types-objective = objectifs
register-leanix-types-platform = plateformes
register-leanix-first = Les { $shown } premiers sur { $total }.
register-leanix-both = Différents des deux côtés
register-leanix-both-hint = Vous et LeanIX avez tous deux modifié ces valeurs. La vôtre reste, sauf si vous choisissez celle de LeanIX.
register-leanix-theirs = Celui de LeanIX : { $value }
register-leanix-theirs-all = Utiliser partout la valeur de LeanIX
register-leanix-mine-all = Garder toutes les miennes
register-leanix-gone = Absents de LeanIX désormais
register-leanix-gone-hint = Ils restent dans votre registre, sauf si vous les cochez.
register-leanix-gone-access = Un élément peut aussi manquer parce que vous n’avez pas le droit de le voir dans LeanIX.
register-leanix-gone-all = Supprimer aussi tous ces éléments
register-leanix-link = Lien : { $name }
register-leanix-deleted = Supprimés ici auparavant
register-leanix-deleted-hint = Vous les avez supprimés ; ils ne reviennent que si vous les cochez.
register-leanix-deleted-all = Rétablir tous ces éléments
register-leanix-rows = Nouveaux et modifiés
register-leanix-not = Non importés
register-leanix-valid-from = Valable à partir du
register-leanix-valid-to = Valable jusqu’au
register-leanix-not-type-not-in-leanix = { $name } : votre espace de travail LeanIX n’a pas ce type.
register-leanix-not-type-has-no-place = { $count ->
    [one] { $name } : 1 élément. Votre registre n’a pas ce type.
   *[other] { $name } : { $count } éléments. Votre registre n’a pas ce type.
}
register-leanix-not-parent-has-no-place = { $count ->
    [one] { $name } : 1 élément fait partie d’un autre dans LeanIX. Votre registre ne le conserve pas pour ce type.
   *[other] { $name } : { $count } éléments font partie d’un autre dans LeanIX. Votre registre ne le conserve pas pour ce type.
}
register-leanix-not-other-end-not-here = { $count ->
    [one] { $name } : 1 lien mène à un élément qui n’est pas ici.
   *[other] { $name } : { $count } liens mènent à des éléments qui ne sont pas ici.
}
register-leanix-not-value-unknown = { $count ->
    [one] { $name } : 1 élément a une valeur que votre registre ne connaît pas.
   *[other] { $name } : { $count } éléments ont une valeur que votre registre ne connaît pas.
}
register-leanix-not-shortened = { $count ->
    [one] { $name } : 1 texte était trop long et a été raccourci.
   *[other] { $name } : { $count } textes étaient trop longs et ont été raccourcis.
}
register-leanix-not-relations = { $count ->
    [one] Des liens de 1 autre sorte, que votre registre n’a pas.
   *[other] Des liens de { $count } autres sortes, que votre registre n’a pas.
}
register-leanix-same-name = { $count ->
    [one] 1 nouvel élément porte le même nom qu’un élément que vous avez déjà. Il est ajouté à côté.
   *[other] { $count } nouveaux éléments portent le même nom qu’un élément que vous avez déjà. Ils sont ajoutés à côté.
}
register-leanix-count-items = { $count ->
    [one] 1 élément
   *[other] { $count } éléments
}
register-leanix-count-links = { $count ->
    [one] 1 lien
   *[other] { $count } liens
}
register-leanix-ask = { $count ->
    [one] Importer 1 élément et supprimer ce que vous avez coché ?
   *[other] Importer { $count } éléments et supprimer ce que vous avez coché ?
}
register-leanix-kept = { $count ->
    [one] Vous avez gardé votre propre valeur à 1 endroit.
   *[other] Vous avez gardé votre propre valeur à { $count } endroits.
}
register-leanix-deletes = Supprime { $items } de votre brouillon.
register-leanix-done = Terminé
register-leanix-in-step = Ces modifications parviennent ensuite à votre équipe comme le reste de l’espace de travail.
register-leanix-from = De LeanIX, lu le { $date }.
register-leanix-differs = LeanIX a une autre valeur pour « { $field } » :
