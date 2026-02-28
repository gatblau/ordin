run-progress-documents-read = { $count ->
    [one] Un documento leído
   *[other] { NUMBER($count) } documentos leídos
}
run-progress-finished-at = Terminado el { DATETIME($at, style: "date") }.
run-progress-amount = El total es { NUMBER($amount) }.
    .title = Importe total
