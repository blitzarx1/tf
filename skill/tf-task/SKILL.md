---
name: tf-task
description: Work a question (`!question`), a draft (`[draft]`), a task or a bug (`!bug`) of tf.md of the nearest .tf picked by `tf <n>`, with the open tasks it is blocked by. Loaded by the tf skill.
---

# tf-task

Rule numbers refer to the numbered rules of the skill `tf` (rules 6 and 8 are in `tf-followup`).

## Question (`!question`)

2. Question (`!question`): investigate and answer in chat, without changing the project. Then
   ask (rule 2) to record the answer; on approval add an `A:` note with the short
   answer, turn the pic to `[done]` and move the task to the top of the `[done]` group.

## Task or bug (`!bug`)

Custom skills (rule 11 of `tf`) apply to the plan, to writing the task and to the branch. They
are discovered first: if `tf skills` was not run in this session yet, run it now, before plan mode
and before reading the code; the plan names the custom skills it applies, or says none was found.

3. Task or bug (`!bug`; find its root cause first, and name it in the plan before the fix, with
   the task whose work caused it, which the bug gets as `^<id>`, or say that none did): its
   description and its `C:` are the spec (`A:` holds earlier agent notes). Project files are
   changed only as `## projects` says: on the session branch in the project folder, or, only when
   the task spans several repositories, in the task's
   worktree folder (which project or projects it needs, from its project chips or the spec, and
   which of the two ways applies, is part of the plan). With one project whose working tree has
   uncommitted changes and no session branch yet, ask the owner in the plan (`AskUserQuestion` in plan mode) what to do with
   them, giving the options of `## projects`; never decide it, and never touch them before the
   answer.
   Run `tf deps <id>` and `tf deps -r <id>` first (`## deps` of `tf`): the plan names what comes
   before the task and what the task affects. Then widen the context by the levels of rule 1 of
   `tf`, from `tf context <id>` outwards, and stop at the first level that is enough. For a finished task
   the work builds on or changes, `tf work <id>` names the files before you search the code for them.
   Plan (plan mode, rule 3) the implementation and ask about anything it leaves open (rule 13 of
   `tf`: the tasks the plan derives go to the live page with `tf plan`, the questions with
   `AskUserQuestion`, always with options);
   read the tasks the owner picked (`tf session picked`) and start the live session with them (rule 12 of
   `tf`) before plan mode; implement only after the owner approves the plan. The plan covers the open tasks behind the
   task as the skill `tf` says (`## deps`): the order, any `[rip]` task, any `[backlog]` task it promotes, a
   job it runs, and where it proposes to stop. It ends with `## End`, how the session ends as the owner chose (`tf-followup`, rule 8), and the list `## Steps` (rule 13 of `tf`). Implement them in that order and close each as
   `tf-followup` says. A task created by `tf <description>` is worked the same way once written;
   its spec is the description that command wrote.

## Draft (`[draft]`)

A draft is a task the owner typed (`tf new` without `--agent`, or the window `new task` of the live page): its
words are raw, and its links and projects were not looked at. It has no tags but the ones the owner gave, which stay. A draft the owner groomed on the page is a `[todo]` already,
with an `A:` note that has the original wording: it is worked as any task. A draft is worked as a task above, and
the first step of its plan, before the code is read, is the preparation. It starts with `tf plan groomed <goal>`
(rule 13 of `tf`): the grooming of the live already made a title, a description, tags and links of the draft, and
they are in the plan. Check them by the points below, send only what you change, and do all of it yourself for a
draft that was not groomed:

* the title and the description, reworked: a draft is typed in a hurry, so the plan shows a clear
  title (one sentence, lowercase start, at most 50 characters) and a description that says what is wanted and why, in
  full. They say what the owner said, better: nothing is added that the owner did not ask for, and
  what is unclear is a question of the plan, not a guess. The lines of its images
  (`![<name>](images/<file>)`) stay as they are; open the files, they are a part of what the owner said. A draft often has only one of the two: a
  description is made from a long title, which gets short, and a title that says nothing is made
  from the description;
* the first mapping, never left out: the tags, chosen as `base.md`, `## tags` says: areas, not trees, the existing tags as the
  vocabulary with their descriptions (`tf tags`), a new tag named as new and described in the plan; a
  link of the task is a hint only, and so is what `tf plan guess <goal>` prints (rule 13 of `tf`);
* the links of the first mapping, both ways: what blocks the task (`--after`) and what it unblocks
  (`--before`), and for a bug what caused it (`--cause`), found by the search of rule 9, each with its reason; and the projects the agent
  spots. When nothing is found the plan says what was searched. The mapping is a start: the
  planning that follows may change it or add to it;
* the agent sends what it changed to the live page at once, the whole rework of that draft (rule 13 of `tf`), so that the draft stands in
  its tree while the planning goes on, and sends it again, in full, when the planning changes it:

  ```
      tf plan prepare <goal> <id> --title "<title>" -t <tag>... --after <id>... -d - <<'EOF'
      <description>
      EOF
  ```

* the plan shows the title, the description, the tags and the links as they stand; approving the
  plan approves them (rule 2). `tf plan commit <goal>`, the first action after the approval, writes
  them, turns the draft to `[todo]` and keeps the original title and description in an `A:` note by
  itself (never copy them by hand). With no live view the agent runs `tf prepare <id>` with the same
  options instead. A project chip is written by hand after it. A plan that is discarded leaves the
  draft as it was.

The type of a draft (`!bug`, `!question`) is kept when the plan says no other. A draft with no type
that is a question by the owner's wording gets `!question` (`-q`): ask. A draft whose words describe
something that works wrong is a bug: the plan says so, and it gets `!bug` (`--bug`).

## After the push

After the session branch is pushed, give the owner the link to create the merge request by hand,
in chat and in the `A:` summary. Build it from `git remote get-url origin` (ssh or https form) and
the pushed branch:

* GitHub: `https://github.com/<owner>/<repo>/compare/<branch>?expand=1`
* GitLab: `https://<host>/<group>/<project>/-/merge_requests/new?merge_request[source_branch]=<branch>`

For another host say that no link could be built. The agent does not open the merge request itself, unless a custom skill (rule 11) says how, for
the repositories it names.

When the work is finished and verified, load `tf-followup` to report and to end the session as the plan says.
