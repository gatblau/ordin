# The Push Service's approval card and copy header (PushService.md Internal Logic A.6 and E.2).
# One origin named: the card asks about that place.
push-card-question-one = { $count ->
    [one] ¿Enviar { $count } cambio de vuelta a { $origin }?
   *[other] ¿Enviar { $count } cambios de vuelta a { $origin }?
}
# Several origins: the card does not name them in the question.
push-card-question-many = { $count ->
    [one] ¿Enviar { $count } cambio de vuelta a donde estaba?
   *[other] ¿Enviar { $count } cambios de vuelta a donde estaban?
}
push-card-verb = Enviar de vuelta
# $has_branch is "yes" when the copy follows a branch, otherwise "no".
push-copy-header = { $has_branch ->
    [yes] Copia publicada de { $name }, desde { $from }, rama { $branch }. Última actualización: { DATETIME($at, style: "datetime") }. Haz los cambios en el original.
   *[no] Copia publicada de { $name }, desde { $from }. Última actualización: { DATETIME($at, style: "datetime") }. Haz los cambios en el original.
}
push-copy-audience-unknown = { $place }: todo el que pueda abrirlo
