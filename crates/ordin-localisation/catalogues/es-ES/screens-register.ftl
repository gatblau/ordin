## Las pantallas del registro de arquitectura (ScreensModule.md SM-RG-1 a SM-RG-7). Solo las dibuja una compilación
## con el interruptor `register`.

rail-register = Registro de arquitectura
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
register-reports = Informes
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

## Relation graph and matrix
register-graph = Vínculos alrededor de { $name }
register-hops = Pasos
register-kind = Tipo de vínculo
register-kind-all = Todos los tipos
register-matrix = { $rows } por { $columns }
register-matrix-rows = Filas
register-matrix-columns = Columnas
register-matrix-linked = Vinculado
register-matrix-not-linked = No vinculado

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
