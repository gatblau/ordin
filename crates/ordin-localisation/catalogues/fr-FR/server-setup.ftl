# Les commandes `ordin-server setup` du profil d'équipe (OrdinServer.md SRV-TS-2), affichées dans un terminal.
server-setup-profile-team = Cette installation est maintenant destinée aux équipes. Indiquez ensuite l'adresse à laquelle les ordinateurs se connectent : `ordin-server setup listen`
server-setup-listening = Les ordinateurs se connectent à { $address }, port { $port }.
server-setup-listening-off = Les ordinateurs ne peuvent plus se connecter.
server-setup-team-created = L'équipe « { $team } » est créée. Invitez son premier propriétaire : `ordin-server setup team invite`
server-setup-team-none = Il n'y a pas encore d'équipe.
server-setup-member = { $computer } : { $role }
server-setup-role-owner = propriétaire
server-setup-role-member = membre
server-setup-role-reader = lecteur
server-setup-invite = Collez cette ligne dans Ordin sur l'ordinateur qui rejoint « { $team } ». Elle fonctionne une fois, jusqu'à { $until }.
server-setup-role-set = { $computer } dans « { $team } » est maintenant : { $role }
server-setup-member-removed = { $computer } ne fait plus partie de « { $team } ».
server-setup-function-on = Activé pour toutes les équipes : { $function }
server-setup-function-off = Désactivé pour toutes les équipes : { $function }
server-setup-backup-done = Sauvegarde écrite : { $file }
server-setup-restore-done = Les équipes sont de nouveau comme dans { $file }. Redémarrez `ordin-server` ; chaque ordinateur se remet à jour tout seul.
