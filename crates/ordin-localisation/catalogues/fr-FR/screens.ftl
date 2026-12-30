# Mots de la coquille du bureau : la barre latérale, l'arborescence, les onglets, le panneau de conversation, les boîtes de confirmation et de fermeture, et la ligne d'erreur (ScreensModule.md, entrées du catalogue de messages).
# Les autres parties du module d'écrans conservent leurs mots dans leur propre fichier `screens-<domaine>.ftl` ; un identifiant n'est défini que dans un seul fichier. `{ $product }` et `{ $coordinator }` sont renseignés à partir de la marque.

rail-home = Accueil
rail-home-count = Accueil, { $count } nouveau(x)
rail-search = Rechercher ou aller à…
rail-language = Langue
rail-language-settings = Paramètres de langue…
# SM-TS-1 : le bouton Taille du texte de la barre latérale et son menu ; $percent est la taille utilisée.
rail-text-size = Taille du texte, { $percent } %
rail-text-size-menu = Taille du texte
text-size-percent = { $percent } %
text-size-default = Taille par défaut
rail-new-workspace = Nouvel espace de travail
rail-new-workspace-create = Créer
# SM-TW-3 : sous Nouvel espace de travail, sur cet ordinateur uniquement (ADR-121).
rail-open-team-workspace = Ouvrir un espace d'équipe…
rail-collapse-all = Tout replier
rail-expand = Déplier
rail-workspaces = Espaces de travail
rail-resize = Redimensionner le panneau latéral
pane-rail-collapse = Masquer le panneau latéral
pane-rail-restore = Afficher le panneau latéral
pane-conversation-collapse = Masquer la conversation
pane-conversation-restore = Afficher la conversation
pane-agent-work = Travailler avec des agents : une conversation large, le panneau latéral replié
pane-focus-screen = Se concentrer sur cet écran
pane-focus-screen-waiting = Se concentrer sur cet écran · { $count } en attente de vous
agent-runs-heading = Travail des agents dans cet espace de travail
agent-runs-open = Ouvrir
agent-runs-title = Travail des agents
agent-runs-list = Travail des agents dans { $name }
agent-runs-show = Afficher le travail des agents
agent-runs-hide = Masquer le travail des agents
agent-runs-none-code = Aucune tâche de programmation en cours.
code-task-new = Nouvelle tâche de programmation…
code-task-title = Nouvelle tâche de programmation
code-task-what = Que doit-elle faire ?
code-task-hint = Chaque tâche travaille sur sa propre copie. Jusqu’à trois à la fois.
code-task-start = Démarrer
rail-settings = Paramètres
rail-server-on = Sur { $server }
rail-server-not-connected = Non connecté · état au { $time }

tree-documents = Documents
tree-own-folder = Documents
# SM-LF-8 : la ligne racine du dossier personnel dans la boîte Déplacer et dans les sélecteurs de dossiers.
tree-documents-root = Documents
tree-memory-clear = Effacer la mémoire…
tree-folder-empty = Rien ici pour l'instant
# SM-DS-2 : l'écran Documents d'un espace de travail sans emplacement encore lié.
documents-no-places = Aucun document n'est encore lié à cet espace de travail. Utilisez Ajouter à cet espace de travail pour lier un dossier, un site ou un espace.
tree-agents = Agents
tree-agent-made-of = De quoi il est composé
tree-workflows = Workflows
tree-dashboards = Tableaux de bord
tree-email = E-mail
tree-telegram = Telegram
tree-slack = Slack
tree-running = En cours d'exécution
tree-knowledge = Connaissances
tree-wiki = Wiki
tree-knowledge-group-show = Afficher Wiki et Mémoire
tree-knowledge-group-hide = Masquer Wiki et Mémoire
tree-knowledge-old = Une page n'est peut-être plus à jour
# SM-KT-2 : la ligne Connaissances dépliée.
tree-knowledge-show = Afficher les pages
tree-knowledge-hide = Masquer les pages
tree-show-all = Tout afficher…
tree-knowledge-none = Aucune page pour l'instant.
tree-node-menu = Actions pour { $name }
tree-memory = Mémoire
# SM-TW-7, SM-TW-8 : l'activité d'un espace d'équipe (ADR-121).
tree-team-activity = Activité de l'équipe
# SM-TW-13 (amendé en janvier 2026, décision de l'utilisateur) : entrées du menu ⋯ d'un espace de travail ; `tree-shared` est aussi le nom accessible de l'icône d'un espace d'équipe sur sa ligne.
tree-share = Partager avec votre équipe…
tree-shared = Partagé avec votre équipe
# Menu ⋯ d'un document ou d'un dossier (amendé en janvier 2026, décision de l'utilisateur) : chaque entrée demande à Ordin dans la conversation.
tree-add-to-knowledge = Ajouter au wiki
tree-add-to-memory = Ajouter à la mémoire
tree-ask-text-knowledge = Rédiger une page de connaissances à partir de « { $title } ».
tree-ask-text-memory = Ajouter les faits de « { $title } » à la mémoire.

screen-settings = Paramètres
screen-diagnostics = Diagnostic
screen-approval = Validation
screen-document = Document
screen-run = Progression
run-screen-asked = Demandé : { $brief }
run-screen-waiting-sub-agents = Attend que { $n } de ses propres agents aient terminé.
run-screen-show-all = Tout afficher
run-screen-show-less = Afficher moins
run-screen-show-request = Afficher la demande complète
run-screen-hide-request = Masquer la demande complète
run-screen-no-message = Il n'a laissé aucun message.
run-screen-try-again = Réessayer
run-steer = Message pour cette exécution seulement
run-steer-send = Envoyer
run-screen-waiting = Rien n'a encore démarré : la conversation attend d'abord votre réponse.
screen-crew = Progression de l'équipe d'agents
screen-team-activity = Activité de l'équipe
# SM-TF-1 à SM-TF-8 : le formulaire d'une tâche (ADR-119).
screen-task-form = Tâche
task-form-gone = Cette tâche n'est plus disponible.
task-form-close = Fermer
task-form-unreadable = Cette tâche ne peut pas être lancée d'ici. Demandez plutôt à Ordin dans la conversation.
task-form-details-label = Que doit faire l'agent ?
task-form-cancel = Annuler
task-form-optional = (facultatif)
task-form-required-mark = (obligatoire)
task-form-choose-document = Choisir un document…
task-form-chosen-document = { $file }, dans { $folder } de { $place }
task-form-chosen-document-top = { $file }, dans { $place }
task-form-browser-title = Choisir un document
task-form-browser-search = Rechercher par nom de fichier
task-form-browser-none = Aucun fichier ne porte ce nom.
task-form-browser-empty = Ce dossier est vide.
task-form-step-up = Un de plus
task-form-step-down = Un de moins
task-form-change-document = En choisir un autre
task-form-add-document = Ajouter
task-form-remove-document = Retirer { $name }
task-form-documents-count = { $count } documents sur { $max }
task-form-no-choice = Aucun
task-form-access = Au démarrage de cette tâche, { $agent } pourra lire { $folders }, pour cette tâche et les suivantes.
task-form-required = Remplissez ce champ pour démarrer.
task-form-required-document = Choisissez un document pour démarrer.
task-form-required-documents = Choisissez au moins deux documents pour démarrer.
task-form-too-long = Ce texte est trop long. Limitez-le à { $max } caractères.
task-form-not-a-number = Saisissez un nombre, par exemple 2 ou 3,5.
task-form-not-a-whole-number = Saisissez un nombre entier, par exemple 2.
task-form-not-a-date = Saisissez une date complète.
task-form-too-few-documents = Ce champ accepte deux documents ou plus.
task-form-too-many-documents = Choisissez au maximum { $max } documents.
task-form-not-a-choice = Choisissez l'une des options.
task-form-document-gone = { $name } ne fait plus partie de cet espace de travail. Choisissez un autre document.
task-form-changed = Cette tâche a changé depuis l'ouverture du formulaire. Vérifiez les champs et réessayez.
task-form-starting = Démarrage…
task-form-started = Démarré. { $agent } travaille sur { $task }.
task-form-sent = Envoyé. Le travail a commencé.
screen-unknown = Page

# HS-TW-1, HS-TW-2 : un ajout d'agent ou d'accès par un collègue, en attente dans Attend votre réponse.
needs-you-team-grant = { $person } a ajouté { $agent } — l'autoriser ?
needs-you-team-grant-unconfirmed = Quelqu'un a ajouté { $agent } — l'autoriser ? (indique que c'était { $person })
needs-you-team-grant-gone = Cette demande a déjà reçu une réponse.
needs-you-team-sync-sign-in = Reconnectez-vous pour que { $workspace } reste à jour avec votre équipe

conv-needs-you = Attend votre réponse
# Un tour qui s'est terminé sans réponse (ScreensModule.md SM-RF-1).
conv-turn-failed = Ordin n'a pas pu obtenir de réponse cette fois-ci. Réessayez ; si cela se reproduit, choisissez Enregistrer les journaux pour le support… dans Paramètres › Diagnostic.
conv-header-conversation = Conversation
conv-resize = Redimensionner la conversation
conv-send = Envoyer
conv-message-too-long = Ce message compte { NUMBER($count) } caractères. Le maximum est de { NUMBER($max) }. Raccourcissez-le ou envoyez-le en plusieurs parties.
# SM-AB-1 : au-dessus du message d'un agent dont le nom n'est pas connu.
conv-agent-speaker = Agent
# SM-AB-2 : la barre au-dessus de la zone de message quand un agent tient la conversation.
conv-talking-to = Vous parlez avec { $agent }
conv-back-to-ordin = Revenir à { $coordinator }
# SM-AB-3 : la zone de message quand un agent tient la conversation.
conv-answer-agent = Répondre à { $agent }…
# SM-AB-5 : une construction d'agent.
builder-run-title = Construction d'un agent
builder-run-round = Tour { $round } sur { $cap }
builder-run-status-drafting = En rédaction
builder-run-status-reviewing = En vérification
builder-run-status-passed = Réussi
builder-run-status-stopped = Arrêté
builder-run-status-abandoned = Abandonné
builder-stop-round-cap = Tous les tours sont utilisés et des vérifications échouent encore.
builder-stop-repeated-failure = La même vérification a échoué deux fois de suite.
builder-stop-missing-fact = Il manque une information que vous seul pouvez donner.
builder-stop-reviewer-unavailable = Le relecteur n'a pas répondu à temps.
builder-stop-person-refused = Vous avez choisi de ne pas continuer.
builder-stop-incomplete-description = La description n'est pas encore terminée.
builder-stop-authority-conflict = La description dit deux choses différentes sur ce que l'agent peut faire.
builder-run-verdicts = Vérifications
builder-verdict-pass = Réussie
builder-verdict-fail = Échouée
builder-run-failing = Échouent encore
builder-run-waived = Dispensée
builder-waive = Dispenser
builder-waive-title = Dispenser de cette vérification ?
builder-waive-body = L'agent sera accepté sans elle.
builder-run-read-report = Lire le rapport
builder-run-report = Rapport
# SM-AB-6 : la proposition d'une amélioration.
builder-proposals = Modifications proposées
builder-proposal-applied = Appliquée
builder-proposal-cannot = Impossible : { $reason }
builder-apply-ticked = Appliquer les modifications cochées
# SM-AB-11: a passed build or fix is added to My agents.
builder-add-to-my-agents = Ajouter à « Mes agents »
builder-run-newer = Une exécution plus récente, { $run }, a réussi. Ajoutez l'agent depuis cette exécution.
builder-adding = Ajout à « Mes agents »…
builder-added = { $agent } est dans « Mes agents » et dans cet espace de travail.
builder-added-finish = { $agent } est dans « Mes agents ». Terminez l'ajout sur sa page.
# SM-AB-14: Show in folder on a run whose folder is not on disk yet.
builder-run-folder-missing = Le dossier de cette construction n'existe pas encore. Il apparaît dès que le constructeur écrit les premiers fichiers de l'agent.
# SM-AB-5: the agent builder's runs under its node in the tree, each opening its run screen.
builder-runs = Constructions d'agents
builder-operation-build = Construire un agent
builder-operation-build-skill = Construire une capacité
builder-operation-review = Relire un agent
builder-operation-fix = Réparer un agent
builder-operation-import = Importer un agent
builder-operation-improve = Améliorer un agent
builder-operation-add-skill = Ajouter une capacité
# SM-CV-1 : lu avant le message de la personne dans la conversation (lecteurs d'écran).
conv-you-said = Vous avez dit
conv-summarise = Résumer
conv-clear = Effacer
conv-earlier = Précédentes
conv-earlier-name = Conversations précédentes
conv-earlier-count = Précédentes ({ $count })
conv-earlier-label = Conversations précédentes ({ $count })
# La ligne de travail sous le dernier élément pendant qu'Ordin traite un tour (ScreensModule.md SM-WK-1).
ordin-working = Ordin travaille…
ordin-working-for = Ordin travaille… { $seconds } s
# $doing est l'une des expressions ordin-doing-* (OrdinHost.md OH-WK-1).
ordin-working-doing = Ordin est { $doing }… { $seconds } s
# SM-WK-4: what Ordin's run waits for, in place of the working line.
ordin-waiting-sign-in = En attente de votre connexion à { $harness }
ordin-waiting-sign-in-action = Se connecter
ordin-waiting-approval = En attente de votre accord dans « Attend votre réponse »
ordin-waiting-elsewhere = En attente de la décision dans Slack
# Affiché quand de nouveaux éléments arrivent alors que la personne a fait défiler vers le haut pour lire (SM-SCR-1).
conv-jump-newest = Nouveaux messages ↓
conv-tab-close = Fermer l'onglet · la conversation est conservée

## Boutons à icône seule (ScreensModule.md, amendement *Icons*, SM-IC-3) : nom accessible et info-bulle.
screen-tab-close = Fermer { $title }
screen-tab-menu = Actions de l'onglet pour { $title }
screen-tab-menu-close = Fermer
screen-tab-menu-close-others = Fermer les autres
screen-tab-menu-close-right = Fermer les onglets à droite
screen-tab-menu-close-all = Tout fermer
conv-tab-close-named = Fermer l'onglet de conversation pour { $name }
conv-hide = Masquer la conversation
message-dictate = Dicter
message-dictate-tip = Parler au lieu de taper
more-actions-for = Plus d'actions pour { $name }
more-actions-tip = Plus d'actions

card-close = Fermer
card-open = Ouvrir
card-waiting = En attente de vous

home-new = nouveau

confirm-cancel = Annuler
confirm-clear-title = Effacer cette conversation ?
confirm-clear-body = Ordin oublie ce qui a été dit ici et démarre une nouvelle conversation. Celle-ci reste lisible dans Conversations précédentes. Résumer poursuit au contraire cette conversation. Ce que vous avez saisi dans la zone de message est supprimé.
confirm-clear-box-title = Effacer votre saisie ?
confirm-clear-box-body = Il n’y a aucun message à effacer ici. Ce que vous avez saisi dans la zone de message est supprimé.

quit-title = Quitter { $product } ?
quit-body = { $count } agents travaillent encore. Ils s'arrêtent maintenant ; ce qu'ils ont écrit jusqu'ici est conservé.
quit-verb = Quitter
quitting = Fermeture de { $product }…
quitting-sessions = Fermeture de { $product } — arrêt des sessions d'agents, veuillez patienter…

error-try-again = Réessayer
error-sign-in-again = Se reconnecter
error-reference = Référence { $reference }
error-needs-newer-version = Cela nécessite une version plus récente d'ordin.

server-waiting-for = En attente de { $server }
server-cannot-reach = Impossible de joindre { $server } pour l'instant. ordin continuera d'essayer tant qu'il est ouvert.
server-ended = Cet ordinateur n'est plus connecté à { $server }.
server-version-server-older = { $server } est plus ancien qu'ordin. Certaines fonctions ne fonctionneront pas tant qu'il ne sera pas mis à jour.
server-version-desktop-older = Mettez à jour ordin sur cet ordinateur pour utiliser { $server }.

# ---- Mots ajoutés (ScreensModule.md, Nouveaux messages) ------------------------------
screen-handover = Transmission

# ---- Libellés d'état d'exécution (ScreensModule.md, règles du HLD : tableau des états ; `state-<état enregistré>`, les tirets bas deviennent des tirets) ----
# `paused` a trois libellés selon la condition dans le tableau, donc il n'a pas d'identifiant simple ; ses trois identifiants suivent (SM-RS-3).
state-queued = En attente de démarrage
state-running = En cours
state-stopped-at-limit = Arrêté — limite atteinte
state-failed = Échec
state-interrupted = Interrompu
state-no-reply = Pas encore de réponse
state-abandoned = Non utilisé (équipe arrêtée)
state-completed = Terminé
state-cancelled = Arrêté
state-paused-approval = En attente de vous
state-paused-slack = En attente de vous dans Slack
state-paused-closed = En pause pendant qu'ordin était fermé
# Les états propres à une exécution d'équipe (SM-RS-6).
state-starting = Démarrage
state-finished = Terminé
state-escalated = Rendu à vous
state-killed = Arrêté


## Ajouter à cet espace de travail et retirer un lien (ScreensModule.md, amendement de janvier 2026, SM-AW-1 à SM-AW-4, SM-RL-1, SM-RL-2).
add-title = Ajouter à cet espace de travail
add-intro = Rien n'est copié. Ordin garde un lien vers l'emplacement des éléments et ne fait que les lire jusqu'à ce que vous approuviez une modification.
add-sharepoint = SharePoint
add-sharepoint-line = Sites et bibliothèques SharePoint, en général Word et PowerPoint
add-confluence = Confluence
add-confluence-line = Espaces et arborescences de pages
add-local = Cet ordinateur
add-local-line = Un dossier de cet ordinateur
add-code = Un dépôt de code sur cet ordinateur
add-code-line = Un dossier qui contient un dépôt Git ; il apparaît sous Code
# Un dépôt de code sur GitHub (ScreensModule.md SM-CL-8)
add-github = Un dépôt de code sur GitHub
add-github-line = Obtenez une copie depuis son adresse GitHub et choisissez la branche ; il apparaît sous Code
add-github-title = Obtenir un dépôt depuis GitHub
add-github-address-label = Adresse du dépôt
add-github-address-placeholder = https://github.com/owner/name
add-github-show-branches = Afficher les branches
add-github-found = { $repository } trouvé
add-github-branch-label = Branche
add-github-branch-default = (par défaut)
add-github-branches-truncated = Seules les 5 000 premières branches sont listées.
add-github-destination = Il sera enregistré dans { $path }
add-github-choose-folder = Choisir un autre dossier…
add-github-get = Obtenir le dépôt
add-github-getting = Obtention de { $repository } sur { $branch }…
add-github-stop = Arrêter
add-github-stopped = Arrêté. Rien n'a été enregistré.
add-github-existing = { $path } contenait déjà ce dépôt, il a donc été lié tel quel.
add-github-sign-in-line = Ce dépôt nécessite de vous connecter à GitHub.
add-email = E-mail…
add-email-line = Messages des expéditeurs que vous choisissez, ou un dossier de votre boîte aux lettres
add-linked = Lié
add-search-label = Trouver un site, une bibliothèque, un espace ou une page
add-search-none = Aucun résultat pour « { $query } ». Essayez d'autres mots.
add-add = Ajouter
add-back = Retour
add-sign-in-microsoft = Se connecter avec Microsoft
add-sign-in-confluence = Se connecter à Confluence
add-sign-in-line = Connectez-vous une fois avec votre compte professionnel pour qu'Ordin puisse y accéder ; votre navigateur s'ouvre. ordin conserve la connexion sur cet ordinateur.
add-sign-in-reason = Pour lister les emplacements que vous pouvez ajouter à cet espace de travail
add-confluence-not-configured = Confluence n'est pas encore configuré sur cet ordinateur.
add-open-settings = Ouvrir les paramètres
add-choose-folder = Choisir un dossier…
add-onedrive-open = Utiliser un dossier synchronisé par OneDrive
add-onedrive-title = SharePoint via OneDrive
add-onedrive-line = OneDrive peut garder une bibliothèque SharePoint sur votre ordinateur, et ordin la lit à partir de là. Vous n'avez pas besoin de vous connecter à Microsoft dans ordin.
add-onedrive-step-1 = Ouvrez la bibliothèque SharePoint dans votre navigateur web.
add-onedrive-step-2 = Sélectionnez Synchroniser. OneDrive ajoute la bibliothèque à votre ordinateur.
add-onedrive-step-3 = Choisissez ici ce dossier. Sur Mac, il se trouve sous votre dossier OneDrive, dans la barre latérale du Finder ; sur Windows, sous le nom de votre organisation, dans l'Explorateur de fichiers.
add-onedrive-choose = Choisir le dossier synchronisé…
add-added = Ajouté
add-added-line = { $name } est lié à cet espace de travail.
add-reading = Lecture de { $read } documents sur { $listed }…
add-show-documents = Afficher les documents
add-more = Ajouter autre chose
tree-add = Ajouter à cet espace de travail…
tree-add-documents = Ajouter des documents…
conv-delete = Supprimer…
conv-delete-title = Supprimer « { $name } » ?
conv-delete-body = La conversation et ses messages sont supprimés de cet ordinateur. Cette action est irréversible. Les pages qu'Ordin en a tirées sont conservées.
conv-delete-verb = Supprimer
conv-deleted = « { $name } » supprimé.
tree-bin-done = « { $name } » déplacé vers la corbeille de votre ordinateur.
tree-bin-undo = Annuler
show-in-finder = Afficher dans le Finder
show-in-folder = Afficher dans le dossier
move-to = Déplacer vers…
move-title = Déplacer { $name }
move-verb = Déplacer ici
move-clash = Il existe déjà un élément nommé { $name } à cet endroit.
move-keep-both = Garder les deux
move-done = { $name } déplacé vers { $folder }.
# Dossiers dans l'arborescence (ScreensModule.md SM-FO-13)
folder-open = Ouvrir
# A new document in the tree (SM-ND-1, SM-ND-2)
doc-new = Nouveau document…
doc-new-name = Nom du nouveau document dans { $folder }
doc-new-creates = Crée { $name }
folder-new = Nouveau dossier…
folder-new-title = Nouveau dossier dans { $folder }
folder-create = Créer
folder-rename-item = Renommer…
folder-rename-title = Renommer { $name }
folder-rename = Renommer
folder-bin = Mettre à la corbeille…
folder-bin-confirm = Mettre { $name } et tout ce qu'il contient à la corbeille ?
# SM-LF-7 : la question quand des liens sont classés dans le dossier ou en dessous.
folder-bin-confirm-links = Mettre { $name } et tout ce qu'il contient à la corbeille ? { $links ->
    [one] Son lien sera déplacé
   *[other] Ses { $links } liens seront déplacés
  } vers { $parent }.
# SM-LF-6 : l'entrée d'une ligne de dossier qui ouvre Ajouter à l'espace de travail pour ce dossier.
folder-add-link = Ajouter un lien…
folder-binned = { $name } et { $count } fichiers déplacés vers la corbeille.
# SM-GR-8 : un groupe du dossier personnel dont le nom est déjà pris, et un groupe sans dossier envoyé à la corbeille.
group-exists = Un dossier nommé { $name } existe déjà ici.
group-binned = { $name } déplacé vers la corbeille.
folder-undo = Annuler
folder-pick-title = Choisir un dossier
folder-name = Nom
files-add = Ajouter des fichiers…
files-add-here = Ajouter ici
files-added = { $count } fichiers ajoutés à { $folder }.
add-copy-files = Copier des fichiers depuis cet ordinateur…
knowledge-new-page = Nouvelle page…
knowledge-new-title = Nouvelle page du wiki
knowledge-folder = Dossier
knowledge-folder-top = Niveau supérieur
knowledge-folder-change = Modifier…
knowledge-create = Créer la page
folder-choose = Choisir
tree-remove-link = Retirer de cet espace de travail…
tree-link-page-not-read = Cette page n'a pas encore été lue. Réessayez dans un instant.
remove-link-title = Retirer « { $name } » de cet espace de travail ?
remove-link-body = Vos documents restent à leur emplacement. Les agents de cet espace de travail ne peuvent plus les utiliser.
remove-link-verb = Retirer
remove-link-done = Le lien vers « { $name } » a été retiré. Les documents sont inchangés à leur emplacement.
# Retirer le lien d'une copie téléchargée (ScreensModule.md SM-CL-8)
remove-copy-label = La copie téléchargée par Ordin
remove-copy-keep = Garder la copie sur cet ordinateur
remove-copy-delete = Déplacer la copie vers la corbeille
remove-copy-unsaved = La copie compte { $files } fichiers modifiés, { $commits } commits absents de GitHub et { $stashes } remises de côté (stash). Ils partent à la corbeille avec elle.
remove-copy-deleted = « { $name } » retiré et sa copie déplacée vers la corbeille.
remove-copy-kept = « { $name } » retiré, mais sa copie a été conservée :
jira-remove-line = Rien ne change dans Jira.
# Préparation de la mémoire (ScreensModule.md, amendement du 28 janvier 2026, SM-MD-1 à SM-MD-6).
memory-models-title = Préparation de la mémoire
memory-models-ask = Pour mémoriser des éléments pour vous, Ordin a besoin d'un téléchargement unique de { $size } Mo depuis { $host }.
memory-models-download = Télécharger
memory-models-resume = Reprendre le téléchargement
memory-models-not-now = Pas maintenant
memory-models-progress = Téléchargement de { $received } sur { $size } Mo…
memory-models-stop = Arrêter
memory-models-checking = Vérification du téléchargement…
memory-models-ready = La mémoire est prête.
memory-models-try-again = Réessayer
# Renommer, archiver et la corbeille pour les espaces de travail (ScreensModule.md, amendement de janvier 2026, SM-WS-2 à SM-WS-8).
ws-rename = Renommer…
ws-rename-field = Nouveau nom de l'espace de travail
ws-rename-verb = Renommer
ws-renamed = L'espace de travail a été renommé « { $name } ».
ws-show-heading = Afficher dans cet espace de travail
ws-show-here = Seulement sur cet ordinateur
ws-show-minutes-busy = Un enregistrement ou un fichier est en cours de traitement
ws-show-connected = Connecté. Déconnectez-le d'abord.
ws-show-knowledge-hidden = Ordin continue de mémoriser et d'utiliser ce qui s'y trouve.
function-not-shown = { $name } n'est pas affiché dans cet espace de travail.
function-show = Afficher
ws-archive = Archiver
ws-archived = « { $name } » archivé. Il se trouve sous Archivés, sous vos espaces de travail.
ws-restore = Restaurer
ws-restored = « { $name } » restauré.
ws-remove = Supprimer l'espace de travail…
ws-bin-title = Mettre cet espace de travail à la corbeille ?
ws-bin-body = Il part à la corbeille avec ses liens, sa conversation et son historique. Vous pouvez le restaurer depuis là. Vos documents restent à leur emplacement.
ws-bin-unsent = Il emporte aussi { $count } { $count ->
    [one] modification non encore renvoyée
   *[other] modifications non encore renvoyées
  } : { $documents }.
ws-bin-verb = Mettre à la corbeille
ws-binned = « { $name } » déplacé vers la corbeille. Vos documents sont restés à leur place.
ws-undo = Annuler
rail-archived = Archivés
rail-archived-count = Archivés, { $count }
rail-bin = Corbeille
rail-bin-count = Corbeille, { $count }
archived-title = Espaces de travail archivés
archived-lead = Espaces de travail que vous avez archivés. Restaurez-en un pour y travailler à nouveau.
archived-none = Aucun espace de travail n'est archivé.
bin-title = Corbeille
bin-lead = Espaces de travail que vous avez retirés. Chacun garde ses liens, sa conversation, son historique et ses modifications non encore renvoyées, jusqu'à ce que vous vidiez la corbeille. Vos documents n'ont jamais été déplacés. Un document que vous mettez à la corbeille part dans la corbeille ou la Poubelle de votre ordinateur, et non dans celle-ci.
bin-removed-on = Retiré le { $date }
bin-restore = Restaurer
bin-delete = Supprimer maintenant…
bin-empty = Vider la corbeille…
bin-none = La corbeille est vide.
bin-restored = « { $name } » restauré, avec sa conversation, son historique et ses modifications non encore renvoyées.
bin-delete-title = Supprimer « { $name } » maintenant ?
bin-delete-body = Ses liens, sa conversation et son historique sont supprimés. Vos documents restent à leur emplacement. Cette action est irréversible.
bin-delete-unsent = { $count } { $count ->
    [one] modification non encore renvoyée
   *[other] modifications non encore renvoyées
  } { $count ->
    [one] est perdue
   *[other] sont perdues
  } : { $documents }.
bin-delete-verb = Supprimer
bin-deleted = « { $name } » supprimé.
bin-empty-title = Vider la corbeille ?
bin-empty-body = { $count ->
    [one] Un espace de travail sera supprimé
   *[other] { $count } espaces de travail seront supprimés
  }, avec leurs liens, leur conversation et leur historique : { $names }. Vos documents restent à leur emplacement. Cette action est irréversible.
bin-empty-verb = Vider la corbeille
bin-emptied = Corbeille vidée : { $count ->
    [one] un espace de travail supprimé
   *[other] { $count } espaces de travail supprimés
  }.

## Le groupe Code de l'arborescence latérale (ScreensModule.md SM-CG-1 à SM-CG-4)
tree-code = Code
code-row-waiting = { $count } { $count ->
    [one] modification en attente
   *[other] modifications en attente
} de votre relecture
code-open-changes = Relire les modifications
code-open-terminal = Ouvrir le terminal
code-open-settings = Paramètres du projet
code-open-in-editor = Ouvrir dans l'éditeur
code-copy-path = Copier le chemin

## Éléments de la phase 8 du groupe Code et document de dépôt (ScreensModule.md SM-CG-1, SM-CG-3, SM-CG-5, SM-CG-6)
code-row-both-changed = { $count } { $count ->
    [one] modification en attente
   *[other] modifications en attente
} — vous et l'agent avez tous deux modifié ce fichier
# SM-CT-3 : nom accessible du repère Git d'une ligne Code (M, A, R, C).
code-row-git-modified = Modifié
code-row-git-new = Nouveau
code-row-git-renamed = Renommé
code-row-git-conflicted = Conflit
code-check-documents = Vérifier le code par rapport aux documents
code-show-as-document = Afficher comme document
code-show-in-code = Afficher dans Code
# SM-MK-3, SM-MK-4: a Makefile's targets above the code editor.
makefile-targets = Cibles
makefile-run = Lancer
makefile-run-target = Lancer { $target }
makefile-unsaved = Lance le Makefile enregistré
# SM-CP-1 to SM-CP-9: the Commit pane in the side rail, and a file's diff.
commit-open = Valider…
commit-pane-title = Valider
commit-pane-close = Fermer le volet Valider
commit-pane-resize = Redimensionner le volet Valider
commit-pane-count = { $chosen } sur { $total } { $total ->
    [one] fichier
   *[other] fichiers
}
commit-pane-review-first = La modification d'un agent sur ce fichier attend votre relecture.
commit-pane-nothing = Rien à valider
commit-pane-message = Message de validation
commit-pane-commit = Valider
commit-pane-commit-push = Valider et pousser
commit-pane-committing = Validation…
commit-pane-done = { $count ->
    [one] { $count } fichier validé
   *[other] { $count } fichiers validés
}
commit-pane-pushed = { $count ->
    [one] { $count } fichier validé et poussé
   *[other] { $count } fichiers validés et poussés
}
commit-pane-not-pushed = { $count ->
    [one] { $count } fichier validé, non poussé
   *[other] { $count } fichiers validés, non poussés
}
code-row-git-deleted = Supprimé
file-diff-title = Modifications d'un fichier
code-also-in-code = Aussi { $path } dans Code
code-check-question = Le code correspond-il aux documents de cet espace de travail ?

## Exécutions de code et workflows qui font des commits (ScreensModule.md SM-CG-7 à SM-CG-9)
run-group-heading = { $request }
code-settings = Paramètres de code…
code-settings-commit = Les workflows peuvent faire des commits sur leur propre branche dans { $repository }
code-settings-commit-title = Autoriser les workflows à faire des commits dans { $repository } ?
code-settings-commit-body = Chaque workflow doit encore avoir « Commit à la fin » activé. Il ne fait de commit que sur une branche à lui, après réussite de ses vérifications. L'envoi (push) vous demande toujours votre accord.
code-settings-commit-verb = Autoriser les commits des workflows
code-settings-commit-off = Les workflows ne font plus de commits dans { $repository }.
workflow-commit-when-finishes = Commit à la fin
workflow-commit-not-allowed = Non autorisé dans cet espace de travail
workflow-step-changes-code = Modifie le code dans { $repository }
workflow-step-repository = Dépôt
workflow-step-repository-none = Aucun : cette étape ne modifie aucun code
workflow-code-review-at-end = Vous relisez les modifications de code à la fin
workflow-code-commits-to-branch = Fait des commits sur sa propre branche, { $branch }
workflow-commit-checks-failed = Les vérifications ont échoué, donc rien n'a été commité. Les modifications vous attendent dans Modifications en attente.
changes-branch-line = { $workflow } a commité sur { $branch }
changes-bring-in = Récupérer
changes-push-branch = Pousser…
changes-remove-branch = Retirer la branche…
changes-remove-branch-title = Retirer la branche { $branch } ?
changes-remove-branch-body = Ses commits sont retirés de cet ordinateur. Rien ne change sur GitHub ou GitLab.
changes-remove-branch-verb = Retirer la branche
# SM-FBR-1 to SM-FBR-8: a coding run on a feature branch, watched live and finished from Changes waiting (ADR-136).
editor-changed-on-disk = Ce fichier a changé sur le disque.
editor-reload = Recharger
editor-reload-confirm = Recharger le fichier ? Vos modifications non enregistrées seront perdues.
changes-run-branch = Sur { $branch }, à partir de { $base }
changes-run-interrupted = Interrompue — ce qui a été fait jusqu'ici est conservé.
changes-undo = Annuler cette modification
changes-merge = Fusionner dans { $base }
changes-discard = Abandonner
changes-discard-confirm = Abandonner tout ce qui est sur { $branch } ? Impossible de revenir en arrière.
changes-discard-yours = Vos modifications de { $files } seront perdues aussi.
changes-merge-conflict = Ces fichiers ont changé des deux côtés. Résolvez-les, puis validez depuis le volet Valider.
changes-wait-for-run = Attend la fin de { $run }.
code-tree-changed-both = Modifié par vous et par l'agent
agent-runs-waiting = Démarre quand { $run } sera terminé
approval-place-branch = { $repository } (branche { $branch })
commit-pane-title-branch = Valider sur { $branch }
# L'avertissement de mémoire (ScreensModule.md SM-MW-1 ; ADR-147).
memory-high-agent = Ordin utilise beaucoup de mémoire ({ $total } Mo). La plus grande partie revient à l'agent { $agent } ({ $mb } Mo).
memory-high-helper = Ordin utilise beaucoup de mémoire ({ $total } Mo). La plus grande partie revient à un programme lancé par Ordin, { $name } ({ $mb } Mo). S'il continue de grossir, Ordin l'arrête avant que votre ordinateur ne manque de mémoire.
memory-high-ordin = Ordin utilise beaucoup de mémoire ({ $total } Mo). Quitter Ordin puis le rouvrir la libère.
memory-stopped-agent = Votre ordinateur manquait de mémoire, Ordin a donc arrêté l'agent { $agent } ({ $mb } Mo).
memory-stopped-helper = Votre ordinateur manquait de mémoire, Ordin a donc arrêté { $name } ({ $mb } Mo).
memory-stop-agent = Arrêter l'agent
memory-hide = Masquer
