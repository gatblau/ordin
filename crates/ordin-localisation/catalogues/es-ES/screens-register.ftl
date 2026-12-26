## Las pantallas del registro de arquitectura (ScreensModule.md SM-RG-1 a SM-RG-15). Solo las dibuja una compilación
## con el interruptor `register`.

tree-architecture = Arquitectura
tree-architecture-show = Mostrar las vistas de arquitectura
tree-architecture-hide = Ocultar las vistas de arquitectura
register-one-for-all = El mismo registro en todos tus espacios de trabajo.
register-heading = Registro de arquitectura
register-tier-local = Tu borrador
register-tier-shared = Compartido, revisión { $revision }
register-tier-switch = Mostrar
register-publish = Publicar
register-publish-count = { $count ->
    [one] Publicar 1 cambio
   *[other] Publicar { $count } cambios
}
register-menu = Más acciones
register-pull = Traer del servidor del equipo
register-connect = Conectar con un equipo…
register-declare = Declarar un campo extra…
register-close = Cerrar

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
register-edit = Editar
register-refused = { $count ->
    [one] Alguien publicó cambios más recientes en 1 elemento. Tráelos, elige qué conservar y vuelve a publicar.
   *[other] Alguien publicó cambios más recientes en { $count } elementos. Tráelos, elige qué conservar y vuelve a publicar.
}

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
register-trend = Tendencia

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
register-declare-title = Declarar un campo extra
register-declare-type = Para
register-declare-key = Nombre en el registro
register-declare-label = Etiqueta
register-declare-kind = Tipo de valor
register-declare-values = Opciones, una por línea
register-declare-save = Declarar
register-declare-cancel = Cancelar
register-kind-string = Texto
register-kind-enum = Opción
register-kind-number = Número
register-kind-date = Fecha
register-kind-boolean = Sí o no

## Agent access (SM-RG-4)
register-access = Registro de arquitectura
register-access-none = Sin acceso
register-access-read = Leer
register-access-read-and-edit = Leer y editar mi borrador
register-access-read-edit-and-ask-to-publish = Leer, editar y pedir publicar
register-report-landscape = Panorama
register-report-changes = Cambios entre revisiones
register-report-radar = Radar tecnológico
register-report-roadmap = Hoja de ruta
register-report-maturity-gap = Brechas de madurez
register-report-dependency-impact = Dependencias
register-report-portfolio = Cartera de aplicaciones
register-report-matrix = Matriz

## Connecting to a team, newer revisions and choices
register-newer = Revisión compartida más reciente: { $revision }
register-conflicts = { $count ->
    [one] 1 elemento necesita una decisión.
   *[other] { $count } elementos necesitan una decisión.
}
register-conflicts-open = Elegir qué conservar
register-state-links = Enlaces cambiados
register-connect-title = Conectar con un equipo
register-connect-choose = Tus equipos
register-connect-team = { $team } en { $server }
register-connect-none = Ninguno de tus servidores de equipo ofrece todavía un registro compartido. Conecta un servidor de equipo en Ajustes, en Servidores, y vuelve aquí.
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
register-relation-save = Añadir
register-relation-remove = Quitar la relación con { $name }
register-delete-ask = ¿Eliminar { $name }?
register-delete-links = { $count ->
    [0] No tiene relaciones.
    [one] También se elimina su 1 relación.
   *[other] También se eliminan sus { $count } relaciones.
}
register-delete-confirm = Eliminar

## Views with nothing to draw yet (SM-RG-12)
register-empty-how = Para añadir uno, elige Añadir un elemento… en el menú ⋯ de esta pantalla, o pídele a Ordin que lo haga.
register-inventory-empty = Aún no hay nada en el registro. Cada tipo de elemento aparece aquí con su número.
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
register-overlap-applications-empty = Ninguna capacidad es respaldada por más de una aplicación.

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
