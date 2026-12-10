---
name: tf-task
description: Work a question, task or bug item of tf.md of the nearest .tf picked by `tf` (type q, no type, or type j being worked as a task). Loaded by the tf skill.
---

# tf-task

Rule numbers refer to the numbered rules of the skill `tf` (rules 6 and 8 are in `tf-followup`).

## Question (type `q`)

2. Question (type `q`): investigate and answer in chat, without changing the project. Then
   ask (rule 2) to record the answer; on approval add an `A : ` field with the short
   answer, mark the item `[x]` and move it to the top of `# done`.

## Task or job (no type, or type `j`)

3. Task or job (no type, or type `j`; find the root cause of a bug first): its `D : `
   and `C : ` fields are the spec (`A : ` holds earlier agent notes). Project files are
   changed only as `## projects` says: on a feature branch in the project folder, or in the
   task's worktree folder (which project or projects it needs, from its `project :` or the spec,
   and which of the two ways applies, is part of the plan).
   Plan (plan mode, rule 3) the implementation and ask about anything they leave open;
   implement only after the owner approves the plan. For a job, doing the work includes
   drafting or refining its `J : ` instructions so the next run can follow them. A task
   created by `tf <description>` is worked the same way once written; its spec is the `D : ` that
   command wrote.

## After the push

After the feature branch is pushed, give the owner the link to create the merge request by hand,
in chat and in the `A : ` summary. Build it from `git remote get-url origin` (ssh or https form) and
the pushed branch:

* GitHub: `https://github.com/<owner>/<repo>/compare/<branch>?expand=1`
* GitLab: `https://<host>/<group>/<project>/-/merge_requests/new?merge_request[source_branch]=<branch>`

For another host say that no link could be built. The agent does not open the merge request itself.

When the work is finished and verified, load `tf-followup` to report and close.
