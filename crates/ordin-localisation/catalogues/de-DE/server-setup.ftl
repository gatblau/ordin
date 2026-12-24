# Die Befehle `ordin-server setup` des Team-Profils (OrdinServer.md SRV-TS-2), im Terminal ausgegeben.
server-setup-profile-team = Diese Installation ist jetzt für Teams. Legen Sie als Nächstes die Adresse fest, unter der Desktops sie erreichen: `ordin-server setup listen`
server-setup-listening = Desktops verbinden sich mit { $address }, Port { $port }.
server-setup-listening-off = Desktops können sich nicht mehr verbinden.
server-setup-team-created = Das Team „{ $team }“ wurde erstellt. Laden Sie den ersten Besitzer ein: `ordin-server setup team invite`
server-setup-team-none = Es gibt noch keine Teams.
server-setup-member = { $computer }: { $role }
server-setup-role-owner = Besitzer
server-setup-role-member = Mitglied
server-setup-role-reader = Leser
server-setup-invite = Fügen Sie diese Zeile in Ordin auf dem Computer ein, der „{ $team }“ beitritt. Sie funktioniert einmal, bis { $until }.
server-setup-role-set = { $computer } in „{ $team }“ ist jetzt: { $role }
server-setup-member-removed = { $computer } gehört nicht mehr zu „{ $team }“.
server-setup-function-on = Für alle Teams eingeschaltet: { $function }
server-setup-function-off = Für alle Teams ausgeschaltet: { $function }
server-setup-backup-done = Sicherung geschrieben: { $file }
server-setup-restore-done = Die Teams sind wieder auf dem Stand von { $file }. Starten Sie `ordin-server` erneut; jeder Desktop holt den Rest selbst nach.
