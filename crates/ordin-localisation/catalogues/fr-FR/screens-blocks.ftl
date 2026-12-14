# Mots du moteur d'affichage des blocs et de la carte d'approbation (ScreensModule.md : étape 6 Dessiner un bloc,
# étape 7 Cartes d'approbation, entrées du catalogue de messages, et amendement de janvier 2026 SM-SF-1, SM-SF-6, SM-SF-8).
# Chaque identifiant n'est défini qu'ici ; les mots propres à l'interface se trouvent dans screens.ftl. `{ $coordinator }` et
# `{ $product }` sont remplis à partir de la marque (ADR-041).
#
# Les identifiants `block-` ci-dessous sont choisis ici selon le modèle de SA-I18N-00 : l'étape 6 cite leur libellé en prose
# (par exemple « Demander à Ordin à ce sujet », « Afficher plus ») mais ne liste aucun identifiant ; ils appartiennent donc à ce fichier.
# SPEC-GAP-1: les ajouter au tableau des messages de la spécification.

# ---- Carte d'approbation (11 §5.5). Chaque identifiant `approval-` est un texte de sécurité (ADR-109). -------------
approval-from-ordin = De { $product } — construit à partir de l'action, et non rédigé par un agent
approval-where = Où :
approval-affects = Concerne :
approval-changes = Modifications :
approval-reject = Refuser
approval-not-now = Pas maintenant
approval-last-line = Rien n'est envoyé ni modifié en dehors de { $product } tant que vous ne choisissez pas.
approval-show-whole = Afficher le message complet
approval-verb-read-start = { $verb } — vous avez lu le début
approval-decided-on = Décidé sur { $place }, à { $time }
approval-decided-in = Décidé dans { $chat }, à { $time }
approval-outside-company = Hors de votre domaine de messagerie
approval-affects-version = version { $version }

# safety
approval-bound-version-heading = { $name } — la version couverte par cette approbation
# safety
approval-bound-version-note = Les modifications apportées à ce fichier après l'ouverture de la carte ne sont pas incluses.
# safety
approval-bound-version-cut = Seul le début de ce fichier est affiché.
# safety
approval-bound-version-unavailable = { $product } ne peut pas afficher la version exacte couverte par cette approbation. Refusez la carte si vous devez d'abord la voir.

# safety
approval-approve-needs-version = Approuver est désactivé, car { $product } ne peut pas afficher la version exacte couverte par cette approbation. Vous pouvez toujours la refuser.

# safety
card-decided = Approuvé : { $verb }.

# ScreensModule.md SM-TA-1, SM-TA-2.
card-approve-for-task = Approuver pour cette tâche
# safety
card-decided-for-task = Approuvé pour cette tâche : { $verb }. Ordin ne redemandera rien à ce sujet tant que la tâche n'est pas terminée.

# ScreensModule.md SM-FD-3, SM-FD-4.
card-fold = { $approved } approuvé(s) · { $declined } refusé(s)
card-fold-approved = { $approved } approuvé(s)
card-fold-declined = { $declined } refusé(s)
card-declined = Refusé : { $verb }.

# ---- Blocs (11 §5.15) ----------------------------------------------------------------------------------
block-cannot-show = Cette partie ne peut pas être affichée.
report-as-of = à la date du { $time }
report-sources = D'où viennent ces chiffres
report-show-as-table = Afficher sous forme de tableau
telegram-message-instruction-note = Ce message demande à { $product } de faire quelque chose. Il n'est affiché qu'à titre d'information.

# `memory-cited-by-agent`, `memory-cited-by-an-agent` (SM-SF-6) and `slack-message-instruction-note` are
# defined in screens-fixed.ftl, which was there first; the blocks use them from there.

# Actions que chaque type peut proposer.
block-ask-about-this = Demander à { $coordinator } à ce sujet
block-ask-about-these = Demander à { $coordinator } à propos de ceux-ci
block-ask-about-agent = Demander à { $coordinator } à propos de cet agent
block-ask-why = Demander à { $coordinator } pourquoi
block-ask-more-changes = Demander d'autres modifications
block-review = Relire
block-show-more = Afficher plus
block-close-preview = Masquer
block-not-now = Pas maintenant

# Ce que la personne envoie avec ces actions (écrit dans la conversation comme son propre message).
block-ask-text-this = Parlez-moi davantage de « { $title } ».
block-ask-text-these = Parlez-moi davantage de ces documents.
block-ask-text-agent = Parlez-moi davantage de l'agent « { $agent } ».
block-ask-text-figures = Parlez-moi davantage de ces chiffres.
block-ask-text-more-changes = J'aimerais d'autres modifications à ce sujet.
block-ask-text-progress = Où en est-on ?
block-ask-text-why = Pourquoi « { $title } » ne peut-il pas être affiché ?
block-reply-text = Rédigez une réponse au message de { $sender } dans #{ $channel }.
block-reply-email-text = Rédigez une réponse au courriel de { $sender }.
block-reply-reference = Référence du message : { $id }

# Titres des blocs qui n'en ont pas (titres d'onglets et cartes d'une ligne).
block-title-preview = Un document
block-title-document = Un document
block-title-changes = Modifications
block-title-key-figures = Chiffres clés
block-title-offer = Une décision à prendre
block-title-crew-plan = Une équipe d'agents

# Fichiers et pièces jointes.
block-file-unnamed = Un fichier
block-attachments = Pièces jointes
block-file-saved = Enregistré.
block-save-file = Enregistrer le fichier
block-save-attachment = Enregistrer la pièce jointe
block-no-messages = Aucun message pour l'instant.

# Question et formulaire.
block-answer-other = Autre chose
block-answer-send = Répondre
# SM-DIS-1 : mettre de côté une question ou un formulaire en attente sans y répondre.
block-skip = Passer
block-dismiss = Ignorer
block-filled-by-ordin = Rempli par { $coordinator }

# Tableaux, chiffres et sources.
block-table-search = Rechercher dans ce tableau
block-table-no-rows = Aucune ligne ne correspond.
block-figure-up = En hausse de { $percent } par rapport à { $against }
block-figure-down = En baisse de { $percent } par rapport à { $against }
block-figure-same = Inchangé par rapport à { $against }
block-figure-was = { $against } : { $value }
block-source-documents = { $documents }
block-source-document = { $name } (version { $version })
block-source-company-system = { $system }, lu le { $date } à { $time }
block-source-earlier-result = Un résultat antérieur
block-source-worked-out = Calculé par { $agent } à partir de { $files }

# Modifications.
block-changes-before = Avant
block-changes-after = Après
block-changes-removed = supprimé
block-changes-added = ajouté

# Listes de conversations.
block-reply-with-ordin = Répondre avec { $coordinator }
block-open-in-slack = Ouvrir dans Slack
block-thread-replies = { $count ->
    [one] 1 réponse
   *[other] { $count } réponses
}

# Courriel.
block-email-from = De
block-email-to = À
block-email-send = Envoyer…
block-email-edit = Modifier
block-email-save-to-drafts = Enregistrer dans les brouillons de messagerie
block-email-saved-to-drafts = Enregistré dans vos brouillons de messagerie.
block-email-discard = Abandonner
block-email-discard-title = Abandonner ce brouillon ?
block-email-drafted-by = Rédigé par { $agent }
block-email-drafted-by-an-agent = Rédigé par un agent

# Propositions, listes de contrôle, agents, équipes, mémoire.
block-offer-save-question = Enregistrer ceci comme flux de travail pour pouvoir le relancer ?
block-offer-save-question-named = Enregistrer « { $name } » pour pouvoir le relancer ?
block-workflow-saved = Flux de travail « { $name } » enregistré.
block-offer-update-question = Mettre à jour le flux de travail avec ce qui a changé cette fois-ci ?
block-offer-update-question-named = Mettre à jour « { $name } » avec ce qui a changé cette fois-ci ?
block-offer-save = Enregistrer comme flux de travail…
block-offer-update = Mettre à jour le flux de travail…
block-publish-checked = Publier les éléments cochés…
block-agent-search = Rechercher les agents
access-can-read-and-change = { $agent } peut lire et modifier { $folder }
access-can-read = { $agent } peut lire { $folder }
block-agent-none = Aucun agent ne correspond.
block-estimate-light = Usage léger
block-estimate-medium = Usage moyen
block-estimate-heavy = Usage intensif
block-estimate-turns = environ { $min } à { $max } tours
block-estimate-day = environ { $percent } de l'usage d'une journée type
block-estimate-ask-first = { $coordinator } demande l'autorisation avant de commencer un travail de cette taille.
block-crew-members-heading = Agents de cette équipe
block-crew-member = { $agent } : { $role }
block-crew-agent-unknown = Un agent
block-crew-limits-heading = Limites
block-crew-limit-rounds = Tours : jusqu'à { $count }
block-crew-limit-time = Durée : jusqu'à { $minutes } min
block-crew-limit-requests = Requêtes : jusqu'à { $count }
block-crew-limit-running = Agents en même temps : jusqu'à { $count }
block-crew-limit-repeat = Même échec toléré : { $count } fois
block-crew-approval-points = Vous demande d'abord son accord : { $points }
block-crew-start = Démarrer
block-crew-started = Démarrée
block-crew-not-startable = Ce plan ne peut pas être démarré.
block-open-knowledge = Ouvrir Connaissances

# ---- Progression en trois niveaux (11 §5.4) : mêmes mots partout où la progression est affichée --------------------
progress-now = Maintenant : { $sentence } — étape { $n } sur { $total }
progress-waiting = En attente de vous : { $what }
progress-running-for = En cours depuis { $minutes } min
progress-last-checked = dernière vérification il y a { $seconds } secondes
progress-step-done = terminée
progress-step-now = en cours
progress-step-next = suivante
progress-step-skipped = ignorée
progress-plan-changed = Plan modifié : { $what }
progress-show-what-happened = Afficher ce qui s'est passé
progress-no-activity = Terminé — l'agent ne signale aucune activité pour cette étape
progress-count-of = Éléments traités : { $done } sur { $total }
progress-count-so-far = Actions effectuées jusqu'ici : { $done }
progress-count-percent = Éléments traités : { $done } sur { $total } · { $percent } %
progress-running-for-seconds = En cours depuis { $seconds } s
progress-doing = En cours : { $line }
progress-member-now = { $agent } : { $sentence }
progress-stop-note = Arrêter — les fichiers écrits jusqu'ici sont conservés
progress-every-week = Chaque semaine…

# ---- Prêt à publier (SM-SF-8) -----------------------------------------------------------------------
ready-kind-changed = Modifié depuis sa publication

# La zone défilante d'un tableau Markdown (ScreensModule.md SM-MT-5, SM-MT-7).
markdown-table = Tableau

# Un diagramme Mermaid dans un document Markdown, et la ligne affichée lorsqu'il ne peut pas être dessiné (ScreensModule.md SM-MM-3, SM-MM-7, SM-MM-10).
markdown-diagram = Diagramme
markdown-diagram-failed = Ce diagramme ne peut pas être dessiné. Son texte est affiché ci-dessous.

# ---- Annuler les modifications d'une tâche (ScreensModule.md SM-UR-1 à SM-UR-6) -------------------------------
run-change-changed = modifié
run-change-created = nouveau
run-change-deleted = supprimé
run-change-not-undoable = { $reason }
run-undo = Annuler ces modifications…
run-undo-too-many = L'agent a modifié trop de fichiers pour les annuler ici.
run-undo-done = Ces modifications ont été annulées.
run-undo-title = Annuler les modifications que { $agent } a apportées à { $count } fichiers ?
run-undo-title-unnamed = Annuler les modifications de l'agent sur { $count } fichiers ?
run-undo-body = Les fichiers modifiés reviennent à leur état d'avant le démarrage, les nouveaux fichiers vont dans la Corbeille, et les fichiers supprimés reviennent. Tout ce qui a été modifié depuis la fin reste tel quel.
run-undo-body-some-kept = { $kept } des fichiers modifiés ne peuvent pas être annulés et restent tels quels.
run-undo-verb = Annuler les modifications
run-undone = { $count ->
    [one] Un fichier remis en place.
   *[other] { $count } fichiers remis en place.
}
run-undone-skipped = { $skipped } laissé(s) tel(s) quel(s) :
run-undone-skipped-file = { $file } : { $reason }

# SM-AU-5 to SM-AU-7, SM-AU-10 (amendment 2026-02-26; Approved by the user 2026-02-26).
choice-note-label = Décision prise par Ordin
choice-chosen = Ordin a choisi { $chosen } pour { $member }
choice-question = Question : { $question }
choice-because = Parce que : { $principle }
choice-not-chosen = Non choisi : { $options }
choice-change = Choisir autrement
choice-other = Autre chose…
choice-send = Envoyer
choice-told = Envoyé à { $member } : { $choice }
choice-redone = { $member } refait cette étape avec votre choix
choice-closed = Cette étape est terminée, la décision ne peut donc plus être modifiée.
question-recommended = Recommandé
