# The Push Service's approval card and copy header (PushService.md Internal Logic A.6 and E.2).
# One origin named: the card asks about that place.
push-card-question-one = { $count ->
    [one] Renvoyer { $count } modification vers { $origin } ?
   *[other] Renvoyer { $count } modifications vers { $origin } ?
}
# Several origins: the card does not name them in the question.
push-card-question-many = { $count ->
    [one] Renvoyer { $count } modification à son emplacement d'origine ?
   *[other] Renvoyer { $count } modifications à leur emplacement d'origine ?
}
push-card-verb = Renvoyer
# $has_branch is "yes" when the copy follows a branch, otherwise "no".
push-copy-header = { $has_branch ->
    [yes] Copie publiée de { $name }, depuis { $from }, branche { $branch }. Dernière mise à jour le { DATETIME($at, style: "datetime") }. Apportez vos modifications dans l'original.
   *[no] Copie publiée de { $name }, depuis { $from }. Dernière mise à jour le { DATETIME($at, style: "datetime") }. Apportez vos modifications dans l'original.
}
push-copy-audience-unknown = { $place } : toute personne pouvant l'ouvrir
