# tf base

Belongs to tf: `$HOME/.tf/update.sh` replaces it. The format of `tasks.tfmd` and the built-in tags and
commands.

## format

* `tasks.tfmd` has four sections, in this order: `# todo`, `# done`, `# backlog`, `# jobs`.
* Tasks separated from each other with 32 dashes: `--------------------------------`.
* `tasks.tfmd` is wrapped strictly at 100 columns.
* Spaces only, no tabs; indent in multiples of 2 spaces (headers' property lines: 4).
* No trailing whitespace.
* `# todo` is the agent's work; `# done` holds finished and cancelled items, newest first;
  `# backlog` waits for the owner to move items into `# todo`; `# jobs` holds the jobs (type `j`),
  which stay there permanently.
* The separator between tasks has a blank line before and after it.
* `.tfmd` is plain text for the raw view; it is not rendered as Markdown. Editors use the
  `tfmd` tree-sitter grammar (`tree-sitter-tfmd/`).

## task header

Task header identifies the task and its main properties. The property lines are optional, in this
order, and indented 4 spaces. Id: `. ` and an integer. Project: `/ ` and one or several paths,
separated by a space, relative to the `home folder` of the `.tf` that holds the task (the folder
that contains that `.tf`), without a leading `/`. Priority:
`! ` and an integer from 0 to 100; default 50, higher is more urgent, and it doesn't change which
item `tf` picks. Type: `; ` and one letter, one of the types below (a plain task has none). Tags:
`: ` and the tags, separated by spaces.

A property that is absent has its default: the home folder itself is the project (also when the
line is empty), priority 50,
no type (a plain task), no tags. A new task is written with the title and the id only; the other
lines appear when they differ from the default.

```
- [ ] <title>
    . <id>
    / <project path> <project path>
    ! <priority>
    ; <type>
    : <tag1> <tag2>
```

A long title wraps onto lines indented 4 spaces, before the property lines.

The title is one sentence that starts with a lowercase letter; it can wrap over several lines but
has no empty lines and no triple backticks. The id is a unix timestamp in seconds (UTC), unique
within the file; it reads as an RFC3339 date, so `. 1792321201` is `2026-10-18T11:00:01Z`.

## task type

The type says how `tf` works an item that is not a plain task; a task without a `; ` line is a
plain task (a bug is one too: find its root cause first). Any other letter is flagged by the
editor:

- q    Question which requires only answer without any changes to be made.
- e    Epic: potentially huge task which requires decomposition into tasks.
- j    Job: a repeatable piece of work with reusable instructions (`J : `); see `## jobs`.

## task state

```
- [ ] not done
- [<n>] split into tasks, <n> of them
- [x] done
- ~~[ ] <title>~~ cancelled
```

A `[<n>]` item is an epic that was split: its tasks carry the tag `e<id>` of the epic (see `tf`),
and `<n>` is the number of them. It is static: set when the epic is split (a later split adds the
new tasks), and not changed when a task is done, cancelled or moved. The epic stays open until all
its tasks are done or cancelled and the owner closes it (`C-c C-v` in the editor) or `tf` does (see
step 1). A cancelled task's title is struck through: `~~` goes before `[ ]` and after the last
word of the title, even when the title wraps.

## jobs

A job automates work that is done many times. Its logic is explicit: plain-word instructions for
the agent and/or a script the agent runs, kept in the `J : ` field. The instructions may be empty
at first; they are drafted and refined by the runs.

* A job runs from the folder of its `/ :` path (the first one, if several; the home folder when
  it has none): its steps and scripts start there.
* A job is created as a task of type `j` in `# todo` or `# backlog`, worked like any task. On
  closing (`tf-followup`) it goes to the top of `# jobs` as `- [<n>]` instead of `# done`, and
  stays there. Never `[x]`.
* In `# jobs`, `[<n>]` is the number of runs, not open tasks (the section tells it from a split
  epic). A job that has just been worked and closed is `[1]`.
* `tf` never picks from `# jobs`; the owner runs a job with `tf -j <ref>`.
* Every `tf` reads `# jobs` as the tools it can advise the owner to use on other tasks. When an
  action the agent did for a task looks repeatable, it offers to make it a job; on yes it refines
  the parameters with the owner and creates the job in `# jobs` (rule 2 applies).
* A job may take parameters. Its `J : ` lists them in a paragraph that starts with the line
  `Parameters:`, followed after a blank line by one bullet per parameter:
  `` `name`: meaning, default: <value> ``, or `no default` when it has none. The steps of the job
  refer to a parameter by its backticked name. A job without that paragraph takes no
  parameters. Refine the list when a run shows a parameter is missing.

  ```
    J : Write the release notes for a version.

        Parameters:

        * `version`: the version to describe, no default
        * `since`: the previous tag, default: the latest tag
        * `format`: `md` or `txt`, default: `md`

        Steps:

        1. Collect the commits since `since`.
        2. Group them by type and write the notes in `format`.
  ```
* Refine a job by editing `J : ` and by adding `A : ` follow-ups and `C : ` comments.

## task body

Task body provides more context, cocreate examples and task updates.
Task body fields should be separated with newline from task header.
There can be multiple task fields separated with newline from each other.
Fields are indented 2 spaces. Continuation lines align under the field's text (6 spaces). Lists
inside a field start after a blank line, with the marker aligned under the field's text (column
6); wrapped lines align under the item's text, and a nested list's marker aligns under its
parent's text.

`D : ` is the description and `C : ` the owner's comment. `A : ` is the agent's: its answers,
comments, summaries and follow-ups. The agent never writes `C : `. `J : ` is the instructions of a
job (type `j`): the agent drafts and refines it, the owner may edit it. `L : ` holds the links of
the task (see below).

```
  D : <description>
  C : <comment>
  A : <agent note>
  J : <job instructions>
  L :

      * <task id>
```

`L : ` holds the links: a list, after a blank line, of the ids of the tasks this task is connected
to (one id per item, `D : `, `C : `, `A : ` and `J : ` may stand before or after it). A task links
to tasks of its own `tasks.tfmd` and of the `.tf` folders below its home folder, never to a task
of a `.tf` above it. The owner adds a link in the editor (`C-c C-l`); the agent may offer
links, but writes one only after approval (rule 2).

```
  D : Text, wrapped
      under the text.

      1. Step one,
         wrapped.
         * nested item
```

Inline code goes in single backticks, on one line: `` `code` ``. A code block is three backticks
on their own line, the code lines 4 columns deeper, and three backticks again, with no language
tag. The fences go where the field's text starts (column 6).

```
  C : Text before the block.

      ```
          code line 1
          code line 2
      ```
```

## tags

Tags are free: they need no registration, write them on the `: ` line. A tag `e<id>` links a task
to the epic with that id.

## projects

A `.tf` is a folder `.tf` with a `tasks.tfmd` in it. Its `home folder` is the folder that contains
it, and it serves the file tree of that folder: a project has its own `.tf` (`<project>/.tf`), and
`$HOME/.tf` is the one whose home folder is `$HOME`. A project `.tf` holds only `tasks.tfmd`.
The service files of tf (`skill/`, `VERSION`, `update.sh`) and the worktrees live in `$HOME/.tf`
only. The `.tf` of a session is the nearest one walking up from the current directory (rule 1 of
`tf`). A task's `/ :` names its projects, relative to the home folder of its `.tf`
(`hmr`, `exness/hmr`); a task about the whole home folder has no `/ :`.

A task goes to the `.tf` of its project; one that spans several projects goes to the `.tf` of
their nearest common ancestor folder if it has one, else to `$HOME/.tf`; a task whose project folder
does not exist stays in `$HOME/.tf`.

* A task that changes files of a project is worked in one of two ways:

  * one project whose folder is a git repository with a clean working tree: no clone; the agent
    makes a feature branch in the project folder (named from the task title, lowercase words joined
    by `-`, or by the project's own branch convention), changes the code and commits only there. It
    records the branch in an `A : ` note of the task. No worktree;
  * several projects, or one whose folder has uncommitted changes (the agent never touches them): a
    worktree, always in `$HOME/.tf/.worktrees`, whichever `.tf` holds the task and never anywhere
    else. The agent makes sure it exists, creates in it a folder named by
    the task id (`.worktrees/<id>`) and clones each project it needs into that folder, as
    `<id>/<project>/`; the code is changed there. A folder worked by several tasks (`tf <n>`, or a
    later task that reuses it) is named by all their ids, ascending, joined by `-`
    (`.worktrees/<id1>-<id2>`); the agent creates it so from the start, or renames the existing
    folder when a task joins it, and fixes the paths in the earlier `A : ` notes. The clone link is
    the `origin` of the project folder; if there is none, the agent asks the owner for it. The
    folder's path is recorded in an `A : ` note of the task; the editor opens it with `C-c C-w`.
* Branches: when the work starts (project folder), or right after cloning (worktree), the agent
  creates a feature branch (named from the task title, lowercase words joined by `-`, or by the
  project's own branch convention) and commits only there. It pushes only that branch
  (`git push -u origin <branch>`); rule 10 of `tf` forbids the default one.
* Not covered: edits of `tasks.tfmd` and the other files of `.tf` (bookkeeping), and work that
  changes no project file (a question, type `q`).

## commands

The commands, their rules and the work flows live in the skills `tf` (entry, shared rules), `tf-task`,
`tf-epic`, `tf-job`, `tf-followup` and `tf-update`.
