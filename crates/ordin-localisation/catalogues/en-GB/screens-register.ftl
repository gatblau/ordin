## The architecture register screens (ScreensModule.md SM-RG-1 to SM-RG-15). Drawn only by a build with
## the `register` switch.

tree-architecture = Architecture
tree-architecture-show = Show the architecture views
tree-architecture-hide = Hide the architecture views
register-heading = Architecture
register-tier-local = Your draft
register-tier-shared = Shared, as of { $when }
register-tier-shared-never = Shared, not published yet
register-moment = { $day }, { $time }
register-tier-switch = Show
register-publish = Publish
register-publish-open = Publish…
register-publish-count = { $count ->
    [one] Publish 1 change
   *[other] Publish { $count } changes
}
register-menu = More actions
register-choose-one = Choose a register…
register-finish-first = Save or cancel what is open here first.
register-pull = Get your team's changes

## Element list and card
register-list = Elements
register-filter = Filter by name
register-col-name = Name
register-col-type = Kind
register-col-status = Status
register-col-state = Draft
register-sort = Sort by { $column }
register-empty = Nothing here yet.
register-more = Show more
register-state-new = New
register-state-clean = Published
register-state-edited = Changed
register-state-deleted = Deleted
register-state-conflicting = Needs a choice
register-card = Item
register-card-menu = Item actions
register-show-dependencies = Show dependencies
register-card-fields = Details
register-card-extra = Extra fields
register-card-lifecycle = Lifecycle
register-card-relations = Links
register-card-links = Linked records
register-card-provenance = Came from { $source }
register-source-local = you
register-source-shared = the team
register-source-connector = { $name }

## Core types
register-type-application = Application
register-type-it-component = Technology component
register-type-business-capability = Business capability
register-type-process = Process
register-type-organisation = Organisation
register-type-data-object = Data
register-type-interface = Interface
register-type-provider = Supplier
register-type-technical-stack = Technical stack
register-type-initiative = Initiative
register-type-objective = Objective
register-type-platform = Platform

## Values
register-status-active = Active
register-status-archived = Archived
register-phase-plan = Plan
register-phase-phase-in = Phase in
register-phase-active = Active
register-phase-phase-out = Phase out
register-phase-end-of-life = End of life
register-criticality-none = No criticality
register-criticality-low = Low
register-criticality-medium = Medium
register-criticality-high = High
register-criticality-mission-critical = Mission critical
register-ring-adopt = Adopt
register-ring-trial = Trial
register-ring-assess = Assess
register-ring-hold = Hold
register-quadrant-none = No quadrant
register-quadrant-techniques = Techniques
register-quadrant-tools = Tools
register-quadrant-platforms = Platforms
register-quadrant-languages-and-frameworks = Languages and frameworks
register-maturity-l0 = L0 Absent
register-maturity-l1 = L1 Initial
register-maturity-l2 = L2 Repeatable
register-maturity-l3 = L3 Defined
register-maturity-l4 = L4 Managed
register-maturity-l5 = L5 Optimising

register-fit-poor = Poor
register-fit-insufficient = Insufficient
register-fit-adequate = Adequate
register-fit-excellent = Excellent

## Names of the fields
register-field-description = Description
register-field-status = Status
register-field-subtype = Subtype
register-field-owner-note = Owner
register-field-criticality = Criticality
register-field-radar-ring = Radar ring
register-field-radar-quadrant = Radar quadrant
register-field-radar-note = Radar note
register-field-maturity-current = Current maturity
register-field-maturity-target = Target maturity
register-field-maturity-assessed-on = Maturity assessed on
register-field-maturity-note = Maturity note
register-field-business-fit = Business fit
register-field-technical-fit = Technical fit
register-field-fit-assessed-on = Fit assessed on
register-field-fit-note = Fit note
register-field-start = Start
register-field-end = End

## Relation graph and matrix
register-graph = Links around { $name }
register-hops = Steps
register-kind = Kind of link
register-kind-all = Every kind
register-matrix = { $rows } by { $columns }
register-matrix-rows = Rows
register-matrix-columns = Columns
register-matrix-relations = Relations
register-matrix-cell-shows = Cell shows
register-matrix-relation = Relation
register-matrix-no-value = No value
register-matrix-not-related = Not related
register-matrix-first-rows = Showing the first 200 rows and 200 columns
register-matrix-first-cells = Showing the first 2,000 cells
register-relation-supports = Supports
register-relation-uses = Uses
register-relation-provided-by = Provided by
register-relation-consumed-by = Consumed by
register-relation-owns = Owns
register-relation-changes = Changes
register-relation-contributes-to = Contributes to
register-relation-replaces = Replaces
register-relation-depends-on = Depends on
register-relation-provides = Provides
register-relation-groups = Groups
register-relation-accesses = Accesses
register-relation-creates = Creates
register-relation-carries = Carries
register-relation-improves = Improves
register-relation-waits-for = Waits for

## Landscape map
register-landscape = Landscape map
register-colour-by = Colour by
register-colour-criticality = Criticality
register-colour-application-count = Number of applications
register-colour-it-component-count = Number of technology components
register-colour-maturity-gap = Maturity gap
register-not-assessed = Not assessed
register-class = { $from } to { $to }

## Lifecycle timeline
register-timeline = Lifecycle timeline

## Report figure
register-report = Report
register-report-inventory = Inventory
register-report-completeness = Completeness
register-report-lifecycle-horizon = Ending soon
register-report-duplication = Capabilities with more than one application
register-figure-open = Show the items behind { $label }

## Change set review
register-review = Changes to publish
register-review-message = What changed
register-review-none = No local changes.
register-keep-mine = Keep mine
register-take-theirs = Take theirs
register-take-deletion = Remove it here too
register-edit = Edit
register-refused = { $count ->
    [one] 1 item was changed by your team since you last got it. Nothing was published.
   *[other] { $count } items were changed by your team since you last got them. Nothing was published.
}
register-refused-problems = Nothing was published, because of these items:
register-replaces-unreadable = The shared copy cannot be read. Yours takes its place.

## Technology radar
register-radar = Technology radar
register-as-of = As of
register-compare-with = Compare with
register-radar-none = { $count ->
    [one] 1 component has no ring
   *[other] { $count } components have no ring
}
register-move-new = New
register-move-moved-in = Moved in
register-move-moved-out = Moved out
register-move-unchanged = Unchanged

## Roadmap
register-roadmap = Roadmap
register-from = From
register-to = To
register-show-objectives = Show objectives
register-no-objective = No objective
register-undated = Without dates
register-replaces = { $new } replaces { $old }

## Maturity assessment
register-maturity = Maturity assessment
register-target = Target { $level }
register-gap = Gap { $gap }
register-assessed = Assessed { $date }
register-average = Average per level
register-average-level = Level { $level }: score { $current }, gap { $gap }

## Application portfolio
register-portfolio = Application portfolio
register-portfolio-invest = Invest
register-portfolio-migrate = Migrate
register-portfolio-tolerate = Tolerate
register-portfolio-eliminate = Eliminate
register-portfolio-fit = { $fit }: { $level }
register-portfolio-truncated = Showing the first 2,000 applications

## Dependency map
register-dependencies = Dependencies of { $name }
register-steps = Steps
register-downstream = Depends on
register-upstream = Depended on by
register-distance = { $distance ->
    [one] 1 step
   *[other] { $distance } steps
}
register-spof = Single point of failure
register-nearest = Showing the nearest 2,000

## Declare an extra field
register-declare-type = For
register-declare-key = Name in the register
register-declare-label = Label
register-declare-kind = Kind of value
register-declare-values = Choices, one per line
register-kind-string = Text
register-kind-enum = Choice
register-kind-number = Number
register-kind-date = Date
register-kind-boolean = Yes or no

## Agent access (SM-RG-4)
register-access = Architecture
register-access-none = No access
register-access-read = Read
register-access-read-and-edit = Read and edit my draft
register-access-read-edit-and-ask-to-publish = Read, edit and ask to publish
register-report-landscape = Landscape
register-report-changes = Changes over time
register-report-radar = Technology radar
register-report-roadmap = Roadmap
register-report-maturity-gap = Maturity gaps
register-report-dependency-impact = Dependencies
register-report-portfolio = Application portfolio
register-report-matrix = Matrix

## Connecting to a team, news and choices
register-newer = Your team has published changes.
register-newer-get = Get them
register-confirming = Ordin is finding out whether your last changes arrived.
register-conflicts = { $count ->
    [one] 1 item needs a choice.
   *[other] { $count } items need a choice.
}
register-conflicts-open = Choose what to keep
register-state-links = Links changed
register-connect-choose = Your teams
register-connect-team = { $team } on { $server }
register-connect-none = None of your team servers offers a shared register yet.
register-connect-other = Your whole draft becomes the changes to publish to this team.
register-connect-save = Connect
register-declaration-conflict = Someone declared an extra field differently from you. Declare the field again to settle it.
register-conflict-deleted = Someone deleted this item, or you deleted one they changed
register-conflict-link = Link “{ $kind }”: { $field }
register-conflict-mine = Yours: { $value }
register-conflict-theirs = Theirs: { $value }
register-conflict-use = Use this

## Adding and changing (SM-RG-13)
register-add-element = Add an element…
register-edit-element = Edit…
register-add-relation = Add a relation…
register-delete-element = Delete…
register-card-close = Close the card
register-add-title = Add an element
register-edit-title = Edit { $name }
register-form-save = Save
register-form-cancel = Cancel
register-form-basics = Basics
register-form-parent = Part of
register-form-top-level = Nothing – it is at the top level
register-form-model-hint = A capability at the top level, with others that are part of it, is a capability model.
register-form-tags = Tags, separated by commas
register-form-lifecycle = Lifecycle
register-form-none = None
register-form-yes = Yes
register-form-no = No
register-form-choose = Choose…
register-relation-kind = Relation
register-relation-other = Other element
register-relation-out = { $name } – { $kind } – { $type }
register-relation-in = { $type } – { $kind } – { $name }
register-relation-remove = Remove the relation to { $name }
register-delete-ask = Delete { $name }?
register-delete-links = { $count ->
    [0] It has no relations.
    [one] Its 1 relation goes with it.
   *[other] Its { $count } relations go with it.
}
register-delete-confirm = Delete

## Views with nothing to draw yet (SM-RG-12)
register-empty-how = To add one, choose Add an element… in the ⋯ menu of Architecture, or ask Ordin to do it.
register-inventory-empty = Nothing here yet. Each kind of element appears here with its count.
register-landscape-empty = No business capabilities yet. Each one appears here as a box, holding the applications that support it.
register-portfolio-empty = No application has both a business fit and a technical fit yet. Each one that has appears here in its quadrant.
register-matrix-empty = One of the two kinds has no elements yet, so there is nothing to compare.
register-radar-empty = No technology has a radar ring here yet. Give a technology component a ring and a quadrant, and it appears here, whether or not an application uses it.
register-roadmap-empty = No initiatives in these dates. An initiative with a start and an end date appears here as a bar.
register-maturity-empty = No capability has a maturity score yet. Each one with a score appears here with its target and gap.
register-maturity-how = To score one, choose it below, then Edit… in its card.
register-dependencies-empty = No dependencies yet. Applications and technology that rely on each other appear here, joined by lines.
register-dependencies-none = Nothing depends on this, and it depends on nothing.
register-dependencies-how = To add a dependency, open an element's card and choose Add a relation… in its ⋯ menu.
register-overlap-empty = Nothing to compare yet. This map needs capabilities, the applications that support them, and the technology those applications use.
register-overlap-how = To add these links, open an element's card and choose Add a relation… in its ⋯ menu.
register-overlap-applications-empty = Nothing to compare yet. This map needs capabilities and the applications that support them.

## Inventory, landscape map and matrix
register-group-business = Business
register-group-applications = Applications and data
register-group-technology = Technology
register-figure-count = { $label }: { $count }. Show them
register-archived-count = { $count } archived
register-inventory-unused = None yet: { $types }
register-landscape-applications = Applications that support { $name }
register-count-applications = { $count ->
    [1] 1 application
   *[other] { $count } applications
}
register-count-components = { $count ->
    [1] 1 component
   *[other] { $count } components
}
register-landscape-no-applications = No applications
register-and-more = and { $count } more
register-matrix-all = All

## Capability models and technology families (SM-RG-14)
register-model = Capability model
register-model-all = All
register-family = Technology family
register-family-all = All
register-family-hint = For a radar per family, add a technical stack, such as Data, and relate the technology components it groups.
register-radar-not-in-use = Not in use yet

## Roadmap and maturity
register-objectives-all = All
register-today = Today
register-maturity-assessed-count = capabilities assessed
register-maturity-mean = average score
register-maturity-mean-gap = average gap

## Dependency map screen
register-dependency-map = Dependency map
register-start-from = Start from
register-dependencies-read = What depends on it is on the left; what it depends on is on the right. Each arrow points at what is relied on.
register-dependencies-links = { $count ->
    [one] The 1 link in words
   *[other] The { $count } links in words
}

## Overlap heat map
register-overlap = Overlap heat map
register-overlap-of = Show
register-overlap-technologies = Technologies
register-overlap-applications = Applications
register-overlap-read = Each number is how many different technologies of a family the applications behind a capability use. Two or more is an overlap.
register-overlap-read-applications = Each number is how many applications support a capability. Two or more is an overlap.
register-overlap-key = { $count ->
    [1] 1, no overlap
    [4] 4 or more overlap
   *[other] { $count } overlap
}
register-overlap-no-family = No family
register-overlap-cell = { $capability }, { $family }: { $count ->
    [one] 1 technology
   *[other] { $count } technologies
}
register-overlap-nothing = None
register-overlap-truncated = Showing the first part of the map
register-report-technology-overlap = Technology overlap

## Target architectures (SM-RG-16, SM-RG-17)
register-targets = Target architectures
register-targets-all = All targets
register-targets-empty = A target architecture says what a part of your landscape should look like by a date. Add one to see what is still to do.
register-targets-how = To add one, choose the plus at the top of this screen, or ask Ordin to draft it.
register-target-one = Target
register-target-add = Add a target…
register-target-add-title = Add a target
register-target-date = To be reached by
register-target-scope = What it covers
register-target-objectives = Objectives it serves
register-target-leads-to = A stage on the way to
register-target-state = State of the target
register-target-state-draft = Draft
register-target-state-agreed = Agreed
register-target-state-superseded = Superseded
register-target-fixed = This target is agreed, so what it asks for is fixed. Change it back to draft to change the rest.
register-target-agree = Mark as agreed
register-target-redraft = Change back to draft
register-target-supersede = Mark as superseded
register-target-stages = Stages
register-target-done-of = { $done } of { $total } done
register-target-counts = { $done } done · { $planned } planned · { $open } not planned
register-target-timing = Timing problems
register-timing-initiative-undated = { $other } is chosen for { $name }, but it has no start or no end date.
register-timing-initiative-late = { $other } is chosen for { $name }, but it ends after { $date }.
register-timing-dependent-left = { $name } is to be retired, but { $other } still depends on it.
register-timing-replacement-gap = { $name } ends before { $other }, which replaces it, is in use.
register-target-unassigned = Initiatives that serve no agreed target
register-target-delete-lines = { $count ->
    [0] It has no lines.
    [one] Its 1 line goes with it.
   *[other] Its { $count } lines go with it.
}
register-show-archived = Show archived
register-planning-archive = Archive
register-planning-review-on = Look at it again on
register-review-on = Review on { $date }
register-review-due = Review was due on { $date }
register-planning-truncated = Showing the first 2,000 of each list
register-pick-none = Nothing to choose from yet.

## The lines of a target (SM-RG-17)
register-lines-empty = This target has no lines yet. Each line says what should become of one item: keep, introduce, change, replace or retire it.
register-lines-how = To add one, choose Add a line… in the target's ⋯ menu.
register-line-add = Add a line…
register-line-add-title = Add a line
register-line-outcome = What should happen
register-outcome-keep = Keep
register-outcome-introduce = Introduce
register-outcome-change = Change
register-outcome-replace = Replace
register-outcome-retire = Retire
register-line-about = What the line is about
register-line-about-element = An element of your architecture
register-line-about-relation = A relation between two elements
register-line-about-proposed = Not in your architecture yet
register-line-item = Item
register-line-replaced-by = Replaced by
register-line-replacement = Replacement
register-line-with = with { $name }
register-line-wanted = Maturity to reach
register-line-note = Note
register-line-no-draft = No target is a draft, so none can take a new line. Add one on the Target architectures screen.
register-line-met = Done
register-line-planned = Planned
register-line-not-planned = Not planned
register-reason-no-dates = No dates recorded
register-reason-gone = No longer in your architecture
register-line-initiatives = Initiatives
register-line-initiatives-title = Initiatives for { $name }
register-line-initiatives-hint = The line counts as planned once you choose an initiative that carries it out.
register-line-suggested = Suggested: it already changes this item
register-line-suggestions = { $count ->
    [one] 1 suggestion
   *[other] { $count } suggestions
}
register-line-choose = Choose initiatives…
register-line-done = Mark as done…
register-line-done-title = Mark { $name } as done
register-line-done-on = Done on
register-line-done-note = What was done
register-line-register = Add to your architecture…
register-line-remove = Remove the line

## Roadmap of a target (SM-RG-19)
register-roadmap-outside = Outside these dates: { $names }
register-roadmap-target-empty = No initiative chosen for this target falls in these dates.
register-roadmap-target-how = Choose initiatives for its lines on the Target architectures screen, or widen the dates.

## Reference patterns (SM-RG-18)
register-patterns = Reference patterns
register-patterns-all = All patterns
register-patterns-empty = A reference pattern says which parts an application of one kind should have. Add one to see which applications differ from it.
register-patterns-how = To add one, choose the plus at the top of this screen, or ask Ordin to draft it.
register-pattern-add = Add a pattern…
register-pattern-add-title = Add a pattern
register-pattern-roles = { $count ->
    [one] 1 role
   *[other] { $count } roles
}
register-pattern-followers = { $count ->
    [0] No application follows it
    [one] 1 application follows it
   *[other] { $count } applications follow it
}
register-pattern-roles-heading = Roles
register-roles-empty = Add a block for each part an application of this kind needs, then connect them.
register-pattern-applications = Applications that follow it
register-pattern-no-applications = No application follows this pattern yet.
register-pattern-archived = This pattern is archived, so applications are not checked against it.
register-pattern-follow = Add an application…
register-pattern-follow-title = Add an application to { $name }
register-pattern-unfollow = Remove from this pattern
register-pattern-delete-with = Its roles, the applications that follow it and their exceptions go with it. The applications themselves stay.
register-role-add = Add a block…
register-role-add-title = Add a block
register-role-remove = Remove the block
register-role-need = Needed
register-role-required = Required
register-role-optional = Optional
register-role-expects = Filled by
register-role-approved = Approved
register-role-family-hint = Another member of the same group counts as not approved. Without a group, it counts as missing.
register-role-met = Met
register-role-not-approved = Not approved
register-role-missing = Missing
register-role-not-used = Not used
register-role-exception = Exception until { $date }
register-role-no-elements = No element fills this role.
register-role-of = { $role } of { $pattern }
register-role-to-target = Add to a target…
register-exception-record = Record an exception…
register-exception-remove = Remove the exception
register-exception-title = Exception: { $role } for { $application }
register-exception-reason = Reason
register-exception-ends = Accepted until

## A pattern as a picture (SM-RG-21, SM-RG-22)
register-pattern-picture = Picture of { $name }
register-pattern-show-for = Show for
register-pattern-show-itself = The pattern
register-block-kind = Kind of block
register-block-application = The application
register-block-application-inside = the application
register-block-service = Service
register-block-screen = Screen
register-block-data-store = Data store
register-block-queue = Queue
register-block-gateway = Gateway
register-block-sign-in = Sign-in
register-block-outside = Outside system
register-block-apart = Not connected yet
register-block-connect = Connect to…
register-block-move = Move
register-block-moving = { $name } is in column { $column }, row { $row }. The arrow keys move it, Enter keeps it there and Escape puts it back.
register-block-remove-ask = Remove the block { $name }?
register-block-remove-with = { $items } will be removed with it.
register-count-links = { $count ->
    [one] 1 connection
   *[other] { $count } connections
}
register-count-exceptions = { $count ->
    [one] 1 exception
   *[other] { $count } exceptions
}
register-link-calls = calls
register-link-sends-events = sends events to
register-link-stores-in = stores data in
register-link-runs-on = runs on
register-link-words-calls = { $from } calls { $to }
register-link-words-sends-events = { $from } sends events to { $to }
register-link-words-stores-in = { $from } stores data in { $to }
register-link-words-runs-on = { $from } runs on { $to }
register-link-labelled = { $words } ({ $label })
register-links-in-words = Connections in words
register-link-add-title = Connect two blocks
register-link-edit-title = Change a connection
register-link-from = From
register-link-to = To
register-link-how = How
register-link-label = Label
register-link-turn = Turn round
register-link-remove = Remove the connection
register-picture-tidy = Tidy up
register-picture-drag = Drag a block to move it. Drag from the edge of one block to another to connect them.
register-picture-legend = What the shapes and lines mean
register-zoom-in = Zoom in
register-zoom-out = Zoom out
register-zoom-fit = Fit
register-enlarge = Enlarge
register-enlarge-close = Close

## A target as a picture (SM-RG-23)
register-target-picture = Picture of { $name }
register-target-show = Show
register-target-show-today = Today
register-target-show-target = Target
register-target-show-both = Both
register-target-show-context = Show what they connect to
register-target-first = Showing the first 150 items
register-target-column-business = Business
register-target-column-applications = Applications
register-target-column-technology = Data and technology
register-target-outcome-keep = Keep
register-target-outcome-introduce = New
register-target-outcome-change = Change
register-target-outcome-replace = Replaced
register-target-outcome-retire = Retired
register-target-outcome-done = { $outcome } · Done
register-target-new-replaces = New, replaces { $name }
register-target-context = Not part of this target
register-target-link = { $from } → { $to }: { $kind }
register-target-taken-over = Taken over from { $name }
register-target-taken = Taken over from what it replaces
register-target-only-today = Only today
register-target-only-target = Only in the target
register-in-words = In words

## The roadmap's order and frames (SM-RG-25)
register-roadmap-show-changes = Show what each one changes
register-roadmap-changes = { $count ->
    [one] Changes 1 item
   *[other] Changes { $count } items
}
register-also-changed = Also changed by { $names }
register-waits-for = Waits for { $name }
register-waits-clash = Starts before { $name } ends
register-waits-undated = Waits for { $name }, which has no end date
register-waits-outside = Waits for { $name }, outside these dates
register-initiative-waits = Waits for…
register-initiative-changes = Add what it changes…
register-relation-ends-before = Has to end before

## The history of a maturity score (SM-RG-26)
register-maturity-key-target = Target
register-maturity-key-earlier = Earlier score
register-maturity-up = Up from { $level } since { $date }
register-maturity-down = Down from { $level } since { $date }
register-maturity-first = First assessed on { $date }
register-maturity-history = Earlier: { $scores }

## Settings › Architecture register (SM-RG-27)
register-settings-team = Your team
register-settings-alone = Your register is on this computer only.
register-settings-connected = Connected to { $team } on { $server }.
register-settings-connected-away = Connected to a team whose server cannot be reached now.
register-settings-change = Change team…
register-settings-no-server = Connect a team server first.
register-settings-open-servers = Open Servers
register-settings-fields = Fields of your own, which every item of that kind can hold.
register-field-add = Add a field…
register-field-add-title = Add a field
register-field-values = Choices
register-field-values-held = Choices now: { $values }
register-field-values-more = More choices, one per line
register-field-use = Use
register-field-used = { $count ->
    [0] Not used
    [one] Used by 1 item
   *[other] Used by { $count } items
}
register-field-remove = Remove…
register-field-remove-title = Remove the field { $name }?
register-field-remove-body = No item uses it, so nothing else changes.
register-field-remove-verb = Remove the field
register-form-extra-hint = You can add fields of your own in Settings › Architecture registers.

## Sharing with a team, without a server (SM-RG-63, SM-RG-67, SM-RG-68)
register-unread = { $count ->
    [one] 1 shared item could not be read.
   *[other] { $count } shared items could not be read.
}
register-unread-title = Shared items that could not be read
register-unread-why = Why
register-unread-back = Back to Architecture
register-unread-hint = Their last good version is kept where there is one. To replace one, change the item here and publish it, or ask the person who changed the file.
register-shared-here = Shared in this workspace
register-sharing = Sharing with your team
register-sharing-alone = This register is on this computer only.
register-sharing-place = Shared in { $place }.
register-sharing-as-of = As of { $when }.
register-sharing-never = Not published yet.
register-sharing-read-only = You can read it and not change it.
register-sharing-change = Change the place…
register-sharing-stop = Stop sharing…
register-sharing-stop-title = Stop sharing { $name }?
register-sharing-stop-body = It stays on this computer with all its items. Your team's register stays as it is.
register-sharing-stop-verb = Stop sharing
register-share = Share with your team…
register-share-title = Share { $name } with your team
register-team-share-title = Share this architecture with your team
register-team-share-what = It will be kept in { $place }, the repository of this team workspace, and in step with your team like the rest of the workspace. Everyone who can open the repository can read it.
register-team-share-verb = Share
register-only-here = Only on this computer. Your team cannot see it.
register-only-here-waits = Only on this computer for now. Ordin is connecting it to your team’s repository.
register-on-its-way = { $count ->
    [one] 1 change is on its way to your team.
   *[other] { $count } changes are on their way to your team.
}
register-held = { $count ->
    [one] 1 change could not go to your team.
   *[other] { $count } changes could not go to your team.
}
register-held-open = See which
register-team-share-gets = You will get what is there, and your team will get yours.
register-unseen = { $count ->
    [one] 1 change your team can’t see yet.
   *[other] { $count } changes your team can’t see yet.
}
register-team-share-also = It is also used in { $workspaces }. Your team will see everything in it, what was added there included.
register-share-address = Where your team keeps it
register-share-address-hint = The address of a repository on GitHub or GitLab. Ordin keeps the register in the folder architecture-register at the top of it. One repository holds one shared register, and everyone who can open the repository can read it.
register-share-known = Repositories of your team workspaces
register-share-look = Look
register-share-working = Getting the register. The first time can take a few minutes.
register-share-empty = { $place } holds no register yet. Yours will be there when you publish.
register-share-holds = { $count ->
    [one] This place holds the register { $name }, with 1 item.
   *[other] This place holds the register { $name }, with { $count } items.
}
register-share-gets = { $count ->
    [0] You will get them.
    [one] You will get them. Your own item stays, for you to publish.
   *[other] You will get them. Your own { $count } items stay, for you to publish.
}
register-share-offer = Offer it to people who open { $workspace }

## Export, import and delete (SM-RG-28)
register-export = Export…
register-export-title = Export your architecture
register-export-name = { $register } { $date }
register-export-file = File name
register-export-hint = The file holds your whole register in readable form. Keep it as you would any document of yours.
register-export-draft = It holds your draft, not the shared register.
register-export-verb = Export
register-export-done = { $count ->
    [one] Saved 1 item to { $file }.
   *[other] Saved { $count } items to { $file }.
}
register-import = Import…
register-import-title = Import a register file
register-import-made = The file was made on { $date }.
register-import-counts = { $added } new · { $changed } changed · { $same } the same
register-import-update = { $count ->
    [one] Also update the changed item
   *[other] Also update the { $count } changed items
}
register-import-keeps = Nothing is deleted by an import.
register-import-new = New
register-import-changed = Changed
register-import-refused = { $count ->
    [one] 1 item cannot be imported
   *[other] { $count } items cannot be imported
}
register-import-verb = { $count ->
    [one] Import 1 item
   *[other] Import { $count } items
}
register-import-done = { $count ->
    [one] Imported 1 item.
   *[other] Imported { $count } items.
}
register-import-show = Show the changes
register-delete-many = Delete…
register-delete-title = Delete from { $register }
register-delete-which = What to delete
register-delete-scope-items = Chosen items
register-delete-scope-kinds = Whole kinds
register-delete-scope-everything = Everything
register-delete-all-shown = Choose all that are shown
register-delete-counts = Deletes { $items }
register-delete-count-elements = { $count ->
    [one] 1 element
   *[other] { $count } elements
}
register-delete-count-relations = { $count ->
    [one] 1 relation
   *[other] { $count } relations
}
register-delete-count-planning = { $count ->
    [one] 1 part of targets and patterns
   *[other] { $count } parts of targets and patterns
}
register-delete-count-fields = { $count ->
    [one] 1 extra field
   *[other] { $count } extra fields
}
register-delete-nothing = There is nothing to delete.
register-delete-choose = Nothing is chosen yet.
register-delete-too-many = Choose at most 2,000 items at a time, or choose whole kinds.
register-delete-export = Export first…
register-delete-team = Your team’s register does not change until you publish.
register-delete-team-in-step = It is deleted for your team too.
register-delete-stale = The register changed in the meantime. These are the new numbers.
register-delete-verb = { $count ->
    [one] Delete 1 item
   *[other] Delete { $count } items
}
register-delete-ask-many = { $count ->
    [one] Delete 1 item from { $register }?
   *[other] Delete { $count } items from { $register }?
}
register-delete-type = To delete everything, type { $count }
register-delete-done = { $count ->
    [one] Deleted 1 item.
   *[other] Deleted { $count } items.
}
register-publish-part = Publishes { $part } of { $total } changes. Publish again for the rest.

## The register as a PDF (SM-RG-29)
register-save-pdf = Save as PDF…
register-save-report = Save the architecture report as PDF…
register-pdf-saving = Saving the PDF…
register-pdf-saved = Saved to { $file }.
register-save-png = Save as PNG…
register-save-drawio = Save for draw.io…
register-picture-too-large = This picture is too large to save as PNG. Save it for draw.io or as a PDF.
register-pdf-nothing = There is nothing here to save yet.
register-doc-applications = Applications
register-doc-technology = Technology
register-doc-group = Group
register-doc-number = Number
register-doc-place = Direction and distance
register-doc-landscape-says = Each box is a capability, with the applications that support it. A box inside another is part of it.
register-doc-radar-says = Each number is a technology component, named in the table below. The rings go from adopt in the centre to hold at the edge.
register-doc-portfolio-says = Each mark is an application, with its number from the table below. Its shape shows its criticality.
register-doc-overlap-says = Each box holds its number. Its colour shows whether that is 1, 2 to 3, or 4 or more. The table below has the same numbers.
register-doc-roadmap-says = Each frame is an initiative with what it changes. An arrow goes from an initiative to one that waits for it.
register-doc-maturity-says = The bar is the score now, the double mark is the target, and the hollow mark is an earlier score.
register-doc-picture-says = The blocks and connections of the picture are listed in words below it.

## Targets and patterns among the changes to publish (SM-RG-20)
register-change-target = Target: { $name }
register-change-target-line = Target line: { $outcome } { $name }
register-change-pattern = Pattern: { $name }
register-change-pattern-role = Pattern role: { $name }
register-change-pattern-following = Pattern following: { $application } follows { $pattern }
register-change-pattern-exception = Pattern exception: { $role } for { $application }
register-change-pattern-link = Connection: { $from } to { $to }
register-change-principle = Principle: { $name }
register-change-principle-assessment = Principle assessment: { $element }, { $principle }
register-change-principle-exception = Principle exception: { $element }, { $principle }

## The register file and the PDF (DSK-RG-4, DSK-RG-5)
register-import-pick = Choose a register file
register-import-filter = Register files
register-pdf-part = { $part } of { $parts }

## The register of before, when registers get names (DSK-RG-7)
register-first-name = My architecture

## Named registers (SM-RG-31 to SM-RG-33, SM-RG-37)
register-also-in = Also used in { $workspaces }
register-used-in = Used in { $workspaces }
register-unused = Not used in any workspace
register-workspaces-away = { $count ->
    [one] 1 workspace that is archived or in the bin
   *[other] { $count } workspaces that are archived or in the bin
}
register-elements = { $count ->
    [one] 1 element
   *[other] { $count } elements
}
register-first-question = Which register does this workspace use?
register-first-hint = Everything you add or change here goes to the register you choose. You can change this later.
register-first-new = A new register
register-first-use = Use this register
register-registers = Change register…
register-registers-title = Change register
register-registers-moves = Changes made in this workspace will go to { $name }. The agents here keep their level of access, for that register.
register-registers-hint = Choose a register to see its team and its extra fields.
register-registers-empty = You have no register yet. A new one is empty, and any workspace can use it.
register-registers-elements = Elements
register-registers-workspaces = Workspaces
register-new = New register…
register-new-title = New register
register-rename = Rename…
register-rename-title = Rename { $name }
register-team-taken = Used by { $name }
register-delete-register-title = Delete { $name }
register-delete-register-verb = Delete this register
register-delete-register-unpublished = { $count ->
    [one] 1 change is not published.
   *[other] { $count } changes are not published.
}
register-delete-register-team = Your team’s register stays as it is.
register-delete-register-type = To delete it, type { $name }

## Copying from another register, and which register a page is for (SM-RG-50 to SM-RG-53)
register-copy = Copy from another register…
register-copy-title = Copy to { $register }
register-copy-verb = Copy
register-copy-from = From
register-copy-choose = Choose a register
register-copy-chosen = { $count ->
    [0] Nothing chosen yet.
    [one] 1 chosen. It becomes a new item in { $register }, even where it has one of the same name. Later changes to one do not reach the other.
   *[other] { $count } chosen. They become new items in { $register }, even where it has one of the same name. Later changes to one do not reach the other.
}
register-copy-most = At most 100 at a time
register-copy-no-patterns = This register has no reference patterns.
register-copy-no-principles = This register has no architecture principles.
register-copy-no-elements = This register has no elements.
register-copied = { $count ->
    [one] Copied 1 item to { $register }.
   *[other] Copied { $count } items to { $register }.
}
register-left-out = Left out, because it belongs to { $register }:
register-left-field = { $on }: the extra field { $name }
register-left-approved = { $on }: the approved item { $name }
register-left-family = { $on }: the family { $name }
register-left-parent = { $on }: the parent { $name }
register-left-objective = { $on }: the objective { $name }
register-left-pattern = { $on }: the reference pattern { $name }
register-left-initiative = { $on }: the initiative { $name }
register-left-clash = { $on }: the clash with { $name }
register-left-assessments = { $count ->
    [one] { $on }: 1 assessment
   *[other] { $on }: { $count } assessments
}
register-left-exceptions = { $count ->
    [one] { $on }: 1 exception
   *[other] { $on }: { $count } exceptions
}
register-import-from = From the register { $register }
register-import-into = Into { $register }
register-pdf-title = { $view } · { $register }
register-access-for = For this workspace’s architecture.

## Architecture principles (SM-RG-38 to SM-RG-41)
register-principles = Architecture principles
register-principles-about = Rules for how your architecture is built and changed. What Ordin decides for you in this workspace is set in Principles…, in the workspace's menu.
register-principles-all = All principles
register-principles-empty = An architecture principle is a rule your systems should follow.
register-principles-how = Add one to see which of them do.
register-principles-many = You have { $count } agreed principles. A set of 10 to 20 is easier to apply.
register-principles-show-retired = Show retired
register-principles-in-agreed = Agreed ({ $count })
register-principles-in-draft = Drafts ({ $count })
register-principles-in-retired = Retired ({ $count })
register-principles-order = Order
register-principles-must-first = Must first
register-principles-should-first = Should first
register-principle-add = Add a principle…
register-principle-add-title = Add a principle
register-principle-one = Principle
register-principle-area = Area
register-principle-area-general = General
register-principle-area-business = Business
register-principle-area-product = Product
register-principle-area-application = Application
register-principle-area-data = Data
register-principle-area-technology = Technology
register-principle-area-security = Security
register-principle-area-governance = Governance
register-principle-strength = Strength
register-principle-strength-must = Must
register-principle-strength-should = Should
register-principle-strength-must-says = Must: a departure needs an exception
register-principle-strength-should-says = Should: a departure needs a reason
register-principle-state = State of the principle
register-principle-state-draft = Draft
register-principle-state-agreed = Agreed
register-principle-state-retired = Retired
register-principle-agreed-on = Agreed on { $date }
register-principle-statement = Statement
register-principle-why = Why
register-principle-practice = What it means in practice
register-principle-lines = One on each line
register-principle-test = How to test it
register-principle-applies = Applies to
register-principle-tags = Only with these tags
register-principle-tags-hint = Separated by commas
register-principle-more = More
register-principle-code = Code
register-principle-sources = Sources
register-principle-objectives = Objectives it serves
register-principle-objectives-none = There are no objectives here yet.
register-principle-objectives-how = Objectives are elements of your architecture. To make a new one, choose Add an element… in the ⋯ menu of Architecture, with the type Objective.
register-principle-patterns = Patterns that put it into practice
register-principle-initiatives = Initiatives that do the work
register-principle-clashes = Clashes with
register-principle-clash-note = How to settle it
register-principle-clash-add = Add a clash
register-principle-clash-remove = Remove this clash
register-principle-guidance = Guidance only
register-principle-guidance-says = Guidance only. It will not be checked against your systems.
register-principle-fixed = This principle is agreed. Change it back to draft to edit its wording.
register-principle-same-code = Same code as { $names }
register-principle-count-departs = { $count ->
    [one] 1 departs
   *[other] { $count } depart
}
register-principle-count-departs-explained = { $count ->
    [one] 1 departs, explained
   *[other] { $count } depart, explained
}
register-principle-count-accepted = { $count } accepted
register-principle-count-not-assessed = { $count } not assessed
register-principle-count-not-relevant = { $count } not relevant
register-principle-count-follows = { $count ->
    [one] 1 follows
   *[other] { $count } follow
}
register-principle-by-agent = { $count ->
    [one] 1 of these was assessed by an agent
   *[other] { $count } of these were assessed by an agent
}
register-principle-stand = How your systems stand
register-principle-show = Show
register-principle-show-departures = Departures
register-principle-show-not-assessed = Not assessed
register-principle-show-all = All
register-principle-none-fit = Nothing in your architecture is of a kind this principle applies to.
register-principle-none-shown = Nothing to show here.
register-principle-first = Showing the first 2,000.
register-principle-not-yet = The check starts when the principle is agreed.
register-principle-col-item = Item
register-principle-col-result = Result
register-principle-col-note = Note or reason
register-principle-col-date = Date
register-principle-result-follows = Follows
register-principle-result-not-relevant = Not relevant
register-principle-result-accepted = Accepted until { $date }
register-principle-result-departs = Departs
register-principle-result-departs-explained = Departs, explained
register-principle-result-not-assessed = Not assessed
register-principle-exception-ended = Exception ended on { $date }
register-principle-agent = By an agent
register-principle-earlier = Made for an earlier wording
register-principle-suggested = Suggested: follows, because it meets { $pattern }
register-principle-twice = Assessed twice
register-principle-assessed-on = Assessed on { $date }
register-principle-changed-on = Item last changed on { $date }
register-principle-agree = Mark as agreed
register-principle-to-draft = Change back to draft
register-principle-retire = Mark as retired
register-count-assessments = { $count ->
    [one] 1 assessment
   *[other] { $count } assessments
}
register-assess = Assess…
register-assess-title = Assess { $element }: { $principle }
register-assess-follows = Confirm as follows
register-assess-confirm = Confirm
register-assess-remove = Remove the assessment
register-assess-remove-second = Remove the second one
register-exception-edit = Edit the exception…
register-principle-exception-title = Exception for { $element }: { $principle }
register-principle-exception-ends = Last day
register-principle-exception-initiative = Initiative that ends it
register-principle-departs-from = Departs from { $principle }

## Architecture principles elsewhere (SM-RG-42)
register-card-principles = Principles
register-card-serving = Principles that serve it
register-departures = Departures from principles
register-departure = { $element } departs from { $principle }.

## Import from LeanIX (SM-CI-1 to SM-CI-7)
register-leanix = Import from LeanIX…
register-leanix-title = Import from LeanIX
register-leanix-what = Copies items from your LeanIX workspace { $workspace } into { $register }. Nothing in LeanIX is changed.
register-leanix-which = What to bring in
register-leanix-read = Read LeanIX
register-leanix-settings = Open Settings
register-leanix-starting = Reading LeanIX…
register-leanix-reading = Reading { $types }: { $read } of { $total }
register-leanix-reading-types = Reading { $types }
register-leanix-stop = Stop
register-leanix-types-application = applications
register-leanix-types-it-component = technology components
register-leanix-types-business-capability = business capabilities
register-leanix-types-organisation = organisations
register-leanix-types-data-object = data
register-leanix-types-interface = interfaces
register-leanix-types-provider = suppliers
register-leanix-types-technical-stack = technical stacks
register-leanix-types-initiative = initiatives
register-leanix-types-objective = objectives
register-leanix-types-platform = platforms
register-leanix-first = The first { $shown } of { $total }.
register-leanix-both = Different in both
register-leanix-both-hint = You and LeanIX both changed these. Yours stays unless you choose LeanIX’s.
register-leanix-theirs = LeanIX’s: { $value }
register-leanix-theirs-all = Use LeanIX’s for all
register-leanix-mine-all = Keep all mine
register-leanix-gone = No longer in LeanIX
register-leanix-gone-hint = These stay in your register unless you tick them.
register-leanix-gone-access = An item can also be missing because you may not see it in LeanIX.
register-leanix-gone-all = Delete all of these too
register-leanix-link = Link: { $name }
register-leanix-deleted = Deleted here earlier
register-leanix-deleted-hint = You deleted these, so they stay away unless you tick them.
register-leanix-deleted-all = Bring all of these back
register-leanix-rows = New and changed
register-leanix-not = Not brought in
register-leanix-valid-from = Valid from
register-leanix-valid-to = Valid to
register-leanix-not-type-not-in-leanix = { $name }: your LeanIX workspace has no such type.
register-leanix-not-type-has-no-place = { $count ->
    [one] { $name }: 1 item. Your register has no such type.
   *[other] { $name }: { $count } items. Your register has no such type.
}
register-leanix-not-parent-has-no-place = { $count ->
    [one] { $name }: 1 item is part of another in LeanIX. Your register does not keep that for this type.
   *[other] { $name }: { $count } items are part of another in LeanIX. Your register does not keep that for this type.
}
register-leanix-not-other-end-not-here = { $count ->
    [one] { $name }: 1 link leads to an item that is not here.
   *[other] { $name }: { $count } links lead to items that are not here.
}
register-leanix-not-value-unknown = { $count ->
    [one] { $name }: 1 item has a value your register does not know.
   *[other] { $name }: { $count } items have a value your register does not know.
}
register-leanix-not-shortened = { $count ->
    [one] { $name }: 1 text was too long and is shortened.
   *[other] { $name }: { $count } texts were too long and are shortened.
}
register-leanix-not-relations = { $count ->
    [one] Links of 1 other kind, which your register does not have.
   *[other] Links of { $count } other kinds, which your register does not have.
}
register-leanix-same-name = { $count ->
    [one] 1 new item has the same name as an item you already have. It is added beside it.
   *[other] { $count } new items have the same name as an item you already have. They are added beside it.
}
register-leanix-count-items = { $count ->
    [one] 1 item
   *[other] { $count } items
}
register-leanix-count-links = { $count ->
    [one] 1 link
   *[other] { $count } links
}
register-leanix-ask = { $count ->
    [one] Import 1 item and delete what you ticked?
   *[other] Import { $count } items and delete what you ticked?
}
register-leanix-kept = { $count ->
    [one] You kept your own value in 1 place.
   *[other] You kept your own value in { $count } places.
}
register-leanix-deletes = Deletes { $items } from your draft.
register-leanix-done = Done
register-leanix-in-step = These changes then go to your team like the rest of the workspace.
register-leanix-from = From LeanIX, read { $date }.
register-leanix-differs = LeanIX has another { $field }:
