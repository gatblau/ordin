# Mots de Accueil, Rechercher ou aller à…, Paramètres (toutes les sections), Diagnostic et Conversations précédentes
# (ScreensModule.md : entrées du catalogue de messages ; amendements ADR-102, -106, -108, -109, -112/113, -114 et -115 ;
# groupe Actions de l'amendement de janvier 2026). Chaque identifiant n'est défini qu'ici ; les mots de la coquille
# se trouvent dans screens.ftl. `{ $coordinator }` est renseigné à partir de la marque.

# ---- Accueil --------------------------------------------------------------------------------------------
home-waiting = En attente de vous
home-running = En cours d'exécution
home-since = Depuis votre dernière visite
home-all-workspaces = Tous les espaces de travail
home-nothing-running = Rien en cours d'exécution
home-show-progress = Afficher la progression
home-open-handover-link = Ouvrir un lien de transmission…
home-open-handover-link-hint = Collez le lien du message Slack ou de l'e-mail.
home-handover-link-following = ordin suit maintenant { $place } ; la transmission apparaîtra dès qu'elle sera lisible.

# ---- Rechercher ou aller à… --------------------------------------------------------------------------------
search-go-to = Aller à
search-found = Trouvé dans les pages et les documents
search-actions = Actions
search-footer = ↑↓ pour se déplacer · Entrée pour ouvrir · Échap pour fermer
search-other-workspace = Pour l'utiliser ici, ajoutez-le à cet espace de travail.
search-action-home = Accueil
search-action-new-workspace = Nouvel espace de travail
search-action-add-documents = Ajouter des documents
search-action-summarise = Résumer
search-action-clear = Effacer
search-action-earlier-conversations = Conversations précédentes
search-action-settings = Paramètres

# ---- Paramètres : noms des sections -------------------------------------------------------------------------
settings-section-sign-ins = Connexions
settings-section-agent-repositories = Dépôts d'agents
settings-section-email = E-mail
settings-section-telegram = Telegram
settings-section-slack = Slack
settings-section-jira = Jira
settings-section-servers = Serveurs
settings-section-dictation = Dictée
settings-section-how-ordin-talks = Comment { $coordinator } vous parle
settings-section-language = Langue
settings-section-using-your-plan = Utilisation de votre forfait
settings-section-notifications = Notifications
settings-section-history = Historique
settings-section-display = Affichage
settings-section-code = Code
settings-section-what-ordin-remembers = Mémoire
settings-section-knowledge-agents = Agents de connaissances
settings-section-diagnostics = Diagnostic
settings-section-about = Mises à jour

# ---- Paramètres : Historique et Affichage -------------------------------------------------------------------
settings-history-line = Garder les conversations et l'historique pendant { $days } jours
settings-history-invalid = Saisissez un nombre entier de jours, 1 ou plus.
settings-history-only-way = C'est la seule façon de supprimer les conversations précédentes. Une validation encore en attente et un travail encore en cours ne sont jamais supprimés.
settings-appearance = Apparence : identique à cet ordinateur / clair / sombre

# ---- Paramètres : Connexions ------------------------------------------------------------------------------
signin-gitlab-paste-token = Coller un jeton d'accès GitLab
signin-import-certificate = Importer un certificat…

# ---- Paramètres : Slack ---------------------------------------------------------------------------------
settings-slack-fixed = Chaque message vous est soumis avant d'être publié, sauf si vous définissez une règle pour lui.
settings-slack-signed-in = Connecté à { $workspace } en tant que { $name }.
settings-slack-sign-in = Se connecter à Slack…
settings-slack-own-app = Connecter votre propre application Slack…
settings-slack-own-app-steps = Créez une application dans votre espace de travail Slack à partir de cette description, puis collez ici son ID client.
settings-slack-not-approved = Votre espace de travail Slack exige qu'un administrateur approuve les applications, donc ordin ne peut pas se connecter. Les transmissions passent toujours par e-mail.
settings-slack-rules = Publiés sans demander
settings-slack-rule-line = { $kind } dans #{ $channel } · jusqu'à { $cap } par jour · { $state }
settings-slack-rule-off = Désactiver
settings-slack-rules-off-by-company = Vos paramètres partagés exigent que chaque message Slack vous soit d'abord soumis.
settings-slack-more-permissions = Pour envoyer un message Slack à quelqu'un et le retrouver par son adresse e-mail, ordin a besoin de deux autorisations Slack supplémentaires.

# ---- Paramètres : Jira ----------------------------------------------------------------------------------
settings-jira-intro = Connectez Jira pour qu'ordin puisse lire les tickets que vous liez et transmettre du travail à leur sujet. ordin n'écrit dans Jira que lorsque vous approuvez une transmission.
settings-jira-site = Votre site Jira, par exemple acme.atlassian.net
# SM-JS-2 : le champ du site est vide, donc rien n'a été envoyé.
settings-jira-site-needed = Saisissez votre site Jira, par exemple acme.atlassian.net.
settings-jira-email = L'adresse e-mail avec laquelle vous vous connectez à Jira
settings-jira-token = Jeton d'API
settings-jira-token-guide = Dans votre compte Atlassian, ouvrez Sécurité, puis Jetons d'API, créez un jeton et collez-le ici. Vous n'avez besoin de l'autorisation de personne.
settings-jira-connect = Connecter
settings-jira-oauth = Se connecter avec Atlassian…
settings-jira-oauth-unavailable = La connexion avec Atlassian n'est pas encore disponible dans cette version. Utilisez plutôt un jeton d'API.
settings-jira-connected = Connecté à { $site } en tant que { $name }
settings-jira-disconnect = Déconnecter Jira…
settings-jira-other-site = ordin est déjà connecté à un autre site Jira. Déconnectez-le d'abord.

# ---- Paramètres : Serveurs -------------------------------------------------------------------------------
server-connect = Se connecter à un serveur…
server-address = Son adresse
server-code = Le code fourni par la personne qui gère votre serveur ordin
server-connect-verb = Connecter
server-code-failed = Ce code ne fonctionne pas. Demandez-en un nouveau à la personne qui gère votre serveur ordin.
server-disconnect = Déconnecter cet ordinateur…
server-disconnect-title = Déconnecter cet ordinateur de { $server } ?
server-disconnect-body = Le serveur continue de fonctionner. Vous pouvez vous reconnecter avec un nouveau code.
server-remove = Supprimer ce serveur…
server-connect-again = Se reconnecter…
server-languages = Langues…
server-update-available = { $server } peut passer à ordin { $version }.
server-update-button = Mettre à jour le serveur…
server-update-confirm-title = Mettre { $server } à jour vers ordin { $version } ?
server-update-confirm-body = Le travail en cours sur { $server } s'arrête et est marqué comme interrompu. Le serveur redémarre dans la minute, puis reprend.
server-update-confirm-verb = Mettre à jour le serveur
server-update-started = { $server } se met à jour. Il sera de retour dans une minute.
server-update-notes = Nouveautés de cette version

# ---- Paramètres : À propos et mises à jour (ADR-114, ADR-072) --------------------------------------------------
about-version = Version { $version }
about-check = Rechercher des mises à jour
about-checking = Recherche de mises à jour…
about-up-to-date = ordin est à jour.
about-downloading = Préparation d'ordin { $version }…
about-ready = ordin { $version } est prêt.
about-could-not-check = ordin n'a pas pu rechercher de mises à jour. Réessayez plus tard.
about-whats-new = Nouveautés
about-whats-new-none = Il n'y a pas de notes pour cette version.
update-ready-line = ordin { $version } est prêt.
update-restart = Redémarrer pour mettre à jour
update-later = Pas maintenant
update-restarting = Redémarrage pour la mise à jour…
update-ask-administrator = ordin { $version } est disponible. Cette copie a été installée pour tous les utilisateurs de cet ordinateur : installez la nouvelle version de la même manière.
whats-new-title = Nouveautés d'ordin { $version }
whats-new-got-it = Compris

# ---- Paramètres : Agents de connaissances (ADR-112, ADR-115) ---------------------------------------------------
knowledge-agents-intro = Un agent de connaissances répond à partir des connaissances de votre organisation. Lorsque la mémoire propre à Ordin ne suffit pas, il interroge les agents que vous connectez ici. Seule votre question est envoyée, jamais votre conversation ni vos fichiers.
knowledge-agents-workspace = Pour l'espace de travail
knowledge-agents-none = Cet espace de travail n'est relié à aucun agent de connaissances. Il fonctionne comme d'habitude.
knowledge-agents-connect = Connecter un agent de connaissances…
knowledge-agents-connect-title = Connecter un agent de connaissances
knowledge-agents-address = L'adresse de l'agent de connaissances
knowledge-agents-address-help = Demandez son adresse à l'équipe qui le gère. Vous vous connectez avec votre compte professionnel.
knowledge-agents-connect-verb = Connecter
knowledge-agents-record-on = Cet agent de connaissances conserve pendant { $days } jours la liste des sources utilisées pour chaque réponse. Ce registre ne contient jamais votre question ni votre nom.
knowledge-agents-record-off = Cet agent de connaissances ne conserve aucune trace des sources utilisées pour ses réponses.
knowledge-agents-connected = Connecté. Ordin interrogera { $name } lorsque sa propre mémoire ne suffira pas.
knowledge-agents-set-by-company = Défini dans vos paramètres partagés
knowledge-agents-last-answered = Dernière réponse le { $when }
knowledge-agents-never-answered = Pas encore interrogé
knowledge-agents-details = Détails
knowledge-agents-places = Lit { $count } emplacements
knowledge-agents-as-of = À jour au { $when }
knowledge-agents-remove = Retirer
knowledge-agents-remove-confirm = Arrêter d'interroger { $name } ? Ordin ne répondra plus qu'à partir de la mémoire propre à cet espace de travail.
knowledge-agents-removed = Retiré. Ordin n'interrogera plus { $name }.
knowledge-agents-sign-in-to-include = Connectez-vous à { $system } dans ordin pour inclure ce que vous pouvez y lire.
knowledge-agents-account-linked = { $system } : votre compte est lié.
knowledge-agents-account-refused = { $system } n'a pas accepté la connexion d'ordin pour cet agent de connaissances.

# ---- Paramètres : Langue (ADR-109) --------------------------------------------------------------------
language-picker-label = Langue utilisée par ordin
language-follow-computer = Identique à cet ordinateur
language-made-by-you = Créée par vous
language-imported = Importée
language-edit = Modifier les libellés
language-export = Exporter…
language-import = Importer…
language-make = Créer une nouvelle langue…
language-yours = Vos langues
language-state-drafting = Rédaction : { $done } sur { $total }
language-stop-drafting = Arrêter la rédaction
language-state-needs-checking = À vérifier : { $count } { $count ->
    [one] message d'approbation
   *[other] messages d'approbation
}
language-state-ready-to-use = Vérifiée — prête à l'emploi
language-state-needs-changing = { $count } { $count ->
    [one] message doit
   *[other] messages doivent
} être modifiés après la mise à jour
language-state-in-english = { $count } { $count ->
    [one] message encore en anglais
   *[other] messages encore en anglais
}
language-ask-ordin-draft = Demander à Ordin de les rédiger
language-state-in-use = En usage
language-open = Ouvrir
language-screen-title = Libellés : { $language }
language-use = Utiliser cette langue
language-use-check-first = Vérifiez d'abord les libellés d'approbation
language-restore-all = Tout restaurer…
language-restore-all-verb = Tout restaurer
confirm-restore-all-title = Restaurer tous les libellés de { $language } tels qu'ordin les fournissait à l'origine ?
confirm-restore-all-body = Vos { $count } modifications sont supprimées.
language-remove = Supprimer cette langue…
language-remove-verb = Supprimer
confirm-remove-language-title = Supprimer { $language } ?
confirm-remove-language-body = Ses libellés sont supprimés de cet ordinateur. Exportez-la d'abord si vous pourriez en avoir encore besoin.
language-search-label = Rechercher un libellé
language-area-label = Partie d'ordin
language-area-all = Toutes les parties
language-only-needs-checking = À vérifier
language-only-in-english = En anglais
language-only-edited = Modifiés
language-only-needs-changing = À modifier
language-results = { $count } { $count ->
    [one] message
   *[other] messages
}
language-shows-english = Affiché en anglais
language-source-shipped = Fournie avec ordin
language-source-edited = Modifiée par vous
language-source-drafted = Rédigée par Ordin
language-source-imported = Importée
language-source-english = En anglais
language-approval-wording = Libellés d'approbation
language-edit-message = Modifier
language-restore = Restaurer
language-edit-label = Libellé en { $language }
language-mark-checked = Marquer comme vérifié
language-mark-all-checked = Marquer tous les éléments affichés comme vérifiés
language-make-name = Nom de la langue
language-make-tag = Code de langue
language-make-tag-hint = Par exemple ja pour le japonais, ou pt-BR pour le portugais parlé au Brésil
language-make-estimate = Utilisation estimée : { $band }, environ { $min } à { $max } tours de modèle, pour { $count } messages.
language-make-no-estimate = { $count } messages à rédiger.
language-band-light = légère
language-band-medium = moyenne
language-band-heavy = importante
language-make-review-line = Avant de l'utiliser, vérifiez les libellés des cartes d'approbation.
confirm-replace-language-title = Remplacer votre { $language } ?
confirm-replace-language-body = Les libellés du fichier remplacent ceux que vous avez actuellement.
language-replace-verb = Remplacer
language-import-report = { $stored } messages importés ; { $unknown } messages inconnus ici ont été laissés de côté ; { $english } s'affichent en anglais.
language-import-left-out = { $count } { $count ->
    [one] message n'a pas passé les contrôles et a été laissé de côté.
   *[other] messages n'ont pas passé les contrôles et ont été laissés de côté.
}
language-show-which = Afficher lesquels

# ---- Conversations précédentes (ADR-108) -----------------------------------------------------------------
conv-picker-label = Conversation : { $name }
conv-picker-new = Nouvelle conversation
conv-picker-current = En cours
conv-picker-all = Toutes les conversations précédentes ({ $count })
conv-picker-none = Aucune conversation précédente
conv-picker-date = { $date } · { $count } messages
conv-continue = Poursuivre cette conversation
conv-continue-waits = Attend la fin de l'équipe d'agents
confirm-continue-title = Poursuivre cette conversation ?
confirm-continue-body = Ordin cesse de travailler à partir de la conversation en cours et travaille à partir de « { $name } ». Les deux sont conservées, et rien n'est supprimé.
confirm-continue-verb = Poursuivre
conv-continued-line = Poursuivie { $time } · messages précédents ({ $count })
conv-continued-show = Afficher
conv-continued-hide = Masquer
conv-continued-announce = Poursuite de « { $name } »
conv-continued-from = Poursuivie { $time }
conv-item-moved = Déplacé vers la conversation en cours

# ---- Relancer (Accueil) --------------------------------------------------------------------------------
progress-run-again = Relancer…

# ---- Mots que la spécification cite comme texte de bouton ou de phrase sans leur donner d'identifiant ----------------------
# SPEC-GAP-7 : ScreensModule.md nomme ces textes **Enregistrer**, **Suivant**, **Garder**, **Se déconnecter**, **Autoriser…** et
# la phrase https de UI_KNOWLEDGE_ADDRESS_NOT_HTTPS, mais ne liste aucun identifiant de message. Les identifiants ci-dessous
# sont des propositions à adopter par la spécification ; le texte est celui de la spécification.
knowledge-agents-address-not-https = Utilisez une adresse qui commence par https://.
knowledge-agents-keep-it = Garder
language-save = Enregistrer
language-make-next = Suivant
settings-slack-sign-out = Se déconnecter
settings-slack-allow = Autoriser…
settings-show-more = Afficher plus
# **Demander à Ordin à ce sujet** sur une conversation précédente (étape 9, ligne Conversations précédentes) est cité sans identifiant.
conv-ask-about = Demander à { $coordinator } à ce sujet


# ---- Mots ajoutés (ScreensModule.md, Nouveaux messages) ------------------------------
home-nothing-waiting = Rien n'attend votre réponse
home-nothing-since = Rien de nouveau depuis votre dernière visite
home-group-hosted-agents = Agents hébergés
home-group-no-workspace = Hors espace de travail
search-result-count = { $count ->
    [one] { $count } résultat
   *[other] { $count } résultats
}
search-no-results = Aucun résultat
server-paste-line-hint = Ou collez ici la ligne unique qui vous a été donnée et laissez le code vide.
server-update-self-unavailable = Ce serveur ne peut pas se mettre à jour lui-même. La personne qui le gère installe les nouvelles versions.
settings-slack-rule-kind-handover-notices = Avis de transmission
settings-slack-rule-kind-ordin-answers = Réponses d'Ordin
settings-slack-rule-state-on = activée
settings-slack-rule-state-off = désactivée
settings-set-by-company = Défini dans vos paramètres partagés
settings-repos-locked = Ne peut pas être retiré
settings-repos-format-ordin = format ordin
settings-repos-format-apm = format APM
settings-repos-agent-count = { $count ->
    [one] 1 agent
   *[other] { $count } agents
}
settings-repos-show-parts = Afficher ses éléments
settings-repos-rename = Renommer…
settings-repos-rename-field = Nouveau nom de ce dépôt d'agents
settings-repos-rename-verb = Renommer
settings-repos-remove = Retirer…
settings-repos-remove-title = Retirer { $name } ?
settings-repos-remove-body = ordin cesse de lire ce dépôt d'agents. Vous pourrez l'ajouter à nouveau plus tard.
settings-repos-remove-verb = Retirer
# CAT-MY-1: the person's own agent repository on this computer.
catalogue-my-agents = Mes agents
settings-repos-add = Ajouter un dépôt d'agents…
settings-repos-add-address = L'adresse web du dépôt d'agents
settings-repos-add-look = Rechercher
settings-repos-add-found = { $count ->
    [one] 1 agent trouvé · { $format }
   *[other] { $count } agents trouvés · { $format }
}
settings-repos-add-name = Nom affiché dans ordin
settings-repos-add-cannot-publish = Vous pouvez ajouter des agents depuis ce dépôt, mais vous ne pouvez pas y publier.
settings-repos-add-verb = Ajouter
settings-email-fixed = Chaque e-mail vous est soumis avant d'être envoyé. Cette règle ne peut pas être désactivée.
settings-email-mailbox = Votre boîte aux lettres
settings-email-signed-in-password = Connecté avec votre mot de passe, conservé dans le trousseau de cet ordinateur
settings-email-signed-in-account = Connecté avec votre compte professionnel
settings-email-change-password = Changer de mot de passe
settings-email-sign-out = Se déconnecter de la messagerie
settings-email-check-refused = Votre serveur de messagerie n'a pas accepté ce mot de passe. Vérifiez-le et réessayez.
settings-email-check-not-secure = Votre serveur de messagerie ne peut pas être joint de façon sécurisée, donc ordin ne s'est pas connecté. Réessayez plus tard.
settings-email-add-signature = Ajouter ma signature
settings-email-signature = Votre signature
settings-email-foot-line = Indiquer en bas qu'un agent l'a rédigé
settings-email-foot-line-required = Exigé par vos paramètres partagés
settings-email-check = Rechercher de nouveaux e-mails
settings-email-check-every-15 = Toutes les 15 minutes
settings-email-check-on-open = Seulement quand j'ouvre l'espace de travail
settings-email-workspaces = E-mail dans vos espaces de travail
settings-telegram-fixed = Chaque message vous est soumis avant d'être publié. Cette règle ne peut pas être désactivée.
settings-telegram-not-allowed = Vos paramètres partagés n'autorisent pas Telegram ici.
settings-telegram-tools-off = Telegram n'est pas disponible ici.
settings-telegram-no-app = Telegram n'est pas installé sur cet ordinateur. Installez-le pour relier ici des groupes Telegram.
settings-telegram-no-bot = Aucun bot Telegram n'est configuré pour ordin.
settings-telegram-bot = Votre bot : { $name } (@{ $username })
settings-telegram-admin-note = Votre bot ne voit que les messages qui lui sont adressés dans les groupes où il n'est pas administrateur.
settings-telegram-remove = Retirer Telegram
settings-telegram-set-up = Configurer Telegram
settings-telegram-key = La clé du bot
settings-telegram-connect = Connecter
settings-dictation-available = La dictée est prête en { $language }.
settings-dictation-needs-assets = La dictée se prépare la première fois que vous l'utilisez.
settings-voice-fixed = Ordin utilise toujours des mots simples et reste bref. Choisissez sa manière de s'exprimer.
settings-voice-tone = Ton
settings-voice-tone-friendly = Amical
settings-voice-tone-neutral = Neutre
settings-voice-tone-warm = Chaleureux
settings-voice-tone-direct = Direct
settings-voice-formality = Formalité
settings-voice-formality-everyday = Courante
settings-voice-formality-formal = Formelle
settings-voice-length = Longueur
settings-voice-length-brief = Brève
settings-voice-length-shortest = La plus courte
settings-voice-call-me = Comment m'appeler
settings-voice-notes = Notes pour Ordin
settings-voice-notes-example = Je débute en achats ; expliquez un terme la première fois que vous l'utilisez
settings-voice-notes-limit = Les notes modifient la façon dont Ordin explique, jamais ce qu'il peut faire
settings-voice-company-default = Valeur par défaut de vos paramètres partagés
settings-plan-today = Aujourd'hui
settings-plan-today-line = Aujourd'hui, vous avez utilisé { $share } du forfait d'une journée type.
settings-plan-details = Détails
settings-plan-today-details = { $turns } tours de modèle · { $percent } sur des modèles plus petits · { $answered } répondus par ordin sans le modèle
settings-plan-choice = Comment Ordin utilise votre forfait
settings-plan-choice-save = Économiser mon forfait
settings-plan-choice-balanced = Équilibré
settings-plan-choice-best = Meilleurs résultats
settings-plan-choice-save-line = Des modèles plus petits partout où ils suffisent ; demande avant un travail moyen ou important
settings-plan-choice-balanced-line = Ordin choisit le modèle pour chaque étape ; le plus performant seulement quand c'est utile
settings-plan-choice-best-line = Les modèles les plus performants pour dialoguer, planifier et rédiger
settings-plan-choice-custom = Personnalisé
settings-plan-without-model = Répondre aux demandes simples sans le modèle
settings-plan-reuse = Réutiliser une réponse quand rien n'a changé
settings-plan-only-needed = Ne donner aux agents que les parties dont ils ont besoin
settings-plan-continue-after-break = Après une pause de plus d'une heure, reprendre à partir d'un résumé
settings-plan-summarise = Résumer les longues conversations
settings-plan-summarise-early = Tôt (économise le plus)
settings-plan-summarise-nearly-full = Quand la conversation est presque pleine
settings-plan-summarise-only-asked = Seulement quand je le demande
settings-plan-ask-before = Demander avant un travail estimé
settings-plan-ask-heavy = Important
settings-plan-ask-medium-or-heavy = Moyen ou important
settings-plan-ask-never = Ne jamais demander
settings-plan-agents-at-once = Agents travaillant en même temps
settings-plan-more = Plus de choix
settings-plan-show-usage = Afficher l'utilisation à chaque exécution
settings-plan-thinking = Le temps de réflexion d'Ordin avant de répondre
settings-plan-thinking-low = Moins
settings-plan-thinking-automatic = Ordin décide
settings-plan-thinking-high = Plus
settings-notify-intro = ordin affiche une notification sur votre ordinateur uniquement pour ce qui est activé ici.
settings-notify-approvals = Validations en attente de vous
settings-notify-finished-work = Tâches et équipes terminées
settings-notify-questions = Questions qui bloquent le travail jusqu'à votre réponse
settings-notify-draft-reviews = Relectures de vos brouillons sur GitHub
settings-notify-handovers = Transmissions vers vous et renvoyées vers vous
settings-code-open-in = Ouvrir le code dans
settings-code-no-ide = Aucun IDE n'a été trouvé sur cet ordinateur.
settings-code-languages = Vérification du code par langage
settings-code-on = Activée

# ---- Parcours des paramètres (ScreensModule.md, amendement Parcours des paramètres ; amendé en janvier 2026 (décision de l'utilisateur)) ----
settings-section-menu = Section
settings-default = (par défaut)
settings-saved = Enregistré
signin-intro = Ordin utilise ces connexions pour lire et publier vos documents, votre code et vos messages. Vos mots de passe restent dans le trousseau de cet ordinateur.
signin-service = { $name }, { $for }
signin-for-github = pour votre bibliothèque d'agents et vos documents GitHub
signin-for-gitlab = pour les dépôts et documents GitLab
signin-for-microsoft = pour SharePoint et l'e-mail
signin-for-google = pour l'e-mail
signin-for-confluence = pour vos pages Confluence
signin-for-slack = pour les transmissions et les messages dans Slack
signin-for-mail = pour votre e-mail professionnel
signin-for-oidc = pour les agents de connaissances et vos autres services professionnels
signin-signed-in-until = Connecté jusqu'au { $date }
signin-signed-out-of = Déconnecté de { $service }.
signin-gitlab-token-hint = Créez-en un dans GitLab, sous Préférences, puis Jetons d'accès personnels. Il est conservé dans le trousseau de cet ordinateur.
signin-gitlab-token-empty = Collez d'abord un jeton.
signin-gitlab-save = Enregistrer le jeton
# SM-NS-2.6 (amendé en janvier 2026 ; décision de l'utilisateur ; approuvé par l'utilisateur en janvier 2026) : GitHub sans application GitHub dans cette version.
signin-github-paste-token = Coller un jeton d'accès personnel GitHub
signin-github-token-why = Cette copie d'ordin se connecte à GitHub avec un jeton que vous créez vous-même. Vous n'avez besoin de l'autorisation de personne.
signin-github-token-step-1 = Sur GitHub, ouvrez Paramètres, puis Paramètres du développeur, puis Jetons d'accès personnels, et choisissez Jetons à granularité fine.
signin-github-token-step-2 = Générez un nouveau jeton. Sous Accès aux dépôts, choisissez les dépôts qu'ordin peut utiliser : votre bibliothèque d'agents, les dépôts qui contiennent vos documents et les espaces de travail partagés de votre équipe.
signin-github-token-step-3 = Sous Autorisations des dépôts, réglez ces deux-là sur Lecture et écriture : Contenu et Pull requests. ordin a besoin des deux pour lire et publier vos documents et agents, et suivre les relectures de vos brouillons. Générez ensuite le jeton et collez-le ici.
signin-github-open-token-page = Ouvrir la page des jetons de GitHub
signin-github-token-hint = ordin vérifie le jeton auprès de GitHub avant de le conserver dans le trousseau de cet ordinateur.
signin-github-token-empty = Collez d'abord un jeton.
signin-github-token-refused = GitHub n'a pas accepté ce jeton. Vérifiez que vous l'avez copié en entier et qu'il n'a pas expiré, ou ouvrez la page des jetons de GitHub pour en créer un nouveau.
signin-github-save = Enregistrer le jeton
signin-not-available = Non disponible dans cette version pour l'instant
signin-row-show = Afficher les façons de se connecter à { $service }
signin-row-hide = Masquer les façons de se connecter à { $service }
signin-way-one-click = En un clic
signin-way-token = Avec un jeton
signin-way-ssh = Avec une clé SSH
signin-github-ssh-why = Une clé SSH permet à ordin de récupérer et d'envoyer votre travail sur GitHub sans jeton. Certaines fonctions, comme les pull requests, exigent toujours le jeton.
signin-github-ssh-choose = Clé SSH
signin-github-ssh-none = Ne pas utiliser de clé SSH
signin-github-ssh-no-keys = Vous n'avez encore aucune clé SSH. Créez-en une ici.
signin-github-ssh-create = Créer une nouvelle clé
signin-github-ssh-public = Votre clé publique
signin-github-ssh-add = Ajoutez cette clé publique dans vos paramètres GitHub, sous Clés SSH, puis vérifiez qu'elle fonctionne.
signin-github-ssh-open-page = Ouvrir la page des clés SSH de GitHub
signin-github-ssh-copy = Copier la clé publique
signin-github-ssh-copied = Clé publique copiée.
signin-github-ssh-check = Vérifier son fonctionnement
signin-github-ssh-checking = Vérification auprès de GitHub…
signin-github-ssh-works = Ça fonctionne. ordin utilise cette clé pour vos dépôts GitHub.
signin-github-ssh-refused = GitHub n'a pas accepté cette clé. Ajoutez la clé publique dans vos paramètres GitHub et réessayez. Une clé protégée par une phrase de passe ne peut pas être utilisée.
signin-github-ssh-unreachable = ordin n'a pas pu joindre GitHub. Vérifiez votre connexion Internet et réessayez.
signin-hide = Masquer
signin-mail-password-empty = Saisissez d'abord votre mot de passe.
signin-mail-sso-note = Votre serveur de messagerie utilise votre compte professionnel. Saisissez votre adresse e-mail, puis terminez la connexion dans votre navigateur.
# SM-NS-2.11 (amendé en janvier 2026 ; décision de l'utilisateur ; approuvé par l'utilisateur en janvier 2026) : Confluence avec un jeton d'API que la personne crée ; confluence.connect_token et confluence.connect_with_jira.
signin-way-api-token = Avec un jeton d'API
signin-confluence-token-why = Connectez Confluence avec un jeton d'API que vous créez vous-même dans votre compte Atlassian. Vous n'avez besoin de l'autorisation de personne.
signin-confluence-site = Votre site Confluence
signin-confluence-site-placeholder = https://votre-site.atlassian.net
signin-confluence-site-needed = Saisissez votre site Confluence, par exemple https://votre-site.atlassian.net.
signin-confluence-email = L'adresse e-mail avec laquelle vous vous connectez à Atlassian
signin-confluence-token-how = Sur la page des jetons d'Atlassian, choisissez Créer un jeton d'API, donnez-lui un nom comme ordin, puis copiez le jeton et collez-le ci-dessous.
signin-confluence-open-token-page = Ouvrir la page des jetons d'Atlassian
signin-confluence-token = Jeton d'API
signin-confluence-token-hint = ordin vérifie le jeton auprès de Confluence avant de le conserver dans le trousseau de cet ordinateur.
signin-confluence-token-empty = Collez d'abord un jeton.
signin-confluence-connect = Connecter
signin-confluence-use-jira = Utiliser ma connexion Jira pour { $site }
signin-confluence-connected = Connecté à { $site } en tant que { $name }
signin-confluence-disconnect = Déconnecter
signin-confluence-disconnected = Confluence déconnecté et jeton supprimé du trousseau de cet ordinateur.
signin-confluence-replace-token = Remplacer le jeton…
signin-confluence-replace-why = Collez un nouveau jeton d'API pour { $site }. Votre site et votre adresse e-mail restent inchangés, et l'ancien jeton est conservé jusqu'à ce que Confluence accepte le nouveau.
signin-confluence-replace-save = Enregistrer le jeton
signin-confluence-token-replaced = Le nouveau jeton Confluence a été enregistré.
settings-email-not-signed-in = Non connecté — demandé la première fois qu'un espace de travail relie l'e-mail
settings-email-signed-out = Déconnecté de la messagerie, et votre mot de passe est supprimé du trousseau de cet ordinateur. Les espaces de travail conservent leurs liens e-mail ; rien n'est lu tant que vous ne vous reconnectez pas.
settings-email-signed-out-account = Déconnecté de la messagerie. Les espaces de travail conservent leurs liens e-mail ; rien n'est lu tant que vous ne vous reconnectez pas.
settings-email-workspaces-none = Aucun espace de travail ne relie encore l'e-mail. Ajoutez-le depuis « Ajouter à cet espace de travail » d'un espace de travail.
settings-telegram-set-up-line = ordin publie par un bot Telegram qui vous appartient, donc les messages viennent du bot, jamais de vous. Trois étapes, une seule fois sur cet ordinateur.
settings-telegram-step-make = Créer votre bot
settings-telegram-step-make-line = Dans Telegram, ouvrez une discussion avec @BotFather, l'assistant de Telegram pour créer des bots. Envoyez /newbot, puis un nom. BotFather répond avec une clé.
# SM-SW-5 (amendé en janvier 2026 (décision de l'utilisateur)) : app.open_web_page { page: telegram_botfather }.
settings-telegram-open-botfather = Ouvrir BotFather dans Telegram
settings-telegram-step-paste = Collez la clé que BotFather vous a envoyée
settings-telegram-key-hint = ordin la conserve dans le trousseau de cet ordinateur. Ne la collez jamais dans une discussion.
settings-telegram-key-empty = Collez d'abord la clé.
settings-telegram-step-group = Ajoutez votre bot à un groupe
settings-telegram-step-group-line = Ajoutez votre bot à un groupe Telegram comme administrateur, pour qu'il puisse lire le groupe. Reliez ensuite le groupe depuis « Ajouter à cet espace de travail » d'un espace de travail.
settings-telegram-removed = Telegram retiré d'ordin sur cet ordinateur, et la clé du bot supprimée du trousseau. Les espaces de travail conservent leurs liens Telegram ; rien n'est lu tant que vous ne vous reconnectez pas.
settings-plan-today-over = Aujourd'hui, vous avez utilisé plus que le forfait d'une journée type.
settings-plan-share-small = une petite part
settings-plan-share-tenth = environ un dixième
settings-plan-share-fifth = environ un cinquième
settings-plan-share-third = environ un tiers
settings-plan-share-half = environ la moitié
settings-plan-share-most = la plus grande partie
settings-plan-choice-custom-line = Vous avez choisi le modèle pour chaque type de travail dans Plus de choix.
settings-plan-without-model-line = L'ouverture, la recherche, la navigation et « Quoi de neuf » sont faits par ordin lui-même et n'utilisent rien de votre forfait.
settings-plan-reuse-line = La même question, sur les mêmes versions des mêmes documents, dans les 7 jours, affiche la réponse précédente, avec Demander à nouveau. Jamais une action ni une modification.
settings-plan-only-needed-line = Les longs documents et les longs résultats sont réduits aux parties importantes ; un agent peut toujours lire le reste.
settings-plan-continue-after-break-line = Après une heure, le message suivant relirait toute la conversation ; un résumé coûte moins cher.
settings-plan-summarise-line = Résumer est en soi un long message : le faire tôt ne rentabilise que dans une conversation qui se prolonge.
settings-plan-ask-before-line = Les équipes et les tâches portant sur de nombreux documents affichent d'abord leur utilisation estimée.
settings-plan-agents-at-once-line = Davantage d'agents à la fois termine plus vite, mais consomme plus vite votre forfait.
settings-plan-agents-fewer = Moins d'agents en même temps
settings-plan-agents-more = Plus d'agents en même temps
settings-plan-show-usage-line = La part de votre forfait utilisée par chaque exécution, sur sa progression.
settings-plan-thinking-line = Plus de réflexion donne de meilleures réponses aux questions difficiles, et consomme davantage de votre forfait.
# Paramètres › Utilisation de votre forfait, ses cartes (amendé en janvier 2026 ; décision de l'utilisateur ; approuvé par l'utilisateur en janvier 2026).
settings-plan-group-less = Moyens de consommer moins
settings-plan-group-limits = Limites
settings-code-open-in-line = IDE trouvés sur cet ordinateur. Chacun coché apparaît comme « Ouvrir dans … » dans le groupe Code, son dépôt et chaque fichier.
settings-code-languages-line = Ils donnent à l'éditeur de code et aux agents la complétion, les erreurs et l'accès à la définition. Chaque langage est colorié dans l'éditeur, avec ou sans aide.
settings-code-no-languages = Aucun langage n'a encore de vérification de code. Chaque langage est tout de même colorié dans l'éditeur.
settings-code-on-for = Vérification du code pour { $language }
settings-code-server-for = Aide au langage pour { $language }
settings-code-helper-choose = Utiliser un autre { $name }…
settings-code-helper-set-path = Utilise { $path }
settings-code-helper-clear = Utiliser celui qu'Ordin trouve
settings-code-helper-checking = Vérification…
settings-code-helper-ready = Prêt · { $name } { $version } · a répondu en { $seconds } s
settings-code-helper-not-installed = { $name } n'est pas installé.
settings-code-helper-install = Installer
settings-code-helper-reinstall = Réinstaller
settings-code-helper-check-again = Vérifier à nouveau
settings-code-helper-cannot-install-go = Go lui-même n'est pas sur cet ordinateur, donc { $name } ne peut pas encore être installé.
settings-code-helper-cannot-install-rust = L'installateur de Rust, rustup, n'est pas sur cet ordinateur, donc { $name } ne peut pas encore être installé.
settings-code-helper-cannot-install-typescript = Node.js n'est pas sur cet ordinateur, donc { $name } ne peut pas encore être installé.
settings-code-helper-get-go = Obtenir Go
settings-code-helper-get-rust = Obtenir rustup
settings-code-helper-get-typescript = Obtenir Node.js
settings-code-helper-problem-no-answer = { $name } est installé mais n'a pas répondu.
settings-code-helper-problem-version-unreadable = { $name } est installé mais sa version n'a pas pu être lue.
settings-code-helper-problem-version-untested = Cette version de { $name } n'est pas celle que vos paramètres demandent.
settings-code-helper-problem-path-invalid = Le fichier choisi pour { $name } n'est pas un programme.
settings-code-helper-problem-typescript-missing = { $name } est installé, mais TypeScript lui-même ne l'est pas. Choisissez Réinstaller, ou exécutez `npm install -g typescript`.
settings-code-helper-installing = Installation de { $name }…
settings-code-helper-install-failed = L'installation de { $name } n'a pas abouti.
settings-code-helper-show-details = Afficher les détails
settings-code-helper-hide-details = Masquer les détails
settings-code-helper-installed = { $name } est installé.
settings-code-helper-more = Plus
settings-code-helper-less = Moins
open-in-ide = Ouvrir dans { $ide }
open-in-ide-menu = Ouvrir dans un IDE
open-in-ide-opened = { $name } ouvert dans { $ide }.
settings-history-lower-title = Supprimer les conversations de plus de { $days } jours ?
settings-history-lower-body = Elles sont supprimées de cet ordinateur au prochain nettoyage, dans la journée. Une validation encore en attente et un travail encore en cours ne sont jamais supprimés.
settings-history-lower-verb = Supprimer les conversations plus anciennes
settings-history-company-max = Vos paramètres partagés conservent l'historique pendant { $days } jours au maximum.
settings-history-saved = Enregistré. Les conversations et l'historique sont conservés pendant { $days } jours.
settings-repos-intro = D'où viennent les agents de votre bibliothèque d'agents.
settings-repos-none = Aucun dépôt d'agents pour l'instant. Ajoutez-en un pour faire entrer ses agents dans votre bibliothèque.
settings-repos-on = Sur { $host }
settings-repos-show-parts-needs-workspace = Ouvrez un espace de travail pour voir les éléments d'un dépôt d'agents dans lequel vous publiez.
settings-repos-rename-title = Renommer { $name }
settings-repos-add-address-hint = Par exemple https://github.com/northwind/finance-agents
settings-repos-added = { $name } ajouté. { $count ->
    [one] Son agent est
   *[other] Ses { $count } agents sont
} dans votre bibliothèque d'agents.
settings-slack-tools-off = Slack n'est pas disponible ici.
settings-slack-no-app = Vos paramètres partagés ne nomment aucune application Slack pour ordin.
settings-slack-sign-in-not-here = La connexion à Slack n'est pas proposée sur cet ordinateur.
settings-slack-client-id = ID client (sur la page Informations de base de votre application)
settings-slack-description = Description de l'application à copier
settings-slack-copy = Copier
settings-slack-copied = Copié.
settings-slack-connect = Connecter
settings-jira-connected-site = Connecté à { $site }
settings-jira-disconnect-title = Déconnecter Jira ?
settings-jira-disconnect-body = Le jeton est supprimé du trousseau de cet ordinateur. Les tickets liés restent dans leurs espaces de travail ; rien n'est lu tant que vous ne vous reconnectez pas.
settings-jira-disconnect-verb = Déconnecter
settings-jira-disconnected = Jira déconnecté sur cet ordinateur, et jeton supprimé du trousseau. Les tickets liés restent dans leurs espaces de travail ; rien n'est lu tant que vous ne vous reconnectez pas.
settings-jira-token-step-1 = Choisissez ci-dessous Ouvrir la page des jetons d'Atlassian, puis connectez-vous à votre compte Atlassian. Si la page ne s'ouvre pas, choisissez Copier l'adresse et collez-la dans votre navigateur.
settings-jira-token-step-2 = Choisissez Créer un jeton d'API, donnez-lui un nom comme ordin, et copiez le jeton.
settings-jira-token-step-3 = Collez le jeton ci-dessous. Vous n'avez besoin de l'autorisation de personne.
# SM-SW-11 (amendé en janvier 2026 (décision de l'utilisateur)) : app.open_web_page { page: atlassian_api_tokens }.
settings-jira-open-token-page = Ouvrir la page des jetons d'Atlassian
settings-jira-copy-token-page = Copier l'adresse
settings-jira-token-page-copied = Copié.
settings-jira-token-note = Le jeton est conservé dans le trousseau de cet ordinateur. ordin ne s'en sert que pour lire les tickets que vous liez et transmettre du travail après votre approbation.
server-none = Aucun serveur pour l'instant. Connectez-vous à l'un d'eux avec le code fourni par la personne qui le gère.
server-state-connected = Connecté
server-state-not-connected = Non connecté
server-address-hint = Par exemple ordin.northwind-group.com.
server-connect-again-title = Se reconnecter à { $server }
server-remove-title = Retirer { $server } de cet ordinateur ?
server-remove-body = Cet ordinateur se déconnecte et oublie { $server }, avec la clé utilisée pour se connecter. Le serveur continue de fonctionner. Pour vous reconnecter, il vous faut un nouveau code auprès de la personne qui le gère.
server-remove-verb = Retirer
server-removed = { $server } retiré de cet ordinateur.
language-yours-none = Vous n'avez encore créé ni importé aucune langue.
language-export-pick = Choisissez une langue pour enregistrer ses libellés dans un fichier.
knowledge-agents-no-workspace = Ouvrez ou créez un espace de travail pour y connecter un agent de connaissances.
settings-voice-call-me-hint = Utilisé uniquement dans les salutations. Laissez vide pour ne pas indiquer de nom.
settings-voice-notes-count = { $count } sur { $max }
settings-dictation-where = Démarrez la dictée avec le bouton micro dans la zone de message ou dans un champ de formulaire. Votre voix reste sur cet ordinateur et n'est jamais conservée ; vous vérifiez les mots avant de les envoyer.
about-title = Mises à jour
# SM-NS-1.9 (amendé en janvier 2026 ; décision de l'utilisateur ; approuvé par l'utilisateur en janvier 2026) : Paramètres › Mémoire ne contient que des réglages.
settings-memory-intro = Choisissez comment Ordin garde, affiche et utilise ce qu'il retient. Pour voir ou modifier les faits eux-mêmes, ouvrez Ce qu'Ordin retient dans la liste latérale.
settings-memory-group-keeps = Ce qu'Ordin conserve
settings-memory-keep = Lorsqu'Ordin apprend quelque chose dans une conversation
settings-memory-keep-on-its-own = Le conserver automatiquement
settings-memory-keep-ask-first = Me demander d'abord
settings-memory-keep-hint = Avec Me demander d'abord, les nouveaux faits attendent sous À vérifier jusqu'à ce que vous les gardiez.
settings-memory-sources = Apprendre à partir de
settings-memory-source-conversations = Conversations
settings-memory-source-conversations-hint = Ce que vous, Ordin et ses agents vous dites en travaillant ensemble.
settings-memory-source-documents = Documents
settings-memory-source-documents-hint = Fichiers et pages qu'Ordin et ses agents lisent pour vous.
settings-memory-removal = Proposer de retirer les faits non utilisés depuis
settings-memory-removal-faded = Tant qu'Ordin les juge utiles
settings-memory-removal-days = { $days } jours
settings-memory-removal-hint = Ordin ne fait que proposer. Rien n'est retiré sauf si vous choisissez Oublier.
settings-memory-group-shown = Affichage de la mémoire
settings-memory-group-by = Regrouper les faits par
settings-memory-group-by-hint = Utilisé dans chaque espace de travail jusqu'à ce que vous choisissiez un autre regroupement à cet endroit.
settings-memory-page-size = Faits affichés avant Afficher plus
settings-memory-page-size-hint = Le nombre de faits que chaque groupe affiche au départ.
settings-memory-details-open = Afficher tout de suite le détail de chaque fait
settings-memory-details-open-hint = Lorsque cette option est désactivée, les détails restent fermés jusqu'à ce que vous les ouvriez.
settings-memory-group-uses = Utilisation de la mémoire par Ordin
settings-memory-use-everywhere = Utiliser les faits dans les autres espaces de travail
settings-memory-use-everywhere-hint = Les faits que vous avez choisi de retenir partout sont utilisés dans chaque espace de travail. Lorsque cette option est désactivée, chaque espace de travail n'utilise que ses propres faits.
settings-memory-say-which = Indiquer quels faits une réponse a utilisés
settings-memory-say-which-hint = Ordin termine une réponse en nommant les faits retenus sur lesquels il s'est appuyé. Effectif à partir de la prochaine conversation.
signin-kind-github = GitHub
signin-kind-gitlab = GitLab
signin-kind-slack = Slack
signin-kind-confluence = Confluence
signin-kind-microsoft = Microsoft 365
signin-kind-google = Google
signin-kind-jira = Jira
signin-kind-oidc = Votre compte professionnel
signin-kind-mail-server-single-sign-on = E-mail professionnel
signin-kind-mail-server-password = E-mail professionnel
signin-kind-mail-server-app-password = E-mail professionnel
signin-state-signed-in = Connecté
signin-state-needs-sign-in = Reconnectez-vous pour continuer à l'utiliser
signin-state-signed-out = Demandé la première fois qu'Ordin en a besoin
signin-expires = jusqu'au { $date }
signin-sign-in = Se connecter
signin-sign-out = Se déconnecter
signin-browser-opened = Terminez la connexion dans votre navigateur.
signin-microsoft-work-account = Connectez-vous avec votre compte professionnel ou scolaire. Un compte Microsoft personnel ne fonctionnera pas ici.
signin-device-code = Ouvrez { $address } et saisissez ce code :
signin-copy-code = Copier le code
signin-mail-title = Se connecter à votre e-mail professionnel
signin-mail-password-note = Votre serveur de messagerie n'utilise pas de connexion par navigateur : c'est donc le seul mot de passe qu'ordin demande. Il n'est envoyé qu'à votre serveur de messagerie et reste dans le trousseau de cet ordinateur.
signin-mail-address = Adresse e-mail
signin-mail-address-hint = Renseignée à partir de votre compte professionnel. Modifiez-la seulement si vous utilisez une autre adresse pour l'e-mail.
signin-mail-app-password = Mot de passe d'application
signin-mail-password = Mot de passe
signin-show = Afficher
signin-mail-keychain-note = ordin conserve ceci dans le trousseau de cet ordinateur et ne s'en sert que pour joindre votre serveur de messagerie.
signin-certificate-imported = Certificat { $name } importé. Il est valide jusqu'au { $date }.
diagnostics-journal-title = Événements du journal
diagnostics-window-title = Cette fenêtre
diagnostics-support-export = Enregistrer les journaux pour le support…
diagnostics-support-note = Le fichier contient les enregistrements des 20 dernières exécutions et les journaux d'ordin pour la période choisie. Il ne contient aucun texte de document ni de conversation.
diagnostics-support-window = Jusqu'à quand remonte le fichier
diagnostics-window-5 = 5 dernières minutes
diagnostics-window-15 = 15 dernières minutes
diagnostics-window-60 = Dernière heure
diagnostics-window-4320 = 3 derniers jours
diagnostics-support-nothing = Il n'y a encore rien à enregistrer.
diagnostics-support-saved = Enregistré dans { $path }
diagnostics-clear = Effacer les journaux…
diagnostics-clear-title = Effacer les journaux d'ordin ?
diagnostics-clear-body = Cela supprime les fichiers journaux d'ordin et vide la liste des événements ci-dessous. Un fichier enregistré pour le support contient toujours les événements antérieurs.
diagnostics-clear-verb = Effacer les journaux
diagnostics-clear-done = Journaux effacés.
diagnostics-journal-none = Aucun événement à afficher.
diagnostics-col-reference = Référence
diagnostics-col-reference-hint = Un court code pour cet événement. Indiquez-le au support pour qu'il puisse le retrouver.
diagnostics-col-time = Heure
diagnostics-col-level = Niveau
diagnostics-col-summary = Ce qui s'est passé
diagnostics-col-details = Détails
diagnostics-line-more = Afficher les détails
diagnostics-line-less = Masquer les détails

# ---- Paramètres : Agents et modèles ---------------------------------------------------------------------
# SM-AGM-1 (amendé en janvier 2026 ; décision de l'utilisateur ; approuvé par l'utilisateur en janvier 2026) : le choix personnel de l'outil qui fait tourner ses agents, du modèle pour chaque niveau et de l'effort pour chaque type de travail.
settings-section-agents-and-models = Agents et modèles
settings-agents-intro = Choisissez ce qui fait tourner vos agents et la profondeur de leur réflexion. Tout ce que vous laissez par défaut suit le choix de votre organisation.
settings-agents-group-runs = Ce qui fait tourner vos agents
settings-agents-runs-with = Faire tourner mes agents avec
settings-agents-runs-default = Comme mon organisation ({ $name })
settings-agents-runs-hint = Un changement ici prend effet à la prochaine ouverture d'Ordin.
settings-agents-runs-now = Vos agents tournent maintenant avec { $name }.
settings-agents-name-claude-code = Claude Code
settings-agents-name-copilot = Copilot
settings-agents-state-needs-set-up = À configurer
settings-agents-state-not-found = Introuvable sur cet ordinateur
settings-agents-state-not-in-this-version = Non disponible dans cette version pour l'instant
settings-agents-not-found = { $name } peut aussi faire tourner vos agents, mais il n'est pas encore installé sur cet ordinateur. Installez-le, puis rouvrez Ordin pour le choisir ici.
settings-agents-group-models = Modèles pour { $name }
settings-agents-models-hint = Saisissez le nom du modèle à utiliser. Laissez une case vide pour utiliser la valeur par défaut affichée dedans.
settings-agents-level-smaller = Travail rapide et courant
settings-agents-level-standard = La plupart des travaux
settings-agents-level-most-capable = Le travail le plus exigeant
settings-agents-model-placeholder-none = Choisi par { $name }
settings-agents-use-default = Utiliser la valeur par défaut
settings-agents-model-invalid = Utilisez uniquement des lettres, des chiffres, des points, des tirets et des tirets bas, jusqu'à 100 caractères.
settings-agents-group-effort = Effort pour { $name }
settings-agents-effort-hint = Un effort plus important donne des réponses plus soignées, mais consomme davantage de votre forfait. Si vous laissez le choix à l'outil, votre option de réflexion dans Utilisation de votre forfait s'applique lorsqu'elle est définie.
settings-agents-effort-none = { $name } ne propose pas de réglage d'effort : il décide seul.
settings-agents-helpers = Les assistants que vos agents démarrent utilisent le même modèle et le même effort que le travail qu'ils aident.
settings-agents-effort-default = Laisser { $name } décider
settings-agents-kind-talking = Dialogue avec vous
settings-agents-kind-coordinating = Coordination d'une équipe
settings-agents-kind-routine = Étapes courantes
settings-agents-kind-documents = Travail sur les documents
settings-agents-kind-code = Travail sur le code
settings-agents-effort-low = Faible
settings-agents-effort-medium = Moyen
settings-agents-effort-high = Élevé
settings-agents-effort-xhigh = Très élevé
settings-agents-effort-max = Maximal
# SM-FE-1.2 (amendement 2026-02-12 ; approuvé par l'utilisateur).
settings-memory-group-forget = Oublier
settings-memory-forget-all = Oublier tout dans chaque espace de travail…

# SM-AU-1, SM-AU-11, SM-AU-14 (amendments 2026-02-26 and 2026-12-13; Approved by the user).
settings-autonomy = Décisions autonomes
settings-autonomy-switch = Laisser Ordin trancher les questions des agents selon les principes d'un espace de travail
settings-autonomy-never = Ordin ne décide jamais des approbations, des actions qui atteignent des personnes hors de votre domaine de messagerie, ni des questions qu'un workflow vous pose.

# Réglages › LeanIX (SM-LX-4, SM-LX-5).
settings-section-leanix = LeanIX
settings-section-architecture-register = Registres d'architecture
settings-leanix-address = Adresse LeanIX
settings-leanix-address-placeholder = https://xx-1.leanix.net/AcmeWs/dashboard
settings-leanix-address-hint = Copiez l'adresse de n'importe quelle page LeanIX que vous utilisez dans votre navigateur.
settings-leanix-first-connect = Votre organisation peut vous envoyer un e-mail indiquant qu'une nouvelle application s'est connectée à LeanIX. C'est la fenêtre de connexion d'Ordin.
settings-leanix-intro = Ordin ouvre LeanIX dans une fenêtre pour que vous vous connectiez comme dans votre navigateur. Ordin n'affiche jamais votre accès LeanIX et ne le donne à aucun agent, n'utilise LeanIX que pour les outils que vous autorisez, et chaque modification attend votre accord.
settings-leanix-connect = Connecter LeanIX
settings-leanix-waiting = En attente de votre connexion…
settings-leanix-waiting-line = Connectez-vous à LeanIX dans la fenêtre qui s'est ouverte.
settings-leanix-connected = Connecté à { $workspace }
settings-leanix-sign-in-ended = Votre connexion LeanIX a expiré. Reconnectez-vous pour continuer.
settings-leanix-sign-in-again = Se reconnecter
settings-leanix-disconnect = Déconnecter…
settings-leanix-disconnect-title = Déconnecter LeanIX ?
settings-leanix-disconnect-body = Les agents perdent les outils LeanIX jusqu'à ce que vous vous reconnectiez, et Ordin oublie votre connexion LeanIX sur cet ordinateur.
settings-leanix-disconnect-verb = Déconnecter
settings-leanix-recent-changes = Modifications récentes
settings-leanix-no-changes = Aucune modification pour l'instant.
settings-leanix-change-row = { $what } · { $state }
settings-leanix-change-kind-create-fact-sheet = Créer { $name }
settings-leanix-change-kind-change-fact-sheet = Modifier { $name }
settings-leanix-change-kind-copy-report = Copier { $name }
settings-leanix-change-state-waiting-for-you = En attente de vous
settings-leanix-change-state-applying = En cours
settings-leanix-change-state-applied = Appliquée
settings-leanix-change-state-rejected = Refusée par vous
settings-leanix-change-state-expired = Expirée
settings-leanix-change-state-refused = Non acceptée
settings-leanix-change-state-not-sent = Non envoyée
settings-leanix-change-state-unknown-outcome = Inconnue
settings-leanix-change-refused = LeanIX n'a pas accepté cette modification.
settings-leanix-change-unknown = ordin ne peut pas savoir si LeanIX a effectué cette modification. Vérifiez dans LeanIX avant de redemander.
settings-leanix-try-again = Réessayer
