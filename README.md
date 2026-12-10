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
for it).

## Update

```bash
~/.tf/update.sh
```

It is the update of the agent instructions. It replaces `skill/`, `VERSION` and `update.sh` with the latest
versions, makes sure the skill links exist and prints the version change. It never touches
`tf.md` or `.worktrees`.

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
