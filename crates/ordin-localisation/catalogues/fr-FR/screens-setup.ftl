# Mots du premier démarrage (ScreensModule.md, amendement de janvier 2026 « First start, Add to this workspace
# and removing a link », SM-FS-1 à SM-FS-5). Le message de chaque étape est `setup-step-<genre avec _ remplacé par ->`
# et celui de chaque code de résultat de l'assistant de configuration est `<code en minuscules, _ remplacé par ->`
# (crates/ordin-setup/src/checks.rs). Chaque identifiant n'est défini qu'ici.

# ---- Préparation ------------------------------------------------------------------------------------
setup-getting-ready = Préparation d'ordin…
setup-move-title = Déplacer ordin dans votre dossier Applications ?
setup-move-line = Il ira dans le dossier Applications de votre dossier personnel. Aucun administrateur n'est nécessaire. Toute ancienne copie qui s'y trouve ira dans la Corbeille.
setup-move-line-main = Il ira dans le dossier Applications. Toute ancienne copie d'ordin ira dans la Corbeille, de sorte que seule celle-ci subsistera.
setup-move-older-stays = Une ancienne copie d'ordin reste dans { $folder }, car votre compte ne peut pas modifier ce dossier. Faites-la glisser vers la Corbeille dans le Finder, afin que le Dock et Spotlight ouvrent celle-ci.
setup-move-do = Déplacer ordin
setup-move-later = Pas maintenant
setup-move-moving = Déplacement d'ordin…
setup-progress-count = { $done } sur { $total } terminés
setup-sends-to = Pour faire le travail, Ordin envoie ce qu'il lit à { $harness }. Vos documents restent là où ils se trouvent.

# ---- État d'une étape, pour un lecteur d'écran ------------------------------------------------------
setup-step-state-waiting = Pas encore :
setup-step-state-running = En cours :
setup-step-state-done = Terminé :
setup-step-state-needs-you = Besoin de vous :
setup-step-state-failed = Échec :

# ---- Les étapes -------------------------------------------------------------------------------------
setup-step-company-settings = Vérification de vos paramètres partagés
setup-step-harness = Vérification que { $harness } est sur cet ordinateur
setup-step-harness-sign-in = Connexion à { $harness }
setup-step-tokens = Vérification de vos connexions
setup-step-agent-repositories = Connexion à la bibliothèque d'agents partagée
setup-step-agent-folders = Préparation des dossiers de vos agents
setup-step-programs = Vérification des programmes utilisés par ordin
setup-step-craft-apps = Vérification des applications partagées
# Uniquement dans les vérifications de démarrage sur le bureau (ScreensModule.md SM-FS-8).
setup-step-second-install = Recherche d'une autre copie d'ordin
# Uniquement pendant que la personne choisit l'assistant (ScreensModule.md SM-FS-12).
setup-step-harness-choice = Choix de votre assistant

# ---- Quel assistant (ScreensModule.md SM-FS-10 à SM-FS-12) ------------------------------------------
setup-choose-heading = Quel assistant ordin doit-il utiliser ?
setup-choose-note = Les deux sont sur cet ordinateur. Vous pourrez changer cela plus tard dans Paramètres › Agents et modèles.
setup-choose-signed-in = Connecté
setup-choose-sign-in-next = Vous vous connecterez ensuite
setup-choose-pick-first = Choisir un assistant
setup-choose-use = Utiliser { $harness }
setup-choose-restarting = Redémarrage d'ordin avec { $harness }…

# ---- Connexion --------------------------------------------------------------------------------------
setup-sign-in = Se connecter à { $harness }
setup-sign-in-note = Ouvre la page de connexion de { $harness } dans votre navigateur. C'est la seule connexion nécessaire pour l'instant.
setup-signing-in = En attente de votre connexion dans le navigateur…

# ---- Actions ----------------------------------------------------------------------------------------
setup-try-again = Réessayer
# Claude Code n'est pas sur cet ordinateur : la personne l'installe puis vérifie à nouveau (ScreensModule.md SM-FS-9).
setup-install-claude-code = Installer Claude Code
setup-check-again = Vérifier à nouveau

# ---- Noms des assistants ----------------------------------------------------------------------------
harness-claude-code = Claude Code
harness-copilot = GitHub Copilot

# ---- Résultats --------------------------------------------------------------------------------------
setup-no-profile-address = ordin ne peut pas accéder à vos paramètres partagés.
setup-profile-unreachable = Vos paramètres partagés sont inaccessibles pour le moment. ordin continue avec les derniers dont il dispose.
setup-harness-missing = Claude Code n'est pas encore sur cet ordinateur. Installez-le, puis choisissez Vérifier à nouveau.
setup-harness-untested = Cette version de Claude Code n'a pas encore été vérifiée avec ordin. Installez une version vérifiée, puis réessayez.
setup-harness-missing-copilot = GitHub Copilot n'est pas encore sur cet ordinateur. Installez-le, puis choisissez Vérifier à nouveau.
setup-harness-untested-copilot = Cette version de GitHub Copilot n'a pas encore été vérifiée avec ordin. Installez une version vérifiée, puis réessayez.
setup-harness-check-failed = Claude Code n'a pas pu être vérifié.
setup-no-harness-access = Vous n'avez pas encore accès à Claude.
setup-sign-in-timeout = La connexion n'a pas été terminée à temps.
setup-sign-in-on-server = Connectez-vous sur l'ordinateur où ce serveur fonctionne.
setup-no-ready-harness = ordin a besoin de Claude Code, connecté, avant de pouvoir démarrer.
setup-catalogue-failed = La bibliothèque d'agents partagée est inaccessible pour le moment.
setup-agent-folder-failed = Les dossiers de vos agents n'ont pas pu être préparés.
setup-program-refused = Cet ordinateur a bloqué un programme dont ordin a besoin. Vérifiez les paramètres de sécurité de l'ordinateur, puis réessayez.
setup-program-damaged = Un programme dont ordin a besoin est endommagé.
setup-program-failed = Un programme dont ordin a besoin n'a pas pu être configuré.
setup-craft-app-failed = L'une des applications partagées n'a pas pu être configurée.
# Résultat de la seconde installation (ScreensModule.md SM-UP-9, SM-FS-8).
setup-second-install = ordin est aussi installé dans { $folder }. Supprimez une copie, car les mises à jour n'atteignent que la copie installée pour vous.
# Réponses de setup.choose_harness (ScreensModule.md SM-FS-11, SM-FS-12).
setup-no-choice-pending = Cette question a déjà reçu une réponse.
setup-harness-not-offered = Cet assistant n'est plus disponible. Choisissez à nouveau.
setup-choice-not-saved = ordin n'a pas pu enregistrer votre choix. Réessayez.
