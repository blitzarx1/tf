# tf base

Belongs to tf: the installer replaces it. The format of `tf.md` and the built-in commands.

## format

* `tf.md` is GitHub-flavored Markdown (GFM): any markdown tool renders it. It is a flat list of
  tasks: no sections, no separators, no tables.
* A task is a `##` heading, its header lines right under it, a blank line and the body. A blank
  line stands between tasks.
* The file is wrapped strictly at 100 columns, with spaces only and no trailing whitespace. The
  heading line is exempt: a `##` heading cannot continue on the next line, so a title is one line,
  however long.
* The tasks are grouped by status, in this order: `[todo]` and `[draft]` first, in the order of the
  owner's priority (what stands first is done first, `## priority`); then `[backlog]`; then `[done]` and `[rip]`,
  newest first; then the jobs (`!job`).
* Angle brackets in titles and text go in backticks (a bare `<var>` is HTML and disappears when
  rendered); templates go in code fences.

## sessions

* A **session** (or tf session) is a session of `tf live`: the tasks an agent works together. Its id is a
  number tf gives it when it begins, and it never changes; the agent writes `-` for its own. An agent starts it with `tf session start` and ends its work with `tf session end`.
* A task may go through several sessions, one after another (groomed in one, planned in the next), and is in one
  running session at most. The tasks the approved plan writes and the open blockers join a session,
  and the ones the owner adds on the page while it is planned or groomed; no other task does.
* An **agent session** is one conversation of Claude Code, named by a UUID. A session may have several, one
  after another, and several sessions may have the same one.
* A session has a **title** and a **summary**, which tf keeps true by itself: the agent does not
  write them.
* When the owner plans the open tasks of a session or starts its saved plan on the page, a fresh agent gets a new
  session, and one that goes on in the conversation stays in the same one, as the owner chooses.
* A session whose agent **failed** keeps its tasks and its approved plan until the owner continues it (`tf session
  continue <session>`), restarts it with a fresh agent (`restart`) or ends it. An ended session may be talked in: it stays ended.
* A session and a task go through four **stages**: `groom`, `plan`, `implement`, `finalize` (the agent does what the
  owner chose in the planning as the end, reported with `tf session finalize -`). The live knows them by rule. A **step** is an item of the list `## Steps` of the
  approved plan, reported with `tf session step - <n>`.
* A **session hook** is a small agent call the live makes at a point of a session: `grooming`, `groomed`,
  `planning`, `planned` or `implemented`, and `groom` and `typing` (a new task in the window of the page) before there is one. It is one file, `.tf/hook/<name>.md`; the nearest one of a name wins,
  and `tf session hooks` lists them. The title and the summary come from the hook `title`.
* A **grooming** is the first step of a session, with no agent: the hook `groom` puts a draft or a task of the backlog in
  order when the owner asks for it on the page, or an open task again, with what they say to change, and `tf prepare` writes the result once the owner accepts it. Each task of the session is accepted, corrected or discarded by
  itself; then the session ends, and the next step of its tasks is the plan.
  A draft that is planned without it is groomed by the same hook as the first step of the session that plans it; the result is a part of that plan.

## task status

The status says how far a task is. It is the pic that starts the heading, a word in
square brackets, then a space and the title. What the task is, its type, is a property of its own
(`## task type`), which no change of the status touches:

* `[draft]` draft: an open task of the owner that is not prepared yet (`tf new` without `--agent`); the
  agent proposes its title, description, tags, links and project in the plan, from the grooming the live makes as the first step of the session, and turns it to `[todo]`
  at the approval (`tf plan commit`, `tf prepare`), which keeps the original words of the owner in an `A:` note.
  The owner may also have it groomed on the page, which does the same without a plan, or change its title and
  description there or with `tf edit`, which keeps no note: that command is the owner's, not the agent's;
* `[todo]` open; the owner may have it groomed again on the page, which keeps the words before it in an `A:` note;
* `[done]` done;
* `[rip]` rip (was cancelled); its title is also struck through, with the `~~` around the title only:
  `## [rip] ~~<title>~~`;
* `[backlog]` backlog: it waits for the owner, who may have it groomed on the page: its text is brought up to
  date, and it stays, turns to `[todo]` or to `[rip]`. The owner may edit it as a draft.

## task type

The type says what a task is. It is a chip with a leading `!` right after the id, one at most, and it
stays through every status: a bug that is done is still a bug.

* no chip: a plain task;
* `!bug` something that works wrong. It is picked and worked as a plain task, the root cause first;
* `!question` it is answered, not implemented, and closes as `[done]`;
* `!job` a job (`## jobs`): its status is `[todo]` from the moment it is created, and never another. It
  is none of the open tasks: what this document and the skills say of open tasks leaves jobs out.

`tf new` and `tf prepare` write the type (`--bug`, `-q`, and `--task` of `tf prepare` for a plain task; a job with `tf new --job` only), and `tf type task|bug|question <id>` sets
it on a task in any status. A `!bug` or a `!question` may be a `[draft]` too.

## priority

The priority says how much the owner wants a task. It is a chip with a leading `+` after the type (after
the id when there is none), one at most, in any status: `+high`, `+medium` or `+low`. No chip means that
none is set, and the task counts as a medium one. A job has none.

The order of the file stays the only order of the work: `tf 1` takes what stands first and never compares
priorities. The cli keeps the file so: `tf priority high|medium|low|none <id>...` writes the chip and moves
an open task, or one of the backlog, after the last task of its new priority; `tf new --priority <level>`
places a new one there, and one with none goes before the low ones. A task the owner moves by hand stays
where it is. The priority is the owner's: the agent sets one only when the owner says so.

## task header

Up to four lines under the heading. A chip is a value in backticks; a line holds one kind of
property, and the lines go in this order:

```
## [todo] <title>
`<id>` `!<type>` `+<priority>` `<tag>` `<tag>`\
`/<path>` `/<path>`\
`<<id>` `<<id>` `><id>` `^<id>`\
`<session>` `@<commit>` `@<commit>`
```

1. The id, then the type if it has one (`## task type`), then the priority if one is set (`## priority`), then the tags. The id is required: every task has one, in every state, from the moment it
   is written. The id is a unix timestamp in seconds (UTC), unique within the file; it is
   recognised by being all digits, so a tag may not be all digits, and it reads as an RFC3339 date
   (`1792321201` is `2026-10-18T11:00:01Z`). A job has its run counter `#<runs>` after its type,
   so a tag may not start with `#`; a job that has never run has no counter. A tag may not start
   with `!` or `+` either: those are the type and the priority.
2. The projects, each path with a leading `/`, relative to the `home folder` of the `.tf` that holds
   the task (the folder that contains that `.tf`). The path is that folder's content or below, never
   above it: no `..`, no `~`, no absolute path outside it. A project is a git repository, and its
   path is the root of that repository; a plain subfolder is not a project (see `## projects`).
3. The links: first the tasks this task is blocked by (`<`), then the tasks it blocks (`>`),
   then the tasks it came from (`^`, "caused by"); so a tag may not start with `^`.
4. The session, only on a done task (`[done]`): the id of the Claude Code session that closed it, a UUID
   (`d746a8bc-01a1-4548-94b5-e74de1e25e00`), recognised by its shape, so a tag may not look like
   one. `tf done` writes it from `CLAUDE_CODE_SESSION_ID`, nothing outside Claude; any other state
   takes it off. `tf resume <session>` opens that session. After it, on the same line, the
   commits of the work, each a short hash with a leading `@` (`@5fb9daf`), so a tag may not start
   with `@`; with no session they are the line. `tf done <id> --commit <ref>` writes them.

A line that has nothing to say is left out; the first one always exists. Every header line but the
last ends with `\`, so that a preview keeps them on separate lines. A links line that passes 100
columns continues on the next line, with no `\` between its parts. A task without a project is about
the home folder itself.

The title is one sentence that starts with a lowercase letter, with no triple backticks. It has at most 50 characters:
it is also the title of the commit. The cli refuses a longer one of an agent; what does not fit goes into the description.

## links

* `<123` is "previous": task 123 is done first, and this task is blocked by it.
* `>123` is "next": task 123 is done after, and this task blocks it.
* `^123` is "caused by": this task came from task 123. It orders nothing: see below.
* A line of links reads in the order of the work: in `123 > 345 > 857` the task 123 is done first
  and 857 last.
* The deps of a task are its upper cone: the tasks that block it, directly or through others,
  along the links of either side. It branches and rejoins, so it is a graph, not a line; `tf deps
  <id>` prints it in a valid order of the work (`tf`, rule 9).
* Every link has a direction, and one side is enough: `>345` on task 123 and `<123` on task 345 are
  the same link, and the graph is the union of both. The owner may write either side or both; the
  agent writes only `<123` on the blocked task 345 and leaves task 123 alone.
* A task lists only its direct links; the deeper ones are reached through them.
* A link may join tasks of different `tf.md`: a chip names a task of any registered `.tf`
  (`## projects`) by its id, with no other syntax. So an id is unique across all of them: the cli
  gives a new task an id that none has, and `tf sync` reports the ids two files share (of such
  tasks a command sees the one of its own file, else the one of the first file of `tf roots`). The
  chip is written in the file of the blocked task only; the cli builds one graph over all the
  files, and `tf deps` prints a task of another `.tf` with the home folder of its `.tf` after an
  `@` (`123[todo]@dev/app`).
* Nothing else ties tasks together: there are no epics and no splits.

`^123` says where a task came from, and nothing more. Task 123 is not done first because of it, no task
waits for it, `tf deps` does not follow it and it is no weight. It is written on the task that came from
123, only there, and it may name a task of another `tf.md`. Any task may have it; tf writes it for two types:

* a bug: the task whose work caused it;
* a question of a plan: the earlier task that left its case open, or, when none did, the task that was planned.
  The task the question is about has the link `<question`: the answer unblocks it. So a question stands
  between the task it came from and the one it unblocks; when both are the same task, that task has both links with it.

The graph of links orders the work:

* `tf 1` takes the first `[todo]` or `[draft]`, or the task named by `tf -t <ref>`, and checks its `<` chips.
  When any of those tasks is open, the agent plans their work too, in the same plan: the deepest
  first, in the order of the `<` chips, then the task itself. The plan tells the owner so explicitly
  and names every task it covers.
* A task is done only when all its `<` tasks are done: it is never `[done]` while one of them is open.
  Each task of the plan is closed on its own, with its own `A:` note.
* The order of the file is the order of the goals (`## priority`): what stands first is done first, with
  everything it is blocked by.
* `[done]` unblocks; `[rip]` unblocks too, and the agent names it in the plan, because the task that was
  blocked by it may make no sense any more.
* A `<` to a job (`!job`) means "run it as part of the work": a job is never done, so it never holds a task
  open. It is the same link as any other, and the job gets a `>` chip from every task that runs it.
* A `<` task that is in the backlog (`[backlog]`) is planned with the rest: the plan promotes it and tells
  the owner so explicitly.
* When the deps are too much for one go, the plan still lists all of it and its order, and
  says where the agent proposes to stop; the tasks that get finished are closed and the goal stays
  open.
* A cycle can never be worked.
* The agent decides when to link tasks, in plan mode: when `tf <description>` turns into several
  tasks it links them, and when it spots related tasks in `tf.md` it links those too, done (`[done]`)
  ones included, so that the dependency stays visible after the work; only the direct ones, never
  the blockers of a blocker (one level); approving the plan approves the links.
* The weight of a task is the number of its `<` chips; it is counted, never written.

## task body

The body follows the header after a blank line. It starts with the description: the text of the
task at column 0, with no label; paragraphs, lists and fenced blocks are ordinary markdown. The
description is always in the open, and it stands out because it is not inside the fold. The fields
after it are `C: ` and `A: `, each starting at column 0 inside a `<details>` fold, with everything
that belongs to it hanging at column 3, under the value. The hang is 3 columns on purpose: markdown
reads a paragraph indented 4 or more as a code block, which is why the label is `C: ` and not
`C : `.

`C:` is the owner's comment and `A:` the agent's note: its answers, summaries and follow-ups. The
agent never writes `C:`; the one exception is `tf plan commit`, which writes each question of a plan
that the owner answered as a task of its own, `[done]` `!question`: the question and its options are its
description, the answer is its `C:`, in the owner's words, and the task it was asked about has it as
a `<` link. A job has no field for its instructions: they are its description. In
this document and in the skills the fields are named by their letter, `C:`, `A:`.

The `<summary>` of the fold names the fields in order, as in `C · A · A`; the blank line after the
`<summary>` line and the one before `</details>` are required. A task with no field has no fold. A
new `C:` or `A:` goes inside the fold, which is made with the first of them, and its letter is
added to the `<summary>`.

Inline code goes in single backticks, on one line. A code block is three backticks on their own
line, the code lines 4 columns deeper than the fence, and three backticks again, all at the column
where the text starts (column 0 in the description, column 3 in a field).

An image of a task is a file in `images/` beside its `tf.md`. The description links to it with a line of its own,
`![<name>](images/<file>)`, a paragraph by itself. The window `new task` of the live page writes both. An agent
that works the task opens the file (the path is relative to the folder of `tf.md`), and one that rewrites the
description keeps these lines.

An example with every status and type:

```
## [todo] deploy the new schema
`1790000003` `db`\
`/backend`\
`<1790000002` `>1790000004`

Apply the migration on production.

1. Take a backup.
2. Run the migration with `make migrate`:
   * on the replica first;
   * then on the primary.

<details><summary>C · A</summary>

C: Do it outside of the working hours.

A: Planned for Sunday night.

</details>

## [todo] the migration fails on an empty table
`1790000006` `!bug` `db`\
`/backend`

`make migrate` ends with an error when the table has no rows.

## [todo] does the migration lock the table
`1790000005` `!question` `db`

Check it for the size of the production table.

## [done] write the migration
`1790000002` `db`\
`/backend`\
`>1790000003`\
`d746a8bc-01a1-4548-94b5-e74de1e25e00`

One migration for the three new columns.

<details><summary>A</summary>

A: Committed in 0a1b2c3 on the branch `write-the-migration`.

</details>

## [rip] ~~keep both schemas in parallel~~
`1790000001`

Write to the old and to the new schema for a month.

<details><summary>A</summary>

A: Rip by the owner: one switch is enough.

</details>

## [backlog] drop the old columns
`1790000004`\
`<1790000003`

A month after the deploy.

## [todo] write the release notes for a version
`1795000000` `!job` `#3` `release`

Write the release notes for a version.

Parameters:

* `version`: the version to describe, no default
* `since`: the previous tag, default: the latest tag

<details><summary>A</summary>

A: Run 3: the notes for `0.9.0` are in `CHANGELOG.md`.

</details>
```

## tags

Tags are free: they need no registration, write them on the first header line after the id.

A tag names an **area**: a topic or a concern (`cli`, `live`, `git`, `docs`), not a place in the graph
of links. The two are different structures:

* the links make trees: strict, directed, about the order of the work, computed by the cli;
* the tags make areas: flat and overlapping. A task has as many as it touches, an area spans many
  tasks that no link joins, and two linked tasks may lie in different areas (a `live` task blocked by
  a `cli` task). A link never carries a tag from one task to the other; the tags of the linked tasks
  are one hint for the choice, never a rule.

The tags are the agent's domain. The cli never derives or invents a tag, with one exception: the
question tasks that `tf plan commit` writes get the tags of the task they are about, which the agent
chose for the same work. Everywhere else `tf new -t` writes only what
it is given, and the agent decides what that is (an owner who knows what they are doing may pass it
too). To decide, the agent:

1. runs `tf tags`: the tags already in use, how many tasks each has and what it means. They are the
   vocabulary, and an existing tag is preferred (`tf tags --search <text>` finds one by its name or
   by its description);
2. picks the areas the task is about (all of them, usually one to three), from its title and
   description, by the descriptions of the tags;
3. compares the task with the description of every tag it picked, each time a task gets a tag. When
   the task does not match, the tag is not for it: another one is, or a new one. A description is
   never widened to make a task fit. It is corrected only when it is wrong about the tasks the tag
   already has;
4. adds a new tag only when no area fits, says in the plan that it is new, and describes it;
5. for a task of the owner (`[draft]`) proposes the tags in the plan; when a task is
   written by the agent (`tf new --agent -t ...`), the tags are in the task from the start.

What a tag means is its description, 10 to 30 words that summarise the area. The descriptions are in
`tags.md` beside `tf.md`, so each `.tf` describes its own tags; a heading and a text
for each, by name:

```
## `db`

The database of the backend: the schema, the migrations, the queries and how long they take.
```

The agent writes one with `tf tags set <tag> <description>`, which checks its length; the owner may
edit the file by hand. The commands an agent gives a tag with (`tf new --agent`, `tf prepare`,
`tf plan add`, `tf plan prepare`) print the description of each tag, or `no description`: they
refuse nothing, the agent compares, corrects the tags, and describes a tag that has none from the
tasks it has.

## jobs

A job automates work that is done many times. Its logic is explicit: plain-word instructions for
the agent and/or a script the agent runs, kept in its description. The instructions may be empty at first;
they are drafted and refined by the runs.

* A job runs from the folder of its first `/` project (the home folder when it has none): its steps
  and scripts start there.
* A job is created as `[todo]` with the type `!job` and never changes either. `tf` never picks a job; the owner runs
  a job with `tf -j <ref>`, or a task that has the job as a `<` link runs it as part of its work.
* The run counter `#<runs>` stands after the type; every run adds one. A job that has never run has
  no counter.
* Every `tf` reads the jobs as the tools it can advise the owner to use on other tasks. When an
  action the agent did for a task looks repeatable, it offers to make it a job; on yes it refines
  the parameters with the owner and writes the job into the group of the jobs (rule 2 applies).
* A job may take parameters. Its description lists them in a paragraph that starts with the line
  `Parameters:`, followed after a blank line by one bullet per parameter:
  `` `name`: meaning, default: <value> ``, or `no default` when it has none. The steps of the job
  refer to a parameter by its backticked name. A job without that paragraph takes no parameters.
  Refine the list when a run shows a parameter is missing.
* Refine a job by editing its description and by adding `A:` notes of the runs.
* There are two kinds of job: an agent job has only its description and the agent does the work
  from it; a script job has a script that any agent runs the same way. The script lives in
  `.tf/.jobs/<job id>/`, in the `.tf` whose `tf.md` holds the job, with `job.py`,
  `requirements.txt` and `.venv/`; the venv is never committed. A job without that folder is an
  agent job. The rules of both kinds are in the skill `tf-job`.

```
Write the release notes for a version.

Parameters:

* `version`: the version to describe, no default
* `since`: the previous tag, default: the latest tag
* `format`: `md` or `txt`, default: `md`

Steps:

1. Collect the commits since `since`.
2. Group them by type and write the notes in `format`.
```

## projects

A `.tf` is a folder `.tf` with a `tf.md` in it. Its `home folder` is the folder that contains
it, and it serves the file tree of that folder: a project has its own `.tf` (`<project>/.tf`), and
`$HOME/.tf` is the one whose home folder is `$HOME`. A project `.tf` holds `tf.md`,
`tags.md` (`## tags`) and `images/` (`## task body`); the custom skills of the owner stand beside it (`## custom skills`).
The service files of tf (`skill/`, `bin/`), the index and the worktrees live in `$HOME/.tf`
only.

Making a `.tf` is called seeding (`tf init`, or `seed a project` on the live page): it starts with defaults and what the owner chose, and
is customized as the project grows.

`$HOME/.tf` knows every other `.tf`: the index `$HOME/.tf/projects` lists their home folders, one
absolute path per line, sorted (`$HOME` itself is implicit and comes first). `tf init` registers the
`.tf` it creates (or one that exists already), `tf sync` walks the file tree of `$HOME` and
registers the ones it finds, and `tf roots` prints the index. A `.tf` that is not in the index does
not exist for tf: a command run under it fails and says to register it. The `.tf` of a session is
the nearest one: the registered `.tf` whose home folder holds the current directory with the longest
path, else `$HOME/.tf` (rule 1 of `tf`); the disk is never walked to find it, so the same index and
the same folder always give the same file.

 A project is tied to a git repository: its path is the root of that repository. A task's
projects name those roots, relative to the home folder of its `.tf` (`/hmr`, `/exness/hmr`):

* a task about the home folder itself has no project chip, whether the home folder is a git
  repository (a project `.tf`) or not (`$HOME`);
* a subfolder gets a project chip only when it is the root of a git repository itself, also when
  the home folder is a repository too (a submodule, a nested clone);
* a plain subfolder never gets a chip, whatever the task changes there: say it in the description.

A path always starts with `/` and goes down from the home folder; it never leaves it. A project
outside the tree of the current `.tf` is not written with `..`: its task goes to the corresponding
upper `.tf` whose home folder contains the project, at most the root `.tf` in `$HOME`.

A task goes to the `.tf` of its project; one that spans several projects goes to the `.tf` of
their nearest common ancestor folder if it has one, else to `$HOME/.tf`; a task whose project folder
does not exist stays in `$HOME/.tf`.

* A task that changes files of a project is worked in one of two ways, and a worktree is only for
  work that spans several repositories:

  * one project (one git repository): no clone and no worktree; the agent works on the session
    branch in the project folder (`Branches` below), changes the code and commits only there. It
    records the branch in an `A:` note of the task. When the working tree has uncommitted changes
    (other than in `.tf`, which is bookkeeping and goes with the closing commit), the agent never
    touches them on its own: the plan of the task that opens the session branch, in plan mode, asks
    the owner what to do with them, once for the session, with the options built
    from the context, for example: take them into the task (they come to the session branch and
    are committed with it); commit them first, as a separate commit on the session branch; stash
    them and restore them after the work; or work in a clone (the worktree below), which leaves
    them out of the branch. The answer is part of the approved plan and is recorded in the `A:`
    note;
  * several projects, that is several git repositories: a worktree, always in
    `$HOME/.tf/.worktrees`, whichever `.tf` holds the task and never anywhere else. The agent
    makes sure it exists, creates in it a folder named by the task id (`.worktrees/<id>`) and
    clones each project it needs into that folder, as `<id>/<project>/`; the code is changed
    there. A folder worked by several tasks (`tf <n>`, or a later task that reuses it) is named by
    all their ids, ascending, joined by `-` (`.worktrees/<id1>-<id2>`); the agent creates it so
    from the start, or renames the existing folder when a task joins it, and fixes the paths in the
    earlier `A:` notes. The clone link is the `origin` of the project folder; if there is none, the
    agent asks the owner for it. The folder's path is recorded in an `A:` note of the task.
* Branches: one branch per session, unless the settings of the project say `branch: current`
  (`## custom skills`): then the agent commits on the branch that is checked out. When the first task of the session that changes project files
  starts (project folder), or right after cloning (worktree), the agent creates the session branch
  (named from the title of that task, lowercase words joined by `-`, or by the project's own branch
  convention, or the existing branch the owner names) and commits only there. Every later task of
  the session is committed on the same branch, and the owner is not asked about it again: neither
  which branch, nor what to do with uncommitted changes. With several repositories there is one
  branch per repository, with the same name; a task that first touches a repository creates the
  branch there. A new session makes a new branch. A session that runs again goes on with its branch
  while that is not merged into the default branch, else it makes a new one, named from the first new
  task. One that restarts a failed session goes on with the branch that `tf plan show` names. The agent pushes only that branch
  (`git push -u origin <branch>`); a push or a merge to the default branch is the owner's choice
  (rule 10 of `tf`).
* Not covered: edits of `tf.md` and the other files of `.tf` (bookkeeping), and work that
  changes no project file (a question, `!question`).

## custom skills

The owner flavors tf with skills of their own. A custom skill is a skill of Claude Code, in the home folder
of any `.tf`: `.claude/skills/tf-<project>-<name>/SKILL.md`, with that folder name as the `name` of its
frontmatter and a `description`. `<project>` is the name of the home folder, lowercase, with `-` for
anything but letters and digits. `tf skills new <name> -d <description>` makes one.

* Claude Code finds it by itself in a session started in that folder or below it, up to the root of the
  repository. For a `.tf` above its repositories the live and `tf resume` start Claude Code with
  `--add-dir <home folder>`, which also lets it read and edit files there; a `claude` started by hand reads
  the file that `tf skills` names;
* `tf skills` lists them: it takes from the index every registered `.tf` whose home folder holds the
  current folder, up to (not including) `$HOME`, so the same index always gives the same answer; the
  agent runs it before plan mode, in every command (rule 11 of `tf`). A last line `tf code` says that the project has an
  index of its code;
* a `.tf` serves its file tree, so its custom skills apply to every `.tf` below it, as the shipped
  skills of `$HOME/.tf` apply to all;
* the priority: the nearest `.tf`, then the farther ones up to `$HOME/.tf`, then the shipped skills;
  one whose own `<name>` is the one of a shipped skill replaces it;
* the `description` says when the skill applies (the step of the flow); the agent loads it only then;
* the skill `tf-<project>-settings` has the settings of the project: the branch, which of push, merge and deploy the
  end of a session may offer, the commands of the deploy, the words of the owner. An agent that finds it loads it before it makes the
  branch. `tf config` prints and writes them, and so does `project settings` on the live page; only the owner decides them;
* a custom skill may extend, flavor or patch the behavior of the shipped skills; it cannot override
  rules 2, 3 and 10 of `tf` or the format of this file.

## commands

The commands, their rules and the work flows live in the skills `tf` (entry, shared rules), `tf-task`,
`tf-job`, `tf-followup` and `tf-update`.
