---
name: tf
description: Work the task file of the nearest .tf (walking up from the current directory, else $HOME/.tf). Use when the owner types "tf" (take the first open item under "# todo" and work it; "-t <ref>" works the todo item with that id or description instead, "-j <ref>" runs the job from "# jobs" with that id or description), "tf <n>" (plan and work the first n open items together), "tf <description>" (create a new task from the words and work it in one go) or "tf update".
---

# tf

Read `$HOME/.tf/skill/base.md` (the format, tags and types) and the `tasks.tfmd` of the nearest
`.tf` (rule 1) from disk before acting. A command is typed by the owner and run by the agent. The
work of each kind of item is described in its own skill, which you load with the Skill tool when
step 1 below sends you there: `tf-task` (questions, tasks, bugs), `tf-epic`, `tf-job`,
`tf-followup` (closing, follow-ups, options), `tf-update`.

Plans are made in plan mode (rule 3), also in auto mode.

## rules

Rules for every command. The numbers are kept; rules 6 and 8 are in `tf-followup`.

1. The service files of tf (skills, `base.md`, `VERSION`, `update.sh`, `.worktrees`) are always in
   `$HOME/.tf`. The task file is the `tasks.tfmd` of the nearest `.tf`: the first `.tf/tasks.tfmd`
   found walking up from the current directory (a project's own `.tf`, or `$HOME/.tf` for a
   folder with none above it); outside `$HOME`, `$HOME/.tf/tasks.tfmd`. Never search below the
   current directory. Tell the owner which `tasks.tfmd` you work. Read `base.md` and that
   `tasks.tfmd` from disk, even if you read them earlier in the session: the owner edits them
   between commands, so a remembered state is stale. Load `tasks.tfmd` in full (all sections)
   into context, so you know all the tasks and jobs while working the current one.

2. Touch only the items the command works on. Keep the owner's wording and the other items as they
   are; reflow only to stay within the format. Never cancel an item (`~~...~~`) yourself.
   Edit a `tasks.tfmd` only after the owner explicitly approves that edit, since the owner may
   be writing in it: say what you are about to write and wait for the answer. An approved plan is
   not that approval. In the session of a task, the options chosen as rule 8 says cover the
   follow-ups on it.

3. Every execution plan (the plans of `tf-task`, `tf-epic` and `tf-job`, the plan of `tf <n>`) is made in plan mode
   (Claude Code: `EnterPlanMode`), even if the session is in auto mode or another permission
   mode: enter it before investigating, and leave it only when the owner approves the plan. Never
   write the plan in chat instead. An agent without plan mode states the plan and waits for
   approval.

4. If the owner types `tf <something>` that is not `update`, a number `<n>`, or a `-t`/`-j` flag,
   it is the description of a new task: work it as `tf <description>` says. If nothing follows
   `tf` that makes sense as a description, say so and list the built-ins.

5. Flags `-t <ref>` and `-j <ref>` of `tf` pick an item instead of the first open one. `<ref>` is
   a task or job id, or natural-language words. An id matches exactly; words are matched against
   the titles and descriptions of the candidates (`-t`: open items of `# todo`; `-j`: items of
   `# jobs`). Name the one match in the plan; if several or none match, ask. They don't combine
   with `tf <n>` or `tf <description>` (say so). The text after `-j` may also hold
   the parameter values of the job in natural language (`tf -j release notes for version 2.1`):
   the words that name the job are the reference, the rest are the values; if the split is
   unclear, ask.

7. One `tf` per session: if a `tf` command already ran in this
   session, decline a new one. Warn the owner that this breaks the session-per-task flow, name
   the task of the session, and ask them to start a fresh session (`/clear` or a new one) and
   type `tf` there. Don't work the next item; you can't clear your own context. Exception: if
   the session's last `tf` split an epic or worked a task tagged `e<id>`, a new `tf` is allowed
   when the item it picks is that epic or another task of it; any other item is declined as
   above.

9. Links: before planning a task (`tf-task`, `tf-epic`, `tf-job`, and every item of `tf <n>`), read the
   tasks its `L : ` links to (by id, in any section of the loaded `tasks.tfmd`, or of a `.tf` below its home folder; a link
   to an id that is not found is skipped) to expand the context. While analysing and planning, if
   other tasks are clearly connected to it, advise the owner to link them in the plan; the
   link is written after approval (rule 2).

10. Pushes: never push to the default branch of a repository (`main`, `master`, or what
    `origin/HEAD` points to), and never force-push it. A push goes only to a feature branch
    (`## projects`, Branches). Exception: the task's `D : ` or `C : ` explicitly requires a push to
    the default branch; then the plan and the option label name it. An approved plan or an earlier
    choice of "push" is not that requirement.


## commands

### `tf [-t <ref>] [-j <ref>]`

Work the first open item of `# todo`, or the one `-t` names (rule 5), or run the job `-j` names.

1. Take the first item under `# todo` that is still `[ ]` or `[<n>]` (not done, not struck
   through) and not blank (skip empty placeholders); with `-t`, the open item of `# todo`
   that `<ref>` names. With `-j`, go to `tf-job` instead. Never pick from `# backlog` or
   `# jobs` otherwise. If no open item is left in `# todo`, say so and stop. Every open item
   of the loaded `tasks.tfmd` counts; there is no filter by the current folder. A split
   epic `[<n>]` is not worked itself:

   * if some of its tasks (tagged `e<id>`) are open in `# todo`, ask the owner whether
     you may proceed with the first of them, and on yes work that task as `tf-task`
     says; on no, stop;
   * if none of its tasks is open (all are done or cancelled), ask whether to close it
     (`[x]`, an `A : ` summary, top of `# done`);
   * otherwise do nothing for it and take the next open item.

Then, by the kind of item:

* question (type `q`) or task or job (no type, or type `j`): load `tf-task`;
* epic (type `e`, state `[ ]`, no task tagged `e<id>` yet): load `tf-epic`;
* `-j <ref>`: load `tf-job`;
* when the work is finished: load `tf-followup`, it closes the item and handles later messages.

### `tf <n>`

Work the first `<n>` open items of `# todo` together (`tf` is `tf 1`). Pick them as step 1
of `tf` does, counting open tasks, not epics: a split epic is asked about once, as there, and
its open tasks are the items; if fewer are open, take those and say so.

1. Questions among them: answer in the same reply and close them as `tf-task` and `tf-followup` say.
2. Tasks, jobs and epics: one plan (plan mode, rule 3) for all of them, with a
   section per item in `# todo` order, plus what they share (common files, an order forced by
   dependencies, conflicts between their specs). Ask all open questions at once. Epics get
   their split into tasks, as `tf-epic` describes.
3. After the owner approves the plan once, implement the items one by one. Close each
   (`tf-followup`) as soon as it is finished and verified.
4. If an item gets blocked midway, stop there and report it; leave it and the items after
   it open.

Questions, tasks, jobs and epics are worked as `tf-task`, `tf-job` and `tf-epic` say; each item is
closed as `tf-followup` says.

### `tf <description>`

Create a task from the owner's words and work it in one go. The description is natural language
(not a number, not `update`, not starting with `-t`/`-j`); rule 7 applies (one `tf` per session).
The new task is not picked from `# todo`; it is made by this command.

1. Read `base.md` and the nearest `tasks.tfmd` (rule 1). Read the tasks that look connected, and
   propose links in the plan (rule 9).
2. Enter plan mode (rule 3) and investigate. The first item of the plan is always "create the
   task": the title (one sentence, lowercase start, wrapped at 100 columns), the id (a unix
   timestamp, unique in the file), the type inferred from the words (`q` question, `e` epic, none
   for a task or bug; a job is not created this way) and `D : ` with the owner's words kept as
   they are. It also names the `.tf` that gets it and its `/ :` (`## projects`), and puts it at
   the end of `# todo`.
   The next items are the plan of the matching skill (`tf-task`, `tf-epic`).
3. The owner's approval of the plan is the approval to write that task (the exception to rule 2:
   the plan holds the exact text). After it, write the task first, then work it as `tf-task` or
   `tf-epic` say.
4. Close it as `tf-followup` says; until then it stays in `# todo`.

### `tf update`

Update tf itself: load `tf-update`.
