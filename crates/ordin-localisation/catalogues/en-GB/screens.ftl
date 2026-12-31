# Words of the desktop shell: the side rail, the tree, the tabs, the conversation panel, the
# confirmation and quit dialogs and the error line (ScreensModule.md, Message catalogue entries).
# Other parts of the screens module keep their words in their own `screens-<area>.ftl` file; an id is
# defined in exactly one file. `{ $product }` and `{ $coordinator }` are filled from the brand.

rail-home = Home
rail-home-count = Home, { $count } new
rail-search = Search or go to…
rail-language = Language
rail-language-settings = Language settings…
# SM-TS-1: the side rail's Text size button and its menu; $percent is the size in use.
rail-text-size = Text size, { $percent }%
rail-text-size-menu = Text size
text-size-percent = { $percent }%
text-size-default = Default size
rail-new-workspace = New workspace
rail-new-workspace-create = Create
# SM-TW-3: under New workspace, on this computer only (ADR-121).
rail-open-team-workspace = Open a team workspace…
rail-collapse-all = Collapse all
rail-expand = Expand
rail-workspaces = Workspaces
rail-resize = Resize the side panel
pane-rail-collapse = Hide the side panel
pane-rail-restore = Show the side panel
pane-conversation-collapse = Hide the conversation
pane-conversation-restore = Show the conversation
pane-agent-work = Work with agents: a wide conversation, the side panel folded
pane-focus-screen = Focus on this screen
pane-focus-screen-waiting = Focus on this screen · { $count } waiting for you
agent-runs-heading = Agent work in this workspace
agent-runs-open = Open
agent-runs-title = Agent work
agent-runs-list = Agent work in { $name }
agent-runs-show = Show the agent work
agent-runs-hide = Hide the agent work
agent-runs-none-code = No coding tasks running.
code-task-new = New coding task…
code-task-title = New coding task
code-task-what = What should it do?
code-task-hint = Each task works on its own copy. Up to three run at once.
code-task-start = Start
rail-settings = Settings
rail-server-on = On { $server }
rail-server-not-connected = Not connected · as of { $time }

tree-documents = Documents
tree-own-folder = Documents
# SM-LF-8: the own folder's root row in the Move dialog and the folder pickers.
tree-documents-root = Documents
tree-memory-clear = Clear memory…
tree-folder-empty = Nothing in here yet
# SM-DS-2: the Documents screen of a workspace with no place linked yet.
documents-no-places = No documents are linked to this workspace yet. Use Add to this workspace to link a folder, a site or a space.
tree-agents = Agents
tree-agent-made-of = What it's made of
tree-workflows = Workflows
tree-dashboards = Dashboards
tree-email = Email
tree-telegram = Telegram
tree-slack = Slack
tree-running = Running now
tree-knowledge = Knowledge
tree-wiki = Wiki
tree-knowledge-group-show = Show Wiki and Memory
tree-knowledge-group-hide = Hide Wiki and Memory
tree-knowledge-old = A page may be out of date
# SM-KT-2: the unfolded Knowledge row.
tree-knowledge-show = Show the pages
tree-knowledge-hide = Hide the pages
tree-show-all = Show all…
tree-knowledge-none = No pages yet.
tree-node-menu = Actions for { $name }
tree-memory = Memory
# SM-TW-7, SM-TW-8: a team workspace's activity (ADR-121).
tree-team-activity = Team activity
# SM-TW-13 (amended January 2026, user decision): entries of a workspace's ⋯ menu; `tree-shared` is also
# the accessible name of a team workspace's icon on its row.
tree-share = Share with your team…
tree-shared = Shared with your team
# A document's or folder's ⋯ menu (amended January 2026, user decision): each asks Ordin in the conversation.
tree-add-to-knowledge = Add to the wiki
tree-add-to-memory = Add to memory
tree-ask-text-knowledge = Write a knowledge page from “{ $title }”.
tree-ask-text-memory = Add the facts in “{ $title }” to memory.

screen-settings = Settings
screen-diagnostics = Diagnostics
screen-approval = Approval
screen-document = Document
screen-run = Progress
run-screen-asked = Asked: { $brief }
run-screen-waiting-sub-agents = Waiting for { $n } of its own agents to finish.
run-screen-show-all = Show all
run-screen-show-less = Show less
run-screen-show-request = Show full request
run-screen-hide-request = Hide full request
run-screen-no-message = It left no message.
run-screen-try-again = Try again
run-steer = Message for this run only
run-steer-send = Send
run-screen-waiting = Nothing has started yet: the conversation needs you first.
screen-crew = Crew progress
screen-team-activity = Team activity
# SM-TF-1 to SM-TF-8: a task's form (ADR-119).
screen-task-form = Task
task-form-gone = This task isn't available any more.
task-form-close = Close
task-form-unreadable = This task can't be started from here. Ask Ordin in the conversation instead.
task-form-details-label = What should the agent do?
task-form-cancel = Cancel
task-form-optional = (optional)
task-form-required-mark = (required)
task-form-choose-document = Choose a document…
task-form-chosen-document = { $file }, in { $folder } of { $place }
task-form-chosen-document-top = { $file }, in { $place }
task-form-browser-title = Choose a document
task-form-browser-search = Search by file name
task-form-browser-none = No file has that name.
task-form-browser-empty = This folder is empty.
task-form-step-up = One more
task-form-step-down = One less
task-form-change-document = Choose another
task-form-add-document = Add
task-form-remove-document = Remove { $name }
task-form-documents-count = { $count } of { $max } documents
task-form-no-choice = None
task-form-access = When this task starts, { $agent } can read { $folders }, for this task and later ones.
task-form-required = Fill this in to start.
task-form-required-document = Choose a document to start.
task-form-required-documents = Choose at least two documents to start.
task-form-too-long = This is too long. Keep it to { $max } characters.
task-form-not-a-number = Enter a number, such as 2 or 3.5.
task-form-not-a-whole-number = Enter a whole number, such as 2.
task-form-not-a-date = Enter a whole date.
task-form-too-few-documents = This field takes two or more documents.
task-form-too-many-documents = Choose at most { $max } documents.
task-form-not-a-choice = Choose one of the options.
task-form-document-gone = { $name } isn't in this workspace any more. Choose another document.
task-form-changed = This task has changed since the form opened. Check the fields and try again.
task-form-starting = Starting…
task-form-started = Started. { $agent } is working on { $task }.
task-form-sent = Sent. The work has started.
screen-unknown = Page

# HS-TW-1, HS-TW-2: a colleague's added agent or access, waiting in Needs you.
needs-you-team-grant = { $person } added { $agent } — allow it?
needs-you-team-grant-unconfirmed = Someone added { $agent } — allow it? (says it was { $person })
needs-you-team-grant-gone = This was already answered.
# HS-TW-SY-1: a team workspace's expired sign-in, waiting in Needs you.
needs-you-team-sync-sign-in = Sign in again so { $workspace } keeps in step with your team

conv-needs-you = Needs you
# A turn that ended with no reply (ScreensModule.md SM-RF-1).
conv-turn-failed = Ordin couldn't get an answer this time. Try again; if it happens again, choose Save logs for support… in Settings › Diagnostics.
conv-header-conversation = Conversation
conv-resize = Resize the conversation
conv-send = Send
conv-message-too-long = This message has { NUMBER($count) } characters. The most is { NUMBER($max) }. Shorten it, or send it in parts.
# SM-AB-1: above an agent's message when its name is not known.
conv-agent-speaker = Agent
# SM-AB-2: the bar above the message box while an agent holds the conversation.
conv-talking-to = Talking to { $agent }
conv-back-to-ordin = Back to { $coordinator }
# SM-AB-3: the message box while an agent holds the conversation.
conv-answer-agent = Answer { $agent }…
# SM-AB-5: a builder run.
builder-run-title = Building an agent
builder-run-round = Round { $round } of { $cap }
builder-run-status-drafting = Drafting
builder-run-status-reviewing = Being checked
builder-run-status-passed = Passed
builder-run-status-stopped = Stopped
builder-run-status-abandoned = Abandoned
builder-stop-round-cap = Every round is used and some checks still fail.
builder-stop-repeated-failure = The same check failed twice in a row.
builder-stop-missing-fact = It needs a fact only you can give.
builder-stop-reviewer-unavailable = The reviewer didn't answer in time.
builder-stop-person-refused = You chose not to go on.
builder-stop-incomplete-description = The description isn't finished yet.
builder-stop-authority-conflict = The description says two different things about what the agent may do.
builder-run-verdicts = Checks
builder-verdict-pass = Passes
builder-verdict-fail = Fails
builder-run-failing = Still failing
builder-run-waived = Waived
builder-waive = Waive
builder-waive-title = Waive this check?
builder-waive-body = The agent will be accepted without it.
builder-run-read-report = Read the report
builder-run-report = Report
# SM-AB-6: an improve run's proposal.
builder-proposals = Proposed changes
builder-proposal-applied = Applied
builder-proposal-cannot = Can't be done: { $reason }
builder-apply-ticked = Apply the ticked changes
# SM-AB-11: a passed build or fix is added to My agents.
builder-add-to-my-agents = Add to my agents
builder-run-newer = A newer run, { $run }, has passed. Add the agent from that run.
builder-adding = Adding it to My agents…
builder-added = { $agent } is in My agents and in this workspace.
builder-added-finish = { $agent } is in My agents. Finish adding it on its page.
# SM-AB-14: Show in folder on a run whose folder is not on disk yet.
builder-run-folder-missing = This run's folder isn't there yet. It appears once the builder writes the agent's first files.
# SM-AB-5: the agent builder's runs under its node in the tree, each opening its run screen.
builder-runs = Builder runs
builder-operation-build = Build an agent
builder-operation-build-skill = Build an ability
builder-operation-review = Review an agent
builder-operation-fix = Fix an agent
builder-operation-import = Bring in an agent
builder-operation-improve = Improve an agent
builder-operation-add-skill = Add an ability
# SM-CV-1: read before the person's own message in the conversation (screen readers).
conv-you-said = You said
conv-summarise = Summarise
conv-clear = Clear
conv-earlier = Earlier
conv-earlier-name = Earlier conversations
conv-earlier-count = Earlier ({ $count })
conv-earlier-label = Earlier conversations ({ $count })
# The working line below the last item while Ordin works on a turn (ScreensModule.md SM-WK-1).
ordin-working = Ordin is working…
ordin-working-for = Ordin is working… { $seconds } s
# $doing is one of the ordin-doing-* phrases (OrdinHost.md OH-WK-1).
ordin-working-doing = Ordin is { $doing }… { $seconds } s
# SM-WK-4: what Ordin's run waits for, in place of the working line.
ordin-waiting-sign-in = Waiting for you to sign in to { $harness }
ordin-waiting-sign-in-action = Sign in
ordin-waiting-approval = Waiting for your approval in Needs you
ordin-waiting-elsewhere = Waiting for the decision in Slack
# Shown when new items arrive while the person has scrolled up to read (SM-SCR-1).
conv-jump-newest = New messages ↓
conv-tab-close = Close tab · the conversation is kept

## Icon-only buttons (ScreensModule.md amendment *Icons*, SM-IC-3): accessible name and tooltip.
screen-tab-close = Close { $title }
screen-tab-menu = Tab actions for { $title }
screen-tab-menu-close = Close
screen-tab-menu-close-others = Close others
screen-tab-menu-close-right = Close tabs to the right
screen-tab-menu-close-all = Close all
conv-tab-close-named = Close the conversation tab for { $name }
conv-hide = Hide the conversation
message-dictate = Dictate
message-dictate-tip = Speak instead of typing
more-actions-for = More actions for { $name }
more-actions-tip = More actions

card-close = Close
card-open = Open
card-waiting = Waiting for you

home-new = new

confirm-cancel = Cancel
confirm-clear-title = Clear this conversation?
confirm-clear-body = Ordin forgets what was said here and starts a new conversation. This one stays readable in Earlier conversations. Summarise instead keeps this conversation going. What you typed in the message box is removed.
confirm-clear-box-title = Clear what you typed?
confirm-clear-box-body = There are no messages here to clear. What you typed in the message box is removed.

quit-title = Quit { $product }?
quit-body = { $count } agents are still working. They stop now; what they have written so far is kept.
quit-verb = Quit
quitting = Closing { $product }…
quitting-sessions = Closing { $product } — stopping agent sessions, please wait…

error-try-again = Try again
error-sign-in-again = Sign in again
error-reference = Reference { $reference }
error-needs-newer-version = This needs a newer version of ordin.

server-waiting-for = Waiting for { $server }
server-cannot-reach = Can't reach { $server } right now. ordin will keep trying while it's open.
server-ended = This computer is no longer connected to { $server }.
server-version-server-older = { $server } is older than ordin. Some things won't work until it's updated.
server-version-desktop-older = Update ordin on this computer to use { $server }.

# ---- Catch-up of words (ScreensModule.md, New messages) ------------------------------
screen-handover = Handover

# ---- Run-state labels (ScreensModule.md, rules from the HLD: run state table; `state-<stored state>`, underscores as hyphens) ----
# `paused` has three labels by condition in the table, so it has no plain id; its three ids follow (SM-RS-3).
state-queued = Waiting to start
state-running = Working
state-stopped-at-limit = Stopped — reached its limit
state-failed = Couldn't finish
state-interrupted = Interrupted
state-no-reply = No answer yet
state-abandoned = Not used (stopped crew)
state-completed = Done
state-cancelled = Stopped
state-paused-approval = Waiting for you
state-paused-slack = Waiting for you in Slack
state-paused-closed = Paused while ordin was closed
# The states only a crew run has (SM-RS-6).
state-starting = Starting
state-finished = Done
state-escalated = Handed back to you
state-killed = Stopped


## Add to this workspace and removing a link (ScreensModule.md amendment January 2026, SM-AW-1 to SM-AW-4, SM-RL-1, SM-RL-2).
add-title = Add to this workspace
add-intro = Nothing is copied. Ordin keeps a link to where things live and only reads them until you approve a change.
add-sharepoint = SharePoint
add-sharepoint-line = SharePoint sites and libraries, typically Word and PowerPoint
add-confluence = Confluence
add-confluence-line = Spaces and page trees
add-local = This computer
add-local-line = A folder on this computer
add-code = A code repository on this computer
add-code-line = A folder that holds a Git repository; it appears under Code
# A code repository on GitHub (ScreensModule.md SM-CL-8)
add-github = A code repository on GitHub
add-github-line = Get a copy from its GitHub address and choose the branch; it appears under Code
add-github-title = Get a repository from GitHub
add-github-address-label = Repository address
add-github-address-placeholder = https://github.com/owner/name
add-github-show-branches = Show branches
add-github-found = Found { $repository }
add-github-branch-label = Branch
add-github-branch-default = (default)
add-github-branches-truncated = Only the first 5 000 branches are listed.
add-github-destination = It will be saved in { $path }
add-github-choose-folder = Choose another folder…
add-github-get = Get repository
add-github-getting = Getting { $repository } on { $branch }…
add-github-stop = Stop
add-github-stopped = Stopped. Nothing was saved.
add-github-existing = { $path } already had this repository, so it was linked as it is.
add-github-sign-in-line = This repository needs you to sign in to GitHub.
add-email = Email…
add-email-line = Messages from the senders you choose, or a folder in your mailbox
add-linked = Linked
add-search-label = Find a site, library, space or page
add-search-none = Nothing found for “{ $query }”. Try other words.
add-add = Add
add-back = Back
add-sign-in-microsoft = Sign in with Microsoft
add-sign-in-confluence = Sign in to Confluence
add-sign-in-line = Sign in once with your work account so Ordin can reach it; your browser opens. ordin keeps the sign-in on this computer.
add-sign-in-reason = To list the places you can add to this workspace
add-confluence-not-configured = Confluence isn't set up on this computer yet.
add-open-settings = Open Settings
add-choose-folder = Choose a folder…
add-onedrive-open = Use a folder OneDrive syncs
add-onedrive-title = SharePoint through OneDrive
add-onedrive-line = OneDrive can keep a SharePoint library on your computer, and ordin reads it from there. You don't need to sign in to Microsoft in ordin.
add-onedrive-step-1 = Open the SharePoint library in your web browser.
add-onedrive-step-2 = Select Sync. OneDrive adds the library to your computer.
add-onedrive-step-3 = Choose that folder here. On a Mac it's under your OneDrive folder in the Finder sidebar; on Windows it's under your organisation's name in File Explorer.
add-onedrive-choose = Choose the synced folder…
add-added = Added
add-added-line = { $name } is linked to this workspace.
add-reading = Reading { $read } of { $listed } documents…
add-show-documents = Show documents
add-more = Add something else
tree-add = Add to this workspace…
tree-add-documents = Add documents…
conv-delete = Delete…
conv-delete-title = Delete “{ $name }”?
conv-delete-body = The conversation and its messages are deleted from this computer. This can't be undone. Pages Ordin kept from it stay.
conv-delete-verb = Delete
conv-deleted = Deleted “{ $name }”.
tree-bin-done = Moved “{ $name }” to your computer's Bin.
tree-bin-undo = Undo
show-in-finder = Show in Finder
show-in-folder = Show in folder
move-to = Move to…
move-title = Move { $name }
move-verb = Move here
move-clash = There's already something called { $name } there.
move-keep-both = Keep both
move-done = Moved { $name } to { $folder }.
# Folders in the tree (ScreensModule.md SM-FO-13)
folder-open = Open
# A new document in the tree (SM-ND-1, SM-ND-2)
doc-new = New document…
doc-new-name = Name of the new document in { $folder }
doc-new-creates = Creates { $name }
folder-new = New folder…
folder-new-title = New folder in { $folder }
folder-create = Create
folder-rename-item = Rename…
folder-rename-title = Rename { $name }
folder-rename = Rename
folder-bin = Move to Bin…
folder-bin-confirm = Move { $name } and everything in it to the Bin?
# SM-LF-7: the question when links are filed in the folder or below it.
folder-bin-confirm-links = Move { $name } and everything in it to the Bin? Its { $links } { $links ->
    [one] link moves
   *[other] links move
  } to { $parent }.
# SM-LF-6: a folder row's item that opens Add to workspace for that folder.
folder-add-link = Add link…
folder-binned = Moved { $name } and { $count } files to the Bin.
# SM-GR-8: a group of the own folder whose name is taken, and a group with no folder sent to the Bin.
group-exists = There's already a folder called { $name } here.
group-binned = Moved { $name } to the Bin.
folder-undo = Undo
folder-pick-title = Choose a folder
folder-name = Name
files-add = Add files…
files-add-here = Add here
files-added = Added { $count } files to { $folder }.
add-copy-files = Copy files from this computer…
knowledge-new-page = New page…
knowledge-new-title = New wiki page
knowledge-folder = Folder
knowledge-folder-top = Top level
knowledge-folder-change = Change…
knowledge-create = Create page
folder-choose = Choose
tree-remove-link = Remove from this workspace…
tree-link-page-not-read = This page has not been read yet. Try again in a moment.
remove-link-title = Remove “{ $name }” from this workspace?
remove-link-body = Your documents stay where they are. Agents in this workspace can no longer use them.
remove-link-verb = Remove
remove-link-done = Removed the link to “{ $name }”. The documents are untouched where they live.
# Removing a downloaded copy's link (ScreensModule.md SM-CL-8)
remove-copy-label = The copy Ordin downloaded
remove-copy-keep = Keep the copy on this computer
remove-copy-delete = Move the copy to the bin
remove-copy-unsaved = The copy has { $files } changed files, { $commits } commits not on GitHub and { $stashes } stashes. They go to the bin with it.
remove-copy-deleted = Removed “{ $name }” and moved its copy to the bin.
remove-copy-kept = Removed “{ $name }”, but kept its copy:
jira-remove-line = Nothing in Jira changes.
# Getting memory ready (ScreensModule.md amendment 2026-01-28, SM-MD-1 to SM-MD-6).
memory-models-title = Getting memory ready
memory-models-ask = To remember things for you, Ordin needs a one-time download of { $size } MB from { $host }.
memory-models-download = Download
memory-models-resume = Carry on downloading
memory-models-not-now = Not now
memory-models-progress = Downloading { $received } of { $size } MB…
memory-models-stop = Stop
memory-models-checking = Checking the download…
memory-models-ready = Memory is ready.
memory-models-try-again = Try again
# Renaming, archiving and the Bin for workspaces (ScreensModule.md, amendment January 2026, SM-WS-2 to SM-WS-8).
ws-rename = Rename…
ws-rename-field = New name for the workspace
ws-rename-verb = Rename
ws-renamed = Renamed the workspace to “{ $name }”.
ws-show-heading = Show in this workspace
ws-show-here = Only on this computer
ws-show-minutes-busy = A recording or a file is being worked on
ws-show-connected = Connected. Disconnect it first.
ws-show-knowledge-hidden = Ordin still remembers, and still uses what is in it.
function-not-shown = { $name } is not shown in this workspace.
function-show = Show it
ws-archive = Archive
ws-archived = Archived “{ $name }”. It's under Archived, below your workspaces.
ws-restore = Restore
ws-restored = Restored “{ $name }”.
ws-remove = Remove workspace…
ws-bin-title = Move this workspace to the Bin?
ws-bin-body = It goes to the Bin, with its links, conversation and history. You can restore it from there. Your documents stay where they are.
ws-bin-unsent = It also takes { $count } { $count ->
    [one] change
   *[other] changes
  } not yet sent back: { $documents }.
ws-bin-verb = Move to Bin
ws-binned = Moved “{ $name }” to the Bin. Your documents are where they were.
ws-undo = Undo
rail-archived = Archived
rail-archived-count = Archived, { $count }
rail-bin = Bin
rail-bin-count = Bin, { $count }
archived-title = Archived workspaces
archived-lead = Workspaces you archived. Restore one to work in it again.
archived-none = No workspace is archived.
bin-title = Bin
bin-lead = Workspaces you removed. Each keeps its links, conversation, history and changes not yet sent back until you empty the Bin. Your documents were never moved. A document you move to the Bin goes to your computer's own Bin or Trash, not to this one.
bin-removed-on = Removed { $date }
bin-restore = Restore
bin-delete = Delete now…
bin-empty = Empty Bin…
bin-none = The Bin is empty.
bin-restored = Restored “{ $name }”, with its conversation, history and changes not yet sent back.
bin-delete-title = Delete “{ $name }” now?
bin-delete-body = Its links, conversation and history are deleted. Your documents stay where they are. This can't be undone.
bin-delete-unsent = { $count } { $count ->
    [one] change
   *[other] changes
  } not yet sent back { $count ->
    [one] is
   *[other] are
  } lost: { $documents }.
bin-delete-verb = Delete
bin-deleted = Deleted “{ $name }”.
bin-empty-title = Empty the Bin?
bin-empty-body = { $count ->
    [one] One workspace is
   *[other] { $count } workspaces are
  } deleted, with their links, conversation and history: { $names }. Your documents stay where they are. This can't be undone.
bin-empty-verb = Empty Bin
bin-emptied = Emptied the Bin: { $count ->
    [one] one workspace
   *[other] { $count } workspaces
  } deleted.

## The Code group in the side tree (ScreensModule.md SM-CG-1 to SM-CG-4)
tree-code = Code
code-row-waiting = { $count } { $count ->
    [one] change
   *[other] changes
} waiting for your review
code-open-changes = Review changes
code-open-terminal = Open terminal
code-open-settings = Project settings
code-open-in-editor = Open in editor
code-copy-path = Copy path

## The Code group's Phase 8 items and a repository document (ScreensModule.md SM-CG-1, SM-CG-3, SM-CG-5, SM-CG-6)
code-row-both-changed = { $count } { $count ->
    [one] change
   *[other] changes
} waiting — you and the agent both changed this file
# SM-CT-3: the accessible name of a Code row's Git mark (M, A, R, C).
code-row-git-modified = Changed
code-row-git-new = New
code-row-git-renamed = Renamed
code-row-git-conflicted = Conflict
code-check-documents = Check the code against the documents
code-show-as-document = Show as a document
code-show-in-code = Show in Code
# SM-MK-3, SM-MK-4: a Makefile's targets above the code editor.
makefile-targets = Targets
makefile-run = Run
makefile-run-target = Run { $target }
makefile-unsaved = Runs the saved Makefile
# SM-CP-1 to SM-CP-9: the Commit pane in the side rail, and a file's diff.
commit-open = Commit…
commit-pane-title = Commit
commit-pane-close = Close the Commit pane
commit-pane-resize = Resize the Commit pane
commit-pane-count = { $chosen } of { $total } { $total ->
    [one] file
   *[other] files
}
commit-pane-review-first = An agent's change to this file is waiting for your review.
commit-pane-nothing = Nothing to commit
commit-pane-message = Commit message
commit-pane-commit = Commit
commit-pane-commit-push = Commit and push
commit-pane-committing = Committing…
commit-pane-done = Committed { $count } { $count ->
    [one] file
   *[other] files
}
commit-pane-pushed = Committed and pushed { $count } { $count ->
    [one] file
   *[other] files
}
commit-pane-not-pushed = Committed { $count } { $count ->
    [one] file
   *[other] files
}, not pushed
code-row-git-deleted = Deleted
file-diff-title = Changes to a file
code-also-in-code = Also { $path } in Code
code-check-question = Does the code match the documents in this workspace?

## Coding runs and workflows that commit (ScreensModule.md SM-CG-7 to SM-CG-9)
run-group-heading = { $request }
code-settings = Code settings…
code-settings-commit = Workflows may commit to their own branch in { $repository }
code-settings-commit-title = Let workflows commit in { $repository }?
code-settings-commit-body = Each workflow still needs its own "Commit when it finishes" turned on. It commits only to a branch of its own, after its checks pass. Pushing always asks you.
code-settings-commit-verb = Let workflows commit
code-settings-commit-off = Workflows no longer commit in { $repository }.
workflow-commit-when-finishes = Commit when it finishes
workflow-commit-not-allowed = Not allowed in this workspace
workflow-step-changes-code = Changes code in { $repository }
workflow-step-repository = Repository
workflow-step-repository-none = None — this step changes no code
workflow-code-review-at-end = You review the code changes at the end
workflow-code-commits-to-branch = Commits to its own branch, { $branch }
workflow-commit-checks-failed = The checks failed, so nothing was committed. The changes wait for you in Changes waiting.
changes-branch-line = { $workflow } committed to { $branch }
changes-bring-in = Bring in
changes-push-branch = Push…
changes-remove-branch = Remove branch…
changes-remove-branch-title = Remove the branch { $branch }?
changes-remove-branch-body = Its commits are removed from this computer. Nothing on GitHub or GitLab changes.
changes-remove-branch-verb = Remove branch
# SM-FBR-1 to SM-FBR-8: a coding run on a feature branch, watched live and finished from Changes waiting (ADR-136).
editor-changed-on-disk = This file changed on disk.
editor-reload = Reload
editor-reload-confirm = Reload the file? Your unsaved edits are lost.
changes-run-branch = On { $branch }, from { $base }
changes-run-interrupted = Interrupted — what it did so far is kept.
changes-undo = Undo this change
changes-merge = Merge into { $base }
changes-discard = Discard
changes-discard-confirm = Discard everything on { $branch }? This can't be undone.
changes-discard-yours = Your edits to { $files } go too.
changes-merge-conflict = These files changed on both sides. Resolve them, then commit from the Commit pane.
changes-wait-for-run = Waits until { $run } finishes.
code-tree-changed-both = Changed by you and the agent
agent-runs-waiting = Starts when { $run } finishes
approval-place-branch = { $repository } (branch { $branch })
commit-pane-title-branch = Commit on { $branch }
# The memory banner (ScreensModule.md SM-MW-1; ADR-147).
memory-high-agent = Ordin is using a lot of memory ({ $total } MB). Most of it is the agent { $agent } ({ $mb } MB).
memory-high-helper = Ordin is using a lot of memory ({ $total } MB). Most of it is a program Ordin started, { $name } ({ $mb } MB). If it keeps growing, Ordin stops it before your computer runs out of memory.
memory-high-ordin = Ordin is using a lot of memory ({ $total } MB). Quitting and opening Ordin again frees it.
memory-stopped-agent = Your computer was running out of memory, so Ordin stopped the agent { $agent } ({ $mb } MB).
memory-stopped-helper = Your computer was running out of memory, so Ordin stopped { $name } ({ $mb } MB).
memory-stop-agent = Stop the agent
memory-hide = Hide
