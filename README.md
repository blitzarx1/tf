# tf: task flow

local deterministic agentic task tracker `tf.md`

*T'fuck task tracker for millenial vibecoders ~~enjoying~~ suffering from OCD...*


It's a single `tf.md` markdown file in your repo, with skills for Claude and Codex. Control plane for
your llm: while the agent works, you plan the next moves.

## Why

- **Code-first.** One plain-text file in your repo. It reads well in any editor, diffs cleanly.
  The format is written down in `skill/base.md`, not hidden in a tool.
- **You control the llm.** The agent takes only the first open task (⬜ or ❔) and the tasks it is
  blocked by, plans before it changes anything and asks about what the task leaves open. The
  💤 backlog is never touched unless a plan promotes a task.
- **Human-first.** You write tasks in your own words; the agent records what it did and why.
  Commit `tf.md` and its git log is your task history.
- **Minimal setup.** No server, no database, no CLI: one folder and two lines of config. Any model
  that can read files can follow it.

## Install

tf lives in one place, `$HOME/.tf`, wherever you start the agent. It needs `git` and `cargo`
(https://rustup.rs); the installer fails with a link if one is missing.

```bash
curl -fsSL https://raw.githubusercontent.com/blitzarx1/tf/main/install.sh | bash
```

`$HOME/.tf` holds the service files of tf (skills, the cli in `bin/`, `VERSION`, `.worktrees`).
Tasks live in the `tf.md` of the `.tf` of their project: `<project>/.tf/tf.md` (a project `.tf`
holds `skill/` too, if you add custom skills); the agent works the nearest `.tf` walking up from where it was started, and
`$HOME/.tf/tf.md` holds the tasks of no project in particular. The installer asks nothing:
- clones the repository into a temporary folder, builds the cli from `cli/` and installs it as
  `~/.tf/bin/tf`; copies `skill/` and writes `VERSION`. Nothing else is copied: `~/.tf` is not a git
  repository and has no `install.sh`;
- links `~/.claude/skills/tf` and `~/.agents/skills/tf` to `~/.tf/skill`, the one original, and
  each sub-skill (`tf-task`, `tf-job`, `tf-followup`, `tf-update`) to `~/.tf/skill/<name>`;
- adds `@.tf/skill/AGENTS.md` to `~/CLAUDE.md` and a pointer line to `~/AGENTS.md`; agents started
  in a project below read those parent files too;
- creates `~/.tf/tf.md` if there is none; an existing `tf.md` is never touched.

The installer adds `export PATH="$HOME/.tf/bin:$PATH"` to the startup file of your shell
(`~/.zshenv`, `~/.bashrc` or `~/.profile`), once; open a new shell to get `tf`.

`.tf/` is not a git repository; keep your own backup of `tf.md` if you want its history.

## cli

`tf init` creates the `.tf` folder of the current project with a `tf.md` whose first task, already
done, explains how to use tf: in the root of the git repository it is run in (from whichever folder
of it), outside one in the current folder. It fails, and writes nothing, if the `.tf` exists
already.

The other commands read and edit the `tf.md` of the nearest `.tf`; the agent uses them so that every
agent does the same thing:

* `tf new <title> [-t <tag>...] [-d <description>]` writes a ⬜ task with a fresh id after the last
  open task and prints the id;
* `tf todo|backlog|done|rip <id>...` moves tasks to a state and to its group; `rip` strikes the
  title, `done` refuses while a `<` task is open, a 🔁 job never changes;
* `tf chain <id> [-f] [-r] [-v]` prints the chain of both sides on one line in the order of the
  work, `1[done]>*2[todo]*>3[backlog]`: each task with its state, the task asked for marked with
  `*`. Closed tasks only with `-f`; `-r` reverses the order (`<`); `-v` puts a task on each line
  with `v` between (`^` when reversed). The flags go apart or in one block: `-f -r -v`, `-vrf`.

A file that does not parse cleanly is never written.

## Use

| You type | The agent |
|---|---|
| `tf` | loads the `tf.md` of the nearest `.tf` (walking up from the current folder) and works the first open task (⬜ or ❔) together with the open tasks it is blocked by (`<` links): answers a question, or plans and then implements a task (a bug too). Then it offers numbered options built from what was done (close, commit, push to the feature branch, and their combinations; answer with digits; never a push to `main` unless the task says so), and turns the task to ✅ with a summary. A 🔁 job is never closed: its run counter goes up. |
| `tf <description>` | creates a task from your words and works it in one go: plans in plan mode with "create the task" as the first item, writes the task once you approve the plan, implements it and closes it like any other. |
| `tf <n>` | works the first `<n>` open tasks together: one plan covering all of them, one approval, then implements them in order and closes each. |
| `tf -t <ref>` | works the open task with that id, or the one your words describe, instead of the first. One `tf` per session: later messages in it are follow-ups, recorded as readable `A:` notes on that task; a second `tf` is declined, start a fresh session. |
| `tf -j <ref>` | runs the 🔁 job with that id or description, following its description (give parameter values in words after the job, or it asks for them), then (after your approval) raises its run counter `#<runs>` and records the refined instructions. |

Edit `tf.md` yourself whenever you like. Add tasks, move them between the states by changing the
pic, write the description under the header and add `C:` comments. The agent answers in `A:`
notes and re-reads the file every time. The file is plain GFM markdown, so GitHub, GitLab or any previewer renders it as it
is. The tasks stay grouped by state: ⬜ and ❔ first, then 💤, then ✅ and 🪦, then 🔁.

## Example

You write a task:

```
## ⬜ login redirect drops the return url
`1792321201` `auth`

After logging in from /settings the user lands on /. Keep the page they came from.
```

You type `tf`. The agent finds the cause, shows a plan, you approve, it fixes the bug and turns the
task to ✅, with a note in a fold:

```
## ✅ login redirect drops the return url
`1792321201` `auth`

After logging in from /settings the user lands on /. Keep the page they came from.

<details><summary>A</summary>

A: Root cause: the auth callback ignored `next`. It now checks `next` against the site
   origin and redirects there; added a test for /settings. 3f9c2a1

</details>
```

The states are pics in the heading: ⬜ open, ❔ open question (answered, not implemented), ✅ done,
🪦 rip (cancelled; the title is struck through), 💤 backlog and 🔁 job. The first header line is the
id, a unix timestamp in UTC (`1792321201` is 2026-10-18T11:00:01Z), then the tags in backticks;
the next ones are the projects (`/path`, relative to the folder that holds `.tf`) and the links.
Lines that have nothing to say are left out. A title is one sentence that starts in lowercase. The
full format is in `skill/base.md`.

## Links

Tasks are tied only by links, and the graph they make decides the order of the work. There are no
epics and no priority: what stands first in the file is done first, with everything it is
blocked by.

* `<123` is "previous": task 123 is done first, and this task is blocked by it;
* `>123` is "next": task 123 is done after, and this task blocks it;
* a chain reads in the order of the work: in `123 > 345 > 857` the task 123 is done first and 857
  last; 857 is blocked by 345, and 345 is blocked by 123;
* a link is written on one task, or on both, on the links line of the header, the `<` chips before
  the `>` chips: `>345` on 123 and `<123` on 345 are the same link. The agent writes only the `<`
  on the blocked task. Links join tasks of the same `tf.md`;
* a task lists only the tasks directly behind it; the deeper ones are reached through them;
* `tf` takes the first ⬜ and follows its `<` chips back: the plan covers every open task behind
  it, the deepest first, in the order of the chips, and the task itself is closed last;
* ✅ no longer blocks; 🪦 does not block either and is named in the plan; a 🔁 job never blocks, a
  `<` to it means "run it"; a 💤 task is promoted in the plan.

A chain, as three tasks; `tf` on 857 plans 123, then 345, then 857:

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

A goal: a task that only gathers other tasks has a `<` chip for each task directly behind it and
is closed last. Here the goal 900 has three tasks behind it, 903 only through 902: `tf` on 900 plans
901, then 903, 902 and 900:

```
## ⬜ release the new login
`900`\
`<901` `<902`

## ⬜ rewrite the login form
`901`\
`>900`

## ⬜ add the session api
`902`\
`<903`\
`>900`

## ⬜ create the session table
`903`\
`>902`
```

## Projects

A `.tf` serves the file tree of the folder that holds it. A task's project chips (`/path`) name its projects,
relative to that folder. A project is a git repository and its path is the root of that repository:
a task about the home folder itself has no chip, and a subfolder is a chip only when it is the root
of a git repository itself, also inside a repository; a plain subfolder never is. A task of one project lives in the `.tf` of the project; one that spans
several projects in the `.tf` of their nearest common folder (else `~/.tf`); one whose project folder
does not exist stays in `~/.tf`.

A task that changes the files of one project is worked on a feature branch in the project folder
itself. If the working tree has uncommitted changes, the plan asks you what to do with them: take
them into the task, commit them first as a separate commit, stash them and restore them, or work in
a clone.

Only a task that needs several projects (several git repositories) gets a folder in
`~/.tf/.worktrees/<task id>/` (`<id1>-<id2>/` when several tasks share it) with a fresh clone of
each project it needs (`<task id>/<project>/`, link from the project's `origin`, or the agent asks
for it).

## Customization

Two ways to make the agent work your way, for different things.

**Custom skills**, for a procedure at a step of the tf flow (how a task is written, how a branch or a
merge request is made, how a job runs). Put a skill in any `.tf`, in the layout of the shipped ones:

```
~/dev/work/.tf/skill/work-jira-tasks/SKILL.md
```

```markdown
---
name: work-jira-tasks
description: Use when creating a task in a tf.md under ~/dev/work: tie it to a Jira ticket.
---

Every task you create gets the Jira key as a tag chip (`TOMS-123`). Find the ticket with the `jira`
skill, or ask the owner for the key. Put the key in the branch name too.
```

* no link and no install step: `tf` walks up from the current folder, reads the `name` and the
  `description` of every `.tf/skill/*/SKILL.md` it passes (up to `~/.tf`), says which it found, and
  loads those whose description fits the step it is on;
* a `.tf` serves its file tree: a skill in `~/dev/work/.tf` works for every project below it, as
  the shipped skills of `~/.tf` work everywhere;
* the priority: the nearest `.tf`, then the ones above, then the shipped skills. A custom skill
  extends, flavors or patches the shipped behavior; named like a shipped skill it replaces it;
* it cannot override the owner's approval before a `tf.md` edit, plan mode, one `tf` per session
  and the ban of a push to the default branch, nor the format of `tf.md`.

**A plain `AGENTS.md` or `CLAUDE.md`**, for short rules that always hold (code style, conventions,
commands), in every session and not only under `tf`. tf has no part in it: the agent loads them
itself from the folder it was started in and from the folders above. `CLAUDE.md` is read by Claude
Code, `AGENTS.md` by the other agents (Codex and others); keep one and import it from the other
(`@AGENTS.md` in `CLAUDE.md`). They sit in the project folder, not in `.tf`. The installer adds its
own lines to `~/CLAUDE.md` and `~/AGENTS.md`; write yours above or below them.

Rule of thumb: always on and short, `AGENTS.md` or `CLAUDE.md`; a procedure for a step of `tf`, a
custom skill.

## Update

```bash
tf update
```

Works from any folder. It builds the latest cli from the repository and replaces `skill/`, `bin/tf`
and `VERSION` of `~/.tf`, makes sure the skill links exist and prints
every file it touched and the version change (`VERSION` is rewritten only when the version moved).
It never touches `tf.md` or `.worktrees`. Needs `git` and `cargo`. Without `tf` on the PATH, run the
installer again:

```bash
curl -fsSL https://raw.githubusercontent.com/blitzarx1/tf/main/install.sh | bash
```

## Files

| File | What |
|---|---|
| `tf.md` | Your tasks |
| `skill/base.md` | The format, the states and the links (tf's; replaced by updates) |
| `skill/AGENTS.md` | Points the agent to `skill/base.md` and `tf.md` |
| `skill/SKILL.md` | The `tf` skill, the original: the commands and the shared rules; `~/.claude/skills/tf` and `~/.agents/skills/tf` link to it |
| `skill/tf-task/`, `tf-job/`, `tf-followup/`, `tf-update/` | The skills `tf` loads for a task, a job, closing and follow-ups, and `tf update`; each is linked next to `tf` in the skills folders |
| `VERSION` | Installed tf version: the release tag, then the commit hash (written by the installer and `tf update`) |
| `bin/tf` | The cli, built by the installer from `cli/` of the repository |
