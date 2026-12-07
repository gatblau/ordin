run-progress-documents-read = { $count ->
    [one] Ein Dokument gelesen
   *[other] { NUMBER($count) } Dokumente gelesen
}
run-progress-finished-at = Abgeschlossen am { DATETIME($at, style: "date") }.
run-progress-amount = Die Gesamtsumme beträgt { NUMBER($amount) }.
    .title = Gesamtbetrag
