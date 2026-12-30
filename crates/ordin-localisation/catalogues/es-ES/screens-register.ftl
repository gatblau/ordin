## Las pantallas del registro de arquitectura (ScreensModule.md SM-RG-1 a SM-RG-15). Solo las dibuja una compilación
## con el interruptor `register`.

tree-architecture = Arquitectura
tree-architecture-show = Mostrar las vistas de arquitectura
tree-architecture-hide = Ocultar las vistas de arquitectura
register-heading = Arquitectura
register-tier-local = Tu borrador
register-tier-shared = Compartido, a fecha de { $when }
register-tier-shared-never = Compartido, todavía no publicado
register-moment = { $day }, { $time }
register-tier-switch = Mostrar
register-publish = Publicar
register-publish-open = Publicar…
register-publish-count = { $count ->
    [one] Publicar 1 cambio
   *[other] Publicar { $count } cambios
}
register-menu = Más acciones
register-choose-one = Elegir un registro…
register-finish-first = Guarda o cancela primero lo que está abierto aquí.
register-pull = Traer los cambios de tu equipo

## Element list and card
register-list = Elementos
register-filter = Filtrar por nombre
register-col-name = Nombre
register-col-type = Tipo
register-col-status = Estado
register-col-state = Borrador
register-sort = Ordenar por { $column }
register-empty = Todavía no hay nada aquí.
register-more = Mostrar más
register-state-new = Nuevo
register-state-clean = Publicado
register-state-edited = Modificado
register-state-deleted = Eliminado
register-state-conflicting = Necesita una elección
register-card = Elemento
register-card-menu = Acciones del elemento
register-show-dependencies = Mostrar dependencias
register-card-fields = Detalles
register-card-extra = Campos extra
register-card-lifecycle = Ciclo de vida
register-card-relations = Vínculos
register-card-links = Registros vinculados
register-card-provenance = Origen: { $source }
register-source-local = tú
register-source-shared = el equipo
register-source-connector = { $name }

## Core types
register-type-application = Aplicación
register-type-it-component = Componente tecnológico
register-type-business-capability = Capacidad de negocio
register-type-process = Proceso
register-type-organisation = Organización
register-type-data-object = Datos
register-type-interface = Interfaz
register-type-provider = Proveedor
register-type-technical-stack = Pila tecnológica
register-type-initiative = Iniciativa
register-type-objective = Objetivo
register-type-platform = Plataforma

## Values
register-status-active = Activo
register-status-archived = Archivado
register-phase-plan = Planificación
register-phase-phase-in = Incorporación
register-phase-active = Activo
register-phase-phase-out = Retirada progresiva
register-phase-end-of-life = Fin de vida
register-criticality-none = Sin criticidad
register-criticality-low = Baja
register-criticality-medium = Media
register-criticality-high = Alta
register-criticality-mission-critical = Crítica para el negocio
register-ring-adopt = Adoptar
register-ring-trial = Probar
register-ring-assess = Evaluar
register-ring-hold = Aparcar
register-quadrant-none = Sin cuadrante
register-quadrant-techniques = Técnicas
register-quadrant-tools = Herramientas
register-quadrant-platforms = Plataformas
register-quadrant-languages-and-frameworks = Lenguajes y frameworks
register-maturity-l0 = L0 Ausente
register-maturity-l1 = L1 Inicial
register-maturity-l2 = L2 Repetible
register-maturity-l3 = L3 Definido
register-maturity-l4 = L4 Gestionado
register-maturity-l5 = L5 Optimizado

register-fit-poor = Malo
register-fit-insufficient = Insuficiente
register-fit-adequate = Adecuado
register-fit-excellent = Excelente

## Names of the fields
register-field-description = Descripción
register-field-status = Estado
register-field-subtype = Subtipo
register-field-owner-note = Responsable
register-field-criticality = Criticidad
register-field-radar-ring = Anillo del radar
register-field-radar-quadrant = Cuadrante del radar
register-field-radar-note = Nota del radar
register-field-maturity-current = Madurez actual
register-field-maturity-target = Madurez objetivo
register-field-maturity-assessed-on = Madurez evaluada el
register-field-maturity-note = Nota de madurez
register-field-business-fit = Ajuste al negocio
register-field-technical-fit = Ajuste técnico
register-field-fit-assessed-on = Ajuste evaluado el
register-field-fit-note = Nota de ajuste
register-field-start = Inicio
register-field-end = Fin

## Relation graph and matrix
register-graph = Vínculos alrededor de { $name }
register-hops = Pasos
register-kind = Tipo de vínculo
register-kind-all = Todos los tipos
register-matrix = { $rows } por { $columns }
register-matrix-rows = Filas
register-matrix-columns = Columnas
register-matrix-relations = Relaciones
register-matrix-cell-shows = La celda muestra
register-matrix-relation = Relación
register-matrix-no-value = Sin valor
register-matrix-not-related = Sin relación
register-matrix-first-rows = Se muestran las primeras 200 filas y 200 columnas
register-matrix-first-cells = Se muestran las primeras 2.000 celdas
register-relation-supports = Da soporte a
register-relation-uses = Usa
register-relation-provided-by = Proporcionada por
register-relation-consumed-by = Consumida por
register-relation-owns = Posee
register-relation-changes = Modifica
register-relation-contributes-to = Contribuye a
register-relation-replaces = Sustituye a
register-relation-depends-on = Depende de
register-relation-provides = Proporciona
register-relation-groups = Agrupa
register-relation-accesses = Accede a
register-relation-creates = Crea
register-relation-carries = Transporta
register-relation-improves = Mejora
register-relation-waits-for = Espera a

## Landscape map
register-landscape = Mapa del panorama
register-colour-by = Color según
register-colour-criticality = Criticidad
register-colour-application-count = Número de aplicaciones
register-colour-it-component-count = Número de componentes tecnológicos
register-colour-maturity-gap = Brecha de madurez
register-not-assessed = Sin evaluar
register-class = De { $from } a { $to }

## Lifecycle timeline
register-timeline = Línea de tiempo del ciclo de vida

## Report figure
register-report = Informe
register-report-inventory = Inventario
register-report-completeness = Completitud
register-report-lifecycle-horizon = Próximos a terminar
register-report-duplication = Capacidades con más de una aplicación
register-figure-open = Mostrar los elementos detrás de { $label }

## Change set review
register-review = Cambios para publicar
register-review-message = Qué cambió
register-review-none = No hay cambios locales.
register-keep-mine = Quedarme con los míos
register-take-theirs = Tomar los de otros
register-take-deletion = Quitarlo también aquí
register-edit = Editar
register-refused = { $count ->
    [one] Tu equipo cambió 1 elemento desde la última vez que lo trajiste. No se publicó nada.
   *[other] Tu equipo cambió { $count } elementos desde la última vez que los trajiste. No se publicó nada.
}
register-refused-problems = No se publicó nada a causa de estos elementos:
register-replaces-unreadable = No se puede leer la copia compartida. La tuya ocupa su lugar.

## Technology radar
register-radar = Radar tecnológico
register-as-of = A fecha de
register-compare-with = Comparar con
register-radar-none = { $count ->
    [one] 1 componente no tiene anillo
   *[other] { $count } componentes no tienen anillo
}
register-move-new = Nuevo
register-move-moved-in = Entrada
register-move-moved-out = Salida
register-move-unchanged = Sin cambios

## Roadmap
register-roadmap = Hoja de ruta
register-from = Desde
register-to = Hasta
register-show-objectives = Mostrar objetivos
register-no-objective = Sin objetivo
register-undated = Sin fechas
register-replaces = { $new } sustituye a { $old }

## Maturity assessment
register-maturity = Evaluación de madurez
register-target = Objetivo { $level }
register-gap = Brecha { $gap }
register-assessed = Evaluado el { $date }
register-average = Media por nivel
register-average-level = Nivel { $level }: puntuación { $current }, brecha { $gap }

## Application portfolio
register-portfolio = Cartera de aplicaciones
register-portfolio-invest = Invertir
register-portfolio-migrate = Migrar
register-portfolio-tolerate = Tolerar
register-portfolio-eliminate = Eliminar
register-portfolio-fit = { $fit }: { $level }
register-portfolio-truncated = Se muestran las primeras 2.000 aplicaciones

## Dependency map
register-dependencies = Dependencias de { $name }
register-steps = Pasos
register-downstream = Depende de
register-upstream = Del que dependen
register-distance = { $distance ->
    [one] 1 paso
   *[other] { $distance } pasos
}
register-spof = Punto único de fallo
register-nearest = Se muestran los 2.000 más cercanos

## Declare an extra field
register-declare-type = Para
register-declare-key = Nombre en el registro
register-declare-label = Etiqueta
register-declare-kind = Tipo de valor
register-declare-values = Opciones, una por línea
register-kind-string = Texto
register-kind-enum = Opción
register-kind-number = Número
register-kind-date = Fecha
register-kind-boolean = Sí o no

## Agent access (SM-RG-4)
register-access = Arquitectura
register-access-none = Sin acceso
register-access-read = Leer
register-access-read-and-edit = Leer y editar mi borrador
register-access-read-edit-and-ask-to-publish = Leer, editar y pedir publicar
register-report-landscape = Panorama
register-report-changes = Cambios a lo largo del tiempo
register-report-radar = Radar tecnológico
register-report-roadmap = Hoja de ruta
register-report-maturity-gap = Brechas de madurez
register-report-dependency-impact = Dependencias
register-report-portfolio = Cartera de aplicaciones
register-report-matrix = Matriz

## Connecting to a team, news and choices
register-newer = Tu equipo ha publicado cambios.
register-newer-get = Traerlos
register-confirming = Ordin está comprobando si tus últimos cambios han llegado.
register-conflicts = { $count ->
    [one] 1 elemento necesita una decisión.
   *[other] { $count } elementos necesitan una decisión.
}
register-conflicts-open = Elegir qué conservar
register-state-links = Enlaces cambiados
register-connect-choose = Tus equipos
register-connect-team = { $team } en { $server }
register-connect-none = Ninguno de tus servidores de equipo ofrece todavía un registro compartido.
register-connect-other = Todo tu borrador pasa a ser los cambios que publicarás para este equipo.
register-connect-save = Conectar
register-declaration-conflict = Alguien declaró un campo extra de forma distinta a la tuya. Declara el campo de nuevo para resolverlo.
register-conflict-deleted = Alguien eliminó este elemento, o tú eliminaste uno que otros cambiaron
register-conflict-link = Enlace «{ $kind }»: { $field }
register-conflict-mine = El tuyo: { $value }
register-conflict-theirs = El de otros: { $value }
register-conflict-use = Usar esto

## Adding and changing (SM-RG-13)
register-add-element = Añadir un elemento…
register-edit-element = Editar…
register-add-relation = Añadir una relación…
register-delete-element = Eliminar…
register-card-close = Cerrar el elemento
register-add-title = Añadir un elemento
register-edit-title = Editar { $name }
register-form-save = Guardar
register-form-cancel = Cancelar
register-form-basics = Datos básicos
register-form-parent = Forma parte de
register-form-top-level = Ninguno: está en el nivel superior
register-form-model-hint = Una capacidad en el nivel superior, con otras que forman parte de ella, es un modelo de capacidades.
register-form-tags = Etiquetas, separadas por comas
register-form-lifecycle = Ciclo de vida
register-form-none = Ninguno
register-form-yes = Sí
register-form-no = No
register-form-choose = Elegir…
register-relation-kind = Relación
register-relation-other = Otro elemento
register-relation-out = { $name } – { $kind } – { $type }
register-relation-in = { $type } – { $kind } – { $name }
register-relation-remove = Quitar la relación con { $name }
register-delete-ask = ¿Eliminar { $name }?
register-delete-links = { $count ->
    [0] No tiene relaciones.
    [one] También se elimina su 1 relación.
   *[other] También se eliminan sus { $count } relaciones.
}
register-delete-confirm = Eliminar

## Views with nothing to draw yet (SM-RG-12)
register-empty-how = Para añadir uno, elige Añadir un elemento… en el menú ⋯ de Arquitectura, o pídele a Ordin que lo haga.
register-inventory-empty = Aún no hay nada aquí. Cada tipo de elemento aparece aquí con su número.
register-landscape-empty = Aún no hay capacidades de negocio. Cada una aparece aquí como un recuadro que contiene las aplicaciones que la respaldan.
register-portfolio-empty = Ninguna aplicación tiene todavía ajuste al negocio y ajuste técnico. Cada una que los tenga aparece aquí en su cuadrante.
register-matrix-empty = Uno de los dos tipos aún no tiene elementos, así que no hay nada que comparar.
register-radar-empty = Ninguna tecnología tiene todavía un anillo del radar aquí. Asigna a un componente tecnológico un anillo y un cuadrante, y aparecerá aquí, use o no una aplicación.
register-roadmap-empty = No hay iniciativas en estas fechas. Una iniciativa con inicio y fin aparece aquí como una barra.
register-maturity-empty = Ninguna capacidad tiene todavía una puntuación de madurez. Cada una con puntuación aparece aquí con su objetivo y su diferencia.
register-maturity-how = Para puntuar una, elígela abajo y luego Editar… en su elemento.
register-dependencies-empty = Aún no hay dependencias. Las aplicaciones y tecnologías que dependen unas de otras aparecen aquí, unidas por líneas.
register-dependencies-none = Nada depende de este elemento, y él no depende de nada.
register-dependencies-how = Para añadir una dependencia, abre el elemento y elige Añadir una relación… en su menú ⋯.
register-overlap-empty = Aún no hay nada que comparar. Este mapa necesita capacidades, las aplicaciones que las respaldan y la tecnología que usan esas aplicaciones.
register-overlap-how = Para añadir estos vínculos, abre el elemento y elige Añadir una relación… en su menú ⋯.
register-overlap-applications-empty = Todavía no hay nada que comparar. Este mapa necesita capacidades y las aplicaciones que las respaldan.

## Inventory, landscape map and matrix
register-group-business = Negocio
register-group-applications = Aplicaciones y datos
register-group-technology = Tecnología
register-figure-count = { $label }: { $count }. Mostrarlos
register-archived-count = { $count } archivados
register-inventory-unused = Ninguno todavía: { $types }
register-landscape-applications = Aplicaciones que respaldan { $name }
register-count-applications = { $count ->
    [1] 1 aplicación
   *[other] { $count } aplicaciones
}
register-count-components = { $count ->
    [1] 1 componente
   *[other] { $count } componentes
}
register-landscape-no-applications = Ninguna aplicación
register-and-more = y { $count } más
register-matrix-all = Todos

## Capability models and technology families (SM-RG-14)
register-model = Modelo de capacidades
register-model-all = Todos
register-family = Familia tecnológica
register-family-all = Todas
register-family-hint = Para un radar por familia, añade una pila tecnológica, como Datos, y relaciona los componentes tecnológicos que agrupa.
register-radar-not-in-use = Sin uso todavía

## Roadmap and maturity
register-objectives-all = Todos
register-today = Hoy
register-maturity-assessed-count = capacidades evaluadas
register-maturity-mean = puntuación media
register-maturity-mean-gap = diferencia media

## Dependency map screen
register-dependency-map = Mapa de dependencias
register-start-from = Partir de
register-dependencies-read = Lo que depende de él está a la izquierda; aquello de lo que depende, a la derecha. Cada flecha apunta a lo que se utiliza.
register-dependencies-links = { $count ->
    [one] El 1 vínculo en palabras
   *[other] Los { $count } vínculos en palabras
}

## Overlap heat map
register-overlap = Mapa de calor de solapamientos
register-overlap-of = Mostrar
register-overlap-technologies = Tecnologías
register-overlap-applications = Aplicaciones
register-overlap-read = Cada número indica cuántas tecnologías distintas de una familia usan las aplicaciones detrás de una capacidad. Dos o más es un solapamiento.
register-overlap-read-applications = Cada número indica cuántas aplicaciones respaldan una capacidad. Dos o más es un solapamiento.
register-overlap-key = { $count ->
    [1] 1, sin solapamiento
    [4] 4 o más: solapamiento
   *[other] { $count }: solapamiento
}
register-overlap-no-family = Sin familia
register-overlap-cell = { $capability }, { $family }: { $count ->
    [one] 1 tecnología
   *[other] { $count } tecnologías
}
register-overlap-nothing = Ninguna
register-overlap-truncated = Se muestra la primera parte del mapa
register-report-technology-overlap = Solapamiento de tecnologías

## Target architectures (SM-RG-16, SM-RG-17)
register-targets = Arquitecturas objetivo
register-targets-all = Todas las arquitecturas objetivo
register-targets-empty = Una arquitectura objetivo describe cómo debe ser una parte de tu panorama en una fecha. Añade una para ver lo que aún queda por hacer.
register-targets-how = Para añadir una, elige el signo más en la parte superior de esta pantalla, o pídele a Ordin que la redacte.
register-target-one = Arquitectura objetivo
register-target-add = Añadir una arquitectura objetivo…
register-target-add-title = Añadir una arquitectura objetivo
register-target-date = Debe alcanzarse para
register-target-scope = Qué abarca
register-target-objectives = Objetivos a los que sirve
register-target-leads-to = Una etapa en el camino hacia
register-target-state = Estado de la arquitectura objetivo
register-target-state-draft = Borrador
register-target-state-agreed = Acordada
register-target-state-superseded = Sustituida
register-target-fixed = Esta arquitectura objetivo está acordada, así que lo que pide queda fijado. Vuelve a borrador para cambiar el resto.
register-target-agree = Marcar como acordada
register-target-redraft = Volver a borrador
register-target-supersede = Marcar como sustituida
register-target-stages = Etapas
register-target-done-of = { $done } de { $total } hechas
register-target-counts = { $done } hechas · { $planned } planificadas · { $open } sin planificar
register-target-timing = Problemas de calendario
register-timing-initiative-undated = { $other } está elegida para { $name }, pero no tiene fecha de inicio o de fin.
register-timing-initiative-late = { $other } está elegida para { $name }, pero termina después del { $date }.
register-timing-dependent-left = { $name } debe retirarse, pero { $other } todavía depende de ella.
register-timing-replacement-gap = { $name } termina antes de que { $other }, que la sustituye, esté en uso.
register-target-unassigned = Iniciativas que no sirven a ninguna arquitectura objetivo acordada
register-target-delete-lines = { $count ->
    [0] No tiene líneas.
    [one] Su 1 línea se elimina con ella.
   *[other] Sus { $count } líneas se eliminan con ella.
}
register-show-archived = Mostrar archivados
register-planning-archive = Archivar
register-planning-review-on = Revisar de nuevo el
register-review-on = Revisar el { $date }
register-review-due = Había que revisarlo el { $date }
register-planning-truncated = Mostrando las primeras 2.000 de cada lista
register-pick-none = Todavía no hay nada que elegir.

## The lines of a target (SM-RG-17)
register-lines-empty = Esta arquitectura objetivo aún no tiene líneas. Cada línea indica qué debe pasar con un elemento: mantenerlo, introducirlo, cambiarlo, sustituirlo o retirarlo.
register-lines-how = Para añadir una, elige Añadir una línea… en el menú ⋯ de la arquitectura objetivo.
register-line-add = Añadir una línea…
register-line-add-title = Añadir una línea
register-line-outcome = Qué debe pasar
register-outcome-keep = Mantener
register-outcome-introduce = Introducir
register-outcome-change = Cambiar
register-outcome-replace = Sustituir
register-outcome-retire = Retirar
register-line-about = De qué trata la línea
register-line-about-element = Un elemento de tu arquitectura
register-line-about-relation = Una relación entre dos elementos
register-line-about-proposed = Todavía no está en tu arquitectura
register-line-item = Elemento
register-line-replaced-by = Sustituido por
register-line-replacement = Sustituto
register-line-with = con { $name }
register-line-wanted = Madurez a alcanzar
register-line-note = Nota
register-line-no-draft = Ninguna arquitectura objetivo es un borrador, así que ninguna puede recibir una línea nueva. Añade una en la pantalla de arquitecturas objetivo.
register-line-met = Hecha
register-line-planned = Planificada
register-line-not-planned = Sin planificar
register-reason-no-dates = No hay fechas registradas
register-reason-gone = Ya no está en tu arquitectura
register-line-initiatives = Iniciativas
register-line-initiatives-title = Iniciativas para { $name }
register-line-initiatives-hint = La línea se considera planificada en cuanto eliges una iniciativa que la lleva a cabo.
register-line-suggested = Sugerido: ya cambia este elemento
register-line-suggestions = { $count ->
    [one] 1 sugerencia
   *[other] { $count } sugerencias
}
register-line-choose = Elegir iniciativas…
register-line-done = Marcar como hecha…
register-line-done-title = Marcar como hecha: { $name }
register-line-done-on = Hecha el
register-line-done-note = Qué se hizo
register-line-register = Añadir a tu arquitectura…
register-line-remove = Quitar la línea

## Roadmap of a target (SM-RG-19)
register-roadmap-outside = Fuera de estas fechas: { $names }
register-roadmap-target-empty = Ninguna iniciativa elegida para esta arquitectura objetivo cae en estas fechas.
register-roadmap-target-how = Elige iniciativas para sus líneas en la pantalla de arquitecturas objetivo, o amplía las fechas.

## Reference patterns (SM-RG-18)
register-patterns = Patrones de referencia
register-patterns-all = Todos los patrones
register-patterns-empty = Un patrón de referencia indica qué partes debe tener una aplicación de un tipo. Añade uno para ver qué aplicaciones se apartan de él.
register-patterns-how = Para añadir uno, elige el signo más en la parte superior de esta pantalla, o pídele a Ordin que lo redacte.
register-pattern-add = Añadir un patrón…
register-pattern-add-title = Añadir un patrón
register-pattern-roles = { $count ->
    [one] 1 rol
   *[other] { $count } roles
}
register-pattern-followers = { $count ->
    [0] Ninguna aplicación lo sigue
    [one] 1 aplicación lo sigue
   *[other] { $count } aplicaciones lo siguen
}
register-pattern-roles-heading = Roles
register-roles-empty = Añade un bloque por cada parte que necesita una aplicación de este tipo y luego conéctalos.
register-pattern-applications = Aplicaciones que lo siguen
register-pattern-no-applications = Ninguna aplicación sigue este patrón todavía.
register-pattern-archived = Este patrón está archivado, así que las aplicaciones no se comprueban contra él.
register-pattern-follow = Añadir una aplicación…
register-pattern-follow-title = Añadir una aplicación a { $name }
register-pattern-unfollow = Quitar de este patrón
register-pattern-delete-with = Sus roles, las aplicaciones que lo siguen y sus excepciones se eliminan con él. Las aplicaciones en sí se conservan.
register-role-add = Añadir un bloque…
register-role-add-title = Añadir un bloque
register-role-remove = Quitar el bloque
register-role-need = Necesario
register-role-required = Obligatorio
register-role-optional = Opcional
register-role-expects = Lo cubre
register-role-approved = Aprobado
register-role-family-hint = Otro miembro del mismo grupo cuenta como no aprobado. Sin grupo, cuenta como ausente.
register-role-met = Cumplido
register-role-not-approved = No aprobado
register-role-missing = Falta
register-role-not-used = No se usa
register-role-exception = Excepción hasta el { $date }
register-role-no-elements = Ningún elemento cubre este rol.
register-role-of = { $role } de { $pattern }
register-role-to-target = Añadir a una arquitectura objetivo…
register-exception-record = Registrar una excepción…
register-exception-remove = Quitar la excepción
register-exception-title = Excepción: { $role } para { $application }
register-exception-reason = Motivo
register-exception-ends = Aceptada hasta el

## A pattern as a picture (SM-RG-21, SM-RG-22)
register-pattern-picture = Imagen de { $name }
register-pattern-show-for = Mostrar para
register-pattern-show-itself = El patrón
register-block-kind = Tipo de bloque
register-block-application = La aplicación
register-block-application-inside = la aplicación
register-block-service = Servicio
register-block-screen = Pantalla
register-block-data-store = Almacén de datos
register-block-queue = Cola
register-block-gateway = Pasarela
register-block-sign-in = Inicio de sesión
register-block-outside = Sistema externo
register-block-apart = Aún sin conectar
register-block-connect = Conectar con…
register-block-move = Mover
register-block-moving = { $name } está en la columna { $column }, fila { $row }. Las teclas de flecha lo mueven, Intro lo deja ahí y Escape lo devuelve a su sitio.
register-block-remove-ask = ¿Quitar el bloque { $name }?
register-block-remove-with = Se quitará también: { $items }.
register-count-links = { $count ->
    [one] 1 conexión
   *[other] { $count } conexiones
}
register-count-exceptions = { $count ->
    [one] 1 excepción
   *[other] { $count } excepciones
}
register-link-calls = llama a
register-link-sends-events = envía eventos a
register-link-stores-in = guarda datos en
register-link-runs-on = se ejecuta en
register-link-words-calls = { $from } llama a { $to }
register-link-words-sends-events = { $from } envía eventos a { $to }
register-link-words-stores-in = { $from } guarda datos en { $to }
register-link-words-runs-on = { $from } se ejecuta en { $to }
register-link-labelled = { $words } ({ $label })
register-links-in-words = Conexiones en palabras
register-link-add-title = Conectar dos bloques
register-link-edit-title = Cambiar una conexión
register-link-from = Desde
register-link-to = Hasta
register-link-how = Cómo
register-link-label = Etiqueta
register-link-turn = Dar la vuelta
register-link-remove = Quitar la conexión
register-picture-tidy = Ordenar
register-picture-drag = Arrastra un bloque para moverlo. Arrastra desde el borde de un bloque hasta otro para conectarlos.
register-picture-legend = Qué significan las formas y las líneas
register-zoom-in = Acercar
register-zoom-out = Alejar
register-zoom-fit = Ajustar
register-enlarge = Ampliar
register-enlarge-close = Cerrar

## A target as a picture (SM-RG-23)
register-target-picture = Imagen de { $name }
register-target-show = Mostrar
register-target-show-today = Hoy
register-target-show-target = Objetivo
register-target-show-both = Ambos
register-target-show-context = Mostrar con qué se conectan
register-target-first = Se muestran los primeros 150 elementos
register-target-column-business = Negocio
register-target-column-applications = Aplicaciones
register-target-column-technology = Datos y tecnología
register-target-outcome-keep = Mantener
register-target-outcome-introduce = Nuevo
register-target-outcome-change = Cambiar
register-target-outcome-replace = Sustituido
register-target-outcome-retire = Retirado
register-target-outcome-done = { $outcome } · Hecho
register-target-new-replaces = Nuevo, sustituye a { $name }
register-target-context = No forma parte de este objetivo
register-target-link = { $from } → { $to }: { $kind }
register-target-taken-over = Heredado de { $name }
register-target-taken = Heredado de lo que sustituye
register-target-only-today = Solo hoy
register-target-only-target = Solo en el objetivo
register-in-words = En palabras

## The roadmap's order and frames (SM-RG-25)
register-roadmap-show-changes = Mostrar lo que cambia cada una
register-roadmap-changes = { $count ->
    [one] Cambia 1 elemento
   *[other] Cambia { $count } elementos
}
register-also-changed = También lo cambia { $names }
register-waits-for = Espera a { $name }
register-waits-clash = Empieza antes de que termine { $name }
register-waits-undated = Espera a { $name }, que no tiene fecha de fin
register-waits-outside = Espera a { $name }, fuera de estas fechas
register-initiative-waits = Espera a…
register-initiative-changes = Añadir lo que cambia…
register-relation-ends-before = Debe terminar antes que

## The history of a maturity score (SM-RG-26)
register-maturity-key-target = Objetivo
register-maturity-key-earlier = Puntuación anterior
register-maturity-up = Sube desde { $level } desde el { $date }
register-maturity-down = Baja desde { $level } desde el { $date }
register-maturity-first = Evaluada por primera vez el { $date }
register-maturity-history = Antes: { $scores }

## Settings › Architecture register (SM-RG-27)
register-settings-team = Tu equipo
register-settings-alone = Tu registro está solo en este ordenador.
register-settings-connected = Conectado a { $team } en { $server }.
register-settings-connected-away = Conectado a un equipo cuyo servidor no está disponible ahora.
register-settings-change = Cambiar de equipo…
register-settings-no-server = Conecta primero un servidor de equipo.
register-settings-open-servers = Abrir Servidores
register-settings-fields = Campos propios que puede tener cada elemento de ese tipo.
register-field-add = Añadir un campo…
register-field-add-title = Añadir un campo
register-field-values = Opciones
register-field-values-held = Opciones actuales: { $values }
register-field-values-more = Más opciones, una por línea
register-field-use = Uso
register-field-used = { $count ->
    [0] Sin usar
    [one] Lo usa 1 elemento
   *[other] Lo usan { $count } elementos
}
register-field-remove = Quitar…
register-field-remove-title = ¿Quitar el campo { $name }?
register-field-remove-body = Ningún elemento lo usa, así que nada más cambia.
register-field-remove-verb = Quitar el campo
register-form-extra-hint = Puedes añadir campos propios en Ajustes › Registros de arquitectura.

## Sharing with a team, without a server (SM-RG-63, SM-RG-67, SM-RG-68)
register-unread = { $count ->
    [one] No se pudo leer 1 elemento compartido.
   *[other] No se pudieron leer { $count } elementos compartidos.
}
register-unread-title = Elementos compartidos que no se pudieron leer
register-unread-why = Por qué
register-unread-back = Volver a Arquitectura
register-unread-hint = Se conserva su última versión correcta, si la hay. Para sustituir uno, cambia aquí el elemento y publícalo, o pregunta a la persona que cambió el archivo.
register-shared-here = Compartido en este espacio de trabajo
register-sharing = Compartir con tu equipo
register-sharing-alone = Este registro está solo en este ordenador.
register-sharing-place = Compartido en { $place }.
register-sharing-as-of = A fecha de { $when }.
register-sharing-never = Todavía no publicado.
register-sharing-read-only = Puedes leerlo, pero no cambiarlo.
register-sharing-change = Cambiar el lugar…
register-sharing-stop = Dejar de compartir…
register-sharing-stop-title = ¿Dejar de compartir { $name }?
register-sharing-stop-body = Se queda en este ordenador con todos sus elementos. El registro de tu equipo se queda como está.
register-sharing-stop-verb = Dejar de compartir
register-share = Compartir con tu equipo…
register-share-title = Compartir { $name } con tu equipo
register-team-share-title = Compartir esta arquitectura con tu equipo
register-team-share-what = Se guardará en { $place }, el repositorio de este espacio de trabajo de equipo, y al día con tu equipo como el resto del espacio de trabajo. Todos los que puedan abrir el repositorio podrán leerla.
register-team-share-verb = Compartir
register-only-here = Solo en este ordenador. Tu equipo no puede verla.
register-only-here-waits = Por ahora, solo en este ordenador. Ordin la está conectando con el repositorio de tu equipo.
register-on-its-way = { $count ->
    [one] 1 cambio va de camino a tu equipo.
   *[other] { $count } cambios van de camino a tu equipo.
}
register-held = { $count ->
    [one] 1 cambio no ha podido llegar a tu equipo.
   *[other] { $count } cambios no han podido llegar a tu equipo.
}
register-held-open = Ver cuáles
register-team-share-gets = Recibirás lo que hay ahí y tu equipo recibirá lo tuyo.
register-unseen = { $count ->
    [one] 1 cambio que tu equipo aún no puede ver.
   *[other] { $count } cambios que tu equipo aún no puede ver.
}
register-team-share-also = También se usa en { $workspaces }. Tu equipo verá todo lo que contiene, incluido lo que se añadió allí.
register-share-address = Dónde lo guarda tu equipo
register-share-address-hint = La dirección de un repositorio en GitHub o GitLab. Ordin guarda el registro en la carpeta architecture-register, en la raíz del repositorio. Un repositorio contiene un solo registro compartido, y todas las personas que puedan abrir el repositorio podrán leerlo.
register-share-known = Repositorios de los espacios de trabajo de tu equipo
register-share-look = Comprobar
register-share-working = Trayendo el registro. La primera vez puede tardar unos minutos.
register-share-empty = { $place } todavía no tiene ningún registro. El tuyo estará ahí cuando publiques.
register-share-holds = { $count ->
    [one] En este lugar está el registro { $name }, con 1 elemento.
   *[other] En este lugar está el registro { $name }, con { $count } elementos.
}
register-share-gets = { $count ->
    [0] Los recibirás.
    [one] Los recibirás. Tu elemento propio se queda, para que lo publiques.
   *[other] Los recibirás. Tus { $count } elementos propios se quedan, para que los publiques.
}
register-share-offer = Ofrecerlo a las personas que abran { $workspace }

## Export, import and delete (SM-RG-28)
register-export = Exportar…
register-export-title = Exportar tu arquitectura
register-export-name = { $register } { $date }
register-export-file = Nombre del archivo
register-export-hint = El archivo contiene todo tu registro en forma legible. Guárdalo como cualquier otro documento tuyo.
register-export-draft = Contiene tu borrador, no el registro compartido.
register-export-verb = Exportar
register-export-done = { $count ->
    [one] Se ha guardado 1 elemento en { $file }.
   *[other] Se han guardado { $count } elementos en { $file }.
}
register-import = Importar…
register-import-title = Importar un archivo de registro
register-import-made = El archivo se creó el { $date }.
register-import-counts = { $added } nuevos · { $changed } cambiados · { $same } iguales
register-import-update = { $count ->
    [one] Actualizar también el elemento cambiado
   *[other] Actualizar también los { $count } elementos cambiados
}
register-import-keeps = Una importación no elimina nada.
register-import-new = Nuevos
register-import-changed = Cambiados
register-import-refused = { $count ->
    [one] 1 elemento no se puede importar
   *[other] { $count } elementos no se pueden importar
}
register-import-verb = { $count ->
    [one] Importar 1 elemento
   *[other] Importar { $count } elementos
}
register-import-done = { $count ->
    [one] Se ha importado 1 elemento.
   *[other] Se han importado { $count } elementos.
}
register-import-show = Mostrar los cambios
register-delete-many = Eliminar…
register-delete-title = Eliminar de { $register }
register-delete-which = Qué eliminar
register-delete-scope-items = Elementos elegidos
register-delete-scope-kinds = Tipos completos
register-delete-scope-everything = Todo
register-delete-all-shown = Elegir todos los que se muestran
register-delete-counts = Elimina { $items }
register-delete-count-elements = { $count ->
    [one] 1 elemento
   *[other] { $count } elementos
}
register-delete-count-relations = { $count ->
    [one] 1 relación
   *[other] { $count } relaciones
}
register-delete-count-planning = { $count ->
    [one] 1 parte de arquitecturas objetivo y patrones
   *[other] { $count } partes de arquitecturas objetivo y patrones
}
register-delete-count-fields = { $count ->
    [one] 1 campo extra
   *[other] { $count } campos extra
}
register-delete-nothing = No hay nada que eliminar.
register-delete-choose = Todavía no se ha elegido nada.
register-delete-too-many = Elige como máximo 2000 elementos a la vez, o elige tipos completos.
register-delete-export = Exportar antes…
register-delete-team = El registro de tu equipo no cambia hasta que publiques.
register-delete-team-in-step = También se elimina para tu equipo.
register-delete-stale = El registro ha cambiado mientras tanto. Estos son los nuevos números.
register-delete-verb = { $count ->
    [one] Eliminar 1 elemento
   *[other] Eliminar { $count } elementos
}
register-delete-ask-many = { $count ->
    [one] ¿Eliminar 1 elemento de { $register }?
   *[other] ¿Eliminar { $count } elementos de { $register }?
}
register-delete-type = Para eliminarlo todo, escribe { $count }
register-delete-done = { $count ->
    [one] Se ha eliminado 1 elemento.
   *[other] Se han eliminado { $count } elementos.
}
register-publish-part = Publica { $part } de { $total } cambios. Publica de nuevo para el resto.

## The register as a PDF (SM-RG-29)
register-save-pdf = Guardar como PDF…
register-save-report = Guardar el informe de arquitectura como PDF…
register-pdf-saving = Guardando el PDF…
register-pdf-saved = Guardado en { $file }.
register-save-png = Guardar como PNG…
register-save-drawio = Guardar para draw.io…
register-picture-too-large = Esta imagen es demasiado grande para guardarla como PNG. Guárdala para draw.io o como PDF.
register-pdf-nothing = Todavía no hay nada que guardar aquí.
register-doc-applications = Aplicaciones
register-doc-technology = Tecnología
register-doc-group = Grupo
register-doc-number = Número
register-doc-place = Dirección y distancia
register-doc-landscape-says = Cada caja es una capacidad, con las aplicaciones que la sostienen. Una caja dentro de otra forma parte de ella.
register-doc-radar-says = Cada número es un componente tecnológico, nombrado en la tabla de abajo. Los anillos van de adoptar, en el centro, a aparcar, en el borde.
register-doc-portfolio-says = Cada marca es una aplicación, con su número de la tabla de abajo. Su forma indica la criticidad.
register-doc-overlap-says = Cada casilla contiene su número. El color indica si es 1, de 2 a 3, o 4 o más. La tabla de abajo tiene los mismos números.
register-doc-roadmap-says = Cada marco es una iniciativa con lo que cambia. Una flecha va de una iniciativa a otra que la espera.
register-doc-maturity-says = La barra es la puntuación actual, la marca doble es el objetivo y la marca hueca es una puntuación anterior.
register-doc-picture-says = Los bloques y las conexiones de la imagen se enumeran con palabras debajo de ella.

## Targets and patterns among the changes to publish (SM-RG-20)
register-change-target = Arquitectura objetivo: { $name }
register-change-target-line = Línea de la arquitectura objetivo: { $outcome } { $name }
register-change-pattern = Patrón: { $name }
register-change-pattern-role = Rol del patrón: { $name }
register-change-pattern-following = Sigue un patrón: { $application } sigue { $pattern }
register-change-pattern-exception = Excepción de patrón: { $role } para { $application }
register-change-pattern-link = Conexión: { $from } a { $to }
register-change-principle = Principio: { $name }
register-change-principle-assessment = Evaluación de principio: { $element }, { $principle }
register-change-principle-exception = Excepción de principio: { $element }, { $principle }

## The register file and the PDF (DSK-RG-4, DSK-RG-5)
register-import-pick = Elige un archivo de registro
register-import-filter = Archivos de registro
register-pdf-part = { $part } de { $parts }

## DSK-RG-7
register-first-name = Mi arquitectura

## Named registers (SM-RG-31 to SM-RG-33, SM-RG-37)
register-also-in = También se usa en { $workspaces }
register-used-in = Se usa en { $workspaces }
register-unused = No se usa en ningún espacio de trabajo
register-workspaces-away = { $count ->
    [one] 1 espacio de trabajo archivado o en la papelera
   *[other] { $count } espacios de trabajo archivados o en la papelera
}
register-elements = { $count ->
    [one] 1 elemento
   *[other] { $count } elementos
}
register-first-question = ¿Qué registro usa este espacio de trabajo?
register-first-hint = Todo lo que añadas o cambies aquí va al registro que elijas. Puedes cambiarlo más adelante.
register-first-new = Un registro nuevo
register-first-use = Usar este registro
register-registers = Cambiar de registro…
register-registers-title = Cambiar de registro
register-registers-moves = Los cambios hechos en este espacio de trabajo irán a { $name }. Los agentes de aquí conservan su nivel de acceso, para ese registro.
register-registers-hint = Elige un registro para ver su equipo y sus campos adicionales.
register-registers-empty = Aún no tienes ningún registro. Uno nuevo está vacío y cualquier espacio de trabajo puede usarlo.
register-registers-elements = Elementos
register-registers-workspaces = Espacios de trabajo
register-new = Nuevo registro…
register-new-title = Nuevo registro
register-rename = Cambiar nombre…
register-rename-title = Cambiar el nombre de { $name }
register-team-taken = Lo usa { $name }
register-delete-register-title = Eliminar { $name }
register-delete-register-verb = Eliminar este registro
register-delete-register-unpublished = { $count ->
    [one] 1 cambio no está publicado.
   *[other] { $count } cambios no están publicados.
}
register-delete-register-team = El registro de tu equipo se queda como está.
register-delete-register-type = Para eliminarlo, escribe { $name }

## Copying from another register, and which register a page is for (SM-RG-50 to SM-RG-53)
register-copy = Copiar de otro registro…
register-copy-title = Copiar en { $register }
register-copy-verb = Copiar
register-copy-from = De
register-copy-choose = Elige un registro
register-copy-chosen = { $count ->
    [0] Aún no hay nada elegido.
    [one] 1 elegido. Será un elemento nuevo en { $register }, aunque ya tenga uno con el mismo nombre. Los cambios posteriores en uno no llegan al otro.
   *[other] { $count } elegidos. Serán elementos nuevos en { $register }, aunque ya tenga uno con el mismo nombre. Los cambios posteriores en uno no llegan al otro.
}
register-copy-most = Como máximo 100 a la vez
register-copy-no-patterns = Este registro no tiene patrones de referencia.
register-copy-no-principles = Este registro no tiene principios de arquitectura.
register-copy-no-elements = Este registro no tiene elementos.
register-copied = { $count ->
    [one] Se ha copiado 1 elemento en { $register }.
   *[other] Se han copiado { $count } elementos en { $register }.
}
register-left-out = Se ha dejado fuera porque pertenece a { $register }:
register-left-field = { $on }: el campo adicional { $name }
register-left-approved = { $on }: el elemento aprobado { $name }
register-left-family = { $on }: la familia { $name }
register-left-parent = { $on }: el elemento superior { $name }
register-left-objective = { $on }: el objetivo { $name }
register-left-pattern = { $on }: el patrón de referencia { $name }
register-left-initiative = { $on }: la iniciativa { $name }
register-left-clash = { $on }: el conflicto con { $name }
register-left-assessments = { $count ->
    [one] { $on }: 1 evaluación
   *[other] { $on }: { $count } evaluaciones
}
register-left-exceptions = { $count ->
    [one] { $on }: 1 excepción
   *[other] { $on }: { $count } excepciones
}
register-import-from = Del registro { $register }
register-import-into = En { $register }
register-pdf-title = { $view } · { $register }
register-access-for = Para la arquitectura de este espacio de trabajo.

## Architecture principles (SM-RG-38 to SM-RG-41)
register-principles = Principios de arquitectura
register-principles-about = Reglas sobre cómo se construye y se cambia tu arquitectura. Lo que Ordin decide por ti en este espacio de trabajo se define en Principios…, en el menú del espacio de trabajo.
register-principles-all = Todos los principios
register-principles-empty = Un principio de arquitectura es una regla que tus sistemas deben seguir.
register-principles-how = Añade uno para ver cuáles la siguen.
register-principles-many = Tienes { $count } principios acordados. Un conjunto de 10 a 20 es más fácil de aplicar.
register-principles-show-retired = Mostrar retirados
register-principles-in-agreed = Acordados ({ $count })
register-principles-in-draft = Borradores ({ $count })
register-principles-in-retired = Retirados ({ $count })
register-principles-order = Orden
register-principles-must-first = Obligatorios primero
register-principles-should-first = Recomendados primero
register-principle-add = Añadir un principio…
register-principle-add-title = Añadir un principio
register-principle-one = Principio
register-principle-area = Área
register-principle-area-general = General
register-principle-area-business = Negocio
register-principle-area-product = Producto
register-principle-area-application = Aplicación
register-principle-area-data = Datos
register-principle-area-technology = Tecnología
register-principle-area-security = Seguridad
register-principle-area-governance = Gobierno
register-principle-strength = Obligatoriedad
register-principle-strength-must = Obligatorio
register-principle-strength-should = Recomendado
register-principle-strength-must-says = Obligatorio: apartarse requiere una excepción
register-principle-strength-should-says = Recomendado: apartarse requiere un motivo
register-principle-state = Estado del principio
register-principle-state-draft = Borrador
register-principle-state-agreed = Acordado
register-principle-state-retired = Retirado
register-principle-agreed-on = Acordado el { $date }
register-principle-statement = Enunciado
register-principle-why = Por qué
register-principle-practice = Qué significa en la práctica
register-principle-lines = Uno en cada línea
register-principle-test = Cómo comprobarlo
register-principle-applies = Se aplica a
register-principle-tags = Solo con estas etiquetas
register-principle-tags-hint = Separadas por comas
register-principle-more = Más
register-principle-code = Código
register-principle-sources = Fuentes
register-principle-objectives = Objetivos a los que sirve
register-principle-objectives-none = Todavía no hay objetivos aquí.
register-principle-objectives-how = Los objetivos son elementos de tu arquitectura. Para crear uno, elige Añadir un elemento… en el menú ⋯ de Arquitectura, con el tipo Objetivo.
register-principle-patterns = Patrones que lo ponen en práctica
register-principle-initiatives = Iniciativas que hacen el trabajo
register-principle-clashes = Choca con
register-principle-clash-note = Cómo resolverlo
register-principle-clash-add = Añadir un conflicto
register-principle-clash-remove = Quitar este conflicto
register-principle-guidance = Solo orientación
register-principle-guidance-says = Solo orientación. No se comprobará con tus sistemas.
register-principle-fixed = Este principio está acordado. Vuelve a ponerlo en borrador para editar su redacción.
register-principle-same-code = Mismo código que { $names }
register-principle-count-departs = { $count ->
    [one] 1 se aparta
   *[other] { $count } se apartan
}
register-principle-count-departs-explained = { $count ->
    [one] 1 se aparta con motivo
   *[other] { $count } se apartan con motivo
}
register-principle-count-accepted = { $count ->
    [one] 1 aceptado
   *[other] { $count } aceptados
}
register-principle-count-not-assessed = { $count ->
    [one] 1 sin evaluar
   *[other] { $count } sin evaluar
}
register-principle-count-not-relevant = { $count ->
    [one] 1 no pertinente
   *[other] { $count } no pertinentes
}
register-principle-count-follows = { $count ->
    [one] 1 lo sigue
   *[other] { $count } lo siguen
}
register-principle-by-agent = { $count ->
    [one] 1 de estos lo evaluó un agente
   *[other] { $count } de estos los evaluó un agente
}
register-principle-stand = Cómo están tus sistemas
register-principle-show = Mostrar
register-principle-show-departures = Desviaciones
register-principle-show-not-assessed = Sin evaluar
register-principle-show-all = Todos
register-principle-none-fit = No hay nada en tu arquitectura a lo que se aplique este principio.
register-principle-none-shown = No hay nada que mostrar aquí.
register-principle-first = Mostrando los primeros 2.000.
register-principle-not-yet = La comprobación empieza cuando el principio se acuerda.
register-principle-col-item = Elemento
register-principle-col-result = Resultado
register-principle-col-note = Nota o motivo
register-principle-col-date = Fecha
register-principle-result-follows = Lo sigue
register-principle-result-not-relevant = No pertinente
register-principle-result-accepted = Aceptado hasta el { $date }
register-principle-result-departs = Se aparta
register-principle-result-departs-explained = Se aparta, con motivo
register-principle-result-not-assessed = Sin evaluar
register-principle-exception-ended = La excepción terminó el { $date }
register-principle-agent = Por un agente
register-principle-earlier = Hecha para una redacción anterior
register-principle-suggested = Sugerencia: lo sigue, porque cumple { $pattern }
register-principle-twice = Evaluado dos veces
register-principle-assessed-on = Evaluado el { $date }
register-principle-changed-on = Último cambio del elemento: { $date }
register-principle-agree = Marcar como acordado
register-principle-to-draft = Volver a borrador
register-principle-retire = Marcar como retirado
register-count-assessments = { $count ->
    [one] 1 evaluación
   *[other] { $count } evaluaciones
}
register-assess = Evaluar…
register-assess-title = Evaluar { $element }: { $principle }
register-assess-follows = Confirmar que lo sigue
register-assess-confirm = Confirmar
register-assess-remove = Quitar la evaluación
register-assess-remove-second = Quitar la segunda
register-exception-edit = Editar la excepción…
register-principle-exception-title = Excepción para { $element }: { $principle }
register-principle-exception-ends = Último día
register-principle-exception-initiative = Iniciativa que la termina
register-principle-departs-from = Se aparta de { $principle }

## Architecture principles elsewhere (SM-RG-42)
register-card-principles = Principios
register-card-serving = Principios que lo sirven
register-departures = Desviaciones de los principios
register-departure = { $element } se aparta de { $principle }.

## Import from LeanIX (SM-CI-1 to SM-CI-7)
register-leanix = Importar de LeanIX…
register-leanix-title = Importar de LeanIX
register-leanix-what = Copia elementos de tu espacio de trabajo de LeanIX { $workspace } en { $register }. En LeanIX no cambia nada.
register-leanix-which = Qué se importa
register-leanix-read = Leer LeanIX
register-leanix-settings = Abrir Ajustes
register-leanix-starting = Leyendo LeanIX…
register-leanix-reading = Leyendo { $types }: { $read } de { $total }
register-leanix-reading-types = Leyendo { $types }
register-leanix-stop = Detener
register-leanix-types-application = aplicaciones
register-leanix-types-it-component = componentes tecnológicos
register-leanix-types-business-capability = capacidades de negocio
register-leanix-types-organisation = organizaciones
register-leanix-types-data-object = datos
register-leanix-types-interface = interfaces
register-leanix-types-provider = proveedores
register-leanix-types-technical-stack = pilas tecnológicas
register-leanix-types-initiative = iniciativas
register-leanix-types-objective = objetivos
register-leanix-types-platform = plataformas
register-leanix-first = Los primeros { $shown } de { $total }.
register-leanix-both = Distintos en ambos lados
register-leanix-both-hint = Tanto tú como LeanIX habéis cambiado estos valores. Se queda el tuyo salvo que elijas el de LeanIX.
register-leanix-theirs = El de LeanIX: { $value }
register-leanix-theirs-all = Usar el de LeanIX en todos
register-leanix-mine-all = Conservar todos los míos
register-leanix-gone = Ya no están en LeanIX
register-leanix-gone-hint = Se quedan en tu registro salvo que los marques.
register-leanix-gone-access = También puede faltar un elemento porque no tienes permiso para verlo en LeanIX.
register-leanix-gone-all = Eliminar también todos estos
register-leanix-link = Enlace: { $name }
register-leanix-deleted = Eliminados aquí antes
register-leanix-deleted-hint = Los eliminaste, así que no vuelven salvo que los marques.
register-leanix-deleted-all = Recuperar todos estos
register-leanix-rows = Nuevos y cambiados
register-leanix-not = No importados
register-leanix-valid-from = Válido desde
register-leanix-valid-to = Válido hasta
register-leanix-not-type-not-in-leanix = { $name }: tu espacio de trabajo de LeanIX no tiene este tipo.
register-leanix-not-type-has-no-place = { $count ->
    [one] { $name }: 1 elemento. Tu registro no tiene este tipo.
   *[other] { $name }: { $count } elementos. Tu registro no tiene este tipo.
}
register-leanix-not-parent-has-no-place = { $count ->
    [one] { $name }: 1 elemento forma parte de otro en LeanIX. Tu registro no guarda eso para este tipo.
   *[other] { $name }: { $count } elementos forman parte de otro en LeanIX. Tu registro no guarda eso para este tipo.
}
register-leanix-not-other-end-not-here = { $count ->
    [one] { $name }: 1 enlace lleva a un elemento que no está aquí.
   *[other] { $name }: { $count } enlaces llevan a elementos que no están aquí.
}
register-leanix-not-value-unknown = { $count ->
    [one] { $name }: 1 elemento tiene un valor que tu registro no conoce.
   *[other] { $name }: { $count } elementos tienen un valor que tu registro no conoce.
}
register-leanix-not-shortened = { $count ->
    [one] { $name }: 1 texto era demasiado largo y se ha acortado.
   *[other] { $name }: { $count } textos eran demasiado largos y se han acortado.
}
register-leanix-not-relations = { $count ->
    [one] Enlaces de 1 tipo más, que tu registro no tiene.
   *[other] Enlaces de { $count } tipos más, que tu registro no tiene.
}
register-leanix-same-name = { $count ->
    [one] 1 elemento nuevo se llama igual que uno que ya tienes. Se añade a su lado.
   *[other] { $count } elementos nuevos se llaman igual que uno que ya tienes. Se añaden a su lado.
}
register-leanix-count-items = { $count ->
    [one] 1 elemento
   *[other] { $count } elementos
}
register-leanix-count-links = { $count ->
    [one] 1 enlace
   *[other] { $count } enlaces
}
register-leanix-ask = { $count ->
    [one] ¿Importar 1 elemento y eliminar lo que has marcado?
   *[other] ¿Importar { $count } elementos y eliminar lo que has marcado?
}
register-leanix-kept = { $count ->
    [one] Has conservado tu propio valor en 1 lugar.
   *[other] Has conservado tu propio valor en { $count } lugares.
}
register-leanix-deletes = Elimina { $items } de tu borrador.
register-leanix-done = Listo
register-leanix-in-step = Después, estos cambios llegan a tu equipo como el resto del espacio de trabajo.
register-leanix-from = De LeanIX, leído el { $date }.
register-leanix-differs = LeanIX tiene otro valor en «{ $field }»:
