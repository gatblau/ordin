run-progress-documents-read = { $count ->
    [one] Un document lu
   *[other] { NUMBER($count) } documents lus
}
run-progress-finished-at = Terminé le { DATETIME($at, style: "date") }.
run-progress-amount = Le total est de { NUMBER($amount) }.
    .title = Montant total
