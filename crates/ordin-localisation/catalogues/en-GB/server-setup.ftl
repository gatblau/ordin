# The `ordin-server setup` commands of the team profile (OrdinServer.md SRV-TS-2), printed in a terminal.
server-setup-profile-team = This installation is now for teams. Next, set the address desktops reach it at: `ordin-server setup listen`
server-setup-listening = Desktops connect to { $address }, port { $port }.
server-setup-listening-off = Desktops can no longer connect.
server-setup-team-created = Created the team “{ $team }”. Invite its first owner: `ordin-server setup team invite`
server-setup-team-none = There are no teams yet.
server-setup-member = { $computer }: { $role }
server-setup-role-owner = owner
server-setup-role-member = member
server-setup-role-reader = reader
server-setup-invite = Paste this line into Ordin on the computer that joins “{ $team }”. It works once, until { $until }.
server-setup-role-set = { $computer } in “{ $team }” is now: { $role }
server-setup-member-removed = { $computer } is no longer in “{ $team }”.
server-setup-function-on = Switched on for every team: { $function }
server-setup-function-off = Switched off for every team: { $function }
server-setup-backup-done = Backup written: { $file }
server-setup-restore-done = The teams are back as they were in { $file }. Start `ordin-server` again; every desktop catches up by itself.
