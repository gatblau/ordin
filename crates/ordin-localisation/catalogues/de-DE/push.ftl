# Genehmigungskarte des Push-Dienstes und Kopfzeile der Kopie (PushService.md Internal Logic A.6 und E.2).
# Ein Ursprung genannt: die Karte fragt nach diesem Ort.
push-card-question-one = { $count ->
    [one] { $count } Änderung an { $origin } zurücksenden?
   *[other] { $count } Änderungen an { $origin } zurücksenden?
}
# Mehrere Ursprünge: die Frage nennt sie nicht.
push-card-question-many = { $count ->
    [one] { $count } Änderung an den Ort zurücksenden, von dem sie stammt?
   *[other] { $count } Änderungen an die Orte zurücksenden, von denen sie stammen?
}
push-card-verb = Zurücksenden
# $has_branch ist "yes", wenn die Kopie einem Branch folgt, sonst "no".
push-copy-header = { $has_branch ->
    [yes] Veröffentlichte Kopie von { $name }, aus { $from }, Branch { $branch }. Zuletzt aktualisiert { DATETIME($at, style: "datetime") }. Änderungen bitte im Original vornehmen.
   *[no] Veröffentlichte Kopie von { $name }, aus { $from }. Zuletzt aktualisiert { DATETIME($at, style: "datetime") }. Änderungen bitte im Original vornehmen.
}
push-copy-audience-unknown = { $place }: alle, die sie öffnen können
