# tf: task flow

*T'fuck task tracker for millenial vibecoders ~~enjoying~~ suffering from OCD...*

A task list your coding agent works through. It's a single `tf.md` markdown file
in your repo, with skills for Claude and Codex.

Control plane for your llm: while the agent works, you plan the next moves.

## Why

- **Code-first.** One plain-text file in your repo. It reads well in any editor, diffs cleanly.
  The format is written down in `skill/base.md`, not hidden in a tool.
- **You control the llm.** The agent takes only the first open item under `# todo`, plans before
  it changes anything and asks about what the task leaves open. `# backlog` is never touched.
- **Human-first.** You write tasks in your own words; the agent records what it did and why.
  Commit `tf.md` and its git log is your task history.
- **Minimal setup.** No server, no database, no CLI: one folder and two lines of config. Any model
  that can read files can follow it.

## Install

tf lives in one place, `$HOME/.tf`, wherever you start the agent:

```bash
git clone https://github.com/blitzarx1/tf ~/.tf && ~/.tf/install.sh
```

`$HOME/.tf` holds the service files of tf (skills, `update.sh`, `VERSION`, `.worktrees`). Tasks live
in the `tf.md` of the `.tf` of their project: `<project>/.tf/tf.md` (create it with the
four sections `# todo`, `# done`, `# backlog`, `# jobs`; a project `.tf` holds nothing else); the
agent works the nearest `.tf` walking up from where it was started, and `$HOME/.tf/tf.md`
holds the tasks of no project in particular. `install.sh` asks nothing:
- turns `.tf` into a plain folder by deleting `.tf/.git` (from a clone elsewhere it first moves the
  clone to `$HOME/.tf`);
- links `~/.claude/skills/tf` and `~/.agents/skills/tf` to `~/.tf/skill`, the one original, and
  each sub-skill (`tf-task`, `tf-epic`, `tf-job`, `tf-followup`, `tf-update`) to `~/.tf/skill/<name>`;
- adds `@.tf/skill/AGENTS.md` to `~/CLAUDE.md` and a pointer line to `~/AGENTS.md`; agents started
  in a project below read those parent files too;
- deletes `README.md` and itself from `.tf`, leaving `tf.md`, `update.sh`, `VERSION` and `skill/`.

`.tf/` is not a git repository; keep your own backup of `tf.md` if you want its history.

## Use

| You type | The agent |
|---|---|
| `tf` | loads the `tf.md` of the nearest `.tf` (walking up from the current folder) and works the first open `# todo` item: answers a question, plans and then implements a task (a bug too), or asks you questions and splits an epic into tasks. Then it offers numbered options built from what was done (close, commit, push to the feature branch, and their combinations; answer with digits; never a push to `main` unless the task says so), and moves the item to `# done` with a summary (a job, type `j`, goes to `# jobs` instead and stays there). |
| `tf <description>` | creates a task from your words and works it in one go: plans in plan mode with "create the task" as the first item, writes the task to `# todo` once you approve the plan, implements it and closes it like any other. |
| `tf <n>` | works the first `<n>` open `# todo` items together: one plan covering all of them, one approval, then implements them in order and closes each. |
| `tf -t <ref>` | works the `# todo` item with that id, or the one your words describe, instead of the first. One `tf` per session: later messages in it are follow-ups, recorded as readable `A :` notes on that task; a second `tf` is declined, start a fresh session (unless the first split an epic: its tasks can follow in the same session). |
| `tf -j <ref>` | runs the job from `# jobs` with that id or description, following its `J :` instructions (give parameter values in words after the job, or it asks for them), then (after your approval) raises its run count `[<n>]` and records the refined instructions. |

Edit `tf.md` yourself whenever you like. Add new items to `# todo` or `# backlog`, move them
between the two, and add `**D :**` descriptions and `**C :**` comments. The agent answers in
`**A :**` fields and re-reads the file every time. The file is plain GFM markdown, so GitHub, GitLab
or any previewer renders it as it is. The sections go in the order `# todo`, `# done`,
`# backlog`, `# jobs`.

## Example

You write a task in `# todo`:

```
- [ ] login redirect drops the return url
  - priority : 80

  **D :** After logging in from /settings the user lands on /. Keep the page they came from.
```

You type `tf`. The agent finds the cause, shows a plan, you approve, it fixes the bug and moves
the task to `# done`:

```
- [x] login redirect drops the return url
  - priority : 80

  **D :** After logging in from /settings the user lands on /. Keep the page they came from.

  **A :** Root cause: the auth callback ignored `next`. It now checks `next` against the site
          origin and redirects there; added a test for /settings. 3f9c2a1
```

`priority : 80` is the priority (0-100, default 50). The optional `type` line (a letter) marks a `q`
question, an `e` epic or a `j` job; a task without it (a bug too) is a plain task. Tags go on a
`tags` line and the project on a `project` line: a path relative to the folder that holds `.tf`
(absent: that folder itself). Absent lines mean the defaults, so a new task is only a title and an
id, `id : 1792321201`: a unix timestamp in UTC (here 2026-10-18T11:00:01Z). The property lines go
in the order id, project, priority, type, tags, indented 2 spaces, with the `:` of all labels in
one column. A title is one sentence that starts in lowercase. The full format is in
`skill/base.md`.

An epic (`type : e`) that `tf` splits stays in `# todo` as `- [<n>] <title>`, `<n>` being the number of
its tasks, a static number; they get the tag `e<epic id>` plus the epic's tags. When the last
task is done the epic stays open: you close it, or `tf` asks to. `tf` asks before working
the first open task of a split epic.

## Projects

A `.tf` serves the file tree of the folder that holds it. A task's `project` line names its projects,
relative to that folder. A task of one project lives in the `.tf` of the project; one that spans
several projects in the `.tf` of their nearest common folder (else `~/.tf`); one whose project folder
does not exist stays in `~/.tf`. Links (`L :`) go to tasks of the same file and of the `.tf` below,
never of a `.tf` above.

A task that changes the files of one project whose folder is a clean git repository is worked on a
feature branch in the project folder itself.

A task that needs several projects, or one whose folder has uncommitted changes, gets a folder in
`~/.tf/.worktrees/<task id>/` (`<id1>-<id2>/` when several tasks share it) with a fresh clone of
each project it needs (`<task id>/<project>/`, link from the project's `origin`, or the agent asks
for it). In Emacs `C-c C-w` on the task opens that folder.

## Update

```bash
~/.tf/update.sh
```

It is the general update, for agent instructions only; integrations have their own (Emacs:
`emacs/update-grammar.sh`). It replaces `skill/`, `VERSION` and `update.sh` with the latest
versions, makes sure the skill links exist and prints the version change. It never touches
`tf.md` or `.worktrees`.

## Emacs

`emacs/tf-ts-mode.el` is a major mode for the `tf.md` of a `.tf` folder. It derives from
`markdown-ts-mode` (Emacs 30+), so the file gets the stock markdown highlighting plus tf's faces,
indentation and keys. It needs the `markdown` and `markdown-inline` tree-sitter grammars: build and
install them with `emacs/update-grammar.sh` (needs `git` and `cc`). `C-c C-u` does it together with
the package upgrade: it runs `package-vc-upgrade tf-ts-mode`, `.tf/update.sh` and the grammar
script.
Keys, all under `C-c C-`:

| Key | Does |
|---|---|
| `n` / `p` | next / previous task |
| `t` | new task below the current one in 3 steps: the title (one line, not blank), the project path (completion from the paths in use and the folders of the root; blank: none), the tags (completion, separated by `, `; blank: none). It gets an id; priority 50 and no type are the defaults |
| `l` | link the task to another one: choose a task (id and title) and its id goes into an `**L :**` field, created when missing. `M-.` on an id of an `**L :**` item jumps to the task, eldoc shows its title. |
| `C-c >` / `C-c <` | raise / lower the priority of the task by 10 (0 to 100) |
| `d` / `m` | add a `**D :**` description / a `**C :**` comment |
| `j` | add a `**J :**` job instructions field with `Parameters:` and `Steps:` lists, or go to the existing one; a job in `# todo` moves to `# jobs` with `v` |
| `M-.` | on a path of the `project` line, open the project folder (relative to the folder that holds the `.tf`) in dired |
| `C-c C-w` | open the worktree folder of the task (`~/.tf/.worktrees/<id>/`) in dired, or say it does not exist |
| `s` | split the task into subtasks (asks for titles until an empty one); it becomes an epic `- [<n>]` |
| `v` | move the task one stage on: backlog, todo, done, cancelled, and back to backlog. An epic moves with its subtasks when they share a stage; with some open and some not, nothing moves; the epic's `<n>` is static |
| `C-c SPC` / `C-c S-SPC` | separator below / above the task |
| `u` | after a confirmation, run `~/.tf/update.sh` (the agent instructions) and `emacs/update-grammar.sh` (builds the markdown grammars for Emacs; also runnable by hand) |
| `i` | show the task's id as a date (also shown by eldoc on the id line) |

Typing the `:` of a property label (`- tags:` at the end of a line in a task's header) pads the label
so that the colons line up. A `project` line is highlighted as a path, and eldoc on it shows the
folder it points to; eldoc on the `id` line shows the date. Splitting a task (`s`) gives the
subtasks its `project` line too.

Typing backticks helps too: one pairs (`` ` `` becomes a pair with the cursor between), the second
steps over the closing one, and a third on an empty line makes a code block: the fences on their
own lines and the cursor on the code line between them, 4 columns deeper. Fenced blocks
are highlighted on a subtle background. A code line less than 4 columns deeper
than its fence, or a closing fence off the opening one's column, is marked red, and `TAB` moves it
into place. Away from a code block, text past the column limit is hidden behind `...` and
lines past the first 10 (`tf-ts-mode-max-block-lines`, nil: no limit) fold into one
`... N more lines` row; the block at point is shown whole.

The label of a `**C :**` field (yours) gets a pastel yellow background, that of an `**A :**` field
(the agent's) a pastel blue one, that of a `**J :**` field (job instructions) a pastel green one
and that of an `**L :**` field a pastel orange one (`tf-ts-comment-face`, `tf-ts-agent-face`,
`tf-ts-job-face`, `tf-ts-link-face`).

## Files

| File | What |
|---|---|
| `tf.md` | Your tasks |
| `skill/base.md` | The format, the tags and the task types (`q`, `e`, `j`) (tf's; replaced by updates) |
| `skill/AGENTS.md` | Points the agent to `skill/base.md` and `tf.md` |
| `skill/SKILL.md` | The `tf` skill, the original: the commands and the shared rules; `~/.claude/skills/tf` and `~/.agents/skills/tf` link to it |
| `skill/tf-task/`, `tf-epic/`, `tf-job/`, `tf-followup/`, `tf-update/` | The skills `tf` loads for a task, an epic, a job, closing and follow-ups, and `tf update`; each is linked next to `tf` in the skills folders |
| `VERSION` | Installed tf version: the release tag, then the commit hash (written by install and update) |
| `update.sh` | Updates `skill/`, `VERSION` and itself |
| `install.sh` | Setup; deletes itself |
