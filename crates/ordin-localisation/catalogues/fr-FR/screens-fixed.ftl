# Words of the engineering views and the fixed screens (ScreensModule.md: Engineering views, Check it,
# What Ordin remembers, Knowledge, Team knowledge, the Slack channel screen, the Jira pieces and the
# automatic-publishing line). Other parts of the screens module keep their words in their own
# `screens-<area>.ftl` file; an id is defined in exactly one file.
#
# Ids the spec lists keep the spec's text. The ids under the heading "Chosen here" are not in the spec
# (SPEC-GAP-6 of the engineering and fixed views): a label or title the spec draws but does not name.

## Engineering views: the code-checking question and the problems line (SM-SF-2, SM-SF-3)

changes-problems-none = Aucun nouveau problème
changes-problems-count = { $count ->
    [one] { $count } nouveau problème
   *[other] { $count } nouveaux problèmes
}
changes-problems-unchecked = Pas de vérification des nouveaux problèmes : certains fichiers modifiés n'avaient pas de vérification du code.
changes-problems-unchecked-also = Certains fichiers modifiés n'avaient pas de vérification du code, il peut donc y avoir d'autres problèmes.
code-checking-label = Vérification du code
code-checking-ask-title = Activer la vérification du code pour { $project } ?
# safety
code-checking-ask-body = La vérification du code exécute les scripts de build et les extensions de ce projet sur votre ordinateur. Activez-la seulement si vous faites confiance à l'origine de ce projet.
code-checking-yes = Activer
code-checking-no = Laisser désactivé
code-checking-turn-off = Désactiver
code-checking-on = La vérification du code est activée pour ce projet.
code-checking-off = La vérification du code est désactivée pour ce projet.
code-checking-unanswered = La vérification du code n'a pas encore été activée pour ce projet.
project-checks-title = Commandes de vérification
project-checks-none = Aucune vérification définie
project-checks-add = Ajouter une commande de vérification
server-no-code-views = Les vues du code ne sont pas encore disponibles pour les espaces de travail sur un serveur.

## Check it (11 §5.30, UX-A63)

check-it = Vérifier
check-checked-by-ordin = Vérifié par ordin
check-checked-at = Vérifié { $time }, par rapport à la version utilisée
check-all-passed = Toutes les vérifications ont réussi.

## What Ordin remembers (ADR-111, SM-SF-4 to SM-SF-6)

memory-tab-facts = Faits
memory-tab-things = Éléments
memory-tab-to-check = À vérifier
memory-to-check-line = { $count ->
    [one] { $count } élément en attente de votre vérification
   *[other] { $count } éléments en attente de votre vérification
}
memory-kind-happened = Un événement
memory-kind-known = Un fait connu
memory-kind-summary = Une synthèse
memory-true-since = Vrai depuis le { $date }
memory-true-between = Vrai du { $from } au { $until }
memory-replaced = Remplacé : « { $statement } »
memory-fading = En perte de vitesse — non utilisé depuis le { $date }
memory-scope-workspace = Cet espace de travail
memory-scope-everywhere = Tous les espaces de travail
memory-out-of-date = peut être périmé
memory-from-conversation = Issu de notre conversation
memory-from-agent = De { $agent }
memory-from-an-agent = D'un agent
memory-from-document = Tiré de { $source }
memory-from-page = D'une page de connaissances
memory-from-team = De votre équipe
memory-from-you = Rédigé par vous
memory-correct = Corriger
memory-correct-label = Corriger ce fait
memory-correct-save = Enregistrer
memory-correct-cancel = Annuler
memory-corrected = Corrigé. Ordin utilisera la nouvelle formulation.
memory-everywhere = Retenir partout
memory-everywhere-done = Retenu dans tous les espaces de travail.
memory-keep = Garder
memory-kept = Conservé. Ordin continuera à s'en servir.
memory-history = Historique
memory-history-title = Évolution de ce fait
memory-history-version = { $statement } · { $when }
memory-made-from-count = { $count ->
    [one] Créé à partir de { $count } fait
   *[other] Créé à partir de { $count } faits
}
memory-forget-confirm = Oublier ce fait ?
memory-forget-confirm-summaries = { $count ->
    [one] Cela oublie aussi { $count } synthèse créée à partir de lui.
   *[other] Cela oublie aussi { $count } synthèses créées à partir de lui.
}
memory-forgotten = Oublié. Ordin n'utilisera plus cela.
memory-things-search = Rechercher un élément
memory-thing-counts = { $facts ->
    [one] { $facts } fait
   *[other] { $facts } faits
 } · { $links ->
    [one] { $links } lien
   *[other] { $links } liens
 }
memory-thing-also-called = Aussi appelé { $names }
memory-explained-in = Expliqué dans { $page }
memory-open-page = Ouvrir la page
memory-link-line = { $from } { $kind } { $to } · depuis le { $date }
memory-link-line-ended = { $from } { $kind } { $to } · du { $since } au { $until }
memory-link-by-person = Défini par vous
memory-link-by-page = Issu de la page { $page }
memory-link-correct = Corriger
memory-link-correct-title = Corriger ce lien
memory-link-correct-help = Indiquez en quelques mots comment ces deux éléments sont liés.
memory-link-forget = Oublier
memory-link-forget-confirm = Oublier que { $from } { $kind } { $to } ? Les faits restent.
memory-thing-forget = Oublier tout ce qui concerne cet élément…
memory-thing-forget-confirm = Oublier tout ce qui concerne { $thing } ? Cela oublie { $facts ->
    [one] { $facts } fait
   *[other] { $facts } faits
 } et { $links ->
    [one] { $links } lien
   *[other] { $links } liens
 }.
memory-thing-forget-confirm-summaries = { $summaries ->
    [one] Cela oublie aussi { $summaries } synthèse créée à partir de ceux-ci.
   *[other] Cela oublie aussi { $summaries } synthèses créées à partir de ceux-ci.
}
memory-thing-forget-verb = Tout oublier
memory-thing-forgotten = Oublié. Ordin n'utilisera plus rien concernant { $thing }.
memory-thing-count-changed = Quelque chose concernant { $thing } a changé pendant votre décision. Vérifiez à nouveau les chiffres.
memory-same-as = Identique à…
memory-same-as-title = À quel élément { $thing } est-il identique ?
memory-same-as-help = Les deux deviennent un seul. { $thing } devient un autre nom de celui que vous choisissez.
memory-same-as-verb = Les réunir
memory-same-as-done = { $merged } est désormais un autre nom de { $kept }.
memory-things-empty = Ordin n'a encore noté aucun élément dans cet espace de travail. Lorsqu'il apprend qui ou ce qu'est un fait, ils apparaissent ici.
memory-remembered-by = Retenu par { $agent }
memory-remembered-by-ordin = Retenu par Ordin
memory-used = Ce qu'Ordin a utilisé
memory-used-title = Ce qu'Ordin a utilisé pour cette réponse
memory-used-gone = { $count ->
    [one] { $count } élément a été oublié depuis.
   *[other] { $count } éléments ont été oubliés depuis.
}
memory-used-page = { $page } › { $section }
memory-remembered-in-run = Retenu pendant cette exécution
memory-remembered-none = Rien n'a été retenu pendant cette exécution.
memory-held-title = Rédigé par des agents, en attente de votre décision
memory-held-intro = Ordin n'utilise pas ceci tant que vous ne l'avez pas gardé. Ce que vous laissez ici est supprimé au bout de 30 jours.
memory-held-by-agent = Rédigé par { $agent }
memory-held-by-an-agent = Rédigé par un agent
memory-held-from-colleague = Issu d'un fichier partagé par un collègue
memory-held-about = À propos de { $about }
memory-held-cites = Indique qu'il provient de { $source }
memory-held-names = Noms
memory-held-links = Liens
memory-held-link = { $from } { $kind } { $to }
memory-held-link-ended = { $from } { $kind } { $to } · n'est plus vrai
memory-held-link-sure = { $percent } % sûr
memory-held-needs-check = Peut contenir des données personnelles. Si vous le gardez, il n'est pas partagé avec votre équipe tant que vous ne l'avez pas vérifié.
memory-held-discard = Ne pas garder
memory-held-kept = Conservé. Ordin utilisera ceci désormais.
memory-held-discarded = Non conservé. Ordin n'utilisera pas ceci.
memory-held-empty = Rien de rédigé par des agents n'attend votre décision.
memory-citations-title = Sources à confirmer
memory-citations-intro = Un agent a indiqué la source de chaque fait ci-dessous. Tant que vous ne l'avez pas confirmée, le fait reste sur cet ordinateur et n'est pas partagé avec votre équipe.
memory-cited-by-agent = { $agent } indique que cela provient de { $source } (version { $version })
memory-cited-by-an-agent = Un agent indique que cela provient de { $source } (version { $version })
memory-citation-confirm = Confirmer la source
memory-citation-confirmed = Confirmé. Ce fait peut désormais être partagé avec votre équipe.
memory-citations-empty = Aucune source n'attend votre confirmation.
memory-citation-select = Sélectionner « { $statement } »
memory-citations-select-all = Tout sélectionner
memory-citations-select-none = Ne rien sélectionner
memory-citations-confirm-selected = Confirmer la sélection ({ $count })
memory-citations-confirmed-count = { $count } sources confirmées. Ces faits peuvent désormais être partagés avec votre équipe.

## Automatic publishing of a linked folder (SM-SF-7)

confluence-auto-on = Vos propres modifications ici sont publiées automatiquement sur Confluence.
confluence-auto-off = Les modifications ici ne sont pas publiées automatiquement. Elles attendent dans Prêt à publier, car { $names } peut exécuter des programmes capables de modifier ces fichiers.
confluence-auto-off-more = { $names } et { $count } de plus
confluence-auto-an-agent = un agent
confluence-auto-a-crew = une équipe d'agents
confluence-auto-how-to-turn-on = Pour publier à nouveau automatiquement, retirez leur accès à ce dossier.

## Publishing a folder to Confluence (SM-FP-1, SM-PC-2)

publish-confluence-find = Trouver la page Confluence sous laquelle publier
publish-confluence-search = Rechercher
publish-confluence-nothing = Aucune page Confluence ne correspond à cette recherche.
publish-confluence-waiting = En attente de votre approbation pour publier ce dossier sur Confluence.
publish-confluence-ready-heading = Prêt à publier
publish-confluence-ready-none = Rien n'attend d'être publié.

## Knowledge: page links (ADR-104)

knowledge-link-missing = Aucune page nommée { $name }
knowledge-links-in-title = Pages qui renvoient ici
knowledge-links-in-none = Aucune autre page ne renvoie encore ici.
knowledge-links-out-title = Liens de cette page
knowledge-links-truncated = { $count } liens supplémentaires ne sont pas listés.
knowledge-other-names = Aussi appelée { $names }
knowledge-other-names-hint = Autres noms de cette page, un par ligne. Les liens qui les utilisent trouvent cette page.
knowledge-tags-hint = Étiquettes, séparées par des virgules
knowledge-name-in-use = « { $name } » est déjà le nom d'une autre page ; il n'est donc pas utilisé pour celle-ci.
knowledge-title-in-use = Le fichier a reçu le titre « { $title } », qu'une autre page possède déjà. Cette page conserve son titre.
knowledge-suggestions-title = Suggestions
knowledge-suggest-link = Relier « { $words } » à { $page } ?
knowledge-suggest-duplicate = Cette page et { $page } ont presque le même nom. Elles traitent peut-être du même sujet.
knowledge-suggest-duplicate-text = Cette page et { $page } disent à peu près la même chose. Elles traitent peut-être du même sujet.
knowledge-renamed-links = Les liens de { $count } autres pages ont été mis à jour avec le nouveau titre.
knowledge-filter-hint = Filtrer les pages — essayez tag:suppliers ou state:out-of-date
knowledge-not-adopted = { $count } fichiers du dossier de connaissances ne sont pas des pages
knowledge-not-adopted-limit = Cet espace de travail conserve déjà 500 pages.
knowledge-not-adopted-large = Le fichier est trop long pour être conservé comme page.
knowledge-not-adopted-header = Le bloc en haut du fichier ne peut pas être lu.
knowledge-not-adopted-other-workspace = Il s'agit d'une copie d'une page appartenant à un autre espace de travail.

## Knowledge: embedded pages and links while typing (ADR-152)

knowledge-embed-from = Extrait de { $page }
knowledge-embed-open = Ouvrir la page
knowledge-embed-truncated = Cette partie est trop longue pour être affichée ici. Ouvrez la page pour lire la suite.
knowledge-embed-section-missing = { $page } n’a aucun titre nommé { $section }
knowledge-embed-repeated = { $page } est déjà affichée plus haut
knowledge-embed-not-shown = { $page } n’est pas affichée ici. Ouvrez-la pour la lire.
knowledge-link-none = Aucune page portant ce nom
knowledge-link-count = { $count } pages correspondent

## Team knowledge (ADR-103, ADR-110)

team-share-dialog-pick = Choisissez un dossier dans un dépôt GitHub ou GitLab
team-share-dialog-address = Ou collez l'adresse du dossier depuis GitHub ou GitLab
team-share-dialog-address-invalid = Collez l'adresse d'un dossier telle que GitHub ou GitLab l'affiche.
team-share-dialog-history = Ce que vous partagez reste dans l'historique du dépôt, même après suppression.
team-header = Connaissances d'équipe : { $folder }
team-available = { $facts ->
    [one] { $facts } nouveau fait
   *[other] { $facts } nouveaux faits
 } et { $pages ->
    [one] { $pages } page
   *[other] { $pages } pages
 } de { $people }
team-get = Récupérer la mémoire et les pages de connaissances de votre équipe
team-share = Partager la mémoire et les pages de connaissances d'Ordin avec votre équipe
team-share-what = Faits, types de faits, liens entre eux, source de chaque fait, et pages de connaissances. Vos conversations et vos documents eux-mêmes restent sur cet ordinateur.
team-panel-label = Votre équipe
team-share-outcome = Votre partage de { $facts ->
    [one] { $facts } fait
   *[other] { $facts } faits
 } et { $pages ->
    [one] { $pages } page
   *[other] { $pages } pages
 } attend votre approbation dans À traiter.
team-get-outcome = Reçu { $facts ->
    [one] { $facts } fait
   *[other] { $facts } faits
 } et { $pages ->
    [one] { $pages } page
   *[other] { $pages } pages
 } de votre équipe.
team-nothing-to-share = Rien de nouveau à partager.
team-held-for-check = { $count ->
    [one] { $count } fait attend votre vérification
   *[other] { $count } faits attendent votre vérification
}
team-check-keep = Le garder
team-not-taken-title = Non pris en compte
team-not-taken-file = { $file } n'a pas pu être lu.
team-not-taken-fact = Un fait partagé n'a pas été pris en compte : il ressemble à une instruction ou enfreint une règle.
team-shared-by = Partagé par { $name }, le { $date }
team-cites-their-files = Cite des fichiers sur l'ordinateur de { $name }
team-folder-large = Le dossier de cette équipe est très volumineux ; le récupérer peut prendre un certain temps.
team-stop = Arrêter le partage avec l'équipe
team-stop-confirm = Arrêter le partage avec l'équipe ? Tout reste en place ici et dans le dossier de l'équipe ; Partager et Récupérer ne sont plus proposés.
team-stop-verb = Arrêter le partage
team-busy-checking = Vérification des connaissances de votre équipe…
team-busy-getting = Récupération de ce que l'équipe a appris…
team-busy-sharing = Préparation de votre partage…
team-also-reads = Lit aussi
team-read-another = Lire les connaissances d'une autre équipe…
team-read-dialog-intro = Les agents de cet espace de travail utiliseront les connaissances de cette équipe. Rien de celles-ci n'est partagé vers { $folder } à moins que vous ne les adoptiez.
team-read-verb = Commencer la lecture
team-stop-reading = Arrêter la lecture
team-stop-reading-confirm = Arrêter la lecture de { $folder } ? Ses connaissances quittent cet espace de travail. Ce que vous avez adopté reste.
team-set-by-company = Défini dans vos paramètres partagés
team-folder-counts = { $facts ->
    [one] { $facts } fait
   *[other] { $facts } faits
 } et { $pages ->
    [one] { $pages } page
   *[other] { $pages } pages
 }
team-folder-no-access = Vous ne pouvez pas encore ouvrir { $name }.
team-folder-review-not-required = { $name } est configuré pour exiger une relecture, mais ses modifications ne sont pas relues.
team-folder-review-cannot-tell = { $name } est configuré pour exiger une relecture, mais ordin ne peut pas voir ses règles de relecture avec vos accès.
team-workspace-large = Cet espace de travail contient désormais plus de 100 000 faits. Les recherches peuvent ralentir ; pensez à ne lire que les parties d'un dossier dont vous avez besoin.
team-adopted-from = Adopté depuis { $folder }
team-changed-at-source = Modifié à sa source depuis que vous l'avez adopté
team-removed-at-source = Supprimé à sa source
team-from-folder = Depuis { $folder }
team-read-only-page = Cette page appartient au dossier d'une autre équipe. Adoptez-la pour la modifier.
team-no-own-folder = Cet espace de travail lit les connaissances que vos paramètres partagés désignent, mais ne les partage pas vers un dossier d'équipe.

## A team workspace (ScreensModule.md SM-TW-1 to SM-TW-12, ADR-121)

team-ws-share-whole = Partager tout l'espace de travail
team-ws-share-whole-line = Seules les connaissances de cet espace de travail sont partagées avec votre équipe.
team-ws-shared-with = Partagé avec toutes les personnes pouvant ouvrir { $folder }.
team-ws-share-title = Partager { $workspace } comme espace de travail d'équipe
team-ws-results-label = Où les résultats sont enregistrés
team-ws-results-team-folder = Dans le dossier de l'équipe
team-ws-preview-places = Lieux que chacun reliera avec sa propre connexion : { $places }
team-ws-preview-no-places = Aucun lieu n'est encore relié.
team-ws-preview-stays = Reste sur cet ordinateur : { $names }
team-ws-preview-agents = Agents
team-ws-agent-access = { $agent }, qui peut { $access }
team-ws-preview-architecture = L'architecture de cet espace de travail
team-ws-preview-architecture-not = L'architecture de cet espace de travail n'est pas incluse, car un autre espace de travail l'utilise aussi. Vous pourrez la partager ensuite sous Architecture.
team-ws-preview-knowledge = { $facts ->
    [one] 1 fait
   *[other] { $facts } faits
 } et { $pages ->
    [one] 1 page
   *[other] { $pages } pages
 }
team-ws-preview-register = Registre d'architecture : { $name }
team-ws-preview-results = Les résultats seront enregistrés dans { $place }
team-ws-share-intro = Toute personne pouvant ouvrir ce dossier pourra ouvrir cet espace de travail avec les mêmes lieux et agents, voir ses résultats et voir ce que chacun a fait. Vos conversations restent les vôtres.
team-ws-share-verb = Partager
team-ws-share-address = L'adresse d'un dépôt GitHub ou GitLab
team-ws-share-address-hint = Ordin range l'espace de travail à la racine du dépôt. Un dépôt contient un seul espace de travail d'équipe.
team-ws-share-address-invalid = Collez l'adresse du dépôt, par exemple https://github.com/team/space ou git@github.com:team/space.git.
team-ws-share-looking = Consultation du dépôt…
team-ws-open-title = Ouvrir un espace de travail d'équipe
team-ws-open-address = Collez l'adresse du dossier de l'équipe depuis GitHub ou GitLab
team-ws-open-address-invalid = Collez l'adresse du dépôt, par exemple git@github.com:team/space.git, ou l'adresse d'un dossier telle que GitHub ou GitLab l'affiche.
team-ws-open-continue = Continuer
team-ws-open-name = Nom sur cet ordinateur
team-ws-open-name-in-use = Un autre espace de travail porte déjà ce nom. Choisissez-en un autre.
team-ws-reach-no-access = Vous n'avez pas accès
team-ws-reach-sign-in = Connectez-vous pour relier ceci
team-ws-reach-not-set-up = Non configuré sur cet ordinateur
team-ws-reach-cannot-tell = Impossible de vérifier pour l'instant ; ordin réessaiera plus tard
team-ws-agent-already-here = Déjà sur cet ordinateur
team-ws-agent-not-found = Absent de votre bibliothèque d'agents, il ne sera donc pas ajouté
team-ws-open-intro = L'ouverture relie ces lieux à vos propres connexions et donne à ces agents l'accès indiqué. Vos conversations restent les vôtres.
team-ws-open-verb = Ouvrir
# SM-TW-ER-1: a repository that holds no team workspace yet.
team-ws-start-intro = Ce dépôt ne contient pas encore d'espace de travail d'équipe. Créez-en un ici, et toute personne pouvant ouvrir le dépôt pourra le rejoindre.
team-ws-start-verb = Créer l'espace de travail d'équipe
team-ws-start-read-only = Ce dépôt ne contient pas encore d'espace de travail d'équipe, et vous pouvez seulement le lire. Demandez à quelqu'un qui peut le modifier d'en créer un.
team-ws-busy-opening = Ouverture de l'espace de travail d'équipe…
team-ws-header = Espace de travail d'équipe : { $folder }
team-ws-proposed = En attente de votre approbation pour le partage
team-ws-place-no-access = { $place } : vous n'y avez pas accès
team-ws-place-removal-waits = { $place } a été retiré par votre équipe ; il reste jusqu'à l'envoi de vos modifications.
team-ws-place-waiting = { $place } est injoignable pour l'instant ; ordin réessaiera plus tard.
team-ws-agent-not-here = { $agent } n'est pas sur cet ordinateur.
team-ws-results-in = Les résultats sont enregistrés dans { $place }
team-ws-change-results = Modifier…
team-ws-results-here-only = Vos résultats restent sur cet ordinateur : vous pouvez lire cet espace de travail d'équipe mais non y ajouter.
team-ws-unsent-results = { $count ->
    [one] 1 résultat attend d'être partagé
   *[other] { $count } résultats attendent d'être partagés
 }
team-ws-grants-waiting = { $count ->
    [one] 1 modification de votre équipe vous attend
   *[other] { $count } modifications de votre équipe vous attendent
 }
team-ws-grants-review = Relire
team-ws-grant-new-agent = { $person } a ajouté { $agent }, qui peut { $access } — Autoriser ?
team-ws-grant-more-access = { $person } a donné à { $agent } un accès plus étendu : il peut { $access } — Autoriser ?
team-ws-access-change = lire et modifier { $places }
team-ws-access-read = lire { $places }
team-ws-access-and = { $first } et { $second }
team-ws-grant-left-out = Exclu parce que vous ne pouvez pas les ouvrir : { $places }
team-ws-grant-allow = Autoriser
team-ws-grant-decline = Ne pas autoriser
team-ws-grant-allowed = Autorisé. { $agent } peut utiliser ce que votre équipe lui a donné.
team-ws-grant-declined = Non autorisé. Rien n'a changé sur cet ordinateur.
team-ws-activity-by = { $person } · { $agent }
team-ws-activity-you = Vous
team-ws-activity-untitled = Une tâche
team-ws-outcome-failed = Non terminée
team-ws-outcome-stopped = Arrêtée
team-ws-result-not-here = Pas encore sur cet ordinateur. Récupérez la mémoire et les pages de connaissances de votre équipe pour l'amener ici.
team-ws-activity-replaced = La modification de { $person } sur { $subject } a été remplacée par le partage ultérieur de { $other }
team-ws-activity-not-shared = Pas encore partagé
team-ws-someone = Quelqu'un
team-ws-says-it-was = (indique que c'était { $person })
team-ws-activity-more = Afficher les plus anciennes
team-ws-activity-empty = Rien n'a encore été fait ici. Les tâches lancées par votre équipe dans cet espace de travail apparaissent ici.
# SM-TS-1 to SM-TS-3: a team workspace through a team server.
team-ws-share-through = Partager par
team-ws-share-through-repository = Le dépôt de l'équipe
team-ws-share-through-server = Un serveur d'équipe
team-ws-pick-team = Choisissez une équipe
team-ws-share-intro-server = Tous les membres de cette équipe peuvent ouvrir cet espace de travail avec les mêmes emplacements et agents, voir ses résultats et voir ce que chacun a fait. Vos conversations restent à vous.
team-ws-open-from-server = Choisissez un espace de travail sur un serveur d'équipe
team-ws-open-address-or = Ou collez l'adresse du dossier de l'équipe depuis GitHub ou GitLab
team-ws-through-repository = Partagé par le dépôt de l'équipe
team-ws-through-server = Partagé par le serveur d'équipe { $server }
team-ws-move-to-server = Déplacer vers un serveur d'équipe…
team-ws-move-to-repository = Déplacer vers un dépôt…
team-ws-move-title = Déplacer { $workspace }
team-ws-move-to-server-body = Tout ce que l'équipe partage est copié sur le serveur d'équipe, et les ordinateurs de votre équipe suivent d'eux-mêmes. Le dépôt garde sa copie, avec une note indiquant où l'espace de travail est parti.
team-ws-move-to-repository-body = Tout ce que l'équipe partage est copié dans le dépôt, et les ordinateurs de votre équipe suivent d'eux-mêmes dès qu'ils peuvent l'ouvrir. Le serveur d'équipe garde sa copie, marquée comme déplacée.
team-ws-move-verb = Déplacer
team-ws-moving = Déplacement de l'espace de travail…
team-ws-moved = Déplacé. Les ordinateurs de votre équipe suivent d'eux-mêmes.
team-server-team = { $team } · { $server }
team-server-role-owner = { $team } : vous êtes propriétaire
team-server-role-member = { $team } : vous êtes membre
team-server-role-reader = { $team } : vous pouvez lire
knowledge-sources-open = Sources de connaissances…
knowledge-sources-title = Sources de connaissances de { $team }
knowledge-sources-intro = Le serveur de l'équipe lit ces emplacements. Toute l'équipe reçoit des réponses issues de chacun d'eux.
knowledge-sources-none = Il n'y a pas encore de source de connaissances.
knowledge-source-reading = Première lecture en cours
knowledge-source-ready = { $count ->
    [one] 1 document
   *[other] { $count } documents
  }
knowledge-source-refused = Ne peut plus être ouverte : rien n'en est utilisé dans les réponses
knowledge-source-unreachable = Ne répond pas pour le moment ; les réponses utilisent ce qui a déjà été lu
knowledge-source-left-out = { $count ->
    [one] 1 document a été écarté
   *[other] { $count } documents ont été écartés
  }
knowledge-source-stated = { $person } a indiqué que tout le monde peut la lire, { $time }
knowledge-source-add = Ajouter une source…
knowledge-source-add-title = Ajouter une source pour { $team }
knowledge-source-add-verb = Ajouter
knowledge-source-kind = Type
knowledge-source-kind-git = Dépôt Git
knowledge-source-kind-confluence = Espace Confluence
knowledge-source-git-address = Adresse du dépôt, commençant par https
knowledge-source-git-branch = Branche
knowledge-source-confluence-address = Adresse du site Confluence, commençant par https
knowledge-source-confluence-space = Clé de l'espace
knowledge-source-credential = Nom de la connexion du serveur, si la source est privée
knowledge-source-credential-hint = La personne qui gère le serveur y ajoute la connexion et vous en donne le nom.
knowledge-source-everyone = Tout le monde dans cette équipe, maintenant et plus tard, peut la lire en entier
knowledge-source-remove = Retirer…
knowledge-source-remove-named = Retirer { $source }…
knowledge-source-remove-title = Retirer { $source } ?
knowledge-source-remove-body = Le serveur de l'équipe supprime tout ce qu'il en a lu. Rien ne change dans la source elle-même.
knowledge-source-remove-verb = Retirer
team-ws-leave = Quitter l'espace de travail d'équipe
team-ws-leave-title = Quitter { $workspace } ?
team-ws-leave-body = Il reste sur cet ordinateur comme votre propre espace de travail, avec tout son contenu. Vous arrêtez de partager avec l'équipe et de recevoir ce qu'elle partage. Rien ne change dans le dossier de l'équipe.
team-ws-leave-verb = Quitter
team-ws-left = Vous avez quitté l'espace de travail d'équipe. Tout est toujours là.
team-ws-error-folder-taken = Ce dépôt contient déjà un espace de travail d'équipe. Ouvrez-le plutôt avec « Ouvrir un espace de travail d'équipe… ».
team-ws-problem-results-no-access = Vous ne pouvez pas ouvrir l'emplacement où l'équipe enregistre les résultats : vos résultats restent donc sur cet ordinateur.
team-ws-problem-result-too-large = { $file } est trop volumineux pour être partagé ; il reste sur cet ordinateur.
team-ws-problem-result-kept = Un collègue a enregistré un résultat portant le même nom : les deux sont conservés, et le vôtre s'appelle maintenant { $file }.
team-ws-problem-result-not-taken = Le { $file } d'un collègue n'a pas été importé ici, car le vôtre porte le même nom. Renommez le vôtre, puis récupérez à nouveau la mémoire et les pages de connaissances de votre équipe.
team-ws-problem-description = Les paramètres de cet espace de travail d'équipe ne peuvent pas être lus ; les dernières modifications de votre équipe n'ont donc pas été prises en compte.
team-ws-problem-format-newer = Cet espace de travail d'équipe nécessite une version plus récente d'ordin pour prendre en compte les dernières modifications de votre équipe.
team-ws-problem-name-in-use = Votre équipe a renommé cet espace de travail, mais un autre espace de travail ici porte déjà ce nom.

## Slack channel screen (ADR-102)

slack-link-kept-from = Messages du { $date }, date à laquelle vous l'avez relié
slack-link-older-not-read = Certains messages plus anciens n'ont pas été lus.
slack-link-no-access = Vous ne faites plus partie de #{ $channel }, donc ordin ne peut pas le lire.
slack-ordin-reads = Autoriser Ordin à consulter les nouveaux messages
slack-ordin-reads-note = Ordin lit les nouveaux messages pendant qu'il est ouvert et vous demande avant de publier.
slack-message-instruction-note = Ce message demande à ordin de faire quelque chose. Il est affiché uniquement à titre d'information.

## Jira pieces (ADR-106)

jira-add-to-workspace = Ticket Jira…
jira-add-paste = Collez l'adresse du ticket depuis Jira
jira-add-search = Ou recherchez parmi vos tickets Jira
jira-add-none = Aucun ticket ne correspond.
jira-add-not-connected = Connectez Jira dans les paramètres pour relier un ticket.
handover-jira-issue-label = Quel ticket ?
handover-jira-issue-new = Un nouveau ticket sera créé dans { $project }
handover-jira-use-existing = Utiliser un ticket existant…
jira-item-changed = Modifié dans Jira, { $time }
jira-item-bring-in = Importer la nouvelle version

## Chosen here (SPEC-GAP-6): words the spec draws but gives no id for

engineering-editor-title = Éditeur de code
engineering-changes-title = Modifications en attente
engineering-terminal-title = Terminal
engineering-terminal-tab = Terminal : { $repository }
engineering-settings-title = Paramètres du projet
engineering-save = Enregistrer
engineering-editor-failed = L'éditeur de code n'a pas pu s'ouvrir. Fermez ce fichier et rouvrez-le ; si cela échoue encore, redémarrez ordin.
engineering-discard-edits = Abandonner mes modifications
engineering-keep-yours = Garder la mienne
engineering-commit-message = Message de ce commit
engineering-commit-and-push = Commit et push
engineering-check-remove = Supprimer
engineering-tests-passed = Tests réussis
engineering-tests-failed = Tests échoués
check-running = Vérification…
check-fix-it = Corriger
check-ask-ordin-to-fix = Demander à { $coordinator } de corriger
check-change-it-yourself = Modifier vous-même
check-ask-ordin-text = La vérification a trouvé un problème avec { $subject } : { $finding } Pouvez-vous le corriger ?
check-asked-ordin = Envoyé à Ordin ; la réponse se trouve dans la conversation.
# The Checker's findings (Checker.md step 40, CHK-MSG-1); $part is the part's name.
check-part-invalid = { $part } ne passe pas l'une des vérifications d'ordin.
check-parts-disagree = Deux parties de cet agent affirment des choses différentes sur { $what } : { $part_a } et { $part_b }.
check-choose-packs = Choisissez quel { $class } cet agent utilise lorsque l'espace de travail ne l'indique pas.
check-format-cannot-hold = Le format { $format } ne peut pas contenir { $what }, donc cela sera omis.
check-no-place-in-agent = { $what } n'a pas sa place dans un agent ordin.
check-whole-repository = Vérifié avec l'ensemble de { $repository }.
check-agent-would-not-pass = { $agent } ne passerait plus ses vérifications : { $reason }
check-trust-needs-it-approval = { $tool } exécute un programme sur cet ordinateur que la politique de votre organisation n'a pas approuvé.
check-tool-not-allowed = { $tool } ne fait pas partie des outils autorisés par votre organisation.
check-job-not-covered = Aucune tâche n'accomplit le travail « { $job } ».
check-name-collision = Un autre agent ici s'appelle déjà « { $name } ».
check-task-name-not-verb = La tâche « { $task } » devrait être nommée d'après ce qu'elle fait, en commençant par un verbe, comme « Résumer ».
check-task-form-invalid = La tâche « { $task } » ne peut pas afficher son formulaire : ses champs ou le texte qui les utilise ne correspondent pas.
check-text-too-long = { $field } est trop long.
check-date-ambiguous = { $field } contient une date qui peut se lire de deux façons. Écrivez-la sous la forme 2026-01-31.
check-borrowed-unreachable = { $part } provient d'un dépôt auquel les personnes utilisant cet agent ne peuvent pas accéder.
check-borrowed-apm-unsupported = { $count ->
    [one] Une partie empruntée
   *[other] { $count } parties empruntées
} ne peut pas être conservée au format APM.
check-bare-command-name = Écrivez la commande « { $command } » précédée du nom de son agent, afin qu'elle ne soit pas confondue avec celle d'un autre agent.
check-publish-gate-not-met = Cet agent ne peut pas encore être publié : { $reason }
check-installed-part-gone = { $part } n'est plus dans son dépôt.
check-installed-part-withdrawn = { $part } a été retiré.
check-withdrawal-invalid = Le retrait de { $part } ne peut pas être effectué tel qu'écrit.
check-agent-stops = { $agent } cesserait de fonctionner.
check-vocabulary-term-cited = « { $term } » est encore utilisé par { $parts }.
check-vocabulary-status-fixed = « { $term } » est l'un des états fixes d'ordin et ne peut pas être retiré.
check-lifecycle-invalid = { $part } a un statut qu'ordin ne reconnaît pas.
agents-made-of = De quoi est composé { $agent }
# SM-AG-1 to SM-AG-3: remove an agent, and accept or decline its update.
agent-remove = Supprimer { $agent }…
agent-remove-title = Supprimer { $agent } de cet espace de travail ?
agent-remove-body = { $agent } ne fonctionnera plus dans cet espace de travail. Les autres espaces de travail qui l'utilisent le conservent.
agent-remove-verb = Supprimer
agent-removed = { $agent } est supprimé de cet espace de travail.
agent-update-heading = Une nouvelle version de { $agent } est prête.
agent-update = Mettre à jour
agent-update-decline = Pas maintenant
agent-update-change-unknown = Quelque chose concernant ce qu'il peut faire a changé.
may-do-tool-added = Il peut désormais utiliser { $name }.
may-do-tool-removed = Il ne peut plus utiliser { $name }.
may-do-read-added = Il peut désormais lire davantage qu'auparavant.
may-do-read-removed = Il ne peut plus lire une partie de ce qu'il pouvait lire.
may-do-connection-added = Il peut désormais se connecter à { $name }.
may-do-connection-removed = Il ne peut plus se connecter à { $name }.
may-do-policy-changed = Ce qu'il peut faire sans demander a changé.
may-do-declaration-changed = Ce qu'il affirme faire a changé.
may-do-authority-changed = La marge de décision dont il dispose a changé.
fixed-show-more = Afficher plus
fixed-back = Retour
fixed-nothing-here = Rien ici pour l'instant.
# SM-EM-1: the empty Agents and Knowledge screens say what to do.
agents-none-yet = Aucun agent dans cet espace de travail pour l'instant. Demandez à Ordin d'en trouver un pour ce travail.

## The agent library (SM-AL-1 to SM-AL-4)
library-title = Bibliothèque d'agents
library-browse = Parcourir la bibliothèque d'agents
library-from = Depuis : { $from }
library-suggested = Ordin suggère celui-ci
library-uses = Utilise : { $uses }
library-add = L'ajouter
library-adding = Ajout de { $agent }…
library-added = { $agent } est ajouté à cet espace de travail. Dites à Ordin d'y aller dans la conversation.
library-already-added = Déjà ajouté à cet espace de travail.
library-in-workspace = Ajouté à cet espace de travail
library-unavailable = Cet agent ne peut pas être configuré pour cet espace de travail.
library-needs-approval = Cet agent doit être approuvé dans vos paramètres partagés avant de pouvoir être ajouté.
library-unsafe = Cet agent n'a pas pu être ajouté en toute sécurité.

## Who may use which folder (SM-FA-1, SM-FA-2)
folder-access-heading = Ce qu'il peut utiliser
folder-access-agents-heading = Quels agents peuvent l'utiliser
folder-access-none = Ne peut pas utiliser
folder-access-read = Peut lire
folder-access-read-and-change = Peut lire et modifier
knowledge-none-yet = Aucune page pour l'instant. Demandez à Ordin d'en rédiger une, ou conservez ce qu'il apprend.
knowledge-title = Titre
knowledge-body = Page
# The page's kind and one-sentence summary (Open Knowledge Format `type` and `description`).
knowledge-type = Type de page
knowledge-type-explanation = Explication
knowledge-type-how-to = Mode d'emploi
knowledge-type-decision = Décision
knowledge-type-reference = Référence
knowledge-type-glossary = Glossaire
knowledge-description = Résumé en une phrase
knowledge-description-hint = Affiché dans les listes et les résultats de recherche. 200 caractères maximum.
knowledge-details-show = Afficher les détails de la page
knowledge-details-hide = Masquer les détails de la page
knowledge-edit = Modifier
knowledge-remove = Supprimer…
knowledge-remove-title = Supprimer « { $title } » ?
knowledge-remove-body = La page quitte cet espace de travail et part dans la Corbeille de cet ordinateur, où vous pouvez encore la récupérer.
knowledge-remove-verb = Supprimer
knowledge-removed = « { $title } » supprimé.
# A knowledge page's ⋯ menu: Export (ScreensModule.md SM-KN-3; amended January 2026; user decision; Approved by
# the user January 2026). The file is saved on this computer where the person chooses.
knowledge-export-pdf = Exporter en PDF…
knowledge-export-docx = Exporter en Word…
knowledge-exported = « { $title } » a été enregistré.
knowledge-undo-remove = Annuler
knowledge-link-it = Le relier
knowledge-dismiss = Ignorer
knowledge-show-them = Les afficher
team-error-unreachable = Les connaissances de votre équipe sont injoignables pour l'instant.
team-error-sign-in = Reconnectez-vous pour accéder aux connaissances de votre équipe.
team-error-read-only = Vous pouvez lire les connaissances de cette équipe mais non y ajouter.
slack-open-in-slack = Ouvrir dans Slack
slack-remove-from-workspace = Supprimer de cet espace de travail
slack-remove-confirm = Supprimer ce canal de l'espace de travail ?
jira-add = Ajouter
jira-open-settings = Ouvrir Paramètres › Jira

# ---- Catch-up of words (ScreensModule.md, New messages) ------------------------------
memory-page-gone = D'une page qui n'est plus là
doc-glance = Modifié le { $date } · { $who }
doc-origin-person = enregistré par vous
doc-origin-agent = modifié par un agent
doc-origin-app = modifié dans { $app }
doc-open-in-app = Ouvrir dans son application
# SM-PDF-1 (amended January 2026, user decision): a PDF is drawn in the page, page by page.
doc-pdf-loading = Ouverture du PDF…
doc-pdf-failed = Ce PDF ne peut pas être affiché ici. Ouvrez-le dans son application depuis son menu ⋯.
doc-pdf-page = Page { $page } sur { $total }
doc-pdf-zoom-in = Zoom avant
doc-pdf-zoom-out = Zoom arrière
doc-pdf-zoom = { $percent } %
doc-pdf-more-pages = Seules les { $shown } premières pages sur { $total } sont affichées.
# SM-NS-4 (amended January 2026, user decision): where the document lives, under its name.
doc-location = Dans { $location }
# SM-PV-1: a preview of kind `none` (no thumbnail and no text for this kind on this computer).
doc-no-preview = Il n'y a pas d'aperçu pour ce type de fichier. Il s'ouvre dans sa propre application.
# SM-HP-2: an HTML file drawn as a page, or as its source.
doc-show-source = Afficher la source
doc-show-page = Afficher la page
# SM-DG-8: the viewer could not draw a draw.io diagram, or did not answer within 10 s.
doc-diagram-not-drawn = Ce diagramme ne peut pas être dessiné ici. Il s'ouvre dans sa propre application.
doc-no-editor = Aucun éditeur pour ce type de fichier. L'ouvrir dans votre application habituelle ?
doc-open-usual-app = Ouvrir dans votre application habituelle
doc-cut = Seul le début de ce document est affiché.
doc-versions = Versions
doc-version-line = Version { $version } · { $date } · { $who }
doc-restore = Restaurer
doc-restore-title = Revenir à la version { $version } ?
doc-restore-body = Le document revient à cette version.
doc-published-as = Publié sous forme ({ $count })
doc-copy-kept = Gardé à jour
doc-edit = Modifier
doc-save = Enregistrer
doc-cancel = Annuler
# The what-you-see editor used wherever a person writes formatted text (SM-NS-4.6; UX guidelines, Writing).
editor-toolbar = Mise en forme pour { $name }
editor-heading = Titre
editor-bold = Gras
editor-italic = Italique
editor-bullets = Liste à puces
editor-numbers = Liste numérotée
editor-link = Lien
editor-quote = Citation
editor-table = Tableau
editor-undo = Annuler
editor-redo = Rétablir
editor-placeholder = Commencez à écrire…
editor-kept = Conservé tel quel — cette partie ne peut pas être modifiée ici
editor-link-address = Adresse du lien
editor-link-apply = Appliquer
editor-link-remove = Supprimer le lien
editor-link-cancel = Annuler
editor-link-invalid = Utilisez une adresse web (https://…) ou une adresse e-mail.
# A toolbar button's tooltip with its shortcut: "Bold (⌘B)" on a Mac, "Bold (Ctrl+B)" elsewhere.
editor-tip = { $name } ({ $keys })
editor-heading-normal = Texte normal
editor-heading-1 = Titre 1
editor-heading-2 = Titre 2
editor-heading-3 = Titre 3
editor-shortcuts = Raccourcis clavier
editor-shortcuts-close = Fermer
# A Mermaid diagram in the editor (SM-MM-5, SM-MM-10).
editor-diagram = Diagramme
editor-diagram-tip = Cliquez pour modifier le texte du diagramme
editor-diagram-text = Texte du diagramme
# A linked Confluence page edited in its own format (SM-CE-7).
editor-kept-piece = Confluence { $name }
editor-diagram-unavailable = Ce diagramme ne peut pas être affiché ici.
doc-edit-not-exact = Cette page ne peut pas être modifiée ici sans changer certaines de ses parties. Modifiez-la dans Confluence.
edit-not-saved-format = Cette page n'a pas pu être enregistrée comme page Confluence. Rien n'a été enregistré : annulez la dernière modification et réessayez.
# Leaving the editor (amended January 2026, user decision): Done saves and goes back to reading; Cancel goes
# back without saving, asking first when something was changed. Escape is Cancel.
edit-done = Terminé
edit-cancel = Annuler
edit-saving = Enregistrement…
edit-discard-title = Abandonner vos modifications ?
edit-discard-verb = Abandonner
edit-keep-editing = Continuer à modifier
doc-saved-not-sent = Modifié par vous — pas encore renvoyé
doc-send-back = Renvoyer…
doc-send-back-summary = Ce qui a changé
doc-send-back-send = Envoyer
doc-send-back-sent = En attente de votre approbation pour le renvoyer.
doc-discard-question = Abandonner vos modifications ?
doc-discard-verb = Abandonner les modifications
doc-keep-changing = Continuer à modifier
doc-move-to-bin = Déplacer vers la Corbeille…
doc-bin-title = Déplacer « { $name } » vers la Corbeille ?
doc-bin-body = Le fichier va dans la Corbeille de votre ordinateur (et non dans celle de cette application, qui ne liste que les espaces de travail). Vous pouvez l'annuler aussitôt dans l'arborescence.
doc-bin-verb = Déplacer vers la Corbeille
workflow-imported-band = Importé — pas encore enregistré
workflow-save-to-workspace = Enregistrer dans cet espace de travail
workflow-discard = Abandonner
workflow-imported-note-text = Importé depuis un fichier
workflow-asks-for = Demande
workflow-agents = Agents
workflow-steps = Étapes
workflow-limits = Limites
workflow-versions = Versions
workflow-agent-missing = Absent de cet espace de travail
workflow-agent-other-version = Une autre version est installée ici
workflow-version-line = Version { $version } · { $date } · { $note }
workflow-restore = Restaurer
workflow-run = Lancer…
workflow-change = Modifier
workflow-duplicate = Dupliquer…
workflow-export = Exporter…
workflow-rename = Renommer…
workflow-remove = Supprimer…
workflow-run-missing-agent = Un agent utilisé par ce workflow n'est pas dans cet espace de travail.
workflow-rename-field = Nouveau nom du workflow
workflow-rename-verb = Renommer
workflow-rename-empty = Donnez un nom au workflow.
workflow-renamed-from = Renommé depuis « { $name } ».
workflow-copy-of = Copie de { $name }
workflow-duplicate-to = Espace de travail
workflow-duplicate-verb = Dupliquer
workflow-export-note = Le fichier contient les étapes, les noms des agents et les limites. Il ne contient ni documents, ni liens, ni accès aux dossiers, ni historique.
workflow-remove-title = Supprimer le workflow « { $name } » ?
workflow-remove-body = Le workflow et ses versions sur cet ordinateur sont supprimés. Ses agents, ses exécutions passées dans l'historique et toute copie déjà partagée restent.
# SM-WF-2 to SM-WF-5: workflows in the tree, and importing a workflow file.
tree-workflow = { $name }, workflow
tree-workflow-shared = { $name }, workflow, partagé dans { $origin }
workflow-shared-in = Partagé dans { $origin } — { $repository } › { $folder }
tree-workflow-draft = { $name }, workflow, pas encore enregistré
tree-workflow-draft-mark = pas encore enregistré
workflow-import = Importer un workflow…
workflow-import-too-large = Ce fichier est trop volumineux pour être un workflow.
workflow-found = Workflows dans les dépôts liés…
workflow-move-up = Monter
workflow-move-down = Descendre
workflow-remove-step = Supprimer l'étape
workflow-change-note = Ce qui a changé
workflow-saved-as = Enregistré en version { $version }
workflow-show-diagram = Afficher sous forme de diagramme
workflow-show-list = Afficher sous forme de liste
workflow-diagram-note = Pour la lecture. La liste numérotée est le même workflow ; modifiez-le là.
workflow-diagram-name = Diagramme du workflow { $name }
workflow-diagram-carry-on = suite
workflow-diagram-key = Légende du diagramme
workflow-key-agent = Étape d'agent
workflow-key-ask = Vous demande d'abord
workflow-key-if = Si — décidé par l'application ou par Ordin
workflow-key-me = Demander — votre réponse décide
workflow-key-each = Pour chacun
workflow-key-until = Répéter jusqu'à
workflow-key-call = Lancer un autre workflow
workflow-uses-step = résultat de l'étape { $step }
workflow-block-if = Si { $words }
workflow-block-ask-me = Demandez-moi : { $words }
workflow-block-for-each = Pour chaque élément de { $list } — au maximum { $max } éléments
workflow-block-repeat = Répéter jusqu'à « { $words } » — au maximum { $max } fois
workflow-block-run = Lancer le workflow « { $name } »
workflow-check-list-has-items = la liste contient des éléments
workflow-check-step-failed = l'étape { $step } a échoué
workflow-check-check-found-shortfall = la vérification a trouvé un élément manquant
workflow-check-document-changed = le document a changé
workflow-uses = utilise : { $uses }
workflow-uses-item = l'élément
workflow-asks-first = Vous demande d'abord
workflow-ordin-checks = Ordin vérifie le résultat
workflow-if-fails-skip = En cas d'échec : l'ignorer et continuer
workflow-if-fails-ask = En cas d'échec : me demander
workflow-same-time = En même temps
workflow-decided-by-ordin = décidé par Ordin, à partir de ces mots
workflow-decided-by-app = décidé par l'application
workflow-path-empty = Continuer avec l'étape suivante
workflow-add = Ajouter…
workflow-add-agent = Une étape d'agent — demander à Ordin
workflow-add-agent-ask = Ajouter à ce workflow une étape qui
workflow-add-if = Si… / sinon
workflow-add-ask-me = Demandez-moi…
workflow-add-for-each = Pour chacun…
workflow-add-repeat = Répéter jusqu'à…
workflow-add-run = Lancer un autre workflow…
workflow-path-yes = Oui
workflow-path-otherwise = Sinon
workflow-decided-by = Décidé par
workflow-add-choice = Ajouter un choix
workflow-remove-block = Supprimer le bloc
workflow-remove-block-question = Supprimer ce bloc et les étapes qu'il contient ?
workflow-keep-block = Le garder
workflow-shared-band = Partagé dans { $origin } — { $repository } › { $folder }, version du { $date } par { $by }
workflow-changed-here = Modifié ici — pas encore renvoyé.
workflow-send-back = Renvoyer…
workflow-keep-own = Le garder comme le mien
workflow-sent-back = Envoyé pour votre approbation.
workflow-newer = Une version plus récente se trouve dans { $origin }.
workflow-newer-both = Vous l'avez aussi modifié ici. Utiliser la version plus récente remplace votre modification.
workflow-use-newer = Utiliser la version plus récente
workflow-share = Partager…
workflow-share-note = Partagez-le sous forme de fichier dans un dossier de dépôt. Toute personne pouvant ouvrir le dépôt peut l'ajouter à son propre espace de travail ; l'ordin de chacun le vérifie d'abord.
workflow-share-folder = Dossier du dépôt
workflow-share-folder-line = { $origin } — { $repository } › { $folder }
workflow-share-verb = Partager…
workflow-share-asks = Le partage demande d'abord votre approbation.
workflow-share-sent = Envoyé pour votre approbation.
workflow-share-no-folder = Cet espace de travail ne relie aucun dossier de dépôt pour les workflows.
workflow-found-title = Workflows dans les dépôts liés
workflow-found-where = { $origin } — { $repository } › { $folder }
workflow-found-company = Workflows partagés
workflow-found-changed = Modifié par { $by } le { $date }
workflow-found-add = Ajouter…
workflow-found-none = Aucun fichier de workflow dans les dépôts liés.

## Draft agents (ScreensModule.md, drafts and parts)

draft-agent-title = Brouillon d'agent : { $name }
draft-band-draft = Brouillon — vous seul pouvez le voir
draft-band-waiting = En attente de relecture sur GitHub
draft-band-changes-asked = Modifications demandées
draft-band-approved-not-signed = Approuvé sur GitHub — pas encore signé
draft-band-published = Publié
draft-next = Suivant
draft-next-fix = { $count ->
    [one] Corriger 1 vérification
   *[other] Corriger { $count } vérifications
}
draft-next-rehearse = Répéter
draft-try = Essayer ici — vous seul
draft-publish = Publier…
draft-checked-line = Règles fixes, même réponse à chaque fois. Aucun agent ne décide de ces points.
draft-passed = { $count } réussi(s)
draft-tidied = ordin a corrigé { $count } éléments dans la formulation
draft-what-it-is = Ce que c'est
draft-will = Il va
draft-wont = Il ne va pas
draft-needs = Il a besoin de
draft-tasks = Ses tâches
draft-publish-to = Publier vers
draft-discard = Abandonner
draft-discard-title = Abandonner le brouillon « { $name } » ?
draft-discard-body = Le brouillon et ses résultats de répétition sont supprimés. Rien n'a été publié, donc personne d'autre n'est affecté.
draft-rehearsal-result = { $passed } situations sur { $total } ont réussi
draft-expectation-met = Réussi
draft-expectation-not-met = Échoué
draft-reviewer-opinion = Avis de l'agent relecteur — issu d'un modèle, il ne valide ni n'invalide rien
draft-send-change = Envoyer la modification…
draft-part-title = Brouillon de partie : { $name }
draft-part-used-by = Modifier cette partie change { $count } agents une fois publiée : { $names }
draft-part-how-to-write = Comment l'écrire
draft-part-changes-what = Cela change-t-il ce que fait la partie ?
draft-part-correction = Non, c'est une correction
draft-part-yes = Oui

## Parts of a repository

repo-parts-title = Parties de { $name }
repo-parts-switch = Dépôt d'agents :
repo-tab-parts = Parties
repo-tab-words = Mots
repo-tab-layout = Mise en page
repo-tab-health = Santé
repo-apm-note = { $name } est au format APM, donc ordin peut retirer des parties de ce dépôt mais ne peut pas les modifier.
repo-parts-search = Rechercher dans les parties
repo-show-in-use = En service
repo-show-not-for-new = Non proposé aux nouveaux agents
repo-show-withdrawn = Retiré
repo-state-current = En service
repo-state-not-for-new = Non proposé aux nouveaux agents
repo-state-withdrawn = Retiré
repo-state-not-offered = Lu, non proposé
repo-read-it = Le lire
repo-ask-about-part = Demander à Ordin à propos de cette partie
repo-used-by = Utilisé par
repo-history = Historique de cette partie
repo-more = Plus
repo-withdraw = Retirer…
repo-new-part = Nouvelle partie…
repo-health-checked = Vérifié { $time }, après la dernière mise à jour.
repo-health-unused = Utilisé par aucun agent
repo-health-look-alike = Se ressemblent
repo-health-shared-identifier = Même nom dans deux dépôts
repo-health-broken-reference = Utilise une partie introuvable
repo-health-used-deprecated = Utilisé alors qu'il n'est pas proposé aux nouveaux agents
repo-health-used-withdrawn = Utilisé alors qu'il est retiré
repo-health-uncited-term = Mots qu'aucune partie n'utilise
repo-health-journey-not-offered = Cycles de vie non proposés
repo-health-line = Santé suggère ; elle ne décide de rien.
withdraw-title = Retirer { $name }
withdraw-used-by = Ces agents s'arrêteront sur chaque ordinateur qui les utilise une fois ceci publié :
withdraw-reason = Pourquoi est-il retiré ?
withdraw-replace = Le remplacer par
withdraw-verb = Retirer…

## Handover screens

handover-screen-title = Transmis à vous : { $title }
handover-screen-from = De { $name }, { $time }
handover-screen-stage = Étape : { $stage }
handover-screen-arrived = { $done } sur { $total } transmis.
handover-drafted-by-ordin = Rédigé par Ordin
handover-line-instruction = Cette ligne demande à un agent de faire quelque chose. Les agents ne la suivront pas.
handover-results = Ce qui est transmis
handover-checked-by = Vérifié par l'ordin de { $name }
handover-accept = Accepter et démarrer
handover-accept-question = Démarrer un nouvel espace de travail pour cela, ou utiliser un espace existant ?
handover-accept-new = Nouvel espace de travail
handover-return = Renvoyer à { $name }…
handover-return-why = Pourquoi le renvoyez-vous ?
handover-return-option = { $name } — { $stage } (tour { $round })
handover-take-back = Reprendre…
handover-take-back-title = Reprendre la transmission à { $name } ?
handover-take-back-verb = Reprendre
handover-remind = Rappeler à { $name }…
handover-state-draft = Brouillon
handover-state-sent = En attente de { $name }
handover-state-seen = Vu par { $name }
handover-state-accepted = Accepté par { $name }
handover-state-sent-back = Renvoyé par { $name }
handover-state-taken-back = Repris
lifecycle-title = Cycle de vie : { $name }
lifecycle-readable-note = Affiche les transmissions dans les lieux que vous pouvez lire.
lifecycle-handover-count = { $count ->
    [one] 1 transmission
   *[other] { $count } transmissions
}
lifecycle-you-are-here = Vous êtes ici
lifecycle-stage-agent = Agent : { $agent }
lifecycle-stage-hands-over = Transmet : { $what }
lifecycle-none = Cet espace de travail ne suit aucune étape d'un cycle de vie.

## Importing an agent or a part

import-title = Importer un agent ou une partie
import-what-ordin-reads = Agents créés dans ordin, paquets APM, et configurations Claude Code et GitHub Copilot.
import-what = Qu'apportez-vous ?
import-agent = Un agent
import-part = Une partie
import-part-kind = De quel type de partie s'agit-il ?
import-which-repository = Pour quel dépôt d'agents ?
import-choose-folder = Choisir un dossier…
import-verb = Importer
installed-files-title = De quoi est composé { $agent }
installed-files-note = Lecture seule. ordin a écrit ces fichiers à partir de l'agent ; pour les modifier, modifiez l'agent.
installed-files-tree = Les fichiers de { $agent }
installed-files-choose = Choisissez un fichier pour le lire.
installed-files-open-all = Ouvrir tous les dossiers
installed-files-close-all = Fermer tous les dossiers
installed-files-copy = Copier le texte
installed-files-copied = Copié
installed-files-cut = Seul le début de ce fichier est affiché.
installed-files-details = Détails
installed-files-show = Afficher les fichiers installés
installed-files-hide-tree = Masquer les fichiers
installed-files-show-tree = Afficher les fichiers

## Email

email-link-note = Ordin et les agents que vous autorisez peuvent lire ces messages. Rien n'est envoyé sans vous.
email-list-empty = Aucun message pour l'instant.
email-cc = Cc
email-hidden-text = Ce message contient du texte masqué, qui n'est pas affiché.
email-cut = Seul le début de ce message est affiché.
email-discard-body = Le brouillon est supprimé de cet ordinateur. Rien n'a été envoyé.
email-sent = Envoyé. Il se trouve dans votre dossier Envoyés.
email-not-sure = Impossible de confirmer l'envoi. Il ne se trouve pas dans votre dossier Envoyés, mais il a pu partir quand même. Vérifiez dans votre messagerie.
part-page-from = De : { $name }
part-page-from-ordin = De : ordin
part-page-details = Détails
part-page-used-by = Utilisé par

# Team knowledge: adopt, describe and the recall check (ScreensModule.md, ADR-110 table)
team-item-elsewhere = { $file } est déjà ici depuis un autre dossier, il n'a donc pas été réimporté.
team-description-not-taken = La description du dossier n'a pas été utilisée : elle ressemble à une instruction ou peut contenir des données personnelles.
team-describe = Décrire ce dossier…
team-describe-help = Une courte description aide les personnes et les agents à savoir ce que contient ce dossier. Elle est partagée lors du prochain partage.
team-adopt = Adopter dans { $folder }…
team-adopt-title = Adopter dans { $folder }
team-adopt-from = Depuis { $folder }, partagé par { $name }
team-adopt-help = Vous pouvez d'abord modifier le texte, par exemple pour en faire une règle pour tous. Il est partagé lors du prochain partage.
team-adopt-verb = Adopter
team-adopted = Adopté. Il sera partagé lors du prochain partage.
team-adopt-again = Adopter à nouveau
team-keep-as-is = Garder tel quel
team-check-recall = Vérifier la capacité d'ordin à retrouver ces connaissances
team-busy-checking-recall = Vérification de la capacité d'ordin à retrouver ces connaissances…
team-recall-result = { $folder } : retrouve { $percent } % des faits attendus parmi ses 5 premières réponses, sur { $checks } questions
team-recall-no-checks = Aucun dossier n'a encore de questions à vérifier.

# Part kinds in plain words (ids from AgentModel.md; text chosen here, from each id's own words)
part-kind-ability = Capacité
part-kind-agent = Agent
part-kind-code-workflow = Workflow de code
part-kind-group-of-abilities = Groupe de capacités
part-kind-hand-over = Transmission
part-kind-language = Langue
part-kind-lifecycle = Cycle de vie
part-kind-memory-rules = Règles de mémoire
part-kind-not-offered = Non proposé
part-kind-reference-material = Documentation de référence
part-kind-rehearsal-checks = Vérifications de répétition
part-kind-result-must-hold = Résultat à garantir
part-kind-role = Rôle
part-kind-rule = Règle
part-kind-task = Tâche
part-kind-tool = Outil
part-kind-way-of-working = Mode de travail
part-kind-words = Mots
part-kind-working-mode = Mode de fonctionnement
part-kind-working-practice = Pratique de travail
part-kind-writing-guide = Guide de rédaction
part-kind-writing-style = Style d'écriture

## Facts as a thing, a word and a value; words; conflicts; what Ordin read; the memory diagram
## (ScreensModule.md SM-SF-13 to SM-SF-24).
memory-value-yes = oui
memory-value-no = non
memory-older-note = Ancienne note
memory-older-note-help = Conservée avant qu'Ordin n'écrive chaque fait comme un élément, un type de fait et une valeur. Ordin continue de l'utiliser.
# Grouping, search, filters and topics (ScreensModule.md SM-SF-27; amended January 2026 (user decision; Approved by the user January 2026)).
memory-group-by = Grouper par
memory-group-by-thing = Élément
memory-group-by-kind = Type de fait
memory-group-by-source = Source
memory-group-by-added-by = Ajouté par
memory-group-by-topic = Sujet
memory-group-title = { $name } ({ $count })
memory-group-no-thing = Ne concerne pas un élément précis
memory-group-no-topic = Aucun sujet
memory-group-show-more = Afficher { $count } de plus
memory-groups-show-more = Afficher plus de groupes
memory-added-by-you = Vous
memory-added-by-ordin = Ordin
memory-added-by-team = Votre équipe
memory-added-by-an-agent = Un agent
memory-facts-search = Rechercher des faits
memory-facts-search-loaded = Recherche parmi les { $count } faits chargés jusqu'ici. Chargez davantage de faits pour chercher plus loin.
memory-facts-none-match = Aucun fait ne correspond.
memory-facts-load-more = Charger plus de faits
memory-filters = Afficher uniquement
memory-filter-conflicts = Présente des conflits
memory-filter-out-of-date = Périmé
memory-filter-older = Anciennes notes
memory-filter-workspace = Cet espace de travail
memory-filter-everywhere = Partout
memory-filter-topic = Sujet
memory-filter-topic-all = Tous les sujets
memory-topic = Sujet : { $topic }
memory-topic-none = Pas encore de sujet
memory-topic-change = Changer de sujet…
memory-topic-title = Sujet de { $thing }
memory-topic-help = Une étiquette courte et simple, comme Stratégie, Personnes, Financement ou Fournisseurs.
memory-topic-new = Un nouveau sujet
memory-topic-clear = Aucun sujet
memory-topic-save = Enregistrer
memory-topic-saved = Sujet enregistré.
memory-conflicts-with = Est en conflit avec :
memory-keep-this = Garder celui-ci
memory-keep-this-title = Garder ce fait ?
memory-keep-this-body = Ordin cessera d'utiliser « { $other } ». Vous pouvez toujours le voir dans l'historique de ce fait.
memory-keep-this-verb = Garder celui-ci
memory-keep-this-done = Conservé. Ordin n'utilise plus l'autre fait.
memory-correct-value-label = Nouvelle valeur pour « { $word } »
memory-correct-date-hint = Une année, un mois (2026-04) ou un jour (2026-04-15)
memory-tab-words = Types de faits
memory-words-intro = Chacun est un type de fait qu'Ordin peut conserver, par exemple prix, fournitures ou travaille pour, comme dans « Kestrel · fournit · emballages ». Ordin et vos agents ajoutent un nouveau type lorsqu'aucun ne convient.
memory-word-object-thing = relie à un élément
memory-word-object-text = relie à un texte
memory-word-object-number = relie à un nombre
memory-word-object-money = relie à un montant d'argent
memory-word-object-date = relie à une date
memory-word-object-yes-no = relie à oui ou non
memory-word-one = un à la fois
memory-word-several = peut en avoir plusieurs
memory-word-by-seed = Intégré
memory-word-by-ordin = Ajouté par Ordin
memory-word-by-agent = Ajouté par { $agent }
memory-word-by-an-agent = Ajouté par un agent
memory-word-by-hosted-agent = Ajouté par l'agent de votre organisation
memory-word-by-team = De votre équipe
memory-word-by-you = Ajouté par vous
memory-word-count = { $count ->
    [one] Utilisé par 1 fait
   *[other] Utilisé par { $count } faits
}
memory-word-rename = Renommer
memory-word-renamed = Renommé. Les faits de ce type affichent le nouveau nom.
memory-word-merge = Fusionner dans…
memory-word-merge-title = Fusionner dans un autre type de fait
memory-word-merge-body = { $count ->
    [one] Le 1 fait de ce type deviendra le type choisi.
   *[other] Les { $count } faits de ce type deviendront le type choisi.
}
memory-word-merge-verb = Fusionner
# SM-SF-26 (amended January 2026 (user decision)): under a word whose label names a kind of note.
memory-word-not-a-kind = Ce n'est pas un type de fait. Utilisez Fusionner dans… pour déplacer ces faits vers un meilleur type.
# SM-STN-5 (plan 13 Phase 13): under a word whose label names a stated position.
memory-word-a-stance = Une position exprimée, et non un type de fait. Utilisez Fusionner dans… pour déplacer ces faits vers un meilleur type.
# SM-STN-4 (plan 13 Phase 13): the Stances section of Kinds of fact.
memory-stances-title = Positions
memory-stances-alike = « { $a } » et « { $b } » se ressemblent. Les fusionner ?
memory-stances-merge = Fusionner
memory-stances-not-alike = Pas semblables
memory-stances-merged = Positions fusionnées.
memory-word-merged = { $count ->
    [one] Fusionné. 1 fait est désormais de l'autre type.
   *[other] Fusionné. { $count } faits sont désormais de l'autre type.
}
memory-read-title = Ce qu'Ordin a lu
memory-read-version = Depuis la version { $version }
memory-read-empty = Ordin n'a pas encore lu cette page.
memory-summaries-title = Ce qu'Ordin a résumé
memory-diagram-show = Afficher sous forme de diagramme
memory-diagram-title = Diagramme de ce qu'Ordin retient
memory-diagram-intro = Chaque case est quelque chose qu'Ordin connaît. Chaque flèche est un fait qui relie deux d'entre elles. Appuyez sur une flèche pour voir où Ordin l'a appris.
memory-diagram-left-out = { $shown } sur { $total } éléments affichés — recherchez pour vous centrer sur un élément
memory-diagram-conflicts = { $word } (Conflits)
memory-diagram-facts-title = Faits concernant { $thing }
memory-diagram-centred = Centré sur { $thing }
memory-diagram-things-title = Éléments du diagramme
memory-diagram-open-thing = Ouvrir { $thing }
memory-diagram-back = Retour à la liste
memory-diagram-fit = Ajuster
memory-thing-links-title = Liens
workflow-export-all = Exporter tous les workflows…
workflow-export-all-done = { $count ->
    [one] 1 workflow exporté vers { $folder }.
   *[other] { $count } workflows exportés vers { $folder }.
}
workflow-remove-all = Supprimer tous les workflows…
workflow-remove-all-title = { $count ->
    [one] Supprimer le 1 workflow de cet espace de travail ?
   *[other] Supprimer les { $count } workflows de cet espace de travail ?
}
workflow-remove-all-body = Leurs versions et leurs dernières exécutions sont aussi supprimées. Les workflows partagés restent dans leurs dépôts.
workflow-remove-all-confirm = Tout supprimer
workflow-remove-all-left = { $left ->
    [one] 1 workflow n'a pas été supprimé.
   *[other] { $left } workflows n'ont pas été supprimés.
}
memory-diagram-fact-title = Le fait sur lequel vous avez appuyé
memory-diagram-fact-close = Fermer
memory-diagram-retry = Réessayer
memory-diagram-select-hint = Appuyez sur une case ou une flèche du diagramme pour voir ici ses faits.
memory-diagram-not-drawn = Le diagramme n'a pas pu être dessiné. Les listes présentent les mêmes faits.
memory-fact-more = Détails
memory-fact-less = Masquer les détails
memory-fact-conflict-mark = En conflit avec un autre fait
## The 26 seed words (MemoryService.md, the vocabulary's seed), drawn while a place has not renamed them.
memory-term-works-for = travaille pour
memory-term-works-for-meaning = Une organisation pour laquelle l'élément travaille.
memory-term-member-of = membre de
memory-term-member-of-meaning = Un groupe ou une organisation dont l'élément fait partie.
memory-term-owns = possède
memory-term-owns-meaning = Quelque chose que l'élément possède.
memory-term-location = situé à
memory-term-location-meaning = Un lieu où se trouve l'élément, ou où il se passe quelque chose.
memory-term-author = écrit par
memory-term-author-meaning = La personne ou l'organisation qui a rédigé l'élément.
memory-term-start-date = commence le
memory-term-start-date-meaning = La date à laquelle l'élément commence ou a commencé.
memory-term-end-date = se termine le
memory-term-end-date-meaning = La date à laquelle l'élément se termine ou s'est terminé.
memory-term-price = prix
memory-term-price-meaning = Ce que coûte l'élément.
memory-term-amount = montant
memory-term-amount-meaning = Un montant d'argent auquel l'élément correspond, par exemple une subvention ou un paiement.
memory-term-number-of-employees = nombre de salariés
memory-term-number-of-employees-meaning = Le nombre de personnes que l'élément emploie.
memory-term-job-title = intitulé du poste
memory-term-job-title-meaning = L'intitulé du poste de l'élément.
memory-term-parent-organization = fait partie de l'organisation
memory-term-parent-organization-meaning = L'organisation plus grande dont l'élément fait partie.
memory-term-sub-organization = comprend l'organisation
memory-term-sub-organization-meaning = Une organisation qui fait partie de l'élément.
memory-term-is-part-of = fait partie de
memory-term-is-part-of-meaning = Quelque chose dont l'élément fait partie.
memory-term-has-part = a pour partie
memory-term-has-part-meaning = Quelque chose qui fait partie de l'élément.
memory-term-about = porte sur
memory-term-about-meaning = Ce dont traite l'élément, par exemple un document.
memory-term-founding-date = fondé le
memory-term-founding-date-meaning = La date à laquelle l'élément a été fondé.
memory-term-founder = fondé par
memory-term-founder-meaning = Une personne ou une organisation qui a fondé l'élément.
memory-term-employee = emploie
memory-term-employee-meaning = Une personne que l'élément emploie.
memory-term-member = a pour membre
memory-term-member-meaning = Une personne ou une organisation qui appartient à l'élément.
memory-term-url = adresse web
memory-term-url-meaning = L'adresse web de l'élément.
memory-term-legal-name = nom légal
memory-term-legal-name-meaning = Le nom enregistré de l'élément.
memory-term-knows-about = connaît
memory-term-knows-about-meaning = Un thème que l'élément connaît.
memory-term-manufacturer = fabriqué par
memory-term-manufacturer-meaning = L'organisation qui fabrique l'élément.
memory-term-brand = marque
memory-term-brand-meaning = Une marque portée par l'élément.
memory-term-prefers = préfère
memory-term-prefers-meaning = Quelque chose que l'élément préfère, en général une personne.

## Publish to… in a document's menu (amended January 2026; user decision; SM-PUB-1, SM-PUB-2)

doc-menu-open = Ouvrir
publish-to = Publier vers…
publish-to-destination = { $destination }…
publish-to-title = Publier { $name } vers { $destination }
publish-to-body = Choisissez où il ira dans { $destination }. Vous l'approuvez avant toute publication.
publish-to-find = Trouver l'emplacement dans { $destination } où publier
publish-to-nothing = Rien dans { $destination } ne correspond à cette recherche.
publish-to-choose = Choisissez d'abord un emplacement dans { $destination }.
publish-to-verb = Publier
publish-to-sent = { $name } attend votre approbation dans À traiter avant d'être publié.

## The Documents overview (amended January 2026; user decision; SM-DS-4 to SM-DS-6)

documents-recent-heading = Modifiés récemment
documents-search-label = Rechercher les documents de cet espace de travail
documents-search-none = Aucun document ne correspond à cette recherche.
documents-recent-none = Aucun document n'a encore été modifié.
documents-row-changed = { $place } · modifié le { $date }
documents-row-changed-by = { $place } · modifié le { $date } par { $who }

## The page of one agent (amended January 2026; user decision; SM-AG-6 to SM-AG-8)

agents-choose-in-tree = Choisissez un agent sous Agents dans le panneau latéral pour voir ce qu'il fait.
agent-page-what = Ce qu'il fait
agent-page-comes-with = Fourni avec : { $names }
agent-page-tasks = Tâches récentes
agent-page-no-tasks = Il n'a encore effectué aucune tâche dans cet espace de travail.
agent-page-task-line = { $date } · { $state }
agent-page-choices = Ses choix
agent-page-no-choices = Il n'a aucun choix à faire.
agent-page-choice-line = { $kind } : { $label }
agent-page-choice-fixed = { $kind } : { $label } (défini par son créateur)
agent-page-unknown = Cet agent ne fait plus partie de cet espace de travail.

## Les entretiens du Créateur d'agents (modifié le 2026-12-16 ; décision de l'utilisateur du 2026-12-16 ; SM-AG-9, SM-AG-10)
# spec: ordin-desktop/components/ScreensModule#SM-AG-9
agent-page-interviews = Entretiens
agent-page-no-interviews = Aucun entretien pour l'instant.
agent-page-interview-line = { $title } · { $status } · { $date }
agent-page-interview-interviewing = en cours
agent-page-interview-complete = terminé
agent-page-interview-stopped = arrêté
# spec: ordin-desktop/components/ScreensModule#SM-AB-15
agent-page-interview-ready = Prêt à ajouter
agent-page-interview-latest = Dernière exécution : { $status }
agent-page-runs = Exécutions
agent-page-run-line = { $date } · { $id } · { $operation } · { $status }
agent-page-run-open = Ouvrir
agent-page-runs-show-all = Tout afficher ({ $count })
agent-page-runs-show-fewer = Afficher moins
agent-page-other-runs = Autres exécutions
agent-page-interview-section-empty = Rien pour l'instant.
agent-page-interview-section-identity = Identité
agent-page-interview-section-responsibilities = Responsabilités
agent-page-interview-section-triggers-and-inputs = Déclencheurs et entrées
agent-page-interview-section-outputs = Résultats
agent-page-interview-section-decisions = Décisions
agent-page-interview-section-tools-and-systems = Outils et systèmes
agent-page-interview-section-hand-offs = Passations
agent-page-interview-section-rhythm = Rythme
agent-page-interview-section-success-measures = Mesures de réussite
agent-page-interview-section-common-failures = Échecs fréquents
agent-page-interview-section-vocabulary = Vocabulaire
agent-page-interview-section-voice = Voix
agent-page-interview-section-check-commands = Commandes de vérification
agent-page-interview-section-done-check = Vérification de fin
agent-page-interview-section-references = Références
agent-page-interview-section-templates = Modèles
# spec: ordin-desktop/components/ScreensModule#SM-AG-10
agent-page-interview-save = Enregistrer comme fichier
agent-page-interview-saved = Enregistré.

## Dashboards (amended January 2026; user decision; SM-DB-1 to SM-DB-4)

dashboard-keep = Garder comme tableau de bord…
dashboard-keep-title = Garder { $title } comme tableau de bord
dashboard-keep-body = Il se range sous Tableaux de bord dans cet espace de travail. Actualiser le régénère à partir des mêmes documents.
dashboard-keep-name = Nom
dashboard-keep-verb = Garder
dashboard-kept = { $name } figure désormais sous Tableaux de bord.
dashboard-keep-not-found = Ordin ne retrouve plus d'où vient ce rapport, il ne peut donc pas être conservé.
dashboard-keep-from-crew = Ce rapport provient d'une équipe d'agents. Gardez-le plutôt depuis le workflow de l'équipe.
dashboard-keep-name-needed = Donnez au tableau de bord un nom de 80 caractères maximum.
dashboard-refresh = Actualiser
dashboard-refresh-started = { $name } est en cours de régénération. Il s'affichera ici lorsqu'il sera prêt.
dashboard-kept-on = Gardé le { $date }
dashboard-as-of = À jour au { $time }
# spec: ordin-desktop/components/ScreensModule#SM-TW-SY-9
dashboard-refreshed-by = Actualisé par { $name }, à jour au { $time }
dashboard-none-yet = Aucun rapport n'a encore été produit pour ce tableau de bord.
dashboard-gone = Ce tableau de bord ne fait plus partie de cet espace de travail.

## A dashboard's menu: Refresh, Export and Remove (amended January 2026; user decision; Approved by the
## user January 2026; SM-DB-5 to SM-DB-8)

dashboard-export = Exporter
dashboard-export-pdf = PDF…
dashboard-export-pptx = PowerPoint…
dashboard-export-xlsx = Excel…
dashboard-export-docx = Word…
dashboard-add-to-presentation = Ajouter à une présentation PowerPoint existante…
dashboard-exported = { $name } a été enregistré.
dashboard-added-to-presentation = { $name } a été ajouté à la fin de la présentation.
dashboard-added-as-copy = La présentation était ouverte ou ne pouvait pas être modifiée : une copie avec { $name } ajouté a donc été enregistrée à la place.
dashboard-remove = Supprimer…
dashboard-remove-title = Supprimer { $name } ?
dashboard-remove-body = Il est retiré des Tableaux de bord de cet espace de travail. Les rapports qu'il affichait ne sont pas supprimés.
dashboard-remove-verb = Supprimer
dashboard-removed = { $name } a été supprimé.
# Words inside a saved dashboard file, and the file chooser's title (OrdinDesktop.md DSK-DBX-1, DSK-DBX-2).
dashboard-export-figure = Chiffre
dashboard-export-value = Valeur
dashboard-export-unit = Unité
dashboard-export-pick-presentation = Choisissez une présentation PowerPoint
dashboard-export-copy-name = { $presentation } avec { $dashboard }

## Publish this folder automatically… in a folder menu (amended January 2026; user decision; SM-FP-1)

publish-folder = Publier ce dossier automatiquement…
publish-folder-title = Publier { $name } sur Confluence automatiquement
publish-folder-body = Choisissez la page Confluence sous laquelle il ira. Vous approuvez d'abord le lien. Ensuite, vos propres modifications ici sont publiées automatiquement ; celles d'Ordin attendent toujours votre approbation.
publish-folder-sent = La publication de { $name } attend votre approbation.
# The file dialog of minutes.import (OrdinDesktop.md DSK-MIN-2).
minutes-import-title = Choisissez une transcription ou un enregistrement de réunion
minutes-import-filter = Transcriptions et enregistrements
# SM-FE-1 to SM-FE-3 (amendment 2026-02-12; Approved by the user): forget everything, for one workspace or every workspace.
memory-forget-workspace = Tout oublier dans cet espace de travail…
forget-everything-title-workspace = Tout oublier dans { $name } ?
forget-everything-title-all = Tout oublier dans tous les espaces de travail ?
forget-everything-nothing = Ordin ne retient encore rien ici.
forget-everything-body = Ordin oublie { $facts ->
    [one] le seul fait
   *[other] les { $facts } faits
 } qu'il retient.
forget-everything-to-check = { $count ->
    [one] Le fait en attente de votre vérification part aussi.
   *[other] Les { $count } faits en attente de votre vérification partent aussi.
 }
forget-everything-everywhere = { $count ->
    [one] Cela inclut 1 fait que vous avez choisi de retenir partout ; il quitte aussi vos autres espaces de travail.
   *[other] Cela inclut { $count } faits que vous avez choisi de retenir partout ; ils quittent aussi vos autres espaces de travail.
 }
forget-everything-keeps = Les pages de connaissances, les mots de liens et vos réglages de mémoire restent. Ordin relit les pages juste après. Cette action est irréversible.
forget-everything-type-name = Tapez { $name } pour confirmer
forget-everything-type-all = Tapez « { $phrase } » pour confirmer
forget-everything-all-phrase = tous les espaces de travail
forget-everything-confirm = Tout oublier
forget-everything-done = { $facts ->
    [one] 1 fait oublié.
   *[other] { $facts } faits oubliés.
 }

# SM-WF-16: one page, and Run runs.
workflow-run-now = Lancer
workflow-version-of = Version { $version }
workflow-run-needs-input = Remplissez d'abord « { $label } ».
workflow-what-happens = Ce qui se passe quand vous le lancez
workflow-happens-agents = { $agents ->
    [one] Un agent travaille
    *[other] { $agents } agents travaillent
   } à travers { $steps ->
    [one] une étape
    *[other] { $steps } étapes
   } : { $names }.
workflow-happens-together = Les étapes { $steps } s'exécutent en même temps.
workflow-happens-limits = S'arrête après { $minutes } minutes ou { $rounds } tours.
workflow-happens-asks = Vous demande avant l'étape { $steps }.
workflow-happens-estimate = { $band } — environ { $percent } % de l'usage d'une journée type.
workflow-input-required = obligatoire
workflow-limits-summary = Limites · { $band }
workflow-limits-summary-plain = Limites
workflow-limit-minutes = S'arrêter après { $minutes } minutes
workflow-limit-rounds = S'arrêter après { $rounds } tours — un tour est une étape d'un agent
workflow-limit-failures = Me demander si le même agent échoue { $count } fois
workflow-limit-lower = Baisser
workflow-limit-raise = Augmenter
workflow-limit-at-maximum = C'est la limite maximale.
workflow-estimate-basis = Basé sur { $steps } étapes enregistrées et { $checks } vérifications par Ordin.
workflow-estimate-details = Détails
workflow-history-summary = Historique · { $versions ->
    [one] 1 version
    *[other] { $versions } versions
   }
workflow-started = Lancé. Sa progression est ouverte.

## A team workspace stays in step by itself (ScreensModule.md SM-TW-SY-1 to SM-TW-SY-8, ADR-141)
team-sync-now = Synchroniser maintenant avec l'équipe
team-sync-in-step = Synchronisé avec votre équipe { $ago }
team-sync-in-step-never = Pas encore synchronisé avec votre équipe
team-sync-syncing = Synchronisation…
team-sync-waiting-network = En attente du réseau
team-sync-paused = En pause
team-sync-push-refused = Vous ne pouvez pas ajouter de modifications au dépôt de cette équipe. Demandez à la personne qui le gère de vous autoriser à faire des modifications.
team-docs-folder-joined = { $name } fait désormais partie de l’espace de travail de l’équipe.
team-docs-folder-left-here = { $count ->
        [one] Un fichier est resté sur cet ordinateur.
       *[other] { $count } fichiers sont restés sur cet ordinateur.
    }
team-docs-folder-dismiss = Ignorer
team-sync-read-only = Vous pouvez lire cet espace de travail ; vos modifications restent sur cet ordinateur
team-sync-needs-approval = La synchronisation avec l'équipe est désactivée.
team-sync-keep-in-step = Activer la synchronisation
team-sync-sign-in = Reconnectez-vous pour synchroniser avec votre équipe
team-sync-pause = Suspendre la synchronisation
team-sync-resume = Reprendre la synchronisation
team-ws-copy-folder = Copier { $folder } pour votre équipe
team-ws-copy-folder-size = { $files } fichiers, { $size }
team-ws-copy-folder-too-large = { $folder } dépasse 500 Mo, il reste donc sur cet ordinateur.
team-ws-copy-folder-some-stay = { $count } fichiers dépassent 50 Mo et restent sur cet ordinateur.
team-ws-folder-offer = { $folder } n'est que sur cet ordinateur. Le copier pour votre équipe ?
team-ws-folder-copy = Copier dans le dossier de l'équipe
team-ws-folder-keep = Garder sur cet ordinateur
team-ws-register-offer = Votre équipe partage ici un registre d'architecture : { $name }.
team-ws-register-instead = Cet espace de travail utilise { $now }. Il utilisera { $name } à la place. { $now } reste dans les paramètres.
team-ws-register-use = L'utiliser
team-ws-register-not-now = Pas maintenant
team-ws-problem-document-too-large = { $file } est trop volumineux pour être partagé ; il reste sur cet ordinateur.
team-ws-problem-workflow-not-taken = Le workflow { $name } n'a pas pu être ramené ici ; il est inchangé sur cet ordinateur.
team-ws-change-page-changed = a modifié la page
team-ws-change-workflow-changed = a modifié le workflow
team-ws-change-workflow-removed = a supprimé le workflow
team-ws-change-document-changed = a modifié le document
team-ws-change-document-removed = a supprimé le document
team-ws-change-dashboard-changed = a modifié le tableau de bord
team-ws-change-dashboard-removed = a supprimé le tableau de bord
team-ws-change-minutes-changed = a modifié le compte rendu
team-ws-change-minutes-removed = a supprimé le compte rendu
team-ws-change-principles-changed = a modifié les principes et les limites
team-ws-change-register-changed = a changé le registre d'architecture utilisé par l'espace de travail

# SM-AU-2, SM-AU-3, SM-AU-4, SM-AU-12, SM-AU-14 (amendments 2026-02-26 and 2026-12-13; Approved by the user).
tree-principles = Principes…
principles-title = Principes — { $workspace }
principles-about = Ce qu'Ordin doit privilégier quand il décide pour vous dans cet espace de travail.
principles-about-register = Les règles pour vos systèmes se trouvent sous Principes d'architecture.
principles-switch = Laisser Ordin décider selon ces principes
principles-switch-guidelines = Sans principes, Ordin utilise ses lignes directrices intégrées.
principles-team-shared = Votre équipe partage ces principes et ces limites. Laisser Ordin décider pour vous reste votre choix.
principles-list = Principes
principles-list-hint = Ce qu'Ordin doit privilégier, le plus important d'abord.
boundaries-list = Limites
boundaries-list-hint = Ce qu'Ordin ne doit jamais choisir.
principles-add = Ajouter un principe
boundaries-add = Ajouter une limite
principles-move-up = Monter
principles-move-down = Descendre
principles-remove = Retirer
principles-save = Enregistrer
principles-leave = Enregistrer les modifications des principes ?
principles-discard = Abandonner
principles-cancel = Annuler

# Autorisation LeanIX d'un agent (SM-LX-2).
agent-leanix-access = Accès LeanIX…
agent-leanix-access-title = Accès LeanIX pour { $agent }
agent-leanix-access-save = Enregistrer
agent-leanix-none = Aucun accès
agent-leanix-choice-read = Lire LeanIX
agent-leanix-choice-read-and-change = Lire LeanIX et demander des modifications
agent-leanix-read = LeanIX : lecture
agent-leanix-read-and-change = LeanIX : lecture et demandes de modification
