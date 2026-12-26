## The architecture register screens (ScreensModule.md SM-RG-1 to SM-RG-15). Drawn only by a build with
## the `register` switch.

tree-architecture = Architecture
tree-architecture-show = Show the architecture views
tree-architecture-hide = Hide the architecture views
register-one-for-all = The same register in all your workspaces.
register-heading = Architecture register
register-tier-local = Your draft
register-tier-shared = Shared, revision { $revision }
register-tier-switch = Show
register-publish = Publish
register-publish-count = { $count ->
    [one] Publish 1 change
   *[other] Publish { $count } changes
}
register-menu = More actions
register-pull = Pull from the team server
register-connect = Connect to a team…
register-declare = Declare an extra field…
register-close = Close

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
register-edit = Edit
register-refused = { $count ->
    [one] Someone published newer changes to 1 item. Pull them, choose what to keep, then publish again.
   *[other] Someone published newer changes to { $count } items. Pull them, choose what to keep, then publish again.
}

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
register-trend = Trend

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
register-declare-title = Declare an extra field
register-declare-type = For
register-declare-key = Name in the register
register-declare-label = Label
register-declare-kind = Kind of value
register-declare-values = Choices, one per line
register-declare-save = Declare
register-declare-cancel = Cancel
register-kind-string = Text
register-kind-enum = Choice
register-kind-number = Number
register-kind-date = Date
register-kind-boolean = Yes or no

## Agent access (SM-RG-4)
register-access = Architecture register
register-access-none = No access
register-access-read = Read
register-access-read-and-edit = Read and edit my draft
register-access-read-edit-and-ask-to-publish = Read, edit and ask to publish
register-report-landscape = Landscape
register-report-changes = Changes between revisions
register-report-radar = Technology radar
register-report-roadmap = Roadmap
register-report-maturity-gap = Maturity gaps
register-report-dependency-impact = Dependencies
register-report-portfolio = Application portfolio
register-report-matrix = Matrix

## Connecting to a team, newer revisions and choices
register-newer = Newer shared revision: { $revision }
register-conflicts = { $count ->
    [one] 1 item needs a choice.
   *[other] { $count } items need a choice.
}
register-conflicts-open = Choose what to keep
register-state-links = Links changed
register-connect-title = Connect to a team
register-connect-choose = Your teams
register-connect-team = { $team } on { $server }
register-connect-none = None of your team servers offers a shared register yet. Connect to a team server in Settings, under Servers, then come back.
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
register-relation-save = Add
register-relation-remove = Remove the relation to { $name }
register-delete-ask = Delete { $name }?
register-delete-links = { $count ->
    [0] It has no relations.
    [one] Its 1 relation goes with it.
   *[other] Its { $count } relations go with it.
}
register-delete-confirm = Delete

## Views with nothing to draw yet (SM-RG-12)
register-empty-how = To add one, choose Add an element… in this screen's ⋯ menu, or ask Ordin to do it.
register-inventory-empty = Nothing in the register yet. Each kind of element appears here with its count.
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
register-overlap-applications-empty = No capability is supported by more than one application.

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
