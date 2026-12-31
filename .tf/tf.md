## [draft] full screen plan preview with better markdown
`1798555363`\
`<1798446252`

Also in this task lets not hide plan into log section, let it always have a fixed section in a task.

## [draft] a brew executable with the font Iosevka baked in
`1798446252`

bake in font Iosevka https://typeof.net/Iosevka/; we are specializing in builds for mac os (the
same machine as i have). so lets deliver some executable with baked fonts. lets do the
installation of the executable via brew and lets have ci/cd process for deploying new version
after merge to main; this is rather big task, so lets think of deduplication

## [draft] concept for mobile device product
`1798534042`

## [draft] keybindings for mac users (no mouse)
`1798534073`

## [draft] seed concept
`1798551030`

plant a tf seed in a repo and by giving instructional prompts let it grow into higly customized tf
instance. achieve that by correct usage of hooks, custom skills and other customization options. it
can be done after instruct tf about its extendability and architecture.

## [draft] possibility to move status by statuses in ui
`1798551062`

## [draft] workspaces: sessions, tasks
`1798621179` `workspaces`

The middle area with graph should have tabs:
1. tasks
2. sessions

For now lets have the sessions which are now in the left sidebar of the new tasks tab, all be
located in the sessions tab halfscreen - second half is detailed choses/focused session description.

tasks tab show what it is showing now.

## [draft] focus works across tabs
`1798621693` `workspaces`

## [draft] web access to a live tf through a proxy
`1798635088` `ui` `wizard` `web` `mobile`\
`<1798621476` `<1798534042`

think of web concept as possibility to attach to some live proxy which leaves in the internet, and
when attached the proxied web ui, sends communicates with the local machine and sessions.

mobile version could have feature for dictating description of new task, for this we will need some
kind of mcp and hosting with running tf server on which run in proxiy mode etc...

## [draft] new task type: goal
`1798635203` `format` `grooming` `ui` `cli`\
`<1798625841`

goal has vague description which requires grooming and decomposition.

can be groomed only, no plan.

successfull grooming is decomposition to draft tasks.

goal is like a container task type and lifecycle for goatl task is draft -> groomed. no plan or
implementation

## [backlog] tf cli
`1796916239` `cli`\
`<1796916238` `<1796901684` `<1796901683` `<1796916240` `<1796916241` `<1796916242` `<1796916243`

One binary, `tf`, for the owner, the agent and the editors: it reads and changes `tf.md`
the same way for all of them. This task is the goal: each command is a task of its own,
and this one is closed when they are.

* `tf init`: task 1796916238, which also starts the project (Rust, the binary `.tf/bin/tf`);
* `tf list`: task 1796901684;
* `tf fmt` and `tf lint`: task 1796901683;
* `tf new` and `tf todo|backlog|done|rip`: task 1796916240;
* `tf job`: task 1796916241;
* `tf update` and `tf version`: task 1796916242;
* `tf migrate <path>` of the first description is not a command: the migration is the job
  1796901681, started with `tf job`.

The first three are in `# todo`, with the question whether the cli can replace the skills (task
1796916243); the others wait here.

## [backlog] the cli creates and moves tasks
`1796916240` `cli`\
`<1796901684` `>1796916239`

Left for the cli when the task ids were introduced: `tf new` and
`tf backlog|todo|done|cancel`.

* `tf new <title>` writes a task with a fresh id at the top of the ⬜ group, or of the 💤 group
  with `--backlog`;
* `tf todo|backlog|done|rip <ref>` changes the pic and moves the task to its group; `rip` also
  strikes the title through (task 1796901676);
* `tf done` refuses while a `<` task is open, and names it (task 1796901675);
* the editors call these commands instead of keeping their own copy of the rules.

## [backlog] the cli runs a job
`1796916241` `cli`\
`<1796916238` `<1796901682` `>1796916239`

`tf job <ref> [<parameter>=<value>]` starts the script of a script job (task 1796901682),
for the owner and for the agent alike.

* it builds `.tf/.jobs/<job id>/.venv` from `requirements.txt` when the venv is missing, and
  starts `job.py` with the parameters as arguments;
* a dry run by default, `--apply` is passed on to the script;
* an agent job has no script: the command says so and starts nothing;
* after a run it adds one to `#<runs>` of the job.

To decide in the plan:

* the name of the command and the way the parameters are written; not urgent, the agent starts
  the script itself until then.

## [backlog] the cli updates tf and shows its version
`1796916242` `cli`\
`<1796916238` `>1796916239`

From the first description of the cli:

* `tf update` runs `update.sh`, which can then leave the folder the user sees;
* `tf version` shows the version.

## [backlog] a linter and a formatter for `tf.md`
`1796901683` `cli`\
`<1796901684` `<1796932324` `>1796916239`

The format of task 1796901673 has rules that are easy to break by hand. The formatter puts
a file back in shape, and the linter reports what the formatter cannot fix.

The formatter:

* wraps at 100 columns and hangs the lines of a field at column 3;
* orders the header lines and the links (`<` before `>`), puts the `\` at the end of every
  header line but the last, and orders the groups: ⬜ and ❔, then ✅ and 🪦, then 💤, then 🔁;
* makes the `<summary>` of a fold match the fields inside it;
* leaves the heading line alone: a title may pass the 100 columns, because a `##` heading cannot
  continue on the next line.

The linter reports, and each of these is a violation that fails the run:

* a task without an id: the id is required, and the formatter never invents one; it is written
  by whoever creates the task (the agent, `tf new`, the editor);
* a paragraph indented 4 or more inside a field: it would turn into a code block;
* a link that names an id that does not exist, a cycle of links, and a duplicate id (a link
  written on one side only is valid);
* an unknown pic or a chip on the wrong header line, and a rip title that is not struck through.

To decide in the plan:

* where the two live; proposed: in the cli, as `tf fmt` and `tf lint`, so that the agent, the
  owner and the editors share one implementation;
* when the linter runs; proposed: `tf` runs it before it picks a task and stops on a violation,
  and the editor runs it on save.

## [backlog] the cli records `C:` comments and agent follow-ups
`1797336596` `cli`\
`<1796993935`

Commands for the two fields of a task, so that every agent writes them the same way: add an `A:`
note or an `A: Follow-up:` note to a task, and read the `C:` of a task. They create the fold, keep
its `<summary>` right and hang the text at column 3. Teach the agent in `tf-followup` to use them.

## [backlog] `tf deps --live` highlights the cone on the page
`1797368580` `ui` `graph`\
`<1797368579` `<1797342879`

A new flag of `tf deps` (`parse_args` and `Opts` in `cli/src/deps.rs`). It looks for `.tf/.live`,
checks that the server answers, and posts the cone, with `-r` and `-f` as given, to `/highlight`.

* it brings the browser to front: `open <url>` on macOS, `xdg-open` on Linux; a page cannot
  reliably focus itself;
* with no server it says so, still prints the usual text and exits with a failure code.

## [backlog] `tf ship` pushes the branch and prints the MR link
`1797368581` `git` `cli`\
`<1797368578`

One command for the end of the work of a task: it pushes the feature branch and prints the merge
request link; when the owner chose it (rule 10 of `tf`) it also merges the branch into the default
one and pushes it; then it updates the local default branch with `git fetch origin
<default>:<default>`, so that nobody has to switch to an old checkout and pull.

* the merge into the default branch happens only on the owner's choice, never by default;
* a branch of a repository that is not the project of the task is refused, with the reason.

## [backlog] the live freezes while git is in a transient state
`1797368582` `git` `ui`\
`<1797368578`

A rebase, a merge, a cherry-pick or a detached HEAD in progress is a state that is not the state
of the work. The cli detects it (the files in `.git`) and the live view keeps the last consistent
picture until it ends, saying so on the page.

## [backlog] each session may work in a git worktree
`1798666464` `git` `skill` `ui`\
`<1798626961`

A setting of the project, beside `branch: session` and `current`: a session works in a git worktree
of its own, below `~/.tf/.worktrees`, and leaves the project folder alone. It is offered when a
project is seeded and in `project settings`. It is worth it only when the live also lets two
sessions implement in one repository at once: today they wait for each other.

## [done] reorder queued sessions by drag and drop
`1798715665` `live` `session`\
`<1798714111` `<1798642701` `<1798716058`\
`69a2bf24-5ab1-45b3-a851-7ca8e7bef500` `@a2a4584`

Add the possibility to change the order of the queued sessions by drag and drop.

* The order is changed in the section `queued` of the sessions bar, inside the queue of one project.
* The new order is the order in which the queued plans start.

<details><summary>A · A</summary>

A: Original wording: add possibilit to change queue order with drag and drop for queued sessions

A: The card of a queued session is dragged over another one of its project, and a line shows where
   it goes.

   * over the upper half it goes before that card, over the lower half after it; the first one may
     be moved too;
   * near an end of the bar the list scrolls while a card is dragged, and escape cancels;
   * the server keeps the order, also over a restart, and refuses a move when a plan has left the
     queue;
   * other than planned: a plan that is put behind another one while its start is checked does not
     start.

   Branch `highlight-the-selected-model-in-every-ui`, merged into `main` and deployed, as the owner
   chose:
   https://github.com/blitzarx1/tf/compare/highlight-the-selected-model-in-every-ui?expand=1

</details>

## [done] highlight the selected model in every ui
`1798715612` `!bug` `live` `session`\
`<1798642395` `<1798716059` `<1798716060` `^1798642395`\
`69a2bf24-5ab1-45b3-a851-7ca8e7bef500` `@0a8c409`

The owner cannot see which model is selected. The background of the selected model is highlighted in
every UI where a model is selected.

<details><summary>A · A</summary>

A: Original wording: i dont see what model is selected. let the selected model background be
   highlighted in any ui

A: What is picked has the colours of the text the other way round, on every choice of the page.

   The cause: `bf37158` gave the picked model the same fill as the card of the session in focus.

   It is used for the models, the agent (`fresh` or `goes on`), the tabs, the project settings, the
   lists of projects and folders, and, other than planned, for the given answer of a question, which
   had the same fault.

   Branch `highlight-the-selected-model-in-every-ui`, merged into `main` and deployed, as the owner
   chose:
   https://github.com/blitzarx1/tf/compare/highlight-the-selected-model-in-every-ui?expand=1

</details>

## [done] regroom a queued task before implementing it
`1798714816` `!bug` `dynamic-plan-mode` `grooming` `skill`\
`<1798642701` `<1798204223` `<1798715567` `<1798715568` `<1798715569` `<1798715570` `^1798642701`\
`fa827aca-caac-4b3c-b770-a40444e16e9a` `@f4f8fe3`

Now that a project has a queue of planned tasks, a plan may start long after it was made. The
planning agent must be aware of it.

- The current state of the repo is the source of truth. The planning does not ask what to do with
  the branch and the uncommitted changes it happens to see, as in the screenshot.
- When a queued plan starts in its turn, the first thing it does is to groom its tasks again, to
  compensate for the possible diff since they were planned.
- This diff compensation grooming is a part of the core tf skills and the first step of each plan.
- It asks only ultra important questions, so that the implementation in the background is not broken
  in vain.

![Screenshot 2026-12-31 at 12.57.02 PM.png](images/1798714816-1.png)

<details><summary>A · A</summary>

A: Original wording: regroom a queued task before planning it

   now that we have queue functionality planning agent should be aware about it and do not ask the
   questions i've shown. it should take the curretn state of the repo as source of truth and whne
   queued and it turn start first thing it needs to do is to groom the task again to compensate for
   the possible diff from the last time the tasks was planned. it should be added to core tf skills,
   and the diff compensation grooming should be the first step of each plan. diff compensation
   grooming should ask questions only ultra important, not to break the background implementation
   feature invain.

   ![Screenshot 2026-12-31 at 12.57.02 PM.png](images/1798714816-1.png)

A: the first step of every plan regrooms it, and the planning asks nothing about the checkout.

   * a plan names the commit it was made on (`Base:`), and `tf -p` compares the repository with it;
   * the agent adapts the plan by itself, and asks only when something you approved has to change;
   * with uncommitted changes of others at the start it works in a clone of the default branch.

   Regrooming of this plan: `live` was renamed to `ui` and sessions have their own ids since it was
   made. Only names of files and commands changed.

   Committed in f4f8fe3 on the branch `regroom-a-queued-task-before-implementing-it`. Closed by the
   option `[danger] close, commit, push, merge into main and push, deploy`:
   https://github.com/blitzarx1/tf/compare/regroom-a-queued-task-before-implementing-it?expand=1

   Deploy: `tf update`, then `tf ui restart`.

   Note: an agent session that already runs keeps the old text of the skills.

</details>

## [done] only a plan whose end merges may be queued
`1798715567` `dynamic-plan-mode` `cli` `live`\
`<1798642701` `<1798647610`\
`fa827aca-caac-4b3c-b770-a40444e16e9a` `@4b10846`

A queued plan has to leave the repository ready for the next one: its work merged into the default
branch, that branch checked out and nothing uncommitted.

- The cli validates it when a plan is added to the queue, and refuses any other end with the reason.
  Such a plan can still be started or saved.
- When the session of a queued plan ends, the state of its repositories is checked too.
- It is said explicitly in the skills, in the settings and in what a newly seeded project gets.

<details><summary>A</summary>

A: only a plan whose end merges may be queued, and the cli checks it.

   * `## End` of a plan has one line, `Queue: yes` or `Queue: no, <reason>`;
   * `tf plan check <file>|-` and the queue read it with the same function, and the button `queue`
     is off with the reason;
   * `tf session end` is refused while a repository is not on its default branch or has uncommitted
     changes outside `.tf`; `--left "<why>"` ends it all the same;
   * the settings, their form and the draft `grow the seed` say it.

   Committed in 4b10846 on the branch `regroom-a-queued-task-before-implementing-it`. Closed by the
   option `[danger] close, commit, push, merge into main and push, deploy`:
   https://github.com/blitzarx1/tf/compare/regroom-a-queued-task-before-implementing-it?expand=1

   Note: a plan saved before this has no such line. It can be started, but not queued.

</details>

## [done] queue button shows the position it will get
`1798714923` `dynamic-plan-mode` `live`\
`<1798642701` `<1798715417`\
`8396f42a-5dad-4cdd-b6a5-3657864258ea` `@bbec35c`

The queue button shows the position the task will have after it is queued.

<details><summary>A · A</summary>

A: Original wording: queue button should show the position the task will have after it is queued

A: the button says the place the plan will get, `queue as #3`, before it is clicked.

   The server sends the place, the one after the last plan of the queue. A full queue keeps the
   disabled button `queue`.

   Commit bbec35c on the branch `queue-button-shows-the-position-it-will-get`. The owner chose:
   close, commit, push, merge into `main` and push, deploy.
   https://github.com/blitzarx1/tf/compare/queue-button-shows-the-position-it-will-get?expand=1

</details>

## [done] counter beside the session section name
`1798714516` `live` `session`\
`<1798625384` `<1798714884`\
`07c0a723-4299-4440-96e6-bf10ccdfc1aa` `@e149e4d`

A counter near the name of each section of the sessions bar (`running`, `implemented`, `planned`,
`groomed`, `stopped`, `history`).

<details><summary>A · A</summary>

A: Original wording: counter near the session section name

A: each section name of the sessions bar has the number of the sessions shown under it, also the
   section `queued`, which came after the plan. It follows the search and the chips of the bar.

   The owner chose: close, commit, push, merge into main and push, deploy. Committed in e149e4d,
   merge request:
   https://github.com/blitzarx1/tf/compare/counter-beside-the-session-section-name?expand=1

</details>

## [done] graph views: tasks, tags, areas with nodes
`1798712643` `graph` `live`\
`<1797427479` `<1798714450` `<1798714451`\
`abe4e03f-ddb3-4f61-a2f8-c6b2ff8ceb25` `@0ce17b8`

The views of the graph are renamed and reordered, and the layout of `areas` changes.

- The tabs are, in this order: `tasks` (it was `tree`), `tags`, `areas`.
- `areas` does not display a task as a card, it displays it as a node.
- The arrows become curved ones. The reference is the demo example of `egui_graphs`.

<details><summary>A</summary>

A: Original wording: graph views: tree→tasks, areas show nodes

   rename and reorder and modify graphs layouts: tree->tasks tags->tags areas->areas

   areas should not display task as card, it should display them as nodes. arrows should be changed
   to curved once. (check reeference in egui_graphs in demo example)

A: Done in 0ce17b8. The tabs are `tasks`, `tags`, `areas`, and `areas` draws the tasks as nodes with
   curved arrows.

   The forces of `areas` changed with the size: the push is stronger, and a tag with more than 20
   tasks pulls less for each pair, else the nodes lay on each other. Each title has a ground of its
   own, and a click on a node no longer moves the others.

   Deploy: the names and places of the tabs in `~/.tf/.tf.db` are changed once by hand, `tree` to
   `tasks`, and `areas` is laid out anew.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/fold-and-unfold-cones?expand=1

</details>

## [done] custom base layers instead of branches
`1798711688` `ilayer` `filters` `live`\
`<1798641107` `<1798637190` `<1798641104` `<1798712104` `<1798714446` `<1798714447` `<1798714448`
`<1798714449`\
`abe4e03f-ddb3-4f61-a2f8-c6b2ff8ceb25` `@4c218ad`

Instead of branched layers, the layers area is used for custom base layers.

**From the filters**

- Selected filters show a preview of the layer, as now. Enter or a click on `apply` opens the layer,
  as now.
- Ctrl+enter, or a new button `apply custom`, saves a custom base layer.

**From existing layers**

- A click with shift selects a layer, one or several neighboring ones.
- Ctrl+enter then places an input over the selected layers, with the cursor in it, for the name of
  the new layer. Enter merges the selected layers into the new named custom layer.
- Enter with an empty input creates the custom base layer with the default name.

**How they behave**

- There are at most 5 custom base layers.
- By default a custom base layer has the chips of its filters, as a layer has now. It comes first
  and is gray, in the place of `all`.
- Esc or a click on empty space (beside the layer) still gets to the true base layer (`all`), and
  the custom base layer stays saved in the layers area.

<details><summary>A</summary>

A: Original wording: custom base layers

   instead of branched layers, let use the layers area custom base layers;

   when selecting filters u see layer preview, like it is done now, enter or clicking apply button
   saves the layer. I want clicking ctrl+enter to save custom base layer.

   lets do max 5 custom base layers. by default it has filters chips, like it is done now, it comes
   first and gray color (instead of all).

   if u do press esc or click on empty space you still can get to true base layer (all) but the
   custom base layer would be saved in the layers ui.

   for existing layers you can click on them with shift pressed and select several layers, clicking
   ctrl+enter will place cursor over them and you can type new custom layer name, after pressing
   enter the selected layers are merged into new named custom layer. if u press enter with empty
   input fild over the selected layers, custom base layer will be created with default name.

   so u have 2 ways of creating from existing layer by shift+click on 1 or many neighboring layers
   and pressing ctrl+enter and enter, or with filter ui clicking on button `apply custom` or with
   ctrl+enter in the filters ui

A: Done in 4c218ad. `apply custom` or ctrl+enter saves the picks with the open levels as a custom base
   layer, with a row of its own under `all`. Shift+click selects chips of a row, and ctrl+enter saves
   them as one layer with a name, or renames a saved one. The branches are gone.

   At most 5 are kept, in the new table `base_layer` of `~/.tf/.tf.db`. A focus of cards of a plan
   alone is not saved: they have no task yet.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/fold-and-unfold-cones?expand=1

</details>

## [done] fold and unfold the cones of a task in a layer
`1798710149` `graph` `ilayer` `live`\
`<1798633627` `<1798464256` `<1798708420` `<1798714444` `<1798714445` `<1798714452` `<1798714453`\
`abe4e03f-ddb3-4f61-a2f8-c6b2ff8ceb25` `@f32f253`

The context menu of a task gets a new block, *cones*:

1. fold/unfold left cone (the blocked by cone);
2. fold/unfold right cone (the blocks cone).

In all filter and focus layers the tasks are displayed with folded cones. The user unfolds them
explicitly to see them.

If filtered, selected or focused tasks on the layer are in each other's cones, they are shown with a
dashed transient link in the corresponding direction. A double click on the link unfolds it.

The mechanic of folding and unfolding is thought out and implemented first, then the menu and the
links that use it.

<details><summary>A</summary>

A: Original wording: context menu block to fold and unfold cones

   new context menu block: *cones*
   1. fold/unfold left cone (blocked by cone)
   2. fold/unfold right cone (blocks cone)

   in all filter or focuses ilayers, tasks should be displayed with folded cones. user should unfold
   them explicitly if it wants to see them.

   if filtered or selected or focused tasks on the layer are in each other cones, the tasks are
   shown with some dashed transient link with corresponding direction. double click on the the link
   unfolds it

   in this task we should thinkout/implement folding/unfolding mechanic first.

A: Done in f32f253. A focus or a filter shows only its own tasks. The menu of a card has the block
   `cones`, which folds and unfolds the left and the right cone, at the base too. A dashed gray link
   stands for folded tasks between two shown ones, and a double click on it unfolds them.

   Unfolded tasks that pass no filter of the open levels are faded, until a selection or the pointer
   lights the cone they are in. `r` unfolds the base.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/fold-and-unfold-cones?expand=1

</details>

## [done] separate section for queued sessions
`1798714111` `live` `session`\
`<1798204223` `<1798625384` `<1798642701` `<1798714430`\
`926c23ee-41df-4680-800b-9a15a2c102c7` `@c5dce71`

The sessions bar gets a section of its own, `queued`, for the sessions whose plan is in a queue.
Today they stand in `planned`; they go to `queued` instead. `planned` keeps the saved plans that are
in no queue.

The section `queued` is split by project, because each project has a queue of its own and these
queues run in parallel.

<details><summary>A · A</summary>

A: Original wording: lets have separate section for queued sessions. now they are going to planned.
   they need to go to queued

   the queued section should be splitted by projects as queuese are parallel per project

A: the sessions bar has a section `queued` right after `running`: a line for each project, by name,
   and under it its plans in the order they start. The page does it alone (`sessions_ui` in
   `ui/src/app.rs`); the server and its blocks are as they were.

   The owner chose: close, commit, push, merge into main and push, deploy. Committed in c5dce71, merge
   request:
   https://github.com/blitzarx1/tf/compare/separate-section-for-queued-sessions?expand=1

</details>

## [done] rename `tf live` to `tf ui`, open a native app
`1798621476` `cli` `ui` `docs`\
`<1797436173` `<1798633627` `<1798714020` `<1798714021` `<1798714022` `<1798714024` `<1798714025`\
`8e6dce1e-49a6-49c0-aaec-3306aa04b74f` `@032313b`

The command `tf live` becomes `tf ui`, and by default it opens a native app instead of the browser.
The browser stays available as an option.

**The rename**

- `live` is renamed to `ui` everywhere: all cli commands, the tags, the readme and the docs.
- The old command `tf live` is removed at once.

**One process, two views**

- The native view and the web view are just different UIs for the same process, which runs on the
  server.
- The server is currently local.

**The life of the server process**

- When the native window is closed, the server process keeps running: it goes on processing the
  implementation queue and channeling with the agent sessions.
- It is stopped only explicitly: by the command `tf stop` or by a shutdown request from the UI.
- When the queue or agent sessions are still working, a stop warns about it and asks to confirm.

**What the command opens**

- `tf ui` opens the native app by default. The native app is a native window that shows the same
  page as the browser.
- `tf ui --web` opens the current view in the browser: the same filters, focus and layers that are
  open in the native app.
- When no native app is running, `tf ui --web` opens the page with its default view.

**Both at the same time**

- The native app and the browser can coexist.
- They share the same cache, the one of the server process.
- Each of them holds its own connection to its sessions, so there are 2 different connections to the
  same process.

<details><summary>A</summary>

A: Original wording: native app as default for command `tf live`

   0. lets rename live to ui. all cli commands and tags and readme and docs
   1. by default calling the `tf ui` should open the native app
   2. `tf ui --web` opens current view in the browser.
   4. native and browser options are able to coexist, they share the same cache, but are holding 2
      different connections to their sessions

A: `tf ui` opens a native window on macOS, `tf ui --web` the browser with the view of the window, in 032313b.

   * the window is the app `~/.tf/tf.app`, made by `tf ui` from its own binary; it shows the page in a web view;
   * agents pass `--quiet`: it opens only when nothing is open;
   * the notifications of the window are the ones of macOS.

   Chosen: `[danger] close, commit, push, merge into main and push, deploy`. Branch `rename-live-to-ui`:
   https://github.com/blitzarx1/tf/compare/rename-live-to-ui?expand=1

   Deploy: `tf update`, stop the old server with the old binary, `tf ui`.

   Note: the screen was locked during the tests, so a visible window, copy and paste, links, the close
   and a real notification with its click were not tried. macOS may ask for the permission again after an update.

</details>

## [done] `tf stop` stops the server and warns of work
`1798714021` `cli` `ui`\
`<1798714020` `<1797510750` `<1798714023`\
`8e6dce1e-49a6-49c0-aaec-3306aa04b74f` `@0fe5c2b`

The server is stopped only explicitly: by the command `tf stop` or by `stop the server` on the page.
When a queue of plans or agent sessions are still working, the stop names them and asks to confirm.

<details><summary>A</summary>

A: `tf stop [--yes]` and `stop the server` on the page stop the server, in 0fe5c2b. Both name the running sessions
   and the queued plans and ask first; without a terminal the command refuses.

   Chosen: `[danger] close, commit, push, merge into main and push, deploy`. Branch `rename-live-to-ui`:
   https://github.com/blitzarx1/tf/compare/rename-live-to-ui?expand=1

</details>

## [done] rename `live` to `ui` everywhere
`1798714020` `ui` `cli` `docs` `skill`\
`<1797436173` `<1797603642`\
`8e6dce1e-49a6-49c0-aaec-3306aa04b74f` `@e61228e`

The command `tf live` becomes `tf ui`, and the word `live` becomes `ui` in every command, tag, file,
skill and document. The old command is removed at once, with no alias. What the command opens stays
as it is here: the native app is the work of the goal.

<details><summary>A</summary>

A: `live` is `ui` in every command, file, skill and document, in e61228e. `tf live` is an unknown command.

   Chosen: `[danger] close, commit, push, merge into main and push, deploy`. Branch `rename-live-to-ui`:
   https://github.com/blitzarx1/tf/compare/rename-live-to-ui?expand=1

   Note: the tag `live` became `ui` on all tasks but the ones of saved plans, since a changed task makes its plan
   outdated.

</details>

## [done] add selected tasks to the plan from the session
`1798712439` `ui` `dynamic-plan-mode` `grooming` `session`\
`<1798625135` `<1798469384` `<1798551116` `<1798713573` `<1798713574`\
`a0931f30-888d-494a-99c3-80616616a7ae` `@44c8edf`

The card of a session has the button `add to plan` when tasks are selected in the graph (one or a
multiselection) and the session is in the planning stage, whether its plan is still made, is ready
or is saved. It adds the selected tasks to that planning.

* While the agent plans, the button asks for a confirmation first: the agent has to reset its
  progress and think again with the new tasks included.
* When the plan is ready or saved there is no warning.
* A session that grooms has the same button for its grooming.
* A session that implements or finalizes does not have it.

<details><summary>A · A</summary>

A: Original wording: button add to plan in session card, when some tasks is selected and session is
   in planning mode either the plan is ready or not the button present.

   pressing it adds the selected or multiselection of tasks to the planning. if the task is added
   during active planning there should be warning with confirmation the button is pressed that agent
   will need to reset its progress and think with new task included, when added when plan is ready
   or saved - no warning

   same logic for grooming.

   implementation and finalize stages of session do not have this option/button

A: Done: the card of a session has `add to plan` (`add to grooming`) while tasks are selected.

   * An agent that plans hears of the tasks with its next question or plan, after a confirmation.
   * A plan or a question that waits goes back to the agent at once, with the answers given so far.
   * A saved or queued plan is dropped, and its open tasks are planned again with the new ones.
   * A task that cannot join is skipped, and the hover says why.

   Committed in 44c8edf on the branch `add-tasks-to-a-running-plan`, merged into `main`.

   End: `[danger] close, commit, push, merge into main and push, deploy`. Merge request:
   https://github.com/blitzarx1/tf/compare/add-tasks-to-a-running-plan?expand=1

   Note: an agent session that already runs keeps the old text of the skills, but the reply it gets
   says what to do.

</details>

## [done] select priority in the wizard next to the type
`1798712286` `wizard` `ui`\
`<1798625804` `<1798534201` `<1798713572`\
`a0931f30-888d-494a-99c3-80616616a7ae` `@4ea8ac7`

Select the priority of the task in the window `new task`, near the row of the task type: `high`,
`medium` or `low`. With none selected the task gets no priority chip and counts as a medium one, as
everywhere in tf. A job has no priority.

An unfinished task that the window keeps remembers its priority too.

<details><summary>A · A</summary>

A: Original wording: select task priority in the new task wizard, should be near task type row

A: Done: the window `new task` has the chips `high`, `medium` and `low` in the row of the type.

   None is on at first, and a click on the active one takes it off. A job has none, and an unfinished
   task keeps its priority.

   Committed in 4ea8ac7 on the branch `add-tasks-to-a-running-plan`, merged into `main`.

   End: `[danger] close, commit, push, merge into main and push, deploy`. Merge request:
   https://github.com/blitzarx1/tf/compare/add-tasks-to-a-running-plan?expand=1

</details>

## [done] how should the selected model look?
`1798716060` `!question` `live` `session`\
`^1798642395`

1798715612: how should the selected model look? Today its fill is the same colour as the card of a
focused session, so it disappears exactly where you choose. (from ^1798642395)

* Inverted fill (Recommended): The fill has the colour of the text and the name is dark on it (in
  the light theme the other way round). It is seen at a glance on every card, and the bars stay
  monochrome.
* Softer grey fill: A grey clearly lighter than the focused card, with the text as it is now.
  Quieter, but it stands out less.
* Blue fill: A colour that nothing else in the bars has. The strongest mark, but it breaks the rule
  that colour in the bars is only for links and danger.

<details><summary>C</summary>

C: Inverted fill (Recommended)

</details>

## [done] which choices get the new look?
`1798716059` `!question` `live` `session`\
`^1798642395`

1798715612: which choices get the new look? The choice of the agent (`fresh` or `goes on in its
conversation`) stands under the models and disappears on a focused card in the same way. (from
^1798642395)

* Models and the agent choice (Recommended): Every row where a model is selected (start of a plan,
  `groom again`, the window of a new task), and the row `fresh` / `goes on` beside it, so both rows
  look alike.
* Models only: Exactly the words of the task. The row `fresh` / `goes on` stays hard to see on a
  focused card.
* Every choice of the page: Also the tabs of the graph, the project settings and the list of
  projects when seeding. One look everywhere, a larger visible change.

<details><summary>C</summary>

C: Every choice of the page

</details>

## [done] which sessions of a queue may be dragged?
`1798716058` `!question` `live` `session`\
`^1798642701`

1798715665: which sessions of a queue may be dragged? The session that is implementing now is not in
the queue, so even the first queued one has not started. (from ^1798642701)

* Any queued session (Recommended): Also the first one: what you drop at the top starts next. If a
  plan starts while you drag it, the drop does nothing.
* Only those behind the first: The session that starts next keeps its place, and nothing can be
  dropped before it. To change it you use `leave the queue`.

<details><summary>C</summary>

C: Any queued session (Recommended)

</details>

## [done] what does the agent do, without asking you?
`1798715570` `!question` `dynamic-plan-mode` `grooming` `skill`\
`^1797498943`

For 1798714816: a plan starts in its turn, and the working tree still has uncommitted changes that
are not its own. What does the agent do, without asking you? (from ^1797498943)

* Work beside them, own files only (Recommended): It starts the session branch from what is checked
  out, commits only its own changes and leaves the others uncommitted. It asks only when it must
  change a file that has such changes.
* Always work in a clone: A clone in ~/.tf/.worktrees, on a branch from the default branch. It never
  meets the other changes, but does not have them either, and may need a merge later.
* Commit them first: They go into a separate commit on the session branch before the work. Nothing
  is left open, but half-done work of someone else may land with this branch.

<details><summary>C</summary>

C: it should start working in a clone from the default branch. but, the tasks which is queued should
   not allow this. lets add explicit limitation for the task to be queued that it should leave after
   itself repo with default branch checked out.

</details>

## [done] for 1798714816: which findings of the regrooming…
`1798715569` `!question` `dynamic-plan-mode` `grooming` `skill`\
`^1798642701`

For 1798714816: which findings of the regrooming are important enough to stop a background
implementation and ask you? (from ^1798642701)

* Only when no sensible way is left (Recommended): The task is done already or makes no sense any
  more, the repo contradicts what you approved, or going on would lose someone's work. Everything
  else the agent adapts by itself and writes in the note of the task.
* Any change of what you approved: It also asks when the result stays the same for you but a
  decision named in the plan has to change. Safer, and the queue waits for you more often.
* Never ask: It adapts what it can. When it cannot, it stops, leaves the task open with the reason,
  and ends the session, so the next plan starts.

<details><summary>C</summary>

C: Any change of what you approved

</details>

## [done] what may be queued?
`1798715568` `!question` `dynamic-plan-mode` `grooming` `skill`\
`^1798642701`

For 1798714816: a queued plan must leave the default branch checked out. If its end does not merge
(only commit or push), that checkout goes back to the old tf.md, where the finished task is open
again, and the next plan starts without the work. What may be queued? (from ^1798642701)

* Only a plan whose end merges (Recommended): The end must commit, merge into the default branch and
  leave it checked out with nothing uncommitted. `queue` is refused for any other end, with the
  reason; you can still start or save that plan. The server also checks the repository when the
  session ends.
* Any end that commits: The agent commits, may push its branch, and checks out the default branch.
  The finished task looks open there until you merge, and the next plan does not have its changes.
* Only the skills say it: The merge is required as in the first option, but only as a rule for the
  agents: the server refuses and checks nothing. Smaller change, and it depends on the agent.

<details><summary>C</summary>

C: Only a plan whose end merges. let it be very explicit and in instruction to new project seed,
   there should be info on it. And lets do the explicit validation of it with tf cli when add to
   queue

</details>

## [done] how should the queue button show the position the…
`1798715417` `!question` `dynamic-plan-mode` `live`\
`^1798642701`

How should the queue button show the position the plan will get (task 1798714923)? It counts as the
card does after queueing (`queued 3 of 3`): from 1, without the session that runs now. A full queue
keeps the disabled button `queue`, with no position. (from ^1798642701)

* queue as #3 (Recommended): Says that 3 is the place this plan will get, not how many plans are in
  the queue. An empty queue gives `queue as #1`.
* queue · 3: Shorter, but 3 may be read as the number of plans that are already in the queue.
* queue, 3rd: Reads as a place too, and needs the endings 1st, 2nd, 3rd, 4th.

<details><summary>C</summary>

C: queue as #3 (Recommended)

</details>

## [done] empty space inside a layer keeps the layer open
`1798712104` `ilayer` `ui` `graph`\
`<1798641110` `<1798633627` `<1798713505` `<1798713507`\
`68e1ed8b-da3d-4d3c-96a2-41de7edeaa0a` `@72e38b3`

A click on empty space inside the current layer should not reset to the base layer: it only drops
the selection and the focus, and the layer stays open.

A click on empty space outside the layer resets to the base layer, as every click on empty space
does now.

<details><summary>A</summary>

A: Original wording: empty space inside a layer does not reset to base

   clicking inside current layer empty space is not resetting to base layer, just deletes the
   selection and focus. but clicking outside layer, resets to base layer

A: Done in 72e38b3. A click on empty space inside a layer drops the selection and the focus with its
   golden border, and the layer stays open. A click outside of it goes to the base, as before.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/session-without-goal?expand=1

</details>

## [done] hide task type chips in the sidebars
`1798710902` `ui` `session`\
`<1798642395` `<1798462066` `<1798641091` `<1798713508`\
`68e1ed8b-da3d-4d3c-96a2-41de7edeaa0a` `@5b17bf4`

Do not show the task type chips (`b`, `q`, `j`) in any of the sidebars. The task card on hover is
enough to tell the types apart.

![Screenshot 2026-12-31 at 11.53.46 AM.png](images/1798710902-1.png)

<details><summary>A</summary>

A: Original wording: i dont like task type chips in any of the sidebars. lets not show them. the
   task card on hover is enough to distinguish them.

   ![Screenshot 2026-12-31 at 11.53.46 AM.png](images/1798710902-1.png)

A: Done in 5b17bf4. The links to tasks in both sidebars and the details of a task have no chip of the
   type. The cards of the graph and the filter keep it.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/session-without-goal?expand=1

</details>

## [done] a session has an id of its own, not a goal task
`1798713504` `cli` `session` `ui`\
`<1798710669` `<1798713506` `<1798714883`\
`68e1ed8b-da3d-4d3c-96a2-41de7edeaa0a` `@dbe7786`

A session is named by its first task, the goal, in the cli, the live server, the store and the
skills: `tf session end <goal>`, `tf plan commit <goal>`, `tf -p <goal>`. This is outdated: a
session has several tasks, and it corresponds to none of them.

Give a session an id of its own, and use it in the commands, the server, the store, the skills and
the docs in place of the goal. The live page shows no goal already.

<details><summary>A</summary>

A: Done in dbe7786.

   * A session has a small number from its first moment, in the planning too, and it never changes.
   * An agent writes `-` for its own session in every `tf session` and `tf plan` command. A task id
     names no session any more: such a command is refused.
   * `tf -p <session>` takes the number. The page shows it beside the age of a session (`#12`), which
     was not in the plan: without it nobody could type it, or know which session a refusal names.
   * A question that names no task blocks every open task of the session.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/session-without-goal?expand=1

   Deploy: the sessions in `~/.tf/.tf.db` are renumbered once by hand; an agent that ran before the
   deploy has to read the skills again.

</details>

## [done] a session on the page has no goal task
`1798710669` `!bug` `ui` `session`\
`<1798036576` `<1798713509` `^1798549208`\
`68e1ed8b-da3d-4d3c-96a2-41de7edeaa0a` `@1b9a61b`

In the view of a session, the row above the project row shows one link to a task, although the plan
has six tasks. It is not clear why the link is there and what it means. The list below shows all six
tasks, each in its stage, which is correct.

The link is the goal of the session: the first task, which names the session. This logic is
outdated: a session has several tasks now, it plans and implements them, and its goal is to deliver
them all. No session corresponds to one task. Remove this logic from the page.

![Screenshot 2026-12-31 at 11.48.50 AM.png](images/1798710669-1.png)

<details><summary>A</summary>

A: Original wording: plan row above project shows one link, not six

   i dont understand why this link placed here and what it means? the is plan of 6 tasks, but on
   this row above project row, i see only 1 link. i just dont understand why it is here. below i see
   all 6 tasks in their corresponding stage, which is correct, but i dont get why on this place i
   see link to 1 tasks and what it means?

   ![Screenshot 2026-12-31 at 11.48.50 AM.png](images/1798710669-1.png)

A: Done in 1b9a61b.

   * The row of the goal is gone from the card and from the view of a session.
   * A session is named by its title; with none, by the title of its only task, else `<n> tasks`.
   * A question that names no task hangs before every open task of its session.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/session-without-goal?expand=1

</details>

## [done] what should the counter beside a section name of…
`1798714884` `!question` `live` `session`\
`^1798625384`

What should the counter beside a section name of the sessions bar (task 1798714516) count while a
search or filter of the bar is active? (from ^1798625384)

* The sessions shown (Recommended): `planned 3` is always the number of cards under the name, so it
  follows the search and the chips. Simplest, and never disagrees with what you see.
* Shown of all: `planned 3` with no filter, `planned 1 of 3` with one: it also says how many the
  filter hides.
* All sessions of the section: `planned 3` whatever the filter is; it may differ from the number of
  cards under it.

<details><summary>C</summary>

C: The sessions shown (Recommended)

</details>

## [done] where should it be worked?
`1798714883` `!question` `cli` `session` `live`\
`^1798713504`

The checkout is on the branch `session-without-goal`, with 3 commits that are not in `main` and
uncommitted changes in 7 files of `cli/src` and in `tf.md`, which look like the work on 1798713504.
This task (1798714516) changes only `live/src/app.rs` and `README.md`, which are clean. Where should
it be worked? (from ^1798713504)

* On this branch, own files only (Recommended): Commit just the files of this task on
  `session-without-goal`; the uncommitted `cli/src` changes stay untouched for whoever works on
  them. It lands together with that branch.
* In a clone, on a branch of its own: A clone in `~/.tf/.worktrees/1798714516` from `main`, branch
  `counter-beside-the-session-section-name`. Independent of the other work, but may need a merge in
  `live/src/app.rs`.
* Wait for that work: Start only after the changes in `cli/src` are committed and merged, then on a
  new branch from `main`.

<details><summary>C</summary>

C: Wait for that work

</details>

## [done] what do a search or a filter on top of that layer…
`1798714453` `!question` `graph` `ilayer` `live`\
`^1798633627`

Fold cones (1798710149): a focus layer will show only the focused tasks, with their cones folded.
What do a search or a filter on top of that layer look through? (from ^1798633627)

* The whole cones, folded or not (Recommended): As today: focus some tasks, then a search looks in
  all their trees, also in the tasks you did not unfold. The chip says how many are in the layer.
* Only the tasks that are shown: What you see is what is searched. After a focus you first unfold a
  cone, else the search has only the focused tasks to look in.

<details><summary>C</summary>

C: Only the tasks that are shown

</details>

## [done] fold cones (1798710149): what does the block…
`1798714452` `!question` `graph` `ilayer` `live`\
`^1798708420`

Fold cones (1798710149): what does the block *cones* of the context menu do at the base (`all`),
where every task is drawn? (from ^1798708420)

* Disabled there, with a hint (Recommended): Cones fold only in layers. The base always shows every
  task and keeps the places you gave the cards.
* It folds there too: Folded tasks disappear from the base until you unfold them. The base then no
  longer shows every task, and its layout gets holes.

<details><summary>C</summary>

C: It folds there too

</details>

## [done] areas view (1798712643): what does the node of a…
`1798714451` `!question` `graph` `live`\
`^1797427479`

Areas view (1798712643): what does the node of a task show? (from ^1797427479)

* Circle, title under it when there is room (Recommended): A circle in the colour of the status. The
  short title stands under it from a middle zoom on, and always for a hovered or selected task.
* Circle, title only on hover: As in the demo of egui_graphs: circles only, the title comes for a
  hovered or selected task. The calmest picture, but you cannot read it without the pointer.
* Circle, title always: Every node has its title at every zoom. Many tasks close together will
  overlap their titles.

<details><summary>C</summary>

C: Circle, title under it when there is room (Recommended)

</details>

## [done] curved arrows (1798712643): in which views do the…
`1798714450` `!question` `graph` `live`\
`^1797417986`

Curved arrows (1798712643): in which views do the arrows become curved? (from ^1797417986)

* Only in areas (Recommended): There the arrows are straight lines now. In tasks and tags they keep
  going round the cards with rounded corners, so none crosses a card.
* In all three views: One look everywhere, but a curve does not go round the cards: in tasks and
  tags the arrows will run under cards.

<details><summary>C</summary>

C: Only in areas (Recommended)

</details>

## [done] custom base layers (1798711688): did I read the…
`1798714449` `!question` `ilayer` `filters` `live`\
`^1798637190`

Custom base layers (1798711688): did I read the layers area right? One row for each saved layer, and
the open one takes the gray first place of `all`. (from ^1798637190)

* A row for each saved layer (Recommended): The rows of the branches become the rows of the saved
  layers. The open one is the start of its row, with its levels after it. Esc from it goes to `all`,
  and the row stays.
* All saved layers in one row: The saved layers stand side by side after `all`, and the levels of
  the open one are in a second row. It takes less height, and long names have to scroll.

<details><summary>C</summary>

C: A row for each saved layer (Recommended)

</details>

## [done] what happens, and how does a saved one go away?
`1798714448` `!question` `ilayer` `filters` `live`\
`^1798637190`

Custom base layers (1798711688): 5 are saved and you save a sixth. What happens, and how does a
saved one go away? (from ^1798637190)

* Refused with a message; x deletes one (Recommended): Nothing you saved is lost by itself. The
  pointer on a saved layer shows an x that deletes it.
* The one opened longest ago goes; x too: As the branches do now: saving always works, but a layer
  you named may disappear.

<details><summary>C</summary>

C: The one opened longest ago goes; x too

</details>

## [done] what does the new custom base layer hold?
`1798714447` `!question` `ilayer` `filters` `live`\
`^1798641104`

Custom base layers (1798711688): you are in an open layer, pick filters and press ctrl+enter. What
does the new custom base layer hold? (from ^1798641104)

* The open layers and the picks (Recommended): Exactly the tasks of the preview: the filters of the
  open layers and your picks, together. The number on the button is the number of the saved layer.
* Only the picks, on all tasks: The open layers are left out, so the saved layer may have more tasks
  than the preview showed.

<details><summary>C</summary>

C: The open layers and the picks (Recommended)

</details>

## [done] custom base layers (1798711688): how long is a…
`1798714446` `!question` `ilayer` `filters` `live`\
`^1798633627`

Custom base layers (1798711688): how long is a saved layer kept? Now a reload forgets all levels.
(from ^1798633627)

* Across reloads and restarts (Recommended): Saved in ~/.tf/.tf.db beside the layout of the page. It
  is a rule, not a list: new tasks that match join it.
* Until a reload: Only in the memory of the page, as the levels now. Less to build, and you make
  them again after each reload.

<details><summary>C</summary>

C: Across reloads and restarts (Recommended)

</details>

## [done] are they shown?
`1798714445` `!question` `graph` `ilayer` `live`\
`^1798633627`

Fold cones (1798710149): a filter `todo` is open and you unfold the left cone of a task. Its
blockers that are done did not pass the filter. Are they shown? (from ^1798633627)

* Yes, the whole cone (Recommended): You asked for the cone, so you get all of it, and every dashed
  link can be unfolded. It makes an exception to the rule that a layer has only tasks of the layer
  below.
* No, only what the layer below has: The rule of the layers stays strict. On a filter over a filter
  there is then often nothing to unfold, and some dashed links cannot open.

<details><summary>C</summary>

C: the whole cone should be presented, but the tasks which are not matched with filters of the
   current layer should be faded

</details>

## [done] does a search or a filter from the base still…
`1798714444` `!question` `graph` `ilayer` `live`\
`^1798633627`

Fold cones (1798710149): you folded some cones at the base. Does a search or a filter from the base
still find the folded tasks? (from ^1798633627)

* Yes, the base searches every task (Recommended): Folding at the base only tidies the picture. A
  search never misses a task because of a fold you made earlier and forgot.
* No, only the shown tasks: The same rule as in the layers: what you see is what is searched.

<details><summary>C</summary>

C: Yes, the base searches every task (Recommended)

</details>

## [done] where should the new section `queued`…
`1798714430` `!question` `live` `session`\
`^1798642701`

Where should the new section `queued` (1798714111) stand in the sessions bar? It has a heading for
each project with a queue, sorted by name, and under it that project's sessions in the order they
start. `planned` keeps the saved plans that are in no queue. (from ^1798642701)

* Right after running (Recommended): What runs now, then what starts next by itself, then what waits
  for you.
* Right before planned: The sections stay in the order of the stages: a queued plan is one step
  further than a saved one, and one behind an implemented one.

<details><summary>C</summary>

C: Right after running (Recommended)

</details>

## [done] on which systems does `tf ui` open a native…
`1798714025` `!question` `cli` `ui` `docs`\
`^1798621476`

1798621476: on which systems does `tf ui` open a native window? The plan is a small window of the
system's own web view (crates `wry` and `tao`) with the page of the server in it, so there is one
page to maintain. On macOS it needs nothing more to build; on Linux it needs the GTK and WebKitGTK
development packages. (from ^1798621476)

* macOS now, Linux opens the browser (Recommended): No new packages for anybody. On Linux `tf ui`
  does what `tf ui --web` does and says so in one line. A window for Linux can be a later task.
* macOS and Linux: The same window on both. Everyone who installs tf on Linux needs the WebKitGTK
  packages, and the installer checks for them. I cannot test it on this machine.

<details><summary>C</summary>

C: think only about macos, no need to think about linux or windows

</details>

## [done] what should that do to your screen?
`1798714024` `!question` `cli` `ui` `docs`\
`^1797603642`

1798621476: every `tf` command of an agent runs `tf ui` first. What should that do to your screen?
When you type `tf ui` yourself, it always opens the window or brings it to the front. (from
^1797603642)

* Open only when nothing is open (Recommended): As today: an agent opens the window when neither a
  window nor a browser page is connected, and never brings an open one to the front. The skills use
  a flag for it, `tf ui --quiet`.
* Never open: The skills use `tf ui --no-open`: an agent only makes sure the server runs. You open
  the window yourself; until then the questions of a terminal session stay in the terminal.
* Always bring it to the front: One command for you and the agents, with no flag. The window takes
  the focus each time an agent runs a tf command.

<details><summary>C</summary>

C: Open only when nothing is open (Recommended)

</details>

## [done] what happens to these agents?
`1798714023` `!question` `cli` `ui`\
`^1797603623`

p2: you confirm a stop while agents of the server still work. What happens to these agents? (from
^1797603623)

* They go on without the server (Recommended): As with a restart today: an agent that implements
  finishes its work, but the page does not see its end. A plan that is being made is lost, and the
  queue starts again with the next `tf ui`. The warning says all of this.
* They are ended too: The stop ends the agents the server started, so nothing works on after it.
  Their sessions show as failed at the next start and can be continued there; half-done changes stay
  in the repository.

<details><summary>C</summary>

C: They go on without the server (Recommended)

</details>

## [done] how?
`1798714022` `!question` `cli` `ui` `docs`\
`^1798667242`

1798621476: the web view of macOS has no browser notifications, so the native window has to send
them itself. How? (from ^1798667242)

* Real macOS notifications, from an app bundle (Recommended): tf makes a small `~/.tf/tf.app` by
  itself, signed for this machine only. The window has its own name and icon in the Dock, and a
  click on a notification opens the session, as in the browser. macOS may ask for permission again
  after an update of tf.
* Simple ones, with no click: Sent through `osascript`, with no app bundle. They show under the name
  of Script Editor, and a click does not open the session. The window has no Dock icon of its own.
* None in the native window for now: The least code. Only an open browser page notifies you, and a
  later task adds the rest.

<details><summary>C</summary>

C: Real macOS notifications, from an app bundle (Recommended)

</details>

## [done] how does the agent get them?
`1798713574` `!question` `ui` `dynamic-plan-mode` `grooming` `session`\
`^1798469384`

Task 1798712439: you add tasks while the agent is still planning. How does the agent get them? (from
^1798469384)

* At its next question or plan (Recommended): The way a changed answer reaches it today. An open
  question is withdrawn at once; else its next question or plan comes back with the new tasks, and
  it plans again with all of them. It keeps what it has read, and this works for an agent in a
  terminal too. It may read on for some minutes before it hears of them.
* Stop it and start again at once: The live ends the background agent and resumes its conversation
  with all the tasks. Immediate, but the step it is in is lost and the conversation is read again.
  An agent in a terminal cannot be stopped so: it would still hear at its next question or plan.

<details><summary>C</summary>

C: At its next question or plan (Recommended)

</details>

## [done] should the button still warn while a session…
`1798713573` `!question` `ui` `dynamic-plan-mode` `grooming` `session`\
`^1798551116`

Task 1798712439: a grooming runs one separate model call for each task, so adding a task resets
nothing for the others. Should the button still warn while a session grooms? (from ^1798551116)

* No warning (Recommended): The added task is groomed beside the others in the same session. Results
  that are ready or still being made stay as they are.
* Warn while it grooms: The same confirmation as in planning, while a call of the session still
  runs. The results of the others stay all the same.

<details><summary>C</summary>

C: No warning (Recommended)

</details>

## [done] where does the priority stand in the window new…
`1798713572` `!question` `wizard` `ui`\
`^1798625804`

Task 1798712286: where does the priority stand in the window `new task`? (from ^1798625804)

* A row right below the type (Recommended): One row for each part, as in the rest of the window:
  `priority` with high, medium and low. The form gets one row longer and scrolls as before.
* In the same row as the type: Type chips, then priority chips in one line. Saves a row, but there
  are seven chips and two labels in 560 px, and a narrow page scrolls them sideways.

<details><summary>C</summary>

C: In the same row as the type

</details>

## [done] what should happen to that row, in the right…
`1798713509` `!question` `ui` `session`\
`^1798549208`

1798710669: the link above the project row is the goal of the session, the first of its tasks, which
only gives the session its id. The task list below has it too. What should happen to that row, in
the right sidebar and on the session card? (from ^1798549208)

* Remove the row (Recommended): The title already says what the session is about, and all its tasks
  are listed below. The line `no task yet` of a session that has no task stays.
* Label it: The row stays and starts with the word `goal`, with a hint: the first task, which names
  the session.

<details><summary>C</summary>

C: i think the goal of the session is outdated logic. lets remove this logic. now session can have
   mutiple tasks. the goal is to deliver them. session just plans and impleemnts tasks, no one to
   one correspondence with task.

</details>

## [done] should that one go too?
`1798713508` `!question` `ui` `session`\
`^1798642395`

1798710902: the letters b, q and j go from every task link in both sidebars. The details of a
selected task also show its type as a word chip, such as `bug`, beside the status. Should that one
go too? (from ^1798642395)

* Hide it too (Recommended): No type chip of a task is left in any sidebar, as you wrote. The type
  filter and the type choice while grooming stay, for they are controls.
* Keep it in the details: Only the letters before the links go. The details of one task still say
  its type.

<details><summary>C</summary>

C: Hide it too (Recommended)

</details>

## [done] what do you see after such a click?
`1798713507` `!question` `ilayer` `ui` `graph`\
`^1798633627`

1798712104: in the code a click on empty space inside a layer should already go to the base, so I
have not found the cause yet. What do you see after such a click? (from ^1798633627)

* The layer stays open: The frame of the layer and its chip in the layers row are still there, only
  the selected cards are not selected any more.
* Layer closes, view stays: The chip is gone and the base is open, but the view does not fly back to
  where it was.
* Only sometimes: It depends on how the layer was opened (session, card, filter) or on what was done
  before. Please say what you did, in your own words.

<details><summary>C</summary>

C: misunderstanding: now it works as designed. i want to change it. i described how i want it to
   work. please reword the task as well.

</details>

## [done] how much of it should this session remove?
`1798713506` `!question` `cli` `session` `ui`\
`^1798036576`

The goal is not only that row: all commands and skills name a session by its first task (`tf session
end <goal>`, `tf plan commit <goal>`), and so do the server and its store. How much of it should
this session remove? The cli part is proposed as p1. (from ^1798036576)

* The page now, p1 later (Recommended): 1798710669 removes the goal from everything you see on the
  page. p1, an id of its own for a session in the cli, the server, the store and the skills, is
  written as an open task and planned by itself.
* All of it now: This session does p1 too. It touches about 500 places in the server, the format of
  the store and all the skills, and I first have to investigate it and extend this plan.
* Only the page, no p1: The commands keep the first task as the name of a session, as an internal
  detail, and p1 is dropped.

<details><summary>C</summary>

C: All of it now

</details>

## [done] what does dropping the focus mean for that border?
`1798713505` `!question` `ilayer` `ui` `graph`\
`^1798641110`

1798712104: a click on empty space inside the layer drops the selection and keeps the layer open. A
layer that a focus opened marks its focused cards with a golden border. What does dropping the focus
mean for that border? (from ^1798641110)

* The golden border goes too (Recommended): All cards of the layer look the same after the click,
  and nothing is selected. The border is there again when the tasks are focused again.
* The golden border stays: Only the selection and the clicked session in the right sidebar go. The
  border still says what opened the layer.

<details><summary>C</summary>

C: The golden border goes too (Recommended)

</details>

## [done] right click on a task opens a context menu
`1798708420` `ui` `wizard` `graph`\
`<1798626750` `<1798710813`\
`a67e4561-657a-4bc2-a69e-bddd9c1dcbc0` `@1fbaed3`

Right click on a task opens a context menu.

The menu starts with one block, *new task*, which holds these actions:

1. *new prev*: a new task that blocks the current one;
2. *new next*: a new task that is blocked by the current one.

<details><summary>A · A</summary>

A: Original wording: right click on task should open context menu.

   lets add first block *new task* which holds actions:
   1. new blocker
   2. new <lets come to a simple name meaning new task which will have unblock link from the current
      task>

A: A right click on a card (ctrl+click on macOS too) opens a menu with `new prev` and `new next`.

   Each opens the window `new task` in the project of the task, with the link there. A closed task
   has `new prev` disabled, and a card of a plan has no menu. Committed in 1fbaed3.

   Closed as chosen in the planning: committed on `right-click-on-a-task-opens-a-context-menu`,
   pushed, merged into `main` and deployed. Pull request link:
   https://github.com/blitzarx1/tf/compare/right-click-on-a-task-opens-a-context-menu?expand=1

</details>

## [done] answer questions in the right sidebar too
`1798708799` `grooming` `dynamic-plan-mode` `ui`\
`<1798637889` `<1798656621` `<1798191992` `<1798710812`\
`a67e4561-657a-4bc2-a69e-bddd9c1dcbc0` `@1e34215`

When there are questions to answer in planning or grooming, they should be in the groom/plan view of
the right sidebar, with their options.

Now the owner first has to click a question in the graph, and only then has the options to choose
from. Both ways must work:

- answering in the groom/plan view of the right sidebar;
- clicking a question in the graph, as now.

<details><summary>A · A</summary>

A: Original wording: when there are questions to answer in planning or grooming, they should be
   located in the groom/plan view on the right sidebar. now i need to ffirst click question in the
   graph and only after i have options to choose. we need to have both approaches working.

A: The view of a session has its open questions with their options, in planning and in grooming.

   An answered one is its answer and `change the answer`. A click on the card in the graph works as
   before. Committed in 1e34215.

   Closed as chosen in the planning: committed on `right-click-on-a-task-opens-a-context-menu`,
   pushed, merged into `main` and deployed. Pull request link:
   https://github.com/blitzarx1/tf/compare/right-click-on-a-task-opens-a-context-menu?expand=1

</details>

## [done] groom and plan: input above, buttons in one row
`1798708674` `grooming` `ui` `dynamic-plan-mode`\
`<1798625557` `<1798656620`\
`a67e4561-657a-4bc2-a69e-bddd9c1dcbc0` `@06e1699`

In the groom view:

1. The input `what to change` is above the action buttons.
2. `groom again` is in one row with `accept as is` and `discard`. Now it takes a whole row of its
   own.
3. The order of the buttons:
   1. highlighted: `accept as is` when there are no questions, `groom again` with the answered
      questions when there are questions;
   2. `accept as is` when there are answered questions, `groom again` when there are no questions;
   3. `discard`.

The plan view has the same layout logic: the input above, the buttons in one row, the highlighted
one first.

![Screenshot 2026-12-31 at 11.13.52 AM.png](images/1798708674-1.png)

<details><summary>A · A</summary>

A: Original wording: groom view: input above, buttons in one row

   1. what to change input should be located above action buttons in the groom view
   2. groom again button should be in 1 row with accept as is and discard. now it somehow occupies a
      whole separate row.
   3. order of the buttons: 3.1. highlighted: accept as is (when no questions) / groom again with
      answered questions (when there are questions) 3.2. accept as is (when there are answered
      questions) / groom again (when there are no questions) 3.3. discard

   ![Screenshot 2026-12-31 at 11.13.52 AM.png](images/1798708674-1.png)

A: The groom view and the approval of a plan have the input on top, then one row of buttons with the
   way on first, then the models.

   With an answer or typed words the first one is `groom again` (`keep planning` for a plan), else
   `accept as is` (`start implementation`). In a narrow bar the row of a plan wraps. Committed in
   06e1699.

   Closed as chosen in the planning: committed on `right-click-on-a-task-opens-a-context-menu`,
   pushed, merged into `main` and deployed. Pull request link:
   https://github.com/blitzarx1/tf/compare/right-click-on-a-task-opens-a-context-menu?expand=1

</details>

## [done] refactor sessions and details buttons
`1798709531` `ui`\
`<1797437626`\
`a67e4561-657a-4bc2-a69e-bddd9c1dcbc0` `@28e18a2`

The buttons `sessions` and `details` that hide and show the two bars change.

- **Open bar:** its button is no longer visible. Instead the bar hides when it is resized below its
  sane minimal width.
- **Closed bar:** a left chevron at the bottom left of the screen opens the sessions, a right one at
  the bottom right opens the details.
- The chevrons lie over the page, medium to big, semi-transparent.
- On hover a chevron becomes opaque and its tooltip says which bar a click opens.
- A click opens that bar.

<details><summary>A · A</summary>

A: Original wording: refactor sessions and details buttons:
   1. in open state the session/details button is be visible. it is replaced by hiding the sidebar
      when it is resized below its sane minimal limit.
   2. in closed state the buttons are displayed on the corresponding left or right bottom of the
      screen and are displayed as overlayed medium big size semi transparen left and right chevrons.
      they became opaque on hover and get the tooltip off what bar will be opened on click. on click
      it should open the corresponding bar.

A: A bar hides when its edge is dragged under its least width (200 for the sessions, 360 for the
   details), and a chevron in the bottom corner opens it again.

   It comes back with the width it had. The keys `[` and `]` work as before, and a double click on
   the edge hides the bar too. Committed in 28e18a2.

   Closed as chosen in the planning: committed on `right-click-on-a-task-opens-a-context-menu`,
   pushed, merged into `main` and deployed. Pull request link:
   https://github.com/blitzarx1/tf/compare/right-click-on-a-task-opens-a-context-menu?expand=1

</details>

## [done] lower levels ignore hover, stay static
`1798709244` `!bug` `graph` `ilayer` `ui`\
`<1798190024` `<1798633627` `^1798633627`\
`a67e4561-657a-4bc2-a69e-bddd9c1dcbc0` `@9b777df`

There should be no highlighting on hover, and no other reaction, on the lower levels. Only the
current level lights its cones or reacts to interactions. All lower levels should be dead and stay a
static background.

<details><summary>A · A</summary>

A: Original wording: lower levels stop reacting to hover

   there should be now highlighting on hover or any other actions on lower levels. only current
   level lits its cones or reacts to any interactions. all lower levels should be dead and be just a
   static background

A: Only the open level reacts to the hover, the selection and the picked filters.

   The levels under it keep the look they have at rest. The chips of the level list still open their
   level, and the breathing mark of a waiting question still shows below. Committed in 9b777df.

   Closed as chosen in the planning: committed on `right-click-on-a-task-opens-a-context-menu`,
   pushed, merged into `main` and deployed. Pull request link:
   https://github.com/blitzarx1/tf/compare/right-click-on-a-task-opens-a-context-menu?expand=1

</details>

## [done] counters of `all` always on the right side
`1798709138` `!bug` `ilayer` `ui`\
`<1798645323` `^1798645323`\
`a67e4561-657a-4bc2-a69e-bddd9c1dcbc0` `@72c2b16`

The counter of the `all` chip stands in a different place depending on whether `all` is the single
layer or not.

It should always be on the right side of the chip, never under it.

The two screenshots show the two positions.

![Screenshot 2026-12-31 at 11.24.21 AM.png](images/1798709138-1.png)

![Screenshot 2026-12-31 at 11.24.10 AM.png](images/1798709138-2.png)

<details><summary>A · A</summary>

A: Original wording: different location of counters for `all` layer depending on the fact of if the
   all is the single layer or not.

   it should be fixed and always be located on the right side, never under.

   ![Screenshot 2026-12-31 at 11.24.21 AM.png](images/1798709138-1.png)

   ![Screenshot 2026-12-31 at 11.24.10 AM.png](images/1798709138-2.png)

A: The count stands right of `all`, also when it is the only level.

   The chip laid its content out as its parent does, and `all` alone stood in no row. Committed in
   72c2b16.

   Closed as chosen in the planning: committed on `right-click-on-a-task-opens-a-context-menu`,
   pushed, merged into `main` and deployed. Pull request link:
   https://github.com/blitzarx1/tf/compare/right-click-on-a-task-opens-a-context-menu?expand=1

</details>

## [done] context menu (1798708420): what is the second…
`1798710813` `!question` `ui` `wizard` `graph`\
`^1798708420`

Context menu (1798708420): what is the second action called, the one that creates a task blocked by
the task you right-clicked? (from ^1798708420)

* new next (Recommended): Short, and `next` is what the format already calls this link (`>`).
* new follow-up: Reads naturally, but tf already uses follow-up for later notes on a finished task.
* new blocked: Mirrors `new blocker`, but the two are easy to mix up.

<details><summary>C</summary>

C: new next (Recommended)

</details>

## [done] right sidebar (1798708799): how should the…
`1798710812` `!question` `grooming` `dynamic-plan-mode` `ui`\
`^1798656621`

Right sidebar (1798708799): how should the questions of a planning or grooming stand in the session
view? (from ^1798656621)

* all open, with their options (Recommended): Every open question shows its text, options and
  own-answer field. An answered one shrinks to its answer and `change the answer`.
* one at a time: The first open question shows its options and the others are single lines;
  answering moves to the next. Shorter, but you do not see all options at once.

<details><summary>C</summary>

C: all open, with their options (Recommended)

</details>

## [done] send notification when action is needed
`1798667242` `ui` `session` `dynamic-plan-mode`\
`<1798191991`\
`dea6c03e-e5af-4023-8e9c-d2726a0e5997` `@e816a43`

Send the owner a notification when an action of theirs is needed, so that they learn about it
without having to look for it.

Action is needed whenever anything waits for the owner, with no fixed list: for example a question
to answer, a plan to approve or to start, a result to accept, tasks to plan next, a failure, a
login.

How it is delivered:

- It is a browser notification from the live page.
- It comes only when the page is not in focus. While the owner is looking at the live page, no
  notification is sent.
- A click on the notification brings the live page to the front and opens the session that waits.

<details><summary>A · A</summary>

A: Original wording: send notification when action is needed

A: the live page sends a notification of the browser when anything begins to wait for the owner and
   the page is not in focus. A click on it opens the session.

   The decisions of the owner in the planning (the live lost them before they were written as
   question tasks):

   * what notifies: "the notification should be fired if ANY action from the user is needed, no need
     to limit by these 3 items". It replaced the answer "the three, and a failed session";
   * how it is turned on: a link `notifications: turn on` under the account, gone once allowed.

   Not told: a permission that Claude Code asks for in a terminal, for tf has no hook for it, and
   what waited already when the page was loaded or last in focus.

   Branch `send-notification-when-action-is-needed`; the owner chose to close, commit, push, merge
   into `main` and push, and deploy:
   https://github.com/blitzarx1/tf/compare/send-notification-when-action-is-needed?expand=1

   Note: tested in a browser with a stand-in for its notifications; the real one of the system was
   not seen. Turn it on once on the page.

</details>

## [done] seed a new .tf from the page with defaults
`1798626961` `cli` `ui` `skill`\
`<1798626722` `<1798630442` `<1797258750` `<1797245528` `<1798666465` `<1798666467` `<1798666468`
`<1798666469` `<1798666470` `>1798551030`\
`a4534373-5568-4114-b1cb-b0b71cc1752d` `@9809c6e`

There should be a way to init tf in a new location from the live page. The process is called
`seeding`: we seed the `.tf`, and later grow and customize it along with the development of the
project.

The form shows an initial setup with sane defaults, and each of them can be configured:

1. git or no git, inferred from the folder;
2. add tf to `.gitignore` or not;
3. the session options: whether a merge into main is proposed at all, what a deploy means, whether
   the work goes into a new branch or not;
4. custom instructions and hooks: skills and `AGENTS.md` are made automatically as needed.

From these choices the seeding writes the `AGENTS.md` and the skills the project needs, so that its
`.tf` is configured as the owner chose.

<details><summary>A · A</summary>

A: Original wording: tf init from the ui

   there should be possibility to init tf in some new loc. there should be some initial setup with
   sane defaults displayed with possibility to configure

   1. git or no git (infered from the folder)
   2. add tf to gitignore or not
   3. finalize session options configuration. deploy meaning, should merge to main be proposed at
      all, work in new branch or not. worktrees, etc
   4. some custom instructions, hooks (automatically generate skills and custom agents.md etc)

   this config and some more on your choice, should create custom agent.md and skills if needed for
   the local .tf to be configured according to users choice.,

   the process of initing new .tf should be called `seeding` as we seed the .tf and later grow and
   customize it along with project development.

A: The link `seed a project` beside `project settings` opens a window that seeds a `.tf`: in a found
   repository or a typed folder below `$HOME`, with the choices for git, `.gitignore`, the end of a
   session, `AGENTS.md`, the draft `grow the seed` and the codegraph index. `tf init` has the same
   choices as flags, but the settings, which are in `tf config`. No existing file is overwritten.

   Committed in 9809c6e on the branch `an-optional-codegraph-index`. Closed by the option
   `[danger] close, commit, push, merge into main and push, deploy`:
   https://github.com/blitzarx1/tf/compare/an-optional-codegraph-index?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: a worktree for each session is a task of its own, `1798666464`, in the backlog.

</details>

## [done] a session shows its use of codegraph
`1798666463` `ui` `cli` `session` `codegraph`\
`<1798626722` `<1798465390` `<1798453733`\
`a4534373-5568-4114-b1cb-b0b71cc1752d` `@42c27c9`

The statistics and the logs of the codegraph usage by the agent (1798626722), on the live page:

* each call is in the log of its session, with the goal of the agent and the output it got;
* the statistics of the session say how many calls there were, by command, how long they took and
  how much output the agent read.

<details><summary>A</summary>

A: The statistics of a session have a part `code index`: for each command how many calls, how long
   and how much output. The log says in plain words what each `tf code` call asked.

   Committed in 42c27c9 on the branch `an-optional-codegraph-index`. Closed by the option
   `[danger] close, commit, push, merge into main and push, deploy`:
   https://github.com/blitzarx1/tf/compare/an-optional-codegraph-index?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: the time holds the sync and a wait for a permission; calls of subagents are not counted.

</details>

## [done] an optional codegraph index of a project
`1798626722` `context` `codegraph` `cli` `skill`\
`<1798666466`\
`a4534373-5568-4114-b1cb-b0b71cc1752d` `@ccaabd8`

`tf init` accepts `--codegraph`: it then also makes the codegraph index of the project.

* When a project has the index, the agent knows how to use it: it asks the index instead of reading
  and searching the code.
* Without codegraph the agent works as it does now.
* There are statistics and logs of how the agent uses codegraph.

<details><summary>A · A</summary>

A: Original wording: optional codegraph usage

   in cli tf init should accept --codegraph param and if passed also init codegraph index in the
   .tf. making sure agent know how to use codegraph if it is present in the .tf.

   there should be also statistics and logs on codegraph usage by the agent.

   if there is no codegraph agent works without it.

A: `tf init --codegraph` makes the index in `.codegraph/` beside `.tf`, and `tf code <command>` asks
   it: it brings the index up to date first, then runs the command. In a project with no index, or
   with no `codegraph` installed, the agent works as before.

   Committed in ccaabd8 on the branch `an-optional-codegraph-index`. Closed by the option
   `[danger] close, commit, push, merge into main and push, deploy`:
   https://github.com/blitzarx1/tf/compare/an-optional-codegraph-index?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: tf does not install codegraph: `npm i -g @colbymchenry/codegraph` (Node 20 to 24). The
   guide for the agent is printed by `tf code` with no arguments and is no skill file, for every
   folder of `skill/` is linked into all sessions. `tf skills` names it where an index is.

</details>

## [done] what does this session build?
`1798666470` `!question` `cli` `ui` `skill`\
`^1798656625`

1798626961 is blocked by the draft 1798626722 (codegraph), but nothing in seeding needs it.
codegraph is also not installed on this machine. What does this session build? (from ^1798656625)

* Only seeding (Recommended): The link to codegraph is turned around: codegraph waits for seeding
  and later adds its own row to the form. 1798626722 stays an open task for a session of its own.
* Seeding and codegraph: Also `tf init --codegraph`, the guidance for the agent, and the usage
  statistics and logs. Much larger, and needs codegraph installed here to verify it.
* Codegraph's init part only, with seeding: `tf init --codegraph` and a row in the form that is
  enabled when codegraph is installed. The usage statistics and logs become a task of their own.

<details><summary>C</summary>

C: Seeding and codegraph

</details>

## [done] how do you choose the new location in the form?
`1798666469` `!question` `cli` `ui` `skill`\
`^1798630500`

1798626961: how do you choose the new location in the form? The browser cannot give the page a real
folder path, so the server has to help. (from ^1798630500)

* Type a path, with suggestions (Recommended): You type below `~`, and the server offers the
  matching subfolders, git repositories marked. A folder that does not exist yet is created when its
  parent is there.
* Pick from found repositories: The server lists the git repositories below `~` that have no `.tf`,
  and you pick one. No typing, but no plain or new folder.
* Both: The found repositories are listed first, and a typed path works for everything else. The
  walk of `~` costs a moment when the form opens.

<details><summary>C</summary>

C: Both

</details>

## [done] when the folder has no git repository, what does…
`1798666468` `!question` `cli` `ui` `skill`\
`^1798626961`

1798626961: when the folder has no git repository, what does the form do about it? (from
^1798626961)

* Offer `git init`, off (Recommended): The form says there is no git and has a switch to run `git
  init`. It is off by default, so nothing you did not choose is created.
* Offer `git init`, on: The same switch, on by default: a new project starts as a repository unless
  you turn it off.
* Only say so: The form says there is no git, and hides the settings that need it. You run `git
  init` yourself.

<details><summary>C</summary>

C: Offer `git init`, off (Recommended)

</details>

## [done] what does seeding generate from your choices…
`1798666467` `!question` `cli` `ui` `skill`\
`^1798630500`

1798626961: what does seeding generate from your choices, beside `tf.md` and the settings skill
`tf-<project>-settings`? (from ^1798630500)

* Files by rule, plus a first draft task (Recommended): Written by rule: an `AGENTS.md` with your
  instructions and a `CLAUDE.md` that imports it, if they are missing. Then a draft `grow the seed`:
  when you play it, an agent reads the project and proposes skills, hooks and a fuller `AGENTS.md`
  in a plan.
* Files by rule only: `AGENTS.md`, `CLAUDE.md` and the settings, filled from the form. The same
  input always gives the same files. Growing it is left to the draft 1798551030 (seed concept).
* A model writes them during seeding: A model reads the project and drafts skills, hooks and
  `AGENTS.md`, which you accept in the form. Slower, costs tokens, and is weaker on the value
  deterministic.

<details><summary>C</summary>

C: Files by rule, plus a first draft task (Recommended)

</details>

## [done] where does the codegraph index live?
`1798666466` `!question` `context` `codegraph` `cli` `skill`\
`^1798626722`

1798626722: where does the codegraph index live? You wrote "in the .tf", but codegraph takes only a
plain folder name in the project root: `.tf/.codegraph` is refused, and `.tf` itself would mix its
database and its own `.gitignore` with `tf.md`. (from ^1798626722)

* `.codegraph/` beside `.tf` (Recommended): codegraph's own default place, made with `--local-only`,
  so it ignores itself in git. Any other tool that knows codegraph finds it too, and `tf.md` is
  never at risk.
* In `.tf`, through a symlink: The data is in `.tf/.codegraph` and `.codegraph` in the project root
  links to it. Follows your words, but there is still an entry in the root, git has to ignore the
  link too, and codegraph's handling of links is not verified yet.

<details><summary>C</summary>

C: `.codegraph/` beside `.tf` (Recommended)

</details>

## [done] what does the form offer?
`1798666465` `!question` `cli` `ui` `skill`\
`^1798630442`

1798626961: your draft names worktrees among the session options. Today a session works in the
project folder, and a worktree is used only for work across several repositories. What does the form
offer? (from ^1798630442)

* Branch rule only, worktrees later (Recommended): The form has what `tf config` has now: branch,
  push, merge, deploy, commands, instructions. A worktree for each session becomes a task in the
  backlog, because the live must then also allow two implementations in one repository.
* Add `branch: worktree` now: A third value: each session works in a git worktree of its own below
  `~/.tf/.worktrees`. The skills and `tf config` learn it; implementations in one repository still
  wait for each other.
* No worktrees at all: The form has what `tf config` has now, and no task is written for worktrees.

<details><summary>C</summary>

C: Branch rule only, worktrees later (Recommended)

</details>

## [done] decide how a session ends in planning
`1798647610` `dynamic-plan-mode` `session` `skill` `ui` `cli`\
`<1798642701` `<1798630442` `<1798191988` `<1798204223` `<1798195587` `<1798663740` `<1798663741`\
`31ca8ad3-142f-476f-8eae-8a1d9c7c4d78` `@92eb1ed`

The finalization option should be decided in planning, so that the implementation queue is not
interrupted by asking the owner to choose it at the end of implementation.

<details><summary>A · A</summary>

A: Original wording: the end of a session is decided in planning

   finalization opption should be decided in planning, to not interrupt implementation queue by
   asking user to choose the finalization option at the end of implementation

A: `End session` is the last question of every planning. The answer is in the plan as `## End`, and
   the implementation does it without asking.

   * the live sends back a plan that never asked it, and the answer may change until the approval;
   * `tf session finalize <goal>` says that the work is done and the chosen end begins;
   * the agent asks after the work only when that end no longer fits.

   Committed in 92eb1ed on the branch `decide-how-a-session-ends-in-planning`. Closed by the option
   `close, commit, push, merge into main and push, deploy`:
   https://github.com/blitzarx1/tf/compare/decide-how-a-session-ends-in-planning?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: an agent session that already runs keeps the old skill text; its next plan is sent back
   once, with the instruction to ask first.

</details>

## [done] where is the end of a session decided?
`1798663741` `!question` `dynamic-plan-mode` `session` `skill` `ui` `cli`\
`^1798642701`

Task 1798647610: where is the end of a session decided? Today it is asked after the implementation,
and the next plan of the queue waits for your answer. (from ^1798642701)

* Asked in every planning (Recommended): One more question before the plan is ready, with the same
  options as today (close, commit, push, merge, deploy). The answer is written in the plan, so a
  queued plan carries it. The settings of the project still limit the options.
* A setting of the project: A new key of tf config names the end once for all sessions of the
  project, and no planning asks. Merge and deploy would then happen without a choice for each plan,
  which rule 10 of tf forbids today.
* Both: the setting, else asked: The planning asks only when the project has no such setting. Fewest
  questions, more to build, and the same conflict with rule 10.

<details><summary>C</summary>

C: project setting decides options, not choosing the default, it should be asked in every planning

</details>

## [done] what should the agent do when the chosen end no…
`1798663740` `!question` `dynamic-plan-mode` `session` `skill` `ui` `cli`\
`^1798650748`

Task 1798647610: what should the agent do when the chosen end no longer fits, for example the
verification fails, the merge has a conflict, or the work differs from the plan? (from ^1798650748)

* Stop and ask (Recommended): The agent asks how the session ends, as today, and the queue waits for
  you. It happens only when something went wrong, and nothing half-done is under the next plan. It
  matches your choice that the queue pauses at a failure.
* Commit on the branch and go on: The agent commits what there is on the session branch, leaves the
  task open with a note, and ends the session. The queue never waits, but the next plan starts
  without this work.

<details><summary>C</summary>

C: Stop and ask (Recommended)

</details>

## [done] configure an existing project from the page
`1798630500` `ui` `cli`\
`<1798630442` `<1798656625` `>1798626961`\
`54c43574-22fb-4a48-9b70-949be325a843` `@07fe7a0`

The configuration of a project should be possible for a project that already exists, not only when
tf is set up in a new place.

* A link `project settings` on the live page opens a form for any registered project: the branch
  rule, which ends of a session are offered (push, merge, deploy), the commands of the deploy, and
  own instructions.
* The form reads and writes the settings skill of the project (1798630442). `tf init from the ui`
  (1798626961) reuses it later.

<details><summary>A</summary>

A: Original wording: project configuration could be configured for existing project

A: The link `project settings` beside `new task` opens the form for any registered project but `~`;
   the server reads and writes by the functions of `tf config`. Committed in 07fe7a0.

   Note: `cli/auth` is a log of a test that got into the repository; the test writes there no more,
   and the file can be deleted.

   Closed by the option `close, commit, push, merge into main and push, deploy`, on the branch
   `grooming-questions-look-as-planning-ones`:
   https://github.com/blitzarx1/tf/compare/grooming-questions-look-as-planning-ones?expand=1

</details>

## [done] how a session ends is a setting of the project
`1798630442` `cli` `skill` `session`\
`>1798630500`\
`54c43574-22fb-4a48-9b70-949be325a843` `@c5874fa`

The options at the end of a session should be configurable in the setup of a project, as a custom
skill.

* `tf config` prints and sets the settings of the nearest project: the branch rule, whether push,
  merge and deploy are offered, the commands of the deploy, own instructions.
* They are kept in one file, a custom skill of the project that tf writes:
  `.claude/skills/tf-<project>-settings/SKILL.md`.

<details><summary>A</summary>

A: Original wording: finalization option should be configurable in project setup as custom skills

A: `tf config` prints and writes the settings of a project, kept in the custom skill
   `tf-<project>-settings`: the branch, push, merge and deploy as `offer` or `never`, the deploy
   commands and own instructions. Committed in c5874fa.

   Closed by the option `close, commit, push, merge into main and push, deploy`, on the branch
   `grooming-questions-look-as-planning-ones`:
   https://github.com/blitzarx1/tf/compare/grooming-questions-look-as-planning-ones?expand=1

</details>

## [done] titles of 50 chars, ranked links, a still form
`1798634327` `wizard` `ui` `git` `cli` `format`\
`<1796929839` `<1798628750` `<1798650746` `<1798656622` `<1798656623` `<1798656624`\
`54c43574-22fb-4a48-9b70-949be325a843` `@0bc1471`

1. A title has at most 50 characters, as a commit title: the title of the task is then a perfect fit
   for the title of the commit, and the description is the seed of the commit message. The cli
   refuses a longer one from an agent, what a model says is cut at a word, and the owner sees a
   counter and may still create.
2. The model advises at most 5 links, ordered by its confidence, which is shown as a percentage.
3. The advice of links is not limited by the chosen type: any kind of link may be advised for any
   type of task.
4. The form does not jump when links are advised or taken out: it has a sane fixed size, with
   placeholders and texts that instruct in them. The same holds for the whole UI there is now:
   nothing shakes, it is minimalistic, and what is clicked has a fixed place.

The existing titles of this project, of closed tasks too, are also reworked to at most 50
characters.

<details><summary>A</summary>

A: Original wording: wizard titles up to 50 chars, five ranked links without type limit, fixed-size
   form

   1. service model limitiations in new task wizard: title - 50 chars max, like commit title. it
      makes the task title to be perfect fit for commit title, and description to be taken as seed
      for commit msg.
   2. advice max 5 links ordered by confidence level, and show the confidence level.
   3. links selection should not be limited by chosen type, any link type could be adviced.
   4. i dont like jiggling of the form when new links are adviced or deleted. the form should be
      sane fixed size with some placeholders, and instructional texts in them. This should be
      applied to any ui we have now. no shaking and jiggling ui, should be miniamlistic with fixed
      locations of actionable elements.

   in this task also refactor existing titles to be 50 chars max

A: The cli refuses a title of an agent over 50 characters, the window lists up to five links with
   their percentage and keeps its size, and what comes by itself moves no button. Committed in
   0bc1471.

   363 older titles of this file were shortened once, by a script that is not in the repository; the
   old ones are in git. The words of the draft 1798446252 went from its title to its description.

   Closed by the option `close, commit, push, merge into main and push, deploy`, on the branch
   `grooming-questions-look-as-planning-ones`:
   https://github.com/blitzarx1/tf/compare/grooming-questions-look-as-planning-ones?expand=1

</details>

## [done] grooming questions look as planning ones
`1798637889` `session` `ui` `grooming` `dynamic-plan-mode`\
`<1798551116` `<1798191988` `<1798625557` `<1798656620` `<1798656621`\
`54c43574-22fb-4a48-9b70-949be325a843` `@ba9bfb7`

Answering the questions of a session that grooms works as in a session that plans: they are shown in
the same style and in the same place, the full view of the session, and not on the session card.

* The questions are the ones of the plan of the session, by the same code: dashed cards, `awaiting
  answer`, the options in the right bar, `change the answer`.
* The session card has a short line only; the result and its buttons are in the full view.

<details><summary>A</summary>

A: Original wording: questions answered in a grooming session are shown like those in a planning
   session, in the full session view

   questions answering mechainc in session which is in grooming stage should be the same as in
   session which is in planning stage - meaning they should be displayed in the same style and in
   the same place (in full session view, not is session card)

A: The questions of a grooming are questions of the plan of its session, drawn and answered by the
   same code; the session card has one line. Committed in ba9bfb7; what follows the form in the view
   of a session was drawn over it, corrected in 07fe7a0.

   Closed by the option `close, commit, push, merge into main and push, deploy`, on the branch
   `grooming-questions-look-as-planning-ones`:
   https://github.com/blitzarx1/tf/compare/grooming-questions-look-as-planning-ones?expand=1

</details>

## [done] what should this session build?
`1798656625` `!question` `ui` `cli`\
`^1798626961`

1798630500, the configuration of an existing project: tf has no project settings today, and the
drafts 1798626961 (`tf init from the ui`) and 1798630442 (finalization options as custom skills)
both wait for them. What should this session build? (from ^1798626961)

* Settings form, how sessions end first: A form `configure` for a registered project: which end
  options are offered (merge, deploy and its commands), the branch rule, own instructions. tf writes
  them as a custom skill of the project. It also does 1798630442, and `tf init from the ui` later
  reuses the form.
* The same with tf init from the ui: Also the draft 1798626961: seeding a new place with the same
  form. It pulls in 1798626722 (codegraph), which blocks it, so it is much larger.
* Leave it for a session of its own: This session does the two other tasks. This draft is only
  written clearly and linked with 1798626961 and 1798630442.

<details><summary>C</summary>

C: Settings form, how sessions end first

</details>

## [done] which ones are shortened?
`1798656624` `!question` `wizard` `ui` `git` `cli` `format`\
`^1796929839`

1798634327: 372 of the 509 titles in this `tf.md` have more than 50 characters (13 of them open or
in the backlog). Which ones are shortened? (from ^1796929839)

* All of this project, closed ones too: A one-time rework by the agent, 366 of them open to you as a
  list before they are written. The old title stays in git, not in a note.
* Only open and backlog: 13 titles plus the drafts of this session. The history stays as it was
  written.
* All registered projects: Also the `tf.md` of the other 14 projects, closed tasks too. These files
  are in other repositories, with commits of their own.

<details><summary>C</summary>

C: All of this project, closed ones too

</details>

## [done] how hard is the limit of 50 characters?
`1798656623` `!question` `wizard` `ui` `git` `cli` `format`\
`^1796929839`

1798634327: how hard is the limit of 50 characters? (from ^1796929839)

* Hard for agents, soft for you: The cli refuses a longer title from an agent (`tf new --agent`, `tf
  prepare`, `tf plan add`), and what a model says is cut at a word. The form shows a counter that
  turns orange over 50, and you may still create: the grooming shortens it.
* Hard everywhere: The field takes no more than 50 characters, and `tf new` of yours refuses a
  longer title too.
* Only the model: Only the prompts and the answers of the service model keep to 50; the cli and the
  form check nothing.

<details><summary>C</summary>

C: Hard for agents, soft for you

</details>

## [done] how is the confidence of an advised link shown?
`1798656622` `!question` `wizard` `ui` `git` `cli` `format`\
`^1798628750`

1798634327: how is the confidence of an advised link shown? (from ^1798628750)

* A percentage: `82%` before each link, the highest first. A small model's numbers are rough, but
  they give a strict order.
* A word: `high`, `medium` or `low` before each link, the highest first; equal ones in the order the
  model said them.

<details><summary>C</summary>

C: A percentage

</details>

## [done] how should the questions of a grooming look?
`1798656621` `!question` `session` `ui` `grooming` `dynamic-plan-mode`\
`^1798551116`

1798637889: a planning session puts each question as a dashed card in the graph, lists it in the
session as `awaiting answer`, and a click opens it in the right bar with its options and your own
words. How should the questions of a grooming look? (from ^1798551116)

* Exactly so, by the same code: They become questions of the session as in planning: dashed cards,
  `awaiting answer`, options in the right bar, `change the answer`. `groom again with the answers`
  sends all the answers at once.
* Only in the session view, no cards: The full session view lists them with the options in the style
  of planning; nothing is added to the graph.

<details><summary>C</summary>

C: Exactly so, by the same code

</details>

## [done] what stays on the session card of a grooming?
`1798656620` `!question` `session` `ui` `grooming` `dynamic-plan-mode`\
`^1798551116`

1798637889: what stays on the session card in the left bar while a grooming waits for you? (from
^1798551116)

* A short line and the way to the view: `groom · 2 of 3 questions await your answer`; a click on the
  card opens the full view, which has the title, the text, the links, the questions and the buttons
  `groom again`, `accept as is`, `discard`.
* Everything but the questions: The card keeps the title, the text, the links and the buttons; only
  the questions move to the full view.

<details><summary>C</summary>

C: A short line and the way to the view

</details>

## [done] groom again with answers by default, link the task
`1798625557` `grooming` `ui` `skill`\
`<1798551116`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@5f89abd` `@e99307e`

Two improvements to grooming: a clear choice between accepting and regrooming, and links that are
really created.

**Accept or groom again**

- "Accept" and "groom again with answers" are on the same level, side by side.
- The wording is explicit that accepting is not regrooming.
- Grooming again with the answers is the preferred choice by default and is the green button.
- "Accept as is" keeps the answers in the description, but the task is not groomed again.
- When there are no answers to send, because nothing was asked or nothing was answered, "accept as
  is" is the green button.

**Links**

- Grooming also creates the links "blocked by" and "blocks". During the last grooms no links were
  created.
- For obvious cases a new task always finds its tree: grooming links it to the tasks it clearly
  belongs with, so that it does not stand alone.
- Done tasks count as well: grooming may link a new task to a task that is already done, when that
  is its obvious tree.

<details><summary>A · A</summary>

A: Original wording: grooming improvements

   accept and groom again with answers should be on the same level and be explicit, that accepting
   is not regrooming.

   Regrooming with answers should be preferred by default and should be a green button, accept as is
   keeps answers in the description, but not regroomed

   Grooming should also create linlks blocked by and blocks. During last grooms no links were
   created. Please make sure that for obvious cases there is always a tree found for new task.

A: a grooming has `groom again with the answers` and `accept as is` in one row, and proposes links.

   * with an answer or words to send the first is the main button, else the second;
   * the small model now reads the beginning of the text of the eight closest tasks, and goes through each for a
     link. Tried on three real drafts: each got links with their reasons.

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] continue the conversation of an ended session
`1798635384` `session` `ui` `skill`\
`<1798625135` `<1798546033` `<1798650747`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@cae967b`

The owner can continue the conversation in a session that has already ended.

- The owner can do it in both places: on the live page and in the terminal.
- The conversation goes on in the same session, with what was said and done in it before.
- While the owner only talks and no task is created, the session stays ended. It runs again only
  when a new task is to be handled.
- The conversation can lead to new tasks and bugs. Each is created as a draft attached to this
  session, and the owner chooses when it is planned.
- These tasks and bugs are handled later in this same session as well.

<details><summary>A · A</summary>

A: Original wording: possibility to continue conversation in ended session, it can cause creation of
   new tasks, bugs which will be attached to the session and will be handled later in this sesison
   as well

A: the conversation of an ended session goes on, on the page (under its log) and in the terminal.

   * the session stays ended, and what is said is in its log;
   * the agent may do everything, as in a terminal; while it answers no plan starts in that repository;
   * the drafts written in it are attached to the session, and the owner starts their planning.

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] remove the matched control from the filters
`1798638085` `filters` `ui` `wizard` `ilayer`\
`<1798637190` `<1798633627`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@0832181`

Remove the matched filter functionality from the live page. It is not needed any more: the new
interaction levels give the same result.

- Only the matched control in the filters goes.
- Filters and search still focus what they match.

**Split into its own task**

The change of the window that creates a task is not part of this task. It becomes a task of its own
that waits for nothing, with this text:

- Move the title below the description, into the area where the service model helps with the
  filling.
- When the window opens, the description is focused and has the cursor inside, ready to type.

<details><summary>A · A</summary>

A: Original wording: remove matched filter functionality and move title after description in the new
   task modal

   1. remove matched filter functionality. we can achieve the same result with new our interaction
      levels.

   2. move title after description in task creation modal, putting it in the area where service
      model helps filling. when madal is opened the description should be focused and have cursor
      inside ready to type

A: the matched control is gone: a filter only fades what does not match, and the page has one graph.

   The move of the title is 1798650746.

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] the new task window starts with the description
`1798650746` `wizard` `ui`\
`<1798628750`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@3c274a8`

Split from 1798638085.

- Move the title below the description, into the area where the service model helps with the
  filling.
- When the window opens, the description is focused and has the cursor inside, ready to type.

<details><summary>A</summary>

A: the window of a new task opens with the cursor in the description, and its title stands below it.

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] log in to and out of claude from the live page
`1798638996` `ui` `cli` `session`\
`<1797840340`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@be86c57`

The owner wants to do `claude` login and logout in the UI, on the live page.

- **Place:** one fixed place on the page that is always visible, maybe near the tf logo, in a status
  area.
- **State and account:** the status area shows whether `claude` is logged in, and which `claude`
  account is used.
- **Login:** start the login of `claude` from the live page. The page offers only the login with a
  Claude subscription account.
- **Logout:** log `claude` out from the live page. When sessions are running, the page warns the
  owner and asks for confirmation first. After the confirmation tf leaves the running sessions
  alone: the warning only says that they may fail.

<details><summary>A · A</summary>

A: Original wording: possibility to do claude login and logout in the ui

   possibility to do claude login/logout in the ui

A: the live page shows the account of Claude Code, and logs in and out.

   It is a line under the version, and a dot beside the button of the right bar when that is closed. The logout
   asks once more when sessions run. The email is in no log and not in `.tf.db`.

   Note: the real login and logout were not tried, for they log out every agent of the machine; they were tested
   with a fake `claude`.

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] remove the play icon from the plan button
`1798640930` `ui`\
`<1798202515`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@de6adbb`

Remove the play icon from every plan button on the live page: the button of the task view and the
button of a multiselect (`plan 3 of 5 tasks`).

The button was renamed to `plan` in 1798202515, so its label now says what a click does. The icon is
still there and adds nothing to that.

<details><summary>A · A</summary>

A: Original wording: remove the play icon on the plan button everywhere

A: the plan button says `plan`, with no icon.

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] a task reference is a link with a hover card
`1798641091` `ui` `graph`\
`<1798195584` `<1798188590`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@b77fba7` `@e99307e`

Wherever a task is referred to, in any view, it shows only its id. It should be a link instead, and
hovering over the link should show the task card.

A click on the link keeps what it does today.

<details><summary>A · A</summary>

A: Original wording: a task reference in any view shows only its id; it should be a link that shows
   the task card on hover

   referring to a task in ANY view now shows only id. i want it to be link and to shouw task card on
   hover over the link

A: every known id of a task is a link in all views, also in markdown, and the pointer on it shows its card.

   A click focuses the task, as before.

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] a queue of planned tasks for each project
`1798642701` `dynamic-plan-mode` `ui` `session`\
`<1798225695` `<1798204223` `<1798650748` `<1798626267`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@c24d2e2` `@e99307e`

After a task is planned, the owner chooses whether to implement it now or queue it for
implementation.

- The queue is per project.
- Its purpose is to regulate the parallel planning and implementation of tasks in one project.
- It makes the order of implementation transparent.
- The queue holds at most 10 tasks. When it already holds 10, queuing is refused, and the owner can
  only implement now or keep the plan saved.
- Queuing a task reuses the existing "save as plan and implement later" functionality.
- The next queued task starts automatically when the previous implementation ends, in the order the
  tasks were queued.

<details><summary>A · A</summary>

A: Original wording: a per-project queue for implementation of planned tasks, at most 10 long,
   chosen after planning instead of starting at once

   per project queue for implementation:

   after task is planned, choose implement now or queue for implementation. this can regulate the
   parallel planning and implementation of tasks in 1 project. makes implementation order
   transparent. queue size id 10 max when queued for implementaiton reuses 'save as plan and
   implement later functionalit'

A: a project has a queue of at most 10 plans, which start one after the other.

   * `queue` stands beside `start implementation` and on a saved plan; the queue is kept over a restart;
   * it pauses at a failed implementation until that session is continued, restarted or ended;
   * a plan that is outdated when its turn comes goes back to the saved ones, with the reason.

   Note: the next plan starts when the session before it has ended, so its question `End session` still waits
   for the owner. 1798647610 is about that.

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] a failed session can be continued or restarted
`1798626267` `session` `ui` `cli`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@b21c572`

A session that failed must not be in a terminal state. Today a failure is the end of it, and the
owner has no way to go on from there.

Wanted: every failed session, whatever the failure was, gives the owner options for what to do next:

- **continue**: go on with the failed session in its own conversation. It is offered only when that
  conversation can be resumed;
- **restart**: start a new conversation on top of the same work. What the failed session left behind
  is kept: its branch, its worktree and its changes. It is offered for every failed session.

Both options are given in two places:

- on the live page;
- as a `tf` command.

<details><summary>A · A</summary>

A: Original wording: failed session should not be terminal state

   give some options to continue or restart

A: a session whose agent failed keeps its tasks and its approved plan, and is continued or restarted.

   * `continue` goes on in its conversation, `restart` starts a fresh agent with the plan, else plans again;
   * both are on the card and in the cli (`tf session continue|restart <goal>`);
   * the branch and the number of files not committed are kept, and `tf plan show` prints them first.

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] a focus shows every generation, without a limit
`1798644556` `graph` `ilayer` `ui`\
`<1798444410` `<1798447445` `<1798464932` `<1798464256`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@68b4105`

When the focused state of the interaction layer is shown, it clips the data above the Nth
generation.

The owner thinks that data should be kept on the layer, and the limit of N generations should be
removed from the focused state.

Decision from the owner: the flat graph and the layer both show every generation, with no limit.

<details><summary>A · A</summary>

A: Original wording: remove the limit of N generations from the focused state of the interaction
   layer, keeping all its data on the layer

   when we display the ilayer focused state clips data above Nth generations, i thinks we should
   keep it, on the layer and remove this N generation limit

A: a focus shows every generation of its tasks; the limit and its slider are gone.

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] the layers row has `all` and the task counts
`1798645323` `ilayer` `ui` `filters`\
`<1798637190`\
`4990c8fd-332c-47ff-a426-3a3fb37d208c` `@736f944`

Two changes to the row of interaction layers on the live page, which came with 1798637190:

1. The base layer always shows the `all` chip in the layers row. The row is always there, with `all`
   alone when nothing else is open.
2. The chips of the row show counters: how many tasks there are on each level. The `all` chip of the
   base layer has its counter too.

A level can also show tasks that are there only because of their links, so its counter gives both
numbers: the tasks that match, and all the tasks of the level.

The base layer never has filters of its own: every filter opens a level above the base. So its chip
is always `all`.

<details><summary>A · A</summary>

A: Original wording: the base layer always shows the `all` chip in the layers row, and the chips
   show counters of tasks per level

   1. base layer should always show the `all` chip in layers row
   2. chips should show counters, how many tasks on each level

A: the base is always in the list of the levels as `all`, and each level shows its counter.

   `all 509`, a focus `1 of 13` (its own tasks of all it shows), a filter `9` (it draws only its matches).

   Branch `remove-the-play-icon-from-the-plan-button`, merged into `main` and deployed, as the owner chose:
   https://github.com/blitzarx1/tf/compare/remove-the-play-icon-from-the-plan-button?expand=1

</details>

## [done] what happens to the queue when a plan fails?
`1798650748` `!question` `dynamic-plan-mode` `ui` `session`\
`^1798642701`

For 1798642701, the queue: what should happen to the next queued plans of a project when the
implementation that runs fails? A failed agent may leave its branch and uncommitted changes in the
repository. (from ^1798642701)

* The queue pauses (Recommended): Nothing starts until you continue, restart or end the failed
  session. The queue says which session it waits for. No plan starts on top of half-done changes.
* The next one starts: The queue goes on at once. It never stands still, but the next agent may find
  the changes of the failed one in the working tree.

<details><summary>C</summary>

C: The queue pauses (Recommended)

</details>

## [done] what may an agent do in an ended session?
`1798650747` `!question` `session` `ui` `skill`\
`^1798635384`

For 1798635384: when you write to an ended session on the live page, what may the agent that answers
do while the session stays ended? (from ^1798635384)

* Read and create drafts (Recommended): It reads the code and the tasks, answers, and writes new
  tasks and bugs as drafts of this session. It cannot edit files or commit: changes go through a
  plan.
* Everything, as in a terminal: It may also edit files and commit in the auto mode. Small fixes are
  quick, but work happens in an ended session with no task and no plan, and may collide with another
  implementation.

<details><summary>C</summary>

C: Everything, as in a terminal

</details>

## [done] almost monochrome sidebars, colour for links only
`1798642395` `ui` `filters`\
`<1798032174` `<1798539524` `<1797430363` `<1798539523` `<1798550445` `<1798202457`
`<1798637190`\
`d086cfd2-e8cd-4bd2-8a69-94a069c67431` `@bf37158`

The left and the right sidebar of the live page are too colorful now. Make their look more silent:
almost everything in both of them becomes monochrome.

* Links keep the link color.
* Active chips are shown by font weight and a background fill, not by a color of their own.
* Fading sets apart what is less important or not active.
* The colors that carry a meaning, like the type badges (`b`, `q`, `j`) and the states of the tasks,
  become monochrome too. They are told apart by letter, weight and fill.
* The `tf` mark in the header stays gold (`#ffdd33`), as the one gold accent.
* Everything else stays almost monochrome.

<details><summary>A · A · A</summary>

A: Original wording: make the sidebar ui almost monochrome, keeping links in link color and showing
   active chips by weight, background and fading

   make the sidebars ui more silent. now it is too colorful. make it almost monochrome, keeping
   links as link color and using font weight, background filling ffor active chips, and fading. but
   keeping everything almost monochrome

A: The answers of the owner to the questions of the plan, which the live server lost by a restart:
   * weight: add the font Ubuntu Medium, for egui ships Ubuntu Light only;
   * danger: `[warning]`, `[danger]`, failed steps and agents, and error texts keep their color; all
     else is monochrome;
   * the focused session card: a lighter fill and a bright neutral border, no gold; the cards in the
     graph keep the gold;
   * other work: touch nothing while another session has uncommitted work in the same files, wait
     for its commit and branch from it.

   Worked on the branch `quiet-sidebars`, from `main` with the work of 1798641788 merged.

A: Both bars are drawn with a quiet palette of `live/src/theme.rs`: a colour is left only to the
   `tf` mark, the links, a warning, a danger and a failure.

   Other than planned:

   * the light theme has a darker fill in the bars, for the planned one hardly showed;
   * the check of a done task is painted: the browser drew `✔` as a grey emoji;
   * the row of the stages on a card is a little tighter, so that it stays on one line.

   Committed in bf37158 on the branch `quiet-sidebars`. The owner chose: close, commit, push, merge
   into `main` and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/quiet-sidebars?expand=1

</details>

## [done] a closed task shows `implement` as `skipped`
`1798645014` `!bug` `session` `ui`\
`^1798628144`\
`24785777-89b9-4a1d-b7ff-3632f7d99a38` `@74fc087`

A task that a session implemented and closed shows the stage `implement` as `skipped` in its
lifecycle. It should show `done`.

It is seen on 1798641788, 1798637190, 1798641104 and 1798633627.

The stage ends when the agent asks how the session ends, and at that moment the task is still open,
so the stage is kept as not finished. The task is closed only after the owner's answer, and nothing
looks at the stage again.

<details><summary>A</summary>

A: the stage `implement` of a task becomes `done` when its session closes the task, also after the
   stage was over (`track` in `cli/src/live.rs`). A session that stopped half way keeps it unfinished
   when another one closes the task.

   The owner chose: close, commit, push, merge into main and push. Committed in 74fc087, merge
   request: https://github.com/blitzarx1/tf/compare/fix-implement-skipped?expand=1

   Deploy: `tf update`, then `tf live restart`. The tasks that show `skipped` now are right after it.

</details>

## [done] a task shows its lifecycle with session links
`1798641788` `session` `ui`\
`<1798625384` `<1798628144` `<1798625135`\
`24785777-89b9-4a1d-b7ff-3632f7d99a38` `@6c5d506`

The task should display its lifecycle, with a link to the session in which each corresponding stage
was performed.

The task is not limited to one session. It can be groomed in one session, planned in another,
groomed again in a third and implemented in a fourth.

The owner's decided restrictions:

- Only one session works on the task at a time.
- The next stage starts after the previous session has ended.
- When a session stops before its stage is finished, the next session takes the task over as soon as
  the previous one ends.

These restrictions are implemented explicitly, so that a whole class of problems with races and
similar problems is excluded.

<details><summary>A</summary>

A: Original wording: task should display it lifecycle with session links in which the corresponding
   stage was performed

   no need to limit task to 1 session. it can be groomed in 1 session, planned in other, regroomed
   in another, implemented in other...

   think of sane restrictions and lets explicitly implement them if any needed at all, to exlcude
   class of problems with races and other problems

A: a task lists under each of its four stages all the sessions that did it, the newest first, and a
   click focuses one. A session has an id of its own beside its goal, so a task may have several.

   The answers of the owner:

   * when a new session starts: the pick of the agent decides. `fresh` is a new session, `goes on in
     its conversation` is the same one; a plan after a grooming is always a new session, and finalize
     stays with the implementation;
   * a stage that comes again: four stages, each with all its sessions.

   The restrictions follow from one rule, which session has a task (`attached` in `cli/src/live.rs`),
   and are listed in `README.md`: one running session at most, an agent that is gone is taken over, only
   the last session offers the next step, a saved plan starts only while its tasks are its own, and a
   late command of an older agent is refused.

   The owner chose: close, commit, push, merge into main and push, deploy. Committed in 6c5d506,
   merge request: https://github.com/blitzarx1/tf/compare/a-task-goes-through-sessions?expand=1

   Note: 1798626267, 1798635384 and 1798642701 were written for the old sessions; look at them again
   before they are planned.

</details>

## [done] blocks for groomed, planned, implemented sessions
`1798625384` `session` `ui`\
`<1798628144` `<1798625135` `>1798641788`\
`24785777-89b9-4a1d-b7ff-3632f7d99a38` `@6c5d506`

Only a session that completed the step `finalize` ends up in the block `history` of the sessions
bar.

The other sessions that ended stand in the block of the last stage they completed:

- `groomed`
- `planned`
- `implemented`

A session whose tasks went on in a later session goes to `history` too. It has no button for the
next step of the lifecycle there, because it is not the last session that changed the task.

<details><summary>A</summary>

A: Original wording: only session which had finalized step completed end up in history, others end
   up in the corresponding blocks: groomed, planned, implemented

A: the sessions bar has the ended sessions by the last stage they completed, and a block `stopped` for
   one that completed none and has an open task (it replaces `to plan`). The server says the block by
   rule (`block_of` in `cli/src/live.rs`), the page only draws it. The history has no next step.

   The owner's answer to what happens with a session whose tasks went on: it goes to the history,
   without the possibility to advance to the next lifecycle step, as it is not the last session which
   changed the task.

   The owner chose: close, commit, push, merge into main and push, deploy. Committed in 6c5d506,
   merge request: https://github.com/blitzarx1/tf/compare/a-task-goes-through-sessions?expand=1

</details>

## [done] interaction layers as a row of filter chips
`1798637190` `ui` `filters` `graph` `ilayer`\
`<1798633627` `<1798641104` `<1798464256` `<1798641109` `<1798641110` `<1798641111`\
`16304d5f-f062-4948-9c2d-72ba6f7c22f6` `@8dfd461`

The interaction layers of the live page should be visible as an ordered horizontal list. Each item
of the list is one layer, drawn as the chip of the filter that made it.

**What a click does**

- A click without a modifier key on a layer of the current branch opens the layer: it goes to that
  level and deletes all the levels above it.
- A click with ctrl on a layer of the current branch opens the layer too, but by default it splits
  the branch: the owner can start a new path in the hierarchy from that layer, and nothing is
  deleted.
- A click on a chip of another branch only switches to that branch and opens its top level, and
  nothing is deleted. It does the same with ctrl and without it.
- The key is ctrl everywhere, on every system.
- On hover over a layer an info message says what the click will do. It depends on whether the
  modifier key is pressed or not.

**Branches**

- When a new path starts from a lower layer, the layers that were above it stay as a separate branch
  the owner can return to.
- Each branch is a row of chips of its own. A click on a chip in another row switches to that branch
  and always opens its top level, whichever chip of the row was clicked.
- The rows are always ordered by when they were last opened, the most recent first. So the owner can
  see which branch is the last one and would be replaced.
- There can be at most 3 branches. The next branch pushes out the last one: the one that was not
  opened for the longest time.

**Not a part of this task: filters that work as "or"**

Their confirmation is a separate task, and this one waits for it. What it has to cover:

- Filters that work as "or" should have some kind of confirmation: the owner picks the values first,
  then confirms the layer.
- All the values confirmed together are applied on one level, with the same data as the input for
  the filtering.
- Why: if each "or" filter made a level of its own, every next one would work only on the result of
  the one before. The result would get shorter, while it is expected to widen.

<details><summary>A · A</summary>

A: Original wording: interaction layers shown as an ordered horizontal list of filter chips, where a
   click opens a layer, a new path can start, and going to a level deletes all levels above it

   interaction layers should be displayed as ordered horizontal list, each item of which depicts the
   chip of corresponding filter. clicking an any layer in this list opens it. making possibility to
   start new path in the layers hierarchy. there should also be possibilityi to go to the level
   deleting all levels above it

   maybe separate task. filters working as or, should have some kind of confirmation mechanism to
   confirm the layer so they can be applied on 1 level, using the same data as input for filtration,
   in other case the consecutive application of or filters would shorten the result, while it is
   expected to widen

A: The levels are rows of chips over the graph, with at most 3 branches.

   The hint of a click and the click go by the same rule (`Levels::step`). A click on empty space
   and `r` also drop the picks that were not applied.

   Committed on the branch `interaction-levels`. The owner chose to close, commit, push, merge into
   `main` and deploy. Merge request: https://github.com/blitzarx1/tf/pull/new/interaction-levels

   Note: a click with ctrl was tried in Chrome with simulated input only, not by hand on macOS.

</details>

## [done] filters joined by "or" make one level together
`1798641104` `ui` `filters` `ilayer`\
`<1798633627` `<1798641107`\
`16304d5f-f062-4948-9c2d-72ba6f7c22f6` `@90212b9`

Filters that work as "or" should have some kind of confirmation: the owner picks the values first,
then confirms the layer.

- All the values confirmed together are applied on one level, with the same data as the input for
  the filtering.
- Why: if each "or" filter made a level of its own, every next one would work only on the result of
  the one before. The result would get shorter, while it is expected to widen.

<details><summary>A</summary>

A: The picks of the filters are a preview until `apply` or enter makes one level of them.

   A slider of the time still opens its level when it rests. A click on a value of a level makes
   its values picks again.

   Committed on the branch `interaction-levels`. The owner chose to close, commit, push, merge into
   `main` and deploy. Merge request: https://github.com/blitzarx1/tf/pull/new/interaction-levels

</details>

## [done] focus, search and filters stack up as levels
`1798633627` `ui` `graph` `filters`\
`<1798464256` `<1798633314` `<1798641105` `<1798641106` `<1798641108` `<1798641112`\
`16304d5f-f062-4948-9c2d-72ba6f7c22f6` `@53cd8a4`

The live page should know about interaction levels. They work like a stack: the base level shows the
whole set of tasks, and each focus, confirmed search or filter change puts a new level on top that
works only with the data of the level below it.

The focus already works much like this, but it knows nothing about levels. It should be wrapped in
this framework.

**How it works**

- Focusing a set of tasks shows them with their trees, as now, and is a level of its own.
- A search applies only to the data of the current level, not to the whole set of tasks. It becomes
  a new level only when it is confirmed with `enter`; until then the level is not confirmed and is
  in a preview state.
- Every change of the other filters (status, type, tags, time) opens a level too, except switching
  off or loosening a filter that opened a level.
- Switching off or loosening such a filter returns the view to the level below the one that filter
  opened, and the levels above it close.
- The data available for filtering on the next level is always the data of the current level.
- `esc` goes one level down, and pressed repeatedly it reaches the base level. While a search is
  still a preview, `esc` drops the preview and stays on the current level.
- A click on empty space is the shortcut straight to the base level.
- For now there are at most 10 interaction levels. When the owner focuses, searches or filters at
  the 10th level, nothing new opens, and a short message says that the limit is reached.

**Example**

1. The owner focuses some tasks, and they are displayed with their trees.
2. The owner types a search: it looks only in the focused trees, and the result is a preview.
3. The owner presses `enter`: the search is confirmed, and the view goes one level up.
4. `esc` returns to the focused trees, and another `esc` to the base level.

**How it looks**

The levels are visible as layers: each one is an overlay area with visible bounds, and the previous
layers stay shaded beneath it.

<details><summary>A · A</summary>

A: Original wording: search applies only to the focused tasks, with esc going up one interaction
   level and a click on empty space returning to the base level, limited to 10 levels

   interactions levels:

   idea: if something was focused, then u ran a search search should be applied only to the data on
   the current level.

   if u want to get to the lower level eventually reaching base level - u press esc.

   usecase: u focused some set of tasks, they are displayed with their tree, u ran search - it is
   applied only to the selected/focused trees not to the whole tasks set, and it ascened the view on
   1 level up.

   shortcut to get to base level - click on empty space.

   current focus already works like it, it just does not know anything about interactions levels,
   lets wrap it in this framework. lets limiti for now the interaction level by 10. it reminds stack
   datatype

   layers should be visible like overlay areas with visible bounds, leaving shaded on the previous
   layers

A: A focus, a search and a filter each open a level on the tasks of the one below.

   The stack is `live/src/levels.rs`. A level is a recipe, counted again at each update. Older tests
   that expected a focus to replace another one, or to end with a click on a card, follow the new
   rule.

   Committed on the branch `interaction-levels`. The owner chose to close, commit, push, merge into
   `main` and deploy. Merge request: https://github.com/blitzarx1/tf/pull/new/interaction-levels

</details>

## [done] how should 1798637190 be planned?
`1798641112` `!question` `ui` `graph` `filters`\
`^1798633627`

The interaction levels (1798633627) are not implemented, and that task is attached to a session of
its own, so this session may not work it. The or-confirmation this task waits for was not written,
so I proposed it as p1. How should 1798637190 be planned? (from ^1798633627)

* Plan only this task (Recommended): The plan is written against the levels as 1798633627 describes
  them. You save it, and it is implemented after 1798633627 and p1 are done. If the code of the
  levels turns out different, the implementing agent adapts or asks.
* Plan this task and p1: The same, but p1 is planned and implemented here too. Both still wait until
  1798633627 is done in its own session.
* Plan all three together: You end the session of 1798633627 on the page, which frees the task. Then
  this session takes it, and levels, or-confirmation and branches get one design and one
  implementation.

<details><summary>C</summary>

C: Plan all three together

</details>

## [done] when does a new branch of layers get its row?
`1798641111` `!question` `ui` `filters` `graph` `ilayer`\
`^1798637190`

After a click with ctrl on a lower layer in 1798637190, when does the new branch get its row? With 3
branches there, that is also the moment the oldest one is pushed out. (from ^1798637190)

* When its first new level opens (Recommended): The click only shows the lower layer; the layers
  above it stay in the row, dimmed. The next focus, search or filter makes the new row. Looking at a
  lower layer never costs you a branch.
* At once, at the click: A second row with the layers up to the clicked one appears immediately and
  is the current one. The oldest of 3 branches is pushed out even when you open nothing new.

<details><summary>C</summary>

C: When its first new level opens (Recommended)

</details>

## [done] what do esc and empty space do to the layers?
`1798641110` `!question` `ui` `filters` `graph` `ilayer`\
`^1798633627`

In 1798637190, what do esc and a click on empty space do to the layers they leave? 1798633627 says
only that esc goes one level down and empty space goes to the base. (from ^1798633627)

* Both delete the layers they leave (Recommended): The same as a plain click on a lower chip. At the
  base the current row is gone, and the other branches stay in the list. Only ctrl keeps layers.
* Esc deletes, empty space keeps the branch: Esc removes the top layer. A click on empty space shows
  the base and leaves the whole row in the list, so a stray click loses nothing.
* Both keep the layers: Esc and empty space only move down; the layers above stay in the row,
  dimmed, until you delete them with a plain click or push the branch out.

<details><summary>C</summary>

C: Both delete the layers they leave (Recommended)

</details>

## [done] where do the rows of layers stand on the page?
`1798641109` `!question` `ui` `filters` `graph` `ilayer`\
`^1798637190`

Where should the rows of layers of 1798637190 stand on the page? (from ^1798637190)

* Over the top of the graph (Recommended): Up to 3 rows float at the top of the canvas, between the
  two bars, and are there with either bar hidden. They take no space while no layer is open. They
  cover a strip of the graph.
* In the right bar, over the filters: Next to the chips that open the layers. The bar is narrow, so
  a long row wraps, and it is hidden with the bar and while a task shows its details.
* In a strip of its own above the graph: Covers nothing, but the canvas shrinks when the first layer
  opens and moves when a row comes or goes.

<details><summary>C</summary>

C: Over the top of the graph (Recommended)

</details>

## [done] did you press `end` on the card of that session?
`1798641108` `!question` `ui` `graph` `filters`\
`^1798637190`

1798633627 is still attached to its own session, and the live refuses to give it to this one. Did
you press `end` (or `discard`) on the card of that session? (from ^1798637190)

* It is ended now (Recommended): I take 1798633627 into this session, and the three tasks are
  planned and implemented here in order: levels, or-confirmation, list with branches.
* Leave it there: I plan only p1 and 1798637190, against the levels as 1798633627 describes them;
  both wait until it is done in its own session.

<details><summary>C</summary>

C: It is ended now (Recommended)

</details>

## [done] how does the owner confirm the picked values?
`1798641107` `!question` `ui` `filters` `ilayer`\
`^1798633627`

For p1: how does the owner confirm the picked values (chips of a row, days of the time, tags,
projects)? Until then they are a preview on the current level. (from ^1798633627)

* Enter, or a button `apply` (Recommended): The button stands under the filters while something is
  picked and not confirmed, and says how many tasks it finds. Everything picked, over all rows,
  becomes one level. Esc drops the picks.
* Only enter: No new button; the hint of the chips says it. Less on the screen, but a mouse alone
  cannot open a level.
* By itself, after a rest: The picks become a level when nothing changed for about 2 seconds. No
  extra step, but a slow choice of a second value comes too late and has to be reopened.

<details><summary>C</summary>

C: Enter, or a button `apply` (Recommended)

</details>

## [done] what is that in the levels over all the tasks?
`1798641106` `!question` `ui` `graph` `filters`\
`^1798628750`

The page opens with `last 3d` on, which fades older tasks. What is that in the levels of 1798633627,
whose base is the whole set of tasks? (from ^1798628750)

* Only a look of the base (Recommended): The base has every task and `last 3d` fades the older ones,
  as now. The first focus, search or filter works on every task, so a search finds old tasks too.
  Today it finds only those of the last 3 days.
* The page opens on a first level: `last 3d` is the first chip of the list, and searches stay inside
  those days as today. Esc leads to the whole set. The page then opens with a lifted layer over a
  shaded graph.
* Open with no time filter: The base is every task, none faded, and the days are a filter like any
  other.

<details><summary>C</summary>

C: Only a look of the base (Recommended)

</details>

## [done] what does a focus outside the current level do?
`1798641105` `!question` `ui` `graph` `filters`\
`^1798633627`

In 1798633627, what happens when you focus something that is not in the current level, such as a
session card or a task link in a bar? (from ^1798633627)

* A new branch from the base (Recommended): The view goes to the base and the focus opens there as
  level 1. The branch you were on stays in the list. Clicking through several sessions replaces that
  new branch's focus and does not fill the 3 places.
* Back to the base, the levels go: The focus opens as level 1 and the levels of the current branch
  are deleted, as with a click on empty space.
* It joins the current level's stack: The focus opens as the next level with its whole cone, though
  the level below does not have these tasks. This breaks the rule that a level works only with the
  data below it.

<details><summary>C</summary>

C: A new branch from the base (Recommended)

</details>

## [done] session stats show the skills a session used
`1798630464` `session` `skill` `ui`\
`<1798637203` `<1797258750` `<1798637205` `<1798637207`\
`09ac52d0-509a-4cc0-8dbe-71557564e2c6` `@c6bfa35`

The stats of a session should also show its skills:

- stats by skill: for each skill, the tokens, the time and how many times it was used;
- every skill the session used is counted;
- the custom skills, meaning the owner's own skills that refine the shipped ones, are marked in that
  list.

These are the stats of one session only, with no totals over many sessions.

This way the owner sees which skills a session really worked with, and what part each one had in it.

The stats in the session view should also become a collapsible block, because now they take too much
space. The line that collapses and expands the block has a summary of the stats: the total tokens
and the total cost.

The block is collapsed at first. After that it remembers what the owner chose last, collapsed or
expanded, separately for each session.

The other collapsible blocks and the scroll positions are remembered in the same way, everywhere on
the live page.

All of this lives locally, in a cache with some TTL, and it resets when the page is reloaded.

<details><summary>A</summary>

A: Original wording: session stats should show stats by skills and used skills and custom skills

A: the stats are one folded block with a row for each skill, and the page remembers folds and scrolls.

   A row is what was done while that skill was the last one loaded, as Claude Code marks the answers.
   Committed in c6bfa35. The owner chose: close, commit, push, merge into main and push, deploy.

</details>

## [done] one way to show progress for tasks and sessions
`1798628144` `ui` `session`\
`<1798625135` `<1798637208` `<1798637209`\
`09ac52d0-509a-4cc0-8dbe-71557564e2c6` `@fd82dab`

The task view and the session view should show progress in the same way, with one new universal
approach used in both places. It replaces what the two views show about status and phases today.

It shows:

- the lifecycle: the phases the task or the session goes through;
- the steps: the steps of the plan, shown inside the implementation phase;
- the current progress: where the work is now.

A task has one lifecycle, even when several sessions worked on it. For example, one session may
groom the task and another one implement it. In the task view each phase is linked to the session
that did it.

A session has one lifecycle too, even when it worked on several tasks. In the session view the tasks
are linked in the phases where the session worked on them.

<details><summary>A</summary>

A: Original wording: new universal approach for showing progress in task view, in session (show
   lifecycle, steps, current progress)

A: the session view, the task view and the card draw the same stages, with the steps of the plan.

   The steps are the list `## Steps` of the plan, reported with `tf session step`.
   Committed in fd82dab. The owner chose: close, commit, push, merge into main and push, deploy.

</details>

## [done] attach a session to the tasks it grooms
`1798625135` `session` `ui` `skill` `context`\
`<1798629292` `<1798637210` `<1798637211` `<1798637212` `<1798637213`\
`09ac52d0-509a-4cc0-8dbe-71557564e2c6` `@e1023af`

The link between a session and its tasks should work in both directions: a session is attached to a
task the same way a task is attached to a session.

**Attaching**

- When a task or a group of tasks is groomed in a session, the session is attached to all of them.
- A task has one session attached at a time.
- From then on the lifecycle of that session can only be done with these tasks. There should be no
  possibility to work in it on a task that is not attached to it.

**One session for the whole lifecycle**

- Everything from grooming to deploying is done in one session: groom → plan → implement → finalize.
- This also saves context, because it does not have to be duplicated for new sessions.

**Views**

- The task view shows the session attached to the task.
- The session view shows the tasks attached to the session.
- The owner can continue the work with the next step of the lifecycle from both the task view and
  the session view.

**Core values**

- Add context minimization to the core values of the project.

**Not in the scope**

- The mechanism for assigning a task to a new session, or a session to a task. It should be
  explicit, and it is not part of this task.

* Where should the core value of context minimization be written? in the same place where other core
  values are enforced

<details><summary>A</summary>

A: Original wording: session is attached to a task the same way task attached to a session

   When task or group of tasks are groomed in a session, the session is attached to all of them. The
   session lifecycle now can only be done with this tasks. the mechanism for assigning task to a new
   session or session to a task should be explicit and not in the scope of this task

   the task view should have session attached session view should have tasks attached

   there should be possibility to continue work with assigned tasks/sessions.
   groom->plan->implement->finalize

A: one session goes with its tasks from the grooming to the deploy, and only the owner frees them.

   A saved plan starts in its conversation or with a fresh agent. `Small context` is the fourth core value.
   Committed in e1023af. The owner chose: close, commit, push, merge into main and push, deploy.

   Merge request: https://github.com/blitzarx1/tf/compare/attach-a-session-to-its-tasks?expand=1

   Note: open tasks of old sessions are attached to them; `end` on the card frees them.

</details>

## [done] a custom skill is a skill of Claude Code too
`1798637203` `skill` `cli` `docs`\
`<1797258750` `<1797603645` `<1798637204` `<1798637206`\
`09ac52d0-509a-4cc0-8dbe-71557564e2c6` `@3b240e6`

A custom skill of a `.tf` becomes a real skill of Claude Code: creating one creates the other. Its
name there is `tf-<project>-<name>`, where the project is the folder that holds the `.tf`.

So the agent loads it with the Skill tool, as a shipped one, and Claude Code marks the answers made
under it: the stats of a session can count its tokens, its time and its uses.

<details><summary>A</summary>

A: a custom skill is a skill of Claude Code, `.claude/skills/tf-<project>-<name>`; `tf skills new` makes one.

   tf starts its agents and `tf resume` with `--add-dir` for a `.tf` above the repositories.
   Committed in 3b240e6. The owner chose: close, commit, push, merge into main and push, deploy.

   Note: `.tf/skill` is not read any more.

</details>

## [done] does a saved plan go on in its conversation?
`1798637213` `!question` `session` `ui` `skill` `context`\
`^1798546883`

Task 1798625135: when a saved plan starts, or you pick another model for the implementation, does
the agent go on in the conversation that planned it? Today a fresh agent starts there and reads only
the plan. A start with the same model already goes on in the same conversation. Reading a long
planning conversation again (often 100k+ tokens) can cost more than a fresh start, so 'one session'
and 'less context' pull apart here. (from ^1798546883)

* One card, you choose (Recommended): The session, its card, log and tasks are always the same one.
  At the start you pick `go on in its conversation` (its size in tokens is shown) or `fresh agent,
  reads the plan only`.
* Always the same conversation: Groom, plan, implement and finalize share one Claude conversation,
  also after `save as plan` and with another model. Nothing is explained twice, but a long
  conversation is read again.
* One card, always a fresh agent: As today for saved plans and another model: the card is the same,
  the new agent reads only the plan.

<details><summary>C</summary>

C: One card, you choose (Recommended)

</details>

## [done] how do you accept the results of one session?
`1798637212` `!question` `session` `ui` `skill` `context`\
`^1798551116`

Task 1798625135: you pick several tasks and press `groom`. Today each task gets a session of its
own. With one session for all of them, how do you accept the results? (from ^1798551116)

* Each task by itself (Recommended): One session with a result per task. You accept, correct, send
  back or discard each one. A discarded task leaves the session. `plan` comes when none is waiting
  any more.
* All with one click: One session and one `accept` for the whole group. You can still correct each
  text before it.
* Both: Each task has its own `accept`, and the card also has `accept all`.

<details><summary>C</summary>

C: Each task by itself (Recommended)

</details>

## [done] what about new tasks and open blockers of a plan?
`1798637211` `!question` `session` `ui` `skill` `context`\
`^1798546033`

Task 1798625135: 'no work in the session on a task that is not attached to it'. What about tasks
that the plan of the session itself creates, and open blockers it has to do first? In every option a
session no longer takes over tasks or saved plans from outside, which 1798546033 made possible.
(from ^1798546033)

* They join the session (Recommended): A task written by the approved plan and an open blocker named
  in it are attached at the approval, unless another session has them. Any other task is refused by
  the live, with the reason.
* Only the first tasks: The session works only the tasks it started with. What its plan creates is
  written to `tf.md` as free tasks for other sessions, and an open blocker stops the work.

<details><summary>C</summary>

C: They join the session (Recommended)

</details>

## [done] when is a task free again for another session?
`1798637210` `!question` `session` `ui` `skill` `context`\
`^1797603750`

Task 1798625135: when is a task free again for another session? Moving it by hand to another session
is not in the scope. (from ^1797603750)

* When you end or discard it (Recommended): An agent that stops, fails or ends its turn leaves the
  task attached, and `plan` goes on in that session. Your own `end` or `discard` on the card frees
  its open tasks. So does a session that is gone from the history.
* Only when it is done: A task stays with its session until it is `[done]` or `[rip]`. Only a
  session that is gone from the history frees it.
* When the session ends: As today: any end of the session frees its open tasks, also when the agent
  ended it.

<details><summary>C</summary>

C: When you end or discard it (Recommended)

</details>

## [done] where do the steps of an implementation come from?
`1798637209` `!question` `ui` `session`\
`^1797436173`

Task 1798628144: where do the steps inside the implementation phase come from? (from ^1797436173)

* A `## Steps` list in the plan (Recommended): Every plan ends with a numbered list `## Steps`, each
  step with the id of its task. The live reads it by rule, and the agent reports `tf session step
  <goal> <n>` when it starts one. The same for every agent, and it survives a restart. A plan
  without the list shows its tasks as the steps.
* Only the tasks: Each task of the session is one step, with the status the agent reports already.
  Nothing new to report, but a session with one task has one step.
* The todo list of Claude Code: The live reads the agent's own todo list from its transcript. No new
  command, but an agent may keep no list, or change it at any time.

<details><summary>C</summary>

C: A `## Steps` list in the plan (Recommended)

</details>

## [done] how should the progress look in both views?
`1798637208` `!question` `ui` `session`\
`^1798628144`

Task 1798628144: how should the progress look, in the task view and in the session view? (from
^1798628144)

* Vertical list (Recommended): A line per phase, with who did it and how long it took. The steps are
  under `implement`. The card in the left bar shows the short row of the second option.
* Horizontal row: One row of phases, with a bar for the steps and the current step under it. It is
  small, and the links to sessions or tasks are shown on hover and by a click on a phase.

<details><summary>C</summary>

C: Vertical list (Recommended)

</details>

## [done] what should a custom skill show?
`1798637207` `!question` `session` `skill` `ui`\
`^1797258750`

Task 1798630464: Claude Code marks each answer with the skill it was made under, so tokens and time
of a skill are exact for `tf`, `tf-task` and so on. Your custom skills are read as files, and Claude
Code does not mark them: their work counts under `tf-task`. What should a custom skill show? (from
^1797258750)

* Uses and its own size (Recommended): How often it was read and how many tokens its text put in the
  context (an estimate from its length, marked `~`). Its time is a dash. The work stays in the row
  of the shipped skill, so the rows add up to the total.
* Everything after it was read: From the moment it is read, all tokens and time go to it until
  another skill is loaded. It has full numbers, but they say that it was read last, not what it
  caused, and the row of `tf-task` gets too small.
* Only the uses: The count of uses and the mark `custom`, with no tokens and no time.

<details><summary>C</summary>

C: can we promote custom skill to the true claude skill, making creation of custom skill = creation
   of skill for claude, with tf-<proj>-<skill-name>

</details>

## [done] where should the links to your custom skills go?
`1798637206` `!question` `skill` `cli` `docs`\
`^1797258750`

p1, custom skills as Claude Code skills: yes, it is possible, and 1798630464 would then build on it.
Claude Code finds skills in `~/.claude/skills`, or in `.claude/skills` from the current folder up to
the root of the repository. `~/dev/exness` is no repository, so its skills would not be found from
`hmr` and the others. Where should the links to your custom skills go? (from ^1797258750)

* `~/.claude/skills` (Recommended): One link per skill, `tf-exness-glab` and so on, beside the
  shipped ones. Works in every folder. The cost: name and description of all of them (5 today, about
  250 tokens) are in every Claude session on this machine, and one may offer itself in another
  project.
* `.claude/skills` of each repository: Only the sessions of that project see them, so no other
  session pays. tf links the skills of a `.tf` into every registered repository below it, and those
  links are new files in your repositories (kept out of git with `.git/info/exclude`).

<details><summary>C</summary>

C: can we instruct in ~/.claude/skills/<some-tf-core-skill> the paths where to look for custom
   skills? this instructions should be created on tf init. and after that we would be able to keep
   custom skills in `.claude/skills` of each repo, would not we?

</details>

## [done] how should the table show it?
`1798637205` `!question` `session` `skill` `ui`\
`^1797258750`

1798630464: a correction to what I said before. Claude Code marks an answer with the skill that was
loaded last, and drops the mark at some points, for example after a message of yours. In one
finished session 132 of 213 lines had no mark. So a custom skill that is loaded after `tf-task`
takes over the numbers from there on. How should the table show it? (from ^1797258750)

* As Claude Code marks it (Recommended): A row per skill with its marked answers, and a row `no
  skill` for the rest, so the rows add up to the total. Nothing is guessed. The hint of the table
  says that a row means `loaded last`.
* Unmarked goes to the last skill: An answer with no mark counts for the skill that was loaded last.
  There is no big `no skill` row, but the numbers are partly tf's own guess.

<details><summary>C</summary>

C: As Claude Code marks it (Recommended)

</details>

## [done] what should happen for that case?
`1798637204` `!question` `skill` `cli` `docs`\
`^1797258750`

p1: half yes. Keeping custom skills in `.claude/skills` works. Written instructions are not enough
to make them real skills, though: the Skill tool loads only what Claude Code found itself, so a path
named in a tf skill is read as a plain file, with no mark and no stats. That instruction exists
already (rule 11 with `tf skills`, which takes the paths from the index). So my proposal is: a
custom skill lives in `.claude/skills/tf-<project>-<name>/` beside its `.tf`, and `.tf/skill` goes.
In a `.tf` at the root of a repository (`dev/tf`) every session finds it by itself. `~/dev/exness`
is above its repositories, and Claude Code does not look there from `hmr`. What should happen for
that case? (from ^1797258750)

* tf passes the folder (Recommended): Agents of the live and `tf resume` start with `--add-dir
  ~/dev/exness`, which loads its skills as real ones. It also lets that agent read and edit files in
  all of `~/dev/exness`. In a `claude` you start by hand, `tf skills` still names them and the agent
  reads them as files: they work, without tokens and time in the stats.
* Always as plain files: No `--add-dir` and no wider file access. The skills of `~/dev/exness` work
  as today, through `tf skills`, and the stats show only how often they were read.
* Links in `~/.claude/skills`: Only the skills of a `.tf` above repositories get a link there. They
  are real skills in every session, and their descriptions (4 today, about 200 tokens) are in every
  Claude session on this machine.

<details><summary>C</summary>

C: tf passes the folder (Recommended)

</details>

## [done] keep the last 5 unfinished tasks of the window
`1798634001` `wizard` `ui`\
`<1798625804` `<1798551078` `<1798020751` `<1798634575` `<1798634576`\
`bb8263f7-47d9-411a-996a-59fed66e413f` `@268ed25`

When the new task window is closed, the draft of the task should be saved to the cache.

When the new task window is opened again, the owner should be able to select a draft from the last 5
drafts.

<details><summary>A · A</summary>

A: Original wording: save the draft of a new task when its window closes, and select from the last 5
   drafts when it opens

   if the new task window was closed, the draft of the should be saved to cache, and on the next
   call of new task window there should be possible to select from the last 5 drafts.

A: A window `new task` that closes with a text in it is kept, and the next one opens empty and
   offers the last five under `unfinished`.

   * They are in `~/.tf/.tf.db` with their images, in `new_draft` and `new_draft_image`.
   * One goes when its task is created or when five newer ones are there.
   * What was typed before a click on one is kept too.

   Committed in 268ed25 on the branch `filters-focus-the-matched-tasks`.

   The owner chose: close, commit, push, merge into main and push, deploy.
   Pull request:
   https://github.com/blitzarx1/tf/compare/filters-focus-the-matched-tasks?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: a text is kept when the window closes, not while it is typed: a browser tab that is closed
   with the window open loses it.

</details>

## [done] search and filters focus the matched tasks
`1798633314` `filters` `ui` `graph`\
`<1798464256` `<1798448138` `<1798561911` `<1798032174` `<1798034365` `<1798020976` `<1798634577`
`<1798634578` `<1798634579`\
`bb8263f7-47d9-411a-996a-59fed66e413f` `@35be85a`

When search or any other filter is set, the matched tasks become focused, so the tasks the filter
keeps stand out.

The focus follows the filter with a sane debounce, so typing in the search does not refocus the
graph on every key press.

<details><summary>A · A</summary>

A: Original wording: search or any other filters makes matched tasks focused with some sane debounce

A: A filter lifts the tasks it finds into the layer of a focus once it rests for 0.3 seconds, and
   the view flies to them.

   * They are not selected: no agent gets them as picks.
   * With the filters as the page opened, or with none, the view goes back to where it was, unless
     the owner moved it by hand.
   * A focus of a task or a session goes before them; Esc, `r` or a click beside the cards ends the
     layer until the next change.

   The code is in `live/src/app.rs`: `Matches`, `settle` and `lifted`.

   Committed in 35be85a on the branch `filters-focus-the-matched-tasks`.

   The owner chose: close, commit, push, merge into main and push, deploy.
   Pull request:
   https://github.com/blitzarx1/tf/compare/filters-focus-the-matched-tasks?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: the cards of the layer cannot be dragged. The tab `areas` was not tried in a browser.

</details>

## [done] what happens to the matches once a filter rests?
`1798634579` `!question` `filters` `ui` `graph`\
`^1798034365`

For 1798633314: what should happen to the matched tasks once the filter rests? Today a focus is also
a selection: it opens the multiselect in the right bar, lights whole cones whatever the filter says,
and hands the picked tasks to the planning agents. (from ^1798034365)

* Lift them, no selection (Recommended): The matched tasks alone go up into the layer above the
  shaded graph and the view flies to them. Nothing is selected, so agents get no picks and the right
  bar stays free.
* Only fly to them: The view zooms and pans until all matched tasks are on the screen. No layer: the
  cards stay in the graph and the others are faded, as today.
* Full focus, as a session: As a click on a session card: the matched tasks are selected, get the
  golden border and go up with 3 generations of neighbours, also ones the filter leaves out.

<details><summary>C</summary>

C: Lift them, no selection (Recommended)

</details>

## [done] how long does a filter rest before the focus?
`1798634578` `!question` `filters` `ui` `graph`\
`^1798633314`

For 1798633314: how long should the filter rest after the last change before the matched tasks are
focused? The fading stays immediate. (from ^1798633314)

* 300 ms (Recommended): Longer than the gap between two keys of normal typing, and still feels like
  an answer to a click on a chip.
* 500 ms: Calmer for slow typing; a click on a chip visibly waits. The same rest the layout uses
  before it is saved.
* 200 ms: Quickest, but slow typing may start a flight between two keys.

<details><summary>C</summary>

C: 300 ms (Recommended)

</details>

## [done] where does the view go when no filter is left?
`1798634577` `!question` `filters` `ui` `graph`\
`^1798020976`

For 1798633314: where should the view go when the last filter is cleared? (from ^1798020976)

* Back to where it was (Recommended): The view flies back to the zoom and place it had before the
  first filter, unless you moved it by hand meanwhile.
* Stay where it is: The focus ends and the view does not move. You find your earlier place again by
  hand.

<details><summary>C</summary>

C: Back to where it was (Recommended)

</details>

## [done] where are the unfinished tasks kept?
`1798634576` `!question` `wizard` `ui`\
`^1798551078`

For 1798634001: where should the unfinished tasks of the window be kept, and with what? The images
of one task may take up to 30 MB. (from ^1798551078)

* On disk, without images (Recommended): In ~/.tf/.tf.db: project, type, title, description, tags
  and links. They survive a reload and a restart. The window says which images to drop again.
* On disk, with images: The same and the images too, so nothing is dropped again. Five drafts may
  add up to 150 MB to the file of the live.
* Only in the open page: With images and nothing on disk, but a reload of the page or a deploy loses
  all drafts.

<details><summary>C</summary>

C: On disk, with images

</details>

## [done] when does a draft leave the last 5?
`1798634575` `!question` `wizard` `ui`\
`^1798551078`

For 1798634001: when should a draft leave the list of the last 5? (from ^1798551078)

* When created or removed (Recommended): Creating the task from it takes it out, and each draft has
  a × to remove it. Otherwise only a sixth, newer draft pushes the oldest out.
* Only when created: Creating the task takes it out, and there is no ×: an unwanted draft stays
  until newer ones push it out.
* Only when pushed out: The list always keeps the last 5, also the ones you created a task from, so
  you can reuse them as a template.

<details><summary>C</summary>

C: when created or pushed out, no time limit. works like stack with possibility for the user to pick
   any from it

</details>

## [done] a model proposes title, tags and links of a task
`1798628750` `wizard` `ui`\
`<1798626750` `<1798551078` `<1798551116` `<1798629294` `<1798629295`\
`4ef642d5-7681-425e-8cdb-12f7ac9a6372` `@ddf3297`

While the owner types the description in the window `new task`, the service model (Haiku) proposes
the title of the task, its tags and its links.

* The title is filled in as long as the owner has not typed one, so a description alone is enough.
* Tags and links are offered as dashed chips; a click takes one, and nothing else is written.
* The other logic that proposes links in the window is removed, to keep it simple: the selected and
  the newest open tasks are not offered any more. A task is still found by words or id.
* The first guess of tags and links before a planning stays.

<details><summary>A · A</summary>

A: Original wording: service model proposing new task props

   let service model (haiku) propose the title of the task when i type description as well as tags
   and links

   remove any other links proposing logic, just to keep it simple

A: The new hook `propose` (point `typing`) proposes the title, the tags and the links while the
   description is typed.

   * It is asked when the text has 20 characters and rests for 1.5 s, one call at a time.
   * The title is filled in until the owner types one; tags and links are dashed chips to click.
   * A `propose.md` with an empty `on:` switches it off.

   Committed in ddf3297.

   Note: the first wording of the prompt left out clear links. Asking the model to go through every
   close task fixed it (20 of 20 runs). The hook `groom` has the old wording and misses links too,
   which is for `1798625557`.

   Branch `planning-a-draft-grooms-it-first`. The owner chose: close, commit, push, merge into main
   and push, deploy.
   Merge request:
   https://github.com/blitzarx1/tf/compare/planning-a-draft-grooms-it-first?expand=1

   Deploy: `tf update`, then `tf live restart`.

</details>

## [done] planning a draft grooms it first
`1798627621` `session` `grooming` `ui`\
`<1798551116` `<1798555857` `>1798625135`\
`4ef642d5-7681-425e-8cdb-12f7ac9a6372` `@bf68b4b`

When the owner presses `plan` on a draft instead of `groom`, the draft is groomed all the same: by
default, under the hood, as the first item in the lifecycle of the session. The planning goes on
from the groomed task, and the owner accepts both with one approval, the one of the plan.

<details><summary>A · A</summary>

A: Original wording: make sure that is task is draft and we pressed plan insted of grooming,
   grooming is done by default under the hood, as firt item of lifecycle of the session

A: A draft that is planned is groomed by the hook `groom` while its agent starts.

   * The card says `grooming · the draft first`, and the result is drawn in the plan as it is
     written.
   * The agent reads it with `tf plan groomed <goal>`, corrects it and asks what is open. A rework it
     sent first stands.
   * With the hook off, or when the call fails, the agent reworks the draft by itself.

   Tried with the real small model and a stand-in for the agent that plans.

   Committed in bf68b4b.

   Branch `planning-a-draft-grooms-it-first`. The owner chose: close, commit, push, merge into main
   and push, deploy.
   Merge request:
   https://github.com/blitzarx1/tf/compare/planning-a-draft-grooms-it-first?expand=1

   Deploy: `tf update`, then `tf live restart`.

</details>

## [done] the presets of the time filter can be combined
`1798627836` `filters` `ui`\
`<1798446574` `<1798464065` `<1798629293`\
`4ef642d5-7681-425e-8cdb-12f7ac9a6372` `@6c087f5`

The chips of the time filter (`today`, `yesterday`, `last 3d`, `last 7d`, `last 30d`) exclude each
other today: a click on one switches the other off, as with radio buttons. They should work as "or":
several can be on at once, and a task is shown when it is in any of them.

* Every chip is a switch of its own; with none on there is no limit.
* The page still opens with `last 3d` on. To see only `today`, switch `last 3d` off.
* Moving a slider switches the chips off.

<details><summary>A · A</summary>

A: Original wording: time filter should work like or and not like radiobuttons

A: The chips of the time filter are switches of their own, and a task passes when any of them holds
   it.

   * While a chip is on, the interval is counted anew, so `today` is right after midnight.
   * A slider that is moved switches the chips off.

   Committed in 6c087f5.

   Branch `planning-a-draft-grooms-it-first`. The owner chose: close, commit, push, merge into main
   and push, deploy.
   Merge request:
   https://github.com/blitzarx1/tf/compare/planning-a-draft-grooms-it-first?expand=1

   Deploy: `tf update`, then `tf live restart`.

</details>

## [done] which other logic that proposes links should go?
`1798629295` `!question` `wizard` `ui`\
`^1798627846`

For 1798628750: which other logic that proposes links should go? Two places have it: the link input
of the window `new task` (selected tasks and newest open ones before you type), and the `first
guess` of tags and links in the list of `plan` (`tf plan guess`), which you asked for in an earlier
plan. (from ^1798627846)

* Both (Recommended): Only the model proposes links in the window; search by words or id stays for
  linking by hand. The first guess goes too: a draft gets its links from the grooming that `plan`
  now runs, and the planning agent searches for the links of a todo by itself. The recommendation of
  the model for planning stays.
* Only in the window: The offer of selected and newest tasks goes. The first guess before the
  planning stays, so a draft is mapped by two small calls: the guess and the grooming.
* Window, keep selected: The newest open tasks and the first guess go. The tasks you selected on the
  page are still offered first: that is your own choice, not a guess.

<details><summary>C</summary>

C: Only in the window

</details>

## [done] how do the proposals land in the new task window?
`1798629294` `!question` `wizard` `ui`\
`^1798551078`

For 1798628750: how do the proposals of the model land in the window `new task`? A model may answer
differently for the same text, which goes against the value `deterministic`, so what you confirm
yourself is the safer way. (from ^1798551078)

* Offered, click takes (Recommended): After a pause in typing, dashed chips appear under the title,
  the tags and the links. A click takes one. Nothing you typed is changed, and what you did not take
  is not written.
* Filled in at once: The title (while you have not typed one), the tags and the links are filled in
  and follow the description. You take out what is wrong. Fewer clicks, but a wrong link is written
  when you miss it.
* Title filled, rest offered: The title is filled in while you have not typed one, so a description
  alone is enough to create a task. Tags and links are dashed chips that you click.

<details><summary>C</summary>

C: Title filled, rest offered

</details>

## [done] which way should it work?
`1798629293` `!question` `filters` `ui`\
`^1798464065`

For 1798627836: `today` lies inside `last 3d`, `last 7d` and `last 30d`, so with a pure `or` a click
on `today` or `yesterday` changes nothing while `last 3d` is on, and the page opens with it on.
Which way should it work? (from ^1798464065)

* Pure or (Recommended): Every chip is a switch of its own, and the tasks in any of the chosen ones
  are shown. To see only `today`, switch `last 3d` off first. Moving a slider switches the chips
  off.
* Or, open with no chip: The same, but the page opens with no time filter, so the first click on
  `today` narrows at once. This drops the default `last 3d` you asked for earlier.
* Or for days that do not overlap: `today` and `yesterday` combine with each other; a click on a
  `last` chip replaces them, and the other way round. Every click changes something, but the `last`
  chips stay like radio buttons.

<details><summary>C</summary>

C: Pure or (Recommended)

</details>

## [done] should 1798625135 join this plan?
`1798629292` `!question` `session` `ui` `skill` `context`\
`^1798625135`

On the page you have 1798625135 (attach a session to the tasks it grooms) picked, with two tasks
that are done already (1798625804, 1798625841). Should 1798625135 join this plan? It changes the
whole lifecycle of a session: one session from the grooming to the deploy. (from ^1798625135)

* Leave it out (Recommended): This plan stays with the three tasks. 1798625135 gets the link
  `blocked by 1798627621`, as grooming inside the planning session is its first step, and is planned
  by itself next.
* Add it to this plan: I investigate it and plan it as the fourth task, after the other three. The
  plan gets much larger, with more questions for you.

<details><summary>C</summary>

C: Leave it out (Recommended)

</details>

## [done] edit a draft on the page, groom a todo again
`1798627345` `grooming` `ui` `cli`\
`<1798551116` `<1798627845`\
`6384ebc9-ddf0-4de7-8d9f-34446d6b0508` `@4b9c9b4`

What the owner can change about a task on the live page depends on its status:

* `[draft]` and `[backlog]`: the owner can edit the title and the description, and groom the task as
  now;
* `[todo]`: the owner can have it groomed again, with an input that says what needs to be changed or
  improved;
* any other status: neither editing nor grooming is offered.

<details><summary>A · A</summary>

A: Original wording: possibility to edit task title and description while it is draft

   if it is todo there should be possibility to regroom with input what need to be changed/improved

   any other status: no edit/regroom options

A: The details of a draft and of a backlog task have `edit`, the ones of a todo have `regroom`.

   * `edit` saves with the new command `tf edit`, which keeps no note; it is refused when the task
     was changed in `tf.md` meanwhile;
   * `regroom` asks what to change; the accepted task stays a `[todo]` in its place, and its old
     words are in an `A:` note;
   * a task that a session or a saved plan has gets neither button.

   Committed in 4b9c9b4 on the branch `links-edit-and-regroom`.
   The owner chose: close, commit, push, merge into main and push, deploy.

   Merge request: https://github.com/blitzarx1/tf/compare/links-edit-and-regroom?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: tried with a fake model; how well a real one follows the words is not tested. A regrooming
   adds tags and links and cannot remove the ones the task has.

</details>

## [done] link a new task to other tasks in its window
`1798626750` `ui` `wizard`\
`<1798551078` `<1798627846` `<1798627847`\
`6384ebc9-ddf0-4de7-8d9f-34446d6b0508` `@bbc3bae`

The window `new task` of the live page has no way to link the new task to other tasks. The owner
should be able to add the links by hand while the task is created.

* All three kinds of link can be added: blocked by, blocks and caused by.
* A task is found by words or by its id, as in the search of the page.
* Before anything is typed the tasks selected on the page are offered first, then the newest open
  ones. Nothing is linked by itself.

<details><summary>A · A</summary>

A: Original wording: possibility to link tasks manually in new task modal

A: The window `new task` has links: `blocked by`, `blocks` or `caused by`, in any project.

   * a task is found by words or id; with nothing typed the selected tasks come first, then the
     newest open ones of the project;
   * `tf new` writes them and refuses an unknown id or a cycle; the window keeps what was typed.

   Committed in bbc3bae on the branch `links-edit-and-regroom`.
   The owner chose: close, commit, push, merge into main and push, deploy.

   Merge request: https://github.com/blitzarx1/tf/compare/links-edit-and-regroom?expand=1

   Deploy: `tf update`, then `tf live restart`.

</details>

## [done] which links can you add in the window `new task`?
`1798627847` `!question` `ui` `wizard`\
`^1798551078`

Task 1798626750: which links can you add in the window `new task`? You search a task by words or id,
as in the search of the page, and it becomes a chip. (from ^1798551078)

* All three (Recommended): `blocked by`, `blocks` and `caused by`: the same three that a grooming
  adds and `tf new` writes. One input, with a switch for the kind of link.
* Order only: `blocked by` and `blocks`. Where a task came from is left to the grooming and the
  planning.
* Blocked by only: The smallest window: only what must be done first.

<details><summary>C</summary>

C: All three (Recommended)

</details>

## [done] what does the link input offer before you type?
`1798627846` `!question` `ui` `wizard`\
`^1798551078`

Task 1798626750: what does the link input offer before you type anything? (from ^1798551078)

* Selected tasks (Recommended): The tasks selected on the page when the window opens are offered
  first, so you can select in the graph, press ctrl+n and link with one click. Nothing is linked by
  itself.
* Nothing: The input is empty until you type.
* Newest open tasks: The latest open tasks of the project of the new task.

<details><summary>C</summary>

C: selected and newest, selected first

</details>

## [done] what happens to it?
`1798627845` `!question` `grooming` `ui` `cli`\
`^1798551116`

Task 1798627345: you wrote `any other status: no edit/regroom options`. A backlog task has a `groom`
button today. What happens to it? (from ^1798551116)

* Keep `groom` (Recommended): Backlog tasks are groomed as now, with keep, todo or rip at the end.
  They just get no editing and no `regroom`.
* Remove it: Only drafts and todo tasks can be groomed. A backlog task has to be moved to todo
  first, and the code and texts for grooming the backlog go away.

<details><summary>C</summary>

C: i forgot about baclklog... backlog should be treated as draft is.

</details>

## [done] drop images onto the new task window
`1798620611` `wizard` `ui`\
`<1798627226` `<1798551078`\
`ca7bd49c-6b05-4c37-94ae-7bc57e4de0ef` `@562ba13`

The new task modal window should accept images by drag and drop, so that an image can be attached
while the task is being created.

- Dropping an image onto the modal attaches it to the new task.
- This is only for the new task modal, not for existing tasks.

* Where should an attached image be stored? Copied into the project folder next to `tf.md`, with the
  task linking to the file
* Which image formats should be accepted? Common web formats only: PNG, JPEG, GIF, WebP

<details><summary>A · A</summary>

A: Original wording: drag and drop support for attaching images to new task modal window

A: PNG, JPEG, GIF and WebP files dropped on the open window `new task` are attached to the task.

   * they are stored in `.tf/images/` and linked from the description; 10 MB each, 30 MB together;
   * the task view shows them as links: a click opens a new tab, the pointer on one previews it;
   * a grooming that drops the link of an image gets it back.

   Committed in 562ba13 on the branch `new-task-type-and-images`.
   The owner chose: close, commit, push, merge into main and push, deploy.

   Merge request: https://github.com/blitzarx1/tf/compare/new-task-type-and-images?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: tried in Chrome with a simulated drop, not with a drag from Finder. The images are
   committed with `tf.md`, and stay when the task is gone. The model that grooms does not see
   what is in them.

</details>

## [done] grooming considers the task type
`1798625841` `grooming` `format`\
`<1798551116` `<1798211266`\
`ca7bd49c-6b05-4c37-94ae-7bc57e4de0ef` `@afd7809`

Grooming should think about the task type as well, not only the title and the description.

- The type is one of `bug`, `question` or `task`.
- Grooming should check whether the type fits what the task asks for.
- If it does not fit, grooming only proposes the new type. The owner changes it.

<details><summary>A · A</summary>

A: Original wording: grooming: grooming should thinkg of the task type as well and change or propose

A: Grooming reads the type of the task and suggests another one, with a reason, when it fits better.

   * the card shows the types; the suggested one is dashed, only a click of the owner changes it;
   * `accept` without a click keeps the type; before, the type of the model was written;
   * `tf prepare --task` makes a bug or a question a plain task, which was not possible.

   Committed in afd7809 on the branch `new-task-type-and-images`.
   The owner chose: close, commit, push, merge into main and push, deploy.

   Merge request: https://github.com/blitzarx1/tf/compare/new-task-type-and-images?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: tried with a fake model; how good the suggestions of a real one are is not tested.

</details>

## [done] select the type of the task in its window
`1798625804` `ui` `wizard`\
`<1798551078` `<1798211266`\
`ca7bd49c-6b05-4c37-94ae-7bc57e4de0ef` `@00b77cc`

The modal window that creates a new task on the live page should allow the owner to select the type
of the task.

This way the type is set by the owner when the task is written.

* Which types does the modal offer? task, bug, question and job
* Which type is selected when the modal opens? task

<details><summary>A · A</summary>

A: Original wording: new task modal: allow select task type

A: The window `new task` has a type: task (when it opens), bug, question or job.

   * a job is open at once, stands last in the file and is not groomed;
   * `tf new --job` writes a job, for the page and for agents.

   Committed in 00b77cc on the branch `new-task-type-and-images`.
   The owner chose: close, commit, push, merge into main and push, deploy.

   Merge request: https://github.com/blitzarx1/tf/compare/new-task-type-and-images?expand=1

   Deploy: `tf update`, then `tf live restart`.

</details>

## [done] how should the task view on the live page show it?
`1798627226` `!question` `wizard` `ui`\
`^1798620611`

Task 1798620611: the image is stored in `.tf/images/` and the task links to it. How should the task
view on the live page show it? (from ^1798620611)

* Link that opens it (Recommended): The description shows the image's name as a link; a click opens
  it in a new browser tab. Small change: the page needs no image decoders and works for all four
  formats.
* Picture in the text: The image is drawn inside the description, scaled to the panel. Nicer to look
  at, but the page gets decoders for PNG, JPEG, GIF and WebP, so it is larger and slower to build
  and load.
* File path only: The page shows the name and path as plain text. Agents can still open the file;
  you open it yourself from the folder.

<details><summary>C</summary>

C: link to open picture with a preview on hover in popup

</details>

## [done] remove `tf session wait` and the plays it served
`1798621197` `ui` `cli` `skill`\
`<1798620753`\
`6e694153-cc6d-4e24-9752-916314030c44` `@ca0b174`

Every plan starts a new session in the background, so no play goes to a terminal or to a session
that exists. What served it has no use any more:

* the command `tf session wait`, and `GET /play` with the listeners and the queue of plays in the
  server;
* `to=<terminal>` and `to=goal:<id>` of `POST /play`, with the state `waits for the terminal`;
* the rules about it in the skill `tf` (rule 12, `### tf`) and in the README.

A saved plan may still be implemented in a session that exists: that stays.

<details><summary>A</summary>

A: Done in ca0b174. A play always starts a new session in the background, one in each project.

   * `tf session wait`, `GET /play`, the queues of plays and `to=` of `POST /play` are gone, with
     their rules in the skill and the README.
   * A saved plan may still be implemented in a session that exists. The list may now show one that
     is open in a terminal: the click is refused, with the reason.

   Note: a terminal that still runs the old `tf session wait` gets an error after the deploy. An old
   press of `plan` that a terminal took is not read from a transcript any more.

   Note: 1798625135 wants one session for the whole lifecycle. The code that planned tasks in a
   session that exists went with this task: it is in the history before ca0b174 (`hand_to`).

   The owner chose: close, commit, push, merge into `main` and deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/remove-session-wait?expand=1

</details>

## [done] planning always starts a new background session
`1798620753` `session` `ui`\
`<1798453063` `<1798546033` `<1798620480` `<1798621198` `<1798621199`\
`3e70f567-e1b4-4772-b22d-4406486db9a1` `@3cf41bf`

Remove the session choice when planning the task.

By default, planning should start a new background session each time.

* Should the session choice be removed entirely, or kept with a new background session as the
  default? Remove the choice entirely: every plan starts a new background session

<details><summary>A · A</summary>

A: Original wording: session enum choice is not neede when selecting where to plan the task

   remove the session choice for plan the task. by default it should be new background session each
   time

A: Done in 3cf41bf. The list of `plan` has only the models, and a click on one starts a new session
   in the background, one in each project.

   * `plan <n> selected here` is gone from the session cards, as the owner chose.
   * `plan again` of a saved plan starts a new session too.
   * A saved plan may still be implemented in a session that exists.

   Note: `tf session wait` gets no play from the page any more; 1798621197 removes it.

   The owner chose: close, commit, push, merge into `main` and deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/choose-the-grooming-model?expand=1

</details>

## [done] the owner chooses the model of the grooming
`1798620480` `ui` `session`\
`<1798551116` `<1798555856` `<1798551078` `<1798621200` `<1798621201`\
`3e70f567-e1b4-4772-b22d-4406486db9a1` `@6f081cf`

Grooming currently runs on the default service model. The owner should be able to choose the model
for the grooming step themselves.

* Should the chosen grooming model be remembered for later grooming, or picked again each time? Pick
  it again each time the groom button is pressed

<details><summary>A · A</summary>

A: Original wording: grooming step should also be possible to select model

   Right now the grooming is done by default service model. Let user decide the model itself.

A: Done in 6f081cf. A click on `groom` opens the list of the models, and a click on one starts.

   * `default` is the model of the hook `groom` (Haiku). The pick is not kept for the next time.
   * `groom again` and `create and groom` have the same choice; the card names the picked model.
   * A grooming may take 5 minutes, not 2, for the larger models.

   The owner chose: close, commit, push, merge into `main` and deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/choose-the-grooming-model?expand=1

</details>

## [done] how do you pick the model after `groom`?
`1798621201` `!question` `ui` `session`\
`^1798562922`

Task 1798620480: how should you pick the model after a click on `groom`? Today that click starts the
grooming at once with the model of the hook `groom` (Haiku). (from ^1798562922)

* A list opens, a start button in it (Recommended): As `plan` does: the click opens a row of models
  with the default selected, and `start grooming` below starts it. Two clicks with the default,
  three with another model. You see the model before anything runs.
* A list opens, a click on a model starts: The click opens the row of models, and a click on one
  starts the grooming with it. Always two clicks, but it works differently from the row of `plan`,
  where a click only selects.
* `groom` starts at once, a small arrow picks: `groom` keeps starting with the default in one click;
  an arrow beside it opens the models. Fastest for the default, but the choice is less visible.

<details><summary>C</summary>

C: A list opens, a click on a model starts

</details>

## [done] where else is the grooming model selectable?
`1798621200` `!question` `ui` `session`\
`^1798551116`

Task 1798620480: where else should the model of a grooming be selectable, beside the `groom` button?
(from ^1798551116)

* `groom again` on the card (Recommended): A result that is not good enough can be done again with a
  stronger model. The model it ran with stays selected on that card until you pick another.
* `create and groom` in the window of a new task: The window gets the same row of models for the
  grooming it starts. Without this it uses the default model.

<details><summary>C</summary>

C: `groom again` on the card (Recommended), `create and groom` in the window of a new task

</details>

## [done] what happens to it?
`1798621199` `!question` `session` `ui`\
`^1798546882`

Task 1798620753: every plan starts a new background session. A second way to plan in an existing
session is the button `▶ plan <n> selected here` on the session cards, which you asked for earlier.
What happens to it? Choosing a session for the implementation of a saved plan is not planning, and
stays in every case. (from ^1798546882)

* Keep the button on the card (Recommended): Only the list of `▶ plan` loses the terminals and the
  old sessions. The card stays the one deliberate way to go on with a session or a waiting terminal,
  so nothing on the server is lost.
* Remove it too: No plan ever goes to an existing session or to a terminal from the page. Then `tf
  session wait` in terminals has no use any more, and I would propose its removal as a task of its
  own.

<details><summary>C</summary>

C: Remove it too

</details>

## [done] how does the planning start there?
`1798621198` `!question` `session` `ui`\
`^1798555856`

Task 1798620753: without the sessions, the list of `▶ plan` has only the models, with the
recommendation. How does the planning start there? (from ^1798555856)

* A click on a model starts (Recommended): The same as you chose for `groom`: two clicks, and both
  buttons work alike. The recommended model is marked, and the default is the first one.
* Select a model, then a start button: As today: Opus 5.6 is selected, and `new session in the
  background` starts the planning. It works differently from `groom`.

<details><summary>C</summary>

C: A click on a model starts (Recommended)

</details>

## [done] a wizard guides the owner through a new task
`1798551078` `ui`\
`<1798561911` `<1798203764` `<1798551116` `<1797603642` `<1796993935` `<1798618916`
`<1798618917` `<1798618918`\
`78c2abb7-4683-4fbb-8b08-9c3a26343825` `@33e1108`

The owner wants a wizard for creating a task: a guided step-by-step flow that asks for the task's
parts in turn, so a new task does not have to be written by hand.

The owner did not yet say where the wizard runs or which fields it asks for.

* Where does the wizard run? On the live page in the browser
* Which parts of a task does the wizard ask for, and in what order? Title and description only; tags
  and links are set later

<details><summary>A · A</summary>

A: Original wording: wizard for creation a task

A: `ctrl+n`, or the link `new task` over the search, opens one window in the centre of the page.

   * its fields are the project, the title, the description and the tags; the project and the tags
     have autocomplete and chips;
   * the project is filled in: the one whose area takes the most of the screen, else the one of the
     selected task, else the one with the most tasks;
   * `create` has `tf new` write a `[draft]` and the view goes to it, `create and groom` starts its
     grooming too;
   * Esc keeps what was typed for the next time; an error stays in the window;
   * a heading in the description becomes a bold line.

   Tried in a browser on macOS; `create and groom` only with the fake model of the tests.

   Committed in 33e1108 on the branch `new-task-window`.

   The owner chose: close, commit, push, merge into main and push, deploy.
   Pull request: https://github.com/blitzarx1/tf/compare/new-task-window?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: on Windows and Linux most browsers keep ctrl+n for a new window: use the link there.

</details>

## [done] how is it decided whose `tf.md` gets the new task?
`1798618918` `!question` `cli`\
`^1797603642`

For 1798551078: one live page serves all your projects (15 registered `.tf`), and the wizard asks
only for title and description. How is it decided whose `tf.md` gets the new task? (from
^1797603642)

* Preselected, one click to change (Recommended): The project stands as a chip above the title,
  already chosen: the only project of your filter, else the one of the selected task, else the one
  you used last on this page. A click lists the others. It is no step of its own.
* A step of its own: The wizard starts with the choice of the project, then the title, then the
  description. Never a wrong guess, but one step more for every task.
* By the filter only: The project of the filter or of the selected task gets it; with neither the
  wizard asks you to filter by a project first.

<details><summary>C</summary>

C: preselected, defined by the project area occupied most on the user screen in the moment the
   wizard was called

</details>

## [done] what does the last step of the wizard offer?
`1798618917` `!question` `cli`\
`^1798551078`

For 1798551078: what does the last step of the wizard offer? (from ^1798551078)

* create, or create and groom (Recommended): `create` writes a `[draft]` and the view flies to its
  card, where `plan` and `groom` are. A second button, `create and groom`, also starts the grooming,
  which finds the tags and links you left for later.
* create only: It writes a `[draft]` and the view flies to its card. Grooming and planning are
  started from the card.
* create, and the next one: It writes a `[draft]` and the wizard opens again at the title, to type
  several tasks in a row. Esc ends it.

<details><summary>C</summary>

C: create, or create and groom (Recommended)

</details>

## [done] where does the wizard open, and how?
`1798618916` `!question` `cli`\
`^1798561911`

For 1798551078: where does the wizard open, and how? (from ^1798561911)

* Over the right bar, key `n` (Recommended): The same place and look as the search `/`: an overlay
  over the top of the right bar, opened by `n` or by a link `new task` in that bar. The graph stays
  in view.
* Centre of the page, key `n`: A wider dialog in the middle, with more room for a long description.
  It covers a part of the graph while it is open.

<details><summary>C</summary>

C: center of the page, overlay. key - Ctrl+n. the wizard is just one modal window, with inputs for
   title, description, tags with autocomplete and chips, project with autocomplet and chip
   (prefilled)

</details>

## [done] live: one overlay search for tasks and sessions
`1798561911` `ui`\
`<1797432834` `<1798189435` `<1798203607` `<1798565302` `<1798565303`\
`86f46c86-5a56-4ed3-9e98-3798018a6bcc` `@99bfa2e`

The sessions UI and the filters UI each have a search field in the page. Both fields should be
removed. Search moves into two overlay inputs opened from the keyboard.

- `/` opens an overlay search input over the filters. It searches full text by default. Typing `:p`
  switches it to search projects, and `:t` switches it to search tags.
- `ctrl+/` opens an overlay search input over the sessions.

The owner also wants display modes like chips for these searches. How they work is still open (see
below).

* What should 'display modes like chips' mean for the overlay search? i mean the prefix :p or :d
  should be displayhed as chips inside input
* What does `ctrl+/` search in the sessions overlay? The same `:p`, `:t` and full-text modes as `/`

<details><summary>A · A</summary>

A: Original wording: one search field for filters for task and 1 serch field for sessions

   use :p or :t for switching to search tags or project. display modes like chips

   remove search fields from ui from session ui and from filters ui. / - opens overlay input with
   search input which support :p pr :t or bare (full text) ctrl+/ - opens overlay search input over
   sessions

A: `/` opens the search of the tasks over the right bar, `ctrl+/` the one of the sessions over the
   left bar.

   * `:p` and `:t` switch to projects and tags, a chip in the input says which; backspace in the
     empty input goes back to the text;
   * enter keeps a text or takes the closest name, `↑` and `↓` choose another;
   * the bars have a link `search` and the chosen values as chips; `or` / `and` is in the input;
   * Esc closes only the search, and a text that was not kept goes;
   * the sessions are searched by the tags of their tasks too.

   Committed in 99bfa2e on the branch `overlay-search`.

   The owner chose: close, commit, push, merge into main and push, deploy.
   Pull request: https://github.com/blitzarx1/tf/compare/overlay-search?expand=1

   Deploy: `tf update`, then `tf live restart`.

</details>

## [done] where do chosen values show without the overlay?
`1798565303` `!question` `ui`\
`^1798203607`

For 1798561911: the search fields leave both bars. Where do the values you chose (texts, tags,
projects) show once the overlay is closed? (from ^1798203607)

* Chips in the bar (Recommended): The bar shows only the chosen values as chips, a click takes one
  out, and a small link `search` with its key opens the overlay by mouse. With nothing chosen only
  the link is there.
* Chips, no link: The bar shows the chosen values as chips, and the overlay opens from the keyboard
  only.
* Only in the overlay: The bars show nothing of the search. A filter may then be on with no sign of
  it until you open the overlay.

<details><summary>C</summary>

C: Chips in the bar (Recommended)

</details>

## [done] where on the page does the overlay input open?
`1798565302` `!question` `ui`\
`^1798561911`

For 1798561911: where on the page does the overlay input open? (from ^1798561911)

* On top of its bar (Recommended): `/` opens it over the top of the right bar (the filters),
  `ctrl+/` over the top of the left bar (the sessions), so the place says what is searched. When
  that bar is hidden, it opens at the same corner over the graph.
* Top centre of the page: One wide input in the middle, as a command palette, for both keys; its
  hint says whether it searches the tasks or the sessions. It covers a part of the graph while it is
  open.

<details><summary>C</summary>

C: On top of its bar (Recommended)

</details>

## [done] a groom button prepares drafts and backlog tasks
`1798551116` `ui` `session` `cli` `skill`\
`<1798555857` `<1798546877` `<1798548819` `<1798203871` `<1798562920` `<1798562921` `<1798562922`\
`4ab0c6c0-95b8-4874-bd7f-ac47ea560913` `@236b462`

The step before the planning is called grooming everywhere, and the owner can ask for it by itself:
a draft and a task of the backlog get a button `groom` near `plan`. The small service model does it.

* A draft: grooming works out its title, description, tags, links and the recommended model. The
  owner accepts the result explicitly, as they approve a plan, and accepting it turns the draft to
  `[todo]`. A draft may still be planned without it.
* A task of the backlog: grooming brings it up to date. It checks the status of the tasks it is
  blocked by and the ones it unblocks, and whether it still fits the decisions made and the way the
  project went while the task waited. At the acceptance the owner chooses: it stays in the backlog,
  becomes `[todo]`, or is cancelled.
* While the grooming runs, the tags and the links show in the graph in a dashed style as they are
  created. The result lives in memory only until it is accepted, as a plan does.

Grooming is a new state of a session, with session hooks of its own.

<details><summary>A · A · A</summary>

A: Original wording: task grooming

   * draft task - do the pre-plan step: title, description, tags, links, model; move to todo; draft
     task also gets `groom` button, near `plan`, result of groom for draft task, should be
     explicitly accepted by user, like accepting plan. lets rename pre-plan step to groom. and it is
     a new session state, which has it own hooks. accepting result of grooming for draft makes task
     a todo status.
   * backlog task - actualize checking the status of blocked and ublocks tasks and how they
     correspond to the made decisions and project evolution while the task was in backlog. backlog
     task gets `groom` button, near `plan`.

A: Done, committed in 236b462. The owner chose to close, commit, push, merge into `main` and deploy.

   * The button `groom` starts a session for each task; the shipped hook `groom` (`hook/groom.md`, Haiku)
     does the work at the new point `grooming`, and `models` recommends a model at `groomed`.
   * The page shows tags and links dashed while they are written. The owner corrects the result on the
     card and accepts it, sends it back with words, or discards it.
   * `tf prepare` writes it, now for a task of the backlog too: `--to todo|backlog|rip` and `--why`.

   Merge request: https://github.com/blitzarx1/tf/compare/groom-button?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: a result that is not accepted is lost when the live restarts.

A: Follow-up: the open questions of a grooming can be answered on its card.

   * The model offers options with a question when there are clear choices; a click picks one, and the
     owner may always type another answer.
   * `groom again with the answers` has the model work them into the text; `accept` writes them under
     the description.
   * A title or a text that was just typed is no longer lost by `groom again`.

   Committed in 8944e50, pushed, merged into `main` and deployed, as the owner chose.

   Merge request: https://github.com/blitzarx1/tf/compare/groom-button?expand=1

</details>

## [done] who does the grooming when you press `groom`?
`1798562922` `!question` `ui` `session` `cli` `skill`\
`^1798555860`

Task 1798551116: who does the grooming when you press `groom`? Today a small model (Haiku) only
looks at a task when you open the list of `plan`: it has no tools, and guesses tags, links and a
model from what tf hands it. (from ^1798555860)

* An agent, as for a plan (Recommended): The live starts Claude Code in the background, in plan
  mode, with the model you pick. It searches tf.md and the finished work, may ask you questions, and
  ends with a result you accept, or send back with words. Best quality; it costs less than a
  planning, because it does not design the implementation.
* The small service model: One Haiku call with what tf hands it: the task, its links, the tags, the
  closest tasks. Ready in seconds and very cheap. It cannot search or ask, so titles, links and the
  check of a backlog task will be wrong more often, and you correct them yourself.

<details><summary>C</summary>

C: The small service model

</details>

## [done] what may a grooming do to a backlog task?
`1798562921` `!question` `ui` `session` `cli` `skill`\
`^1798551116`

Task 1798551116: what may happen to a backlog task when you accept its grooming? The result is an
updated title, description, tags and links, and a word on whether the task still fits the project.
(from ^1798551116)

* I choose at the acceptance (Recommended): The card offers `keep in backlog`, `move to todo` and
  `rip`, and marks the one the agent recommends with its reason. All of them write the updated text.
* It stays in the backlog: Accepting writes the updated text and nothing else. You move the task or
  cancel it yourself, as today.
* It becomes todo: Accepting works the same as for a draft: the updated task is open work. To leave
  it in the backlog you do not accept, and the update is lost.

<details><summary>C</summary>

C: I choose at the acceptance (Recommended)

</details>

## [done] may a draft be planned without grooming it first?
`1798562920` `!question` `ui` `session` `cli` `skill`\
`^1798555857`

Task 1798551116: may a draft still be planned without grooming it first? Today `plan` on a draft
reworks its title, text, tags and links as the first step of the planning. (from ^1798555857)

* Yes, both buttons (Recommended): A draft has `groom` and `plan`. `plan` goes on doing both in one
  go, with one approval. `groom` is for when you want only the task written well now, and the plan
  later.
* No, groom comes first: A draft has only `groom`; `plan` appears once it is a todo. Every plan
  starts from a task you accepted, for the price of one more step and one more agent for each draft.

<details><summary>C</summary>

C: Yes, both buttons (Recommended)

</details>

## [done] a terminal that takes a play drops the model
`1798561577` `!bug` `ui` `cli`\
`<1798546364` `^1798555856`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@85ed8c2`

The owner picked Fable 5.2 in the list of `plan` and clicked the terminal, which stands first and is
`recommended`. The terminal ran Opus 5.6 and planned with it, and nothing on the page said so.

* The model row belongs to the entries of the background only, and stands with them, under the
  terminals.
* A terminal says which model it runs. One that runs another model than the one picked takes no
  click and says why.
* The live refuses a play that names another model than the one of the terminal it is for.
* The session card names the model that works, for a terminal too.

<details><summary>A</summary>

A: The cause: the live can only set the model of an agent it starts, but the row of models stood
   above the terminals too, and a play to a terminal ignored the pick (`1798555856`).

   The row stands under `in the background` now. A terminal says what it runs, and is grey with the
   reason while another model is picked; a second click takes the pick back. The server answers such
   a play with 409. The session card names the model of a terminal.

   The model is read from the end of the transcript of Claude Code (`transcript::model`), not from
   the database as planned: a terminal that had no session may not be there.

   Checked with the tests and in Chrome, with a stand-in for `claude`; a real agent with a picked
   model was not tried yet.

   Committed in 85ed8c2 on `terminal-model`. The owner chose: close, commit, push, merge into main
   and push, deploy. Merge request: https://github.com/blitzarx1/tf/compare/terminal-model?expand=1

   Note: after `/model` in a terminal the page knows the new model from its next answer on.

</details>

## [done] tf recommends models to plan and to implement
`1798548819` `ui` `cli` `session`\
`<1798555856` `<1798555857` `<1798555858` `<1798546877`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@37c1a8a`

When the owner plans a task on the live page, or starts the implementation of its plan, the page
recommends a model for that step, and the owner takes it or picks another one.

* Before the planning a service model looks at the task, to understand its scope, and recommends the
  model that plans it.
* After the planning it recommends the model that implements the plan.
* The recommendation is an educated one: it says in a few words why.
* The service model is a small one (Haiku today). All service prompts of tf run in one common way,
  and what they use is counted.

<details><summary>A</summary>

A: Original wording: convenient model options for plan and implementation with educated suggestions

   in live when you want to plan anything the default model should be picked as Opus 5.6 for
   planning. But you can have option to pick any other model. Same for implementation, default is
   Opus 5.6, but you can pick any other option. U should get recommendation in live ui what model to
   choose for planning and implementation. The suggestion should be educated, so there should be
   some other model (i know we use haiku in some places), maybe we can think of generatl background
   model mechanism for tracking stats and having a common approach to run service prompts with
   service model, in this case it should do some pre planning analysis, to understand the scope and
   what model to choose, it can be done on the stage when we select links and tags for the task
   being planned, crystalizing the pre plan stage to separarte lifecycle step and proposing hook
   oportunity for it. After the plan user should also get recommendation for which model to choose
   to perform the task. session stats should also include service model usage as separate block.

A: Done in 37c1a8a. The hook `models` (Haiku) recommends a model at `groom` and when the plan is
   ready, with the size of the work and a short reason. It marks a model and never selects one.

   It was tried on five finished tasks: Sonnet 5.6 for the three small and medium ones, Opus 5.6 for
   the two large ones. The answers vary a little from run to run.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/model-options?expand=1

   Note: a `models.md` hook with an empty `on:` switches the recommendation off.

</details>

## [done] pre-planning is a step of its own in a session
`1798555857` `session` `ui` `cli`\
`<1798546877` `<1798555860` `<1798555861`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@489f839`

Before an agent plans a task, a service model looks at it: what the task touches and how big it is.
This step has a name in the life of a session, and the owner's own session hooks may run at it. It
also makes a first guess of the tags and the links, which the planning agent corrects.

<details><summary>A</summary>

A: Done in 489f839. The step is the point `groom` of the session hooks. It runs when the list of
   `plan` is opened, and what it says goes to the session of the play that follows.

   The guess of tags and links is read with `tf plan guess <goal>`, as a hint for the planning
   agent.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/model-options?expand=1

   Note: the name is the one of the draft 1798551116. The button and the states of that draft are
   not part of this task.

</details>

## [done] the owner picks the models to plan and implement
`1798555856` `ui` `cli` `session`\
`<1798204223` `<1797603623` `<1798546033` `<1798555859`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@038799d`

On the live page a plan and an implementation start with a model. The default of both is Opus 5.6,
and the owner may pick any other one before the start.

<details><summary>A</summary>

A: Done in 038799d. The list of `plan` always opens, with a row of models on top; the same row
   stands above `start implementation`. Opus 5.6 is selected; Fable 5.2, Sonnet 5.6 and Haiku 5.5
   can be picked.

   A plan started with another model than the one that made it is saved, and a new agent implements
   it on the same card, with the log and the costs of the planning. A terminal keeps its own model.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/model-options?expand=1

</details>

## [done] session statistics show the service model apart
`1798555858` `ui` `cli` `session`\
`<1798546877` `<1798462187`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@910415e`

The calls of the service model (the session hooks) are counted in the rows of the planning and the
implementation today. They get a separate block in the statistics of the session.

<details><summary>A</summary>

A: Done in 910415e. The statistics have a fourth block, `service`, with its models under it;
   planning and implementation are the agent only.

   Every service prompt goes through `cli/src/service.rs` now. The sums belong to the session and
   move with it.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/model-options?expand=1

   Note: calls made before this version still count in the planning and the implementation of their
   sessions.

</details>

## [done] when does the service model recommend a model?
`1798555861` `!question` `session` `ui` `cli`\
`^1798546877`

For p2: when does the service model look at a task and recommend the model for its planning? (from
^1798546877)

* When you press plan (Recommended): The click opens the list of who plans it, with Opus 5.6
  selected. The service model starts at that moment, and its recommendation with the reason appears
  there some seconds later. You may start without waiting for it. A task you never plan costs
  nothing.
* When a task is written: Every new or changed open task is looked at in the background, so the
  recommendation is there before you click. It costs a small call for each task and each change of
  it, also for tasks you never plan.
* As a step after the start: The click makes the session at once in a new phase `pre-planning`. The
  agent starts only when the service model has answered and you confirmed the model on the session
  card. One more click for every plan.

<details><summary>C</summary>

C: When you press plan (Recommended)

</details>

## [done] what else does the pre-planning give?
`1798555860` `!question` `session` `ui` `cli`\
`^1798203871`

For p2: what does the pre-planning give besides the size of the task and the recommended model?
Today the planning agent chooses the tags and links as its first step, with a search of tf.md. (from
^1798203871)

* Only scope and model (Recommended): The planning agent goes on choosing tags and links. It can
  search tf.md and the code; the service model has no tools and sees only what tf hands it. Your own
  hooks may run at the new point and show anything else.
* Also a first guess of tags and links: The service model also gets the list of tags and the closest
  tasks from the search of tf, and proposes tags and links. The planning agent gets them as a start
  and corrects them. More to build, and a small model guesses wrong more often.

<details><summary>C</summary>

C: Also a first guess of tags and links

</details>

## [done] how does the work go on?
`1798555859` `!question` `ui` `cli` `session`\
`^1798209372`

For p1: you approve a plan and pick another model for the implementation than the one that planned.
A running agent cannot change its model. How does the work go on? With the same model nothing
changes: the same agent goes on. (from ^1798209372)

* A new agent reads the plan (Recommended): The planning agent ends, and a new one with the picked
  model gets the approved plan and the tasks, as a saved plan starts today. It does not know the
  conversation of the planning. It costs least, because no old conversation is read again.
* The same conversation goes on: The agent is stopped and its conversation runs again with the
  picked model. It remembers everything from the planning, but the new model reads all of it once at
  the full price, often 100,000 tokens or more.

<details><summary>C</summary>

C: A new agent reads the plan (Recommended)

</details>

## [done] the header counters stand under the logo
`1798550783` `ui`\
`<1798550445` `<1798546861` `<1798550784`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@a622be2`

The owner: "move counters next to tf logo verticall and right under - horizontally".

The counters of the sessions leave the right edge of the bar and stand in one horizontal row right
under the `tf` logo, above the row of the theme and the version.

<details><summary>A</summary>

A: Done in a622be2. The counters stand in one row right under the logo, above the theme and the
   version; one hover over the row says what all three count.

   The README also names the sun or moon symbol now, where it still spoke of a button.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/counters-under-logo?expand=1

</details>

## [done] what stands horizontally right under the logo?
`1798550784` `!question` `ui`\
`^1798550445`

For p1: you wrote "counters next to tf logo vertical and right under - horizontally". What stands
horizontally right under the logo? (from ^1798550445)

* The theme and version row (Recommended): The counters stand one above the other just right of the
  logo. Under both, the row of theme symbol, version, time and update link stays horizontal, as now.
* The counters themselves: The counters leave the side of the logo and stand in one horizontal row
  right under it, above the row of the theme and the version.
* Depends on the state of the bar: The counters stand vertically beside the logo in a wide bar, and
  in one horizontal row right under it in a narrow bar.

<details><summary>C</summary>

C: The counters themselves

</details>

## [done] a quieter header of the page
`1798550445` `ui`\
`<1798546861` `<1798542625` `<1798202457`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@a0b5f8e`

The owner does not like how the header of the right bar looks, and wants it reworked:

* the switch of the theme has no word, only a symbol, neutral and with no colour. It stands right
  under the `tf` logo;
* `check for updates` and the update are links, as `matched` is, and no drawn buttons;
* the counters of the sessions move to the right, where the switch of the theme was, one above the
  other, on one line with the logo. The hover says what they count.

<details><summary>A</summary>

A: Done in a0b5f8e. A grey sun or moon under the logo switches the theme; `check for updates`,
   `update to ...` and `restart now` are links; the counters stand one above the other at the right
   edge, on the line of the logo, and one hover says what all three count.

   The symbols are painted, because the ones of the font have colours. `restart now` keeps its
   `danger` badge.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/quiet-header?expand=1

</details>

## [done] version time, card title first, `finalizing`
`1798549208` `session` `ui` `cli`\
`<1798542625` `<1798545992` `<1798195587` `<1798549655`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@f45e882`

1. The time of the version stands near its hash on the live page, so that the owner sees how long
   ago the last update was made.
2. The first row of a session card is the title of the session, not `session running` or `session
   ended`: the round indicator is enough to understand the state.
3. While a session does what the owner chose as its end, it says `finalizing` and not
   `implementing`.

<details><summary>A</summary>

A: Original wording: cosmetics

   1. add the version timestamp near the version hash in live, so user can relate on timescale how
      long ago the last update was made
   2. first row if session should not have session running, session end etc. there should be session
      title. the round indicator is enough to understand session state
   3. when session is in the process of performing the last session ending option it should change
      `implementing` indicator to finalizing or something similar

A: Done in f45e882.

   * The time of the commit and its age stand near the hash of the version.
   * The first row of a session is its indicator, its title and its age; the hover of the indicator
     names the state. With no title yet the title of the goal stands there.
   * `finalizing` starts with an option of the question how the session ends, on the page or in the
     terminal, and outlives a restart of the live. Words of the owner's own do not start it, and new
     work takes it back.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/busy-terminals-and-session-counters?expand=1

   Note: an age of two days or more is in days now, everywhere on the page.

</details>

## [done] the header counts the sessions by phase
`1798546861` `session` `ui`\
`<1797437626` `<1798545992` `<1798549656`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@cce5e32` `@f45e882`

A small status area at the top right, next to the `tf` logo, shows how many sessions are planning,
planned and implementing right now, each with an indicator in its own colour.

<details><summary>A</summary>

A: Original wording: at the top righ area (next to tf logo) add info on amount of sessions planning,
   sessions planned and sessions implementing right now, like a smal status area, with green, blue
   nad cyan indicators

A: Done in cce5e32. Three dots with a number stand beside the logo: planning (blue), planned (pink),
   implementing (magenta). They count every project, whatever the filters say; a zero is faded. In a
   narrow bar they have a row of their own (f45e882).

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/busy-terminals-and-session-counters?expand=1

</details>

## [done] a busy terminal session is faded in `plan`
`1798546364` `session` `ui` `cli`\
`<1798453063` `<1798546033`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@940003c`

When an agent session in a terminal plans or implements, and tasks are chosen on the page to be
planned, that session must not be available for selection.

It stays in the list of the sessions, but faded, and the list says that it is busy.

<details><summary>A</summary>

A: Original wording: when agent terminal session is planning, implementing, and we chosed som tasks
   for planning in ui, the busy session should not be available for selection

   It must be shown in the list of available session, but should be faded and said that the session
   is busy.

A: Done in 940003c. In the list of `plan` a terminal whose session runs is faded, says `busy` with
   what it does, and takes no click; the server refuses it too. The free ones stand first, and with
   none a new session in the background is the recommended one.

   The owner chose: close, commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/busy-terminals-and-session-counters?expand=1

   Note: tasks can no longer be queued to a terminal that works. Tried with stand-in terminals, not
   with a real Claude.

</details>

## [done] which colours should the counters have?
`1798549656` `!question` `session` `ui`\
`^1798546861`

Task 1798546861: you wrote green, blue and cyan. The page already has a colour for each of these
states: planning is blue, a saved plan is pink, implementing is magenta. Which colours should the
counters have? (from ^1798546861)

* The colours the page already has (Recommended): Blue, pink and magenta. A counter then has the
  same colour as the cards and the status chips it counts.
* Green, blue, cyan in the counters only: Planning green, planned blue, implementing cyan. Blue
  would then mean planned in the header and planning on a card.
* Green, blue, cyan everywhere: The counters, cards, chips and modes all change to these colours.
  Green is also `done`, `plan ready` and the running dot, so these would look alike.

<details><summary>C</summary>

C: The colours the page already has (Recommended)

</details>

## [done] which time should stand near the version hash?
`1798549655` `!question` `session` `ui` `cli`\
`^1798542625`

Task 1798549208: which time should stand near the version hash? (from ^1798542625)

* When tf was updated on this machine (Recommended): The time the installed version was built here,
  which is your last update, like `2h ago`. The hover shows the full UTC time and also the time of
  the commit.
* When the version was committed: The time of the commit behind the hash. It is the same on every
  machine, but says how old the version is, not when you updated.

<details><summary>C</summary>

C: When the version was committed

</details>

## [done] a session started from a play has an empty log
`1798547487` `ui` `cli`\
`<1798195586` `<1798547488` `<1798547489`\
`9ac8fe99-5aaa-44f7-8172-8f1328eddc1e` `@60d2979`

The log of a session starts at the next typed message of the owner, and a play is none.

<details><summary>A</summary>

A: A play that ends a `tf session wait` is a word of the owner in the log now, so the session it
   starts has its own log, tokens and time. The play is its first entry.

   It is recognized by the exact output of `tf session wait` (`session::played`), so every other
   notification stays out of the log. Checked with the real transcript on a separate server.

   Committed in 60d2979 on the branch `log-of-a-played-session`. The owner chose: close, commit,
   push, merge into `main` and push, deploy, repair the old logs.

   Pull request: `https://github.com/blitzarx1/tf/compare/log-of-a-played-session?expand=1`

   Deploy: `tf update`, `tf live restart`, then the stored log of the conversation `0f54596d` is
   deleted once by hand, and the live reads it again.

</details>

## [done] plan new tasks in an existing or ended session
`1798546033` `session` `ui` `cli` `skill`\
`<1798545992` `<1797603623` `<1797437626` `<1798453990` `<1798453063` `<1798546878` `<1798546882`
`<1798546883`\
`6085d6c0-c37f-4228-8273-a67ffd00413b` `@f0e50ed`

Allow to plan and to implement tasks in a session that exists already, also in one that has ended,
and not only in a new one. The same session runs again: its card goes from `history` to `running`,
with the same log and the old tasks, and its agent resumes the same Claude conversation.

The owner chooses the session:

* in the list of `▶ plan`;
* in the same list at `start implementation` of a saved plan;
* on the card of the session in the left bar, for the tasks selected in the graph.

The page shows the size of the conversation before the choice. A session whose background agent
works is not offered, and the page says why.

<details><summary>A</summary>

A: Original wording: allow to plan, implement tasks in existing, ended sessions

A: Done in f0e50ed. An ended session runs again on its card, with one log and the same
   conversation. It is chosen in the list of `plan`, at the start of a saved plan, or on its card;
   a session that takes no tasks says why.

   The owner chose: close, commit, push, merge into `main` and deploy.

   https://github.com/blitzarx1/tf/compare/session-hooks-titles-and-reuse?expand=1

   Note: that a session goes on with its unmerged branch is a rule of `base.md`, not tried with a
   real agent.

</details>

## [done] a session has a title and a summary
`1798545992` `session` `ui` `cli`\
`<1797436173` `<1798546877` `<1798546879` `<1798546880` `<1798546881`\
`6085d6c0-c37f-4228-8273-a67ffd00413b` `@40a2546`

A session has a title and a summary of its own, which always say what the session is about now. They
are updated while the session is active, at the points where they are worth rethinking:

* the start of the planning;
* the end of the planning;
* the end of the implementation.

The session hook `title` writes them, with Haiku. The page shows them on the card and in the view of
the session, and the search of the sessions finds them.

<details><summary>A</summary>

A: Original wording: session title, summary; while session is active it should constantly update it
   title, summary. good points for rethinking title, summary - planning start, planning end,
   implementation end

A: Done in 40a2546. The hook `title` writes the title and the summary; an answer that is not the
   expected JSON keeps the old words.

   The owner chose: close, commit, push, merge into `main` and deploy.

   https://github.com/blitzarx1/tf/compare/session-hooks-titles-and-reuse?expand=1

</details>

## [done] session hooks: agent calls at points of a session
`1798546877` `session` `ui` `cli`\
`<1798191989` `<1798195586`\
`6085d6c0-c37f-4228-8273-a67ffd00413b` `@319a0bd`

At fixed points of a session the live runs a small agent call by itself, a session hook. The points
are the start of the planning, the plan that is ready, and the end of the implementation.

* A hook is a markdown file `.tf/hook/<name>.md`: its frontmatter has the points and the model, and
  the text below it is the prompt.
* tf ships the hook `title` inside the cli. The owner may add hooks in any `.tf`. The nearest file
  wins, and one named like a shipped hook replaces it.
* The call gets the tasks and the log of the session. It has no tools and changes no file.
* `tf session hooks` lists the hooks that apply in a folder.

<details><summary>A</summary>

A: Done in 319a0bd. The live runs a hook once at each point it is on for, in the background; its
   last answer is in the view of the session, folded, and its tokens count in the statistics.

   The owner chose: close, commit, push, merge into `main` and deploy.

   https://github.com/blitzarx1/tf/compare/session-hooks-titles-and-reuse?expand=1

   Note: a plan that is dropped, or a session that ends with no implementation, fires no
   `implemented`.

</details>

## [done] where should I fix the empty log?
`1798547489` `!question` `ui` `cli`\
`^1798547487`

p1: another agent is implementing 1798545992 in dev/tf right now, on its branch
`session-hooks-titles-and-reuse`. Where should I fix the empty log? (from ^p1)

* In a separate clone, now (Recommended): A clone in ~/.tf/.worktrees with its own branch from main.
  The other agent is not disturbed. It changes how logs are cut too, so its branch may need a small
  merge later.
* In dev/tf, after the other session ends: No second copy and no merge, but the fix waits until that
  work is finished.
* Give it to the other session: I only write the bug to tf.md with the cause and the fix. The agent
  of 1798545992 or a later play works it.

<details><summary>C</summary>

C: In dev/tf, after the other session ends

</details>

## [done] should I repair them once, by hand?
`1798547488` `!question` `ui` `cli`\
`^1798195586`

p1: three sessions in your history already have an empty log for this reason (1798542625,
1798534201, 1798540564). Their text is not lost: it is shown under the session before them. Should I
repair them once, by hand? (from ^1798195586)

* Yes, once after the deploy (Recommended): With the live stopped for the deploy, I back up
  ~/.tf/.tf.db and delete the stored log of this one conversation. The live then reads it again from
  the transcript and cuts it correctly. No repair code goes into tf.
* No, only new sessions: The old cards stay without a log.

<details><summary>C</summary>

C: Yes, once after the deploy (Recommended)

</details>

## [done] the page shows the version of tf and updates it
`1798542625` `ui` `cli` `install`\
`<1797413707` `<1797347620` `<1798546286` `<1798546287`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@3485df7`

The header of the page shows which version of tf runs. Next to it is the button `check for updates`;
only a click on it asks the repository which version `main` has. When that one differs, a button
updates tf to it.

A stable version is one with a semver tag; every other one is a dev version, and the page says which
it is.

<details><summary>A</summary>

A: Original wording: show current version somewhere in live ui footer or header. and the button
   update to the lates when the current version differs from the version in main. stable version is
   version with semver tag, others are dev versions

A: The row under the logo shows the version of tf: green for a stable one (three numbers in a semver
   tag), grey for a dev one. `check for updates` asks the repository, on this click only. When
   `main` has another version, `update to ...` runs `tf update` and restarts the live.

   * The restart waits while an agent plans, or works in the background; `restart now` does not.
   * An open page loads itself again when the server has another version, not while a text field
     has the focus.
   * A failed update leaves the old server running and says why; the output is in
     `~/.tf/.update.log`.

   Checked in Chrome with a real update from a test repository. `restart now`, a failed update and
   a stable version are covered by tests only.

   Committed in 3485df7 on the branch `version-on-the-page`. The owner chose: close, commit, push,
   merge into main and push, deploy now. Merge request:
   https://github.com/blitzarx1/tf/compare/version-on-the-page?expand=1

   Deploy: `tf update`, then `tf live restart`, then reload the open page by hand for the last
   time.

</details>

## [done] what happens to an ended session with new tasks?
`1798546883` `!question` `session` `ui` `cli` `skill`\
`^1798469387`

Task 1798546033: what should happen to an ended session when you send new tasks to it? Its agent
resumes the same Claude conversation, so it knows everything said there. That is new: today the
skill forbids resuming an old session for its context, because reading a long conversation again
costs many tokens. (from ^1798469387)

* The same session runs again (Recommended): Its card moves from `history` to `running`, with the
  same log and cost, the old tasks and the new ones. The title and the summary are updated. The page
  shows the size of the conversation before you choose it.
* A new card on the old conversation: The old card stays in `history` as it was. A new session
  starts beside it, with the new tasks only, and its agent remembers the old conversation.
* A new conversation with a digest: No old conversation is loaded. A fresh agent gets the title, the
  summary and the tasks of the old session. The cheapest, but the agent does not remember the
  details.

<details><summary>C</summary>

C: The same session runs again (Recommended)

</details>

## [done] where do you choose the session for the tasks?
`1798546882` `!question` `session` `ui` `cli` `skill`\
`^1798453063`

Task 1798546033: where do you choose the session for the tasks? (from ^1798453063)

* In the list of `▶ plan`, and for a saved plan (Recommended): The list has the open terminals, then
  the ended sessions of the project by title, then `new session in the background`. `start
  implementation` of a saved plan gets the same list.
* Only in the list of `▶ plan`: A saved plan still always starts with a fresh agent, as today: its
  text is written to be enough by itself.
* On the card of the session: You pick the tasks in the graph, then press `plan here` on the card of
  an ended session in the left bar. The list of `▶ plan` stays as it is.

<details><summary>C</summary>

C: in the list of plan, and for saved plans, and also when task selected or multiselected in the
   session card on the left there is option to plan selected tasks in this session

</details>

## [done] how is the session title surely updated?
`1798546881` `!question` `session` `ui` `cli`\
`^1797436173`

Task 1798545992: how do we make sure that the agent really updates the title and the summary at the
three points (planning starts, planning ends, implementation ends)? (from ^1797436173)

* The live checks it (Recommended): The agent writes them with a `tf session` command. When it ends
  the plan or asks how the session ends without having done it in that phase, tf sends it back once
  to do it. Between these points the skill asks for an update when the work changes direction.
* Only a rule in the skill: Simpler, nothing is ever sent back. But an agent may forget it, and then
  the card shows an old title.

<details><summary>C</summary>

C: lets think of session hooks functionality and implement this hooks with predefined agents calls
   to summrize and title

</details>

## [done] who may define such hooks?
`1798546880` `!question` `session` `ui` `cli`\
`^1797436173`

Task 1798545992, session hooks: tf runs a predefined agent call by itself when the planning starts,
when the plan is ready and when the implementation is finished. The call reads the log of the
session and gives the title and the summary. Who may define such hooks? (from ^1797436173)

* tf ships one, you may add your own (Recommended): A hook is a markdown file in
  `.tf/hook/<name>.md`: at its top the points it runs at and the model, below it the prompt. tf
  ships `title`. A file of yours with the same name replaces it, found as custom skills are. Serves
  the value Approachable.
* Only the built-in one: The points and the title call are inside the cli, with no files to edit.
  Less to build. Your own hooks may come later as another task.
* Your own, and shell commands too: As the first option, and a hook may also be a command instead of
  a prompt, for example a notification. The most flexible, and more to build and to test.

<details><summary>C</summary>

C: tf ships one, you may add your own (Recommended)

</details>

## [done] which model writes the title and the summary?
`1798546879` `!question` `session` `ui` `cli`\
`^1797436173`

Task 1798545992: which model writes the title and the summary? Each call sends the words of the
session (yours, the agent's, the answers, the plan, at most about 30,000 characters) to Claude, as
the session itself does already. (from ^1797436173)

* Haiku (Recommended): The smallest and cheapest one, made for short tasks like this. Three calls
  for a usual session.
* Sonnet: Better words for long or tangled sessions, at a higher price for each call.
* The model of the session: The same model that does the work. The most expensive for a title.

<details><summary>C</summary>

C: Haiku (Recommended)

</details>

## [done] what should the page do with it?
`1798546878` `!question` `session` `ui` `cli` `skill`\
`^1797603623`

Task 1798546033: a session whose background agent is working right now cannot take new tasks: the
process gets no new prompt until it ends. What should the page do with it? Terminals that listen
take tasks while they work already. (from ^1797603623)

* Queue the tasks until it is finished (Recommended): The tasks join the session at once, marked as
  waiting. When the agent ends its work, the live resumes the same conversation with them, in plan
  mode.
* Do not offer it: The session is in the list, grey, with the reason. You send the tasks when it has
  finished. Simpler to build.

<details><summary>C</summary>

C: Do not offer it

</details>

## [done] when may it ask?
`1798546287` `!question` `ui` `cli` `install`\
`^1797413707`

Task 1798542625: to know the version in `main`, the live server has to ask GitHub (`git ls-remote`:
public repository, about a second, nothing about your tasks is sent). This touches your core value
Local. When may it ask? (from ^1797413707)

* When the page opens, then once an hour while it is open (Recommended): The button appears by
  itself. With no page open nothing is asked. Offline, the page shows only the version it runs.
* Only when I click the version: The strictest reading of Local: no request without you. The button
  appears only after your click finds a newer version.
* Once, when the page opens: One request for each time the page is loaded. A page that stays open
  for days does not notice a new version.

<details><summary>C</summary>

C: only when click, `check for updates` (button near version)

</details>

## [done] what does the button do while an agent plans?
`1798546286` `!question` `ui` `cli` `install`\
`^1797603642`

Task 1798542625: the update builds tf (under a minute on this machine last time) and then has to
restart the live server. A restart loses the plans that background agents are making. What should
the button do while such an agent is planning? (from ^1797603642)

* Install, and restart when no agent plans (Recommended): The page says `installed, restarts when
  the plans are done`, restarts by itself then, and offers `restart now` marked as danger.
* Refuse until the plans are done: The button is grey and says which session it waits for. Nothing
  is built before that.
* Warn, then update and restart at once: A second click confirms it. The plans being made are lost,
  and their agents show as failed.

<details><summary>C</summary>

C: Install, and restart when no agent plans (Recommended)

</details>

## [done] a session ends after all that the owner chose
`1798542937` `!bug` `skill`\
`<1798540236` `^1798540236`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@45c66fb`

The owner's words: "session should end when ending option is finished. on last session the session
ended, but it ending task was still in progress (updating clie and restarting)"

Root cause: rules 5 and 8 of `tf-followup` put the deploy after `tf session end`, because the deploy
restarts the server. Running sessions are stored in `.tf.db` and are there after a restart, so the
end can come last.

<details><summary>A</summary>

A: `tf session end` is the last action, after the pushes and the deploy (`tf-followup`, rules 5 and
   8; `## deploy` in `AGENTS.md`). A running session is there again after the restart; a test holds
   that.

   Committed in 45c66fb on the branch `page-and-terminal-in-step`. The owner chose: close,
   commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/page-and-terminal-in-step?expand=1

   Deploy: `tf update`, then `tf live restart`, then reload the open page once.

   Note: agent sessions that already run keep the old text of the skills.

</details>

## [done] an agent with another first task has two sessions
`1798542938` `!bug` `ui` `cli`\
`<1797843336` `^1797843336`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@624beae`

The owner's words: "then i refreshed the page and there was one more session but without questions,
but both session were handling the same tasks."

Root cause: the server replaces a running session only when the goal is the same or the live started
the agent. An agent of a terminal that starts again with the same tasks in another order gets a
second session, and the first one stays running.

<details><summary>A</summary>

A: An agent has one running session. When it starts again with one of its tasks, in any order, the
   new session takes the place of the old one, with its questions and its plan. With other tasks
   only, the old one ends. A play its terminal has not taken yet stays.

   Committed in 624beae on the branch `page-and-terminal-in-step`. The owner chose: close,
   commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/page-and-terminal-in-step?expand=1

   Deploy: `tf update`, then `tf live restart`, then reload the open page once.

</details>

## [done] the page stops following the server without a sign
`1798542939` `!bug` `ui` `cli` `dynamic-plan-mode`\
`<1798191989` `^1797368579`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@624beae`

The owner's words: "after i answered question in terminal the ui desynced: terminal asked 1 more
question and ui was seill showing the old questions as ununswered. [...] i expect independently from
where i answer terminal and ui states are synced."

Root cause: the server had the answers, but the stream of updates of the page was closed and the
page did not notice. It never opens a closed stream again, a new stream does not say what was
missed, and a failed load is not repeated. With no page connected the server sends the next
questions to the terminal.

<details><summary>A</summary>

A: The page notices a lost or silent stream, opens it again and loads what it missed. Meanwhile it
   says `connection lost, reconnecting`.

   * A stream sends `graph` at its start and `beat` every 5 seconds; the page opens a new one after
     15 silent seconds, or when the old one is closed.
   * The graph is loaded once at a time, and a load that fails is tried again.

   Checked in Chrome with the stream cut, silent and dropped for a moment. Why Firefox lost it is
   not known, and it was not tried there. A question that is open in the terminal is answered there
   only.

   Committed in 624beae on the branch `page-and-terminal-in-step`. The owner chose: close,
   commit, push, merge into main and push, deploy. Merge request:
   https://github.com/blitzarx1/tf/compare/page-and-terminal-in-step?expand=1

   Deploy: `tf update`, then `tf live restart`, then reload the open page once.

</details>

## [done] a cancelled task has a struck title on its card
`1798540564` `ui`\
`<1798539523`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@127a416`

A cancelled task (`[rip]`) has a strikethrough in the card of a session. Its card in the explorer
has only the grey colour. The title is struck through there too, so that a cancelled task looks the
same in both places.

<details><summary>A · A</summary>

A: Original wording: rip task should have strikethrogh in its card view in explorer

A: The title of a cancelled task is struck through on its card in the explorer, as in the card of a
   session.

   Committed in 127a416 on the branch `one-look-for-a-task`. The owner chose: close, commit, push,
   merge into main and push, deploy.

   Merge request: https://github.com/blitzarx1/tf/compare/one-look-for-a-task?expand=1

   Deploy: `tf update` and `tf live restart` run at the end of the session; reload the open page.

</details>

## [done] a session can end with a deploy, marked as danger
`1798540236` `skill` `ui`\
`<1798195587` `<1797370162` `<1794560898` `<1798541815`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@93ea142`

Two changes of the options at the end of a session.

* Deploy: every end of a session offers one more option, the deploy. What it is depends on the
  project: the agent finds it in the custom skills or in the `AGENTS.md` of the project, or works it
  out from the project by itself. For tf it is `tf update` and `tf live restart` after the merge to
  `main` (or equivalent), so that the task works on the current setup.
* Danger: an option that deserves it is highlighted. In the terminal its text says `[warning]` or
  `[danger]`; on the live page it has a colour, a text or a badge. The options that deserve it:
  merge into `main` and push, and deploy.

<details><summary>A · A</summary>

A: Original wording: new session end option: deploy; option danger rating

   On every session end as an additional option we should add a deploy variant. This is project
   specific option. Agent should try to deduct it from the project by himself or find in the custom
   skills or project agents md. For tf project the deploy is calling tf update and tf live restart
   after merging to main or equivalent to get the task working on the current setup;

   Also the agent should higlight in text, when in terminal option danger and with color or text or
   badge when the option is in ui. text could be [warning], [danger]. options which deserve
   warning/danger highlighting: merge to main and push, deploy

A: The end of a session offers the deploy of the project, and the options that deserve care say so.

   * The agent looks for the deploy in the custom skills, then under `## deploy` in the `AGENTS.md`
     or `CLAUDE.md` of the project, then in the project itself (`tf-followup`, rule 8). The one of
     tf is in `AGENTS.md`. It runs last, after `tf session end`.
   * `[warning]` is a merge into the default branch and its push, `[danger]` a deploy. In the
     terminal it is the text in front of the option, on the page a coloured badge.

   Committed in 93ea142 on the branch `one-look-for-a-task`. The owner chose: close, commit, push,
   merge into main and push, deploy.

   Merge request: https://github.com/blitzarx1/tf/compare/one-look-for-a-task?expand=1

   Deploy: `tf update` and `tf live restart` run at the end of the session; reload the open page.

   Note: agent sessions that already run keep the old text of the skills.

</details>

## [done] a task has a priority: low, medium or high
`1798534201` `format` `ui` `cli` `graph`\
`<1796901675` `<1798444596` `<1798541814` `<1798541816` `<1798541817` `<1798541818`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@44c700f`

The concept of the priority of a task, and its implementation.

* In `tf.md` it is a chip on the first header line, after the type and before the tags: `+high`,
  `+medium` or `+low`, one at most. No chip means not set, and counts as medium.
* The order of the file stays the only order: `tf 1` takes what stands first. The cli moves an open
  task to its level when its priority is set, and places a new one there.
* The commands are `tf priority high|medium|low|none <id>...`, `tf new --priority <level>` and `tf
  list --priority <level>`.
* The card and the details show it as a coloured chip, and the filters have a row for it.
* The order of the trees in the tree view does not change.

<details><summary>A · A</summary>

A: Original wording: task priority concept: txt format, card format, tree ordering, cli options

A: A task has a priority, `+high`, `+medium` or `+low`, and the order of the file stays the only
   order.

   * `tf priority high|medium|low|none <id>...` writes the chip and moves an open task after the
     last one of that priority; `tf new --priority` places a new one there. None set counts as
     medium.
   * `tf new --first` puts a task first of its priority, so it passes no high one.
   * `tf list --priority` filters. The page has a chip on the card and in the details, and a row of
     the filters. The order of the trees is as it was.

   Committed in 44c700f on the branch `one-look-for-a-task`. The owner chose: close, commit, push,
   merge into main and push, deploy.

   Merge request: https://github.com/blitzarx1/tf/compare/one-look-for-a-task?expand=1

   Deploy: `tf update` and `tf live restart` run at the end of the session; reload the open page.

   Note: the Emacs mode is not in this repository and does not know the chip.

</details>

## [done] what is the priority of a task?
`1798541818` `!question` `format` `ui` `cli` `graph`\
`^1796901675`

Task 1798534201: what is the priority of a task? Today it is the order of the file: what stands
first is done first, and the format says "there is no priority" (it was removed on purpose). A
written priority must not become a second order that disagrees with the file. (from ^1796901675)

* Two levels as a chip, file order inside a level (Recommended): `+high` or `+low` on the first
  header line, no chip is normal. The cli keeps the open tasks sorted by level, so the file stays
  the one order that `tf 1` follows. The card shows a mark for high and low. Commands: `tf priority
  high|normal|low <id>`, `tf new --priority`, `tf list --priority`.
* No chip, the file order only: Nothing new in the format. The cli gets commands to move a task
  (first, before another one), and the card shows its place in the queue (#1, #2). The simplest,
  with no second truth.
* A number from 0 to 100: `+80` as a chip, default 50. Finer, but every number has to be chosen, and
  it existed once and was removed.

<details><summary>C</summary>

C: instead of number lets do enum: low, medium, high. and do the corresponding highlighting of this
   options

</details>

## [done] how does the priority order the trees?
`1798541817` `!question` `format` `ui` `cli` `graph`\
`^1798444596`

Task 1798534201: how should the priority order the trees of a project in the tree view? Today the
tree with the newest root stands first. (from ^1798444596)

* By the highest open task, then the newest root (Recommended): A tree goes up when any open task in
  it has a high priority; closed tasks do not count. Trees that are equal keep the order of today.
* By the first open task in the file: The trees follow the queue: the tree of the task that `tf 1`
  picks stands first. Trees with nothing open come after, newest first.
* Leave the order as it is: The priority shows on the cards only, and the newest tree stays on top.

<details><summary>C</summary>

C: Leave the order as it is

</details>

## [done] what should this session deliver for it?
`1798541816` `!question` `format` `ui` `cli` `graph`\
`^1798534201`

Task 1798534201: it says "concept". What should this session deliver for it? (from ^1798534201)

* The concept and its implementation (Recommended): Your answers settle the design; the plan has the
  format, the cli, the card and the trees, all built and tested in this session.
* The concept only: The design is written as tasks linked to each other (format and cli, card,
  trees), left open for later. No code for the priority now.

<details><summary>C</summary>

C: The concept and its implementation (Recommended)

</details>

## [done] which mark does each end option get?
`1798541815` `!question` `skill` `ui`\
`^1798195587`

Task 1798540236: which mark does each option at the end of a session get? One that has several
actions takes the strongest. (from ^1798195587)

* Merge is a warning, deploy is a danger (Recommended): `[warning]` (orange) for a merge into the
  default branch and push; `[danger]` (red) for a deploy, because it changes the running setup: a
  restart of the live loses the plans that background agents are making.
* Both are a danger: `[danger]` for the merge and for the deploy; `[warning]` is left for milder
  cases that the agent judges.
* Merge is a danger, deploy is a warning: The pushed `main` is shared and hard to take back; the
  deploy is local and can be repeated.

<details><summary>C</summary>

C: Merge is a warning, deploy is a danger (Recommended)

</details>

## [done] does the priority change which task `tf 1` takes?
`1798541814` `!question` `format` `ui` `cli` `graph`\
`^1796901675`

Task 1798534201: with `low`, `medium`, `high`, does the priority change which task `tf 1` takes
first? A task with no priority counts as medium. (from ^1796901675)

* Yes, and the cli moves the task in the file (Recommended): `tf priority high <id>` writes the chip
  and moves the open task after the last high one; `tf new --priority` places it the same way. The
  file stays the only order: what stands first is done first, and you can still move a task by hand.
* Yes, sorted when it is read: `tf <n>` and `tf list` sort by priority, then by the file. The file
  does not move, so the first task in it may not be the first one worked.
* No, it is only a mark: The priority is shown and can be filtered; the order of the file decides
  alone, as today.

<details><summary>C</summary>

C: Yes, and the cli moves the task in the file (Recommended)

</details>

## [done] a task looks the same on both kinds of cards
`1798539523` `ui`\
`<1798462066` `<1798467778` `<1798539524` `<1798539525`\
`0f54596d-b3d6-49ed-8d08-c84e36053eaa` `@3edb09d`

lets in session card normalize the resolved task display: now it has 2 different representations -
strikethrough and V, lets decide common approach. lets display task type the same way it is
displayed in the card on the explorer. so it is unified

<details><summary>A</summary>

A: A task looks the same in the session card and in the explorer.

   * A done task is `✔ done` in green, never struck, also when only the agent reported it done.
   * A cancelled task is `rip`, struck through; the page shows no raw `~~` anywhere.
   * Every link to a task in the bars has the round one-letter badge of the explorer, drawn by one
     function (`badge` in `live/src/card.rs`). The filters and the status line of the details keep
     the whole word.

   Committed in 3edb09d on the branch `one-look-for-a-task`. The owner chose: close, commit, push,
   merge into main and push.

   Merge request: https://github.com/blitzarx1/tf/compare/one-look-for-a-task?expand=1

   Deploy: run `tf update`, then `tf live restart` when no background agent works, and reload
   the page.

</details>

## [done] how does a resolved task look on the session card?
`1798539525` `!question` `ui`\
`^1798539523`

p1: how should a resolved task look in the session card? Today a task closed in tf.md is green with
"✔ done", a task the agent reported done is struck through, and one that is both gets both. A
cancelled (rip) task has its raw ~~ around the title. (from ^p1)

* ✔ for done, strike for rip (Recommended): Done: green "✔ done", never struck, easy to read.
  Cancelled: "rip" in the rip colour with a real strikethrough and no ~~. A strike then only means
  dropped, as for a declined proposal of a plan.
* ✔ for both: Green "✔ done" and "✔ rip" in the rip colour; nothing is struck, the raw ~~ goes.
* Strike for both: No tick; done and rip titles are struck, told apart by the word and the colour.
  Finished sessions are harder to read.

<details><summary>C</summary>

C: ✔ for done, strike for rip (Recommended)

</details>

## [done] where does that badge replace the word?
`1798539524` `!question` `ui`\
`^1798467778`

p1: the explorer card shows the type as a small filled square with one letter (b, q, j) and the full
word on hover. Where should that badge replace the pill with the whole word? (from ^1798467778)

* Every link to a task (Recommended): The session card, the plan rows, the blockers in the details
  and the picked tasks share one function, so all get the letter. The status line of the details and
  the filter chips keep the whole word, which explains the letters.
* Session card only: Only the rows of the session card change; the links in the details keep the
  pill, so two looks remain.
* Everywhere but the filters: As the first option, and the status line of the details gets the
  letter too.

<details><summary>C</summary>

C: Every link to a task (Recommended)

</details>

## [done] a started implementation works in the auto mode
`1798469573` `!bug` `ui` `cli` `dynamic-plan-mode`\
`<1798191993` `<1798492087` `^1798191993`\
`cd3dc46a-648a-4498-8329-7ff16373e5b8` `@909d5d1`

When a plan is refused with words (`continue planning`) and the next one is approved with `start
implementation`, the agent does not go to the auto mode: it stays in the manual mode, and waits
until the owner opens the session in the terminal and switches it to auto by hand.

An agent of tf should have only two modes: it plans, or it works in the auto mode. Nothing in
between.

<details><summary>A · A</summary>

A: Original wording: noticed that when the plan is ready and instead of start implementation u put
   something into input and press continue planning and after new plan ready u press start
   implementation the agent is not going to auto mode, instead it stuks in manual mode until u open
   the session in terminal and forcefully swithch to auto mode. can we enforce only 2 possible agent
   modes, either planing or auto. nothing in between

A: `start implementation` on the page always puts a terminal session in the auto mode.

   Root cause: the hook that waits for the owner (`PreToolUse`) cannot name a mode, so Claude Code
   went back to the mode from before the planning, often the manual one. A plan refused before had
   no part in it.

   * The approval is now given by a second hook, `PermissionRequest`, which also sets the auto mode.
   * A plan approved in the terminal goes on in the mode chosen in its dialog.

   Checked with real sessions on a scratch live: the page, the terminal, `save as plan` and a
   background agent.

   Committed in 909d5d1 on the branch `auto-mode-after-start`; the owner chose: close, commit, push,
   merge into main and push. Merge request:
   https://github.com/blitzarx1/tf/compare/auto-mode-after-start?expand=1

   Deploy: run `tf update`, `tf hook --install` and `tf live restart` when no background agent works,
   then open a new Claude Code session.

</details>

## [rip] ~~load commits, session of a finished task (twice)~~
`1798469408` `context` `cli` `skill`\
`<1798466932` `<1798492088`

The agent should use the session id and the commit hashes of a finished task when that helps to
spend fewer tokens, by loading the commit or the session into its context.

The same words were prepared and done as 1798466932: `tf work <id>`.

<details><summary>A · A</summary>

A: Original wording: agent should use session id and commit sha attached to tasks if it could help
   optimize the token usage by uploading the corresponding commit or session into the context

A: Rip by the owner: a duplicate of 1798466932, which did it with `tf work <id>` (3ce787e).

</details>

## [done] what should happen to the draft?
`1798492088` `!question` `context` `cli` `skill`\
`^1798466932`

Draft 1798469408 has the same words as 1798466932, which is done: `tf work <id>` prints the commits
and the approved plan of a finished task (commit 3ce787e). What should happen to the draft? (from
^1798466932)

* Cancel it as a duplicate (Recommended): It becomes [rip] with a link to 1798466932 and a note. No
  code changes.
* Something is still missing: Say in your own words what `tf work` does not do yet, and I plan that.
* Leave it open: The draft stays as it is, and this session works only on the bug.

<details><summary>C</summary>

C: Cancel it as a duplicate (Recommended)

</details>

## [done] where does tf enforce "plan or auto"?
`1798492087` `!question` `ui` `cli` `dynamic-plan-mode`\
`^1798191993`

Bug 1798469573: in a terminal session, `start implementation` on the page puts Claude Code back in
the mode it had before planning, which is often the manual one. Where should tf enforce "plan or
auto, nothing in between"? (from ^1798191993)

* At the approval on the page (Recommended): `start implementation` always switches the session to
  auto. If you approve in the terminal, the mode you pick in its dialog stands.
* Page, and auto as the default: Also writes auto as the default mode in ~/.claude/settings.json, so
  new sessions start in it. This affects every project, not only tf.

<details><summary>C</summary>

C: At the approval on the page (Recommended)

</details>

## [done] an answer can be changed while the plan is made
`1798469384` `dynamic-plan-mode` `ui` `cli` `skill`\
`<1798191992` `<1798191989`\
`5b1ea6d9-ce43-4b9e-8aa3-7fb1abcdea42` `@85f4dc9`

The owner's words: "as a new task add possibility while in plan mode to change the question answer
if the question has been answered and we are still in plan mode or planning".

<details><summary>A</summary>

A: An answered question has the button `change the answer` until the plan is approved.

   * A plan that waits for its approval goes back to the agent at once with the new answer.
   * While the agent plans, its next question or plan goes back with it.
   * After the approval, and for the question how a session ends, the answer stands.

   Committed in 85f4dc9.

   The owner chose: close, commit, push, merge into main and push. Branch `only-tf-calls-in-the-log`.
   Merge request: https://github.com/blitzarx1/tf/compare/only-tf-calls-in-the-log?expand=1

   Deploy: run `tf update`, then `tf live restart` when no background agent works, and reload the page.

</details>

## [done] load the commits and session of a finished task
`1798466932` `context` `cli` `skill`\
`<1798206057` `<1798195585` `<1798035981` `<1798469387`\
`5b1ea6d9-ce43-4b9e-8aa3-7fb1abcdea42` `@3ce787e`

A finished task has the id of the session that closed it and the hashes of its commits. The agent
should use them when it helps to spend fewer tokens: load the commit, or the session, of a task the
work builds on into its context, instead of finding the same again in the code.

<details><summary>A</summary>

A: Original wording: agent should use session id and commit sha attached to tasks if it could help
   optimize the token usage by uploading the corresponding commit or session into the context

A: The new command `tf work <id>` says what was done for a finished task.

   * `tf work <id>` lists the files its commits changed.
   * `--diff [<path>...]` shows the changes, `--plan` the plan the owner approved.
   * What is missing is said in one line. It never prints a transcript.

   The skill tells agents to run it before they search the code for a task they build on.

   Committed in 3ce787e.

   The owner chose: close, commit, push, merge into main and push. Branch `only-tf-calls-in-the-log`.
   Merge request: https://github.com/blitzarx1/tf/compare/only-tf-calls-in-the-log?expand=1

   Deploy: run `tf update`, then `tf live restart` when no background agent works, and reload the page.

</details>

## [done] a card shows its time and an icon to copy the id
`1798467778` `ui`\
`<1798469385`\
`5b1ea6d9-ce43-4b9e-8aa3-7fb1abcdea42` `@2527a7c` `@459c1af`

The card of a task in the explorer shows the task id, a unix timestamp nobody reads. It should show
the time the id stands for, and a copy icon that copies the id.

To make room for the time, the chip of the type on the card has one letter: `j` for a job, `q` for a
question, `b` for a bug. Its colours stay, and hovering it shows the full word.

<details><summary>A</summary>

A: Original wording: instead of showing on the card in the explorer task id, show the timestamp it
   represents, with copy icon to copy the id

A: A card shows the time of its task in UTC, an icon that copies the id, and one letter for the type.

   A click on the icon copies the id, shows a check mark and does not select the card. Hovering the letter
   shows the full word.

   Committed in 2527a7c and 459c1af (the icon was not found under the pointer beside the bar of the
   sessions).

   The owner chose: close, commit, push, merge into main and push. Branch `only-tf-calls-in-the-log`.
   Merge request: https://github.com/blitzarx1/tf/compare/only-tf-calls-in-the-log?expand=1

   Deploy: run `tf update`, then `tf live restart` when no background agent works, and reload the page.

</details>

## [done] fuzzy search within one word or one sentence
`1798468373` `ui` `cli`\
`<1798188273` `<1798206057` `<1798469386`\
`5b1ea6d9-ce43-4b9e-8aa3-7fb1abcdea42` `@bf50ad4`

The fuzzy search gives too much noise: the letters of a query may be scattered over the whole text.
A match should be limited to one word for tags, and to one sentence for titles and descriptions.

The same goes for the fuzzy search of the sessions.

<details><summary>A</summary>

A: Original wording: fuzzy search should be limited by 1 word for tags, and 1 sentence for titles
   and descriptions. now it gives too much noise

A: Each typed word matches, letters in order, inside one word, and all of them in one sentence.

   The search of the sessions follows the same rule, and the closest description comes first. On this file
   `log` finds 77 tasks (was 123), `usage` 10 (was 54), `srch` 32 (was 95).

   Committed in bf50ad4.

   The owner chose: close, commit, push, merge into main and push. Branch `only-tf-calls-in-the-log`.
   Merge request: https://github.com/blitzarx1/tf/compare/only-tf-calls-in-the-log?expand=1

   Deploy: run `tf update`, then `tf live restart` when no background agent works, and reload the page.

</details>

## [done] the session log shows only `tf` calls, explained
`1798465390` `!bug` `ui` `cli` `skill`\
`<1798450328` `<1798469388` `^1798450328`\
`5b1ea6d9-ce43-4b9e-8aa3-7fb1abcdea42` `@79ffaea` `@2b63e19`

The log of a session does not show the usage of tf as expected (seen in the logs of the last 5
tasks).

1. Many entries are not usages of tf but whole scripts where tf is only one of the commands: git
   commits, edits, `cat`. The log should show only the direct usages of tf. A call may be piped, but
   it must be a call of the `tf` cli, not a mention of it.
2. The command should be parsed. Now an entry is a green `tf` as its title and a code block. In
   place of the green `tf` there should be the parsed call: what it does, what the goal of the agent
   was, and its output.

<details><summary>A</summary>

A: Original wording: check logs of last 5 tasks. the tf usage print is not what i expected

   1. I see a lot if tf logs which are not tf usage, but just commands where tf is mentioned. git
      commits, exec, cats etc. withoud direct usage of tf. I want to be displayed only the direct
      usages of tf. It can be piped, but it should be tf cli call, not just mention of tf.
   2. I want the command to be parsed. Now i see just green tf indication as log title and then code
      block. I want to replace green tf indication with corresponding parsed tf output and
      explanation what it does and what agent goal was.

A: The log shows only the `tf` calls of the agent, each explained in words, with the goal under it.

   * The calls and the output are in a fold. The output of a script mixed with other commands is not
     shown, only its length.
   * The words come by rule from the arguments (`cli/src/explain.rs`).
   * The skill tells agents to run `tf` in Bash calls of its own, with the goal in the description.

   Committed in 79ffaea and 2b63e19.

   The owner chose: close, commit, push, merge into main and push. Branch `only-tf-calls-in-the-log`.
   Merge request: https://github.com/blitzarx1/tf/compare/only-tf-calls-in-the-log?expand=1

   Deploy: run `tf update`, then `tf live restart` when no background agent works, and reload the page.

   Note: the restart reads every transcript again, so the logs of past sessions are corrected too.

</details>

## [done] what is the output of `tf` in a mixed script?
`1798469388` `!question` `ui` `cli` `skill`\
`^1798450328`

Task 1798465390 (log of tf calls): 488 of the 613 logged scripts mix `tf` with other commands, and
Claude Code gives one output for the whole script. What should the log show as the output of a `tf`
call in such a mixed script? (from ^1798450328)

* Calls only, tf run alone (Recommended): The skill tells agents to run `tf` in Bash calls of its
  own, so the output is exactly that of tf. For a mixed script the log lists its tf calls and says
  the output is mixed and how long it is, without showing it.
* Show the mixed output, marked: The same rule in the skill, but the output of a mixed script can
  still be unfolded, marked as the output of the whole script.
* tf reports its own calls: Every `tf` command sends its arguments and its output to the live
  server. Always exact, but it is more code, runs on every command, and shows what tf printed, not
  what the model got after a pipe.

<details><summary>C</summary>

C: Calls only, tf run alone (Recommended)

</details>

## [done] what does the agent load of a finished task?
`1798469387` `!question` `context` `cli` `skill`\
`^1798195585`

Task 1798466932 (commits and sessions as context): what should the agent load of a finished task?
Measured here: the file list of a commit is about 560 characters, a whole diff about 14k, an
approved plan about 6.6k, a whole session transcript about 8 MB. (from ^1798195585)

* New command `tf work <id>` (Recommended): Prints the files each commit of the task changed;
  `--diff` adds the diff and `--plan` the plan approved in its session. The skill says when to use
  each. The same result for every agent, and never a whole transcript.
* Only a rule in the skill: No new command: the skill tells the agent to run `git show --stat
  <hash>`, then the diff of the files it needs. The session is not used.
* Fork the old session: The agent starts from the whole conversation of the old session. It has
  everything, but costs the most tokens.

<details><summary>C</summary>

C: New command `tf work <id>` (Recommended)

</details>

## [done] how should a typed word match?
`1798469386` `!question` `ui` `cli`\
`^1798188273`

Task 1798468373 (fuzzy search): a title is already one sentence, so the sentence limit alone leaves
the noise in titles. How should a typed word match? Today `log` finds 123 of 355 tasks and `usage`
54. In all options every typed word must be found in the same sentence. (from ^1798188273)

* Letters in order in one word (Recommended): Still fuzzy: `srch` finds `search`, but the letters
  may not spread over several words. `log` finds 73 tasks, `usage` 9, `srch` 31.
* A piece of one word: Least noise, no longer fuzzy: `sear` finds `search`, `srch` finds nothing.
  `log` finds 40 tasks, `usage` 8.

<details><summary>C</summary>

C: Letters in order in one word (Recommended)

</details>

## [done] where should they go?
`1798469385` `!question` `ui`\
`^1798467778`

Task 1798467778 (time on the card): `2026-12-28 11:22 UTC` is twice as long as the id, so the marks
`draft`, `blocked` and `locked` no longer fit beside it when the card has a type badge. Where should
they go? (from ^1798467778)

* Right end of the tag row (Recommended): The first line has the time, the copy icon and the type
  badge. The marks stand at the bottom right of the card, and the tags get the room that is left of
  them.
* After the time, cut off: The first line stays as it is and ends with `…` where the marks do not
  fit, so on a bug or a question they are often not seen.

<details><summary>C</summary>

C: can u make the 1 letter type? job -> j, question -> q, bug -> b. keep colors and chip, just add
   info on hover with full word

</details>

## [rip] ~~arrow keys cycle links in their screen order~~
`1798465705`

## [done] remove the buttons on links that leave the view
`1798467659` `ui` `graph`\
`<1798447446` `<1798447447`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@2d851a8`

Remove the scaling with the buttons on the links, and everything connected with it. It complicates
everything and is not needed at this stage.

<details><summary>A</summary>

A: The two buttons on a link that leaves the view are gone, with the file `live/src/exits.rs` and
   the flights of the view that only they used. The view flies for a focus only.

   Committed in 2d851a8.

   The owner chose: close, commit, push, merge into main and push. Branch `simpler-graph`. Merge
   request: https://github.com/blitzarx1/tf/compare/simpler-graph?expand=1

   Deploy: run `tf live stop`, `tf update` and `tf live`, then reload the page.

</details>

## [done] a hover lights the whole cones by default
`1798467658` `ui` `graph`\
`<1798464593` `<1798195584`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@d0bfb49` `@ccc618a`

Remove everything connected with the ctrl highlights. The default behaviour of a hover is to light
all the cones, with no key.

<details><summary>A</summary>

A: A hover of a card, of a task link and of a session card lights the whole cones with no key and
   fades the rest. Ctrl has no part in it. Ctrl, cmd or shift click still picks several tasks, and
   ctrl with the wheel still zooms.

   Committed in d0bfb49.

   The owner chose: close, commit, push, merge into main and push. Branch `simpler-graph`. Merge
   request: https://github.com/blitzarx1/tf/compare/simpler-graph?expand=1

   Deploy: run `tf live stop`, `tf update` and `tf live`, then reload the page.

A: Follow-up: a selection and a focus light their whole cones too, whatever the filters say.

   The owner's words: "focus and selection should ignore the filters and lit all the cones every
   time, but not ignore matched conditions".

   * with every task drawn nothing in a cone is faded, also in the layer of a focus. It replaces the
     choice of `1798464932` (all N generations, others faded);
   * with only the `matched` tasks drawn the hidden ones stay hidden, now in the layer too;
   * space and the `fit` box fit the whole cones.

   Committed in ccc618a.

   Note: with `matched` on and chips that let no closed task pass, a hover alone may miss tasks that
   are linked only through a closed one; a click on the task shows them.

</details>

## [done] remove the navigation with arrow keys and tab
`1798467657` `ui` `graph`\
`<1798462691` `<1798467660`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@7be86b7`

Remove the walk along the links with the arrows and tab, and everything connected with it. It
complicates everything and is not needed at this stage.

<details><summary>A</summary>

A: The arrow keys and tab do nothing in the graph any more: the walk along the links, its rings and
   the golden link are gone, with the file `live/src/walk.rs`. `[`, `]`, `r`, space and Esc stay.

   The draft `1798465705` was about this navigation only and is cancelled, as the owner chose in
   `1798467660`.

   Committed in 7be86b7.

   The owner chose: close, commit, push, merge into main and push. Branch `simpler-graph`. Merge
   request: https://github.com/blitzarx1/tf/compare/simpler-graph?expand=1

   Deploy: run `tf live stop`, `tf update` and `tf live`, then reload the page.

</details>

## [done] what happens to the draft about key navigation?
`1798467660` `!question` `ui` `graph`\
`^1798462691`

1798467657 removes the navigation with the arrow keys and tab. Your open draft 1798465705 (up and
down should go through the links in the order they have on the screen) is about that navigation only.
What should happen to the draft? (from ^1798462691)

* Cancel it (Recommended): I mark it [rip] when 1798467657 is closed. It stays in tf.md, struck
  through, in case the navigation comes back.
* Move it to the backlog: It waits there for the day the key navigation is made again.
* Leave it as it is: It stays an open draft among the first tasks, though there is nothing left for
  it to change.

<details><summary>C</summary>

C: Cancel it (Recommended)

</details>

## [done] a session with a dropped plan leaves the page
`1798466968` `!bug` `ui` `cli` `skill` `dynamic-plan-mode`\
`<1798209371` `^1798191988`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@cfdabd7`

When the owner drops the plan and nothing is left to approve, the session stays on the live page as
`planning`.

The owner's words: when there was nothing to approve (no plan) the session hanged, untill i
terminated it with end button.

<details><summary>A</summary>

A: The live hears the end of a turn in plan mode (the `Stop` hook). A session with no task and with
   nothing left of its plan leaves the page then; the next prompt in plan mode brings it back.

   The cause: an agent cannot leave plan mode without an approval, and the live did not know that
   its turn was over. The skill `tf` says now what an agent does when the plan is dropped: `tf plan
   discard`, and `tf session end` when the session has a goal.

   Committed in cfdabd7 on the branch `dropped-plan-and-empty-session`.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/dropped-plan-and-empty-session?expand=1

   Deploy: `tf live stop`, `tf update`, `tf live`, then reload the page.

   Note: a turn that is interrupted with Esc runs no `Stop` hook, so its session stays until the
   next prompt or `end`. Found on the way and not fixed: a proposal that comes and is dropped leaves
   the graph about one row lower; `r` fits it again.

</details>

## [done] a clicked session has the golden border always
`1798466967` `!bug` `ui`\
`<1798191991` `^1798449059`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@8b3c270`

A session with no task shows no border when its card is clicked, though the right bar has its
summary.

The owner's words: while it was hanged and it was selected there was no focus highlighte for the
session and it was impossible to say wheter session card is selected or not

<details><summary>A</summary>

A: A clicked session with no task has the golden border too. Esc and `r` take it off and leave the
   summary; its first task or proposal gets the focus when it comes.

   The cause: the border was drawn only while the session had focused tasks.

   Committed in 8b3c270 on the branch `dropped-plan-and-empty-session`.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/dropped-plan-and-empty-session?expand=1

   Deploy: `tf live stop`, `tf update`, `tf live`, then reload the page.

</details>

## [done] an animated change into and out of a focus
`1798464917` `ui` `graph`\
`<1798464256`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@a05c26b`

The cards rise from their places on the ground to their places in the layer while the shadow comes,
and go back down when the focus ends. From one focus to the next the cards that stay move to their
new places.

<details><summary>A</summary>

A: The cards rise, land and move from one focus to the next in half a second. A change in the middle
   of a move goes on from where the cards are.

   A change of tab makes the layer again and brings it into view: before, the view landed beside it
   in the tab `areas`. The median frame in a focus took 7.8 ms, on `main` 9.2 ms.

   Committed in a05c26b on the branch `last-3d-and-focus-layer`.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/last-3d-and-focus-layer?expand=1

   Note: once, after quick changes of the tab, the view stopped on an empty part of the graph and
   corrected itself later. Two more runs were fine; the cause was not found.

   Deploy: as the note of `1798464256` says.

</details>

## [done] pan and zoom the lifted layer, keeping the focus
`1798464918` `ui` `graph`\
`<1798464256`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@991a9be`

Now a pan or a zoom by hand ends the focus. In a layer of its own that would drop the cards back to
the ground as soon as the owner looks around in it.

<details><summary>A</summary>

A: A pan, the wheel and a pinch keep the focus, and space fits the layer. Esc and a click beside the
   cards bring the cards down; `r`, another selection and a changed filter do too.

   Committed in 991a9be on the branch `last-3d-and-focus-layer`.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/last-3d-and-focus-layer?expand=1

   Deploy: as the note of `1798464256` says.

</details>

## [done] a focus lifts its tasks to a layer of their own
`1798464256` `ui` `graph`\
`<1798444410` `<1798030828` `<1798462691`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@522dfc7`

A focus should lift the focused tasks to a higher level, a vertical dimension of the graph. The goal
is that all its tasks stand close to each other, however many generations are between them in the
flat graph.

* The flat graph is the ground, with a shadow over it.
* The layer above has a tree layout of its own, made only of the focused tasks and their
  generations, up to N on each side. The ones a filter leaves out go up too, faded.
* The layout of the layer is made anew for each focus, and the view is fitted to it.

<details><summary>A · A</summary>

A: Original wording: focus refactor: focus should ascend the selected tasks to the higher level,
   adding a vertical dimension for the graph. the goal is to locate all tasks independent from the
   genearation difference closer to each other than they are located in the flat graph. effectively
   this means, adding some shadow on the ground levele and drawing the tree layout consisting from
   the focused task and it allowed lit generation up to N, doing fit tot screen and resetting layout
   for the ascended layer. lets discuss in more details and decompose if needed

   The transition between focused and unfocused states should be smooth, and animated

A: A focus lifts its tasks and their generations into a layer above the shaded graph, with a compact
   tree of their own. The focused card keeps its place, and the kept layout of the graph does not
   change. The places are worked out in `live/src/lift.rs`.

   Different from the plan:

   * the page paints the ground itself, with no second graph widget;
   * in the layer a blocker stands right beside the task it blocks, not in the first column it could
     have.

   Committed in 522dfc7 on the branch `last-3d-and-focus-layer`.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/last-3d-and-focus-layer?expand=1

   Deploy: `tf live stop`, `tf update`, `tf live`, then reload the page. The two columns of the note
   of `1798462187` were still missing in `~/.tf/.tf.db` on 2026-12-28: add them while the live is
   stopped.

</details>

## [done] a hover with ctrl lights the whole cones
`1798464593` `ui` `graph`\
`<1798195584`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@d4af6ee`

Pressing ctrl while the pointer is on a task should always light its whole upper and lower cones,
independent from the active filters. Now the filters leave their tasks faded in the cones too.

<details><summary>A · A</summary>

A: Original wording: pressin ctrl while hovering over the task should forci highlight the whole
   upper and lower cones, independent from active filters

A: With ctrl, the whole cones of the hovered task are lit, also the tasks a filter fades. With the
   switch on `match` no card appears that was not drawn. A selection without ctrl is still cut by
   the filters.

   Committed in d4af6ee on the branch `last-3d-and-focus-layer`.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/last-3d-and-focus-layer?expand=1

   Deploy: as the note of `1798464256` says.

</details>

## [done] the page opens with the preset `last 3d`
`1798464065` `ui`\
`<1798446574`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@9d76060`

The presets of the time filter get one more, `last 3d`. It is the default: the page opens with it
on. The older tasks are drawn faded, as with every filter.

<details><summary>A · A</summary>

A: Original wording: `last 3d` time filter, add it and use as a default

A: The time filter has the preset `last 3d` (today and the two days before it, in UTC), and the page
   opens with it. The older tasks are faded. A click on the chip takes the limits off; a reload
   opens with it again.

   Committed in 9d76060 on the branch `last-3d-and-focus-layer`.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/last-3d-and-focus-layer?expand=1

   Deploy: as the note of `1798464256` says.

</details>

## [done] what does ctrl do with tasks that are not drawn?
`1798464935` `!question` `ui` `graph`\
`>1798464593` `^1798195584`\
`66aab257-6cd7-4315-b758-6284bfa64f5b`

1798464593: with the switch on `match`, what should ctrl on a task do with the tasks of its cones
that are not drawn? (from ^1798195584)

* Show them while ctrl is held (Recommended): The hidden tasks of the cones appear at their places,
  lit, and go away when you release ctrl or leave the card. The other cards do not move.
* Light only what is drawn: Nothing appears or goes; with `match` on the cones stay incomplete. With
  `all` on the whole cones are lit.

<details><summary>C</summary>

C: Light only what is drawn

</details>

## [done] what brings the lifted cards back to the ground?
`1798464934` `!question` `ui` `graph`\
`>1798464918` `^1798030828`\
`66aab257-6cd7-4315-b758-6284bfa64f5b`

1798464918: in the lifted layer, what brings the cards back to the ground? (from ^1798030828)

* Esc or a click beside the cards (Recommended): Pan and zoom move inside the layer, and space fits
  the layer again. Esc, a click on the shadowed ground, `r`, another selection or a changed filter
  land it.
* As now: A pan or a zoom by hand lands the cards too, and the task stays selected.

<details><summary>C</summary>

C: Esc or a click beside the cards (Recommended)

</details>

## [done] how does the layer place its cards close?
`1798464933` `!question` `ui` `graph`\
`>1798464256` `^1798447445`\
`66aab257-6cd7-4315-b758-6284bfa64f5b`

1798464256: how should the layer place its cards, so that they stand close to each other? (from
^1798447445)

* A tree of the layer alone (Recommended): The same tree layout, made only of the lifted tasks:
  empty columns are gone and every link reads left to right. A chain inside the layer may still take
  more than N columns.
* Columns by distance: A task N links away stands N columns away: never more than N columns on each
  side, the most compact. Tasks that block each other may share a column, with their link running up
  or down.

<details><summary>C</summary>

C: A tree of the layer alone (Recommended)

</details>

## [done] which tasks go up when a filter hides some?
`1798464932` `!question` `ui` `graph`\
`>1798464256` `^1798444410`\
`66aab257-6cd7-4315-b758-6284bfa64f5b`

1798464256: which tasks go up into the layer, when a filter leaves out part of the cones of the
focused task? (from ^1798444410)

* All N generations, others faded (Recommended): Every task up to N generations on each side goes
  up; the ones the filter leaves out are faded in the layer. A focus always shows what the task
  depends on.
* Only the lit ones: Only tasks that pass the filter go up. The layer is smaller, but with `last 3d`
  on most blockers of a task would be missing.
* All N generations, none faded: A focus ignores the filters: everything in the layer is lit.

<details><summary>C</summary>

C: All N generations, others faded (Recommended)

</details>

## [done] what happens to older tasks with `last 3d` on?
`1798464931` `!question` `ui`\
`>1798464065` `^1798446574`\
`66aab257-6cd7-4315-b758-6284bfa64f5b`

1798464065: when the page opens with `last 3d` on, what happens to the older tasks? (from
^1798446574)

* Faded (Recommended): Every task is drawn and the older ones are faded, as every filter does now.
  The picture keeps its shape.
* Hidden: The page opens with only the matching tasks drawn: a much smaller picture, with parts of
  trees. One switch brings the rest back.

<details><summary>C</summary>

C: Faded (Recommended)

</details>

## [done] a question stands as a root in the tree layout
`1798463098` `!bug` `ui` `graph`\
`<1798463887` `^1798462064`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@68302fa`

The tree layout should handle the link `caused by` (`^`) the same way it treats `blocked by`. Now
questions stand as roots, in the first column, though links come into them.

It happens to a question that came from the same task it unblocks: the two links make a circle, and
the layout leaves `caused by` out. Such a question is to stand just before its task, after
everything else the task is blocked by or came from.

<details><summary>A · A</summary>

A: Original wording: tree layout should handle the caused by connection the same way it treats
   blocked by. now all questions are roots, that is not right, because they have incoming
   connections...

A: A question that came from the task it unblocks stands one column before that task, after
   everything else that places it.

   Root cause: the two links of such a pair make a circle, and `model::order` left `caused by` out,
   so nothing came into the question. 14 questions were such pairs, and all stand right now.

   Committed in 68302fa on the branch `caused-by-tree-layout`.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/caused-by-tree-layout?expand=1

   Deploy: as the note of `1798462187` says, then reload the page and press `r` once in the tab
   `tree`: the cards keep their old places until then.

</details>

## [done] the arrow keys and tab walk the links of a task
`1798462691` `ui` `graph`\
`<1797500702` `<1798447446` `<1798463885`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@06b36f9`

With a task selected or focused, the keyboard moves along its links:

* left and right choose the cone: the upper one or the lower one;
* up and down choose the link in that cone;
* a double tap of left or right goes along the chosen link: the task at its other end is selected,
  or focused when the first one was focused;
* with several tasks selected or focused, tab goes to the next of them and shift+tab to the one
  before; a double tap from one of them leaves only the next task picked.

The page remembers the links it went along until the selection or the focus is cancelled. A double
tap in the opposite direction replays them: it goes back along the same link it came by.

<details><summary>A · A</summary>

A: Original wording: usage of arrows and tabs for selected/focused tasks: if task is selected with
   up/down select link for navigation, with left right select upper or lower cone, with doble tap
   right/left navigate the next task by selecting/focusing it. if multifocus/multiselect use tab to
   cycle tasks, shift+tab to cycle back. the navigations should be remembered for navigation session
   for replay until the selection/focus is cancelled. replay is done by double tapping the opposite
   direction, meaning it will travel the same link backward which it travelled forward to get to
   this task.

A: `←` and `→` choose the side, `↑` and `↓` the link (golden), a double tap goes along it and the
   opposite one goes back the same way. `tab` and `shift+tab` go round the picked tasks; the active
   one has a ring.

   * the links of `caused by` are walked too;
   * the way is forgotten when the picks change by hand; a pan or a zoom keeps it.

   The walk is `live/src/walk.rs`. Committed in 06b36f9 on the branch `caused-by-tree-layout`.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/caused-by-tree-layout?expand=1

   Deploy: as the note of `1798462187` says, then reload the page.

</details>

## [done] session statistics show the dollars by model
`1798462187` `ui` `cli`\
`<1798453733` `<1798463884` `<1798463886`\
`66aab257-6cd7-4315-b758-6284bfa64f5b` `@ce64878`

The statistics of a session show the usage delta in dollars: what the session added so far. The card
of the session has it in its line, the session view in every row: total, planning and
implementation. It is counted from the tokens at the public API prices of the model of each answer.
On a subscription it is an equivalent, not a bill.

The models are one more dimension of the statistics: total, planning and implementation each have
their models under them, with the time, the tokens and the dollars of each.

<details><summary>A · A</summary>

A: Original wording: add usage delta in dollars for the session stats.

A: The card of a session shows `+$4.12` after its tokens, and the table of the session view has a
   column `cost`, with the models under total, planning and implementation.

   The prices are a table in `cli/src/price.rs`, read on 2026-12-28 from the public API prices. The
   costs of 15 real transcripts were the same as an independent count.

   Committed in ce64878 on the branch `caused-by-tree-layout`.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/caused-by-tree-layout?expand=1

   Deploy: once, with the live stopped (`tf live stop`), before `tf update` and `tf live`:

   ```
       sqlite3 ~/.tf/.tf.db 'ALTER TABLE usage ADD COLUMN model TEXT; ALTER TABLE usage ADD COLUMN cost INTEGER'
   ```

   Note: a model that is not in the table shows `?` until it is added. A session whose transcript is
   gone shows `unknown model`.

</details>

## [done] where should such a question stand?
`1798463887` `!question` `ui` `graph`\
`^1798462064`

1798463098: 14 of your 33 questions both came from a task and unblock that same task, so the two
links make a circle and the layout drops `caused by`: they fall to the first column. Where should
such a question stand? (from ^1798462064)

* Just before its task (Recommended): One column left of the task, after everything else that blocks
  the task. The order still reads left to right; it stays a root only when the task has no other
  blocker or cause.
* Just after its task: `caused by` wins, literally as a blocker: the question is one column right of
  the task it came from. Its link that unblocks the task then runs back to the left.

<details><summary>C</summary>

C: Just before its task (Recommended)

</details>

## [done] what should the dollar delta of a session show?
`1798463886` `!question` `ui` `cli`\
`^1798453733`

1798462187: what should the dollar delta of a session show? Transcripts hold no dollars, so each is
counted from the tokens of every answer at the public API prices of its model; on a subscription it
is an equivalent, not a bill. (from ^1798453733)

* What the session added (Recommended): The cost of the whole session so far, as `+$4.12` on the
  card, and per row (total, planning, implementation) in the session view. It grows while the
  session runs.
* That, plus the last turn: The same, and also what was added since your last message, for example
  `$4.12 (+$0.38)`.
* Only the last turn: Only what was added since your last message; no total in dollars.

<details><summary>C</summary>

C: What the session added (Recommended)

</details>

## [done] what does a double tap do to the other cards?
`1798463885` `!question` `ui` `graph`\
`^1797500702`

1798462691: with several tasks picked, tab chooses the active one. What happens to the others when a
double tap goes from the active one along a link? (from ^1797500702)

* Only the next task stays (Recommended): The multiselect or multifocus ends and the task at the
  other end is the only one picked, as after a plain click.
* The active one is replaced: The others stay picked; the task at the other end takes the place of
  the active one, so each pick can be walked on its own.
* The next task is added: All stay picked and the task at the other end joins them and becomes the
  active one.

<details><summary>C</summary>

C: Only the next task stays (Recommended)

</details>

## [done] how should the table in the session view show it?
`1798463884` `!question` `ui` `cli`\
`^1798453733`

1798462187: the statistics of a session get models as one more dimension beside total, planning and
implementation. How should the table in the session view show it? The session card keeps its one
line with the sum. (from ^1798453733)

* Models under each row (Recommended): Total, planning and implementation each have their models
  under them, indented, with time, tokens and dollars. Every combination is visible; with two models
  the table has up to nine rows.
* Rows that unfold: The same numbers, but the three rows start folded and a click on one shows its
  models. Compact, one click more.
* Models as rows of their own: After total, planning and implementation comes one row per model for
  the whole session. Shorter, but it does not say which model planned and which implemented.

<details><summary>C</summary>

C: Models under each row (Recommended)

</details>

## [done] the type of a task is a filled badge on its card
`1798462066` `ui` `graph`\
`<1798211266`\
`f77d8a78-4e96-4783-b49f-37146e8d2035` `@794b525`

also questions should have the recognisable badge, like bugs have. because now u dont see question
if it is done, as the question word is just gray and not readbale ffrom the big scale, but bug is
readable. could you make it more reognisable? but make it consistent with filters and other places

<details><summary>A</summary>

A: A bug, a question and a job have a filled badge in the corner of the card, and before their name in the
   bars, in the look and the color of the filter chips. Committed in 794b525.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/caused-by-links?expand=1

</details>

## [done] the page draws `caused by` apart from blockers
`1798462064` `ui` `graph`\
`<1798462063`\
`f77d8a78-4e96-4783-b49f-37146e8d2035` `@b389f07`

The page shows the parent of a question and of a bug, and it looks different from what blocks a
task.

<details><summary>A</summary>

A: The page draws `^` as a dashed wire in the color of the type, a question between its cause and the task it
   unblocks, the same before and after the approval. The details list `caused by` and `caused`. Committed in b389f07.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/caused-by-links?expand=1

</details>

## [done] a link `^123` names the task one came from
`1798462063` `format` `cli` `skill`\
`<1798450499` `<1796901675` `<1798462067` `<1798462068` `<1798462069`\
`f77d8a78-4e96-4783-b49f-37146e8d2035` `@0b02fd1`

i see questions, but they are not blocked by anything. i expected them to have some parent... maybe
we can use some different connection type for parent and for bug? for example it could be caused by
for both, and outgoing link the same type - unblocks. what do u think?

<details><summary>A</summary>

A: `^123` in the links of a task says that it came from task 123; it orders nothing. `--cause` writes it,
   `tf list --link '^123'` and `tf context` find it. A question of a plan names its cause in its text, and
   the hook sends one without it back to the agent before the owner sees it. Committed in 0b02fd1.

   The old links were converted once, by the agent: 36 questions and 14 bugs, here and in `swaps`.

   Deploy: `tf update`, `tf live restart` once no background agent works, a new Claude Code session.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/caused-by-links?expand=1

</details>

## [done] answers to a background agent are not written
`1798462065` `!bug` `ui` `cli` `dynamic-plan-mode`\
`^1798450499`\
`f77d8a78-4e96-4783-b49f-37146e8d2035` `@7b2dd7a`

A question that an agent of the live asks in plan mode comes through `tf host`, which always says
`permission_mode: default`. The live takes it for a question about the session, and `tf plan commit`
leaves its answer out. So the answers of the owner are lost for every plan of a background agent.

<details><summary>A</summary>

A: The answers given to a background agent while it plans are written with the plan. `tf host` cannot say
   the permission mode, so its questions counted as ones about the session (since 1798450499); the live
   now knows by itself that the agent plans. Committed in 7b2dd7a.

   The owner chose: close, commit, push, merge into main and push.
   Pull request: https://github.com/blitzarx1/tf/compare/caused-by-links?expand=1

</details>

## [done] which links should such a question get?
`1798462069` `!question` `format` `cli` `skill`\
`^1798450499`

p1: You ask for a parent and an outgoing `unblocks` link. Most questions are about one task, so the
parent and the task they unblock are the same one. Which links should such a question get?

* Only the parent (Recommended): The question hangs after its task, as it does while I plan. It gets
  an `unblocks` link only to another task: a new one of the plan that waited for the answer. No
  arrows in a circle.
* Both links: Task -> question (caused by) and question -> task (unblocks). It says everything, but
  every question draws two opposite arrows with its task.

<details><summary>C</summary>

C: Both links

</details>

## [done] what happens to the links that exist?
`1798462068` `!question` `format` `cli` `skill`\
`^1798462063`

p1: What should happen to the links that exist: 33 question tasks (29 here, 4 in swaps) and 15 bugs?

* Convert both (Recommended): Once, by me. Questions: by the rule you choose above. Bugs: I read
  each one and turn `<` into `^` where that task caused the bug; the plan lists every link.
* Only the questions: The bugs keep their `<` links; only new bugs get `^`.
* Only new ones: Nothing in tf.md is changed; the questions you see now stay without a parent.

<details><summary>C</summary>

C: Convert both (Recommended)

</details>

## [done] which tasks may have a `caused by` link?
`1798462067` `!question` `format` `cli` `skill`\
`^1798462063`

p1: Which tasks may have a `caused by` link?

* Any task, used for two (Recommended): The cli accepts `^` on every task. The skills tell the agent
  to write it for questions and bugs. A follow-up task could use it later with no change of the
  format.
* Questions and bugs only: The cli refuses it on any other task. Stricter, but changing the type of
  a task can then make its link wrong.

<details><summary>C</summary>

C: Any task, used for two (Recommended)

</details>

## [done] the session log shows every `tf` command, folded
`1798450328` `ui` `cli`\
`<1798195586` `<1798206514`\
`f77d8a78-4e96-4783-b49f-37146e8d2035` `@a6c8069`

The log of the session view always shows when the agent calls the `tf` cli: the command, and its
output as a code block that folds.

Why: we should see all the `tf` commands the agent runs, to debug the usage of tf and to improve it,
so that fewer tokens are spent.

<details><summary>A · A</summary>

A: Original wording: in log always show when agent call the `tf` cli command with its collapsible
   output as a code block; we should see all the `tf` commands agent does for debug and improvement
   of tf usage for reducing amount of spend tokens

A: The log of a session lists every command of the agent that runs `tf`, with the size of its
   output. A click unfolds the command and the output, exactly what the model read. Other tool calls
   stay out.

   After a restart the live reads the transcripts again, so running sessions get their earlier
   commands too.

   Committed in a6c8069 on the branch `one-agent-per-session`; the owner chose "close, commit, push,
   merge into main and push". Merge request link:
   https://github.com/blitzarx1/tf/compare/one-agent-per-session?expand=1

   Deploy: `tf update`, then `tf live restart` once no background agent works, and reload the page.

</details>

## [done] answered questions are kept as question tasks
`1798450499` `ui` `cli` `format` `skill` `dynamic-plan-mode`\
`<1798191992` `<1798194427` `<1798211266` `<1798450331`\
`f77d8a78-4e96-4783-b49f-37146e8d2035` `@cc6a521`

The answered questions of a plan disappear from the page after `start implementation`. They are
preserved in `tf.md` as tasks of the type `!question`: the title, the description, the status and
the filter of the live page are there already.

Today the answers go to a follow-up note (`C:`) of the goal task. With question tasks this mechanic
is not needed: remove it, and turn the questions that are in such notes now into question tasks.

<details><summary>A · A</summary>

A: Original wording: now answered questions in plan mode are disappearing afte start implementation.
   we need to preserve them in tf.md we have all the machinery for it: task type, title,
   description, even filter for them in tf live... why do we drop them?

   Now existing questions are stored in follow ups, with the new approach we do not need them and
   this mechanic. Remove the mechanic and extract current questions follow upds into questions
   tasks.

A: `tf plan commit` writes every answered question as a `[done]` `!question` task: the question and
   its options, the answer as its `C:`, the tags of the task it is about, and a `<` link of that
   task. It stays in the session on the page after the start of the implementation. The `C:` note on
   the goal is gone.

   The old answers were extracted once, by a script that is not in the repository: 29 questions of
   this project (3 of them of this session) and 4 of `~/dev/exness/swaps`. The words are the same as
   before.

   Note: a question asked outside plan mode, and one with no answer, is not written. The new text of
   the skills needs a new Claude Code session.

   Committed in cc6a521 on the branch `one-agent-per-session`; the owner chose "close, commit, push,
   merge into main and push". Merge request link:
   https://github.com/blitzarx1/tf/compare/one-agent-per-session?expand=1

   Deploy: `tf update`, then `tf live restart` once no background agent works, and reload the page.

</details>

## [done] a session shows its tokens and its run time
`1798453733` `ui` `cli`\
`<1798195586`\
`f77d8a78-4e96-4783-b49f-37146e8d2035` `@a6c8069`

Statistics of each session that grow while it runs: the tokens and the time it ran, each as the
total, the planning and the implementation.

They are shown on the session card and in the header of the session view.

<details><summary>A · A</summary>

A: Original wording: inremental statistics per session. tokens, time run sliced by of total,
   planning and implementation

   should be displayed in session card and in the `header` of session view

A: The session card has a line such as `12m · 1.9M tokens`; the session view has a table: total,
   planning and implementation, each with the time, the new input, the cached input and the output.

   * the numbers are read from the transcript, those of the subagents too, and grow while the
     session runs;
   * the time the agent waited for the owner is not counted.

   The token counts of two real transcripts were the same as an independent count.

   Committed in a6c8069 on the branch `one-agent-per-session`; the owner chose "close, commit, push,
   merge into main and push". Merge request link:
   https://github.com/blitzarx1/tf/compare/one-agent-per-session?expand=1

   Deploy: `tf update`, then `tf live restart` once no background agent works, and reload the page.

</details>

## [done] `plan` offers open terminals, last used first
`1798453063` `ui` `cli` `skill`\
`<1797603623` `<1798225696` `<1798450330`\
`f77d8a78-4e96-4783-b49f-37146e8d2035` `@a7b9659`

Every press of `plan` creates a new agent session. It should offer the list of the sessions that are
open in a terminal to choose from, stick to the terminal session that was used last, and recommend
it as the first one.

A click on `plan` also creates the session on the page right away and focuses it. While it is not
synced with the real agent session yet, a placeholder stands there, with the focus.

<details><summary>A · A</summary>

A: Original wording: plan action: should advice list of opened session in terminal to choose from.
   right now it creats new session evevery time i press plan. it should try to stick to the latest
   used terminal session and recommend it top1

   Also clicking plan shoul create session right away and focus it. Even if it is not synced with
   the real session, just create placeholder with focus.

A: A click on `plan` lists the terminal sessions that wait for work, the last used first, then `new
   session in the background`. With none waiting it starts in the background at once. The session is
   on the page and focused right away, marked `waits for the terminal` until its agent speaks.

   Note: a terminal where tf was never used does not wait and is not in the list. A real Claude in a
   terminal that takes a play was not tried, only a stand-in.

   Committed in a7b9659 on the branch `one-agent-per-session`; the owner chose "close, commit, push,
   merge into main and push". Merge request link:
   https://github.com/blitzarx1/tf/compare/one-agent-per-session?expand=1

   Deploy: `tf update`, then `tf live restart` once no background agent works, and reload the page.

</details>

## [done] the resume command opens a second agent
`1798453990` `!bug` `ui` `cli`\
`<1797843336` `<1798209370` `<1798450329` `^1798035982`\
`f77d8a78-4e96-4783-b49f-37146e8d2035` `@06ae085`

A click on the session id copies a command such as `cd '<project>' && TF_AGENT_RUN=<n> claude
--resume <session>`. Run in a terminal while the agent of the live still works, it opens the same
conversation a second time: Claude Code says "This conversation is also open in another terminal,
and the two can't see each other's work".

The command should open the exact session the agent of the live uses, without terminating its work.
One way to it: switch the work from the live to the terminal fully, so that there is never a second
agent.

<details><summary>A · A</summary>

A: Original wording: open the latest screenshot: this is what i see when i call command copied by
   clicking the session id. for example \'cd \'/Users/dmitrii.samsonov/dev/tf\' &&
   TF_AGENT_RUN=1798452944 claude --resume a993a36e-22d7-4d0e-a8e0-1f3ae4593832\'

   It should open the session without terminating its work.

   Advice what to do. maybe it is better to switch the work from live to terminal fully, without
   second agent usage... i just don understand why 2 agents? i thought by id i open the exact
   session the live agent used...

A: The page copies `tf resume <session>`, and only one agent has the conversation.

   Root cause: the copied line was `claude --resume <id>` also while the live's own `claude -p`
   worked on that conversation, so two processes wrote one transcript.

   * `tf resume` asks the live to end its agent, with the programs that agent started, waits until
     it is gone and opens the session in the terminal, in the mode it had;
   * work that was cut goes on by itself; the step that ran at that moment is done again;
   * a session that is open in another terminal is refused.

   Checked with a real Claude Code session: one process had it, and it went on to its plan.

   Committed in 06ae085 on the branch `one-agent-per-session`; the owner chose "close, commit, push,
   merge into main and push". Merge request link:
   https://github.com/blitzarx1/tf/compare/one-agent-per-session?expand=1

   Deploy: `tf update`, then `tf live restart` once no background agent works, and reload the page.

</details>

## [done] the type filter has a chip for a plain `task`
`1798450531` `ui`\
`<1798203506` `<1798211266`\
`f77d8a78-4e96-4783-b49f-37146e8d2035` `@99c913a`

The row of the type chips can filter bugs, questions and jobs, and has no chip for a plain task. Add
the missing `task` chip.

<details><summary>A · A</summary>

A: Original wording: add filter for `task` type in tf live. it is missing now

A: The row of the types in the filter starts with a chip `task`: a plain task, with no type of its
   own.

   Committed in 99c913a on the branch `one-agent-per-session`; the owner chose "close, commit, push,
   merge into main and push". Merge request link:
   https://github.com/blitzarx1/tf/compare/one-agent-per-session?expand=1

   Deploy: `tf update`, then `tf live restart` once no background agent works, and reload the page.

</details>

## [done] how does a live session open in your terminal?
`1798450329` `!question` `ui` `cli`\
`^1798035982`

Task 1798453990 (two agents): how should a session of the live open in your terminal? Today the live
runs its agent as a background `claude -p`, and the copied `claude --resume` starts a second process
on the same conversation. That is why you see 2 agents.

<details><summary>C</summary>

C: Hand over to terminal (Recommended)

</details>

## [done] what does `plan` do when terminals are open?
`1798450330` `!question` `ui` `cli` `skill`\
`^1797603623`

Task 1798453063 (`plan` offers terminal sessions): the live can hand work only to a terminal session
that listens, that is one where tf was used (`tf session wait` runs there). What should a click on
`plan` do?

<details><summary>C</summary>

C: List, last used on top (Recommended)

</details>

## [done] which answered questions become `!question` tasks?
`1798450331` `!question` `ui` `cli` `format` `skill` `dynamic-plan-mode`\
`^1798036576`

Task 1798450499 (answered questions as tasks): 26 answered questions are in notes of this project
and 4 in `~/dev/exness/swaps`. Which ones should I turn into `!question` tasks and remove from the
notes?

<details><summary>C</summary>

C: Both projects (Recommended)

</details>

## [done] live: a graph of the tags
`1798450581` `ui` `graph`\
`<1798449930` `<1798203764` `<1798450582` `<1798450583` `<1798450584` `<1798450585` `<1798450586`\
`a993a36e-22d7-4d0e-a8e0-1f3ae4593832` `@fe41360`

A tree graph of the tags: a metagraph where the nodes are tags. The card of a node on the right
sidebar has the name of the tag, its description and the number of tasks in the tag. The node shows
this number too.

<details><summary>A</summary>

A: The live page has a tab `tags`: the graph of the tags, a tree of columns for each project.

   * the card of a tag has the number of its tasks; the right sidebar shows its name, that number,
     the project and the description;
   * an arrow goes from a tag to another when a task of the first blocks a task of the second; a tag
     that both tasks have makes none. The columns go by the longest chain; in a loop the tag with the
     older task stands first and the other arrows go backward;
   * everything is counted from the tasks the filters let through;
   * a click keeps the tag and the ones it is joined to lit.

   The graph is built in `live/src/tags.rs`. Tests pass, and the tab was checked in a browser on a
   copy of the tasks; the switch to `tree` for a focused task has only a test.

   Committed in fe41360 on the branch `live-tags-graph`; the owner chose "close, commit, push, merge into
   main and push". Merge request link:
   https://github.com/blitzarx1/tf/compare/live-tags-graph?expand=1

   Deploy: run `tf update`, then `tf live restart`, and reload the open page.

   Note: the places of the tags follow from the tasks, so a card is not dragged; only the zoom and
   the pan are kept.

</details>

## [done] what makes the tree of tags?
`1798450582` `!question` `ui` `graph`\
`^1798450581`

Task 1798450581: what makes the tree of tags? Nothing in tf says that one tag is under another, so a
rule has to derive it. Tags of this project share tasks a lot (33 pairs of 13 tags); links between
tasks, lifted to their tags, give 80 edges, 66 of them in both directions, so that is no tree.

<details><summary>C</summary>

C: the task tree should appear naturallyh from the connections of the tasks inside tags. i
   understand that this is not a tree, that we have arrows which are going backwards. lets just use
   tree layout, no problem with arrows going backward. the layout is formed by true tree levels. if
   there are no true tree, the level can be chosen as parent by the oldest task in tag. ask
   questuins on details if needed

</details>

## [done] how should the tags graph treat projects?
`1798450583` `!question` `ui` `graph`\
`^1797603642`

Task 1798450581: the live page shows every project, and a tag such as `cli` may exist in several.
How should the tags graph treat projects?

<details><summary>C</summary>

C: A tree per project (Recommended)

</details>

## [done] which tasks does the number on a tag count?
`1798450584` `!question` `ui` `graph`\
`^1798450581`

Task 1798450581: which tasks does the number on a tag count, and what do the filters of the page do
in the tags graph?

<details><summary>C</summary>

C: Only the filtered tasks

</details>

## [done] in which column of the graph does a tag stand?
`1798450585` `!question` `ui` `graph`\
`^1798450581`

Task 1798450581: in which column does a tag stand? With all tasks of this project 12 of the 13 tags
are linked in loops, so I need the exact rule. In both options an arrow goes from tag A to tag B
when a task of A blocks a task of B, and the arrows that do not fit just go backward.

<details><summary>C</summary>

C: Longest chain

</details>

## [done] do tags connect when both tasks have both?
`1798450586` `!question` `ui` `graph`\
`^1798450581`

Task 1798450581: a task tagged `live cli` blocks another task tagged `live cli`. Does that connect
the two tags?

<details><summary>C</summary>

C: No, only a change of area (Recommended)

</details>

## [done] every tag has a description of 10 to 30 words
`1798449930` `format` `cli` `skill` `ui`\
`<1797427479` `<1798206057` `<1798449931` `<1798449932`\
`8a109bd4-ea3e-4b42-8f82-a2b95982d939` `@c74948d`

The agent formulates a summary description for each tag, 10 to 30 words long. The descriptions are
searchable in the search of the tags.

Every time a task is added to a tag, the agent checks the description of the tag for correctness.
When the task does not match the description, the agent makes a separate tag for the task.

<details><summary>A · A</summary>

A: Original wording: tags description: agent formulates summary description for the tag 10 - 30
   words. searchable in tags search. on every addition task to tag agent check the summary for
   correctness. if the task does not match description it creates separate tag for the task; the
   next task is blocked by it; the next task: tree graph of tags. (metagraph where nodes are tags,
   and node`s card on the right sidebar has tag name and description)

   Also the tag's card should show the number of tasks in the tag. the tags node also should have
   this number

A: Each tag has a description of 10 to 30 words in `.tf/tags.md`, beside `tf.md`.

   * `tf tags` lists the tags with the number of their tasks and what each means, `--search` finds
     one by its name or its description, `tf tags set` writes a description and checks its length;
   * `tf new --agent`, `tf prepare`, `tf plan add` and `tf plan prepare` print the descriptions of
     the tags they write, and refuse nothing; the skills tell the agent to compare the task each time;
   * the tag box of the live page searches the descriptions, the hover of a tag shows them;
   * the 13 tags of this project are described.

   Tests pass, and the search, the hover and the reload were checked in a browser; the hover in the
   details of a task was not.

   Committed in c74948d on the branch `tag-descriptions`, pushed and merged into `main` (the option
   "close, commit, push, merge into main and push"). Merge request link:
   https://github.com/blitzarx1/tf/compare/tag-descriptions?expand=1

   Deploy: run `tf update`, then `tf live restart`, to get the command and the new live page.

</details>

## [done] where do the tag descriptions live?
`1798449931` `!question` `format` `cli` `skill` `ui`\
`^1798449930`

Task 1798449930: where do the tag descriptions live? `tf.md` is a flat list of tasks with no
sections, and tags are not registered anywhere today. A description is written by an agent, so it is
a source and not a cache: it cannot go only to `.tf.db`.

<details><summary>C</summary>

C: `.tf/tags.md` (Recommended)

</details>

## [done] how strict is the cli about undescribed tags?
`1798449932` `!question` `format` `cli` `skill` `ui`\
`^1797417985`

Task 1798449930: how strict is the cli when an agent (`--agent`, `tf prepare`, `tf plan`) gives a
task a tag that has no description? Whether a task fits a description is always the judgement of the
agent; the cli can only check that a description exists and has 10 to 30 words.

<details><summary>C</summary>

C: Print and remind (Recommended)

</details>

## [done] the link under the task counts says the reverse
`1798449378` `!bug` `ui`\
`^1798448138`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@e2786dc`

The words `all` and `matched` are the wrong way round. When nothing is hidden, the link is expected
to offer the hiding, in other words to show only the matched tasks, so it should say `matched`. Now
it says `all`.

<details><summary>A</summary>

A: Original wording: bug: all/matched should be reversed. when nothiing is hidden we expect this
   button to hide, in other words show only matched so it should say matched, now it says all

A: The link names what a click draws: `matched` while every task is drawn, `all` while only the
   matched ones are.

   The cause: `show_link` in `live/src/app.rs` wrote the current state, as the plan of `1798448138`
   had said.

   Committed in e2786dc on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] a focused session has the border of a focus
`1798449059` `ui`\
`<1798191991`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@a9004d0`

When a session is focused, not only its tasks have the focused border: the card of the session is
highlighted with it too, so that the list of the sessions shows which one is in focus.

<details><summary>A</summary>

A: Original wording: when session is focused, it should also have focused border, not only its tasks
   but the card of session should also be highlighted.

A: The card of a focused session has the golden border of its tasks, and loses it with them: after
   a pan, a zoom by hand or another selection.

   * While it is focused the gold is over the frame of a card that waits for the owner.
   * The rule is `focused_session` in `live/src/app.rs`: of two sessions with one id (a running one
     and one of the history) only the one in focus has the border.

   Committed in a9004d0 on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] a link switches between all and matched tasks
`1798448138` `ui`\
`<1798023786`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@d025dbb`

The row with the buttons `all` and `match` goes. In its place a text link under the line of the task
counts says `matched` or `all`, by the state, and a click switches it. The first row is free then,
and the true filters stand apart, to the eye and in their meaning, from the switch that says whether
the tasks they leave out are drawn.

<details><summary>A · A</summary>

A: Original wording: lets move `match` button as a link text saying `matched/all` depending on the
   state, and put it under the tasks counts. this way we can remove the first row and visually and
   logicalle separate true filters, from all and match modes

A: The row with `all` and `match` is gone. A link under the task counts says `all` or `matched`,
   what is drawn now, and a click switches it (`show_link` in `live/src/app.rs`).

   Committed in d025dbb on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] the time filter has preset chips
`1798446574` `ui`\
`<1798229089` `<1798446575` `<1798446576`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@c5fbcdc`

Chips below the two sliders of the time filter: `today`, `yesterday`, `last 7d`, `last 30d`. A click
on one sets the sliders to the places of that interval, so that the usual ones need no drag. The
days are UTC days.

<details><summary>A · A</summary>

A: Original wording: time filters presets: today, yesterday, last week, last month; chips below the
   sliders which set the sliders to corresponding locations

A: The chips `today`, `yesterday`, `last 7d` and `last 30d` stand under the interval of the time
   filter. A click sets both sliders, a click on the one that is on takes the limits off.

   * The days are UTC days; `last 7d` and `last 30d` hold today.
   * All but `yesterday` have no end, so a new task keeps appearing.
   * The intervals are `PRESETS` in `live/src/model.rs`.

   Committed in c5fbcdc on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] which days do `last week` and `last month` cover?
`1798446575` `!question` `ui`\
`^1798446574`

Time presets: which days do `last week` and `last month` cover?

<details><summary>C</summary>

C: last 7 days and last 30 days (lets rename button accodrincgly last 7d, last 30d)

</details>

## [done] where does a day of the time presets start?
`1798446576` `!question` `ui`\
`^1798229089`

Time presets: where does a day start? The line under the sliders shows UTC today.

<details><summary>C</summary>

C: everything in utc. all times should be in utc in all intefaces

</details>

## [done] the times in the session log are in UTC
`1798448981` `ui`\
`<1798195586`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@d1c6d6e`

Owner's words: everything in utc. all times should be in utc in all intefaces

also explicitly add <time> UTC in the end for every time in the interface

<details><summary>A</summary>

A: The times in the log of a session are in UTC, and every time ends with `UTC`, both ends of the
   interval of the time filter too.

   `model::utc` in `live/src/model.rs` writes the sign, so no caller can leave it out. The log was
   the only place with a local time. `AGENTS.md` has the rule now, under `## times`.

   Committed in d1c6d6e on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] a link button scales to the full cones
`1798447447` `ui` `graph`\
`<1798447446`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@e953c32`

Owner's words: also show buttons near the ghost task car, `scale` (scale to show full tree), `scale
to task` (scale to show the ghost task on the screen in the tree); after this type of scaling, focus
stays

Then, in place of the ghosts: the crossed arrows on the link, for the full upper and lower cone
(`1798447446` has the words).

<details><summary>A</summary>

A: Beside the arrow, a button with crossed arrows scales the view to the full upper and lower cone
   of the focused or selected tasks, cut by the filters as with space.

   The focus stays after both buttons, and a task that was only selected stays only selected.

   Committed in e953c32 on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] a link button scales to its hidden task
`1798447446` `ui` `graph`\
`<1798447445`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@e953c32`

Owner's words: maybe we can sho a task ghost on the left side of the screen (dashed style), to show
that it exists somehwere on the left/rigth but not visible in the tree now

Then, in place of the ghosts: ok, lets do more general aproach. lets do the same for any opened
task. but instead ghost tasks lets use links whiuch we see coming from them. lets add two small
button on the links (some neutral icons) one to scale to task and one to scale. maybe we can use <-
/ -> (depending on upper or lower cone of the hidden task) and 'crossed double-sided arrows' for
scaling to full upper and lower cone. the requirement to save focus stays.

An opened task is a focused or a selected one.

<details><summary>A</summary>

A: A link of a focused or selected task whose other card is out of the view has an arrow button
   where it leaves the screen: `←` to a task that blocks it, `→` to one it blocks.

   * A click scales the view until both cards are on the screen.
   * The pointer on it shows the hidden task in the right bar.
   * The places are counted in the new `live/src/exits.rs`; buttons that would overlap are pushed
     apart along the side, so with many links some stand beside their line.

   Committed in e953c32 on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] a generation of a focus is a column, not a link
`1798447445` `!bug` `ui` `graph`\
`<1798447448` `<1798447449` `^1798444410`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@509d93e`

Owner's words: check last 2 screenshot. this are actual and expected. i see much more than 3
generation on task focus, while i expect to see 3 past and 3 future genreations. please check and
fix

A focused task whose direct blocker stands many columns away shows up to 19 columns in place of 3 on
each side. A generation is to be a column of the tree.

<details><summary>A</summary>

A: A focus shows the task with 3 columns of the tree on each side.

   Root cause: the view was fitted to the tasks at most 3 links away. A card stands in the column of
   its longest chain of blockers, so one link may cross many columns: 3 links back from `1798445672`
   reached 19 of them.

   The fix is `focus_bounds` in `live/src/app.rs`: a task counts only when its card is within the
   columns too. The ghost cards of the questions above were replaced by the buttons on the links
   (`1798447446`).

   Committed in 509d93e on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] which tasks get a ghost card in a focus?
`1798447448` `!question` `ui` `graph`\
`^1798444410`

Ghost cards (p2): a focus will show 3 columns on each side, and a linked task further away gets a
dashed ghost at the left or right side of the screen. Which tasks get a ghost?

<details><summary>C</summary>

C: Direct links of the focused task (Recommended)

</details>

## [done] when are the ghost cards shown?
`1798447449` `!question` `ui` `graph`\
`^1798444410`

Ghost cards (p2): when are the ghosts shown?

<details><summary>C</summary>

C: Focused or selected (Recommended)

</details>

## [done] a session loses its focus when its status changes
`1798445672` `!bug` `ui` `dynamic-plan-mode`\
`<1798444828` `^1798191991`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@a77c21c`

A click on a session card focuses the session: the right bar shows it and its tasks are focused.
When the session changes its status, both are lost. They must stay: the session is followed through
the changes of its status, and so are its tasks.

<details><summary>A · A</summary>

A: Original wording: when session changes status it looses focus on the session card and looses
   `focus` for tasks

A: A focused session stays in the right bar and its tasks stay focused through every change of its
   status.

   Root cause: the page remembered the session by its id, and the id changes when the plan of a
   session with no task yet is approved or saved, or when the agent of a play starts with another
   first task.

   * The page finds the session by its Claude Code session then (`successor` in `live/src/app.rs`),
     among the running ones, then the saved plans, never in the history.
   * When the proposals become tasks, the tasks are focused and the view flies to them; after a pan
     they are only selected.

   Committed in a77c21c on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

   Note: a single proposed card that was focused by itself, not through its session, still loses
   the focus when the plan is written.

</details>

## [done] the tree view has only the horizontal layout
`1798445613` `ui` `graph`\
`<1797427477`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@b0a9e02`

The owner's words: lets remove vertical tree layout, leave only the horizontal, and remove config to
switch them

The levels of the tree view always go left to right. The switch in `visual` goes, with the code that
serves the other direction.

<details><summary>A · A</summary>

A: The tree view is always drawn left to right; the row `layout` of `visual` is gone, and so are the
   vertical branches of `live/src/app.rs` and `route_vertical` of `live/src/route.rs`.

   Committed in b0a9e02 on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit and push the branch".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: after the merge into `main`, `tf update`, then `tf live restart`, and reload the open
   page.

   Note: cards arranged while the layout was vertical keep their places; `r` lays the tree out
   again.

A: Follow-up: merged into `main` and pushed, as the owner asked.

</details>

## [done] the view follows a focused task whose card moves
`1798444828` `ui` `graph`\
`<1798030828` `<1798444596` `<1798444413`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@055b4e0`

When a task is focused and its card changes its place, because the trees are ordered again or
because the task gets new links, the view of the focus follows it to the new place.

When the owner pans or zooms away by hand the view does not follow: the task is left selected and is
no longer focused. When it is focused again, the view follows it again.

<details><summary>A · A</summary>

A: Original wording: when task is focused and changes the location, due to tree reordering, or it is
   connected with new links and changes place the focus view should follow it

A: When the card of a focused task moves, the view flies to it again.

   * A pan or a zoom by hand, space, `r` and Esc end the focus and leave the task selected.
   * A clicked session keeps its summary in the right bar after a pan.
   * Only in the tree view, not in a replay, and not with the `fit` box on, which follows the cards
     itself.

   Committed in 055b4e0 on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] trees are ordered by their root, the newest first
`1798444596` `ui` `graph`\
`<1798207082` `<1798444411` `<1798444412`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@055b4e0`

Inside the section of a project in the tree view the trees are ordered by the id of their root (its
date and time), descending. A tree with several roots is ordered by the largest id of them. So a new
task appears at the top of the section of its project.

<details><summary>A · A</summary>

A: Original wording: new trees ordering inside project section: make trees in the section be ordered
   by the root id (datetime) desc. if multiple roots order by max id. to make new tasks appear at
   the top of the project section

A: The trees of a project go by their root, the newest first, in the first layout and in a kept one.

   * The root is the leftmost task, which nothing blocks: a new task with no links goes to the top,
     one linked to an old task stays in the tree of that task.
   * A new tree takes its place in the order at once, also under a filter; the trees already there
     are sorted only on the whole picture.
   * A tree dragged out of the order goes back, and the others stay. One that is still in the order
     stays where it was dropped.

   Committed in 055b4e0 on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

   Note: when the trees are sorted again, the loose gaps the owner left between them close.

</details>

## [done] a focus shows three generations on each side
`1798444410` `ui` `graph`\
`<1798030828`\
`da69465b-410b-4d0b-a06c-79348db05b3a` `@055b4e0`

The view that flies to a focused task shows a small part of its cones: 6 generations around the
task, that is 3 of its back cone (what blocks it), the task itself, and 3 of its forward cone (what
it blocks). Now it is 10 on each side.

<details><summary>A · A</summary>

A: Original wording: Make N for the focused view equall to 6, meaning only 6 generations to be
   present in the screen (3 back cone, 1 the task, 3 forward cone)

A: A focus fits the task with its cones up to 3 generations on each side, in place of 10. The slider
   `focus generations each side` of `visual` changes it.

   Committed in 055b4e0 on the branch `focus-generations-and-tree-order`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/focus-generations-and-tree-order?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

   Note: a generation is a link, not a column: a direct blocker that stands several columns away is
   still taken into view.

</details>

## [done] what is the root whose id orders a tree?
`1798444411` `!question` `ui` `graph`\
`^1798203301`

Task 1798444596 (order of the trees): what is the root whose id orders a tree? In the tree view the
leftmost tasks are the ones nothing blocks. Agents link most new tasks to older done ones, so such a
task joins an old tree, and that tree keeps its old place if the leftmost task decides.

<details><summary>C</summary>

C: Leftmost task (Recommended)

</details>

## [done] when does the new order apply to placed trees?
`1798444412` `!question` `ui` `graph`\
`^1798207082`

Task 1798444596 (order of the trees): the page keeps the places of the cards as you left them. When
does the new order apply to trees that already have a place?

<details><summary>C</summary>

C: Always (Recommended)

</details>

## [done] does the view fly back after you move away?
`1798444413` `!question` `ui` `graph`\
`^1798444828`

Task 1798444828 (the view follows a focused task): you focus a task, then pan or zoom away by hand
while the task stays focused. Its card then moves. Should the view fly back to it?

<details><summary>C</summary>

C: lets not follow in this case, just leave the task selected and not focused. when it is focused
   again, then follow

</details>

## [done] highlight the syntax of tf.md in emacs
`1798444276` `emacs` `format`\
`<1798110404` `<1798211266` `<1798035981` `<1798195585` `<1798444277` `<1798444278`\
`621409bd-73f3-4673-88d2-5d0eb6657a6c`

configure emacs integration (now in .config/emacs/init.el) to correspond with the current version of
the syntax of tf.md files

The repository to change is `~/.config/emacs`.

<details><summary>A</summary>

A: `~/.config/emacs/init.el` highlights the current syntax of `tf.md`: the status words, the type
   chips, the run counter, the session and the commits. Headings are no longer marked as too long.

   Committed in 5216ebb of `~/.config/emacs`, on the branch
   `highlight-the-current-syntax-of-tf-md`, pushed and merged into `main` (the owner chose close,
   commit, push and merge). The earlier uncommitted changes of `init.el` are in 627a3f5. There are no
   commit chips: `tf done --commit` takes only commits of the repository of this `tf.md`.

   Merge request link:
   `https://github.com/blitzarx1/.config-emacs/compare/highlight-the-current-syntax-of-tf-md?expand=1`

   Checked in Emacs 31.1 in batch mode, on a sample and on this file.

   Deploy: restart Emacs.

   Note: `~/.config/emacs/.tf/tf.md` is still in the old emoji format, so its tasks have no status
   colors.

</details>

## [done] where does the emacs highlighting task go?
`1798444277` `!question` `emacs` `format`\
`^1798444276`

Where should the task p1 (highlight the current syntax of tf.md in the emacs config) be written?
~/.config/emacs has its own .tf/tf.md, but it isn't registered in the tf index and is still in the
old emoji format (7 done tasks).

<details><summary>C</summary>

C: dev/tf (Recommended)

</details>

## [done] what happens to the open changes of `init.el`?
`1798444278` `!question` `emacs` `format`\
`^1798444276`

~/.config/emacs/init.el has uncommitted changes on main that aren't part of this task:
compilation-max-output-line-length, line numbers in prog-mode, the dumb-jump xref hook and ediff.
What should I do with them?

<details><summary>C</summary>

C: Commit them first (Recommended)

</details>

## [done] the server resets a request that it refuses
`1798239619` `!bug` `cli` `ui`\
`<1797603623`\
`ba92928d-3836-4207-bdb8-f31c929da8a3` `@4c5ec82`

`only_this_server_and_its_own_page_are_answered` and
`a_play_nobody_takes_starts_the_agent_and_gives_the_line_that_resumes_it` fail now and then, more
often under load. The first shows a bug of the server: a refused request may end in a reset
connection and not in the 403.

<details><summary>A</summary>

A: Done in 4c5ec82 on the branch `live-refusals-and-unstable-tests`: the server reads the body of a
   request before it answers 403 or 405, so the answer always arrives.

   The second test was wrong, not the server: it resumed an agent that could still be planning. It
   waits for all three to end now.

   Under load (12 at a time, 180 runs) the tests failed 28 and 79 times before, and never after.

   Note: a body over the limit (413) is still not read, so that client may see a reset connection.

   Deploy: `tf update`, then `tf live restart`.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/live-refusals-and-unstable-tests?expand=1

</details>

## [done] `tf plan` with `-` says why there is no plan
`1798239620` `!bug` `cli` `dynamic-plan-mode`\
`^1798036576`\
`ba92928d-3836-4207-bdb8-f31c929da8a3` `@70e328d`

After a restart of the live server its plans are gone, and `tf plan discard -` fails with `400: bad
session id`. It should say that the live has no plan of this session and what to do. To forget a
plan that is not there is no failure.

<details><summary>A</summary>

A: Done in 70e328d on the branch `live-refusals-and-unstable-tests`: every `tf plan` command with
   `-` says that the live has no plan of this session, why, and to propose it again. `discard`
   prints `no plan to forget` and succeeds.

   The command itself was not broken: the live had been restarted a second before.

   Deploy: `tf update`, then `tf live restart`.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/live-refusals-and-unstable-tests?expand=1

</details>

## [done] `save as plan` looks like a hook error
`1798229480` `!bug` `cli` `dynamic-plan-mode`\
`^1798225694`\
`ba92928d-3836-4207-bdb8-f31c929da8a3` `@cbf48b8`

`save as plan` on the live page works, but the terminal of the planning agent shows it as a red
`Error: PreToolUse:ExitPlanMode hook error`, and says nothing of where the work goes on. It reads as
a failure and as a stalled implementation.

The terminal should say that the plan is saved, and that its implementation is started and followed
on the live page.

<details><summary>A</summary>

A: Done in cbf48b8 on the branch `saved-plan-is-no-hook-error`: both texts of the terminal say that
   the plan is saved and that it goes on in the background, on the live page.

   The implementation had not stalled: a background agent did it all the while.

   Note: the red `Error:` stays, Claude Code draws it for every refused call. A `PermissionRequest`
   hook was tried in an interactive terminal: no error, but it says `Rejected Claude's plan` and
   drops the words of tf, so the log could not tell a saved plan from a refused one.

   Note: `tf plan discard -` failed once with `bad session id`; not looked into.

   Deploy: `tf update`.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/saved-plan-is-no-hook-error?expand=1

</details>

## [done] live: a time range filter with two sliders
`1798229089` `ui`\
`<1798023786` `<1798203506` `<1798034365`\
`c9155fc1-13ec-4831-9214-7bff409f1e40` `@e38d928`

Time range filter for tasks in the form of 2 sliders in one row. It should be in the filters block
on the right side. The left slider is the start of the interval, the right slider the end of it. As
the left and the right border of the axis the first and the last task should be taken. The task id
is a timestamp in UTC.

Decided in the plan:

* it is one more filter: it fades with `all`, hides with `match`, narrows the search and the chips,
  and a change of it drops the selection;
* a slider at its border sets no limit there, so a new task is never left out by an untouched
  slider;
* the proposals of a plan have no time yet: they count as newer than every task.

<details><summary>A</summary>

A: Done in e38d928 on the branch `live-time-range-filter`: the row `time` with the two sliders and
   the interval in UTC under them.

   The hint is on the name `time` and not on the sliders: there it covered the interval while a
   slider was dragged.

   Deploy: `tf update`, then `tf live restart`.

   Note: two tests of the live server in `cli/`, which this work did not change, fail now and then:
   `only_this_server_and_its_own_page_are_answered` and
   `a_play_nobody_takes_starts_the_agent_and_gives_the_line_that_resumes_it`.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/live-time-range-filter?expand=1

</details>

## [done] a plan can be saved and implemented later
`1798204223` `ui` `cli` `skill` `dynamic-plan-mode`\
`<1798225696` `<1798225697` `<1798204224` `<1798204225` `<1798204226` `<1798204227`\
`d898c9eb-01d0-4e96-89c0-700573231648`

The approval of a plan gets a second option, `save as plan`, beside `start implementation`. The plan
is kept in the sqlite store for its set of tasks, so that later the owner selects the session and
presses `start implementation` right away. The sessions bar gets a new section, `planned`, with the
saved plans.

Status of a task in the live:

* `planning`: an agent proposes it in plan mode (what `planned` means today);
* `planned`: its plan is saved and ready to implement.

Isolation levels:

* plans may run in parallel without constraints, each task in one plan at a time;
* implementations may run in parallel only when their tasks and the cones these are blocked by do
  not intersect, and none is inside the cone of another; and one at a time in a repository.

When any task of a saved plan was changed, the plan can not be implemented and needs replanning.

This is documented, also in `tf-core-values`, so that the agents know what they gain from tf and use
it properly, instead of loading everything into the context and burning tokens.

<details><summary>A · A</summary>

A: Original wording: `save as plan` as option as alternative to `start implementation`

   Allows on the next iteration to select session and press start implementation right away -
   meaning that the plan would be taken from .sqlite store for the predefined set of tasks. this is
   a big feature. maybe need to decompose.

   New sessions section - planned.

   Isolation levels:
   * plans allowed to parallel run without constraints
   * implementation is allowed to parallel run if the plans and session tasks are not intersecting
     and there blocked by cones are not intersecting, and they are not inside each others cones

   If any of the tasks in the saved plan were changed - the plan can not be implemented and needs
   replanning.

   If any of the tasks in the saved plan were changed - the plan can not be implemented and needs
   replanning.

   Planned task status is for ready to implement and saved plans. New status planning which replaces
   the usage of planned status now.

   This should be documented and be in tf-core-values so agents are aware what benefits they get
   using tf. and use them properly not just blindly uploading everything ton context and burning
   tokens

A: Done, as the five tasks behind it: `planning` and `planned`, `save as plan`, the start of a saved
   plan, the parallel rules and the docs.

   Deploy: `tf update`, then `tf live restart`.

   Note: the test `only_this_server_and_its_own_page_are_answered` fails now and then with a reset
   connection, as it did before this work.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/context-levels-and-saved-plans?expand=1

</details>

## [done] what does `save as plan` do with the proposals?
`1798204224` `!question` `ui` `cli` `skill` `dynamic-plan-mode`\
`^1798020751`

p2, `save as plan`: a plan holds proposed tasks and reworked drafts. Keeping those only in
`~/.tf/.tf.db` contradicts the core value Local (`the db holds nothing about a task, deleting it
loses no task`). What should happen to them when you press `save as plan`?

<details><summary>C</summary>

C: Write tasks at save (Recommended)

</details>

## [done] how are two implementations kept apart?
`1798204225` `!question` `ui` `cli` `skill` `dynamic-plan-mode`\
`^1797498943`

p4, parallel implementations: tasks whose cones do not meet can still change the same files, and
today all sessions of one repository share one working tree and its checked out branch. How should
two implementations in the same repository be kept apart?

<details><summary>C</summary>

C: One per repository

</details>

## [done] may the same task be in two plans at once?
`1798204226` `!question` `ui` `cli` `skill` `dynamic-plan-mode`\
`^1797603750`

p4, `plans allowed to parallel run without constraints`: may the same task be in two plans at once?
Today a task of a running session is locked and has no play.

<details><summary>C</summary>

C: Different tasks only (Recommended)

</details>

## [done] how far does `save as plan` go?
`1798204227` `!question` `ui` `cli` `skill` `dynamic-plan-mode`\
`^1798204223`

The two tasks became seven pieces of work. How far should this session go after you approve the
plan?

<details><summary>C</summary>

C: All of it (Recommended)

</details>

## [done] the skills say what tf gives an agent
`1798225697` `skill` `docs` `context`\
`<1798206057` `<1798225695`\
`d898c9eb-01d0-4e96-89c0-700573231648` `@85e0761`

In `tf-core-values` and in the shipped skill: the levels of context, the index of the cli, the saved
plans and the parallel sessions, and what each saves.

<details><summary>A</summary>

A: Done in 85e0761: the section `what tf gives you` in the shipped skill `tf`, and `what tf gives an
   agent` in `tf-core-values`, by the three values.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/context-levels-and-saved-plans?expand=1

</details>

## [done] implementations go parallel only when tasks differ
`1798225696` `ui` `cli` `skill` `graph`\
`<1798225695` `<1797603750`\
`d898c9eb-01d0-4e96-89c0-700573231648` `@57b9b8c`

Plans run in parallel without constraints. An implementation starts only when its tasks and the open
tasks they are blocked by share nothing with the ones of every implementation that runs.

<details><summary>A</summary>

A: Done in 57b9b8c: a play starts its own agent when a session runs in the project, so plans go on
   side by side. An implementation is not started from the page beside one in the same repository, or
   one that shares a task or an open blocker with it (`held` in `cli/src/live.rs`).

   Note: a plan approved in the terminal is not stopped by this. A session whose agent went away holds
   its repository until `tf session end <goal>`.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/context-levels-and-saved-plans?expand=1

</details>

## [done] `start implementation` of a saved plan
`1798225695` `ui` `cli` `skill` `dynamic-plan-mode`\
`<1798225694`\
`d898c9eb-01d0-4e96-89c0-700573231648` `@f460c59`

The agent takes the plan from the store and implements it with no planning. When a task of the plan
was changed since it was saved, it can only be planned again.

<details><summary>A</summary>

A: Done in f460c59: `start implementation` of a saved plan starts an agent with `/tf -p <goal>` in the
   auto mode. A changed task makes the plan outdated: the button is off and the server refuses it.
   When the agent fails the plan waits again. `tf plan show <goal>` prints the plan and checks it.

   Note: checked with a fake agent; no real one has implemented a saved plan yet. A change of the code
   alone does not make a plan outdated: the agent is told to stop and ask.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/context-levels-and-saved-plans?expand=1

</details>

## [done] `save as plan` keeps an approved plan in the store
`1798225694` `ui` `cli` `skill` `dynamic-plan-mode`\
`<1798225693` `<1798191993` `<1798020751`\
`d898c9eb-01d0-4e96-89c0-700573231648` `@d2685b9`

A plan that waits has `save as plan` beside `start implementation`. The plan is kept in
`~/.tf/.tf.db` with its tasks, and its session stands in the section `planned`.

<details><summary>A</summary>

A: Done in d2685b9: `save as plan` writes the tasks to `tf.md` and keeps the text of the plan and a
   hash of each task in `~/.tf/.tf.db`; the plan stands in the section `planned`, with `plan again`
   and `discard`.

   Checked with a real Claude Code, headless: the turn stops with no further call of the model. An
   interactive terminal was not tried.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/context-levels-and-saved-plans?expand=1

</details>

## [done] `planned` is kept for saved plans only
`1798225693` `ui` `dynamic-plan-mode`\
`<1798191990`\
`d898c9eb-01d0-4e96-89c0-700573231648` `@3d7a3c2`

The state `planned` of the page, the cards a plan proposes, is called `planning`. The name `planned`
is free for the tasks of a saved plan.

<details><summary>A</summary>

A: Done in 3d7a3c2: the cards a plan proposes are `planning` (sky), `planned` (pink) is for the tasks
   of a saved plan.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/context-levels-and-saved-plans?expand=1

</details>

## [done] the agent loads its context step by step
`1798206057` `context` `cli` `skill`\
`<1798188273` `<1796901684`\
`d898c9eb-01d0-4e96-89c0-700573231648` `@c30107f`

The goal is to optimize the usage of the context and to leverage the cli.

Terms: a session in tf is a session of `tf live`. Several tf sessions can have the same agent
session id, when they are run in the same agent session.

The agent starts a tf session with an empty context and widens it by levels, all of it with the cli:

1. the headers of the tasks in both cones of the session tasks, used as an index from then on;
2. the headers of the tasks with the tags of the session tasks;
3. a fuzzy search over the task headers;
4. the headers of the project;
5. the whole index of `.tf`.

On every level the agent loads more of a task (the description, the comments, the notes of the
agent) only when it needs it, for example for a decision made in its implementation, and goes to the
next level only when the one before is not enough.

The fuzzy search is new in the cli. The cli and the live share the same search code, so that the
speed and the results are the same.

<details><summary>A · A</summary>

A: Original wording: agent uses `tf` cli inspecting tasks cones for additional context

   lets define terms. session in the context of tf is the session from tf live. on multiple tf
   session can have the same session id due to being run in the same agent session.

   agent should start tf session with empty context. first it loads only headers from task\'s both
   cones, using them as index in the future. If it needs more info on some implemenation decisions
   which were made it use loaded task headers to loaded other info on the task (description,
   comments, agent follow ups).

   the next level, if more context is needed, step - headers of the tasks of the tags from the
   session tasks. same mechanic if needed more info - description, etc

   next level - project headers.

   next level - the whole .tf index.

   all info loadingg should be done with tf cli.

   the goal of this is to optimize context usage and leverage cli functionality.

   I think we need to add fuzzy search for task headers for aggent to be able to do it as some
   intermediate step before uploading all tf index. and we need to reuse search code in cli and live
   mode to guarantee the same speed and results.

A: Done in c30107f: `tf context <id>... [--level cones|tags|project|all] [--limit N]` prints headers
   level by level, and a level leaves out the rows of the ones before it. `tf list --search` is the
   fuzzy search, from the new crate `search/` that the page uses too. Rules 1 and 9 of the skill `tf`
   and `tf-task` tell the agent to widen the context this way.

   Closed, pushed and merged into `main`, as the owner chose. PR link of the branch:
   https://github.com/blitzarx1/tf/compare/context-levels-and-saved-plans?expand=1

</details>

## [done] live: hide `plan` where it can not be used
`1798209308` `ui`\
`<1798202515`\
`fd3afaee-01e7-4e96-94df-0440d4ab06b2` `@beca92f`

Where the `plan` button can not be used it is faded today. Do not show it there at all.

<details><summary>A · A</summary>

A: Original wording: live: instead of fading the `plan` button where it can not be used, just do not
   show it

A: The `plan` button is not drawn where it can plan nothing; the line with the reason stays.

   The same holds for a multiselect with no task that can be planned.

   Committed in beca92f on the branch `status-and-type-are-separate`; the owner chose to merge into
   `main`, push and deploy.

   Merge request:
   https://github.com/blitzarx1/tf/compare/status-and-type-are-separate?expand=1

</details>

## [done] status and type are separate header properties
`1798211266` `!bug` `format` `cli` `ui` `skill`\
`<1798110404` `<1798203506` `<1798211267` `<1798211268` `<1798211269` `<1798211270` `^1797952707`\
`fd3afaee-01e7-4e96-94df-0440d4ab06b2` `@24195c8`

Several bugs were created today, but none of them is displayed as a bug in the live view. `[bug]` is
a transient status and not a type of the task: the type is lost as soon as the status changes.

The type has to be preserved. The status and the type are separate properties of the task header:

* the heading has the status: `[draft]`, `[todo]`, `[backlog]`, `[done]`, `[rip]`;
* the type is a chip after the id: `!bug`, `!question` or `!job`; a plain task has none;
* a job is a type too: it stays `[todo]`, last in the file, and no query for open tasks gives it;
* a card of the live page has the colour of the status and a mark of the type, in every status.

<details><summary>A · A</summary>

A: Original wording: i created several bugs today, but none of them displayed as bug in live. looks
   like they are some transient status and not task types, which should be preserved. status and
   type should be separate task header properties.

A: A task keeps its type through every status: a closed bug is still a bug.

   Root cause: one word in the heading was both the status and the type, so `[done]` replaced
   `[bug]`. The live page also replaced the type with `in progress`.

   * The heading has the status only; the type is a chip after the id: `!bug`, `!question`, `!job`.
   * `tf type task|bug|question <id>` replaces `tf bug` and works in any status; `tf list --type`
     filters by the type. `tf new --bug` without `--agent` makes a draft that is a bug.
   * A card has the colour of its status and a mark of its type. The two rows of the filter chips
     both have to match.
   * The 7 bugs and the question that had lost their type have it back.

   Committed in 24195c8 on the branch `status-and-type-are-separate`; the owner chose to merge into
   `main`, push and deploy.

   Merge request:
   https://github.com/blitzarx1/tf/compare/status-and-type-are-separate?expand=1

   Deploy: `tf update`, then the headings `[job]` become `[todo]` with `!job`, then `tf live restart`.

</details>

## [done] how is the type written in the header of a task?
`1798211267` `!question` `format` `cli` `ui` `skill`\
`^1798110404`

Task 1798211266: how is the type written in the header of a task, now that the heading (`[todo]`,
`[done]`, ...) holds only the status?

<details><summary>C</summary>

C: Chip `!bug` after the id (Recommended)

</details>

## [done] what happens to jobs with a status-only heading?
`1798211268` `!question` `format` `cli` `ui` `skill`\
`^1798110404`

Task 1798211266: `[job]` stands in the same place as the statuses. What happens to jobs?

<details><summary>C</summary>

C: Job becomes a type too

</details>

## [done] how does a card on the page show a bug?
`1798211269` `!question` `format` `cli` `ui` `skill`\
`^1798211266`

Task 1798211266: how does a card on the live page show a bug, given that one card has one colour?

<details><summary>C</summary>

C: Status colour, red bug mark (Recommended)

</details>

## [done] do closed tasks that lost their type get it back?
`1798211270` `!question` `format` `cli` `ui` `skill`\
`^1798211266`

Task 1798211266: the git history of this tf.md shows 7 closed tasks of today that were bugs and lost
the type (1798202626, 1798202746, 1798207082, 1798207713, 1798209370, 1798209371, 1798210868) and
one closed question (1796916243). Give them their type back?

<details><summary>C</summary>

C: Yes, these 8 (Recommended)

</details>

## [done] panning is slow since the areas behind trees
`1798210868` `!bug` `ui` `graph`\
`<1797603641` `^1798203764`\
`1b2ec6c6-799e-4f33-83bd-5e4c59bb388b` `@7726dd9`

The owner's words: after adding the ares background highlight to tree view the graph became working
slower, when panning the effect is noticable. can we optimize it somehow?

<details><summary>A</summary>

A: Panning is fast again: an area is painted once in a frame, not ten times.

   The cause was the soft edge of an area, made of 10 transparent layers over most of the view. The
   page also had little time left in a frame. What changed:

   * an area is one shape with a soft edge (`draw_area`), in the areas view too;
   * the filters give the ids of the tasks and copy no task (`filtered`, `shown_ids`);
   * a card out of view is not drawn (`Card::shapes`).

   Per frame, on a copy of the owner's graph: the CPU from 6.2 to 3.4 ms (near), 6.5 to 3.9 ms
   (middle) and 7.1 to 4.8 ms (far); the GPU from 3.6 to 1.4 ms (near) and from about 5 to 2.5 ms
   (far). The GPU at the middle zoom was too noisy to tell.

   Committed in 7726dd9; the owner chose: close, commit, push, merge into main and push. Merge
   request: https://github.com/blitzarx1/tf/compare/background-agent-asks-with-options?expand=1

   Deploy: `tf update`, then `tf live restart`.

   Note: the tints of the areas changed a little. The layers had rounding errors; the colour is now
   the real one of the project.

</details>

## [done] a plan with no approval is sent back to the model
`1798209371` `!bug` `cli` `skill` `dynamic-plan-mode`\
`<1798191989`\
`1b2ec6c6-799e-4f33-83bd-5e4c59bb388b` `@f64f04d`

The model sometimes ends its turn in plan mode with the plan in the chat. tf asks it by itself,
once, to give the plan with the interactive approval. `tf plan ask`, a question with no options,
goes.

The owner's words: when i worked in terminal i saw sometimes such behavior from the model, what i
did is i asked explicitly the model to provide the plan with interactive option to start
implementation. i think the tf should handle such situation the same way

<details><summary>A</summary>

A: A turn that ends in plan mode with no approval asked is sent back to the model once, by a `Stop`
   hook. `tf plan ask` is removed: every question goes through `AskUserQuestion`.

   Committed in f64f04d; the owner chose: close, commit, push, merge into main and push. Merge
   request: https://github.com/blitzarx1/tf/compare/background-agent-asks-with-options?expand=1

   Deploy: as in 1798209370; `tf hook --install` writes the new hook.

   Note: a real model got the reminder once, with no loop, but its prompt had forbidden tools, so it
   was not seen to turn a plan in the chat into an approval.

</details>

## [done] a live agent asks and waits on the page
`1798209370` `!bug` `ui` `cli` `skill` `dynamic-plan-mode`\
`<1798191989` `<1798191993` `<1798209372` `<1798209373` `^1797603623`\
`1b2ec6c6-799e-4f33-83bd-5e4c59bb388b` `@f64f04d`

The live starts its agent with `claude -p` and no permission host, so Claude Code gives it neither
`AskUserQuestion` nor `ExitPlanMode`: its questions have no options, and its plan is `plan ready`
with no plan and no start button.

The owner's words: questions: sometimes they are not shown options from model, just user input. what
i expect: some otpions to chose from agent and the last option as user input. not just user input.

<details><summary>A</summary>

A: A background agent asks with options, and its plan has `start implementation` on the page.

   Root cause: Claude Code offers `AskUserQuestion` and `ExitPlanMode` to a `claude -p` only when a
   permission host answers for the owner, and the live gave none. The new command `tf host` is that
   host.

   The agent waits until the owner answers, also with no page open. After the approval it works in
   the auto mode and asks how the session ends. New states: `implementing`, `done`, `stopped`; `plan
   ready` is said only of a plan that waits.

   Checked with real agents on a scratch live: an answer in own words, a refused plan, an approved
   one, the close, and `continue in terminal`.

   Committed in f64f04d; the owner chose: close, commit, push, merge into main and push. Merge
   request: https://github.com/blitzarx1/tf/compare/background-agent-asks-with-options?expand=1

   Deploy: run `tf update`, `tf hook --install` and `tf live restart`, then open a new Claude Code
   session. The restart ends a background agent that still plans.

</details>

## [done] how does a background agent start the work?
`1798209372` `!question` `ui` `cli` `skill` `dynamic-plan-mode`\
`^1797603623`

p1: when you click `start implementation` for an agent the live started in the background, how
should it do the work? There is no terminal there to approve its edits and commands.

<details><summary>C</summary>

C: Background, auto mode (Recommended)

</details>

## [done] how long does a background agent wait for you?
`1798209373` `!question` `ui` `cli` `skill` `dynamic-plan-mode`\
`^1798191989`

p1: how long should a background agent wait for your answer or approval on the page? The current
limit is 10 minutes, after which the question goes to a terminal, which a background agent does not
have.

<details><summary>C</summary>

C: Until I answer (Recommended)

</details>

## [done] `or` to `and` makes the details bar grow
`1798207713` `!bug` `ui`\
`<1798196485` `^1798203607`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@d4cbb5f`

The owner's words: clicking switchin or to and start uncontrollable expansion of the details
sidebar. the more ands are on the quicker it expands until it reaches the sessions sidebar expansion
wont stop. please check

<details><summary>A</summary>

A: Both bars keep their width whatever the switches say and whatever is in them.

   Root cause: the switch had room for `or`, and `and` is about 2 points wider, so the row was wider
   than the bar. A panel of egui takes the width of its content and keeps it for the next frame,
   so the bar grew in every frame. The bar of the sessions did the same.

   * The switch is as wide as the wider of its two words.
   * A bar takes its width from the page and from the owner's drag only (`in_the_room` in
     `live/src/app.rs`); content that is too wide is cut at its edge.

   Committed in d4cbb5f on the branch `and-does-not-widen-the-bar`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/and-does-not-widen-the-bar?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

   Note: the cli test `the_layout_of_the_page_is_kept_by_the_server_and_outlives_it` sometimes fails
   with a connection reset; it is older than this fix and is not fixed here.

</details>

## [done] the trees of one project do not stand together
`1798207082` `!bug` `ui` `graph`\
`<1798203764` `^1798203301`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@6299545`

The owner's words: tree ordering is not working. check the screenshot. first area is tf, second -
swaps, then tf again. i want all tfs be together. same for any other project areas

<details><summary>A</summary>

A: The trees of a project always stand together in the tree view, with one area for each project.

   Root cause: the trees were grouped only in a layout made from nothing. With stored places every
   card went back to where it was, so the order from before 1798203301 stayed.

   * The page groups them when it opens, when tasks or links change, and when a dragged card is
     dropped (`group` in `live/src/tree.rs`). The projects go in the order of their first tree.
   * Whole trees move; when the projects are together already, nothing does.
   * Only the whole picture is grouped: not with a filter or a replay, which show parts of trees.

   Committed in 6299545 on the branch `trees-of-a-project-together`; the owner chose "close,
   commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/trees-of-a-project-together?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

   Note: a tree dragged among the trees of another project goes back to its own.

</details>

## [done] the log of the session view is collapsible
`1798206514` `ui`\
`<1798202626`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@258c92f`

The owner's words: session log should be collapsible section.

<details><summary>A</summary>

A: The log of the session view folds with a click on its header, as the plan does.

   It is open at first, and the choice holds for every session until a reload.

   Committed in 258c92f on the branch `session-log-collapsible`; the owner chose "close, commit,
   push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/session-log-collapsible?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] a light and a dark theme of the live page
`1798202457` `ui`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@d8dea73` `@672b57a`

A button of the page switches between a light and a dark theme, and the choice is kept. Every colour
(states, tags, projects, links, text) is easy to read in both.

<details><summary>A</summary>

A: Original wording: egui ligt/dark theme switcher. make sure the colors are good universally.

A: The page has a light and a dark theme, with a button in the logo row; dark is the default.

   * The theme is the one of egui: both looks are registered at the start and the button switches them.
   * The colours egui has no place for (states, tags, projects) are in `live/src/theme.rs`; a test holds
     them to the contrast of WCAG AA in both themes.
   * The choice is kept in `$HOME/.tf/.tf.db` and is there after a reload.

   Committed in d8dea73 and 672b57a on the branch
   `live-theme-filters-and-tf-prepare`; the owner chose to push to `main`.

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-theme-filters-and-tf-prepare?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] a draft is reworked on the page while planning
`1798205358` `ui` `cli` `skill` `dynamic-plan-mode`\
`<1798203871` `<1798191988`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@75e31b3`

A draft lies at the bottom of the picture until its plan is approved. The first step of the planning
reworks it: the agent sends the new title and description, the tags and the links to the live page
before it investigates, and the card moves into its tree at once.

* It is kept as a proposal of the plan, in the memory of the live server: `tf.md` changes only at
  the approval, with `tf plan commit`, which writes it as `tf prepare` does.
* The agent may change or extend the proposal while it plans.
* A plan that is discarded leaves the draft as the owner typed it.

<details><summary>A</summary>

A: `tf plan prepare` shows the reworked draft in its tree while the planning goes on.

   `tf plan commit` writes it to `tf.md` after the approval, and `tf plan discard` forgets it.

   Committed in 75e31b3 on the branch
   `live-theme-filters-and-tf-prepare`; the owner chose to push to `main`.

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-theme-filters-and-tf-prepare?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] an area behind the trees of each project
`1798203764` `ui` `graph`\
`<1798203301` `<1797603641`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@35780d3`

The trees of a project have a coloured background with the name of the project, as in the areas
view, so that the projects are told apart at a glance.

<details><summary>A</summary>

A: Original wording: divide trees by highlighting areas as background for projects, like it is done
   in area view

A: Every project has an area with its name behind its trees; `project areas` in `visual` hides it.

   Note: a small project is hard to see when the view is zoomed far out.

   Committed in 35780d3 on the branch
   `live-theme-filters-and-tf-prepare`; the owner chose to push to `main`.

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-theme-filters-and-tf-prepare?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] the tree view orders the trees by project first
`1798203301` `ui` `graph`\
`<1798113799`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@7e043ac`

A new task with no links, such as a draft, goes to the bottom of the whole picture now. It must go
under the last tree of its own project: the trees of one project stand together.

<details><summary>A</summary>

A: Original wording: order of tree view: order trees by project first, so draft tasks are not going
   to the bottom of the whole explorer screen, but going to the bottom of the last tree from the
   same project

A: The trees are ordered by project, and a new tree goes under the last one of its project.

   Note: the stored places stay; press `r` in the tree view to regroup the old trees.

   Committed in 7e043ac on the branch
   `live-theme-filters-and-tf-prepare`; the owner chose to push to `main`.

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-theme-filters-and-tf-prepare?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] search boxes take several values, OR or AND
`1798203607` `ui`\
`<1798032174` `<1798035614`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@4aa6413`

The text searches of the tasks and of the sessions take several values as chips, as the boxes of the
tags and of the projects do. Every box has a switch at its right side: OR by default, for the tags
too, or AND. Between the boxes it stays AND.

<details><summary>A</summary>

A: Original wording: all input filters with multiselect now work like OR among selections; add the
   same multiselect functionality for text search fitlers (session and task), allowing do multiple
   search chips, and treating them with OR among them

A: Every search box takes several values and has a switch between `or` and `and`.

   Enter turns the text into a chip. `or` is the default in every box, also for the tags, which were
   `and` before.

   Committed in 4aa6413 on the branch
   `live-theme-filters-and-tf-prepare`; the owner chose to push to `main`.

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-theme-filters-and-tf-prepare?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] filter chips: a row for status, a row for type
`1798203506` `ui`\
`<1797511887`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@5436642`

`bug`, `question` and `job` say what a task is, the other chips say how far it is: they stand in two
rows. The filtering does not change: a task passes when any chip that is on matches it.

<details><summary>A</summary>

A: Original wording: separate row for bug, job, question in filters; to divide the task statuses and
   task type

A: The filter chips have a row for the status and a row for the type; the filtering is the same.

   Committed in 5436642 on the branch
   `live-theme-filters-and-tf-prepare`; the owner chose to push to `main`.

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-theme-filters-and-tf-prepare?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] the play button of the task view says `plan`
`1798202515` `ui`\
`<1797502008`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@304e8d8`

A click asks an agent to plan the task, so the button says `plan`, also for a multiselect. Only the
label changes, not the commands and the messages of a play.

<details><summary>A</summary>

A: Original wording: rename play button in task view to plan

A: The button of the task view says `plan`, also for several tasks (`plan 3 of 5 tasks`).

   Committed in 304e8d8 on the branch
   `live-theme-filters-and-tf-prepare`; the owner chose to push to `main`.

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-theme-filters-and-tf-prepare?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] the title is the first line of the task view
`1798202493` `ui`\
`<1798032728`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@a3176c3`

In the details of a task the title comes first and the play button stands right under it; the
session, the state, the chips, the links and the text follow. The text does not repeat the title.

<details><summary>A</summary>

A: Original wording: move task title on the first line of the task view (play button should be right
   under)

A: The title is the first line of the task view, with the button right under it.

   Committed in a3176c3 on the branch
   `live-theme-filters-and-tf-prepare`; the owner chose to push to `main`.

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-theme-filters-and-tf-prepare?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] `tf prepare` reworks a draft, keeps its wording
`1798203871` `cli` `skill`\
`<1797417985`\
`449f2d1c-c2df-4b1c-8f58-b11c2e677ed4` `@4450973` `@fda3f2a` `@d8e1e59`

A draft is typed in a hurry. When the agent prepares it, it rewrites the title and the description
so that they are clear, and the original wording stays in an `A:` note of the task. The cli keeps
the original by itself, so that it does not depend on the agent.

<details><summary>A</summary>

A: Original wording: draft task should have description and title reworked by agent, keeping the
   original wording in agent follow up

A: `tf prepare` rewrites a draft and keeps the original wording in an `A:` note.

   It takes the title (required), the description, the tags and the links, writes them in one save and
   turns the draft to `[todo]`, `[bug]` or `[question]`. The skills say when the agent runs it.

   Committed in 4450973, fda3f2a and d8e1e59 on the branch
   `live-theme-filters-and-tf-prepare`; the owner chose to push to `main`.

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-theme-filters-and-tf-prepare?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] no end options in the session view
`1798202746` `!bug` `ui`\
`^1798195587`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6` `@46f3071`

<details><summary>A</summary>

A: The options that end a session stay on top of the session view while the rest scrolls.

   Root cause: they were at the top of the scrolled view, so they were off the screen for an owner
   who had scrolled to the log. They take at most half of the height, and scroll if longer.

   Committed in 46f3071 on the branch `live-cards-say-no-new-and-no-in-progress`; the owner
   chose "close, commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] the log is not visible in the session view
`1798202626` `!bug` `ui`\
`^1798195586`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6` `@46f3071`

<details><summary>A</summary>

A: The log of a session takes 70% of the height of the view, whatever the length of the plan.

   Root cause: the log scrolls inside the view, which scrolls too. egui gives such an inner area
   only what is left of the screen: under a long plan nothing, so the log was a strip of 64 points
   at the end of the view.

   * The log opens at its newest entry and scrolls by itself; at its ends the wheel moves the view.
   * The plan is open while it waits for the approval and folded after it.
   * Each session keeps its own scroll position.

   Committed in 46f3071 on the branch `live-cards-say-no-new-and-no-in-progress`; the owner
   chose "close, commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: `tf update`, then `tf live restart`, and reload the open page.

</details>

## [done] `tf live restart` as a shortcut
`1798202036` `cli` `ui`\
`<1797603642` `<1798020751`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6` `@72def71`

<details><summary>A</summary>

A: `tf live restart [--port <n>] [--no-open]` stops the live and starts a new one; with none
   running it only starts one.

   * The new server takes the port of the old one, unless `--port` gives another.
   * With a page open there the browser is not opened: the page connects again by itself (seen in
     the browser, after about 3 seconds). When the version of tf changed the command says to reload
     it.
   * The hints of the cli, the README and rule 12 of `skill/SKILL.md` name the command; an agent
     never restarts the live unless the owner asks.

   Committed in 72def71 on the branch `live-cards-say-no-new-and-no-in-progress`; the owner
   chose "close, commit, push, merge into `main` and push".

   Merge request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: `tf update`, then `tf live stop` and `tf live` one last time; `tf live restart` after the
   later updates.

</details>

## [rip] ~~an option of tf that ignores the metadata~~
`1798202113`

<details><summary>A</summary>

A: Cancelled by the owner while it was planned ("lets skip the tf --clean implementation and cancel
   the task"). Nothing was implemented.

</details>

## [done] the details bar opens on 1/3 of the screen
`1798196485` `ui`\
`<1797437626`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6` `@ae1e658`

<details><summary>A</summary>

A: The details bar opens at a third of the width of the page instead of a fixed 320. A width that is
   dragged stays, also when the bar is hidden and shown; a reload opens it at a third again.

   Committed in ae1e658; the owner chose: close, commit, push, merge into main and push. Merge
   request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: run `tf update`, then `tf live stop` and `tf live`.

</details>

## [done] a hover selects a card without ctrl
`1798195584` `ui`\
`<1798194428`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6` `@f9fb3c9`

The owner's words: "CTRL should only guard aggainst litting/fading. But simple selection of the task
card should remain available without pressing ctrl".

Without ctrl a hover of a card, of a link to a task and of a session card gives the selected look
and the preview in the right bar, and fades nothing. With ctrl it also lights the cones and fades
the rest, as today.

<details><summary>A</summary>

A: A hover makes the card look selected and previews it in the right bar with no key; ctrl also
   lights its cones and fades the rest. The same holds for task links and session cards. Clicks did
   not change.

   Committed in f9fb3c9; the owner chose: close, commit, push, merge into main and push. Merge
   request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: run `tf update`, then `tf live stop` and `tf live`; agent sessions that already run keep
   the old skill text.

</details>

## [done] the commits of a task are chips by its session id
`1798195585` `ui` `cli` `format` `skill`\
`<1798035981`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6` `@f9fb3c9`

The owner's words: "Add commit hash to session card and to task view. Near session id."

`tf done <id> --commit <ref>` checks the commit with git and writes it as a chip `@<short hash>` on
the session line of the task. The session card shows the commits of its tasks.

<details><summary>A</summary>

A: `tf done <id> --commit <ref>` writes the short hash git gives as a chip `@<hash>` after the
   session id. The task view, the session card and the session view show it; a click copies it.

   Done again with another commit adds it; `tf todo` takes the chips off. The view of a task in
   progress no longer shows its session id twice.

   Committed in f9fb3c9; the owner chose: close, commit, push, merge into main and push. Merge
   request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: run `tf update`, then `tf live stop` and `tf live`; agent sessions that already run keep
   the old skill text.

</details>

## [done] the session view shows the log of the session
`1798195586` `ui` `cli`\
`<1798020751` `<1797437626` `<1798191989`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6` `@f9fb3c9`

The owner's words: "Persist and show session log (agent and user messages) in session view. Planing
log is persisted after start implementation."

The live server reads the messages from the transcript Claude Code keeps on this machine and stores
them in `~/.tf/.tf.db`. No tool calls, no tool output, no thinking.

<details><summary>A</summary>

A: The session view shows the log: the messages of the owner and the agent, the questions with the
   answers and the plans (folded). It is read from the transcript of Claude Code
   (`cli/src/transcript.rs`) and kept in the table `log` of `~/.tf/.tf.db`.

   A conversation with several sessions is cut at the first message of the owner after the end of
   the session before.

   Committed in f9fb3c9; the owner chose: close, commit, push, merge into main and push. Merge
   request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: run `tf update`, then `tf live stop` and `tf live`; agent sessions that already run keep
   the old skill text.

</details>

## [done] choose the end of a session on its card
`1798195587` `ui` `cli` `skill`\
`<1798191993` `<1798191992` `<1794560723`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6` `@f9fb3c9`

The owner's words: "Like we have interactive Planning mode question answering and start
implementation and end. There shoul also be session ending functionality interactively implemented.
Right now we explicitly end session in the terminal when user pick options from provided by the
agent as session ending. Add option with user input, where user instruct what model should do as
session ending. Do this options selection interactive in the live UI."

<details><summary>A</summary>

A: The agent asks with the header `End session`; the session card and the session view have a button
   for each option, a field for the owner's own words and `answer in terminal`. The rules are in
   `tf-followup`, rules 5 and 8.

   Committed in f9fb3c9; the owner chose: close, commit, push, merge into main and push. Merge
   request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: run `tf update`, then `tf live stop` and `tf live`; agent sessions that already run keep
   the old skill text.

</details>

## [done] an agent reconnects to the live in silence
`1798194429` `cli` `skill`\
`<1798191989` `<1797502008`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6`

The owner's words: "When working in terminal session and live mode is stopped the session starts
sending messagges about it is trying to connect to live mode and failing. this is too noisy, can we
do the reconnection attempts silently on the background??"

Root cause: `tf session wait` ends when the live stops (and every 10 minutes), each end wakes the
agent, and the agent writes about it.

Decided in the plan: the wait goes on until a play comes, connecting again by itself; the other
commands print nothing with no live.

<details><summary>A</summary>

A: `tf session wait` waits until a play comes and connects again every 2 seconds, in silence. The
   other commands print nothing with no live; only `tf plan commit` says so and fails.

   Note: a status sent while the live is down is lost, as before.

   Committed in ea2f061 on the branch
   `live-cards-say-no-new-and-no-in-progress` and merged into `main` (option 4).
   Merge request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: run `tf update`, then `tf live stop` and `tf live`; start new agent sessions, the open
   ones keep the old instructions.

</details>

## [done] the hovers act only while ctrl is pressed
`1798194428` `ui`\
`<1798190024` `<1798191991`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6`

The owner's words: "ALL hovering selections should happen only when CTRL is pressed, otherwise it is
too noisy and the sreenc is flickering on any mouse move."

Decided in the plan: the hover of a card, of a task link and of a session card. The focus stays as
it is, by a click only: the owner dropped the focus on the hover of a session card.

<details><summary>A</summary>

A: The hovers of a card, of a task link and of a session card act only while ctrl is pressed, on a
   Mac too; pressing or releasing it acts at once, also with a still pointer.

   Note: ctrl+click is a right click on a Mac, so release ctrl before a click.

   Committed in ea2f061 on the branch
   `live-cards-say-no-new-and-no-in-progress` and merged into `main` (option 4).
   Merge request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: run `tf update`, then `tf live stop` and `tf live`; start new agent sessions, the open
   ones keep the old instructions.

</details>

## [done] a question of a plan is a leaf of its task
`1798194427` `ui` `skill` `dynamic-plan-mode`\
`<1798191990` `<1798191992`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6`

The owner's words: "Planning questions should not appear like treeless items. They should become the
leafs of the corresponding tree. Like the planned tasks do."

Root cause: a question is linked only to the goal of its session, and a session that plans a new
task (`tf <description>`) has no goal yet.

Decided in the plan: a question hangs after a task: the one its text names (a key as `p1`, or an
id), else the goal of the session, else the first planned task.

<details><summary>A</summary>

A: A question hangs after the task its text names (`p2` or an id), else after the goal of the
   session, else after the first planned task. With no task yet it stands alone, and joins the tree
   with the first proposal.

   Committed in ea2f061 on the branch
   `live-cards-say-no-new-and-no-in-progress` and merged into `main` (option 4).
   Merge request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: run `tf update`, then `tf live stop` and `tf live`; start new agent sessions, the open
   ones keep the old instructions.

</details>

## [done] `in progress` is fuchsia, gold is the focus
`1798193537` `ui`\
`<1798035984` `<1798191991`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6`

The owner's words: "in_progress highlight blends with focus higlight. We need to use different
highlight. Golden and goldish are occpied by focus."

Decided in the plan: fuchsia, `rgb(232, 70, 239)`, for the state `in progress` and for
`implementing` on the session card.

<details><summary>A</summary>

A: `in progress` and `implementing` are fuchsia, `rgb(232, 70, 239)`; a test keeps the gold of the
   focus out of the colours of the states and the modes.

   Committed in 22b1666 on the branch
   `live-cards-say-no-new-and-no-in-progress` and merged into `main` (option 4).
   Merge request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: run `tf update`, then `tf live stop` and `tf live`.

</details>

## [done] cards say no `new` and no `in progress`
`1798193536` `ui` `cli`\
`<1797436167` `<1798035984`\
`f08ed356-9d5d-4452-b5a2-eaf83d088bd6`

The owner's words: "There are some `new` and `in_progress` indications in the task card in explorer
when session is active. This functionality came out of the blue is not working properly (see last
screenshots). I dont want in the card to be indication `new` or `in_progress`. New even is not a
task state. Remove its usage and the whole functionality."

Decided in the plan: `new` was the mark of the comparison with the default branch, and all of it
goes: `new`, `changed`, `unmerged`, the orange card, the legend, `tf live --ref` and the git reads
of the server. A closed task unblocks the next ones at once. The state `in progress` stays (the
colour, the chip of the filter), only its word leaves the card.

<details><summary>A</summary>

A: The cards say neither word, and the live reads nothing from git any more.

   * removed: `new`, `changed`, `unmerged`, the orange card, the legend, `tf live --ref`;
   * a closed task unblocks the next ones at once, and a tree with no open task leaves the default
     picture before its merge;
   * a done task of a session card says `✔ done`; `in progress` stays as a colour, a filter chip
     and the state in the details.

   Committed in 22b1666 on the branch
   `live-cards-say-no-new-and-no-in-progress` and merged into `main` (option 4).
   Merge request:
   https://github.com/blitzarx1/tf/compare/live-cards-say-no-new-and-no-in-progress?expand=1

   Deploy: run `tf update`, then `tf live stop` and `tf live`.

</details>

## [done] dynamic plan mode works end to end
`1798191988` `ui` `cli` `skill` `dynamic-plan-mode`\
`<1798191989` `<1798191990` `<1798191991` `<1798191992` `<1798191993`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

i dont see it is working... Lets return to it ensuring its implementation adn some additions. You can
create corresponding tasks for it.

1. When the plan mode starts - session card should be started immediately and be in plan mode.
2. When the plan mode comes to some additional tasks needed or questions, it should create
   corresponding tasks/questions in the explorer in dashed style, representing these items to be
   transient and not confirmed yet, but they should be selectable, focusable etc.
3. Clicking the session card should multifocus all tasks in it (new feature). Multifocus lits all the
   cones of tasks involved. The tasks sidebard just has some summary information about them: no
   links, not to multiply ambiguities.
4. Hovering the session card should do multiselect of all tasks (new feature). Same as with focus, but
   multiselected cards should have not golden but simple selection boder, its cones lit.
5. Clicking/hovering the session card while in plan mode include planned tasks into the
   multiselect/focus but in dashed style respected.
6. When the plan mode waits response from the user start implementation or not, there should be
   possibility to click the button `start implementation` in the session card.
7. Unanswered question, waiting for user response should have in their card some indication that the
   response is awaited. Clicking them should open in the sidebar options for answer, and there should
   be possibility to click them - sending to the model. Also there should be input field as the last
   option as it is usually present in the models questions.

That is what i expect from dynamic plan mode feature. Lets ensure it is implemented.

<details><summary>A</summary>

A: The whole flow works: checked on the page of a scratch live, and with a real Claude Code session
   whose question was answered and whose plan was refused, then approved, through the live. Committed in 24c0f93 on the branch
   `dynamic-plan-mode` and merged into `main` (option 4).

   Note: a full `/tf` session with the new skill text was not tried yet.

</details>

## [done] a start implementation button approves the plan
`1798191993` `ui` `cli` `dynamic-plan-mode`\
`<1798191989`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

`start implementation`, `keep planning` with a text, and `answer in terminal`. An agent the live
started in the background (`claude -p`) is not covered: Claude Code gives it no `ExitPlanMode`, so
its plan is still resumed by the copied line.

<details><summary>A</summary>

A: A plan that waits has `start implementation`, `keep planning` with a text, and `answer in
   terminal` in the session card. Committed in 24c0f93 on the branch
   `dynamic-plan-mode` and merged into `main` (option 4).

   Note: after the approval Claude Code is in its manual mode and asks for each edit. An agent the
   live started in the background has no buttons: it is resumed by the copied line.

</details>

## [done] a question card is answered in the sidebar
`1798191992` `ui` `cli` `dynamic-plan-mode`\
`<1798191989` `<1798191990`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

The card says that an answer is awaited; the sidebar has the options as buttons and a text field as
the last option.

<details><summary>A</summary>

A: A question card says `awaiting answer`; its details have the options, a field for an own answer
   and `answer in terminal`. The answers of the questions asked together go to the model with the
   last one. Committed in 24c0f93 on the branch
   `dynamic-plan-mode` and merged into `main` (option 4).

</details>

## [done] a click on a session card focuses its tasks
`1798191991` `ui` `dynamic-plan-mode`\
`<1798191990` `<1798190024` `<1798023534`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

The click flies the view to all the tasks of the session with their lit cones, golden border; the
hover gives the white border and lights the cones. The sidebar has a summary of them with no links.

<details><summary>A</summary>

A: A click on a session card focuses all its tasks and flies to them, a hover gives them the white
   border; the dashed cards are included, and the sidebar has a summary with no links. Committed in 24c0f93 on the branch
   `dynamic-plan-mode` and merged into `main` (option 4).

</details>

## [done] planned tasks and questions are dashed cards
`1798191990` `ui` `dynamic-plan-mode`\
`<1798036576`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

What a plan proposes and asks is a card with a dashed border: not confirmed, not in `tf.md`, but
selected, focused, searched and hovered like any card.

<details><summary>A</summary>

A: What a plan proposes and asks is a card with a dashed border, selected, focused and searched as
   a task; its place is not stored, and it turns into the real card when the plan is written. Committed in 24c0f93 on the branch
   `dynamic-plan-mode` and merged into `main` (option 4).

</details>

## [done] hooks bring the questions and plans to the live
`1798191989` `cli` `skill` `dynamic-plan-mode`\
`<1798036576` `<1797603623`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

A command `tf hook` reads the hook JSON of Claude Code and tells the live: plan mode begins (a
session card at once, before any goal), a question is asked, the plan waits for its approval. The
page answers first, the terminal on demand. The installer and `tf update` put the hooks into
`~/.claude/settings.json` and keep everything else there.

<details><summary>A</summary>

A: Claude Code runs `tf hook` by itself: a session in plan mode has its card at once, and its
   questions and its plan approval go to the page first. The terminal asks with no live, with no page
   open, on demand and after 10 minutes. `tf hook --install` writes the hooks; the installer and `tf
   update` run it. Committed in 24c0f93 on the branch
   `dynamic-plan-mode` and merged into `main` (option 4).

   Deploy: `tf update`, then `tf hook --install` once (the `tf` installed before this one does not
   know the hooks), then `tf live stop` and `tf live`, and a new Claude Code session.

</details>

## [done] fit to screen fits the selection or the focus
`1798190023` `ui`\
`<1798023534` `<1797497321`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

The owner's words: "fit to screen by keybinding or by flag should fit the selection/focus with its
lit cones, not the whole graph. if there is not selection/focus - the whole graph"

<details><summary>A</summary>

A: Space and the `fit` box fit the selected or focused tasks with their lit cones (the filters cut
   them), or every card when nothing is picked; a hover never moves the view; `r` and the first
   picture of a tab still fit every card. Committed on the branch `hover-preview-and-fit` and merged
   into `main` (option 4).

</details>

## [done] a hovered card lights up and is previewed
`1798190024` `ui`\
`<1798188590`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

The owner's words: "1.1 hover in explorer shoul work the same as hover over link (lit the cones) 1.2
when we hover over task we should trigger task preview in the right sidebar. if there is an active
selection or focus, it should be replaced by the content of the hovered task. when hover is over the
content of the focus/selection is restored. the selection/focus is not disabled in the explorer,
just its content flickers with hovered content."

<details><summary>A</summary>

A: The card under the pointer looks like a hovered link (white border, its cones lit, added to the
   selection) and the right bar shows its details while it stays there; so does a task link of a
   session card. The selection, the multiselect and the focus never change and come back after the
   hover. Committed on the branch `hover-preview-and-fit` and merged into `main` (option 4).

</details>

## [done] search by project in the sessions bar
`1798189435` `ui`\
`<1798035614` `<1798032174`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

The owner's words: "add search by project to sessions tab"

<details><summary>A</summary>

A: The sessions bar has a `search project` box under its text box (the picker of the right panel):
   only the sessions of the chosen projects are listed, together with the text. Committed on the
   branch `session-project-search` and merged into `main` (option 4).

</details>

## [done] hovering a task link selects it in the explorer
`1798188590` `ui`\
`<1798023534`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

<details><summary>A</summary>

A: The pointer on a task link (of a session, of the details, of a multiselect) adds the task to the
   look of the selection while it stays there: the white border and its cones lit; the selection,
   the details and the picks sent to the server do not change. Committed on the branch
   `hover-link-selects-card` and merged into `main` (option 4).

</details>

## [done] all searches of tasks and sessions are fuzzy
`1798188273` `ui`\
`<1798035614` `<1798032174`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

<details><summary>A</summary>

A: The text searches of the page are fuzzy (`model::fuzzy`: the letters in order, every word, closest
   first): the task title, the title of a plan task in the session box, and the names in the tag and
   project boxes. Descriptions and ids match as typed. Committed on the branch `fuzzy-search` and
   merged into `main` (option 4).

</details>

## [done] plan mode refactor
`1798036576` `ui` `cli` `skill`\
`<1797603623` `<1797436173` `<1797843336`\
`ce8655f0-ebd7-4073-93c8-e5f9b2ef44df`

1. Dynamic live planning:
   While Claude is in plan mode and thinking on a task plan the live should already start getting updates. New blocking or follow up tasks should appear if some were derived during planning, questions asked to user should appear. As user gives answer - they are put into task comments. This means that orchestrator should not be limited by plan mode read only state, it should receive plan mode feedback from claude and change the corresponding tf.md, adding or modifying tasks on the fly. It should lock the file when it is beingg changed, queue changes from different agents. When change is persisted to tf.md - notify agents about it so they can reevaluate plan if needed. There should be explicit loop lifecycle in the orchestrator, which processed plan mode updates.
2. Plan mode is highly dynamic and user can decline some new tasks are change answers to questions or do the whole new plan. to handle this lets do all the changes which are made during plan mode to be in draft state, but not draft state as in  tf.md but solely live mode draft state. We can also do not write changes to tf.md while in plan mode, only in session in sqlite. But we need to handle the concurrent writes as described above. to tf.md we write only when we cahnge from plan to auto and start implementation. also respecting concurrent writes with the same looped lifecycle handling

Decided with the owner: the proposals of a plan, and the owner's answers, live in the memory of the live
server only (never in `.tf.db`, so no task is stored outside `tf.md`); nothing touches `tf.md` during
plan mode; at the approval of the plan one batch is written under a lock. The code is in the plain
subfolders `cli/` and `skill/`.

<details><summary>A</summary>

A: Done on the branch `plan-mode-refactor`, merged into `main` and pushed by the owner's choice.

   Plan mode has a channel to the live now, and nothing is written to `tf.md` before the approval:

   * `tf plan add|ask|list|answers|changes|commit|discard <goal>` (`cli/src/plan.rs`), the state in
     the memory of the live server only (`live::State::plans`), never in `.tf.db`;
   * the session block of the page shows the plan: decline, restore and rename a proposal, answer a
     question;
   * `tf plan commit` writes the standing proposals as `[todo]` tasks and the answers as a `C:` note
     of the goal task, in one batch under `tfmd::lock`; every `tf.md` writer takes that lock, so
     writers queue; `tf plan changes <n>` tells what others wrote meanwhile;
   * rule 13 of `tf`, `base.md`, `tf-task` and the README say so.

   Note: the panel of the page was not checked visually (the browser was busy); the server tests of
   the cli show some intermittent failures that are not from this change.

   Deploy: run `tf update`.

</details>

## [done] do not use emojis for task types
`1798110404` `format` `cli` `skill` `docs`\
`<1797952707`\
`ce8655f0-ebd7-4073-93c8-e5f9b2ef44df`

The pics of the headings of `tf.md` are words, not emojis: `[todo]`, `[draft]`, `[bug]`,
`[question]`, `[done]`, `[rip]`, `[backlog]`, `[job]`.

<details><summary>A</summary>

A: Done on the branch `tree-redraw-and-no-emoji-pics`, merged into `main` and pushed by the
   owner's choice.

   The pic of a heading is a bracket word (`## [todo] title`, `[rip] ~~title~~`): parser, cli, tests,
   skills and README. All 14 registered `tf.md` files were converted once by hand (no migration
   code); each parses with the new cli.

   Deploy: run `tf update`; the installed cli and the running live server are the old build and
   cannot read the new headings.

</details>

## [done] single tree redraw and reorder if needed
`1798113799` `ui` `graph`\
`<1798020976` `<1798034365`\
`ce8655f0-ebd7-4073-93c8-e5f9b2ef44df`

Right now when we add new task - it is which looks like a random place and does not support tree structure of the owning tree. To respect the users current layout lets introduce partial redraw and to be more precise - a tree redraw: when new task arrives it is not placed at random place, instead we define to what tree it belongs and we redraw this tree including new task. this redraw should respect current selection and focus. we should not do fit to screen or layoyt rese while redraw.

<details><summary>A</summary>

A: Done on the branch `tree-redraw-and-no-emoji-pics`, merged into `main` and pushed by the
   owner's choice.

   A new card, or a link that came or went, redraws only the tree it belongs to (`live/src/tree.rs`,
   `redraw()` in `live/src/app.rs`): levels from the tree's top-left corner, and the other trees
   move across only as far as an overlap needs. Selection, focus, zoom and pan are not touched.

   Note: not checked visually in a browser, only by unit tests.

   Deploy: rebuild the live page.

</details>

## [done] remove the filters `blocked by` and `unblocks`
`1798058165` `ui`\
`<1797511887` `<1798032174`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

The owner's words: "blocked by and unblock filters are not working now. please remove them and make
sure there are no dangling code about this functionality"

<details><summary>A</summary>

A: Removed the chips `blocked by` and `unblocks` of the live page with `with_cones`, `upper`,
   `lower` and their tests; the cones of a selection and `tf deps` stay. Committed on the branch
   `remove-cone-chips` and merged into `main` (option 4).

</details>

## [done] session search toolbar
`1798035614` `ui`\
`<1798035982` `<1797437626` `<1798032174`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

works by id or full text search

<details><summary>A</summary>

A: The left bar has a search box that hides the sessions that do not match: goal id, Claude session id
   (any part), project, or the id, title or description of a task of the plan (notes excluded).
   Committed on the branch `session-search-toolbar` and merged into `main` (option 4).

</details>

## [done] an `in progress` state with the session id
`1798035984` `ui` `cli`\
`<1798035981` `<1798035982` `<1797511887`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

The owner's words: "Also lets introduce in_progress state, which also has this property (in_progress
is solely live state)".

Decided in the plan: an open task a running session holds is `in progress` on the page, with the id
of that session; a done task with a session chip shows it too. Never written to `tf.md`.

<details><summary>A</summary>

A: Committed in c73b3bf and a test fix on the branch `only-claude-is-supported`. An open task a
   running session holds is `in progress` in the live only.

</details>

## [done] a click on a session copies its resume command
`1798035982` `ui` `cli`\
`<1798035977` `<1797843336` `<1798020751`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

The owner's words: "clicking on session id in session card in live should copy the command to resume
the session".

Decided in the plan: `tf session` sends the Claude session (`Tf-Claude`), the server keeps it with
the session (store column `session.claude`) and builds the resume command; the session card shows a
row with the id, a click copies the command.

<details><summary>A</summary>

A: Committed in 29b7fae on the branch `only-claude-is-supported`. Needs once, by hand, on
   `~/.tf/.tf.db`: `ALTER TABLE session ADD COLUMN claude TEXT`. The click-to-copy was not checked
   in a browser (a scripted click hung on the clipboard read); the row renders.

</details>

## [done] a done task has the session id of its agent
`1798035981` `format` `cli` `skill` `docs`\
`<1798035977` `<1796901673` `>1796901683`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

The owner's words: "Session id should be added as a done task property."

Decided in the plan: the header gets a fourth line, after the links, with one chip: the bare UUID of
the Claude session that closed the task. `tf done` writes it from `CLAUDE_CODE_SESSION_ID` (nothing
outside Claude); any other state removes it. A tag may not look like a UUID.

<details><summary>A</summary>

A: Committed in c6aab13 on the branch `only-claude-is-supported`. `tf done` writes
   `CLAUDE_CODE_SESSION_ID` as the fourth header line; the other states remove it.

</details>

## [done] only Claude is supported
`1798035977` `cli` `ui` `skill` `install` `docs`\
`<1797603623` `<1797498247` `<1797499521`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

The owner's words: "Let stop support other agents. Only claude should be supported. We can
integrated more deeply with its features if needed. remove support for chatgpt/codex in favor of
simplification".

Decided in the plan: no `tf agent`, no `~/.tf/agent`, no profiles; the live always starts `claude`;
the Codex prompt, the `~/.agents/skills` links and the `~/AGENTS.md` line go with their tests; the
words about Codex go from the skills, the README and `AGENTS.md` (value 1 loses "agent-agnostic").
The leftovers in the home of the owner are removed by hand, not by code (pre-1.0).

<details><summary>A</summary>

A: Committed in 0d235ae on the branch `only-claude-is-supported`; the owner chose to close, push and
   merge into main. The live always starts `claude`; Codex, `tf agent` and the profiles are removed.
   Left by hand, for the owner: `~/.tf/agent`, `~/.codex/prompts/tf.md`, `~/.agents/skills/tf*`.

</details>

## [rip] ~~the live view shows how the tasks close~~
`1797368583` `ui` `graph` `git`\
`<1797368576` `<1797368578` `<1797368579`

The state of the flow of a task comes from git: ⬜ open, in progress (its feature branch exists),
in review (the branch is pushed, a merge request is open), ✅ merged into the default branch. It
is an overlay: only the default branch turns a task into ✅.

* the changes are applied forward only, in the order of the commit graph, so a stale read is
  never drawn;
* a task that a close unblocks is highlighted for a moment.

## [done] drop selection and focus when a filter changes
`1798034365` `ui`\
`<1798032728` `<1798032174`

do not save selection and focus if any filter changes

Decided in the plan:

* any filter: the text of the search, the tags, the projects, the chips of the states and of the
  cones, and the switch `all` / `match`;
* no exception for the chips of the details: a click on one sets the filter, drops the selection and
  the details close.

<details><summary>A</summary>

A: A change of any filter drops the selection and the focus.

   * Any filter: the text of the search, the tags, the projects, a chip of the states or of the
     cones, and the switch `all` / `match`. The same search typed another way (spaces, case) is
     no change, and neither is what is typed in the box of the tags before a tag is chosen.
   * The change drops the selected task, the multiselect and the focus with its flight.
   * A click on a tag or path chip of the details is such a change: it sets the filter and the
     details close.
   * A task picked after the change (a click on a faded card, a link of a bar to a task `match`
     hides) is drawn and has its own look until the next change.

   The code is in `live/src/app.rs`: `Filters::key`, `drop_picks` and the field `filtered_by`.
   The key is one for the drop and for the replay (`SearchSet` is gone).

   Committed in 48f2e6e on the branch `focus-from-the-right-bar`; the owner chose "close both,
   commit, merge into `main` and push `main`". The branch itself is not pushed.

   Checked: `cargo test` in `live/` (77) and in `cli/`. In a browser, on a test server with a
   scratch `$HOME`: a click on a tag chip of the details set the tag and closed the details; a
   chip of a state dropped a focus (the golden border went); `match` dropped a selection; a
   typed search dropped a selection.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the plays of every agent
   that waits in the live).

</details>

## [done] remove selected from the first row
`1798034364` `ui`\
`<1798023786` `<1798032174`

remove selected from the first row and the functionality

<details><summary>A</summary>

A: The chip `selected` is removed: the first row of the filters is the switch `all` / `match`.

   The position that drew only the cones of the selection is gone, with its code and its test
   (`Show::Selected` in `live/src/app.rs`). A selection still keeps its cones lit and fades the
   rest.

   Committed in dbaf94d on the branch `focus-from-the-right-bar`; the owner chose "close both,
   commit, merge into `main` and push `main`". The branch itself is not pushed.

   Checked: `cargo test` in `live/` and in `cli/`. In a browser, on a test server with a scratch
   `$HOME`: the first row shows `all` and `match` only.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the plays of every agent
   that waits in the live).

</details>

## [done] tags and paths are chips in the task view too
`1798032728` `ui`\
`<1797432445` `<1797603641` `<1798032174`

highlight tags and paths in the task view the same way they are highlighted on task card (chips) in
explorer. click on them replacess corresponding filter values with value from the chip

Decided in the plan: a selected task is preserved from the filters like a focused one, so a change
of a filter no longer drops a selection (this replaces that rule of `1798032174`).

<details><summary>A · A</summary>

A: The details of a task show its tags and its paths as chips, and a click on one sets the search.

   * The tags are chips in the colours of the card, the paths chips in the colours of the project
     search; a hint on hover says what a click does.
   * A click on a tag chip makes it the only tag of the search; a click on a path chip makes it
     the only project. The other filters stay.
   * A change of a filter no longer drops a selection: a selected task, a multiselect and a
     focused task stay picked and drawn under any filter and under `match`, and only their cones
     are faded or hidden.

   The code is in `live/src/app.rs`: `panel`, `filter_by_tag`, `filter_by_project` and `shown`;
   `drop_picks` and the comparison of the filters per frame are removed.

   Committed in 7ec3d25 on the branch `focus-from-the-right-bar`; the owner chose "close, commit,
   merge into `main` and push `main`". The branch itself is not pushed.

   Checked: `cargo test` in `live/` (79) and in `cli/`. In a browser, on a test server with a
   scratch `$HOME`: the chips of a selected task; a click on a tag chip (the only tag of the
   search, the rest faded, the task still selected); a click on a path chip.

   Note: not confirmed in the browser: a second tag chip replacing the first (one click on `git`
   while `graph` was set left `graph`; the owner was using the page at that time) and `match`
   with a selected task that does not pass; the unit tests cover both.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the plays of every agent
   that waits in the live).

A: Follow-up: a click on a chip of the details now drops the selection, and the details close.

   The rule "a selected task is preserved from the filters" was replaced by `1798034365`: a
   change of any filter drops the selection and the focus, a click on a chip included.

   Committed in 48f2e6e.

</details>

## [done] search fields fade everything that does not match
`1798032174` `ui`\
`<1798023786` `<1798023534`

search fields should work as filters fading everything which is not mathcing them. only when match
is enabled the tasks not matching should be hidden. when match and selected enabled they work like
AND

Decided in the plan:

* a selection and a focus are transient states, the filters have priority: a change of a filter
  drops a plain selection;
* a focused task is not affected by the filters; its cones are, they are faded or hidden;
* `all`, `match` and `selected` are one switch, exactly one is on: `match` and `selected` are never
  on together, so there is no AND; switching between them keeps the selection;
* `all` is only a mode: it no longer switches the other chips off.

<details><summary>A · A · A</summary>

A: The chips `all`, `match` and `selected` are one switch, and the filters have priority over the
   selection.

   * The switch says what is drawn, exactly one of the three on: every task (`all`, the page opens
     so), only the filtered set (`match`), or only the selected tasks with their cones
     (`selected`; every task while nothing is selected). `all` leaves the other chips as they are.
   * Among the drawn tasks the search and the chips fade what they leave out, the cones of a
     selection too: a card is lit when it is in the cones and passes the filters.
   * A change of the search (the text, the tags, the projects) or of a chip of the states or of
     the cones drops a plain selection and a multiselect. A change of the switch keeps them.
   * A focused task is not affected: it stays focused and drawn, under `match` too, and only its
     cones are faded or hidden.

   The code is in `live/src/app.rs`: the enum `Show`, `shown`, `lit` and `drop_picks`.

   Committed in 18081d6 on the branch `focus-from-the-right-bar`; the owner chose "close both,
   commit, merge into `main` and push `main`". The branch itself is not pushed.

   Checked: `cargo test` in `live/` (77) and in `cli/` (110 unit, 18 integration). In a browser,
   on a test server with a scratch `$HOME`: with a focused task, a search kept the focus and
   faded the cones that do not match; `match` switched `all` off and hid the rest, the focused
   task staying.

   Note: not tried in the browser: the position `selected` and the drop of a plain selection (the
   owner was trying the page by hand at that time); the unit tests cover both. No chip clears the
   chips of the states at once any more. A click on a link of the right bar to a task that `match`
   hides now shows it, because it is focused.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the plays of every agent
   that waits in the live).

A: Follow-up: a change of a filter no longer drops a selection.

   The rule "a change of a filter drops a plain selection" was replaced by `1798032728`: a
   selected task is preserved from the filters like a focused one, and only its cones are faded
   or hidden. `drop_picks` is removed.

   Committed in 7ec3d25.

A: Follow-up: a change of any filter drops the selection and the focus, and `selected` is gone.

   * `1798034365`: a focused task is no longer kept under a filter change, and the switch counts
     as a filter, so a change of it drops the picks too. Committed in 48f2e6e.
   * `1798034364`: the switch has two positions, `all` and `match`. Committed in dbaf94d.

</details>

## [done] force focus with middle mouse button
`1798032175` `ui` `graph`\
`<1798023534`

force focus with middle mouse button

<details><summary>A</summary>

A: A click of the middle button on a card of the graph focuses its task: it is selected, its card
   has the golden border and the view flies to it, as from a link of a bar.

   It flies again for a task that is focused already. A drag with the middle button still pans.
   The click is read in `ui` of `live/src/app.rs`, on the card the graph says is hovered.

   Committed in 9bc4dec on the branch `focus-from-the-right-bar`; the owner chose "close both,
   commit, merge into `main` and push `main`". The branch itself is not pushed.

   Checked: `cargo test` in `live/` (75 at this commit). In a browser, on a test server with a
   scratch `$HOME`: a scripted middle click on a card focused it and the view flew to its cones.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the plays of every agent
   that waits in the live).

</details>

## [done] change focus animation steps
`1798030828` `ui` `graph`\
`<1798023534`

change focus animation steps

1. Zoom out until the focused task is on the screen
2. Center the focused task on the screen
3. Zoom in/out untill both cones up to N generations are visible on the screen

Decided while it was built: step 3 also pans, to use the room of the screen, and step 2 is dropped:
steps 1 and 3 are enough.

<details><summary>A</summary>

A: The flight of a focus has two steps of half a second each, in place of the three it had.

   1. Out: the view zooms out where it stands, with no pan, until the whole card of the task is on
      the screen. A task that is there already leaves nothing to do, and the step takes no time.
   2. Fit: the view is fitted to the task with its cones up to `N` generations: it zooms in or
      out and pans to their middle, never beyond the real size of a card.

   The fit of every card (the bird eye) is gone. The first frame is counted from the view the
   flight started on, which the flight keeps. The code is in `live/src/focus.rs` (`targets`) and
   in `step_flight` of `live/src/app.rs`.

   Decided by the owner while it was planned and built:

   * in the plan: the task stays in the middle in step 3, which only zooms;
   * then, on seeing it: step 3 may pan, so that the cones take the room of the screen;
   * then: step 2 (the pan that centres the task) is dropped.

   Committed in 4610bfc on the branch `focus-from-the-right-bar`; the owner chose "close, commit,
   merge into `main` and push `main`". The branch itself is not pushed.

   Checked: `cargo test` in `live/` (75) and in `cli/` (110 unit, 18 integration). In a browser,
   on a test server with a scratch `$HOME`: one flight sampled frame by frame, to a task that was
   on the screen (a pan of half a second, the size of the card unchanged).

   Note: a flight to a task that is off the screen (the zoom out) was not sampled in the browser:
   the owner was trying the page by hand at that time; the unit tests cover it.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the plays of every agent
   that waits in the live).

</details>

## [done] a click on a linked task focuses it
`1798030224` `ui` `graph`\
`<1798023534` `<1797502013`

trigger focus on task by clicking the blocks and blocked by tasks in the task view on the right side
bar

Decided in the plan: every task link of the right bar focuses, the list of a multiselect too.

<details><summary>A</summary>

A: A click on a task link of the right bar focuses the task: it is selected, its card has the
   golden border and the view flies to it, as from a session card.

   * the links under `blocked by` and `blocks` in the details of a task;
   * the list of a multiselect; the click ends the multiselect, as before.

   Both call the `focus_on` of the session cards, in `live/src/app.rs`.

   Committed in 80e44f4 on the branch `focus-from-the-right-bar`; the owner chose "close, commit,
   merge into `main` and push `main`". The branch itself is not pushed.

   Checked: `cargo test` in `live/` (71) and in `cli/` (110 unit, 18 integration); no new test,
   the change only calls a function that is covered. In a browser, on a test server with a scratch
   `$HOME`: a click under `blocked by`, one under `blocks` and one in a multiselect list.

   Note: a focus on a direct neighbour also flies out to the bird eye and back, as every focus
   does.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the plays of every agent
   that waits in the live).

</details>

## [done] animated layout change for a focus from a card
`1798023534` `ui` `graph`\
`<1798020976` `<1797437626` `<1798020620`

there should be 3 phases of the animation:
1. Bird eye view This effectively means to do the fit-to-screen call, but with animation, not
   instant like default behavior.
2. Find task Do the multiselect of the task and its upper and lower cone and do the panning in
   animated way centering the task.
3. Do the limited fit-to-screen of the task with its cones. Do the animated version of the fit to
   screen zooming in on the task and its cones up to the `N`th genernation. Let `N` be 10 by
   deafault. This will allow user to see the context and not lost the trac of the task.

As we are removing pin functionality you can use the golden selection for the focused task. Lets
call this ffunctionality focus and for now the only way to trigger it is from the session card

<details><summary>A</summary>

A: A click on a task of a session card focuses it: the task is selected, its card has a golden
   border, and the view flies to it in three phases of half a second each.

   1. Bird eye: a fit of every drawn card.
   2. Find: at that zoom, a pan to the task with its cones up to `N` generations; all the panning
      is here.
   3. Close: a zoom in on them, with no more pan, never beyond the real size of a card.

   `N` is 10; the slider `focus generations` of `visual` changes it. A phase with nothing to move
   takes no time. A press, the wheel or a pinch on the graph, space, `r`, Esc and a change of tab
   end the flight; another selection ends the focus. The view the flight ends on is kept as the
   owner's layout.

   Decided by the owner while it was planned and built:

   * a focus selects only the task: its cones are not selected, they stay lit and the rest is
     faded, as for any selection;
   * focus is a state that triggers the flight of the view and the selection of the task;
   * step 2 pans to the middle of what step 3 shows, not to the task, so that step 3 only zooms.

   Committed in 20556e6 on the branch `filter-match-refactor-and-selected`; the owner chose
   "close, commit, merge into `main` and push `main`". The branch itself is not pushed.

   Checked: `cargo test` in `live/` (71) and in `cli/` (110 unit, 18 integration). In a browser,
   on a test server with a scratch `$HOME`: the golden card, two flights frame by frame (the
   middle stays still while step 3 zooms), a focus in the tab `areas`.

   Note: not tried in the browser: the slider, and ending a flight by hand. A task that `match`
   hides is not focused: the click selects nothing, as before. While it was tested, real clicks on
   the session card once left another task focused than the one clicked last; scripted clicks did
   not show it again. A hover hint added to those links was removed as a guess at the cause (a
   hint can open over the next link); the cause is not confirmed.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the plays of every agent
   that waits in the live).

</details>

## [done] filter match refactor and selected
`1798023786` `ui`\
`<1797511887` `<1797448354` `<1797500702`

remove the match filter functionality as it works now.

In the first row, by the `all` there should be `match` and `selected`:
* match - hides tasks that are not matching current filters
* selected - hides the task which are not selected or multiselected.

match and selected could be triggered toggether.

all behaves as now - switches off all filters including match and selected functionality.

when there are some filters and match is not enabled we just fade what is not in the filtered set.
(like we do now). when we select or focus task we also include in selection its cones (like we do
now), others are faded if selected is not enabled.

<details><summary>A · A</summary>

A: The search, the tags, the projects and the chips of the live page make one filtered set; the
   chip `match` hides what is outside it and the new chip `selected` hides by the selection.

   * The first row is `all`, `match`, `selected`; the old `match` row is gone.
   * `match` off: every task is drawn, the ones outside the filtered set are faded. `match` on:
     they are hidden.
   * `selected` on: only the selected tasks and their cones are drawn; with nothing selected it
     hides nothing. With `match` too, a task must pass both.
   * `all` switches every chip off, `match` and `selected` too; the search stays.
   * The counter says `N match · ...` when `match` is off and something is faded.

   Decided by the owner while it was planned:

   * every filter fades when `match` is off, the state chips, `blocked by` and `unblocks` too;
   * the page opens with `all` on: every task, the closed ones too, none faded;
   * a card is in one of four states: focused, selected, lit (the normal state, the same as not
     faded) or faded. A selection keeps the cones of its tasks lit and fades the rest.

   Added with the plan: a state row with no chip on lets every state through (it showed nothing
   before), so `all` is on exactly when no chip is, and is no stored flag.

   Committed in 871a53a on the branch `filter-match-refactor-and-selected`; the owner chose
   "close, commit, merge into `main` and push `main`". The branch itself is not pushed.

   Checked: `cargo test` in `live/` (62 at this commit) and in `cli/`. In a browser, on a test
   server with a scratch `$HOME`: the opening state, a state chip with `match` off and on, a
   selection with `selected` off and on, `all`.

   Note: not tried in the browser: typing in the search box and a multiselect with `selected` on
   (unit tests cover both). The page now loads the closed tasks from the start, and whenever
   `match` is off. A selected task that `match` hides loses the selection.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the plays of every agent
   that waits in the live).

A: Follow-up: the chip `selected` and what it did are removed by `1798034364`.

   Committed in dbaf94d.

</details>

## [done] do not use fit and view reset on mode changes
`1798020976` `ui` `graph` `cli`\
`<1798020751` `<1798020620` `<1797438620`

keep the user configured layout; even between on and off states of live; if use closed the live with
`tf live stop` or refreshed the page the layout should be stored. only user and still not defined
automation can use fit and layout reset. every node move or zoom or pan should be saved as part of
user layout. use some debounce mechanism for high frequency layout updates.

<details><summary>A</summary>

A: The layout of the live page is the owner's: for each tab the place of every card, the zoom and
   the pan stay as they were left, and are kept in `~/.tf/.tf.db`.

   * An update of the tasks, a filter, a change of tab and a bar that opens or closes do not fit the
     view and do not lay the cards out again. A new card gets a place beside the cards it is linked
     to.
   * The picture is the same after a reload of the page and after `tf live stop` and `tf live`.
   * The page sends a change once the layout has rested for 500 ms (`POST /layout`, lines of text)
     and what is left when it closes; a change made while the server is away is sent when it is
     back.
   * The view is fitted only by space and the `fit` box; the cards are laid out again only by `r`,
     `reset`, `restart` of the areas and the sliders of the geometry of the tree; and once for a tab
     with no layout yet.

   Found while checking, and fixed: a bar that opened or closed made the library fit the view (it
   took the graph for a new one), and then moved the picture by twice the width of the bar. The
   graph view has an id of its own now, and the pan is kept from the corner of the page.

   Committed in 332df7e on the branch `tf-new-behaves-like-a-queue`; the owner chose "close, commit,
   push to `tf-new-behaves-like-a-queue`, merge into `main` and push".

   Merge request: https://github.com/blitzarx1/tf/compare/tf-new-behaves-like-a-queue?expand=1

   Note: `r` in the areas tab restarts its force layout. The place of a deleted task stays in the db
   until a reset of that tab. The open tab, the filters and the visual settings are not kept. Two
   open pages do not follow each other's layout: the last change wins.

   Deploy: `tf update`, then `tf live stop` and `tf live`.

</details>

## [done] sqlite intergration for persistance layer
`1798020751` `cli` `ui` `install`\
`<1797437626` `<1797343881`

1. the data should be store in the `~/.tf`;
2. store sessions as the first persistent item;

<details><summary>A</summary>

A: The state of the live view is kept in `~/.tf/.tf.db` (SQLite, `rusqlite` with the bundled
   library), written by the live server only; the sessions are the first thing in it.

   * The running sessions and the history (the last 50) are there again after `tf live stop` and `tf
     live`; the agent of a running session speaks to the new server.
   * An agent the server had started and that still planned when it stopped comes back as `failed`,
     with the line that resumes it; its session ends and frees its tasks.
   * The file holds nothing about a task: deleting it loses the sessions and no task (`AGENTS.md`,
     value 3). When it cannot be opened the server says so in its log and works in memory.
   * Decided by the owner in the plan: only the state of the live view, not a cache of the tasks.

   Committed in 958f6ae on the branch `tf-new-behaves-like-a-queue`; the owner chose "close, commit,
   push to `tf-new-behaves-like-a-queue`, merge into `main` and push".

   Merge request: https://github.com/blitzarx1/tf/compare/tf-new-behaves-like-a-queue?expand=1

   Note: the install needs a C compiler now (`cc`; `install.sh` and `tf update` check it), and the
   first build is longer. There is no migration code: a later change of the schema means deleting
   the file by hand.

   Deploy: `tf update`, then `tf live stop` and `tf live`. This one stop still ends the running
   sessions (the old server has no store); the later ones keep them.

</details>

## [done] remove pin/unpin functionality
`1798020620` `ui` `graph`\
`<1797948805`

<details><summary>A</summary>

A: The pin is removed from the live page.

   * Gone: the `pin` / `unpin` button of the details, the middle click, the tab `pinned` with its
     own set of filters, the ring and the `pin` mark on a card.
   * Left: two tabs, `tree` and `areas`; the chips `blocked by` and `unblocks` still show the cones.

   Committed in 7da7a1f on the branch `tf-new-behaves-like-a-queue`; the owner chose "close, commit,
   push to `tf-new-behaves-like-a-queue`, merge into `main` and push".

   Merge request: https://github.com/blitzarx1/tf/compare/tf-new-behaves-like-a-queue?expand=1

   Deploy: `tf update`, then `tf live stop` and `tf live`.

</details>

## [done] the arrows stay when tasks are removed
`1798020602` `ui` `graph`\
`<1797438620`

<details><summary>A</summary>

A: No arrow stays when the last card leaves the tree.

   Root cause: the page marked "route the wires again" with an empty list of card places, which is
   also the list of a graph with no card. When the last card left (every state chip off, a `match`
   that finds nothing) the two were equal, nothing was routed and the old wires stayed painted. The
   mark is a value of its own now, and a regression test drives the case.

   Committed in aabc153 on the branch `tf-new-behaves-like-a-queue`; the owner chose "close, commit,
   push to `tf-new-behaves-like-a-queue`, merge into `main` and push".

   Merge request: https://github.com/blitzarx1/tf/compare/tf-new-behaves-like-a-queue?expand=1

   Deploy: `tf update`, then `tf live stop` and `tf live`.

</details>

## [done] `tf new` puts the task at the end of the todo list
`1798021182` `cli` `skill`\
`<1797414389` `<1797500774`

<details><summary>A</summary>

A: `tf new` is a queue: a new task goes last of its group, and `--first` puts it first.

   * In the open group it goes after the last open task, before the backlog; with `-b`, last of the
     backlog.
   * `--batch` keeps the order of its titles either way.
   * The skill `tf`: an agent passes `--first` only for a task the session works at once (`tf
     <description>`).

   Committed in 93ad3a5 on the branch `tf-new-behaves-like-a-queue`; the owner chose "close, commit,
   push to `tf-new-behaves-like-a-queue`, merge into `main` and push".

   Merge request: https://github.com/blitzarx1/tf/compare/tf-new-behaves-like-a-queue?expand=1

   Deploy: `tf update`.

</details>

## [done] a planned task is locked and can not be played
`1797603750` `ui` `cli` `skill`\
`<1797607924` `<1797843336` `<1797502014`

Decided in the plan:

* a task of a running session, or of a play that waits to be taken, is locked: it has no play, and
  its card says `· locked`;
* a play an agent takes is added to its session at once, before plan mode, so that the lock holds
  while the plan is made;
* a `plan ready` session that nobody resumes gets an `end` button on the page, which frees its
  tasks; the page ends no other session, so it still cannot touch an agent that works.

<details><summary>A</summary>

A: A task of a running session, or of a play that waits to be taken, is locked: it has no play, its
   card says `· locked`, and the server refuses a second play of it.

   * The lock ends with the session, or when the play is taken.
   * Rule 12 of the skill `tf`: an agent adds a play it takes to its session at once, before plan
     mode, so the lock holds while it plans.
   * A session whose plan is ready and that nobody resumed has an `end` button on its block: it ends
     the session and frees its tasks. The page ends no other session (`409`);
     `tf session end <goal>` ends any.

   Committed in d2fb4e4 on the branch `bug-task-type`; the owner chose "close, commit, merge into
   `main` and push".

   Note: a session of an agent that went away without `tf session end` keeps its tasks locked until
   that command is run or the live restarts.

   Deploy: `tf update`, then restart `tf live`.

</details>

## [done] done or rip tasks should not be playable
`1797607924` `ui` `cli`\
`<1797502008` `<1797502013`

Decided in the plan:

* only an open task is played, the set `tf -t` takes: ⬜, ❔, 🌱 and 🐞; ✅, 🪦, 💤 and 🔁 have no play;
* one rule, on the server: the graph says for each task why it has no play, and `POST /play` skips
  such ids by the same rule;
* a multiselect plays its playable tasks: the button says `▶ play 3 of 5 tasks`, its hint names the
  skipped ones and why, and it is off only when none can be played.

<details><summary>A</summary>

A: Only an open task is played: ⬜, 🐞, ❔ and 🌱, the set `tf -t` takes. ✅, 🪦, 💤 and 🔁 have no play.

   * One rule, on the server: the graph gives every task its `noplay` reason, and `POST /play` skips
     such ids, names them in its answer and answers `409` when none is left.
   * The play button is off for such a task, and a small line under it says why.
   * A multiselect plays the tasks it can: `▶ play 2 of 4 tasks`, with a line for each task it
     leaves.

   Committed in d2fb4e4 on the branch `bug-task-type`; the owner chose "close, commit, merge into
   `main` and push".

   Deploy: `tf update`, then restart `tf live`.

</details>

## [done] a copied agent session appears twice in the live
`1797843336` `ui` `cli` `skill`\
`<1797603623`

Root cause: the server knows the session of the agent it started only by the header `Tf-Run`, which
`tf session` sends from `TF_AGENT_RUN`. The background process has the variable, the session resumed
in a terminal does not: its `tf session start` with another first id makes a second session, and
nobody ends the one the server registered.

Decided in the plan:

* the line that resumes the session carries the run: `TF_AGENT_RUN={run}` in the resume line of an
  agent, so the session names itself and the server does not guess;
* a word of that run after its process has ended turns it from `plan ready` to `resumed`.

<details><summary>A</summary>

A: A session resumed with the line of the live page is now the session the live started: one block
   on the page, shown as `resumed`, whatever goal it starts with.

   * The line that resumes carries the number of the agent:
     `cd <root> && TF_AGENT_RUN=<n> claude --resume <session>` (the same for `codex`; a custom
     `<name>.resume=` line uses `{run}`).
   * A word of that agent after its process ended turns it from `plan ready` to `resumed`; the
     session it starts takes the place of the one the server registered.
   * Rule 12 of the skill `tf` tells the resumed agent to start its session after the approval and
     never to unset the variable.

   Checked with a script agent on a scratch home: a `tf session start` with another goal left one
   session, `resumed`. Not checked with the real `claude` or `codex`.

   Committed in d2fb4e4 on the branch `bug-task-type`; the owner chose "close, commit, merge into
   `main` and push".

   Note: a session resumed another way (the picker of `claude --resume`) is not known as that agent;
   the `end` button of 1797603750 clears the block it leaves.

   Deploy: `tf update`, then restart `tf live`.

</details>

## [done] bug task type
`1797952707` `format` `cli` `skill` `ui`\
`<1797417985` `<1796901675`

Decided in the plan: a bug is a pic of its own, 🐞, not a type property and not a tag.

* 🐞 is open, in the first group with ⬜, ❔ and 🌱: `tf <n>`, `tf list`, `--next` and `tf deps` take
  it as they take ⬜. It is worked as a task, the root cause first, and closes as ✅;
* `tf new --bug` writes 🐞, with or without `--agent`; it does not combine with `-b` or `-q`;
* `tf bug <id>...` turns an open task into 🐞, `tf todo` turns a 🐞 back into ⬜;
* `tf list --state bug`;
* a 🐞 with no tags was typed by the owner: its plan prepares it as a draft and it stays 🐞; a 🌱
  whose words describe a bug is turned with `tf bug`;
* the live page: its own colour, a `bug` filter chip and `· bug` on the id line of the card.

<details><summary>A</summary>

A: A bug is the pic 🐞: an open task, picked by `tf <n>`, `tf list`, `--next` and `tf deps` as ⬜ is,
   worked root cause first and closed as ✅.

   * `tf new --bug` writes one, with or without `--agent`; the flag stands before or after the
     title.
   * `tf bug <id>...` marks an open task (a closed one and a job are refused), `tf todo <id>` makes
     it ⬜ again, `tf list --state bug` lists them.
   * The live page: a red card with `· bug` on its id line and a `bug` filter chip.
   * `base.md`, the skills `tf` and `tf-task` and the README describe it.

   Also fixed: `tf todo` moved a draft to the end of the open tasks, which changed the priority of
   the owner. A task that stays in its group now keeps its place.

   Follow-up in the same session: every state has a filter chip of its own on the page (`question`
   is new; the `todo` chip covered it before), and the question is white, not yellow: gold is kept
   for the pin.

   Committed in d2fb4e4 on the branch `bug-task-type`; the owner chose "close, commit, merge into
   `main` and push".

   Deploy: `tf update`, then restart `tf live`. Write 🐞 in a `tf.md` only after that: an older cli
   does not know the pic and never writes a file it cannot read.

</details>

## [done] live: the pin is a mode of its own, a `pinned` tab
`1797948805` `ui` `graph`\
`<1797850132`

task pin should have a separate mode like whe have `tree`, `area`, we should have `pinned`. it would
resolve confusion in understanding diff between filters and pin. pin mode should have task defined,
and it provides task's set for filtration and viewing only from the upper or lower cone of the
pinned task. if there is not pinned task. the pin mode tab shows the placeholder - instruction how
to pin the task and what it does in the right sidebar leaving the exploration area whether it is
tree or area as it was, and giving chance for the user to pin a task. the pinned task cones
representation depends on the mode which was selected before pin, if it was tree - pinned view is a
tree, area - area

Chosen by the owner in the plan:

* the pinned mode has its own filters (search, tag and project boxes, `match`, chips); they start
  with the six state chips on, and the filters of `tree` and `areas` are not touched by a pin;
* a click on `tree` or `areas` keeps the pin: the `pinned` tab returns to its cone;
* with no pinned task the `pinned` tab shows the placeholder in place of the filters, and the
  details of a clicked task under it.

<details><summary>A</summary>

A: The panel of the live page has three tabs, `tree`, `areas` and `pinned`: the pin is a mode, not
   a filter; the owner chose "close, commit, merge into `main` and push `main`".

   * `pin` (the button of the details, or a middle click on a card, from any tab) opens `pinned`:
     only the task, what blocks it and what it blocks are drawn, in the layout of the tab it was
     opened from.
   * The pinned view has its own search, boxes, `match` and chips, which start with the six state
     chips on. A pin no longer switches on `blocked by` and `unblocks`, and it does not touch the
     filters of `tree` and `areas`.
   * `tree` and `areas` keep the pin: the card keeps its amber ring, the name of the tab `pinned`
     is amber, and the tab finds its filters as they were left.
   * `unpin` (in the line `pinned <id>` under the tabs, in the details, or a middle click on the
     pinned card) goes back to the tab of the layout. The chip `pin <id> ×` is removed.
   * `pinned` with no pinned task leaves the graph as it was and shows the placeholder: what a pin
     does and how to make one.

   Added to the plan while it was built:

   * a new pin, and a pin moved to another task, start with fresh pinned filters;
   * in the areas layout the fit after a pin follows the cards until the force layout rests. It
     fitted the first frames only, so the cone ended up off the screen; that was so before this
     task too.

   Committed in cc2e6b4 on the branch `the-pin-is-a-mode-of-its-own`, merged into `main` with a
   merge commit; `main` is pushed, the branch itself is not.

   Checked: `cargo test` in `live/` (45) and in `cli/` (99 unit, 17 integration). In a browser, on
   a test server with a scratch `$HOME`: the placeholder, pin from `tree` and from `areas`, the
   pinned filters kept across a visit to `tree`, typing in the search box with a pin on, moving
   the pin, unpin by the button and by a middle click.

   Note: not tried: a pinned task that leaves the data while it is pinned, and a replay (`P`)
   across a change of tab.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the sessions of every
   agent in the live).

</details>

## [done] `pin` task functionality
`1797850132` `ui` `graph`\
`<1797511887` `<1797368584` `<1797603641`

Add a button to task preview on the sidebar with name `pin`. Pressing it `pins` the task: to already
existing filtration new filtration constantly applies - the task are filtered by existing in the
upper or lower cone of the pinned task. Search, and tags and project filters also respect the pinned
task. Also add a kebinding - Middle mouse click on a task - pins it. Also make the pinned task
visually selected. It should be different from `selected` visualisation.

<details><summary>A</summary>

A: The live page pins one task: on top of every filter only its two cones and the task itself stay
   drawn; the owner chose "close, commit, merge into `main` and push `main`".

   * A `pin` / `unpin` button beside `▶ play` in the preview, and a middle click on a card. `pin`
     on another task moves the pin; a line `pin <id> ×` in the filter area removes it.
   * The search, the `N found` count, the tag box and the project box hold only the tasks of the
     cone.
   * The pinned card has an amber ring and a `pin` tab; the selected one keeps its white border, so
     a card that is both shows both.
   * The pin is state of the page: a reload drops it, as it drops the search.

   Added by the owner while it was planned:

   * pinning switches on `blocked by`, `unblocks` and the six state chips, so both cones show at
     once;
   * unpinning puts the chips back as they were just before the pin.

   Added to the plan while it was built: pin and unpin lay the graph out again and fit the view,
   because cards that came back one by one gave a scrambled picture.

   Committed in eaddcc2 on the branch `pin-task-functionality`, merged into `main` with a merge
   commit; `main` is pushed, the branch itself is not.

   Checked: `cargo test` in `live/` (44) and in `cli/` (99 unit, 17 integration). In a browser, on
   a test server with a scratch `$HOME`: pin by the button and by a middle click, moving the pin,
   unpin by `×` and by a second middle click, the chips going on and coming back, the tag box, the
   two looks side by side.

   Note: not tried in the browser: typing in the search box with a pin on, and a middle drag. In
   the first scripted run the view zoomed out and a card jumped after a left click that followed a
   middle click; three reruns did not show it again, so the cause is not known (the synthetic
   pointer events are the guess).

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the sessions of every
   agent in the live).

</details>

## [done] the live starts agents with the owner's `PATH`
`1797840340` `ui` `cli`\
`<1797603623`

The owner's words: "playing the draft task in tf live, which was started from compile mode with just
`tf live` fails with error. please check scrrenshot". The card of the failed session said: "`claude`
is not on the PATH of the live: set the other agent (`tf agent set`), then `tf live stop` and `tf
live`".

The cause: the detached server keeps the environment of the process that started it. Emacs compile
mode has no `~/.local/bin` on its `PATH` (`~/.zshrc` adds it), so `sh -c "claude ..."` ended with
`command not found`.

Decided in the plan: when the server starts it asks the login shell of the owner for its `PATH`
(`$SHELL -l -i -c`, with a timeout) and starts every agent with that `PATH`; when the shell gives
none, the agent gets the `PATH` of the server and `~/.tf/.live.log` says so. The note of a failed
start names the `PATH` that was used.

<details><summary>A</summary>

A: The server of `tf live` now starts its agent with the `PATH` of the owner's login shell, so a
   live started from Emacs compile mode finds `claude`; the owner chose "close, commit, merge into
   `main` and push `main`".

   * When the server starts it runs `$SHELL -l -i -c` once (5 s at most) and reads the `PATH`
     between two marks; every agent is started with it, still under `sh -c`.
   * With no `$SHELL`, or a shell that gives no `PATH`, the agent gets the `PATH` of the server
     and `~/.tf/.live.log` says why.
   * The card of an agent that is not found names whose `PATH` was searched: "`claude` is not on
     the PATH of `/bin/zsh -l -i`: install it or set the other agent".

   Committed in 759cee4 on the branch `live-agent-path-of-the-login-shell`, merged into `main`
   with a merge commit; `main` is pushed, the branch itself is not.

   Checked: `cargo test` in `cli/` (99 unit, 17 integration). On a scratch `$HOME` with
   `PATH=/usr/bin:/bin` and a `.zshrc` that adds the folder of a script named `claude`: the build
   of `main` gave `failed` (`sh: claude: command not found`), the new one `plan ready`.

   Note: the session started right after the task was written, not before: the cli makes the id.
   A play on the real page with the real `claude` was not run.

   Deploy: `tf update`, then `tf live stop` and `tf live` (the stop ends the sessions of every
   agent in the live).

</details>

## [done] the live starts a background agent for a play
`1797603623` `ui` `cli` `skill`\
`<1797603642` `<1797502008`

The owner's words: "when tf live is started it should be started not by detached process, but by an
orchestrator agent, which only task is to direct the `played` task to the needed agent. if the
project agent is not ran for the selected task to play the orchestrator starts the agent.
orchestrator itself can be ran as a detached process and `host` and handle requests from live
instance". "Can we start a background codex/claude session in plan mode and give user a link with
`resume` command template which user can copypaste to agent prompt and resume the corresponding
background agent session". "make it easy in ui to copy the resume session for claude or codex. we do
not need to create for all supported agents, there should be just one". "default agent should be set
by tf cli command for example, tf agent set, when tf live starts by the agent it calls it command in
advance to set the agent for the whole live instance".

Decided in the plan:

* the orchestrator is the detached `tf live` server, a process of the cli that works by rule, not an
  LLM (core value 1, deterministic);
* the rule for a play of the tasks of one root: an agent that waits there gets it; else it is queued
  for the running session or for the agent already started for that root; else the orchestrator
  starts an agent with those ids;
* one agent for the whole live instance: `tf agent set claude|codex` writes `~/.tf/agent`, `tf
  agent` prints it, the server reads it once when it starts; rule 12 of the skill sets it before `tf
  live`; with no file it is `claude`;
* the start is a background process in the root folder, in plan mode (read-only for Codex); the
  profiles of `claude` and `codex` are built in, `start=` and `resume=` lines of the file win over
  them;
* the page shows the agent of a session, its state (`planning`, `plan ready`, `failed`) and the
  resume command with a copy button, on the session card and in the task details;
* the server answers a `POST` only from its own origin;
* the work starts with a spike on the real `claude` and `codex`: a profile is built in only as the
  spike proves it.

<details><summary>A</summary>

A: The server of `tf live` now places every play by rule and starts an agent when none listens;
   the owner chose "close and commit" for all six tasks of the plan.

   * The rule, for the tasks of one project: an agent waits there (`tf session wait`) and gets
     the play; else it is queued for the session that runs there; else the server starts its
     agent on those tasks, in the folder of the project, with the output in
     `~/.tf/.agents/<n>.log`. The play button is always on and its hint says which of the three.
   * `tf agent` prints the agent, `tf agent set claude|codex` writes `~/.tf/agent`. The server
     reads it once, when it starts (`claude` with no file), and `tf agent set` says when a
     running live keeps another. `<name>.start=` and `<name>.resume=` lines in the file give
     another agent, or replace a built-in line.
   * The page: the session block of a started agent shows `<agent> · planning`, then
     `plan ready` (a green frame) or `failed` with the log, and the line that resumes the
     session with a `copy` button; a click on the line copies too. The details of a task of that
     session show the same.
   * Safety: the server answers only a request that names it as its host (`127.0.0.1:<port>` or
     `localhost:<port>`), and a change only without an `Origin` (the cli) or with its own.

   The spike with the real agents, and what it changed against the plan:

   * `claude -p "/tf -t <ids>" --permission-mode plan --session-id <uuid>` holds: every `tf`
     command ran with no terminal, nothing was changed, the plan is the output, and
     `claude --resume <uuid>` has it. But its background `tf session wait` kept the process alive
     and woke it again and again, so `tf session wait` returns at once when `TF_AGENT` is set.
   * `codex exec --json -s read-only '$tf -t <ids>'` makes the plan and names its session in its
     first event, and `codex resume <id>` has it. But its sandbox lets no `tf` command reach the
     server (no loopback, no writes): `tf live` and `tf session start` do nothing there.
   * So the server registers the session itself when it starts an agent, the same for both; the
     session an agent then starts on its own (`TF_AGENT_RUN`) takes its place.

   Also fixed: a `tf session wait` that was stopped kept its project "listening" until its
   timeout and would have swallowed a play; the server now sees that the agent went away.

   Checked: `cargo test` in `cli/` (97 unit, 17 integration) and `live/` (42). On a scratch
   `$HOME`: a play started a script agent and then the real `claude`, which showed `plan ready`
   after 54 s with nothing changed in the project; in the browser the block, the frame and the
   `copy` button (the clipboard held the whole line); a `POST` with a foreign `Origin` got 403.

   Note: Codex was run by the orchestrator's rule only by hand, not through a play on the page.
   An interactive Codex decides by its own sandbox whether its `tf session` commands reach the
   server.

   Deploy: stop the old per-project lives with the old binary (`tf live stop --all`), then
   `tf update`, `tf sync` and `tf live`.

</details>

## [done] live: project search and project halos
`1797603641` `ui` `graph`\
`<1797603642` `<1797427479` `<1797438833`

The owner's words: "We should also add new search field in filters block near the tags search - we
should add project search, which filters tasks by project. It should also have its own halo in the
area plot. So tagged area plot becomes just area plot. We can enable or disable halos for tags or
projects. halos for tags and project can live together. projects halo should have the same
configurable forces as tags halo."

Decided in the plan:

* a project box under the tag box, the same widget; a task passes when it is in any chosen project,
  the tags still require all;
* the forces are written once over a group kind (tag, project): `tag_halos`, `project_halos`,
  `tag_pull`, `tag_alien_push`, `project_pull`, `project_alien_push`; the two kinds act together;
* project halos are drawn under the tag halos, in a colour family of their own, labelled with the
  project; "tagged areas" becomes "areas".

<details><summary>A</summary>

A: The filters have a project box under the tag box, and the areas view draws a halo per project
   beside the halos of the tags; the owner chose "close and commit" for all six tasks of the plan.

   * Search: `search project` suggests the five projects that fit the text, with the number of
     their tasks. A task passes when it is of any chosen project; the tags still require all. The
     counter line gains `n projects`.
   * Halos: a project halo is drawn under the tag halos, paler, with its name at the bottom left
     (a tag has its name at the top left). The two kinds act together on a card.
   * Settings (`visual`): `tag halos` and `project halos` switch each kind; `pull by a shared
     project` and `push aliens out of a project` beside the two sliders of the tags.
   * In the code the pull and the alien push are written once over a kind of group
     (`areas::Kind`); `Params` has `tag_halos`, `tag_pull`, `tag_alien_push` and the same three
     for the projects.

   Note: the pull of a project is not quite the pull of a tag. With the rule of the tags (the
   whole pull for every pair of cards) a project of 82 tasks piled its cards on each other: 665
   pairs of cards lying deep on each other in the `all` view, against 66 with the tags alone. A
   project of more than 8 cards now shares its pull, so that it pulls a card as hard as a project
   of 8 does (128 such pairs). The tags keep their rule: sharing their pull too let the push of
   the aliens drive the cards to the edges of one big box.

   Checked: `cargo test` in `live/` (40) and `cli/`; in the browser on a scratch live with copies
   of the 11 real `tf.md` (258 tasks, 16 projects): the box filters, each kind of halo on and
   off, the clusters move, no console errors but the missing favicon.

</details>

## [done] one detached `tf live` for all projects
`1797603642` `ui` `cli` `skill`\
`<1797603643` `<1797510750` `<1797436173` `<1797436167`

The owner's words: "single `tf live` instance for all sessions and projects. When agent or human
call `tf live`, the `tf` cli checks if there is already running `tf live` exists and connects to it,
if not - creates new. Metadata for `tf live` goes to `~/.tf` and not in project `.tf` as it does
now. When agent starts session in live it can now be not the only running session. So sessions now
can run in parallel. All tasks from all `.tf` in the system are now shown in single `tf live`
instance. To do it we need to add new task property in live: `project`. It should correspond with
task property `path` but should always be relative to `~`."

Decided in the plan:

* `tf live` asks the server of `~/.tf/.live` (`GET /ping`); when none answers it takes a lock and
  starts itself detached (`tf live --serve`, the log in `~/.tf/.live.log`), prints the url and
  exits; the browser opens only when no page is connected; `tf live stop` stops it, `--all` goes;
* the sources are `~/.tf/tf.md` (when it exists) and the index, read again each poll, each with the
  merge base of its own repository;
* a node gets `root` (the home of its `.tf`) and `projects`: its chips joined to the home and made
  relative to `~`, or the home itself for a task with no chip;
* sessions run in parallel and by project: `tf session start|wait|picked` send the root of the
  nearest `.tf`; a play is queued per root and goes to an agent that waits there; `listening` is the
  list of the roots with a waiter or a session;
* the tab is `tf live`; a session card and the task details show the project.

<details><summary>A</summary>

A: One `tf live` now serves every registered `.tf` and every agent; the owner chose "close and
   commit" for all six tasks of the plan.

   * `tf live` asks the server recorded in `~/.tf/.live` (`GET /ping`); when none answers it starts
     one, detached (own process group, output in `~/.tf/.live.log`), under the lock
     `~/.tf/.live.lock`, prints the url and returns. The browser opens only when no page is
     connected. `tf live stop` stops it; `--all`, `.tf/.live` and `~/.tf/.live.d` are gone.
   * The server reads the index each poll, keeps a merge base per repository and draws one graph
     over all the files. A task carries `root` and `projects` (relative to `~`); the details and the
     session cards show them.
   * Sessions run in parallel, one or more per project: `tf session` sends the home of the nearest
     `.tf`, a play and the picks are routed by project, a multiselect over several projects is
     split. The play button is on only when every picked task has an agent in its project.
   * Found on the way: two `tf init` in one second gave the template task the same id; `tf init`
     now takes an id no registered file uses.

   Checked: `cargo test` in `cli/` (86 unit, 17 integration) and `live/` (35); a scratch `$HOME`
   with copies of the 11 real `tf.md`: two `tf live` at once start one server, a third connects,
   plays reach only the agent of their project; the page in the browser shows both projects, the
   project line and the session card.

   Deploy: stop the old per-project lives with the old binary (`tf live stop --all`), then
   `tf update` and `tf sync`.

</details>

## [done] links join tasks of different projects
`1797603643` `cli` `format` `skill`\
`<1797603644`

The owner's words: "this approach unblock linking tasks from other projects".

Decided in the plan:

* no new syntax: `<id` and `>id` name a global id, unique across the registered `.tf`; on a
  duplicate the first `.tf` in index order wins, with a warning;
* the cli builds one graph over the nearest file and every registered one; `tf deps` prints a task
  of another `.tf` as `<id>[<state>]@<home relative to ~>`; `tf list --link/--ready/--blocked` and
  `--sort graph`, the guard of `tf done` and the cycle check of `tf new` use that graph;
* writes stay in the nearest file; a state command for a task of another `.tf` fails and names its
  root; `tf new` takes an id that no registered `.tf` uses;
* an open blocker of another project is planned in the same plan, as any other (the owner's choice);
  work in several repositories follows the worktree rule of `base.md`.

<details><summary>A</summary>

A: a `<id` or `>id` chip may name a task of any registered `.tf`; the cli builds one graph of all.

   * `tfmd::World` reads every registered `tf.md`; a command works its own file plus the tasks of
     the others (`Others`); of tasks that share an id it sees its own, else the one of the first
     file of `tf roots`, and names the pair of files on stderr;
   * `tf deps` follows a link into another file and prints such a task as
     `<id>[<state>]@<home folder relative to ~>`; `--ref` reads the nearest file from the ref, the
     others from the disk;
   * `tf list --link`, `--ready`, `--blocked` and `--sort graph` count a blocker of another file;
     `--next` may return one, with the path of its file;
   * `tf done` refuses while a blocker of another file is open; a state command for a task of
     another file fails and names that file;
   * `tf new --after/--before` accepts ids of other files and checks the cycle over all of them;
     the chip is written on the new task only, and the new id is one that no registered file has;
   * `## links` of `skill/base.md`, rule 9 and `## deps` of `skill/SKILL.md` and the README say so;
   * `cargo fmt` and `cargo test` pass, with `cli/tests/links.rs` for two projects in a fake
     `$HOME`;
   * branch `tf-index-and-one-live`, closed and committed, not pushed (the owner's choice).

</details>

## [done] `tf list --all` and `--root` read other projects
`1797603644` `cli` `skill`\
`<1797603645`

The owner's words: "and listing and filtering tasks with tf cli by project as well or from all
projects". "agents can use tf list with corresponding parameters to check tasks in different
projects".

Decided in the plan:

* `--all` reads every registered `.tf` in index order; `--root PATH` (repeatable) the one with that
  home, as `tf roots` prints it; with neither, the nearest as now;
* `--project` keeps its meaning (the chip) inside each file read; every row names its file;
  `--limit` counts the whole output, `--next` with several files is refused.

<details><summary>A</summary>

A: `tf list --all` and `tf list --root <path>` read the tasks of other registered `.tf`.

   * `--all` reads every registered `.tf` in the order of `tf roots`, from any folder; `--root`
     (repeatable, a line of `tf roots` or a path to that folder) reads the ones it names; a folder
     that is not registered is an error;
   * the other filters and `--sort` work inside each file; a row starts with the absolute path of
     its `tf.md`; `--limit` counts the whole output; `--next` reads one file;
   * a file that cannot be listed is reported and the others are still listed, with exit 1;
   * the doubled `tf list: tf list:` of an error is gone;
   * the README and rule 1 of `skill/SKILL.md` say so; `cargo fmt` and `cargo test` pass;
   * branch `tf-index-and-one-live`, closed and committed, not pushed (the owner's choice).

</details>

## [done] `~/.tf` keeps an index of every `.tf`
`1797603645` `cli` `skill`

The owner's words: "root `.tf` in other words `~/.tf` knows about other `.tf` in the file system. We
need to modify `tf init` so it writes to `~/.tf` the new location. Also we need to add command `tf
sync` which explored the file tree of `~` and adds all found `.tf` to the `~/.tf`." "we need to
modify loader approach to do it more deterministic - pick .tf projects path from ~/.tf projects
index. no need to walk the tree up anymore, it is all known from ~/.tf index". "we may add new
command to cli for agents use `tf roots` - it is quick command and displays projects .tf path from
the ~/.tf index. agent can use it when they need to check other projects tf.md."

Decided in the plan:

* the index is `~/.tf/projects`: one canonical absolute home folder per line, sorted; `~` itself is
  implicit and comes first;
* the nearest `.tf` is the registered home with the longest path that holds the current folder, else
  `~/.tf`; an unregistered `.tf` between the two makes the command fail with the hint to run `tf
  init` (the owner's choice);
* `tf init` registers the home, also of a `.tf` that exists already;
* `tf sync` walks `~` in sorted order, skipping hidden folders, `node_modules`, `target` and
  `Library`; it adds what it finds, drops the entries whose `tf.md` is gone and reports the ids two
  files share;
* `tf roots` prints the homes from the index only; `tf skills` takes its chain from the index.

<details><summary>A</summary>

A: `~/.tf/projects` is the index of every `.tf`, and the cli finds a `.tf` only there.

   * `cli/src/index.rs`: the index (one canonical home folder per line, sorted, `~` implicit) and
     `nearest`: the registered home with the longest path that holds the current folder, else
     `~/.tf`; a `.tf` on the way that is not registered fails with the hint to run `tf init`;
   * `tf init` registers the home folder, also of a `.tf` that exists already;
   * `tf sync` (`cli/src/sync.rs`) walks `~` in sorted order, with no symlinks and never into a
     hidden folder, `node_modules`, `target` or `~/Library`; it adds what it finds, drops the
     entries whose `tf.md` is gone and reports the ids two files share;
   * `tf roots` prints the index; `tf skills` takes its chain from it;
   * rules 1 and 11 of `skill/SKILL.md`, `## projects` and `## custom skills` of `skill/base.md`
     and the README say so;
   * `cargo fmt` and `cargo test` pass (the integration tests got an index in their fake `$HOME`);
     tried by hand in a scratch `$HOME`;
   * branch `tf-index-and-one-live`, closed and committed, not pushed: the owner's choice for the
     six tasks of the session.

   Deploy: `tf update`, then `tf sync` once: until a `.tf` is in the index the commands under it
   fail and say to register it.

A: Follow-up: the owner chose "merge into `main` and push" for the six tasks of the session.

   The branch `tf-index-and-one-live` (six commits, one per task, `eb55710` to `7f43c3a`) is
   merged into `main` with a merge commit and `main` is pushed. The branch itself is not pushed.

   Deploy: stop the old per-project lives with the old binary (`tf live stop --all`), then
   `tf update`, `tf sync` and `tf live`.

</details>

## [done] live: remove the session mode
`1797512757` `ui`\
`<1797436173` `<1797437626`

no need to have special session view. remove it for now.

Remove the session mode of the live page: a click on a session in the left bar shows only its tasks.
The left bar with the running and ended sessions stays.

<details><summary>A</summary>

A: the session mode is removed from the live page.

   * a click on a session in the left bar no longer filters the graph, its title is a plain label;
     the `session <goal> only` count and the fetch of closed tasks for the mode are gone;
   * the left bar (running and ended sessions) stays; `model::upper` stays, the chips use it;
   * `cargo fmt`, `cargo clippy` and `cargo test` pass; not tried in a browser;
   * branch `live-remove-the-session-mode`, merged into `main` and pushed, option 4, the owner's
     choice (rule 10).

   Deploy: `tf update`, then restart `tf live`.

</details>

## [done] live: filter chips in groups
`1797511887` `ui`\
`<1797448354` `<1797438252`

1. Filtering clean up:

we need to configure filtering chips by groups. between groups the relation is AND, inside groups -
OR. every group on its own line

`all` is not a group and we move it abot search inputs. works as before. (enables, disables any
filtering)

* first group: match
* second group (all new): `blocked by`, `unblocks`
* third group: draft (new), todo, backlog, done, rip, job

New blocked by and ublocks filters should show corresponding blocked by conde and unblocks cone, for
the present filtered tasks.

<details><summary>A</summary>

A: The live panel has `all` above the search inputs and three groups of chips, one per line: `match`;
   `blocked by`, `unblocks`; `draft`, `todo`, `backlog`, `done`, `rip`, `job`. Between groups the
   relation is AND, inside a group OR.

   `blocked by` and `unblocks` add the tasks that block, or are blocked by, the tasks the other
   chips show, whatever their state; both on give the union. They also ask the server for the
   closed tasks. `draft` is on by default.

   Committed in f5a40f2 on the branch `live-filter-groups`, merged into `main` and pushed.

   Note: not tried in a browser; the tests pass and the wasm build compiles.

</details>

## [done] `tf live stop` stops the live server
`1797510750` `cli` `ui`\
`<1797368579`

stop live server with `tf live stop` --all optional param stop all live servers

<details><summary>A</summary>

A: `tf live stop` stops the live of the project, `tf live stop --all` stops every registered one.

   It checks that the port answers as the live of that project before it kills the pid, so a
   stale record never kills another process. Every live now registers in `~/.tf/.live.d/<port>`.
   Committed in cf87db0 on the branch `tf-live-stop-stops-the-live-server`; the owner chose
   close, commit, merge into `main` and push.

   Note: lives started by an older build have no registry entry; `--all` does not see them.

</details>

## [done] pressing r resets the view, with no replay
`1797506427` `ui`\
`<1797426917`

<details><summary>A</summary>

A: `r` resets the view: stops a replay, lays the cards out again and fits the view.

   The replay animation moved to `p`.

   Note: not checked in a browser.

   Committed in c5d7e18 on `space-fit-without-blink`, merged into `main` and pushed (option 4).

</details>

## [done] pressing space many times makes cards blink
`1797506428` `ui`\
`<1797497321`

<details><summary>A</summary>

A: Space fits the view without hiding the cards.

   The library fit hid the graph for 5 frames; space now sets zoom and pan directly (`fit_view`).

   Committed in c5d7e18 on `space-fit-without-blink`, merged into `main` and pushed (option 4).

</details>

## [done] `/tf` opens the live view and waits
`1797504406` `cli` `skill` `ui`\
`<1797501167` `<1797502008` `<1797502013`

Calling `/tf` in the agent should now open the live view, with the browser tab named `tf <project
path>`, and wait for the owner's input from either the live session window or the prompt. To start
the 1st task of `tf.md` the owner calls `/tf 1`, which also opens the live session.

<details><summary>A</summary>

A: Done on the branch `tf-opens-live-view-and-waits`, option 3 (close, commit, push the branch).
   `tf live` names the tab `tf <project path>`, starts nothing when the project's view runs, and
   takes a free port when 7878 is another project's; a pending `tf session wait` makes the page
   `listening`, so play works with no session; bare `tf` opens the view and waits, `tf 1` is the
   old bare `tf`.

</details>

## [done] remove the drop button from the session card
`1797502014` `ui`

Remove the drop button from the session card. We do not need it: for now the live mode is read only,
it can not affect the agent.

<details><summary>A</summary>

A: Done: the drop button, `DROPS` and `take_drops` are gone from the page; the server keeps `DELETE
   /session/<goal>` for `tf session end`.

   Committed on `multiselect-pick-play-batch-new`, merged into `main` and pushed.

   Deploy: `tf update`, then restart `tf live`.

</details>

## [done] a play button plans all the picked tasks
`1797502013` `ui` `skill`\
`<1797502008` `<1797500702`

Multiselect details: when several tasks are selected, their details also show a play button, which
plans all of them in the running session.

<details><summary>A</summary>

A: Done: with several tasks picked the details list them with one `▶ play`; one click is one queue
   entry, so they are planned together.

   Committed on `multiselect-pick-play-batch-new`, merged into `main` and pushed.

   Deploy: `tf update`, then restart `tf live`.

</details>

## [done] a play button plans the selected task
`1797502008` `ui` `cli` `skill`\
`<1797501167`

A play button in the selected task menu, which instructs the running session to pick it and plan its
implementation.

<details><summary>A</summary>

A: Done: `▶ play` in the details sends `POST /play`; `tf session wait [--timeout <secs>]` takes the
   next play (exit 3 on a timeout) and rule 12 runs it in the background.

   Committed on `multiselect-pick-play-batch-new`, merged into `main` and pushed.

   Deploy: `tf update`, then restart `tf live`.

</details>

## [done] `tf new --batch` takes several titles
`1797500774` `cli`

<details><summary>A</summary>

A: Done: `tf new --batch <title>...` makes one task of each quoted title, with no description, the
   first title first.

   Committed on `multiselect-pick-play-batch-new`, merged into `main` and pushed.

   Deploy: `tf update`, then restart `tf live`.

</details>

## [done] start the session before the plan mode
`1797501167` `skill` `cli` `ui`\
`<1797500702` `<1797436167` `<1797498943`

<details><summary>A</summary>

A: Done: rule 12 starts the session before plan mode; `tf session picked` prints the tasks picked on
   the live page.

   Committed on `multiselect-pick-play-batch-new`, merged into `main` and pushed.

   Deploy: `tf update`, then restart `tf live`.

</details>

## [done] allow multiselect of task
`1797500702` `ui` `graph`

<details><summary>A</summary>

A: Done: ctrl, cmd or shift click multiselects; the union of the cones is highlighted and the picks
   go to the server.

   Committed on `multiselect-pick-play-batch-new`, merged into `main` and pushed.

   Deploy: `tf update`, then restart `tf live`.

</details>

## [done] tf update installs the Codex prompt
`1797499521` `cli` `install`\
`<1797498247`

do the fix so tf update should be enough

<details><summary>A</summary>

A: `tf update` now installs the Codex prompt `~/.codex/prompts/tf.md`, as the installer does.

   The text is one file, `codex/tf.md`, read by `install_from` in `cli/src/update.rs` and by
   `install.sh`; it is written only when `~/.codex` exists and is a no-op the next time. A test
   covers it.

   Branch `tf-4-mode-codex-live`, merged into `main` and pushed as the owner chose.

   Deploy: once, run the install one-liner, or `tf update` and then `tf update --force` (the running
   binary is the old one, so the first update cannot write the prompt). After that `tf update` is
   enough.

</details>

## [done] one branch per session
`1797498943` `skill` `git`\
`<1797498153`

when we are in tf mode, what about branches? one branch per session, all changes in 1 session go to
1 branch, without need to ask the user about it

<details><summary>A</summary>

A: One branch per session: the session branch is made by the first task that changes project files,
   every later task is committed on it, and the owner is not asked again.

   `skill/base.md` (`## projects`), `skill/tf-task/SKILL.md`, `skill/SKILL.md` (rules 7 and 10),
   `skill/tf-job/SKILL.md` and the README say so; with several repositories there is one branch per
   repository, same name.

   Branch `tf-4-mode-codex-live`, merged into `main` and pushed as the owner chose.

</details>

## [done] some tf.md are only local, not on a remote
`1797497223` `ui` `git` `cli`\
`<1797436167`

`tf live` works with a `tf.md` that is only local: with no file in the ref there is no base, no
markers.

```
tf live: cannot read .tf/tf.md at origin/main: fatal: path '.tf/tf.md' exists on disk, but not in 'origin/main'
```

<details><summary>A</summary>

A: `tf live` works with a `tf.md` that is not in the ref: no base, no markers, one line on stderr.

   New `tfmd::tracked_at_ref` and `tfmd::ref_exists`, used by `make_source` in `cli/src/live.rs`; a
   ref that does not exist is still an error and `tf deps --ref` is unchanged.

   Branch `tf-4-mode-codex-live`, merged into `main` and pushed as the owner chose.

   Deploy: run the install one-liner to rebuild `tf`.

   Note: `session::tests::nothing_listening_is_not_an_answer` is flaky (a port race), also without
   this change.

</details>

## [done] by default fit checkbox should be off
`1797497321` `ui`

The `fit` checkbox of the live view starts unchecked.

<details><summary>A</summary>

A: The `fit` checkbox of the live view starts unchecked; space still fits once.

   Branch `tf-4-mode-codex-live`, merged into `main` and pushed as the owner chose. `cargo fmt` was
   run over `cli`, so many of its files changed too.

   Deploy: run the install one-liner to rebuild the live view.

</details>

## [done] improve codex integration
`1797498247` `skill` `install` `docs`\
`<1797498153`

Codex does not have notion of commands. So we need to think of workaround to imitate the Clayde
behavior.

<details><summary>A</summary>

A: The installer writes the Codex prompt `~/.codex/prompts/tf.md` when `~/.codex` exists, so
   `/prompts:tf <args>` is `tf <args>`.

   The skill and the README name `$tf`, `/prompts:tf` and the plan-mode fallback for agents without
   it (Codex `/plan`, else state the plan and wait).

   Branch `tf-4-mode-codex-live`, merged into `main` and pushed as the owner chose.

   Deploy: run the install one-liner.

</details>

## [done] /tf is not a one time command it is a mode
`1797498153` `skill` `docs`\
`<1797436173`

After once calling `/tf`. The agent handles all the following user input as potential tasks or
questions or jobs descriptions. User should not need to explicitly say to agent `do the following as
a follow up` or `do the following as a new task`. The agent should decide itself the nature of the
prompt and do the corresponding changes in the `tf.md` or enter plan mode if it suspects that the
prompt should be handled as new task. It decides the task header props and body itself, from the
context and from the user prompt. All tasks created or solved during one session should be handled
correspondingly regarding `live` updates.

IMPORTANT: the limitation for 1 session = 1 task does not hold anymore, u can remove it. After once
calling `/tf`. The agent handles all the following user input as potential tasks or questions or
jobs descriptions. User should not need to explicitly say to agent `do the following as a follow up`
or `do the following as a new task`. The agent should decide itself the nature of the prompt and do
the corresponding changes in the `tf.md` or enter plan mode if it suspects that the prompt should be
handled as new task. It decides the task header props and body itself, from the context and from the
user prompt. All tasks created or solved during one session should be handled correspondingly
regarding `live` updates.

<details><summary>A</summary>

A: After the first `tf` the session is a tf session: the agent judges every later message (question,
   new task, job, follow-up, repeated `tf` command) and asks in one line when unclear. One `tf` per
   session is gone.

   Rule 7 of `skill/SKILL.md` is now the session mode; rule 6 of `tf-followup`, rule 11, `base.md`
   and the README follow.

   Branch `tf-4-mode-codex-live`, merged into `main` and pushed as the owner chose.

   Deploy: run the install one-liner.

</details>

## [done] the cli lists, filters and orders the tasks
`1796901684` `cli`\
`<1796916238` `<1796901673` `<1796993935` `<1797342879` `<1796901675` `<1796916243` `<1794579957`
`>1796901683` `>1796916239` `>1796916240`

Without sections the grouping of the tasks lives only in their order, which is fragile
when a file is edited by hand. The cli gives the agent, the owner and the editor
integrations one way to filter and order the tasks. It is the task that makes the cli read
`tf.md`; the commands that change the file build on it.

* `tf list` filters by state, project, tag, link and word pattern;
* it orders by position in the file, id, weight and by the graph: what is ready, what is blocked
  and by which task;
* the output names the file and the line of each task, so that an editor can jump to it;
* the agent can ask the cli for the next task the graph gives instead of reading the whole file.

The first description of the cli had these options; their names are settled in the plan:

* `tf list [--backlog] [--regex <pattern>]` returns the list of task headers with the relative
  file path and the line number, to jump from vim or emacs;
* `--backlog, -b` includes the backlog;
* `--head-only, -h` shows only the task headers, `--title-only, -t` only the titles and
  `--id-only, -i` only the ids;
* `--regex, -r <pattern>` filters the list by a pattern;
* the example `tf list -hb -r auth` shows the headers, the backlog included, where `auth` is
  found in the header.

<details><summary>A</summary>

A: `tf list` filters and orders tasks, shows editor locations and finds the first prerequisite
   of the first goal, or the goal itself when ready. The skill uses targeted Markdown reads.

   All 69 CLI tests passed. Verified selection and full task retrieval against this file.

   Implementation d03035e on `cli-lists-filters-and-orders-tasks`. The owner chose options
   1, 2, 3 and 4 to close, commit, push the branch, merge into `main` and push.
   https://github.com/blitzarx1/tf/compare/cli-lists-filters-and-orders-tasks?expand=1

   Deploy: run `tf update` after the merge.

</details>

## [done] live: a click never moves a card
`1797450683` `ui`\
`<1797448355`

clicking on a task while mouse down centers the task to pointer, on mouse up without dragging return
the task back. i expect that clicking on a task is not changing its position even temporarily

<details><summary>A · A</summary>

A: A click on a card no longer moves it, not even while the button is down.

   `egui_graphs` centred a dragged card on the pointer inside `show`, in the frame that paints it,
   so `hold_card` (after `show`) could not hide the jump. The drag is now done in live
   (`grab_card`, before `show`): the card keeps its offset to the pointer from the press, and the
   library drag is off. `cargo fmt` was run over `live`, which is why `model.rs` and other parts of
   `app.rs` changed too.

   Committed in 629d257, pushed on `live-click-still` and merged into `main` and pushed (options
   1, 2, 3). Merge request link:
   `https://github.com/blitzarx1/tf/compare/live-click-still?expand=1`

   Note: not tried with a real mouse in a browser (synthetic events did not register as a press).

   Deploy: rebuild the live view (`tf update`) to see it.

A: Follow-up: the live panel now starts with the chips `todo` and `backlog` on, and `all` off.

   `Chips::default` in `live/src/model.rs` changed; a test pins the default, and the tests that
   relied on `all` being the default now set it explicitly. Done on the branch
   `live-default-chips`, committed, not pushed.

   Deploy: rebuild the live view (`tf update`) to see it.

</details>

## [done] live: the filter chip all shows every task
`1797448354` `ui`\
`<1797438621` `<1797438252`

create new filter chip - all. it is first from the left and on by default, all others are off. when
any of the others including match is pressed the all automatically becomes off, when all is pressed,
all others automatically becomes off

<details><summary>A</summary>

A: The panel has a first chip `all`, on by default, with the other chips off. It shows every task;
   pressing any other chip, `match` included, turns it off, and pressing it turns them off. Turning
   off the last chip leaves the graph empty. Done on the branch `live-click-and-all-chip`, merged
   into `main` and pushed.

</details>

## [done] live: a click moves no node and keeps the view
`1797448355` `ui`

1. clicking on a task node should not move it. because right now the click moves the task center to
   the mouse pointer
2. clicking on a task node somehow reset panning and zoom to the default ones...

when fit is on, the fit should happen as soon as a node has changed coordinates: in case of dragging
no need to wait until the node is dropped, every frame when the coordinates differ from the previous
frame the fit should work

<details><summary>A</summary>

A: A click on a card leaves it in place and keeps pan and zoom: the card now keeps its offset to
   the pointer (`hold_card`) instead of being centred on it. With `fit` on, the view refits on
   every frame of a drag in which a card moved. Done on the branch `live-click-and-all-chip`,
   merged into `main` and pushed.

   Deploy: rebuild the live view to see it.

</details>

## [done] live: areas repel the tasks that lack the tag
`1797438833` `ui` `graph`\
`<1797427479`

Owner's words: add new area force - repell alien tasks. it should repell tasks of another tag from
the area. maybe use more compact and clear name for it.

<details><summary>A</summary>

A: The areas view has a new force, the alien push: a card that lacks the tag of an area is
   pushed out of it.

   * `Params::alien_push` (default 0.5) in `live/src/areas.rs`: for every tag on two or more cards,
     a card without it whose centre is inside the area box is pushed out through the nearest edge;
     it works only while "areas" is on; a dragged card stays put;
   * the box is the one `draw_areas` draws (`AREA_PAD`, shared);
   * a slider "push aliens out of an area" in the settings; a test; `cargo test` and the wasm
     check pass, the slider was not tried in a browser.

   Branch `live-alien-push`, merged into `main` and pushed (option 4).

   Note: a card with two tags is an alien of every area whose tag it lacks, so overlapping areas
   are pulled apart too.

   Deploy: run `tf update` to get the new live page.

</details>

## [done] live: a job filter chip
`1797438621` `ui`\
`<1797438252`

add job filtering chip

<details><summary>A</summary>

A: A `job` chip after `rip`, on by default. Committed in 76927d0 on the branch
   `live-incremental-filters`, merged into `main` and pushed.

   Note: not tried in a browser; the tests pass and the wasm build compiles.

</details>

## [done] live: a filter chip does not reset the layout
`1797438620` `ui`\
`<1797438252`

clicking on filter first frame draws all tasks in the center, do the filtering incremental. so the
layout is not resetted.

<details><summary>A</summary>

A: A filter, search or tag change now patches the graph in place (`grow()`) when the graph holds
   cards: the cards that stay keep their places and the view is not refitted. Committed in 76927d0
   on the branch `live-incremental-filters`, merged into `main` and pushed.

   Deploy: `tf update` to get the new live ui.

</details>

## [done] live: the checkboxes become filter chips
`1797438252` `ui`\
`<1797414517` `<1797436167`

let make closes and only found checkboxes clickable chips. when clicked they are swithced on or of.
the chips should mean filtering and be following: search, todo, backlog, done, rip. when clicked
only the swithced on chips showinbg corresponding tasks

The `search` chip is named `match` (the owner's later word).

<details><summary>A</summary>

A: The panel has five filter chips, `match`, `todo`, `backlog`, `done`, `rip`, in place of the two
   checkboxes; `done` or `rip` on asks the server for the closed tasks. Branch
   `live-filter-chips`, merged into `main` and pushed. Rule 9 of the skill now asks for every
   obvious link.

   Note: the click on a chip was not tried in a browser; the chips draw and the tests pass.

</details>

## [done] live: ended sessions stay in a history
`1797437626` `ui` `cli`\
`<1797436173`

store sessions history while the live is running. do it in memory for now. clicking on session from
history does the same as clicking on running session. i am not sure where to locate session list.
maybe we put sessions to the left side bar? make it hideable and make the right side bar hideable as
well

<details><summary>A</summary>

A: the ended sessions stay in a history, in a left sidebar; both bars hide.

   * server (`cli/src/live.rs`): `end` and `drop` keep the session with an `ended` time, 50 at most,
     newest first, in memory; the graph JSON has a `history` list;
   * page: a left bar with "running" and "history", a click on either shows only its tasks; both
     bars hide with the corner buttons or the keys `[` and `]`;
   * follow-up 1: tasks come and go in the drawn set in place, so a session update keeps the cards
     where they are; follow-up 2: session mode draws the whole upper cone of the session tasks
     (`model::upper`), the highlight code is unchanged;
   * tried in a browser (history, click, both bars, `--add` in session mode); a task closing during
     a session and the areas view were not tried;
   * merged into `main` and pushed, option 4, the owner's choice (rule 10).

   Deploy: run `tf update`.

</details>

## [done] live: the last title line is for the tag chips
`1797437217` `ui`\
`<1797432445`

The tag chips overlap with the title on the task card in live view when the title takes 3 lines
(the owner's words: "tag chips are overlapping with title on the task card in live view. can we
maybe hide one more line of title in the task or what do u propose?").

<details><summary>A</summary>

A: The title of a card now gets only the rows that fit above the chip row, and the cut is marked
   with `…`.

   * `live/src/card.rs`: the title is laid out with `max_rows` from the space between its top and
     the chips (2 rows on the default 96 px card, 3 on a card with no tags), so it follows the card
     height setting;
   * the skill: rule 12 of `tf` (the live session) is now required and is the first action after
     the approval; it is repeated in the steps of `tf <n>`, `tf <description>` and `tf-task`.

   Committed on the branch `live-card-title-rows`, merged into `main` and pushed (the owner chose
   it). Not seen in the running ui: `cargo test` passes, the ui was not rebuilt.

   Deploy: rebuild and restart `tf live` for the cards, `tf update` for the skills.

</details>

## [done] the agent hands its task list to the live
`1797436173` `ui` `cli` `skill`\
`<1797436167` `<1797368579`

A session connects the agent to the running `tf live`: after the owner approves the plan (never in
plan mode) the agent hands it the tasks it is going to work, and sends updates while it works.

* server: `POST /session` (`{"id":<goal>,"tasks":[ids]}`), `POST /session/<goal>/update`, `DELETE
  /session/<goal>`; sessions are in memory, many can run, and they go out through `/events`;
* cli: `tf session start <id>...`, `tf session update <goal> <task> <status>|--add <id>` with the
  statuses `working`, `blocked`, `done`, and `tf session end <goal>`; with no server running they
  say so and exit 0: a missing live view never blocks the work;
* an `unmerged` task does not unblock a task it blocks, unless that task is in a session;
* the ui applies an update as a patch: cards stay where they are, the filters and the layout
  settings of the owner stay, a new task is placed near what it links to;
* the right bar shows a block per running session: a pulsing mark, the goal, its tasks in plan order
  with their status, the age of the last update, and a "drop" button (no timer removes a silent
  session);
* the skills `tf`, `tf-task` and `tf-followup` start the session after the plan is approved, send
  the updates, and end it with the close of the last task; `skill/AGENTS.md` and `README.md` get the
  commands.

Related, not linked: 1797368580 (the session covers the cone of `/highlight`), 1797368583,
1797368582.

<details><summary>A · A</summary>

A: sessions connect the agent to the running `tf live`.

   * `tf session start <id>...`, `update <goal> <id> working|blocked|done` or `--add <id>`, and
     `end <goal>`, in `cli/src/session.rs`; `POST /session`, `POST /session/<goal>/update`,
     `DELETE /session/<goal>` in `cli/src/live.rs`; with no live view they say so and succeed;
   * deviations from the plan: plain-text bodies (the cli has no JSON parser), the sessions ride
     the `graph` event, and a click on a session task selects it without panning;
   * a task a session plans is not held by an unmerged blocker; the page applies graph and session
     changes in place (the filters and the layout stay) and shows a block per session in the right
     bar, with a `drop` button; the `drop` click was not tried in a browser;
   * rule 12 in `skill/SKILL.md` and `tf-followup` start, update and end the session;
   * follow-ups in the same session: `tf new` rejects unknown options (`--help` made a task before),
     and every command takes `-h` and `--help`, plus `tf help [<command>]`;
   * branch `tf-live-session` (on top of `tf-live-disk-merged-on-main`), commits 3d6a235, d3761ab,
     8cda493, closed with commit and push (option 3, the owner's choice, rule 10).

   Deploy: run `tf update`.

   A: Follow-up: session mode in the live view.

   * a click on "session running" in a session block shows only the tasks of that session, a second
     click (or the end of the session) shows all again; the count line says `session <goal> only`;
   * it works inside the filters: the search with `only found`, the view, the settings and the
     layout stay, and the tasks the filters hide stay hidden; while it is on the closed tasks of
     the session are fetched whatever the `closed` box says;
   * a session that is gone (dropped, ended, server restarted) cannot be shown: the mode ends with
     it, there is no history of ended sessions;
   * tried in a browser, `drop` included: it removes the session from the server and the page.

</details>

## [done] tf live draws the tf.md on disk
`1797436167` `ui` `cli` `git`\
`<1797368578` `<1797368579`

`tf live` reads the `tf.md` on disk, so an edit of the checkout shows in a running view within a
second. The default branch (or `--ref`) decides what is merged: the completion of a task is its
merge into main.

* per task a `merge` field in `/graph`: `merged` (closed on the ref too), `unmerged` (closed on
  disk, not on the ref), `new` (open, id not on the ref), `changed` (open, text differs from the
  ref), `open`; a `.tf` outside git has no ref: every closed task is `merged`, no markers;
* an `unmerged` task keeps the tasks it blocks blocked (a `blocked` flag per node); the open-trees
  filter treats it as open;
* a failing read of the ref does not stop the disk view: it is said once and there is no overlay;
* the ui draws markers for `unmerged`, `new` and `changed` and a legend; `--ref` is the base of
  `merged`, not the source of the picture.

It reverses the "never the checkout" default of task 1797368578; the overlay answers the jitter.

<details><summary>A</summary>

A: `tf live` draws the `tf.md` on the disk; `merged` and `unmerged` are against the default
   branch.

   * `merge` per node (`merged`, `unmerged`, `new`, `changed`, `open`) and `blocked` in `/graph`;
     an unmerged task keeps the tasks it blocks blocked; no ref (a `.tf` outside git) means no
     markers; a failing ref read is said once and the disk view goes on;
   * the page marks the cards (orange for `unmerged`) and has a legend; `--ref` is now the base of
     `merged`, not the source of the picture;
   * branch `tf-live-disk-merged-on-main`, commit 6b015ae, pushed inside `tf-live-session` (which
     is built on it), closed with option 3, the owner's choice, rule 10.

</details>

## [done] the agent links the done tasks it depends on
`1797433175` `skill` `graph`

now the agent is not linking tasks blocked by if the candidate is done. I think we need to include
such candidates to the blocked by, otherwise when doing tasks one by one there is no connections
appear but dependency link is clear. we should not do blocked by of blocked by. only 1 level. modify
agent instruction for this

and do the rebuild of all the trees

<details><summary>A</summary>

A: Rule 9 of `skill/SKILL.md` and `## links` of `skill/base.md` now say that a done (✅) task the
   work directly builds on is linked too, one level only. 30 `<` chips were added to existing
   tasks by that rule (approved by the owner); `tf deps` finds no cycle. Branch:
   `link-done-blockers-one-level`.

</details>

## [done] live: `/` focuses the search input
`1797432834` `ui`\
`<1797414517`

when press `/` the search input should focus

<details><summary>A</summary>

A: `/` focuses the search box of the live page.

   Committed in a243fc1 on the branch `live-slash-focuses-search`, merged into `main` and pushed
   (owner's option 4). Built and linted, not run in a browser.

   Deploy: rebuild the live page to get the key.

</details>

## [done] live: tag chips on the task node
`1797432445` `ui`

add tags chips to task node in live

<details><summary>A</summary>

A: Each card shows its tags as small chips in the tag colour, in a row at the bottom.

   * `live/src/model.rs`: the label has the tags as a third line (test added);
   * `live/src/card.rs`: the chip row, with a `+N` chip for the tags that do not fit; a dimmed card
     fades them; the default card height is 96 (was 80), so the row does not meet a two-line title;
   * `tag_color` in `live/src/app.rs` is `pub(crate)` and reused.

   `cargo test` and the wasm check pass; not looked at in a browser.

   Branch `live-tag-chips-on-the-card`, committed and pushed (options 1, 2, 3).
   Merge request: https://github.com/blitzarx1/tf/compare/live-tag-chips-on-the-card?expand=1

   Deploy: run `tf update` to get the new live page.

</details>

## [done] live: the counters move to the filter block
`1797432240` `ui`\
`<1797414517`

move counters from the logo line to the filter block after line with closed and only found
checkboxes

<details><summary>A</summary>

A: The counters now stand on their own line under the `closed` / `only found` checkboxes.

   The logo line holds only the logo (`live/src/app.rs`, `panel`). Only `cargo build` was run;
   the page was not looked at.

   Branch `live-counters-in-filter`, committed in d24cef3 and pushed (options 1, 2, 3).
   Merge request: https://github.com/blitzarx1/tf/compare/live-counters-in-filter?expand=1

</details>

## [done] animate how the tasks and links were created
`1797426917` `ui`\
`<1797368579`

Project evolution animation. The diff between the task appearance on the screen should be
proportional to the diff between last appeared task id and the next task id. Should be
reasonably capped.

It should be applied to the current set of filtered tasks.

Should not have special button in the interface as it has low business value, just a reasonable
keybinding is enough.

<details><summary>A · A</summary>

A: The live page replays the project evolution (`live/src/app.rs`, `live/src/model.rs`).

   * `R` starts it on the tasks shown now (not while a text field has focus), `Esc` stops it;
   * tasks appear in id order, a link with the later of its two ends;
   * the pause before a task is `model::replay_delay`: one second per day of id gap, floor 0.05 s,
     cap 1.2 s (the floor is the one departure from strict proportion), with a test;
   * changing the search, the tags or `only found` ends a running replay; no button.

   Not tried in a running page: only `cargo test` and the wasm build were run.

   Commit 597c8dd on branch `live-evolution-replay`, merged into `main` and pushed (option 4).

   Deploy: run `tf update` to get the new live page.

A: Follow-up: the replay no longer redraws the graph from scratch for each new task.

   * a new task is added to the drawn graph (`model::add_task`) and the other cards stay where
     they are; no rebuild, no refit, no layout run during a replay;
   * tree view: the card goes one level right of the tasks it waits for (left of those that wait
     for it, else at the left edge under the rest), at the free place of that level nearest to its
     links; areas view: the middle of its links, and the force layout moves the cards it affects;
   * `follow` (a checkbox, on by default) eases the view towards a frame that holds all the cards
     while the replay runs; `Space` fits the view to the cards at any time (as the `fit` button);
   * after a replay the layout stays as grown; `reset` gives the layered one.

   Not tried in a running page: only `cargo test` and the wasm build were run.

   Branch `live-replay-incremental`, merged into `main` and pushed (the choice of the close).

   Deploy: run `tf update` to get the new live page.

A: Follow-up: no final fit after the last task of a replay.

   The replay ended in the frame that revealed the last task, before the graph held that card, so
   the next frame rebuilt and refitted the whole graph. It now ends one frame later, when the
   graph has the card. Not tried in a running page.

   Branch `live-replay-no-final-fit`, merged into `main` and pushed (the choice of the close).

A: Follow-up: `fit` is a checkbox, on by default; `follow` and its easing are removed.

   * on: the view is fitted to the cards when the drawn set changes (search, view, settings, new
     data), as before; a replay adds cards without any fit;
   * off: the view is never fitted by itself; `Space` fits once, and `reset` still fits;
   * the `fit` button is gone.

   Not tried in a running page. Branch `live-fit-checkbox`, merged into `main` and pushed.

A: Follow-up: `fit` and `reset` moved from the filter block to the top of the visual section, and
   `visual config` is renamed `visual`.

   Both views (tree and areas) have them. Not tried in a running page. Branch
   `live-fit-in-visual`, merged into `main` and pushed.

A: Follow-up: with `fit` on, the view is fitted whenever a card moves.

   The places of the cards are compared each frame (`fit_moved`); on a change the view is set to
   the frame that holds all the cards (zoom at most 1.0), at once, with no easing. That covers the
   cards a replay adds, the force layout of the areas view at work, and a new layout. A card held
   by the mouse is left alone. The fit on a change of the drawn set stays as it was.

   Not tried in a running page. Branch `live-fit-on-move`, merged into `main` and pushed.

</details>

## [done] live: rework of the header area of the side panel
`1797430363` `ui`\
`<1797417988`

Owner's words: live header area rework

1. lets call it `tf` no `tf live`, make it more stylized, maybe like raylib font.
2. tasks count should show all tasks on the screen and be dynamice depeding on search params. Also
   add N tags.
3. search inputs should have the same style and have more line height, to be more flat design.
4. make wording more compact and clear for example in areas settings: show the areas -> areas,
   dependency links is good, areas settings -> visual config, view settings -> visual config
5. overal think about ux, maybe u would hove some proposals to discuss

<details><summary>A · A</summary>

A: The header of the side panel is reworked (`live/src/app.rs`, `live/src/model.rs`).

   * the title is a `tf` mark of square pixels (`logo`), gold `#ffdd33` like gruber-darker;
   * the count is `N tasks · M trees · K tags` over the tasks shown, with `F found ·` in front while
     a search only highlights; `model::trees` recounts the trees of the shown tasks (with a test);
   * both search boxes are one flat, tall style (`flat_input`) with the hint inside;
   * the wording is shorter: `visual config`, `areas`, `links`, `closed`, `only found`, `reset`;
   * checked in a browser in the tree view only; typing a search and the areas view were not tried.

   Not built, to discuss: `Esc` and `×` to clear a search, `/` to focus it, `only found` on by itself
   while searching, the match count on the box, the visual config kept across reloads.

   Branch `live-header-rework`, merged into `main` and pushed (option 4).

   Deploy: run `tf update` to get the new live page.

A: Follow-up: the mark is redrawn in a formal pixel style and coloured gold.

   Square letters of even strokes, 4 by 7 pixels, in `#ffdd33`; the focus outline of the search
   boxes stays light blue.

</details>

## [done] live: a tagged-areas view
`1797427479` `ui` `graph`\
`<1797427477`

Owner's words: lets add tagged area view: it is animated forced layout view with configurable
attraction for tasks with the same tag. it should have collapsible config to switch off dependency
links, search, and some force configs.

<details><summary>A · A · A · A</summary>

A: A `tag areas` view next to `tree`: an animated force layout; tasks that share a tag attract.

   * `live/src/areas.rs`: our own force simulation (push apart, pull by shared tag, optional pull by
     link, centre gravity, damping, cooling), deterministic start, a dragged card is held;
   * a soft box with the name of the tag round its cards (tags of two tasks or more); straight links;
   * "areas settings" (collapsed): links on/off, the force sliders, restart, defaults, a list of tags;
     search and its filter work in both views;
   * `cargo test` and the wasm check pass; the view was checked in a browser, the sliders and the drag
     were not tried.

   Branch `live-tagged-areas` (ea74944), pushed and merged into `main` (options 1, 2, 3, 4).

   Note: the automatic fit when the layout settles sometimes leaves the view small; `fit` fixes it.
   A change of the file restarts the layout from its start positions.

   Deploy: run `tf update` to get the new live page.

A: Follow-up: five changes to the tag areas view and the search.

   * the view is no longer fitted when the animation stops, so the zoom and the pan of the owner stay;
   * "show the areas" switches the areas off, like "dependency links";
   * the areas have no border: with "areas fade out at the edges" (on by default) they are layers
     that fade at the edge and fuse into each other, with it off they are a flat soft fill;
   * the settings of both views start collapsed, also after a switch of the view;
   * the tag search is general, under the text search, for both views: a box that shows the five
     tags that fit the text as chips in the colour of the tag, the chosen tags as chips with `×`; the
     filter checkbox and the highlight use the text AND all the chosen tags (`model::find`).
     The per-tag on/off list of the areas settings is gone, the chips replace it.

   Branch `live-areas-followup`, pushed and merged into `main` (the choice of the task kept).

   Deploy: run `tf update` to get the new live page.

A: Follow-up: the title of a tag area scales with the zoom.

   The font of the title had a floor of 8 points, so it stayed the same size when the graph was
   zoomed out; the floor is gone (`draw_areas` in `live/src/app.rs`). Branch `live-area-title-scale`,
   pushed and merged into `main`.

   Deploy: run `tf update` to get the new live page.

A: Follow-up: "show the areas" off also switches the pull by a shared tag off, like links.

   * `Params::areas` in `live/src/areas.rs` (was a view flag): with it off the shared tags do not
     pull, with a test;
   * in the areas settings the "pull by a shared tag" slider is inactive while the areas are off, and
     "pull by a link" while the links are off.

   Branch `live-areas-switch-force`, pushed and merged into `main`.

   Deploy: run `tf update` to get the new live page.

</details>

## [done] live: collapsible view settings for the tree
`1797427477` `ui` `graph`

Owner's words: now we have dependency tree view. lets add some collapsed visualization settings,
like horizontal/vertical layout, row height, and other useful for quick live setup settings.

<details><summary>A</summary>

A: The side panel has a collapsed "view settings" section for the tree.

   * layout horizontal or vertical (vertical wires leave the bottom and enter the top:
     `route_vertical` in `live/src/route.rs`), gap between levels, gap in a level, card size, title length, show the
     links, link corner, link width, arrowhead size, defaults;
   * `Settings` in `live/src/app.rs`; the card size is shared through `card::size()`;
   * `cargo test` and the wasm check pass; the panel and the vertical layout were checked in a
     browser.

   Branch `live-view-settings` (9ee113f), pushed and merged into `main` (options 1, 2, 3, 4).

   Deploy: run `tf update` to get the new live page.

</details>

## [done] the shaft of a live wire ends at its arrowhead
`1797426428` `ui` `graph`\
`<1797426425`

The arrow body should finish at the start of the arrow tip. Now it is visible after the end of the
arrow tip.

<details><summary>A</summary>

A: The shaft ends at the base of the head, 1.6 head sizes back from the tip along the last segment.
   Branch `live-arrow-scale`, merged into `main` and pushed.

</details>

## [done] the arrowheads scale with the zoom
`1797426425` `ui` `graph`

The arrows of the links on the zoom-out go upper and upper; they are not scaled with the graph. They
should be fixed to the graph and scaled accordingly.

<details><summary>A · A</summary>

A: The head and the stroke of a wire scale with the zoom, with no floor (`draw_wires` in
   `live/src/app.rs`). Branch `live-arrow-scale`, merged into `main` and pushed.

A: Follow-up: the wires were offset from the cards by a fixed amount, not by a zoom rate.

   `egui_graphs` stores the pan relative to its widget and adds the widget's top-left when it draws
   the cards; `draw_wires` did not, so every wire and head was shifted by that offset. It showed
   more the further out the zoom, because the cards got smaller. `draw_wires` now adds
   `area.left_top()` to every wire point. Branch `live-wires-widget-offset`, merged into `main` and
   pushed.

   Deploy: rebuild the live UI and restart `tf live`.

</details>

## [done] the mouse wheel zooms without a modifier key
`1797426131` `ui`\
`<1797368584`

let mousewheel zoom in/out without pressing modifier key

<details><summary>A</summary>

A: The plain mouse wheel zooms the live graph around the pointer.

   * `live/src/app.rs`: `wheel_zoom` turns the wheel over the graph area into a zoom
     (`WHEEL_ZOOM_SPEED`, 0.002 per point); ctrl+wheel and the pinch stay with the graph view, the
     side panel still scrolls;
   * checked with `cargo check` for wasm, not run in a browser.

   Committed on the branch `live-wheel-zoom`, merged into `main` and pushed (options 1, 2, 3).

   Note: a trackpad two-finger scroll zooms too.

   Deploy: run `tf update` to get the new live page.

</details>

## [done] live: a link with no route crosses the cards
`1797425424` `ui`\
`<1797417986`

Owner's words: bug in arrow visualization, do you see it? also here different bugs with arrows.

Screenshots: some links are diagonal straight lines that cut through cards, and the wires of one
card clump into one point on its left side. The cause is the straight fallback of `route()` in
`live/src/route.rs` when the search finds no way.

<details><summary>A</summary>

A: The wires keep their own heights and find a way through narrow gaps; a failed search gets a
   tighter second try before the straight line.

   * `live/src/route.rs`: cell and padding 8, the run from a card to its port is free, the step limit
     scales with the grid, a second grid with padding 2;
   * 2 new tests (dense layered graph, big graph); the `live` tests pass.

   Committed in 1f4d6e9 on the branch `live-links-no-straight-fallback`; merged into `main` and
   pushed.

   Note: the clump was reproduced by a test, the diagonals were not (the old code routed that layout);
   not checked in a browser.

   Deploy: run `tf update` to get the new live page.

A: Follow-up: the wires are built, not searched, so a drag does not lag; a "reset layout" button
   sits next to "fit".

   * `live/src/route.rs`: the grid search is gone. A wire goes out to the gap of its first card,
     along the nearest free row above or below the cards in its way, and in at the gap of its last
     card; parallel wires are kept apart by 5 tracks. Where no row is free it is the straight line, no
     more tries: a straight line is not counted as a bug. The 300-link test went from 0.4 s to
     under 10 ms. A route depends on the cards only, so the same cards give the same wires;
   * every drag recomputed all the wires in the old code and does so now too, but in microseconds,
     so the difference between dragging back and forth is gone with the cost;
   * `live/src/app.rs`: "reset layout" rebuilds the graph (the layered layout again, no dragged
     card) and fits it.

   Branch `live-fast-wires-and-reset-layout`, merged into `main` and pushed (the last choice).

   Note: compiled and the `live` tests pass, not checked in a browser; the wires are less tidy than
   the searched ones where the cards leave no free row.

   Deploy: run `tf update` to get the new live page.

</details>

## [done] live: the title in the right bar is a header
`1797425161` `ui`\
`<1797417988`

Owner's words: title in the rightbar task screen is not visible. move it from task meta, to lower
task body and make it header (#) in the markdown preview.

<details><summary>A</summary>

A: The title of the task leaves the meta of the right bar and is the `#` header at the start of the
   body, below the links; a task without a description shows the header alone.

   Committed in 1c32d85 on the branch `live-the-title-in-the-right-bar-is-a-header-of-the-body`;
   merged into `main` and pushed.

   Deploy: run `tf update` to get the new live page.

</details>

## [done] `tf new` marks a human task as a draft
`1797417985` `cli` `skill`\
`<1797368575`

Owner's words: when an agent calls `tf new` it should automatically search for the task tree this
task belongs to and add the corresponding tag or tags, if it belongs to several trees. When a human
calls `tf new` it should not provide any tags and the task is created without them, but with some
metadata, which we could store as a task type with a type icon (signifying a not finished task
preparation). And when an agent takes the task to work it proposes to add tags in the plan, so the
human created task would be attached to some tree or trees as well.

Settled in the plan: tags are areas, not trees (flat, overlapping, a link does not carry tags), and
they are decided by the agent only, never by the cli.

* a new pic 🌱 (draft), open, picked by `tf` like ⬜; `tf new --agent` creates ⬜, `tf new` without
  it creates 🌱; `-t` writes the tags it is given (it is used by the agent, a human may use it too)
  and the cli never chooses a tag; `tf todo` turns 🌱 into ⬜;
* the skills (`base.md` `## tags`, `tf`, `tf-task`) say how the agent chooses tags;
* a retrospective pass: the agent tags the tasks of this `tf.md` that have none and merges the
  drifted tags, after the owner approves the table.

<details><summary>A</summary>

A: `tf new` without `--agent` writes a 🌱 draft, with it a ⬜ task; `-t` only writes the tags it is
   given. `base.md` (`## tags`), `tf`, and `tf-task` (`## Draft`) teach the agent to choose tags as
   areas. 92 tasks of this `tf.md` were tagged or retagged after the owner approved the table.
   Committed in bf108f9 on the branch `live-details-search-routing-draft`; merged into `main`
   and pushed.

   Deploy: run `tf update` to get the new cli and skills.

</details>

## [done] live: arrows go round the cards
`1797417986` `ui`

Owner's words: can we use a custom drawing layer for arrows to make them avoid the task blocks and
be more like a microscheme layout?

<details><summary>A</summary>

A: The links are routed by `live/src/route.rs` and drawn in an own layer, round the cards.
   Committed in ba496a0 on the branch `live-details-search-routing-draft`; merged into `main` and
   pushed.

   Note: the routes are recomputed whenever a card moves, so dragging a card in a very big graph
   may be slow; a cheaper fallback while dragging is not done.

</details>

## [done] live: search also looks in the task body
`1797417987` `ui`\
`<1797417988`

Owner's words: search should also search in the task body.

The description only; the notes (`C:`, `A:`) stay out.

<details><summary>A</summary>

A: Search also looks in the description (not in the notes). Committed in 3c521d9 on the branch
   `live-details-search-routing-draft`; merged into `main` and pushed.

</details>

## [done] live: details show description, notes collapsed
`1797417988` `ui`

Owner's words: show the task description and the collapsed follow-ups and comments in the right bar
task preview area. Do it after the "blocked by" and "blocks" blocks. Render markdown if possible.

<details><summary>A</summary>

A: The panel shows the description as markdown and the `C:`/`A:` notes collapsed, after the
   "blocked by" and "blocks" blocks. Committed in ac6cd32 on the branch
   `live-details-search-routing-draft`; owner chose to merge into `main` and push.

</details>

## [done] `tf new` puts the task first in the todo section
`1797414389` `cli`\
`<1797368575`

<details><summary>A</summary>

A: `tf new` puts the task first in its group (todo, question and backlog alike), not last.

   * `insert_at(.., top)` in `cli/src/task.rs`; 3 tests updated, 53 cli tests pass;
   * `README.md` and `skill/SKILL.md` say it.

   Same branch and close as `1797414517`: `tf-new-first-and-live-search-filter`.

   Deploy: run `tf update` to get it.


A: Follow-up: the fit no longer zooms in past the real size of a card, so a filter that leaves one
   task shows a normal card, not one that fills the page.

   The fit of `egui_graphs` sizes the view by the centres of the cards, so one card (or a few close
   ones) got a huge zoom. After a fit frame `live/src/app.rs` now caps the zoom at 1.0 (`MAX_FIT_ZOOM`)
   and keeps the centre in place.

   Branch `live-filter-keeps-the-zoom`, closed with commit, push and merge into `main` (the last
   choice, options 1-4). Merge request:
   https://github.com/blitzarx1/tf/compare/live-filter-keeps-the-zoom?expand=1

   Note: compiled and the `live` tests pass, but not checked in a browser (the canvas has no DOM to
   click).

   Deploy: run `tf update` to get the fix.


A: Follow-up: no more full-screen flash of the task right after the filter is ticked.

   The first fit frame was painted before the zoom cap applied. The fit frames of `live/src/app.rs`
   are now not painted (`set_invisible`) and the view is drawn from the first frame after them, so
   the card appears already fitted. The page stays blank for a few frames after a change of the
   graph while it settles.

   Branch `live-fit-does-not-flash`, closed with commit, push and merge into `main` (the last
   choice, options 1-4). Merge request:
   https://github.com/blitzarx1/tf/compare/live-fit-does-not-flash?expand=1

   Note: compiled and the `live` tests pass, not checked in a browser; if the blank frames are
   noticeable, say so.

   Deploy: run `tf update` to get the fix.


A: Follow-up: typing in the search box no longer flashes the screen.

   Every keystroke rebuilt the graph and refitted it, and the fit frames are not painted (see the
   note above), so the page blanked on each letter, even with the filter off. `live/src/app.rs` now
   rebuilds and refits only when the set of drawn tasks changes: never while the filter is off, and
   with it on only when a letter changes which tasks match.

   Branch `live-search-rebuilds-only-on-change`, closed with commit, push and merge into `main`
   (the last choice, options 1-4). Merge request:
   https://github.com/blitzarx1/tf/compare/live-search-rebuilds-only-on-change?expand=1

   Note: compiled and the `live` tests pass, not checked in a browser. With the filter on, a letter
   that changes the matches still blanks the page for a few frames while it refits.

   Deploy: run `tf update` to get the fix.

</details>

## [done] live search can hide what does not match
`1797414517` `ui`\
`<1797368584`

<details><summary>A</summary>

A: live search has a checkbox that hides the tasks the search does not find.

   * with it on and a non-empty query the graph is rebuilt from the matching tasks only (new
     `model::only` in `live/src/model.rs`, tested) and refitted; off, the full graph returns;
   * `live` tests pass (1 new); the wasm builds; not clicked through in a browser.

   Branch `tf-new-first-and-live-search-filter`, closed with commit, push and merge into `main`
   (options 1-4, the owner's choice, rule 10). Merge request:
   https://github.com/blitzarx1/tf/compare/tf-new-first-and-live-search-filter?expand=1

   Deploy: run `tf update` to get the new page.

</details>

## [done] `tf update` checks the version first
`1797413707` `cli` `install`\
`<1797246482` `<1797347620`

<details><summary>A</summary>

A: `tf update` checks the version first and does nothing when tf is the latest.

   * one `git ls-remote` of `TF_REPO` (at `TF_REF` if set) gives the remote commit; when the
     installed binary's commit (from `tf version`) starts it, it prints that tf is already the
     latest and stops, with no clone and no build;
   * when the check cannot be made (remote down, installed version without a commit) it says so
     and runs the full update; `tf update --force` (`-f`) skips the check;
   * `README.md` and `skill/tf-update/SKILL.md` say it; 53 cli tests pass (1 new);
   * checked with a scratch `HOME`: "already the latest" in under a second; the path with a newer
     commit and `--force` were not run end to end.

   Branch `tf-update-checks-the-version`, closed with commit, push and merge into `main` (options
   1-4, the owner's choice, rule 10). Merge request:
   https://github.com/blitzarx1/tf/compare/tf-update-checks-the-version?expand=1

   Deploy: run `tf update` to get the check (the installed tf has to be the new one for it to
   apply).

</details>

## [done] live: pan to the cone, dim the rest, click a task
`1797368584` `ui` `graph`\
`<1797368579`

The first version of the page only draws and highlights. The controls wait for the owner.

<details><summary>A</summary>

A: done with the follow-up of task 1797368579: click a task to light its cone and dim the rest,
   zoom and pan, a side panel. Not done: centring the view on a task.

   Branch `tf-live-readable-interactive`, commit c823232, merged into `main` with it.

</details>

## [done] `tf live`: a local server for the live graph
`1797368579` `ui` `graph`\
`<1797368577` `<1797368578` `>1797368580` `>1797368583`

New `cli/src/live.rs`. A server written on `std::net`, bound to `127.0.0.1` only, that serves the
page, the wasm and the js of the embedded ui.

* `/graph` is the JSON of the graph built from `tfmd::graph::Graph`; the page follows the changes
  of the file (the server polls it and pushes by server-sent events);
* the port and the pid go to `.tf/.live`, so that other commands find the server; a fixed default
  port, `--port` changes it;
* it opens the browser when it starts;
* it never writes `tf.md`.

<details><summary>A · A</summary>

A: `tf live` serves the live graph of `tf.md` on `127.0.0.1`.

   * `tf live [--port <n>] [--ref <ref>] [--no-open]` in `cli/src/live.rs`: the ui, `/graph` (JSON)
     and `/events` (server-sent events, one `graph` event per change, polled once a second);
   * `tf.md` is read from the tip of the default branch or `--ref`, never the checkout; a `.tf`
     outside git is read from the disk; it never writes `tf.md`;
   * port and pid go to `.tf/.live` (git-ignored, not removed when the process is killed);
   * `live/index.html` fetches `graph` and follows `events`; `/highlight` is left for task
     1797368580; 51 cli tests pass (3 new).

   Branch `tf-live-a-local-server`, commit 57adb8c, closed with commit, push and merge into `main`
   (options 1-4, the owner's choice, rule 10). Merge request:
   https://github.com/blitzarx1/tf/compare/tf-live-a-local-server?expand=1

   Deploy: run `tf update` to get `tf live`.

   A: Follow-up: the page is readable and interactive.

   * `/graph` gives only the trees that hold an open task; `/graph?all=1` and the "show closed"
     box give all; the trees come biggest first, then by place in the file;
   * a card per task (`live/src/card.rs`) in a larger font and softer colours;
   * zoom (pinch or Ctrl+wheel), pan, drag; a click selects a task and lights its cone, a click on
     the background clears; a side panel with the task, its blockers and blocked tasks, a search
     box and the closed toggle;
   * not done: hover tooltip, double click to fit the cone, centring on a task from the panel;
   * branch `tf-live-readable-interactive`, commit c823232, closed with commit, push and merge into
     `main` (option 4, the owner's choice, rule 10). Merge request:
     https://github.com/blitzarx1/tf/compare/tf-live-readable-interactive?expand=1

   Deploy: run `tf update` (it rebuilds the wasm, which takes a while).

</details>

## [done] `tf.md` is read from a git ref
`1797368578` `git` `cli`\
`>1797368579` `>1797368581`

While the work goes push, merge, switch to main, pull, the working tree shows older states of
`tf.md`, and a live view over it jumps from state to state. The tasks are solved continuously and
monotonously, so the view must not.

* `--ref <ref>` of `tf deps` and of `tf live`: the file is read with `git show <ref>:<path>`, by
  default the tip of the default branch of the repository, never the checkout;
* the same git objects give the same picture, whatever is checked out (deterministic);
* it reads only local refs, no network (local);
* decide in the plan: what the non-git `.tf` (`$HOME/.tf`) does (it reads the file on disk).

<details><summary>A</summary>

A: `tf deps --ref <ref>` reads `tf.md` from a git ref instead of the checkout.

   * `--ref <ref>` and `--ref=<ref>`: `git show <ref>:<path>`, local refs only; a missing ref or
     file is an error that names both;
   * decided in the plan: without `--ref`, `tf deps` still reads the checkout; the default branch
     tip as the default is for `tf live` only (task 1797368579), which takes it from
     `tfmd::default_branch_ref` (`origin/HEAD`, else `main`, else `master`);
   * decided in the plan: a `.tf` outside git ignores `--ref`, reads the disk and says so on
     stderr;
   * `tfmd::load_ref` is the shared reader; usage, `README.md` and `skill/SKILL.md` follow; 48
     cli tests pass (4 new).

   Branch `tf-md-is-read-from-a-git-ref`, closed with commit, push and merge into `main` (options
   1-4, the owner's choice, rule 10). Merge request:
   https://github.com/blitzarx1/tf/compare/tf-md-is-read-from-a-git-ref?expand=1

   Deploy: run `tf update` to get `--ref`.

</details>

## [done] tf update and the installer show their progress
`1797372259` `cli` `install`\
`<1797246482`

`tf update` printed nothing between the clone and the report: it runs `cargo build -q`, and the
build takes about half a minute even when cached. The owner took it for stuck. A clean build also
compiles the wasm tree of the live ui, so a first build takes minutes.

* `tf update` and `install.sh` print a line per step: cloning, building (the first build compiles
  the live ui for wasm and takes minutes), installing;
* `cargo build` runs without `-q`, so cargo shows its own bar on a terminal and its `Compiling`
  lines when it is not one; tf has no progress bar and does not parse cargo output of its own;
* the wasm part is the long one and the nested cargo of `build.rs` is hidden by cargo, so `update`
  and the installer build `live/` first, visibly, into a target dir that `build.rs` takes from
  `TF_LIVE_TARGET_DIR`; the cli build then only links.

<details><summary>A</summary>

A: `tf update` and `install.sh` show their progress.

   * a line per step: cloning, building the live ui for wasm (the first build takes minutes),
     building tf, installing;
   * `cargo build` runs without `-q`: cargo's bar on a terminal, its `Compiling` lines in a
     buffer; no progress bar of our own;
   * the live ui is built first, in sight, into `<clone>/live-target`; `build.rs` takes that
     folder from `TF_LIVE_TARGET_DIR`, so the cli build only links;
   * checked from a clean clone with a scratch `HOME`: `install.sh` and then `tf update` of the
     installed binary, 125 `Compiling` lines, same result; 44 cli tests pass; `README.md` says it.

   Branch `update-shows-its-progress`, closed with commit, push and merge into `main` (option 4, the owner's choice,
   rule 10). Merge request: https://github.com/blitzarx1/tf/pull/new/update-shows-its-progress

   Deploy: run `tf update` once more to get the new output.

</details>

## [done] the owner may choose a merge to the default branch
`1797370162` `git` `skill`\
`>1797368581`

Rule 10 of `tf` forbids a push or a merge to the default branch of a repository, unless the task
explicitly requires it. It limits the git flow of the tasks that come (`tf ship`, the live view of
how tasks close and merge), so the ban goes.

The new rule 10:

* an agent works on feature branches, as before (`base.md`, `## projects`, Branches);
* a push or a merge to the default branch happens only when the owner chose that option in the
  options of rule 8: the option names the branch (`merge into main and push`); an approved plan or
  an earlier choice is not that choice;
* never force-push the default branch;
* rule 10 stays in the list of rules that a custom skill cannot override.

This task itself requires the merges of this session: in `egui_graphs` the branch `layered-layout`
into `v1`, in tf the branch `live-ui-crate` and the branch of this task into `main`, pushed. `gh` is
not installed, so the merges are local and pushed.

The text of the skills, the README and the init text that name the ban, and the tasks that quote it,
get the new wording.

<details><summary>A</summary>

A: rule 10 of `tf` no longer forbids a merge to the default branch: it is the owner's choice.

   * a push or a merge to the default branch happens only when the owner chose that option of
     rule 8, named by branch (`merge into main and push`); force-push of it stays forbidden;
   * `skill/SKILL.md`, `skill/base.md`, `tf-followup`, `tf-job`, `README.md` and the text of
     `tf init` have the new wording; the options of rule 8 offer the merge; `tf ship` (task
     1797368581) is reworded; 44 cli tests pass;
   * `egui_graphs`: `layered-layout` and the `AGENTS.md` change are merged into `v1` and pushed;
     `live/Cargo.toml` follows `v1` again;
   * delivered to `main` as this task requires: `live-ui-crate` and
     `rule-10-owner-chooses-the-merge` merged with `--no-ff` and pushed. `gh` is not installed, so
     the merges are local.

   Note: the agent does not offer a merge to the default branch unasked: it is an option the owner
   picks.

</details>

## [done] build the live ui into the tf binary
`1797368577` `ui` `graph`\
`<1797368576` `>1797368579`

`build.rs` builds the `live/` crate for `wasm32-unknown-unknown`, runs `wasm-bindgen` on it, and
the page, the js and the wasm are embedded in the binary with `include_bytes!`.

* `install.sh` checks for the target and for `wasm-bindgen-cli` and prints the exact commands to
  install them when they are missing; the build fails with the same hint;
* the wasm build makes the install heavier: this is the owner's decision, recorded in the `A:`
  note with what it trades away (approachable);
* the `README.md` says what the install needs.

<details><summary>A</summary>

A: the live ui is built into the tf binary.

   * `cli/build.rs` builds `live/` for `wasm32-unknown-unknown`, runs `wasm-bindgen` and puts the
     page, the js and the wasm in `OUT_DIR`; `cli/src/live_assets.rs` embeds them, a test checks
     them; 44 cli tests pass;
   * without the target or with a `wasm-bindgen-cli` of another version the build stops before
     anything is installed and prints the command to run; `README.md` and `install.sh` say what
     the install needs;
   * the trade-off, chosen by the owner: a heavier install (about 5.5 MB more in the binary, the
     wasm toolchain required) for a page that needs nothing else (approachable).

   Same branch and merge request as task 1797368576.

   Deploy: install the toolchain once: `rustup target add wasm32-unknown-unknown` and `cargo
   install wasm-bindgen-cli --version 0.2.130 --locked`, then run the installer.

</details>

## [done] the live ui crate draws the task graph with egui
`1797368576` `ui` `graph`\
`>1797368577`

A new crate `live/` of this repository, built for `wasm32-unknown-unknown`: an eframe web app that
draws the graph of `tf.md` with `egui_graphs` (the owner's crate, `../egui_graphs`, a git
dependency on its branch `v1`, with a local `[patch]` while developing).

* it takes the graph (tasks and links) and a set of highlighted ids as JSON; the tasks are nodes
  coloured by the state pic, the links are edges, a label is the id and the title;
* the cli computes the graph and the cone; the page only draws what it is given;
* `egui_graphs` stays a separate abstract graph visualization package: what tf needs and the crate
  lacks (styling and highlight sets, focus on nodes, layout of a larger graph, wasm) is added to it
  as generic features, never as tf structs or behaviour;
* in `../egui_graphs`: create the branch `v1` from `main` and push it; it is the default branch
  for all tf related merges, and the first stable tag of `egui_graphs` comes together with the
  first stable tf; add `AGENTS.md` (and a `CLAUDE.md` with `@AGENTS.md`) on `v1` that tells an agent
  how to work on the crate for tf under that contract;
* the `A:` note records the generic gaps found and the changes made in `egui_graphs`.

<details><summary>A</summary>

A: the live ui crate `live/` draws the task graph with `egui_graphs`.

   * `live/` is an eframe web app for `wasm32-unknown-unknown`; the page calls `start`,
     `set_graph(json)` and `set_highlight(json)`; tasks are nodes coloured by state, links are
     edges, the highlighted ids stay bright and the others are dimmed; 3 model tests pass;
   * checked in a browser on the graph of this `tf.md`: it draws, highlights and fits the screen;
   * `egui_graphs`: branch `v1` created and pushed with `AGENTS.md` and `CLAUDE.md`; a generic
     layered layout for directed graphs (the tree layout crossed every join) is on the branch
     `layered-layout`, 5 tests, merge request:
     https://github.com/blitzarx1/egui_graphs/pull/new/layered-layout
   * gaps found, to do in `egui_graphs` before v1: edges are bright and do not dim with a
     highlight set, labels are tiny at the zoom of a full graph, no focus on a set of nodes.

   Branch `live-ui-crate`, closed with commit and push (options 1, 2, 3).
   Merge request: https://github.com/blitzarx1/tf/pull/new/live-ui-crate

   Note: `live/Cargo.toml` depends on `egui_graphs` `branch = "layered-layout"` until that merge
   request is merged into `v1`; then switch it back to `v1`, or the build breaks for others.

</details>

## [done] `tf new` keeps markdown, sets links and state
`1797368575` `cli`\
`<1796993935`

`tf new` flattened the bullets of a description into one paragraph: `run_new` joins the `-d`
words with spaces and `wrap` splits on whitespace, so every newline is lost. It has no way to set
links either, so an agent that creates linked tasks writes `tf.md` by hand. The agent must be able
to create any task with `tf new`, without a workaround.

* `-d` is markdown and keeps its structure: prose paragraphs are wrapped at 100 columns, list
  items are wrapped with a hanging indent, fenced code blocks and blank lines are kept as given;
* `-d -` reads the description from stdin, so that an agent passes it with a heredoc, without
  shell quoting;
* `--after <id>...` writes `<id` chips (the new task is blocked by them), `--before <id>...`
  writes `>id` chips (it blocks them); an unknown id and a cycle are refused;
* `-b` creates the task in the backlog (💤), `-q` a question (❔), each in its group;
* the wrapper is the one the formatter of task 1796901683 needs: one implementation of the rules
  of the format;
* the same input gives the same bytes; the output stays `created <id>`.

Fold the 💤 task 1796916240 (the cli creates a task and moves it between the states) into this
one when it is closed, or say in the `A:` note what is left of it.

<details><summary>A</summary>

A: `tf new` keeps the markdown of a description and sets links and state.

   * `-d` is markdown: paragraphs and list items are wrapped at 100 columns (items hang under
     their text), code blocks and blank lines are kept; `-d -` reads it from stdin;
   * `--after` and `--before` write the `<` and `>` chips, unknown ids and cycles are refused;
     `-b` and `-q` create a backlog task or a question;
   * the wrapper is `cli/src/tfmd/wrap.rs`, for the formatter of task 1796901683 to reuse;
   * `README.md`, `skill/SKILL.md` and the usage text are updated; 43 cli tests pass.

   Branch `tf-new-keeps-the-markdown-of-the-description`, closed with commit and push (options 1, 2, 3).
   Merge request: https://github.com/blitzarx1/tf/pull/new/tf-new-keeps-the-markdown-of-the-description

   Note: the 💤 task 1796916240 is mostly covered by this one; left as it is.

</details>

## [done] `tf version` command replaces VERSION file
`1797347620` `cli`\
`<1796916238`

<details><summary>A</summary>

A: `tf version` prints the version baked into the binary; the `VERSION` file is gone.

   `cli/build.rs` bakes the tag and the commit hash in at build time. `tf update` and `install.sh`
   take the old and new version from `tf version` of the old and the new binary. The docs no
   longer mention `VERSION`.

   Branch `tf-version-command-replaces-version-file`, commits 011ecf0 and b4e5463. Options chosen:
   close, commit, push to the branch.

   Merge request: https://github.com/blitzarx1/tf/pull/new/tf-version-command-replaces-version-file

   Deploy: run `tf update` after the merge, and delete the stale `~/.tf/VERSION` by hand.

</details>

## [done] tf deps: a human layout with -H
`1797346422` `cli`\
`<1797342879`

Follow-up on `tf deps`: the default output stays compact, one task per line, for agents; a flag
gives a human layout. The values apply: deterministic first, so the same flags give the same
output.

* `-H`, `--human`, works with every form (flat, `-v`, `-t`, `-tv`). Titles follow the id and the
  state, in one aligned column; the arrow gets spaces (`a -> b`); a tree gets a spacer line `|`
  between its lines, so that a task takes two lines;
* the arrow of the flat line and of the horizontal tree is `->` instead of `>`;
* the markers `(above)` and `(below)` are removed. A repeated task, that is one already drawn
  with its blockers, ends with `...` after its state, and only when it has open blockers drawn
  elsewhere; a repeat without blockers looks like any leaf;
* the tree glyphs are `+-` and `|` only: no `,-` and no `` `- ``, so `vertical_tree` has no
  first-or-last case;
* the README (`### deps`), the tests and the examples in the skills follow.

Example of `-tv -H`, with a task 4 that blocks 2 and 3, and a task 5 that blocks 4:

```
       +- 1790000004[todo] ...  design the schema
       |
    +- 1790000003[todo]         ship the ui
    |
    |     +- 1790000005[todo]   pick the database
    |     |
    |  +- 1790000004[todo]      design the schema
    |  |
    +- 1790000002[todo]         ship the api
    |
    *1790000001[backlog]*       release the new login
```

<details><summary>A</summary>

A: `tf deps` has the human layout `-H` (`--human`), the arrow `->` and `...` instead of the
   `(above)`/`(below)` markers.

   * `-H` works with every form: titles in one column, spaces around the arrow, `|` spacer lines
     in the vertical trees (`-v` flat has titles only); the horizontal tree gets titles but no
     spacer lines;
   * the arrow is `->` (`a->b` compact, `a -> b` human); a repeated task ends with ` ...` only
     when its open blockers are drawn elsewhere (`Node.more` in `graph.rs`); the glyphs are
     `+-` and `|` only;
   * the README (`### deps`), the tests and `skill/SKILL.md` follow. The output of `-tvH` equals
     the example above, without its 4-space display indent.

   Branch `tf-deps-human-layout`, code committed in 28a065a. Options chosen: close, commit, push.
   https://github.com/blitzarx1/tf/pull/new/tf-deps-human-layout

   Deploy: after the merge run `tf update`, and rebuild the cli.

</details>

## [done] the agents keep three core values in mind
`1797343881` `docs`

modify projects agents instructions.

I want agents to focus on 3 main values during working on the tasks in this project. It need to
always keep them in mind and remind owner about them if what he wants contradicts wiht them, and use
as guidelines during planning or feature proposals (order is priority):

1. deterministic: developing `tf` cli, scripting feature for jobs, etc. -> guarantees repetability
   during agentic flows, making agent agnostic, token economy;
2. approachable (simplicity, modularity, customization): human readable code, custom tf skills,
   pausible user extension for tf cli -> ease of integration in the existing agentic flows,
   customization for better fit into complex flows.
3. local: local filesystem, maybe sqlite or some caching layers in the future -> security, speed;

Please proofread it and give your estimate. After it we will update the skills and add it to README

<details><summary>A</summary>

A: The three values are in `AGENTS.md` (`## core values`), in the `README.md` (`## Values`) and
   in the custom skill `.tf/skill/tf-core-values` of this repository, which is not shipped.

   Work on the branch `core-values-in-agents-instructions`, committed and pushed (option 1,2,3).
   `skill/tf-job/SKILL.md` got the preference for a script job; the other shipped skills are
   unchanged. The README line "no CLI" is fixed.

   Merge request: https://github.com/blitzarx1/tf/compare/core-values-in-agents-instructions?expand=1

</details>

## [done] tf deps replaces tf chain
`1797342879` `cli`\
`<1797340778`

Follow-up on the closed tasks `tf chain`: `tf deps <id>` shows the upper cone of a task (the tasks
that block it, directly or through others) in a valid order of the work with the task last, `-r` the
lower cone (what it blocks) with the task first, `-v` vertical, `-t` a tree (`-tv` downwards), `-f`
closed tasks too. `tf chain` and the word "chain" are dropped. The README describes the cone, and
the skills tell the agent to run `tf deps` for the dependencies and the impact of a task.

<details><summary>A</summary>

A: `tf deps <id> [-f] [-r] [-v] [-t]` replaces `tf chain`.

   * the upper cone as one line in a valid work order (a post-order walk of the `<` links), the
     task last and marked `*`, each task as `id[state]`; `-r` is the lower cone with the task
     first; `-v` a task per line; `-t` a tree, `-tv` downwards; `-f` closed tasks too;
   * the README has a `### deps` section with the definition and an example per flag; the skills
     send the agent to `tf deps` for the dependencies and `tf deps -r` for the impact (`tf`,
     `tf-task`, `tf-followup`); the word "chain" is gone from the code, the README and the skills.

   Committed in a7c50d8 on the branch `tf-deps-replaces-tf-chain`. Options chosen: close, commit,
   push.
   https://github.com/blitzarx1/tf/pull/new/tf-deps-replaces-tf-chain

   Deploy: after the merge run `tf update`.

</details>

## [done] tf chain: one line, states, flags -r and -v
`1797340778` `cli`\
`<1797321893`

Follow-up on the closed task `tf chain`: both chains on one line in the order of the work, the state
after each id (`1797336596[todo]`), the task asked for marked with `*`; `-r` reverses (`<`, `^`),
`-v` is vertical (`v` between tasks); the flags go apart or in one block (`-vrf`).

<details><summary>A</summary>

A: `tf chain <id> [-f] [-r] [-v]` prints both chains on one line in the order of the work.

   * each task is `id[state]` (`todo`, `question`, `done`, `rip`, `backlog`), the task asked for
     is `*id[state]*`, a link to a missing id gives `[?]`;
   * `-r` reverses the order (`<` between tasks, `^` when vertical), `-v` puts a task on each
     line with `v` between; flags go apart or in one block (`-vrf`), an unknown one exits 2;
   * the README, the help line and rule 9 of `skill/SKILL.md` describe the new output.

   Committed in d768d0b on the branch `tf-chain-one-line`. Options chosen: close, commit, push.
   https://github.com/blitzarx1/tf/pull/new/tf-chain-one-line

   Note: a probe `tf new --help` made a stray task by mistake; it was reverted before this one.

</details>

## [done] `tf new` takes a title, tags and a description
`1796993935` `cli`\
`<1796916238`

Command for creating task, which automatically creates it with valid id in todo status.

Also add other lifecycle commands:

* todo <task_ids>
* done <task_ids>
* backlog <task_ids>
* rip <task_ids>

where <task_ids> is a list separated by whitespaces.

Teach agent to use these commands when operating with task, to make it more deterministic and avoid
different interpretation by different agents.

Also plan the next task for handling comments and agentic follow ups the same way and implementing
corresponding commands for the cli.

<details><summary>A · A</summary>

A: `tf new <title> [-t <tag>...] [-d <description>]` and `tf todo|backlog|done|rip <id>...` are in,
   with a lexer and parser of the tfmd format under `cli/src/tfmd/` (source spans, diagnostics,
   byte-identical write-back) for the linter task to extend.

   * `new` writes a ⬜ task with a fresh id after the last open task and prints the id; a tag may
     not be all digits or start with `#`, `<`, `>`, `/`;
   * the state commands move the task to its group (closed ones to the top), `rip` strikes the
     title, `done` refuses while a `<` task is open, a 🔁 job never changes, and a `tf.md` that has
     parse problems is never written; all ids are checked before anything is written;
   * `skill/SKILL.md` (rule 9) and `tf-followup` tell the agent to use them.

   Committed in 62b2bc2 on the branch `tf-new-and-chain-cli`, pushed there:
   https://github.com/blitzarx1/tf/compare/tf-new-and-chain-cli?expand=1

   The planned follow-up task is 1797336596 (comments and agent follow-ups in the cli). Options
   chosen: close, commit, push.

   Deploy: run the install one-liner (`TF_REF=tf-new-and-chain-cli` until it is merged).

A: Follow-up: a worktree is now only for work that spans several repositories.

   For one project the agent works a feature branch in the project folder, never a clone. If the
   working tree has uncommitted changes, the plan, in plan mode, asks you what to do with them:

   * take them into the task (they come to the feature branch and are committed with it);
   * commit them first, as a separate commit on the feature branch;
   * stash them and restore them after the work;
   * work in a clone, which leaves them out of the branch.

   Changes in `.tf` alone are bookkeeping and never trigger the question: they go with the closing
   commit. Changed in `skill/base.md` (`## projects`), `skill/tf-task/SKILL.md` and the README, on
   the same branch `tf-new-and-chain-cli`, which holds every change of this session, your earlier
   uncommitted `tf.md` edits included.

   Deploy: run the install one-liner (`TF_REF=tf-new-and-chain-cli` until it is merged).

</details>

## [done] `tf chain` shows the dependency chain of a task
`1797321893` `cli`

By default shows chain for tasks in status todo or backlog (open tasks).
If optional parameter `-f` is passed it shows full chain including closed tasks.

Chain is shown in 2 lines:
* first is `blocked by chain`: <task_id><<blocked_by_task_id><<blocked_by_blocked_by_task_id>...
* second is `blocking chain` : <task_id>><blocking_task_id>><blocking_blocking_task_id>...

Skills related to introspecting task connections should use this cli call instead of agentic
power.

<details><summary>C · A</summary>

C: Need to drop requirement to have both chain sides contain reference to each other, only one
   is enough to create deterministic graph.

   For user any side of the chain is required to be present, or both, but presence of both
   is not required.

   For the agent (when it creates new task) same requirement as for user, but let him priritize
   to reference other side on the blocked task. So if agent determins link between 2 tasks it
   should create reference of `<<task_id>` kind (`blocked_by` kind) and skip creating reference
   on the other task.

A: `tf chain <task_id> [-f]` is in, and a link needs to be written on one side only.

   * it prints `blocked by chain: <id><a<b` and `blocking chain: <id>>x>y`, a depth-first walk of
     the links in chip order, each task once; the graph is the union of the `<` and `>` chips;
   * closed tasks (✅ 🪦) and jobs are left out; `-f` shows them; a cycle is reported on stderr with
     exit 1; an unknown id fails;
   * `base.md`, the README and rule 9 of `skill/SKILL.md` now say that the owner may write either
     side or both and the agent writes only `<id` on the blocked task; the skill sends the agent to
     `tf chain` instead of reading the chips by hand.

   Committed in 62b2bc2 on the branch `tf-new-and-chain-cli`, pushed there:
   https://github.com/blitzarx1/tf/compare/tf-new-and-chain-cli?expand=1

   Note: the linter task 1796901683 still lists "a link that has only one end" as a violation; that
   line contradicts the new rule and should be dropped when it is planned. Options chosen: close,
   commit, push.

   Deploy: run the install one-liner (`TF_REF=tf-new-and-chain-cli` until it is merged).

</details>

## [done] support for custom `/tf` skills
`1797258750` `skill`\
`<1796373042`

We need to make sure that use can define custom per project set of skills to be used during `tf`
sessions. Maybe we can define format and place where to put custom tf skills inside the `.tf`
folder so they would be used along with the original `/tf` and would have pririty over them,
allowing, beside extending, `flavoring` or patching the `/tf` agentic functionalities.

For example I would like to add to `~/dev/exness/.tf` the skill that instructs agent to always tie
agent created tasks to jira tickets, which are available for him via `jira` skill.
I would also instruct it how to create merge requests in exness gitlab and I would also
instruct him how to generate api endpoint tester for emacs for specific exness service in
`~/exness/.http`.
And also skill for glab usage.

In this task let me add this new skill which u will help me to create and we will test the
new `customization` functionality with these set of custom skills.

The upper `./tf` skills are available for all inner `.tf` agents. This corresponds with current
setup when skills from `$HOME/.tf` are instructing all internal `.tf` agents.

<details><summary>A</summary>

A: Custom skills are in: a `.tf` may hold `skill/<name>/SKILL.md`, and `tf` finds and applies them.

   * rule 11 of `skill/SKILL.md`: `tf` walks up from the current folder to `~/.tf`, lists the custom
     skills of every `.tf` it passes and loads those that fit the step; the nearest `.tf` wins, all
     win over the shipped skills; rules 2, 3, 7, 10 and the format cannot be overridden;
   * `skill/base.md` (`## custom skills`), `tf-task`, `tf-job`, `tf-followup` and `README.md`
     (`## Customization`: custom skills, and plain `AGENTS.md` / `CLAUDE.md` for always-on rules)
     say so; no cli or installer change;
   * four skills in `~/dev/exness/.tf/skill/` (not a git repo): `exness-jira-tasks`,
     `exness-gitlab-mr`, `glab`, `exness-http-tester`.

   Committed in 75be12c on the branch `support-for-custom-tf-skills` (options 1,2,3), pushed:
   https://github.com/blitzarx1/tf/compare/support-for-custom-tf-skills?expand=1

   Deploy: run `tf update` after the merge to get rule 11; the live test of the exness skills (Jira
   chip, `glab` merge request, nearer `.tf` overriding a farther one) is still to do in a fresh
   session under `~/dev/exness`.

   Note: the auth token of `~/dev/exness/.http/env.json` was printed once into this session's
   output while reading the file format.

</details>

## [done] cleanup: pre-1.0 policy, migrations, agent setup
`1797251042` `docs` `skill`

cleanup task:

1. I see some .py srcripts. Why?
2. During last `tf update` i got message saying about removal update.sh in favor of `tf update`.
   You should create some local AGENTS.md (for current dev/tf) where u state that versions prior
   1.0.0 (first stable version) should not have any backward compatible code or clean up code,
   unless explicitly required by task. (these parts should be done manually or by agent only
   once).
3. Think about compatibility with local agents setup, in user home folder and in projects folder.
   Does tf account for it? maybe we shall specify this somewhere in skills? or use some model
   specific pathing?

<details><summary>A</summary>

A: Done on the branch `cleanup-pre-1-0-policy-migration-scripts-agent-setup-compatibility`;
   the owner chose to close, commit and push.

   1. The `.py` files were `migrate-md.py` and `migrate-tf.py`, one-off converters already applied
      (backups in `~/.tf-backup-20261210-*`); removed from `~/.tf`.
   2. `AGENTS.md` (imported by `CLAUDE.md`) states that versions before 1.0.0 carry no
      backward-compatible or cleanup code unless a task requires it. `tf update` no longer
      removes `update.sh`, and a test checks that `~/.tf` never gets a `.git`.
   3. Home setup links the skills into `~/.claude/skills` and `~/.agents/skills` and wires
      `~/CLAUDE.md` and `~/AGENTS.md`; projects under `$HOME` inherit it, and the skills are
      model-neutral, so no per-project or model-specific paths were added.

   Merge request: https://github.com/blitzarx1/tf/pull/new/cleanup-pre-1-0-policy-migration-scripts-agent-setup-compatibility

   Deploy: run `tf update` to get the new binary.

</details>

## [done] `tf update` replaces update.sh
`1797246482` `cli`\
`<1796916238`

implement `tf update` - replacement for update.sh. It can have the update.sh in the repo, but no
need to pull it to ~/.tf. better to have update.sh baked to the cli. it should explicitly list the
files which were touched. it should updatte VERSION file in the repo, if there are version
updates.

<details><summary>A</summary>

A: Done: `tf update` is a cli command (`cli/src/update.rs`) that replaces `update.sh`.

   * works from any folder: it uses `$HOME` and a temporary clone only;
   * lists every file it touched with its full path and the action; untouched files are counted;
   * rewrites `~/.tf/VERSION` only when the version changed;
   * removes the old `~/.tf/update.sh` and lists it; `update.sh` is not kept in `~/.tf` anymore.

   Branch `tf-update-replaces-update-sh`, committed and pushed (option 3). Tested with a temporary
   `$HOME`.

   Deploy: run the install one-liner once to get the new `bin/tf`; later `tf update` is enough.

</details>

## [done] `tf init` writes a task that explains tf
`1797245528` `cli`\
`<1796916238`

Replace the stub root `tf.md` by this: `tf init` writes the first task of the new `tf.md`,
already ✅, titled "set up `tf` in this project", with its id from the time of the init, and
`A:` follow-ups that say how to write a task and how to use the cli and the commands in the
agent. Short. The root `tf.md` of the repo is removed.

<details><summary>A · A</summary>

A: `tf init` now writes a first, already done task into the new `tf.md`, and the root `tf.md` is
   removed.

   * `cli/src/init.rs` holds the template; its id is the unix time of the init;
   * the task explains how to write a task and how to use `tf`, `tf <n>`, `tf -t`, `tf -j` and
     `tf update`;
   * two new tests check the shape of the template and the current id; `README.md` is updated.

   Committed and pushed on the branch `tf-init-starts-the-new-tf-md-with-a-completed-task` (option
   3).

   Deploy: run the install one-liner to get the new `tf` binary; `install.sh` still creates an empty
   `~/.tf/tf.md`.

A: Follow-up: the skills now give the merge request link after a push, and tie a project path to
   a git repository root.

   * `skill/tf-followup/SKILL.md`: the link comes right after every push, in the reply and in the
     `A:` note, and the push options are followed by it;
   * `skill/base.md` and `README.md`: a project path is the root of a git repository; a task about
     the home folder has no chip, a subfolder is a chip only when it is a repository root itself,
     also inside a repository; a plain subfolder never is. This task lost its `/cli` chip.

   Committed and pushed on the same branch.

   Deploy: run the install one-liner to get the changed skills.

</details>

## [done] the cli starts in Rust, with `tf init`
`1796916238` `cli`\
`>1796901684` `>1796916239` `>1796916241` `>1796916242`

The first task of the cli (task 1796916239): the project, the place of the binary and one
command that works from end to end.

Decided:

* the cli is written in Rust; this replaces the C with `flag.h` of the first description of the
  cli, and the Zig project that `cli/` holds today (untracked, the generated start only);
* the binary is named `tf` and lives in `.tf/bin/tf`;
* the first command is `tf init`: it creates the `.tf` folder of the current project. Inside a
  git repository the folder is created in the root of the repository, from whichever folder of
  it the command is started; outside one, in the current folder.

To decide in the plan:

* which `.tf` holds `bin/`; proposed: `$HOME/.tf/bin/tf`, because the service files of tf live
  only in `$HOME/.tf` and a project `.tf` has to exist before anything can be in it;
* how the binary gets there and onto the `PATH`: `install.sh` and `update.sh` build it with
  `cargo` (every user needs the Rust toolchain) or fetch a released binary;
* what `tf init` writes; proposed: only `.tf/tf.md`, from the template;
* a `.tf` that exists already; proposed: nothing is written, the command says where the `.tf` is
  and fails;
* `tf init --ignore` of the first description, which adds `.tf` to `.gitignore`: kept or
  dropped;
* the root of a git worktree or of a submodule: its own root, as `git rev-parse --show-toplevel`
  gives it, or the root of the main repository.

<details><summary>A</summary>

A: `tf init` and the Rust project `cli/` (std only) are in; `install.sh` is now the only installer,
   fetched by the one-liner in the README, and `update.sh` is gone. The installer needs `git` and
   `cargo` and fails with an install link if one is missing; it builds `cli/` and installs
   `~/.tf/bin/tf`, copies `skill/` and `VERSION`, never makes `~/.tf` a git repo and never touches
   `tf.md`. Running it again is the update. Options chosen: close, commit, push.

   Committed in 94cc256 on the branch `the-cli-starts-in-rust`, pushed there:
   https://github.com/blitzarx1/tf/compare/the-cli-starts-in-rust?expand=1

   Decisions: `.tf` that exists is left alone (exit 1); `--ignore` dropped; the root is
   `git rev-parse --show-toplevel`; prebuilt binaries from GitHub Releases are left for later.

   Deploy: run the install one-liner from the README (`update.sh` no longer exists) and put
   `$HOME/.tf/bin` on the `PATH`.

A: Follow-up: `install.sh` adds `$HOME/.tf/bin` to the `PATH` itself.

   The installer appends `export PATH="$HOME/.tf/bin:$PATH"` once to the startup file of the login
   shell (`~/.zshenv` for zsh, `~/.bashrc` for bash, else `~/.profile`). Committed in b60da70 and
   a61b5a9 on `the-cli-starts-in-rust`; checked by running the installer twice on the real home.

   Deploy: open a new shell to get `tf` on the `PATH`.

A: Follow-up: `install.sh` takes `TF_REF` and checks that `cli/` is there.

   The one-liner from a feature branch cloned `main`, which had no `cli/`, and failed in `cargo`.
   `TF_REF` picks the branch or tag to install; without `cli/` the installer stops before
   changing anything. A script piped to `bash` cannot know the URL it came from, so the ref is
   given by hand. Committed in dbfd131 on `the-cli-starts-in-rust`.

   Note: `raw.githubusercontent.com` caches branch URLs for about 5 minutes.

A: Follow-up: `install.sh` always reports the shell startup file and its other edits.

   The `PATH` line was skipped when the caller had `~/.tf/bin` on its `PATH` already, and the
   lines of `CLAUDE.md` and `AGENTS.md` were silent when present. Now `add_line` prints `added` or
   `unchanged` for each file, and the `PATH` line is checked on every run. Committed in 509d819 on
   the branch `install-reports-the-shell-startup-file`, pushed there:
   https://github.com/blitzarx1/tf/compare/install-reports-the-shell-startup-file?expand=1

</details>

## [done] can the cli replace the skills?
`1796916243` `!question` `cli` `skill`\
`>1796916239`

From the first description of the cli (task 1796916239): "We can ship only cli, which has
all the needed logic and scripts baked. User gets only `.tf/tf.md` after he runs
`tf init`", and "think how cli co-lives with commands functionality, maybe one can be
replaced with other".

* what stays with the agent (the plan, the work, the notes) and what moves to the cli (reading,
  ordering and changing `tf.md`, running a script job);
* whether the skills are baked into the binary and written by `tf init`, or stay files of
  `$HOME/.tf/skill`;
* whether `install.sh` and `update.sh` stay scripts or become commands of the cli.

<details><summary>A</summary>

A: The cli replaces the mechanical half of the skills, not the agent half.

   * to the cli: reading `tf.md` and picking the next task by the graph (`tf list`), changing
     it (`tf new`, `tf todo|backlog|done|rip`), `tf fmt` and `tf lint`, `tf job` for script jobs,
     `tf init`, `tf update`, `tf version`;
   * stays with the agent (skills): plan mode, investigation and implementation, the `A:`
     notes, proposing links, the follow-up options, agent jobs, and the owner's approval before
     a `tf.md` edit. `base.md` shrinks to the rules the cli enforces plus a pointer to
     `tf lint`;
   * the skills stay files in `$HOME/.tf/skill` for now: the agents load them through symlinks
     in `~/.claude/skills` and `~/.agents/skills`. Later `tf update` may extract them from the
     binary;
   * `install.sh` and `update.sh` stay scripts at first, since they deliver the binary; later
     `tf update` calls the script, which shrinks to fetching the binary. A released binary is
     better for users than `cargo`, which needs the Rust toolchain on every machine (task
     1796916242);
   * order: `init`, `list`, `fmt` and `lint`, the changing commands, `job`; a skill switches
     to a command only once it exists.

</details>

## [done] two kinds of job: a script job and an agent job
`1796901682` `jobs`\
`<1796901678` `>1796901681` `>1796916241`

A job is not deterministic today: its instructions are read anew on every run, and the
reading depends on the agent. A job that can be scripted becomes a script that any agent
runs the same way.

Decided:

* there are two kinds of job: a script job is deterministic and has a script; an agent job is
  not, the agent does it relying only on the body of the job;
* creating a script job produces its folder: `.tf/.jobs/<job id>/` with `job.py` (a simple
  Python script that gets the job done), `requirements.txt` and `.venv/`;
* the folder lives in the `.tf` whose `tf.md` holds the job;
* the venv is never committed: it is built on the first run from the pinned versions of
  `requirements.txt`, so nothing is installed into the system;
* the kind is picked when the job is created, by the agent in plan mode, as for any other work:
  the plan says which kind, and approving the plan approves it;
* to run a job the agent first looks for `.tf/.jobs/<job id>/job.py`; when there is none, the
  job is an agent job and the agent does it as it sees fit; when there is one, the agent only
  gets the required parameters from the owner and starts the script with them;
* the script is started through the cli, by the owner and by the agent alike (task 1796916241);
  until the cli can do it the agent starts `.venv/bin/python job.py` itself. It does not
  activate the venv, because an activated venv does not survive between the commands of an
  agent;
* a script that writes is a dry run by default and writes only with `--apply`;
* when the script fails the agent reports it and never does the job by hand; the fix of the
  script is a task;
* the `D:` of a script job says what the script does and lists its parameters; the script is
  what gets refined, not the `D:`.

To decide in the plan:

* what keeps a script job from being done by hand when its folder is missing (a fresh clone, a
  deleted folder): the task file does not say which kind a job is; proposed: the `D:` of a
  script job names `job.py`, and an agent that finds the name but no file stops and reports.

Where the rules go: the skill `tf-job`. It exists and today only runs a job, so it is modified,
not created:

* a new section for creating a job: the kind, and for a script job its folder, with one verified
  dry run before the job is recorded;
* the run section: the look for the script, the two ways from there, the parameters, and the
  rule for a failed script;
* recording a run: one more in `#<runs>` and an `A:` note; the `D:` of a script job is not
  rewritten after a run;
* `skill/base.md` keeps only the layout of `.tf/.jobs`.

The first job to get a script is 1796901681.

<details><summary>A</summary>

A: The rules of both kinds of job are in the skill `tf-job` (new section "Create a job", the run
   section looks for `.tf/.jobs/<job id>/job.py` first) and a short layout note is in
   `skill/base.md`. `.gitignore` keeps `.tf/.jobs/*/.venv/` out of git.

   Committed in e5b36be on the branch `two-kinds-of-job-script-and-agent`, pushed there:
   https://github.com/blitzarx1/tf/compare/two-kinds-of-job-script-and-agent?expand=1

   Decision on the open point: a description that names `job.py` while the file is missing stops
   the agent with a report; it never does the job by hand.

   Deploy: run `$HOME/.tf/update.sh` to get the new skill files.

</details>

## [done] a project path starts with `/`, inside its home
`1796979494` `skill`

Project path can start only from `/` and should represent relative path from current .tf to the
project. this means that it should be in the sybling or below the `.tf` in the file tree.
It should be explained in the relevenat skill.
This also implies that if the project is outside the current `.tf` tree, the tasks should be
put to corresponding upper `.tf`. Max is the root `.tf` in `$HOME`

<details><summary>A</summary>

A: A project path now starts with `/` and stays inside the home folder of its `.tf`.

   `base.md` says so in `## task header` (item 2) and in `## projects`: no `..`, no `~`, no
   absolute path outside it; a project outside the tree goes to the upper `.tf` that contains it,
   at most the root `.tf` in `$HOME`.

   Committed in 5c331eb on the branch `a-project-path-stays-inside-the-home-folder`, pushed (close,
   commit and push).

   Deploy: `$HOME/.tf/skill/base.md` is already updated; other machines get it with `tf update`
   after the branch is merged.

</details>

## [done] the description of a task has no `D:` label
`1796932324` `format`\
`>1796901683`

we do not need D: to mark the description, it is already outstanding due to not being
included into collapsed section

<details><summary>A</summary>

A: The description has no label any more: it is the text under the header at column 0, and
   `C:`/`A:` stay in the fold. Committed on the branch `description-without-the-d-label` and
   pushed (option 3, not merged to `main`). Worked in the project folder, no worktree.

   * `skill/base.md`, `skill/SKILL.md`, `tf-task`, `tf-job`, `README.md` and the template `tf.md`
     say "description" instead of `D:`; the examples lose the label and the 3-column hang;
   * migration: 10 of the 12 `tf.md` files under `~/` (about 170 descriptions) are converted and
     verified against their originals, the other two had no `D:`; originals are in
     `~/.tf-backup-20261210-nod/`; the script was in the session scratchpad and is not kept.

   MR link: https://github.com/blitzarx1/tf/compare/description-without-the-d-label?expand=1

   Deploy: merge the branch to `main`, then run `$HOME/.tf/update.sh`; until then the installed
   skills still expect `D:`.

   Note: old `A:` notes and open tasks that mention `D:` were left as written.

</details>

## [done] move the backlog group after the open tasks
`1796930200` `format`\
`<1796901673`

move backlog section after todo

<details><summary>A</summary>

A: The order of the groups is now ⬜/❔, 💤, ✅/🪦, 🔁.

   * `skill/base.md` and `README.md` state the new order;
   * `.tf/tf.md` and `~/dev/unlost/.tf/tf.md` (the only other file with 💤 tasks) are reordered;
   * committed and pushed to the branch `backlog-after-todo`.

   Deploy: run `$HOME/.tf/update.sh` to get the new `base.md`.

</details>

## [done] migrate every `tf.md` under `~/` to the new format
`1796901680` `format`\
`<1796901678` `>1796901681`

Convert every task file under `~/` to the format of task 1796901673 with a script, as the
migration to markdown was done (`~/.tf/migrate-md.py`, task 1796893624): a dry run by
default, `--apply` to write. It is applied when the tasks tagged `format` are installed.

The script:

1. Finds every `.tf/tf.md` under the root (`~/` by default); skips the worktrees and the copies
   inside packages.
2. Converts each file:
   * state, section and type to the pic: an open task of `# todo` is ⬜, of type `q` ❔; `[x]` is
     ✅; a cancelled task is 🪦, with the strikethrough around its title only; an open task of
     `# backlog` is 💤; a task of `# jobs` and any task of type `j` is 🔁, and the `[<n>]` of a
     job becomes `#<n>`; a split epic `[<n>]` is ⬜;
   * a wrapped title becomes one heading line;
   * the property lines become the header lines; the priority and the type are dropped;
   * a task without an id gets one: the time of the run, one second later for each next task, so
     that the ids stay unique;
   * a tag `e<id>` becomes a link: `>` to the epic on the task, `<` to the task on the epic;
   * an item of `L :` becomes a link: `<` on the task that held it, `>` on the other. The tasks
     written for this format list in `L :` the tasks they are blocked by; an older `L :` has no
     direction, so the dry run lists those links for the owner to check;
   * the body fields get the 3-column hang, and the fields after `D:` go inside a fold; the
     `J :` of a job becomes its `D:`, after the text of its `D :` if it has one;
   * the section headings and the separators are dropped; the order of the groups is kept.
3. Verifies each result against its original: the same tasks, ids, states and field texts.
4. With `--apply`, backs the originals up to `~/.tf-backup-<date>-<name>/` and writes.

This is the third migration of the task files (local `.tf`, markdown, now this format), which is
why the script becomes a job in task 1796901681.

<details><summary>A</summary>

A: The migration is done: all 12 `tf.md` files under `~/` (221 tasks) are in the new format.

   * script: `~/.tf/migrate-tf.py`, a dry run by default, `--apply` to write; it verifies every
     file against its original and writes nothing that fails;
   * originals: `~/.tf-backup-20261210-tf/`; a second run reports every file as already converted;
   * the link to the removed task 1796901679 and one to 1793348630 were dropped; nine old `L :`
     links in `~/.tf/tf.md` and two in `instrument-management` were written as `<`;
   * the three copies in `~/.tf/.worktrees` were skipped.

   Closed with commit and push of the branch `migrate-every-tf-md-to-the-new-format` (options 2,3).

   Note: `~/.tf/migrate-tf.py` is untracked in `~/.tf`; the job 1796901681 moves it to `.jobs`.

</details>

## [done] new `tf.md` format: pics, chips, body fields
`1796901673` `format`\
`<1796893624` `<1796901674` `>1796901684` `>1796901675` `>1796901676` `>1796901678`

The task file stays GFM markdown, but a task is no longer a list item: it is a `##`
heading with a state pic, up to three header lines of backticked chips and body fields
that hang at column 3. This task holds the whole format and is its reference. The work is
to write it into `skill/base.md`, the template `tf.md` and `README.md`; the other tasks
tagged `format` bring the skills, the Emacs mode and the existing files to it.

Layout:

* the file is a flat list of tasks: no sections, no separators, no tables;
* a task is a `##` heading, its header lines right under it, a blank line and the body; a blank
  line stands between tasks;
* the file is wrapped at 100 columns, with spaces only and no trailing whitespace; the heading
  line is exempt, because a `##` heading cannot continue on the next line: a title is one line,
  however long.

State: the pic that starts the heading, then a space and the title:

* ⬜ open;
* ❔ open question: it is answered, not implemented, and closes as ✅;
* ✅ done;
* 🪦 rip (was cancelled); its title is also struck through, with the `~~` around the title only:
  `## 🪦 ~~<title>~~`;
* 💤 backlog: it waits for the owner;
* 🔁 job: a job has this pic from the moment it is created, and never another.

The pics replace the sections `# todo`, `# done`, `# backlog` and `# jobs` and the types `q`,
`e` and `j`. The tasks stay grouped by state, in the order of the old sections: ⬜ and ❔ first,
in the order of the owner's priority; then ✅ and 🪦, newest first; then 💤; then 🔁.

Header: up to three lines under the heading. A chip is a value in backticks; a line holds one
kind of property, and the lines go in this order:

```
    ## ⬜ <title>
    `<id>` `<tag>` `<tag>`\
    `/<path>` `/<path>`\
    `<<id>` `<<id>` `><id>`
```

1. the id, then the tags. The id is required: every task has one, in every state, from the
   moment it is written, and a task without an id is a violation that the linter rejects (task
   1796901683). The id is a unix timestamp in seconds, unique in the file; it is recognised by
   being all digits, so a tag may not be all digits. A job has its run counter `#<runs>` right
   after the id, so a tag may not start with `#`; a job that has never run has no counter;
2. the projects, each path with a leading `/`, relative to the home folder of the `.tf`;
3. the links: first the tasks this task is blocked by (`<`), then the tasks it blocks (`>`).

A line that has nothing to say is left out; the first one always exists. Every header line but
the last ends with `\`, so that a preview keeps them on separate lines. A links line that passes
100 columns continues on the next line, with no `\` between its parts.

Links:

* `<123` is "previous": task 123 is done first, and this task is blocked by it;
* `>123` is "next": task 123 is done after, and this task blocks it;
* a chain reads in the order of the work: in `123 > 345 > 857` the task 123 is done first and
  857 last;
* every link has a direction and is written on both tasks: `>345` on task 123 means `<123` on
  task 345;
* a task lists only its direct links; the deeper ones are reached through them;
* the links replace `L :`, the tag `e<id>` and the epics; nothing else ties tasks together, and
  there is no priority: the graph of links orders the work (task 1796901675).

Body:

* a field starts at column 0 with `D: `, `C: ` or `A: `, and everything that belongs to it hangs
  at column 3, under the value; paragraphs, lists and fenced blocks are ordinary markdown there.
  The hang is 3 columns on purpose: markdown reads a paragraph indented 4 or more as a code
  block, which is why the label is `D: ` and not `D : `;
* `D:` is the description, `C:` the owner's comment and `A:` the agent's note; there is no
  `J :`, the instructions of a job are its `D:`;
* `D:` is always in the open. The fields after it are wrapped in a `<details>` fold, and its
  `<summary>` names them in order, as in `C · A · A`; the blank line after the `<summary>` line
  and the one before `</details>` are required. A task with no field after `D:` has no fold.

An example with every state:

```
    ## ⬜ deploy the new schema
    `1790000003` `db`\
    `/backend`\
    `<1790000002` `>1790000004`

    D: Apply the migration on production.

       1. Take a backup.
       2. Run the migration with `make migrate`:
          * on the replica first;
          * then on the primary.

    <details><summary>C · A</summary>

    C: Do it outside of the working hours.

    A: Planned for Sunday night.

    </details>

    ## ❔ does the migration lock the table
    `1790000005` `db`

    D: Check it for the size of the production table.

    ## ✅ write the migration
    `1790000002` `db`\
    `/backend`\
    `>1790000003`

    D: One migration for the three new columns.

    <details><summary>A</summary>

    A: Committed in 0a1b2c3 on the branch `write-the-migration`.

    </details>

    ## 🪦 ~~keep both schemas in parallel~~
    `1790000001`

    D: Write to the old and to the new schema for a month.

    <details><summary>A</summary>

    A: Rip by the owner: one switch is enough.

    </details>

    ## 💤 drop the old columns
    `1790000004`\
    `<1790000003`

    D: A month after the deploy.

    ## 🔁 write the release notes for a version
    `1795000000` `#3` `release`

    D: Write the release notes for a version.

       Parameters:

       * `version`: the version to describe, no default
       * `since`: the previous tag, default: the latest tag

    <details><summary>A</summary>

    A: Run 3: the notes for `0.9.0` are in `CHANGELOG.md`.

    </details>
```

Where it is written:

* `skill/base.md`: `## format`, `## task header`, `## task state`, `## task body`, `## tags` and
  `## jobs` follow this task, `## task type` goes away, and "the property lines are optional"
  becomes "the id is required";
* the template `tf.md`;
* `README.md`: its text on the format, and its top says what tf is, in these words: local
  deterministic agentic task tracker `tf.md`. Proposed place: right under the `# tf` title,
  above the italic line, in place of "A task list your coding agent works through".

The rules that stay: the id is a unix timestamp, the title is one sentence that starts with a
lowercase letter, and `## projects` with its worktrees and branches.

Builds on the branch `use-markdown-for-tasks` (task 1796893624), which is not merged to `main`.
Proposed: the tasks tagged `format` share one branch and reach `main` together, and the
migration (task 1796901680) is applied right after. Until then the installed skills and the
Emacs mode read the current format, and this file stays in it.

<details><summary>A</summary>

A: The format is written down in `skill/base.md`, the template `tf.md` and `README.md`.
   Committed in e285160 and 1df68b4, pushed to the branch `new-tf-md-format` of `origin`
   (options 1,2,3; not merged to `main`). Worked in the project folder, no worktree.

   * `base.md`: `##` heading with a state pic, header lines of chips, `D:`/`C:`/`A:` fields hanging
     at column 3, the `<details>` fold, `#<runs>` for jobs; `## task type` is gone and the id is
     required;
   * the template `tf.md` is one example task, not one per state, because it becomes the user's
     file; `README.md` starts with "local deterministic agentic task tracker `tf.md`";
   * the Emacs mode was removed for now by the owner (fe2568a): `emacs/` is gone and task
     1796901679 is not worked; the branch was made from `use-markdown-for-tasks` with `main` merged.

   MR link: https://github.com/blitzarx1/tf/compare/new-tf-md-format?expand=1

   Deploy: merge the branch to `main`, then run `~/.tf/update.sh` and migrate the task files
   (task 1796901680); until then the installed skills read the old format.

</details>

## [done] links order the work, no epics and priorities
`1796901675` `format`\
`<1796901673` `>1796901678` `>1796901685`

There is no epic, no split, no type and no priority any more. Tasks are tied together only
by the links of task 1796901673, and the graph they make decides the order of the work.
This task writes the rules below into `skill/base.md` and removes what they replace; the
skills follow in task 1796901678 and the Emacs mode in task 1796901679.

Removed:

* the type `e`, the tag `e<id>`, the state `[<n>]` and the skill `tf-epic`;
* the types `q` and `j`: the pic says what a task is, ❔ a question and 🔁 a job;
* the priority: there is no priority line;
* the plain link `L :`: every link has a direction, `<` or `>`.

The graph orders the work:

* `tf` takes the first ⬜ or ❔, or the task named by `tf -t <ref>`, and checks its `<` chips.
  When any of those tasks is open, the agent plans their work too, in the same plan: the deepest
  first, in the order of the `<` chips, then the task itself. The plan tells the owner so
  explicitly and names every task it covers;
* a task is done only when all its `<` tasks are done: it is never ✅ while one of them is open;
  each task of the plan is closed on its own, with its own `A:` note;
* the order of the file is the owner's priority among goals: what stands first is done first,
  with everything it is blocked by;
* ✅ unblocks; 🪦 unblocks too, and the agent names it in the plan, because the task that was
  blocked by it may make no sense any more;
* a `<` to a 🔁 job means "run it as part of the work": a job is never done, so it never holds a
  task open. It is the same link as any other, and the job gets a `>` chip from every task that
  runs it;
* a `<` task that is in the backlog (💤) is planned with the rest: the plan promotes it and tells
  the owner so explicitly;
* when the whole chain is too much for one go, the plan still lists all of it and its order, and
  says where the agent proposes to stop; the tasks that get finished are closed and the goal
  stays open;
* a cycle can never be worked; the linter rejects it (task 1796901683);
* the agent decides when to link tasks, in plan mode: when `tf <description>` turns into several
  tasks it links them, and when it spots related tasks in `tf.md` it links those too; approving
  the plan approves the links;
* the weight of a task is the number of its `<` chips; it is counted, never written.

To decide in the plan:

* whether `<` and `>` may cross `.tf` files; today `L :` goes only down the tree.

<details><summary>A</summary>

A: `skill/base.md` has no epics, types, `[<n>]`, priority or `L :` any more; the graph rules
   are written in `## links` and in the skills. Committed in e285160 on the branch
   `new-tf-md-format`.

   * decided in the plan: `<` and `>` join tasks of the same `tf.md` only (the old rule that links
     go down the tree is dropped);
   * `skill/tf-epic/` is deleted and nothing points to it; the skill `tf` lists the sub-skills
     `tf-task`, `tf-job`, `tf-followup`, `tf-update`.

   Note: `update.sh` does not delete skill folders, so `~/.tf/skill/tf-epic` stays after an update
   until it is removed by hand.

</details>

## [done] rename the state `cancelled` to `rip`
`1796901676` `format`\
`<1796901673` `>1796901678`

The state is called `rip` and its pic is 🪦; the title stays struck through, with the `~~`
around the title only.

Rename it everywhere: `skill/base.md`, the skills, `README.md`, the Emacs mode
(`tf-ts-cancelled-face`, the commands and their messages) and the tests. Not covered: the
wording of the notes of closed tasks.

<details><summary>A</summary>

A: `cancelled` is now `rip` (pic 🪦, `## 🪦 ~~<title>~~`) in `skill/base.md`, the skills and
   `README.md`. Committed in e285160 on the branch `new-tf-md-format`. The Emacs part of the
   task fell away: the mode was removed (fe2568a).

</details>

## [done] the skills read and write the new format
`1796901678` `format`\
`<1796901673` `<1796901675` `<1796901676` `>1796901680` `>1796901682`

`tf`, `tf-task`, `tf-followup` and `tf-job` read and write the format of task 1796901673
and follow the rules of task 1796901675; `tf-epic` is gone.

* `tf` takes the first ⬜ or ❔, or the task `-t` names, and plans its open `<` tasks with it in
  one plan, the deepest first, in the order of the chips; the plan says so explicitly; a task is
  closed only after all its `<` tasks;
* a ❔ is answered, not implemented: its answer is an `A:` and it closes as ✅;
* `-t` and `-j` match the heading and the id;
* closing turns the pic to ✅ and moves the task to the top of the ✅ group;
* a new job is written into the 🔁 group; every run adds one to its `#<runs>`;
* a task that names a 🔁 job with `<` is worked by running that job;
* `tf <description>` writes the new task as a heading, its header lines and a `D:`;
* every task the agent writes has an id. A task without an id is caught by the linter (task
  1796901683): the skills have no rule of their own for it;
* when the plan of `tf <description>` makes several tasks, the agent links them; when it spots
  related tasks in `tf.md`, it links those too; a link is written on both tasks;
* the plan names the order the graph gives, a 🪦 task among the `<` tasks, a 💤 task it promotes,
  and where it proposes to stop when the chain is too long for one go;
* a `C:` or an `A:` goes inside the fold, which is made with the first of them, and its letter
  is added to the `<summary>`;
* the descriptions of the skills name the pics, not the sections `# todo` and `# jobs`.

<details><summary>A</summary>

A: `skill/SKILL.md`, `tf-task`, `tf-followup` and `tf-job` read and write the new format;
   `tf-epic` is deleted. Committed in e285160 on the branch `new-tf-md-format`.

   * `SKILL.md` has a section `## the chain`: the open `<` tasks are planned with the task, the
     deepest first; the plan names a rip task, a promoted backlog task, a job it runs and where it
     stops; each task is closed on its own;
   * ❔ is answered and closes as ✅; closing turns the pic and moves the task to the top of the ✅
     group; a job is never closed, its `#<runs>` goes up; `-t`/`-j` match heading and id;
   * `C:`/`A:` go in the fold; `tf <description>` writes heading, header lines and `D:`, and links
     several tasks it makes (written on both).

   Not covered: the linter (task 1796901683), so a task without an id is not checked by anything yet.

</details>

## [done] the meaning of `<` and `>` in `README.md`
`1796901685` `format`\
`<1796901675`

`README.md` gets a section on the links, so that the meaning of `<` and `>` is written
down once, with examples, and not worked out again. What the section says:

* `<123` is "previous": task 123 is done first, and this task is blocked by it;
* `>123` is "next": task 123 is done after, and this task blocks it;
* a chain reads in the order of the work: in `123 > 345 > 857` the task 123 is done first and
  857 last; 857 is blocked by 345, and 345 is blocked by 123;
* a link is written on both tasks, on the links line of the header, the `<` chips before the `>`
  chips;
* a task lists only the tasks directly behind it; the deeper ones are reached through them;
* `tf` takes the first ⬜ and follows its `<` chips back: the plan covers every open task behind
  it, the deepest first, in the order of the chips, and the task itself is closed last;
* ✅ no longer blocks; 🪦 does not block either and is named in the plan; a 🔁 job never blocks, a
  `<` to it means "run it"; a 💤 task is promoted in the plan.

The first example, the chain above as three tasks; `tf` on 857 plans 123, then 345, then 857:

```
    ## ⬜ design the schema
    `123`\
    `>345`

    ## ⬜ write the migration
    `345`\
    `<123` `>857`

    ## ⬜ deploy
    `857`\
    `<345`
```

The second example, a goal: a task that only gathers other tasks has a `<` chip for each of them
and is closed last. Show one with three tasks behind it, one of them reached only through
another.

<details><summary>A</summary>

A: `README.md` has a new `## Links` section: the meaning of `<` and `>`, the rules, the
   chain 123 > 345 > 857 as three tasks and a goal (900) with three tasks behind it, one of
   them (903) only through 902. Committed in 1df68b4 on the branch `new-tf-md-format`.

</details>

## [rip] ~~does the hang of a field render as markdown~~
`1796901674` `format`\
`>1796901673`

The new format of `tf.md` (task 1796901673) rests on one CommonMark rule: a line indented
up to 3 spaces is still a paragraph, a list item or a fence, and only 4 spaces make a code
block. It was not checked in a renderer.

Check a task that has paragraphs, a nested list, a fenced block with a language tag, header
lines that end with `\`, a links line wrapped over two lines and a `<details>` fold after the
`D:`:

* on GitHub and in the VS Code preview;
* in the tree of the `markdown` tree-sitter grammar, which `tf-ts-mode` works on.

Check also that the `\` at the end of a header line breaks the line in both previews, and that a
paragraph that starts with a label (`D: text`) is read as a plain paragraph.

If it fails anywhere, the fallback is a list item per field: `- **D :** text`.

<details><summary>A · A</summary>

A: Partly checked, still open. Rendered with markdown-it 14 (CommonMark, `html: true`; it is
   what the VS Code preview uses): the 3-column hang is read as plain markdown.

   * works: paragraphs, a nested list and a fenced block with a language tag under a `D:` hang at
     column 3 and do not become code blocks; `D: text` is a plain paragraph; the `\` at the end
     of a header line gives a `<br>`; the `<details>` fold keeps its paragraphs; a links line
     wrapped over two lines was not tried;
   * not checked: GitHub (cmark-gfm, same CommonMark rules, expected to match) and the tree of the
     tree-sitter `markdown` grammar, which is not installed here (`~/.config/emacs/tree-sitter`
     has go, json, tfmd, yaml and zig only); the risk left is in how `tf-ts-mode` reads an
     indented fence or nested list, not in rendering;
   * the fallback (`- **D :** text`) is not needed on this evidence.

A: Cancelled by the owner: the markdown-it check above is enough, the rest is not worth
   checking.

</details>

## [done] use markdown for tasks, not a custom grammar
`1796893624` `format`\
`>1796901673`

The main `tasks.tfmd` file becomes `tf.md`.

Choose markdown flavor.

Choose markdown compatible symbol for every task header and body property.

Custom higlighting becomes an extension for basic markdown highighting.

This task should also cover migration of the existing `tasks.tfmd` across the system (file
tree starting from `~/`) to the new format.

<details><summary>A · A</summary>

A: `tasks.tfmd` becomes `tf.md`, plain GFM markdown, and the Emacs mode derives from
   `markdown-ts-mode`. Committed in 212292c and pushed to the branch `use-markdown-for-tasks`
   of `origin` (options 1,2,3,4; not merged to `main`). Worked in `.worktrees/1796893624/tf`.

   * format: header properties are a nested list with aligned colons (`  - id       : 123`),
     body fields have bold labels (`  **D :** text`), states and separators are unchanged;
     `base.md`, the skills, `README.md`, `install.sh` and `update.sh` follow, and the template
     is `tf.md`; `update.sh` only warns about a leftover `tasks.tfmd`;
   * Emacs: `tf-ts-mode` works on the text over `markdown-ts-mode` (Emacs 30+), on
     `/.tf/tf.md`; the typed-marker snap is replaced by padding the label when its `:` is
     typed; `tree-sitter-tfmd/` is gone and `update-grammar.sh` builds the `markdown` and
     `markdown-inline` grammars; 65 tests pass;
   * migration script `scratchpad/migrate-md.py` (dry run by default, `--apply` backs up to
     `~/.tf-backup-<date>-md/`): 15 files under `~/` verify; not applied yet, and the scratchpad
     may be cleared.

   MR link: https://github.com/blitzarx1/tf/compare/use-markdown-for-tasks?expand=1

   Deploy: merge the branch to `main`, run `~/.tf/update.sh`, `package-vc-upgrade tf-ts-mode`
   and `C-c C-u` (builds the markdown grammars), restart Emacs and the agent, then run the
   migration.

   Note: not checked in a renderer or in a live Emacs; the copies under
   `~/.config/emacs/elpa/tf-ts-mode` belong to the package, decide whether to convert them.

A: Follow-up: 12 task files are migrated to `tf.md`; the migration is applied.

   * converted (all verified against the originals): `~/.tf`, `dev/tf/.tf`, `dev/unlost/.tf`,
     `dev/exness/.tf`, the 7 `dev/exness/*/.tf` and `~/.config/emacs/.tf`;
   * left alone: the `package-vc` copy `~/.config/emacs/elpa/tf-ts-mode` (it is replaced by the
     upgrade), the template `dev/tf/tasks.tfmd` (renamed to `tf.md` on the branch) and 3
     worktree copies;
   * originals are in `~/.tf-backup-20261210-md/`; the script is kept at `~/.tf/migrate-md.py`
     (`python3 -I ~/.tf/migrate-md.py` is a dry run); the rename of `dev/tf/.tf/tasks.tfmd` is
     staged, not committed.

   Deploy: until the branch is merged and `~/.tf/update.sh` has run, the installed skills still
   read `tasks.tfmd`; to work with them now, run `~/.tf/update.sh` after the merge.

</details>

## [done] `/tf <description>` creates and implements a task
`1796826931` `skill`

This new approach make the task creation process frictionless in fully agentic DX.

After the command is supplied to agent it should go to plan mode as usual and start thinking
of the task implementation. The plan should include task creation as the first item.

<details><summary>A</summary>

A: `tf <description>` now creates the task from your words and works it in one go.

   Committed in 5f7b2de and pushed to the branch `tf-description-creates-task` of `origin`
   (options 2, 3, 4; not merged to `main`).

   * rule 4 of `skill/SKILL.md` no longer rejects free text: it is the description of a new
     task; the new section `tf <description>` makes "create the task" the first item of the
     plan, and approving the plan approves writing it;
   * `skill/tf-task/SKILL.md` and `README.md` mention the new form.

   Merge request: https://github.com/blitzarx1/tf/compare/tf-description-creates-task?expand=1

   Deploy: sync `~/.tf/skill` with `skill/` (or run `$HOME/.tf/update.sh` after the merge); it is
   not done yet.

</details>

## [done] return to local .tf files
`1796719998` `skill`

Return to project local `.tf` approach. The domain of the `.tf` is the file tree under the
`.tf` directory including it.

Put the current tasks from this file to the corresponding projects from the `/` task header
property. If the project directory does not exist - leave the task in the current file. As
this `~/.tf` is also valid it just has as a project dir the whole `$HOME` directory.

Lets discuss the diff between current approach and the target approach and decide what to do
with differences.

The `.worktrees` appraoch stays the same - if task requires multiple repos to be implemented
do it in a worktree if not - separate branch.

<details><summary>A</summary>

A: Project-local `.tf` is implemented in the tf repo; the migration of your tasks is not run
   yet. Committed in c001eb9 and pushed to the branch `local-tf-per-project` of `origin`
   (option 5, not merged to `main`).

   * the agent works the `tasks.tfmd` of the nearest `.tf` walking up (no search below), `/ :` is
     relative to the folder that holds that `.tf`; a task goes to its project's `.tf`, several
     projects to their nearest common ancestor (else `~/.tf`), a missing project folder stays
     in `~/.tf`; links go to the same file or `.tf` below, never above;
   * `~/.tf` keeps the skills, `VERSION`, `update.sh` and the one `.worktrees`; a project `.tf`
     holds only `tasks.tfmd`; `update.sh` and `install.sh` needed no change;
   * Emacs: `tf-ts-mode--root` is the home of the nearest `.tf`, new `tf-ts-mode--service-root`
     for worktrees and `update.sh`; 102 tests pass. `L :` completion is still one file only;
   * migration script `scratchpad/migrate.py` (dry run by default, `--apply` backs up to
     `~/.tf-backup-<date>-local/`): 197 tasks, 46 `homeradar` stay in `~/.tf`, missing
     `dev/exness/*` folders go to `~/dev/exness/.tf`. Not applied.

   MR link: https://github.com/blitzarx1/tf/compare/local-tf-per-project?expand=1

   Deploy: merge the branch to `main`, run `~/.tf/update.sh` and restart the agent; then run the
   migration (`migrate.py --apply`; the scratchpad may be cleared, say so and I rewrite it) and
   decide per project whether its `.tf` is git-tracked or excluded.

   Note: one link crosses scope, 1795186758 to 1793348630 (`configuration-router` to `hmr`);
   decide before migrating.

</details>

## [done] `tf-ts-mode-update` upgrades the package too
`1796721974` `emacs`

<details><summary>A · A</summary>

A: `C-c C-u` now runs `package-vc-upgrade tf-ts-mode` before `.tf/update.sh` and the grammar
   script. Committed in 010fd32 and pushed to the branch `tf-ts-mode-update-vc-upgrade` of
   `origin` (option 3, not merged to `main`). Worked in `.worktrees/1796721974/tf`.

   * `tf-ts-mode--upgrade-package` upgrades only a vc-installed `tf-ts-mode`, otherwise it
     skips with a message; a failure is reported and the update goes on;
   * the grammar script is looked up after the upgrade, so the fresh one runs;
   * the prompt, docstring and README say so; 5 new tests, all 101 pass. Not run in a live
     Emacs against a real upgrade.

   Deploy: merge the branch to `main`, run `package-vc-upgrade` once by hand and restart Emacs;
   later `C-c C-u` runs also need a restart to load the new code.

A: Follow-up: running `C-c C-u` created `~/.emacs.d/`, which made Emacs ignore
   `~/.config/emacs`; fixed.

   The cause was `emacs/update-grammar.sh`: it always installed the grammar into
   `~/.emacs.d/tree-sitter`, and Emacs prefers `~/.emacs.d` over the XDG dir when it exists.

   * the script now installs into `~/.config/emacs/tree-sitter` when that dir exists and
     `~/.emacs.d` does not; `TF_TS_DIR` still overrides;
   * the stray `~/.emacs.d` was removed and the grammar rebuilt into the XDG dir (a second run
     reported `unchanged`);
   * only the XDG branch was run, the case of an existing `~/.emacs.d` was not.

   Committed in 20021ab and pushed to the branch `update-grammar-xdg-dir` of `origin` (not
   merged to `main`).

   Deploy: merge the branch to `main`, run `package-vc-upgrade tf-ts-mode` and restart Emacs.

</details>

## [done] split the large agent.md into prefixed skills
`1796373042` `skill`

First we need to come to the aggreemenf on the list of skills.

In the `tf-task` and `tf-epic` inlcude the instruction that after the branch is pushed agent
should give user the MR link to create mr manually by user for convenience.

<details><summary>A</summary>

A: The skill is split into `tf` and five sub-skills. Committed in 3e6676e and pushed to the
   branch `tf-static-counter-section-order-skill-split` of `origin` (option 2,4, not merged
   to `main`).

   Agreed list: `tf` (entry, commands, shared rules), `tf-task`, `tf-epic`, `tf-job`,
   `tf-followup` (closing, rules 6 and 8) and `tf-update`. `base.md` keeps the format only.

   * `tf-task` and `tf-epic` give the MR link after a push, built from the `origin` url;
   * `tf update` is a new built-in command that runs `update.sh`;
   * `update.sh` and `install.sh` link every sub-skill next to `tf`; a sandbox run of `update.sh`
     created all links.

   MR link: https://github.com/blitzarx1/tf/compare/tf-static-counter-section-order-skill-split?expand=1

   Deploy: merge the branch to `main`, run `~/.tf/update.sh` and restart the agent.

</details>

## [done] stop decrementing the counter of epics
`1795819205` `epic` `format`

<details><summary>A</summary>

A: `[<n>]` of a split epic is now the number of its tasks and never changes. Committed in
   a46f6cf and pushed to the branch `tf-static-counter-section-order-skill-split` of `origin`
   (option 2,4, not merged to `main`).

   The uncommitted work found in `~/dev/tf` was taken as a patch, finished and committed;
   `base.md`, the README, `tf-ts-mode--sync-epic` and the tests changed. The 96 Emacs tests pass.
   An epic is still closed by the owner or by `tf` when none of its tasks is open.

   Deploy: after merge, `package-vc-upgrade`, `C-c C-u` in a `.tfmd` buffer and restart Emacs.

   Note: the dirty `~/dev/tf` (branch `static-epic-counter`) is left as is, its changes are now
   duplicated in the pushed branch.

</details>

## [done] the section `# done` follows `# todo`
`1796387139` `format`

<details><summary>A</summary>

A: The section order is now `# todo`, `# done`, `# backlog`, `# jobs`. Committed in 6587d0a
   and pushed to the branch `tf-static-counter-section-order-skill-split` of `origin` (option
   2,4, not merged to `main`).

   `base.md`, the README and the corpus test say the new order; the grammar and the Emacs mode
   work by heading and needed no change. The `# done` block of `~/.tf/tasks.tfmd` is moved above
   `# backlog` (backup in the session scratchpad). The tree-sitter corpus test was not run
   (no `tree-sitter` cli).

</details>

## [done] emacs freezes on `M-.` over a project path
`1795689778` `emacs`

There is alos a permission request appers to allow emacs access other projects folder. But
when I press allow, emacs is still hanged.

<details><summary>A</summary>

A: `M-.` on a path of the `/ ` line no longer hangs: the `tf` xref backend now takes the
   line. Committed in 7772fbc and pushed to the branch `worktree-by-id-and-project-nav` of
   `origin` (option 3, not merged to `main`).

   Cause (from the code, not reproduced in a live Emacs): on that line no `tf` backend answered,
   so `M-.` fell through to the default `etags` backend, which scans folders; that fits the macOS
   folder-access prompt and the hang. The backend now answers on every `/ ` path and declines
   elsewhere.

   Deploy: merge the branch to `main`, then `package-vc-upgrade`, `C-c C-u` in a `.tfmd` buffer
   and restart Emacs.

</details>

## [done] worktrees reference rework
`1795689902` `git` `skill`\
`<1794912891`

1. Worktrees folders should be called by task id. Now they are called with natural language -
   replace with task id.

2. Remove `R :` body property. When cursor over id or title part of the task pressing
   `C-cC-w` should navigate to worktree folder if exists. If not exist - message that the
   worktree is not exisists.

3. Migrate existing worktrees under the new format.

<details><summary>A</summary>

A: Worktrees are named by task id and `R :` and `summary.tfmd` are gone. Committed in 7772fbc
   and pushed to the branch `worktree-by-id-and-project-nav` of `origin` (option 3, not
   merged to `main`).

   Changes:

   * folder `~/.tf/.worktrees/<id>/`, and `<id1>-<id2>/` (ids ascending) when several tasks share
     one; `base.md` and `README.md` say so, and that the agent renames a folder when a task
     joins it;
   * `C-c C-w` on a task opens its worktree in dired, or says it does not exist (the lookup
     matches a whole id inside a folder name);
   * `R :` removed from the grammar, the mode, the highlights and the docs; an old `R :` is
     flagged as a stray field; `summary.tfmd` removed from the docs;
   * tests: 96 Emacs tests and 16 grammar corpus tests pass.

   Migration: the 19 folders of `~/.tf/.worktrees` renamed (4 shared ones got several ids:
   `1794832333-1794834219`, `1795096658-1795096659`, `1794910475-1794923980`,
   `1794997488-1794997522-1795012660`), the `summary.tfmd` files deleted, 23 `R :` fields removed
   and the paths in `A :` notes rewritten. Backup: `~/.tf-backup-20261126-wt/`. The note of
   "stylize filters" still names a folder that was gone before.

   Deploy: merge the branch to `main`, then `package-vc-upgrade`, `C-c C-u` in a `.tfmd` buffer
   and restart Emacs (the grammar changed).

</details>

## [done] `M-.` over a project path goes to the project
`1795690107` `emacs`

<details><summary>A</summary>

A: `M-.` on a path of the `/ ` line opens that project folder in dired (the path under point,
   also when the line has several). Committed in 7772fbc and pushed to the branch
   `worktree-by-id-and-project-nav` of `origin` (option 3, not merged to `main`); a missing
   folder gives an error message.

   Deploy: merge the branch to `main`, then `package-vc-upgrade` and restart Emacs.

</details>

## [done] simplify the `.tf` tree work logic
`1795685372` `skill`

* The `/tf` command  should should stop searching the directory tree and work only with
  `$HOME/.tf`.

  This will simplify the agent instructions and reduce the number of errors connected with the
  current complex two way `.tf` search procedure.

* `.tf-worktrees` should change its location to `$HOME/.tf/.worktrees`.

* `update.sh` and `install.sh` should be simplified and remapped to the new location -
  `$HOME/.tf`.

* All the metadata of `tf` should be stored in 1 loc - `.tf`. All the skills originals
  should be stored there and symlinks from home folder skills should be mapped to that skills
  location.

In the future with cli we should make it very easy for user to filter tasks by any property,
project, tag or just word pattern.

<details><summary>C · A</summary>

C: In this task we should migrate all the `.tf` with it's `.tf-worktrees` to the `$HOME/.tf`.
   All subfolder `.tf` and `.tf-worktrees` should be cleared and migrated to the 1
   `$HOME/.tf`

A: tf now lives only in `~/.tf`: no tree search, one `tasks.tfmd`, one skill original, one
   worktrees folder. Code committed in 28017d8 and pushed to the branch `single-home-tf` of
   `origin` (option 4, not merged to `main`).

   Changes in `~/dev/tf`:

   * `skill/base.md`, `SKILL.md`, `AGENTS.md`: the `.tf` is always `$HOME/.tf`; `/ :` holds one
     or more paths relative to `$HOME`; a task on one project with a clean git folder gets a
     feature branch in the project folder, several projects or a dirty folder get a worktree
     in `~/.tf/.worktrees`; links and `-t`/`-j` work within the one file;
   * `install.sh` and `update.sh` work on `$HOME/.tf` only, ask nothing, and link
     `~/.claude/skills/tf` and `~/.agents/skills/tf` to `~/.tf/skill`;
   * `README.md` and the Emacs mode (`tf-ts-mode-home`, links within the file, project path
     completion from git folders under `$HOME`); 93 tests pass.

   Migration: 11 old `.tf` folders merged into this file (9 todo, 14 backlog, 146 done, 1 job;
   paths relative to `$HOME`; the done list is ordered by id, not by closing time); the 19
   worktrees moved to `~/.tf/.worktrees` with their `summary.tfmd` paths fixed; old `.tf`
   folders, `.tf-worktrees`, `~/dev/CLAUDE.md`, `~/dev/AGENTS.md` and the stale skill copies
   deleted. Backup: `~/.tf-backup-20261126/`. In `~/dev/homeradar` and `~/dev/unlost`, which
   tracked their `.tf`, the removal is on the branch `remove-tf-folder` (5634ea8, 72af797 and
   5be8d51), pushed (option 4).

   Deploy: merge `single-home-tf` to `main`, then `package-vc-upgrade`, `C-c C-u` in a
   `.tfmd` buffer and restart Emacs. Until the merge `~/.tf/update.sh` would fetch the old
   `main`.

   Note: the `R :` of the homeradar task "stylize filters" points to a worktree that was gone
   before the migration. The 30 old `dev/tf` tasks without an id were only given a project.

</details>

## [done] do not create `.tf-worktrees` in the project `.tf`
`1795450010` `git`\
`<1794912891`

The `.tf-worktrees` are only make sense outside of the project. So project `.tf` should
not have sibling `.tf-worktrees`.

When running from a project folder isolation in the form of feature branch is enough.

<details><summary>A</summary>

A: A project `.tf` (home folder is a git repository) no longer uses `.tf-worktrees`: the
   agent works on a feature branch in the project folder. Committed in 66c2797 and pushed to
   the branch `no-worktrees-in-project-tf` of `origin` (option 1,2,3, not merged to `main`).

   Changes in `skill/base.md` and `README.md`:

   * `## projects`: defines a project `.tf` and a multi-project one; the worktree rule is for
     multi-project `.tf` only; a project `.tf` branches in its home folder, with no clone, no
     `summary.tfmd` and no `R :`;
   * step 3, step 5 and rule 8 of `tf` say `summary.tfmd` and `R :` are for worktree tasks only.

   Worked on the branch in `~/dev/tf` itself, not in a worktree.

   Deploy: merge the branch to `main`, then run `.tf/update.sh` in the installed projects to get
   the new `base.md`.

</details>

## [done] push the changes only to the feature branch
`1795435729` `git` `skill`

No pushes to main are allowed except explicit task requirement.

<details><summary>A</summary>

A: `base.md` now forbids pushing to the default branch unless the task explicitly requires
   it. Committed in 6917580 and pushed to the branch `push-only-to-feature-branch` of
   `origin` (option 3, not merged to `main`).

   Changes in `skill/base.md` and `README.md`:

   * `## projects`, Branches: the agent creates a feature branch right after cloning, commits
     only there and pushes only that branch;
   * rule 10: never push or force-push the default branch (`main`, `master`, `origin/HEAD`);
     the exception is an explicit requirement in `D : ` or `C : `, and an approved plan or an
     earlier "push" answer is not one;
   * rule 8: every push option names its branch, and the "left out" line says when rule 10
     removed an option;
   * steps 5 and 6 of `tf`: commit and push go to the feature branch.

   Worked in `.worktrees/1795435729`.

   Deploy: merge the branch to `main`, then run `.tf/update.sh` in the installed projects to get
   the new `base.md`.

</details>

## [done] add the body prop `L :` for linked tasks
`1795012660` `format`\
`<1794906029`

Add the `L :` body prop with grammar and emacs highlighting, indentatation giving full
support as any other body field.

It should contain the list of task ids the current task is connected to.

The `C-c C-l` should create the section or next list element if the section already exists.

Agent can advice user to connect some tasks on the stage of the initial task
planning/analysis.

When agent does the task it should check the available list to expand its context.

<details><summary>A</summary>

A: `L :` is a new body field holding the ids of linked tasks, and `C-c C-l` adds a link.
   Committed in 535795a, pushed to `main` (option 1, force-push after the author rewrite).

   Changes:

   * grammar: `L :` is a field label; tests added in the corpus;
   * `tf-ts-mode`: `tf-ts-mode-add-link` (completion from this file and the `.tf` folders below
     it; creates the field before `R :`, or appends an item), a pastel orange label, `M-.` and
     eldoc on an id of an `L :` item;
   * links go only down the tree: an upper `.tf` links lower ones, never the reverse;
   * `base.md`: the field, the direction rule and rule 9 (the agent reads linked tasks before
     planning and advises links, written after approval).

   Note: priority up/down moved to `C-c >` / `C-c <`, `C-c C-h` is unbound.

   Deploy: `package-vc-upgrade`, then `C-c C-u` in a `.tfmd` buffer, restart Emacs, and run
   `.tf/update.sh` in the installed projects to get the new `base.md`.

</details>

## [done] fix the invalid paths in R : body prop
`1794997522` `format`\
`<1794906029`

Whey the `R :` is created by agent it usually puts path relative to the agent working dir,
but it is placed into `.tf/tasks.tfmd` - on level lower than agent working dir, which
makes the path invalid, when I try to jump to it with `M-.`.

Maybe we can always write full paths relative to $HOME? Or second option is to take into
account that path will be placed one level lower than agent working dir and adding `../`
prefix to it should fix it. If we choose second option make sure it is not a bandage (just
adding `../` prefix to the wrongly computed path), but it should be rework of path computing
functionality to compute it correctly from the very begining.

<details><summary>A</summary>

A: `R :` paths are now relative to the home folder of the `.tf`, like `/ :`.
   Committed in 30bea3c, pushed to `main` (option 1, force-push after the author rewrite).

   Changes:

   * `M-.` resolves a reference against the home folder (`tf-ts-mode--ref-base`), falling back
     to the file's folder outside a `.tf`;
   * `base.md`: the agent computes the path as the absolute path of the file minus the home
     folder, never from the working directory; no `../` patch;
   * the existing `R :` path of an older task was converted to the new base.

   Deploy: reload `tf-ts-mode` and run `.tf/update.sh` in the installed projects.

</details>

## [done] remove task types as they are not used
`1794997488` `format`

<details><summary>A</summary>

A: Types `t` and `b` are removed; `q`, `e` and `j` stay. Committed in eb13609, pushed to
   `main` (option 1, force-push after the author rewrite).

   Changes:

   * grammar: `type_value` is `q`, `e` or `j`; any other letter is a `bad_type_value`, shown
     as a warning;
   * `tf-ts-mode`: the bug face is gone; `base.md` and `README.md` say a task without a type is
     a plain task, a bug too;
   * the `; b` lines of two older tasks were removed.

   Deploy: `C-c C-u` in a `.tfmd` buffer, restart Emacs, and run `.tf/update.sh` in the
   installed projects.

</details>

## [done] fix `summary.tfmd` layout
`1794922452` `format`

Right now the layout of `summary.tfmd` is not supported by tf-ts-mode and i see invalid
highlighting.

What can u suggest? Either we transform layout to recongnizable with `.tfmd` or use plain
`.md`, or modify the `.tfmd` grammar and highlighting to make the current layout recognizable
by `.tfmd`.

Give me some options and lets fix this.

<details><summary>A · A</summary>

A: `summary.tfmd` now has a fixed layout and the grammar accepts its disclaimer. Committed in
   cbf0bed, pushed to `main` (option 1,2,3).

   Changes:

   * `base.md`: one disclaimer paragraph with the `.tf` path, a blank line, `# done`, then the
     mirrored tasks; no other sections;
   * grammar: an optional `preamble` of free text before the first section, shown as a comment;
     text after a section is still an error;
   * tests added in the corpus and in `tf-ts-mode-test.el`.

   Worked in `.worktrees/1794922452`.

   Deploy: `C-c C-u` in a `.tfmd` buffer, restart Emacs, then run `.tf/update.sh` in installed
   projects to get the new `base.md`.

A: Follow-up: copying `summary.tfmd` and `R :` is now part of closing a worktree task, never
   an option.

   Changes in `base.md`:

   * `## projects`: every worktree task ends with a `summary.tfmd` entry and an `R :`, and
     follow-ups refresh the entry;
   * step 5 of `tf` and rule 8: the summary is no longer in the options list; one line says it
     is written;
   * rule 8 rewrapped to 100 columns.

   Committed in d818818 and 1d800b7, pushed to `main`.

   Deploy: run `.tf/update.sh` in the installed projects to get the new `base.md`.

</details>

## [done] agent should do ANY task ONLY in .tf-worktrees
`1794912891` `git` `skill`

Enforce the rule for the agent when doing task with `/tf` it should do it not in
project path but in the `.tf-worktrees` directory, creaing the corresponding folder.

This is for ANY task. The old rule where agent could modify source code in the project folder
should be deleted.

<details><summary>A</summary>

A: Code changes are now done only in `.tf-worktrees`, never in the project folder.
   Committed in 5a953ba, pushed (option 1,2,3).

   Changes in `skill/base.md` and `README.md`:

   * `## projects`: one rule for one or several projects, a fresh clone of each into
     `.tf-worktrees/<task-folder>/<project>/`, link from the project's `origin` or asked;
   * not covered: `tasks.tfmd` edits and `q` questions;
   * step 3 and step 5 of `tf` follow.

   Deploy: run `.tf/update.sh` to get the new `base.md`.

</details>

## [done] error on opening `tf-ts-mode`
`1794909480` `emacs`

Got the followin error when open `tf-ts-mode`:

```
    ⛔ Warning (treesit-font-lock-rules-mismatch): Emacs cannot compile every font-lock rules because a mismatch between the grammar and the rules.  This is most likely due to a mismatch between the font-lock rules defined by the major mode and the tree-sitter grammar.

    This error can be fixed by either downgrading the grammar (tree-sitter-tfmd) on your system, or upgrading the major mode package.  The following are the temporarily disabled features:

    - `error' for tfmd,
    - `field' for tfmd.
```

<details><summary>A</summary>

A: The grammar installed in Emacs predates the `R :` task, so `tf-ts-mode` could not compile
   its `field` and `error` rules; a new script rebuilds it. Committed in 624d56e, pushed
   (option 3).

   Cause: `package-vc-upgrade` updates only the Elisp, never the compiled grammar.

   Changes:

   * `emacs/update-grammar.sh` builds the `tfmd` grammar with `cc` and installs it in
     `~/.emacs.d/tree-sitter/`;
   * `C-c C-u` (`tf-ts-mode-update`) runs `.tf/update.sh` and then that script;
   * `update.sh` stays the general update of the agent instructions only.

   Deploy: `package-vc-upgrade`, then `C-c C-u` in a `.tfmd` buffer, then restart Emacs.

</details>

## [done] fix the vertical limit of a triple quote block
`1794908780` `emacs`

Check the current `tasks.tfmd` the task with id `1794834219` has 2 issues regarding
vertical limit for triple quote block visual:

1. First block successfully shows `... 50 more lines`, which is good, BUT when the block opens
   there is a red highlightin like with wrong indentation, howeverw the indentation is
   correct.

2. Second block for some reason is not showing how many lines are hidden... And it has the
   same red highlighting problem, when the block opens.

<details><summary>A</summary>

A: Both fixes are in `emacs/tf-ts-mode.el`; not committed (option 1).

   Causes:

   * the red lines: the indent check used `current-indentation`, which reads 0 for lines hidden
     by a fold, so they were flagged; `tf-ts-mode--text-indent` now counts from the raw text;
   * the missing count: the marker was a `display` overlay on the first hidden line, which was
     blank in the second block, so nothing drew; the marker is now the `after-string` at the
     end of the hidden range.

   Two tests added, the line-fold tests adapted; all 83 pass.

   Deploy: reload `tf-ts-mode` in emacs; rebuild the `tfmd` grammar library, the installed one
   is stale (no `ref_label`).

</details>

## [done] `R :` body property - task references
`1794906029` `format`

Add new `R :` body propery which holds a list of references for the current task.

It should always be the last item in task body. So we need emacs error highlighting to
validate order, like it is done for header properties. We also need to make sure
that emacs will be able to jump to the provided address in vimgrep (or `grep -rn`) format.

In current flow this will be usually filled by the agent which will refer to `.tf-worktree`
task in corresponding `summary.tfmd`. When copying task to `summary.tfmd` the `R :` body
property should be ommitted.

In future we will store here source code references in vimgrep format for navigating to
code's `TODO`s or `FIXME`s.

The path should be relative to the current `tasks.tfmd` file and contain line number.

<details><summary>A</summary>

A: `R :` is a new last body field of a task: a list of `path:line` references, which `M-.`
   jumps to in emacs. Not committed (option 1).

   Changes:

   * `base.md` documents the field and the `summary.tfmd` rule;
   * the grammar parses `R :` and flags a field after it (`stray_field`) or a list line that
     is not a reference (`bad_ref`); the highlights and the emacs mode follow;
   * `tf-ts-mode` has an xref backend, so `M-.` on a reference opens the file at the line.

   Deploy: rebuild and reinstall the `tfmd` grammar library, reload `tf-ts-mode`, and run
   `.tf/update.sh` in the installed projects to get the new `base.md`.

</details>

## [rip] ~~install.sh copies extra files~~
`1794900072` `install`

Check why the latest version of `install.sh` stopped removing directories like emacs or
ts... Compare with version in ~/dev/exness/instrument-management

<details><summary>A</summary>

A: Cancelled by the owner: no leftover files were found in `~/dev/.tf` or any installed
   `.tf`, and `install.sh` still cleans the clone. No code changed.

</details>

## [done] hide lines after the 10th of a ``` block
`1794835017` `emacs`

When the cursor is not on the ``` block or its content, the content should be hidden in
vertical dimension as well as in the horizontal.

<details><summary>A</summary>

A: Fenced blocks past `tf-ts-mode-max-block-lines` (default 10, nil disables) fold into one
   `... N more lines` row when point is outside; the block at point is shown whole.
   Committed in bf4a279, pushed (option 1,2,3).

   Deploy: reload `tf-ts-mode` in emacs.

</details>

## [done] discard `root` in favor of `closest-root`
`1794834432` `skill`

We should allow user to have `.tf` folder on any level.

The `/tf` command should find the closest `.tf` in the current directory or closest in the
parents tree and search tasks in it and modify them accordingly. For the context the `/tf`
command should load all `closest-root` and `children` `.tf`, so it is aware of any task and
jobs up to `closest-root` `.tf`.

This way user can have some local project `.tf` and global multiproject `.tf` without single
`root` tf approach.

<details><summary>A · A</summary>

A: `base.md` now works the closest `.tf` and loads every `.tf` below its home folder; `/ :`
   is relative to the owning `.tf`'s home folder; `-t`/`-j` also search children and edit the
   file that holds the item. README and scripts reworded (`TF_PROJECTS_DIR` kept). Committed
   in bf4a279, pushed (option 1,2,3).

   Deploy: run `.tf/update.sh` to get the new `base.md`.

A: Follow-up: `update.sh` and `install.sh` now know the tf tree, so its `.tf` folders keep
   one version.

   * `update.sh` updates its `.tf` and every `.tf` below its home folder from one clone; a
     `.tf` above is only reported when its version differs;
   * `install.sh` takes `skill/`, `VERSION` and `update.sh` from the nearest ancestor `.tf`,
     offline (`TF_FRESH=1` uses the clone's version);
   * rule 1 of `base.md` makes the agent warn once when the `VERSION` files of the tree differ.

   Committed in 73583cb, pushed (option 1,2,3).

   Deploy: run `.tf/update.sh` to get the new `base.md` and the new script.

</details>

## [done] fix write confirmation option
`1794834219` `skill`

Demonstration of the real conversation with current `base.md`:

```
    ok, do what u suggestr

    Ran 2 shell commands

    hmr now has the generated code from a clean regeneration with the local swagger v0.32.3, with the unrelated churn reverted. The build and all ./internal/... tests pass, and gofmt is clean.

    The generated diff has only coefficient changes:
    - safeguard_preset_leverage_coefficient_parameters.go: the new description, Minimum: 1e-08 in the comments, and validate.Minimum(..., 1e-08, false) for all five fields.
    - embedded_spec.go: the new description and "minimum": 1e-8 in both embedded spec copies. It also adds the minimum key to the first copy. That is the generator's own output, not a hand edit.

    I reverted two unrelated changes the regeneration produced: the field-order change in period_flexible_h_m_r_parameter_values.go and the matching hunk in embedded_spec.go.

    Both repos are ready, and nothing is committed. In news-management, tsc is clean and all 172 jest tests pass. I haven't run the hmr lint or the itests, and I haven't applied the migration to a database. The 4 broken FEAT1 events still need manual recovery.

    Choose how to close the task:
    1. close the task;
    2. close and commit;
    3. close, commit and push.

    I'll also write a summary.tfmd in the worktree folder if you want one.

    ✻ Cooked for 48s · done 3:01 PM

    ❯ 3

    Pushed to TOMS-5677-hmr-sg-leverage-coef, ran 2 shell commands

    Two lines went over 100 columns. I'll rewrap them.

    Ran 1 shell command

    The task is closed with option 3 (close, commit and push).

    - hmr: 3d2d2f98 is pushed to TOMS-5677-hmr-sg-leverage-coef.
    - news-management: 7ef81023 is pushed to the same branch name.
    - .tf/tasks.tfmd: the task is [x] at the top of # done, with an A : summary covering the notes and deploy steps.

    I did not write summary.tfmd in the worktree folder, because you didn't ask for it. Say if you want it.

    ✻ Crunched for 34s · done 3:02 PM

    ❯ please write it

    ⏺ Write(~/dev/exness/.worktrees/1794832333-1794834219/summary.tfmd)
    Wrote 38 lines to ~/dev/exness/.worktrees/1794832333-1794834219/summary.tfmd
    This is a reader's summary and only a reference to the root `.tf` (`/Users/dmitrii.samsonov/dev/exness/.tf`).
    The root `.tf/tasks.tfmd` is the source of truth; nothing here is read for state.

    # done

    - [x] fix validation for fhmr sg leverage field, make it > 0
    . 1794832333
    : TOMS-5764

    D : Using jira skill check the task. The error in the task is supposedly from public api.
    … +28 lines

    I wrote summary.tfmd in /Users/dmitrii.samsonov/dev/exness/.worktrees/1794832333-1794834219/. It opens with a note that it's only a reference to the root .tf. Below that is the closed task in tasks.tfmd format, copied from the root .tf/tasks.tfmd.

    ✻ Sautéed for 8s · done 3:02 PM
```

As u see from the example the strict option like 1. write, 2. write and commit, 3. write and
commit and push. Are not covering all the possible cases and causes additional questions. I
want u to form options dynamically depending on the context of the task and what has been
done. The goal is to present use all the possible options and let him chose in 1 prompt with
digit in it.

Second problem with confirmations:
I asked to fix integration tests, after agent commited and pushed to repo. And this is his
answer:

```

    The failure is mine. The itest inserts a leverage_coefficient_costly value below 1e-8, and the new migration check rejects it. I'll find the zero values the itest uses.

    Ran 1 shell command

    The itest at service_test.go:1193 stored Costly as 0, which is now invalid, so I'm switching it to check that the smallest allowed value is stored unchanged. · summary

    Ran 1 shell command

    go vet -tags integration is clean, and no other itest uses a zero coefficient. I'm committing and pushing the fix.

    Pushed to TOMS-5677-hmr-sg-leverage-coef

    I fixed the failing integration test and pushed it as fd371297. I couldn't run the itests here (no Docker), so the CI pipeline is the check.

    Cause: the failing case was TestPeriodService_Update/create_flexible_period_and_assign_custom_parameters. It stored Costly: 0 and asserted explicit 0 must be stored as 0. The migration check now requires >= 0.00000001, so Postgres rejected the insert (safeguard_parameters_leverage_coefficient_costly_check). I changed it to 1e-8 and asserted that the value is stored unchanged. The other itests use no zero coefficient, and go vet -tags integration compiles. Only that test and its assertion changed.

    I missed this before. I had noted that the itests weren't run, but I never searched them for zero coefficients.

    Everything else in the job passed, including the new unit tests TestLeverageCoefficientValidation_RequiredAndAtLeastPublicAPIMinimum and TestChangeLogUpdating_LeverageCoefficientPerStatus.

    I haven't added a follow-up note to the closed task in tasks.tfmd about this CI fix. Tell me if you want one.

    ✻ Cooked for 35s · done 3:12 PM

    ❯ add follow up note, commit and push

    Ran 2 shell commands

    I added the follow-up A : note to the closed task in .tf/tasks.tfmd, and the same note to summary.tfmd in the worktree. There is nothing to commit or push for it. Neither file is in a git repo, because .tf and the .tf-worktrees folder are outside both. The code fix is already committed and pushed as fd371297.
```
Why he has not explicitly shown the option list, asking user to pick the action? Think what
channge to do to `base.md` to avoid such cases in the future

<details><summary>A</summary>

A: `base.md` has a new rule 8: every choice point offers one numbered list built from the
   context (record, worktree summary, commit and push per repo, combinations), answered once
   with digits; step 5, step 6 and the epic split refer to it.
   Committed in bf4a279, pushed (option 1,2,3).

   Deploy: run `.tf/update.sh` to get the new `base.md`.

</details>

## [done] remove `migrate` sub-command from `/tf` command
`1794833660` `skill`

Lets later rethink the migration mechanism if needed, now it is overcomplication.

<details><summary>A</summary>

A: `tf migrate` removed from `base.md`, `SKILL.md` and `README.md`.
   Committed in bf4a279, pushed (option 1,2,3).

</details>

## [done] multi-project source management
`1794826815` `git` `skill`\
`>1794820364`

When `/tf` works a task, the agent analyzes the scope and the `projects directory` and
decides whether it needs one project or several.

* one project: find it in the projects directory, or ask for the git clone link and clone
  it there; modify the code inside that folder
* several projects: ensure the `.tf-worktrees` folder in the projects directory, create in
  it a folder named after the task title and clone the projects there
* after the task is done the agent asks to create or update `summary.tfmd` in the worktree
  folder: a disclaimer that it only refs the root `.tf`, then a mirror of the tasks of that
  worktree
* the source of truth stays the root `.tf`; `summary.tfmd` is just a summary for the owner

<details><summary>A</summary>

A: Done: `## projects` in `base.md` describes the multi-project source management.

   * one project: find it in the projects directory, else ask for the clone link and clone it
   * several: `.tf-worktrees/<task title>` with a clone of each project; the path goes in an
     `A : ` note of the task
   * step 5 asks separately whether to write `summary.tfmd` in the worktree (a disclaimer plus a
     mirror of its tasks); the root `.tf` stays the source of truth
   * README has a `## Projects` section

   Chosen: close.

   Deploy: run `.tf/update.sh` in installed projects to get the new rules.

</details>

## [done] `tf migrate <dir>` merges nested `.tf` folders
`1794826814` `skill`\
`>1794820364`

If the path is a directory, walk it recursively looking for `.tf` folders.

* add their tasks to the root `.tf` with their existing tags, `/ :` set to the relative path
  of the project (the folder that held that `.tf`)
* after a successful merge delete each migrated old `.tf` folder, so they do not break the
  hierarchy of the root `.tf`; the preview lists them and they are deleted only after the
  owner approves

<details><summary>A</summary>

A: Done: `tf migrate <dir>` merges old `.tf` folders into the root `.tf`.

   * their tasks keep sections, state, ids (next free second on a clash), type, priority, tags
     and fields, and get `/ :` from the folder that held the `.tf`
   * the preview lists the `.tf` folders to delete; they are deleted after the owner approves
   * the agent names the `CLAUDE.md`, `AGENTS.md` and skill copies next to them and leaves them
     to the owner; README updated

   Chosen: close.

   Deploy: run `.tf/update.sh` in installed projects to get the new rules.

</details>

## [done] root `.tf` discovery in the agent flow
`1794826813` `skill`\
`>1794820364`

`/tf` finds the nearest root `.tf`, to process tasks wherever in the projects directory it
is started.

* jobs run from the `/ :` path of the task
* the agent reads `/ :` to decide which project or projects a task needs
* the `tf` command definitions in `base.md` and `SKILL.md` updated

<details><summary>A</summary>

A: Done: the agent finds the root `.tf` by walking up and scopes `tf` to the project.

   * rule 1 of `base.md`: the nearest `.tf/tasks.tfmd` is the root, `/ :` is relative to it
   * step 1: inside a project folder only items whose `/ :` is that folder or below count
     (also for `tf <n>` and `-t`; `-j` is not filtered)
   * steps 3 and 6: work and jobs run in the folder of `/ :`
   * `AGENTS.md`, `SKILL.md` updated; copies synced

   Chosen: close.

   Deploy: run `.tf/update.sh` in installed projects to get the new rules.

</details>

## [done] install and update for a projects-directory root
`1794826812` `install`\
`>1794820364`

`install.sh` asks the owner to confirm or edit the `projects directory`; the default is
the `pwd` of the script. It is the root of the `.tf`, and `$HOME` is allowed.

* `install.sh` installs the root `.tf` there
* `update.sh` works from the root `.tf` and keeps the skill copies working for the projects
  below it
* README updated

<details><summary>A</summary>

A: Done: install and update work with a projects directory as the root.

   * `install.sh` asks for the projects directory (default: where `.tf` was cloned;
     `TF_PROJECTS_DIR` answers in advance) and moves `.tf` there if it differs; skill copies and
     the `CLAUDE.md`/`AGENTS.md` lines go in the root only
   * `update.sh` updates the `.tf` next to itself, so `../.tf/update.sh` works from a project
     folder, and prints the root
   * checked in scratch dirs: default, edited path, update from a subfolder; README updated

   Chosen: close.

   Deploy: run `.tf/update.sh` in installed projects.

</details>

## [done] create a task in 3 steps with `C-c C-t`
`1794826811` `emacs`\
`>1794820364`

Make the new task interactive.

1. the title, one line, cannot be blank
2. the project path with autocomplete (from the `/ :` values and the directories of the
   projects directory); blank means no `/ :`
3. the tags with autocomplete from the tags of the root `.tf`, separated by `, `; blank
   means no tags

After the third step the task is created in the existing way, with the new property.

<details><summary>A</summary>

A: Done: `C-c C-t` asks for the title, the project path and the tags.

   * the title is one line and is asked again while blank; the path completes from the `/ :`
     values in use and the folders of the root, blank means none; the tags complete from the
     tags in use, separated by `, `, blank means none
   * the task gets the id, the `/ :` and the `: ` lines in order; from Lisp
     `tf-ts-mode-new` still works without arguments
   * 4 ert tests added, 78 pass; README and header comment updated

   Chosen: close.

   Deploy: `M-x package-vc-upgrade` for `tf-ts-mode`, then reopen the `.tfmd` buffer.

</details>

## [done] support the `/ :` property in the Emacs mode
`1794826810` `emacs` `format`\
`>1794820364`

Account for `/ :` in `tf-ts-mode`.

* a face for the property line in font-lock
* indentation and the header-end regexps know the line
* typing `/ ` on a header line moves it to its place (right after the id)
* eldoc and `C-c C-i` show it
* ert tests and the README

<details><summary>A</summary>

A: Done: `tf-ts-mode` knows the `/ :` header line.

   * font-lock: path marker as a delimiter, the path as a string
   * property ranks are now id 0, path 1, priority 2, type 3, tags 4; the priority, type, tags
     and epic code, the property regexps and the snap of a typed `/ ` use them
   * eldoc on a `/ ` line shows the folder it resolves to (new `tf-ts-mode--root`); splitting an
     epic gives its subtasks the epic's path
   * 5 ert tests added, 74 pass; README and header comment updated

   Chosen: close.

   Deploy: `M-x package-vc-upgrade` for `tf-ts-mode`, then reopen the `.tfmd` buffer.

</details>

## [done] add the `/ :` property to `base.md` and grammar
`1794826809` `format` `emacs`\
`>1794820364`

Project path moves out of the tags into a header property `/ :`.

* the value is a path relative to the root `.tf`; empty or absent means the `projects
  directory` itself
* the order of header lines becomes `.`, `/`, `!`, `;`, `:`
* `base.md`: `## task header` describes the property and the order; jobs are run from the
  `/ :` path
* `grammar.js`: the property line, a `stray_property` when out of order; regenerate `src/`,
  update `queries/highlights.scm` and the corpus tests

<details><summary>A</summary>

A: Done: `/ :` is a header property, between the id and the priority.

   * `base.md`: `## task header` describes it (a path relative to the root `.tf`, empty or
     absent = the projects directory) and the new order; a job runs from its `/ :` folder
   * grammar: `path` node, `/` in `stray_marker`, highlights, a corpus case; 11 corpus tests
     pass and `tasks.tfmd` parses with 0 errors
   * copies of `base.md` synced

   Chosen: close.

   Deploy: run `.tf/update.sh` in installed projects; rebuild the grammar library with
   `tree-sitter build -o ~/.emacs.d/tree-sitter/libtree-sitter-tfmd.dylib`.

</details>

## [done] unified `.tf` directory in user $HOME folder
`1794820364` `skill`\
`<1794826815` `<1794826814` `<1794826813` `<1794826812` `<1794826811` `<1794826810` `<1794826809`

Replace current per-project with user wide `.tf`, where project functionality stays on the
level of tags.

Installation and migration:

* change `install.sh` script to install the `.tf` user-wide
* during installation the user should confirm or edit the `projects directory`
* correspondingly change the `update.sh`
* if `/tf migrate` is provided path arg which is a directory it should recursively walk
  directory searching for `.tf` and migrating them to user-wide `.tf`; it should add tasks to
  `~/.tf` with existing tags and adding to the first place tag which is the parent folder name
  of the processed `.tf` (project name).

New task creation:

* when creating new task with `C-c C-t` in user-wide `.tf` it should be interactive:
  * first step asking user to provide a tag, with autocomplete from the tags from `~/.tf`;
    if left blank - no error, just no tags; multiple tags are provided with `, ` separator;
  * second step is the task title; this should be more convenient for the user as task tile is
    supposed to be oneline, so he is not needed multiline support in the buffer. can not be
    left blank;
  * after second step is completed the task should be created in the existing way.

The new source code management approach:

* if the task is being performed by the agent with `/tf` command, the agent should analyze
  the scope and `projects directory`; it should decide if the task requires only 1 project
  source code or more.
  * if the task requires only 1 project source code, it either find the source code in the
    `project directory` or asking user to provide the git clone link and clones the project
    into the `projects directory`; after that it modifies code inside the project folder.
  * if the task requires several projects then inside `projects directory` we ensure the
    existence of `.tf-worktrees` folder; after that the agent creates folder which summarizes
    task title and clones inside this folder the required projects for code modifications.
  * after the task is done the agent as usual explicitly asks to modify or create
    `.tf-summary` file inside the worktree folder and puts the corresponding task inside;
    inside `.tf-cut` there should be disclaimer that the file is only a ref to the `~/.tf`
    file with the corresponding refs for the current worktree task. the following content of
    the `.tf-cut` file should mirror `.tf` file with all the corresponding tasks to the
    worktree.
  * the source of truth for future runs for the agents should always be the `~/.tf`, the
    worktree's `.tf-cut` should serve just as a summary for the user. all the relevant and
    up to date information should be store in `~/.tf`

<details><summary>C · C · A</summary>

C: Lets change approach from user-wide to just multi-project. Lets interpete the above
   requirement as speaking not about `~/.tf` but about `<projects directory>/.tf`. The
   `~/.tf` in this case is just a subcase which is possible if user picks the
   `projects directory` to be $HOME.

   The multi-project approach will allow to have multiple `/.tf` for sets of projects.

   The `/tf` command should be aware where the current root `.tf` folder is, to be able to
   process tasks.

   When user runs `install.sh` he should be asked to edit or confirm the `projects directory`
   by default it is the `pwd` of the `install.sh` script. The `project directory` is the root
   directory for the current `.tf`.

C: Looks like we need to extract project name from the tags to separate header property. Let
   it be signified as `/ :`.

   Empty or absent `/ :` is interpeted as `projects directory` path.

   This will allow for jobs to have a `pwd` for their runs. So jobs
   should be ran from `/ :`. The value of `/ :` is the relative path from the root `.tf`.

   When creating new tasks wiht `C-c C-t` we now have 3 steps:

   1. title
   2. project path (with autocomplete)
   3. tags with autocomplete

   The new param shouls be accounted for in emacs styles, indentations and ts grammar as well.

A: Split into 7 tasks, in dependency order, all tagged `e1794820364`:

   1. `/ :` header property in `base.md` and the grammar
   2. `/ :` in the Emacs mode
   3. `C-c C-t` creates a task in 3 steps
   4. `install.sh` and `update.sh` for a projects-directory root
   5. root `.tf` discovery in the agent flow, jobs run from `/ :`
   6. `tf migrate <dir>` merges nested `.tf` folders and deletes them
   7. multi-project source management with `.tf-worktrees` and `summary.tfmd`

   Decisions: `/ :` goes right after `. ` (order `.`, `/`, `!`, `;`, `:`); the worktree file is
   `summary.tfmd` (was `.tf-cut` / `.tf-summary`); migrated old `.tf` folders are deleted.
   Chosen: write the split.

</details>

## [done] `/tf` does not start a job in plan mode
`1794581802` `skill` `jobs`\
`<1794578833`

Every call to `/tf` especially in clean session should enable plan mode. Independently
from task type

<details><summary>A</summary>

A: Done: every execution plan is now made in plan mode, auto mode included.

   Root cause: rule 3 of `base.md` only said "Plan in plan mode when your agent has one", which
   the agent treated as optional in auto mode.

   * rule 3 is mandatory: steps 3, 4 and 6 of `tf` and the plan of `tf <n>`, in any permission
     mode, entered before investigating, left only on the owner's approval, never replaced by
     a plan in chat
   * those steps carry a "(plan mode, rule 3)" pointer; `SKILL.md` has a line about it
   * copies in `.tf/skill`, `.claude/skills/tf` and `.agents/skills/tf` synced

   Chosen: close, commit and push, in 108d47c.

   Deploy: run `.tf/update.sh` in installed projects to get the new rule.

</details>

## [done] highlight a task body by its block type
`1794581362` `emacs`

The highlight for `A :` and `C :` should only highlight from the beginigs of line up to
the `:` sign.

Add new light pasterl green highlight for `J :` type

<details><summary>A</summary>

A: Done: the `C :`, `A :` and `J :` highlight covers only the label, from the line start to
   the `:`, and `J :` has a new pastel green face.

   * `tf-ts-job-face`: light `#e0f5e0`, dark `#223a26`
   * continuation lines and the text after the `:` are not painted; the padding to column 100
     (`tf-ts-mode--pad-fields`) is gone
   * the header comment, the README and the field-background test are updated; 69 ert tests
     pass

   Chosen: close, commit and push.

   Deploy: `M-x package-vc-upgrade` for `tf-ts-mode`, then reopen the `.tfmd` buffer.

</details>

## [done] `/tf -t` and `-j` take an id or a description
`1794580486` `skill`\
`<1794579957`

This way we can specify the exact task or job to be taken by `tf` and make the
identification less formal by allowing a natural language identification.

<details><summary>A</summary>

A: Done: `tf` takes the flags `-t <ref>` and `-j <ref>`, rule 5 of `base.md`.

   `<ref>` is an id or natural-language words, matched against titles and descriptions; one
   match is named in the plan, several or none make the agent ask. `-t` works that open
   `# todo` item instead of the first; `-j` runs that job from `# jobs` (step 6 of `tf`). Both
   refuse to combine with `tf <n>`. README and `SKILL.md` updated, copies synced. Chosen:
   close, commit and push.

   Deploy: run `.tf/update.sh` in installed projects to get the new flags.

</details>

## [done] rethink `-h` parameter approach
`1794579957` `skill`

On everyt `/tf` call agent should load all the `tasks.tfmd` file into context. It is
needed for the agent to be aware about all the tasks in the project, to effectively
perform on current task.

`-h` should be used to limit the agent and not to load all context, but only last `<n>`
tasks.

<details><summary>A</summary>

A: Done: `-h` is dropped, as the owner decided, instead of limiting the context.

   Rule 1 of `base.md` now says every command loads the whole `tasks.tfmd` into context; rule
   5 (history flag) became the `-t`/`-j` rule, and `[-h <n>]` is gone from the `tf` and
   `tf <n>` headings, `SKILL.md` and the README. Copies synced. Chosen: close, commit and
   push.

   Deploy: run `.tf/update.sh` in installed projects.

</details>

## [done] new task type: job `; j`
`1794578833` `jobs` `format`

Introduce new task type: Job, with identificator `; j`.

What it does:

* automates some tasks which can be called multiple times in the future;
* makes the job logic explicit either expressed in plain words as agentic instructions
  or explicit script which agent will use for the task;
* loads into agent context giving him additional tools he can advice user to use while solving
  other tasks;

Can be created explicitly as a task of corresponding type. In this case it may not have the
explicit instructions from the very begining. These instructions can appear as agentic follow
ups.

Job task is handled with `/tf` command as any other task. When  `/tf` command sees this type
of task it understands that the agent should perform some job and that it should refine the
instructions for future use.

Create separate section `# jobs` after the `#done` section.

Job task lifecycle: everything the same as normal task, but instead of `# done` job goest to
`# jobs` section, where it stays permanently. Job can be refined in the future by adding
agentic follow ups or user comments, `A :` and `C :` correspondingly.

If any actions which is done by the agent during solving any task agent recognizes as
it can offer the user to make it a job. If user agrees agent creates job in the `#jobs`
section after refining its parameters with user.

We can use new sign jobs in `#jobs` section: `-[<n>]` where `<n>` is number of times the job
has been ran.

<details><summary>A · A · A</summary>

A: Done: new task type `j` (job) with its own section `# jobs`.

   * `base.md` has `## jobs`: the `J : ` instructions field, the lifecycle (a closed job goes
     to the top of `# jobs` as `- [1]`, never `[x]`; `[<n>]` there counts runs), `tf` reading
     `# jobs` as tools and offering to make a repeatable action a job
   * `tf` step 6 runs a job (`-j`), then offers record, commit and push options and raises
     `[<n>]`
   * grammar: `# jobs` heading, `J` field label, corpus case; 10 corpus tests pass
   * Emacs: `C-c C-v` moves a todo job to `# jobs` as `[1]` and refuses a job in `# jobs`;
     `J` is indented like the other fields; 69 ert tests pass

   Chosen: close, commit and push.

   Deploy: run `.tf/update.sh` in installed projects; `M-x package-vc-upgrade` for
   `tf-ts-mode` and reopen the `.tfmd` buffer; rebuild the grammar library with
   `tree-sitter build -o ~/.emacs.d/tree-sitter/libtree-sitter-tfmd.dylib`.

A: Follow-up: a job can take parameters, listed in its `J : `.

   The list is a paragraph `Parameters:` with one bullet per parameter, `` `name`: meaning,
   default: <value> `` or `no default`, and the steps refer to the names. `tf -j <job> <values
   in words>` fills them; the agent asks explicitly for the missing ones (step 6 of `tf`).

A: Follow-up: `C-c C-j` in Emacs adds a `J : ` field from a template with `Parameters:` and
   `Steps:` lists, or goes to the existing one. README keys table updated.

</details>

## [done] highlight the bug type with a pastel background
`1794561251` `emacs`

<details><summary>A</summary>

A: Done: `tf-ts-bug-face` is a pastel red background on the `b` of a `; b` line.

   Light `#ffd9d9`, dark `#4a2323`; the red font and bold are gone. Test renamed to
   `tf-ts-mode-test-bug-type-is-highlighted`; 65 ert tests pass. Committed and pushed in
   c022c9d.

   Deploy: `M-x package-vc-upgrade` for `tf-ts-mode`, then reopen the `.tfmd` buffer.

</details>

## [done] follow-ups include the deployment and notes
`1794560898` `skill`

<details><summary>A · A</summary>

A: Done: rule 6 of `base.md` says a follow-up or closing summary may end with a separate
   `Deploy: ...` and/or `Note: ...` paragraph, only when needed.

   The paragraph is left out when the steps are obvious. A `Deploy:` line was added to the
   rule's example. Copies synced. Committed and pushed in c022c9d.

   Deploy: run `.tf/update.sh` in installed projects to get the new rule.

A: Follow-up: "deploy" is meant broadly, not just a release to prod or test.

   It covers whatever makes the change take effect and be visible and working for the end
   user: build and release, restart a service or editor, upgrade or reload a package, run
   `update.sh` or a migration, rebuild a library, clear a cache. Rule 6 now says so.

</details>

## [done] ask before the agent edits `tasks.tfmd`
`1794560723` `skill`

We need this to provide the promised opportunity to be able to plan agents next moves
while he is working on the task. Because now there is high possibility of conflicting
changes as agent may edit the `tasks.tfmd` while u writing "next moves" in it.

<details><summary>A · A · A · A · A</summary>

A: Done: step 5 of `tf` in `base.md` now makes the agent ask before it edits `tasks.tfmd`.

   After the work is finished and verified, the agent reports in chat and asks which to do:

   1. close the task;
   2. close and commit;
   3. close, commit and push.

   Only then it edits the file and commits or pushes as chosen. The `A : ` summary records the
   choice; later follow-ups keep the last choice unless the owner says otherwise. README `tf`
   row updated. Copies synced. Chosen: close, commit and push, in c022c9d.

   Deploy: run `.tf/update.sh` in installed projects to get the new rule.

A: Follow-up: the three options came from the owner's answer while planning; the log note
   of the chosen option is part of the `A : ` summary.

A: Follow-up: every edit of `tasks.tfmd` by the agent now needs the owner's explicit
   approval, not only the closing of a task.

   Rule 2 of `base.md` says: say what you are about to write and wait for the answer; an
   approved plan is not that approval. The option chosen in step 5 of `tf` covers the
   follow-ups of that task's session. Step 2 (questions) now asks before recording the answer,
   and step 4 (epic split) needs the approval to write after the plan is approved. Copies
   synced. Committed and pushed in e4d7399, as chosen in step 5.

   Deploy: run `.tf/update.sh` in installed projects to get the new rule.

A: Follow-up: the agent offers the close options as a numbered list, so the owner answers
   with a number.

   Step 5 of `tf` in `base.md` now says "offer the numbered options" instead of asking the
   owner to type the wording; a number or the option's words is accepted. Copies synced.
   Committed and pushed in 04f4496, reflowed in 453c29e, as chosen in step 5.

A: Follow-up: an epic split asks with its own numbered options, "close" replaced by
   "write the split".

   Step 4 of `tf` in `base.md`: after the owner approves the split plan, the agent offers

   1. write the split, 2. write the split and commit, 3. write the split, commit and push,

   and writes `tasks.tfmd` only after the answer. Copies synced. Committed and pushed in
   47132ee, as chosen in step 5.

   Deploy: run `.tf/update.sh` in installed projects to get the new rule.

</details>

## [done] background highlight `C :` and `A :` sections
`1794560427` `emacs`

Do background highlight in emacs with pastel yellow and pastel blue `C :` and `A :`
correspondingly.

<details><summary>A · A</summary>

A: Done: `C :` fields get a pastel yellow background and `A :` fields a pastel blue one.

   * faces `tf-ts-comment-face` and `tf-ts-agent-face`, light and dark values
   * painted by `tf-ts-mode--fontify-fields` from the label's line to the field's last
     non-blank line, `D :` untouched
   * short rows padded to column 100 by overlays in `tf-ts-mode--update-folds`
   * fenced blocks and inline code keep their grey

   README updated; 65 ert tests pass (one added, two adjusted for the new faces). Not
   committed.

A: Follow-up: committed and pushed to `main` in 014cd4c.

   To pick it up in Emacs: `M-x package-vc-upgrade` for `tf-ts-mode`, then restart or reopen
   the `.tfmd` buffer.

</details>

## [done] epic subtasks have real ids
`1794219793` `epic`

Right now when epic is splitted into subtask each subtask gets id as increment of parent
id. This is not correct and should be fixed so epic subtask get it't true id which equals
to current timestamp.

<details><summary>A · A · A</summary>

A: Done: step 4 of `tf` in `base.md` now says each new task gets its own id.

   Root cause: the spec only said how to make the epic's id, so the agent derived the
   subtasks' ids from it. The new bullet: the id is the current unix time in seconds
   (`date +%s`) at creation, never the epic's id plus a number; if taken, the next free
   second. Copies in `.tf/skill`, `.claude/skills/tf` and `.agents/skills/tf` synced. The
   Emacs split already used the current time. Not committed.

A: Follow-up: dropped the "never the epic's id plus a number" clause from the new bullet.

   The rule "current unix time at creation" already excludes it. Copies synced.

A: Follow-up: step 4 of `tf` now points to `## task header` for ids instead of repeating
   the rule.

   Both the epic's own id and each new task's id are "created as `## task header` says"; the
   separate id bullet is gone. Copies synced.

</details>

## [done] agents follow ups improvements
`1794219111` `skill`

Agent should create follow ups to be readable by humans. Meaning it could split the follow
up in paragrpahs, use single tick wrapper blocks and tripple ticks wrapper blocks along
with lists and enumerations to make the follow up easier to read by human.

<details><summary>A</summary>

A: Done: rule 6 of `base.md` now says how to write a follow-up for a human.

   * first line is the outcome in one sentence, details in short paragraphs
   * names, paths and commands in single backticks, multi-line code in a fenced block
   * several changes or steps as a list or an enumeration

   A fenced example is in the rule. Copies in `.tf/skill`, `.claude/skills/tf` and
   `.agents/skills/tf` synced; README updated. Not committed.

</details>

## [done] session per task approach improvements
`1794219004` `skill`

Take into consideration that the last task could be epic split and we should not impose
session per task approach restriction on it in this case, meaning user can consequently
make the next `/tf` call for epic or splitted tasks.

<details><summary>A</summary>

A: Done: rule 7 of `base.md` has an exception to one `tf` per session.

   If the session's last `tf` split an epic or worked a task tagged `e<id>`, a new `tf` is
   allowed when it picks that epic or another task of it. Any other item is still declined
   with the warning. Copies synced; README row updated. Not committed.

</details>

## [done] enhance agentic workflow
`1794215641` `skill`

Session per task:

* `-h <n>` history param for `/tf` command, where `n` is number of tasks in `# done` to put
  into context
* follow ups in the same session puts results as `A :` to the current task of the session
* rename agent session to the summarized title of the session's task

<details><summary>A</summary>

A: Done: `base.md` (`skill/` and `.tf/skill/`, copies in `.claude/skills/tf` and
   `.agents/skills/tf` synced): `tf [-h <n>]` and `tf <n> [-h <k>]` read the n newest
   `# done` items as context (rule 5); later messages in the session are follow-ups, appended
   as `A : Follow-up: ...` on the session's task (rule 6); a second `tf` in the same session
   is declined with a warning and a request to start a fresh session (rule 7). `SKILL.md` and
   README updated. Session rename skipped by decision (agent can't run `/rename`). Not
   committed.

</details>

## [done] copy the skill folders instead of symlinks
`1794212954` `install`

<details><summary>A · A</summary>

A: Done: `install.sh` and `update.sh` now remove `.claude/skills/tf` and `.agents/skills/tf`
   (an old symlink included) and `cp -R .tf/skill` into them; `update.sh` refreshes the
   copies after updating `.tf/skill`. README updated. Checked in a scratch repo with pre-made
   symlinks: both became real folders identical to `.tf/skill`. Committed in 18f31de.

A: Follow-up: `update.sh` prints a status line per destination (`created`, `updated`,
   `unchanged`, `symlink replaced by a copy`) and skips the copy when it is unchanged.
   Committed in 3352895.

</details>

## [done] agent comments and follow-ups are `A :`
`1793372522` `format`

Right now agents uses plain `C :` body prop for leaving comments and follow ups. It should
use `A :` instead

<details><summary>A</summary>

A: Done: `A : ` is the agent's field. base.md (`skill/` and `.tf/skill/`, kept identical):
   task body explains `D`/`C`/`A`, `tf` steps 1-5 write `A : `, `tf migrate` keeps `C : `.
   Grammar `field_label` takes `A`; corpus case added; emacs indent and header-end regexps
   take `A`, ert test added; README updated; dylib rebuilt. `.tf/skill/base.md` had been
   overwritten by `update.sh` with the stale `skill/base.md`: restored and synced. 9 corpus
   and 64 ert tests pass. Not committed.

</details>

## [done] `C-c v` for epic
`1793363948` `emacs` `epic`\
`<1793363846`

`C-c v` for epic should have additional checks. The goal is to minimize the state loss
on accidental `C-c v` over epic in # todo.

Allowed states:

* Epic in todo, all subtasks in todo
* Epic in todo, some subtasks in todo, some in done
* Epic in backlog, all subtasks in backlog
* Epic in done, all subtasks in done

Allowed states dictate the following rules for `C-c v` over the epic task:

* Epic in done: move epic and all subtasks
* Epic in backlog: move epic and all subtasks
* Epic in todo:
  * Some subtasks in todo, some in done: do nothing
  * All subtasks in done, move epic

<details><summary>C</summary>

C: Done: `C-c C-v` on an epic moves it with its subtasks (tagged `e<id>`): backlog -> todo,
   todo -> done when all are in todo, done -> cancelled, cancelled -> backlog; with some open
   and some done it refuses, with none open the epic alone goes to done. A moved subtask
   updates the epic's `[<n>]`; the last one doesn't close the epic. Not committed.

</details>

## [done] split epic with emacs interactive func
`1793363846` `epic` `emacs`

Add a manual way to split epic.

Before, we need to remove mapping from `C-c C-s` and `C-c C-a` for separators, as we will
use `C-c C-s` for splitting epic, and separator actions have additional keybindings.

When user presses `C-c C-s`  he is asked for titles of subtasks. After user types first
subtitle he presses enter and is asked for the second subttitle, and so on. if user leaves
empty the subttitle and presses enter, we assume that we collected all subtitles and we
subtasks for the epic in the same section where the epic task is located, below the epic
task, with corresponding props.

The agent should use this function under the hood.

<details><summary>C</summary>

C: Done: reshaped with the owner. A split epic is `- [<n>]`, <n> = open subtasks (todo +
   backlog); grammar `state_split` takes digits (corpus updated, dylib rebuilt). `C-c C-s` is
   `tf-ts-mode-split-epic`: asks titles until an empty one, turns any open task into an epic
   (`; e`, id created if missing), subtasks below it tagged `e<id>` plus the epic's tags;
   separators stay on `C-c SPC` / `C-c S-SPC`. base.md: `[<n>]` state, `tf` asks before
   working an epic's first todo task, `[0]` is closed only on the owner's say, the agent
   splits only unsplit `; e` tasks. README updated. 8 corpus and 63 ert tests pass.
   Not committed.

</details>

## [done] the bug type is a red letter `b`
`1793356148` `emacs`

<details><summary>C</summary>

C: Done: `tf-ts-bug-face` (error colour, bold) on the `b` of a `; b` line; the `;` marker and
   the other types keep their look. ert test added; 47 tests pass. Not committed.

</details>

## [done] a background color for the whole quote block
`1793355894` `emacs`

Right now highlight spreads only on text and stops after 100th column.

Highlight should spread on the whole area between and including tripple quotes lines from
left side of screen to the right side of screen.

<details><summary>C</summary>

C: Done: `tf-ts-code-face` is `:extend`ed and a font-lock function paints each fenced block
   from the start of the opening fence's line through the newline after the closing fence
   (indent, blank lines, line ends). The past-100 overflow face is skipped inside blocks, so
   the band is not broken. ert test added; 47 tests pass. Not committed.

</details>

## [done] fix tree-sitter err
`1793355115` `emacs`

got error:

```
    Warning (treesit-font-lock-rules-mismatch): Emacs cannot compile every font-lock rules because a mismatch between the grammar and the rules.  This is most likely due to a mismatch between the font-lock rules defined by the major mode and the tree-sitter grammar.

    This error can be fixed by either downgrading the grammar (tree-sitter-tfmd) on your system, or upgrading the major mode package.  The following are the temporarily disabled features:

    - `title' for tfmd,
    - `state' for tfmd.
```

<details><summary>C</summary>

C: Root cause: the installed `~/.emacs.d/tree-sitter/libtree-sitter-tfmd.dylib` was built
   before `state_split` was added to the grammar, so the `state` and `title` rules that use
   it failed to compile. Rebuilt it with `tree-sitter build -o`; no repo change. No warning
   on loading `tasks.tfmd`, 45 ert tests pass.

</details>

## [done] hide any text after 100th column
`1793353280` `emacs`

Usefull for hiding tripple quote block text, which will be used for raw abstracts, which
can exeed the 100 column limit.

When cursor is on the tripple quote block - show the full content.

Tripple block quotes block should be forbidden in task title

<details><summary>C</summary>

C: Done: in fenced blocks the text past column 100 is hidden behind an ellipsis overlay
   (`tf-ts-fold`), refreshed when Emacs is idle after a command; the block at point is shown
   whole. `tf-ts-mode-hide-overflow` turns it off. Triple backticks in a title (or wrapped
   title line) get the warning face; base.md title rule updated. ert tests added; 49 pass.
   Not committed.

</details>

## [rip] ~~ref body property for storing bulk data~~
`1793352903` `format` `emacs`

Add ref body prop: `R :` for storing bulk data references: links, logs, task definitions
from other systems and other data which is better to reference in separte block
than keep inline or inside tripplec quotes in the task `D :` or `C :`

Add new kbd `C-c r` for creating new ref.

Ref is forbidden in task title.

In task body `D :` or `C :` every ref should be marked as `R<index>` for example:

```
    D : error from logs: `R1`

    R : big big error text multuple times big big error text multuple times big big error textsdf sdklfj sdlkjf lksdj
```

if cursor is on `R<index>` pressing `M-.` (standard go to def in xref emacs) should send
curso to ref line. Pressing `M-,` return to location before pressing `M-.`.

When cursor in on the ref, show full line without hiding after 100th column.

Same highlight as for tripple quotes block.

## [done] remove # tags and # commands from `tasks.tfmd`
`1793289049` `format`

We do not need these sections as they are no use:

* tags do not need description and the list can be get from the tasks itself
* commands. we need to think about separate file to list custom commands. skip for now

<details><summary>C</summary>

C: Done: `# tags` and `# commands` removed from `.tf/tasks.tfmd` and the template
   `tasks.tfmd`; base.md, AGENTS.md, SKILL.md and README now describe three sections,
   free-form tags (no registration) and built-in commands only (an unknown `tf <name>` lists
   the built-ins). Grammar loses `text_section` and entries (`src/` regenerated, highlights
   and corpus trimmed); the emacs mode drops the column-0 fence case and its tests moved to
   task bodies. 7 corpus and 44 ert tests pass; `.tf/tasks.tfmd` parses with 0 errors. Not
   committed.

</details>

## [rip] ~~extensibility and customization~~
`1796929836` `skill`

We need to allow user to create his own commands and extend the functionality of the tf

* a separate file for custom commands
* Implement custom plugins - for example transform tasks to folders, or code-first-plugin
  wich searchs for todos and creates tasks for them, binding task to location in the code.
  This plugins can we different executables which are triggerd by custom commands and
  store its state in their dedicated folders inside .tf. In tf.md they can only create
  custom commands and tags

## [done] divide tags and task type
`1796929837` `format`

We need to separate task tags from tasks type

Lets add new prop `;` for enumerating task types (`q (question), b (bug), e (epic)`)

```
    - [ ] some task title
        . 1792321201
        ! 100
        ; q
        : cli task_id
```

<details><summary>C · C · C</summary>

C: We need to have handle the task type token in treesitter grammar and emacs.
   Check for integration with task tag autosnap.

C: Add type `t` (task), the default for `;`. A new task creates only the title line
   `- [ ]` and the `.` id; the other props are implied to have default values: `!` is 50,
   `;` is `t`, `:` is no tags. When sorting by priority (if we get it), an absent `!` means
   50.

C: Done: base.md has `## task type` (`t` default, `q`, `b`, `e`); the tags `?`, `b`, `epic`
   are gone, `tf` steps 2-4 and `tf migrate` use the types; absent `!` is 50, absent `;` is
   `t`, absent `:` is no tags. Grammar and emacs already handled `;`; `C-c C-t` now writes
   only the id (tests updated). Old tags in this file converted to `; ` lines. README
   updated. Not committed.

</details>

## [done] epics format and splitted tasks
`1796929838` `format`

When epic is split into tasks by agent, the original epic should stay at todo with
the following format

```
    - [-] <title>
        . <task_id>
        : epic
```

If epic had no task id it should be created automatically. Because it will be used
in the splitted tasks for linking them to epic.

The tasks which were splitted from it should get tag `e<epic task_id>` which links them to it.
When all the tasks linked to an epic are done, the epic should be marked as done.

<details><summary>C</summary>

C: Done: a split epic stays in `# todo` as `- [-] <title>` with its id and `; e`, and `tf`
   skips it; its tasks carry the tag `e<epic id>`, and closing the last one closes the epic
   (base.md `tf` steps 1, 4, 5; `## task state`). Grammar: `state_split`, corpus case;
   emacs: font-lock, `C-c C-v` refuses a `[-]` task, test added. README updated. 8 corpus
   and 45 ert tests pass. Not committed.

</details>

## [done] task id and title format
`1796929839` `format`

We may also want to introduce some task ids. So we can use cli to move tasks across
statuses. Task id can be represented as unixtimestamp, and be placed in header before
priority. The format can be the following

```
    - [ ] some task title
        . 1792321201
        ! 100
        : cli task_id
```
The task id should be able to be represented as human readable date in UTC in RFC3339 format.
After we have task id. We can add commands like:

* `tf new [--tag,t <tag>] [--priority,p <priority>] [--todo,!] <title>`
  which creates new task in backlog unless `!` flag is passed, in which case the task
  is created in todo section. The command returns task id as a result.
* `tf backlog|todo|done|cancel <task_id>` self described command

This is a good place to also fixate the title format:
one sentence, starts with lower case, can be multiline, no empty lines

<details><summary>C · C</summary>

C: We shall also add task id generation when using emacs command tf-ts-mode-new, and priority

         50. We shall also check if we have corresponding grammar to check task id and priority
         format. We also need to automatically add priority 50 to new task with this command. We
         also need to add keybinding for increase/decrease priority by 10. `C-c h/l` should be
         good. We also need to make sure that tags autosnap puts tag to the last line of header,
         skipping id and priority lines if they are present.

C: Done: base.md documents the id (unix timestamp, UTC, unique; reads as RFC3339) and the
   title format (one sentence, lowercase start, may wrap, no empty lines). Grammar: header
   lines only in the order id, priority, type, tags; a line out of place, repeated or after a
   blank line is a `stray_property` node (warning face), corpus case added. Emacs: `C-c t`
   writes an id (unix time, unique in the buffer) and `! 50`; `C-c h`/`C-c l` priority -/+10
   (0 to 100); `C-c C-i` and eldoc show the id as a date; typing `. `, `! `, `; ` or `: ` on
   a header line moves it to its place. 44 ert tests and 8 corpus tests pass. README updated.
   `tf new` and `tf backlog|todo|done|cancel` left for the cli. Not committed.

</details>

## [rip] ~~C-j is not making proper indent~~
`1796929840` `emacs`

<details><summary>C</summary>

C: Cancelled: C-j is Emacs's newline without indent when `electric-indent-mode` is on (RET
   indents); kept on purpose. The mode's indenter itself is correct.

</details>

## [done] run update.sh from emacs
`1796929841` `emacs` `install`\
`<1796929843`

Add `tf-ts-mode-update`: asks for confirmation (`yes-or-no-p`), runs `.tf/update.sh` from
the project root (the directory with `.tf/tasks.tfmd`) asynchronously with its output in a
buffer, then offers to revert the open `.tfmd` buffers. Errors out if `.tf/update.sh` is
missing. Test the declined and not-found paths only.

<details><summary>C</summary>

C: Done: `tf-ts-mode-update` on `C-c C-u` asks for confirmation, runs `.tf/update.sh` from
   the project root asynchronously with its output in `*tf update*`, then reverts the
   unmodified `.tfmd` buffers. Tests cover the declined, missing-script and confirmed paths.

</details>

## [done] advance task stage in emacs
`1796929842` `emacs`\
`<1796929843`

Add `tf-ts-mode-advance-task` on `C-c C-v`: moves the task at point one stage forward in
the loop backlog -> todo -> done -> cancelled -> backlog, with no prompt.

* find the section (`# todo`, `# backlog`, `# done`) and the state (open, `[x]`, cancelled)
  of the task at point;
* cut the task and the separator it leaves behind, rewrite the header (`[ ]` for todo and
  backlog, `[x]` for done, `~~[ ] title~~` for cancelled, which stays in `# done`) and
  insert it at the top of the target section with a separator below it; point stays on
  the task;
* edge cases: empty target section, last task of a section, one undo step for a move;
* ERT tests for the 4 transitions, an empty target, separators, and the full loop
  returning the original text;
* document the key in the header of `tf-ts-mode.el` and in the README.

<details><summary>C</summary>

C: Done: `tf-ts-mode-advance-task` on `C-c C-v` moves the task at point one stage on in the
   loop, to the top of the next section, rewriting the header (`~~[ ] ~~` for cancelled, kept
   in `# done`). One undo reverts a move. ERT tests cover the transitions, the empty target
   section and the full loop; the keys are in the file header and the README.

</details>

## [done] emacs mode
`1796929843` `emacs`

We need to create emacs-mode package for easier integration with emacs.
For now we can use the `markdown-mode` with corresponding config for `tf.md` files.

* keybindigs
  * run update.sh with confirmation
  * navigation: jump to next/prev task
  * control: create new task (inserts delimiter and `- [ ]`, putting cursor to correct
    location for title)
  * control: move tags under cursor changing thei status:
    backlog->todo, todo->backlog, todo->done, todo->cancelled. Doing housekeeping
    along the way (marking tasks, removing/adding delimiters).
  * control: add description (check that description does not exist, if it does - add new
    paragraph to description instead)
  * control: add comment
* set word wrap at 100
* try to implement proper indenration
* show vertical ruler at 100
* set indentation with whitespaces

<details><summary>C</summary>

C: Split into `advance task stage in emacs` and `run update.sh from emacs`, both in `# todo`.
   The other items (navigation, new task, description, comment, wrap at 100, ruler,
   indentation, spaces) were already built.

</details>

## [done] a ts grammar, indentation and keys for emacs
`1796929844` `emacs`\
`<1796929846`

We need to implement `grammar.js` and other files in the `tree-sitter-tfmd` dir,
which I inited as starting point. What should be parsed:

Indentation:

* only spaces
* 2 spaces per indent level
* when indenting in the indented paragraph, the line break indents the same level as paragraph
  text starts (check indentation in lists, in multiline task titles, in any typed block)

Task header:

* `- [ ] <title>`, `- [x] <title>`, `- [ ] ~~title~~`:

(state open, state closed, state cancelled, title can be multiline)
  *

* `.`, `!`, `;`, `:`: (id, priority, task type (check in the backlog for reference), tags)

Task body

* `D :`, `C :` should have correct spacing and indent
* numbered and unnumbered lists with indentation and text paragraph indenation

Keybindings should be limited. We will add more when the tf cli will be ready (backlog)

<details><summary>C</summary>

C: `tree-sitter-tfmd/`: `grammar.js` (line based, no extras; sections, tasks, states incl.
   `- ~~[ ] t~~`, wrapped titles, `. ! ; :` property lines, `D :`/`C :` fields, nested lists,
   fenced blocks, `# tags`/`# commands` entries; any tab, 1- or 3-space indent or
   whitespace-only line becomes one `invalid` node so the rest of the file keeps parsing),
   `queries/highlights.scm`, corpus `test/corpus/sections.txt` (delimiters carry the `:sep`
   suffix because the task separator is a dash line), generated `src/`. Real `.tf/tf.md`
   parses with 0 ERROR nodes (tabs and odd indents show as `invalid`), the tab-expanded copy
   with none. `emacs/tf-ts-mode.el` (Emacs 29+, `.tfmd` only, else `M-x tf-ts-mode`):
   font-lock, spaces-only indentation by tree context (RET aligns to the paragraph's text:
   title 6/8, field 6, list item text, nested lists, opaque fenced blocks), auto-fill at 100,
   101st column, trailing spaces and tabs highlighted, keys `C-c C-n`/`C-p` next/prev task,
   `C-t` new task, `C-d` D field (new paragraph if D exists), `C-m` C field, `C-s`/`C-a`
   separator below/above. `emacs/tf-ts-mode-test.el`: 17 ert tests pass; 6 corpus tests
   pass. Build the library with `tree-sitter build -o DIR/libtree-sitter-tfmd.dylib` first.
   `whitespace-mode` is not used (it is a no-op in batch); `package.json` still has the
   Node binding leftovers. Not committed.

</details>

## [done] consider an own format, `tf.md` -> `tasks.tfmd`
`1796929845` `format`

`.tfmd` expresses the main name and markdown association as the grammar is simmilar
to markdown, but is not supposed to be rendered outside a text highlighting and
indentation help

<details><summary>C</summary>

C: Decided to use custome tree-sitter grammar to support `.tfmd` extension

</details>

## [done] how does treesitter help to color the tokens
`1796929846` `emacs`

Can we implement our own treesitter grammar to add color-mode and indendation styles?
How smartindent integrated with treesitter?

<details><summary>C</summary>

C: Yes. Write `grammar.js` (sections, task headers, separators, fields) and generate the
   parser; colors come from a `highlights.scm` query, indentation from `indents.scm`
   (Neovim) or `treesit-simple-indent-rules` (Emacs 29+, where highlighting is
   `treesit-font-lock-rules` in elisp). Vim's `smartindent` is a legacy C-like heuristic and
   is not tied to treesitter: Neovim uses `indentexpr` from nvim-treesitter, Emacs uses
   `treesit-indent`. Field continuations aligned at fixed columns may need column rules or
   an external scanner. Cheaper start: reuse the markdown grammar with extra queries.

</details>

## [done] install does not add .tf to .gitignore
`1796929847` `install` `docs`

<details><summary>C</summary>

C: install.sh no longer writes `.gitignore` (dropped `.tf/`, `.claude/skills/tf`,
   `.agents/skills/tf`), so the task list, skill and links are shared through the repo;
   existing lines in installed repos stay. README: the install list loses the gitignore
   bullet and gets a note on how to keep the list private; "Why" drops the gitignore
   remark. Dry-run install in a scratch repo: no `.gitignore`, links and CLAUDE.md/AGENTS.md
   lines in place. Not committed.

</details>

## [done] update README.md
`1796929848` `docs`

We need to add some explicit examples, describe ideology more clearly
and why someone needs it.
Be short and clear. Ideology is code-first, llm control, human-first etc...

<details><summary>C</summary>

C: README: the feature bullets became `## Why` (code-first, you control the llm,
   human-first with the git log of `tf.md` as task history, minimal setup); new
   `## Example` with a task before and after `tf` in the current header format; the `tf`
   row in Use mentions questions for epics. Not committed.

</details>

## [done] document rendered-view conventions in base.md
`1796929849` `format`

A short `## markdown` section: the raw view comes first; hard wraps join into
paragraphs; real breaks are blank lines or list items; no tables, HTML, trailing-space
or `\` breaks; separators need blank lines (otherwise you get a heading); header lines
render inline after the title.

<details><summary>C</summary>

C: New `## markdown` section in base.md after `## tags`: raw view first, no raw-side tricks;
   hard wraps join, real breaks are blank lines or list items (no double-space, `\` or
   HTML breaks); no tables or HTML; separators need blank lines; header lines render inline;
   angle brackets in backticks (moved from `## format`), templates in fences; a `#` at line
   start is a heading; a blank-line paragraph inside a field renders as code, or after a
   bullet list as part of its last item. Checked with markdown-it. Not committed.

</details>

## [done] lists inside fields render as nested lists
`1796929850` `format`

Lists at the field's text column (6 spaces) render as a code block. Put list markers 2
spaces deeper than the field (column 4), wrapping under their own text; reflow
base.md's command steps and the items in this file. Check with a renderer.

<details><summary>C</summary>

C: base.md `## task body`: lists in a field start after a blank line, marker at column 4,
   wrapped lines under the item's text, nested markers under the parent's text; fenced
   example added. Steps of `tf`, `tf <n>`, `tf migrate` moved to column 4. In this file every
   list moved to that layout, tabs (read as 4) became spaces: the 3 backlog epics, the
   markdown epic, 2 older done items, "update README.md"; `# commands` in the extensibility
   epic got backticks (at line start it rendered as a heading). Checked with markdown-it.
   Not committed.

</details>

## [done] placeholders render in Markdown
`1796929851` `format`

Bare `<var>` is parsed as HTML and disappears in rendered view. Put base.md's templates
and the tf.md template's `# commands` example in code fences, put prose placeholders in
backticks, and add a format rule that angle brackets in titles and text go in backticks.

<details><summary>C</summary>

C: base.md: new format rule (angle brackets in titles and text go in backticks, templates
   in code fences); task header, state, body and command entry templates fenced; command
   entry headers are the command in backticks (`` - `tf <n>` ``), including the built-ins;
   `## commands` text says so. tf.md template's `# commands` example the same. In this file,
   bare `<...>` in two `# done` titles and the markdown epic's text got backticks. Checked
   with markdown-it. Not committed.

</details>

## [done] header lines: `! <priority>` and `: <tags>`
`1796929852` `format`

Header becomes the title, then an optional `! <0-100>` line (default 50, higher is more
urgent; it doesn't change pick order) and an optional `: tag1, tag2` line, both indented
4 spaces. Built-in tags go back to plain `?`, `b`, `epic` (replaces the `:tag` format).
Update base.md (task header, tags list, `tf` and `tf migrate` references, `# tags` entry
form), the tf.md template and the tag lines in this file. Example:

- [ ] fix login redirect
    ! 100
    : auth, user-flow

<details><summary>C</summary>

C: Header is the title, then optional `! <0-100>` (default 50, higher is more urgent, no
   effect on pick order) and `: tag1, tag2`, both at 4 spaces. base.md: task header,
   built-in tags back to `?`, `b`, `epic`, `tf` steps, `tf migrate` (priority scaled to
   0-100, own tags as `- <tag> <meaning>`); tf.md template `# tags` line; this file's tag
   lines and `# tags` entry converted. Not committed.

</details>

## [done] better integration with markdown features
`1796929853` `format`

Consider the following:

* summarize current usage and think what can be improved for better rendered view
* we are code-first so unrendered view is our priority:
  * we do not use table or impose stricter rules to make them readable in code view
  * we use explicit delimiter '-'x32 to this end
  * what other limitation can arise from the code-first approach?

Known problems:

* the placeholder format we use `<var>` generates problems in rendered view, for example:
  `<n>` in the description of `tf <n>` command is not shown in rendered view.
* to make a newline the markdown needs double space, we do not want to do it
  as a code-first approach ideology

<details><summary>C</summary>

C: Split (tag `:md`) after questions in plan mode. Checked with markdown-it: bare `<var>`
   disappears as HTML; lists at the field's 6-space column render as a code block (4 spaces
   works); a separator right after a text line becomes a heading; header lines run onto
   the title's line. Code-first limits: no tables, HTML, trailing-space or `\` breaks;
   real breaks are blank lines or list items. New tasks: header lines `! <priority>` and
   `: <tags>`; placeholders render in Markdown; lists inside fields render as nested lists;
   document rendered-view conventions in base.md. base.md `tf` step 4 now asks questions
   in plan mode and says where split tasks go.

</details>

## [done] change tags format from `<tag>` to `:<tag>`
`1796929854` `format`

Multiple tags version: `:tag1 :tag2 :tag3`

<details><summary>C</summary>

C: Tags line is now `:tag1 :tag2` (each tag starts with `:`, separated by a space). base.md:
   task header, built-in tags `:?`, `:b`, `:epic`, `tf` steps and `tf migrate` mapping
   (own tags as `- :<tag> <meaning>`); tf.md template `# tags` line; this file's epic tags
   converted to `:epic`. Not committed.

</details>

## [done] restructure the .tf folder
`1796929855` `install`

Leave tf.md file in the root, all other goes to some dir (need to create name for it)

<details><summary>C</summary>

C: `.tf/` now holds tf.md, update.sh, VERSION and `skill/` (SKILL.md, AGENTS.md, base.md);
   the skill links point to `.tf/skill`, CLAUDE.md/AGENTS.md lines to
   `.tf/skill/AGENTS.md`; install.sh also deletes README.md from `.tf`. Same layout in
   the repo. This repo's wiring (CLAUDE.md, AGENTS.md pointer, .gitignore) untracked and
   kept in .git/info/exclude. Not committed.

</details>

## [done] add file VERSION with explicit version of the tf
`1796929856` `install`

<details><summary>C</summary>

C: `.tf/VERSION` is generated by install.sh and update.sh from the clone's git: line 1 the
   tag of the commit without `v` (untagged: nearest tag + `-dev`; no tags: empty), line 2
   the full commit hash. update.sh clones with --filter=blob:none (tags needed), replaces
   VERSION with the other files and prints `old -> new`; install.sh prints the version.
   README updated. No release tag created yet. Not committed.

</details>

## [done] user-defined commands in the section # commands
`1796929857` `skill`

User may want to create custom commands, or some plugins (in the future)
may use it as well.

* The format should be explicitly described as it is done for the # tags section.
* Make sure all existing commands like `tf`, `tf migrate`, `tf <number>`are described
  in correspondace with the format.

<details><summary>C</summary>

C: New `# commands` section in tf.md: entries `- tf <name> <args>` + `D : `. format.md
   renamed to base.md (format, built-in tags, built-in commands `tf`, `tf <n>`,
   `tf migrate <path>` in the same format). AGENTS.md "Custom commands" section (the
   description decides on approval, else plan first), SKILL.md trigger, README,
   update.sh file list updated. Not committed.

</details>

## [done] extract the # info section to format.md
`1796929858` `format` `docs`

This will easen the update process and will not litter in tf.md file

* we can now rename ## custom tags to just # tags as it will not collide with # info ## tags

<details><summary>C</summary>

C: `# info` is now `.tf/format.md`; tf.md is flat: `# todo`, `# backlog`, `# done`, `# tags`
   (`# tasks` wrapper and `## custom tags` gone). update.sh replaces format.md, AGENTS.md,
   SKILL.md and itself, never touches tf.md (no .bak). AGENTS.md, SKILL.md, README.md
   updated. Not committed.

</details>

## [done] `tf <integer>` plans several tasks
`1796929859` `skill`

<details><summary>C</summary>

C: Added `tf <n>`: AGENTS.md section "Working several items" (first n open `## todo`
   items, questions answered at once, one combined plan and one approval, then each
   item implemented and closed in order; stop if one gets blocked); SKILL.md trigger;
   README Use table row. Not committed.

</details>

## [done] `tf migrate` transforms a previous tracker
`1796929860` `skill`

If path is a we need to iterate through all files, infer the format and fill tf.md with
those tasks in the corresponding state. If it is a file - the same.

<details><summary>C · C · C</summary>

C: If user previous task tracker had no explicit todo or backlog sections, and infer also
   was not possible to identify tasks as scoped for implementation or backlog than all the
   not done tasks should get to backlog.

C: Document this command and add it to readme in install section

C: Added `tf migrate <path>`: AGENTS.md section "Migrating a tracker" (file or folder,
   format inference, mapping to todo/backlog/done, unplaceable open tasks to backlog,
   preview before writing, appended below existing items, sources untouched); SKILL.md
   trigger; README Install paragraph and Use table row. Not committed.

</details>

## [done] use `~[ ] <title>~` for cancelled tasks
`1796929861` `format`

There are no install yet, so we can freely change # info section, making sure the
corresponding readme and agents instruction sections are aware of this change.

<details><summary>C</summary>

C: States are now `[ ]` not done, `[x]` done (was `[v]`), `~~[ ] <title>~~` cancelled
   (GFM strikethrough; was `[x]`). Updated `# info` and AGENTS.md (pick only `[ ]`,
   mark done `[x]`, never cancel yourself); done items here converted to `[x]`. README
   and SKILL.md had no state markers. Not committed.

</details>

## [done] remove the command tf new
`1796929862` `skill`

Make sure the references to it are removed from other files

<details><summary>C</summary>

C: Removed `tf new` from AGENTS.md (its section), SKILL.md (description and bullet),
   README.md (Use table row; the text after it now says you add items yourself) and
   install.sh's closing message. Not committed.

</details>

## [done] user section name: # Tasks
`1796929863` `format`

We have name for the # Info - a section which is managed externaly,
but we have no name for the user section, which is managed by user.
Lets name it # Tasks

<details><summary>C</summary>

C: tf.md now has `# tasks` (owner's: `## todo`, `## backlog`, `## done`, `## custom tags`)
   above `# info`. AGENTS.md, SKILL.md, README.md and the update.sh comment use the new
   headings; update.sh logic unchanged. Not committed.

</details>

## [done] the slogans of the README.md
`1796929864` `docs`

<details><summary>C</summary>

C: Tagline now starts with "Agents control plane:"; added the line "While the agent works,
   you plan the next moves." under it. Not committed.

</details>

## [todo] convert the task files of a tree to `base.md`
`1796901681` `!job` `jobs`\
`<1796901680` `<1796901682`

The script of the migration (task 1796901680) becomes the first script job (task
1796901682): it moves to `.tf/.jobs/1796901681/job.py`, with its `requirements.txt`, so
that the next change of the format is one more run of this job and not one more script
written from nothing.

Convert the task files of a folder tree to the current format.

Parameters:

* `root`: the folder to search, default: `~/`
* `apply`: write the result, default: no (dry run)

Steps:

1. Find every `.tf/tf.md` under `root`; skip the worktrees and the copies inside packages.
2. Convert each file to the format of `base.md`.
3. Verify each result against its original: the same tasks, ids, states and field texts.
4. With `apply`, back the originals up to `~/.tf-backup-<date>-<name>/` and write.
