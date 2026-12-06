# Approval-card wording. Every identifier beginning `approval-` is safety wording (ADR-109).
approval-card-send-button = Envoyer
approval-card-discard-button = Ne pas envoyer
approval-card-title = Approuver « { $action } » ?
approval-card-who-acts = { $actor } effectuera cette action dès que vous l'aurez approuvée.

# Card words for a Rules Engine proposal and a crew step (OrdinDesktop.md DSK-REC-1, DSK-REC-2, DSK-REC-4).
approval-rules-not-stated = Non indiqué
approval-rules-verb-run = Exécuter
approval-rules-verb-allow = Autoriser
approval-rules-verb-finish = Terminer quand même
approval-rules-where-this-computer = Cet ordinateur
approval-rules-where-this-run = Cette exécution
approval-rules-where-rule = Règle { $rule }
approval-rules-shell-question = Exécuter cette commande dans { $runs_in } ?
approval-rules-shell-changes = La commande peut lire et modifier des fichiers dans { $runs_in }.
approval-rules-external-question = Autoriser l'agent à utiliser { $tool } pour atteindre { $destination } ?
approval-rules-external-changes = Des informations quittent cet ordinateur vers { $destination }.
approval-rules-package-question = Autoriser l'agent à utiliser { $tool } depuis { $server } ?
approval-rules-package-changes = Un outil du paquet de l'agent s'exécute avec ce que { $server } peut atteindre.
approval-rules-listed-question = Autoriser l'agent à utiliser { $tool } ?
approval-rules-listed-changes = Vos paramètres partagés demandent que vous approuviez chaque utilisation de { $tool }.
approval-rules-argument-question = Autoriser l'agent à utiliser { $tool } comme il l'a demandé ?
approval-rules-argument-changes = La règle { $rule } suspend cet appel jusqu'à ce que vous le vérifiiez.
approval-rules-policy-question = Laisser l'agent faire « { $verb } » avec { $tool } ?
approval-rules-policy-changes = Les paramètres de cet agent exigent votre approbation avant qu'il fasse « { $verb } ».
approval-rules-gates-question = Terminer sans les contrôles qui n'ont pas réussi ?
approval-rules-gates-changes = L'exécution se termine alors que ces contrôles n'ont pas réussi : { $gates }.
approval-crew-step-question = Poursuivre « { $step } » ?
approval-crew-verb-carry-on = Poursuivre
approval-crew-where = Équipe : { $purpose }
approval-crew-step-changes = L'équipe attend ici jusqu'à ce que vous choisissiez.
