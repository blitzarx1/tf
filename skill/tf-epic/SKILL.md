---
name: tf-epic
description: Plan the split of an epic (type e) of tasks.tfmd of the nearest .tf into tasks. Loaded by the tf skill.
---

# tf-epic

Rule numbers refer to the numbered rules of the skill `tf` (rules 6 and 8 are in `tf-followup`).

## Epic (type `e`, state `[ ]`, no task tagged `e<id>` yet)

4. Epic (type `e`, state `[ ]`, no task tagged `e<id>` yet): plan (plan mode, rule 3) a
   split into tasks instead of an implementation. Only such an epic is split by the agent;
   if tasks tagged with its id exist, it is already split: its header must read `[<n>]`
   (`<n>` is the number of its tasks); go on as step 1 of `tf` says. In plan mode, investigate first,
   then ask the owner about everything the split depends on (scope, approach choices,
   granularity) before writing it. After approval of the split, ask for the approval to write
   it (rule 2) with the options of rule 8, with "write the split" in place of "close".

   On the answer:

   * the epic stays in `# todo` as `- [<n>] <title>` with its `D : `, an id and `; e`,
     `<n>` being the number of new tasks; if it has no id, create one as `## task header`
     says;
   * put the new tasks in `# todo` right below it, in the same `tasks.tfmd` (a task whose project has
     its own `.tf` stays here; the owner moves it if needed), each with its own id created as
     `## task header` says, tagged `e<epic id>` plus the epic's own tags; add an `A : ` to
     the epic listing them.

   The owner can also split any task by hand (`C-c C-s` in the editor), which turns it
   into an epic of the same shape.

## After the push

The tasks of the epic are worked as `tf-task` says, which gives the merge request link after each
push. Give the link also when a branch with the split itself is pushed, built the same way.
