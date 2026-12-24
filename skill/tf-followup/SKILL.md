---
name: tf-followup
description: Close a finished task of tf.md of the nearest .tf (pic `[done]`), offer the numbered options (close, commit, push), and handle every later owner message of the session as a follow-up. Loaded by the tf skill.
---

# tf-followup

Rule numbers refer to the numbered rules of the skill `tf` (rules 6 and 8 are in `tf-followup`).

## Closing

Custom skills (rule 11 of `tf`) may refine the closing and the push (for example how the merge
request is made); the options of rule 8 and rule 10 stay. Check that they were discovered in this
session (`tf skills`); if not, do it before the report.

5. When the work is finished and verified, do not touch `tf.md` yet: the owner may be
   writing in it. Report in chat and offer the options of rule 8 (close the task, commit,
   push, and their combinations), so the owner answers with digits. Run `tf deps -r <id>` first
   and name in the report the tasks that the close unblocks (`## deps` of `tf`).

   Only after the answer (digits or the options' words), turn the pic of the task to `[done]` (with `tf done <id>` when the cli is there, which also writes the id of this session as the session chip of the task; a task is
   closed only when all its `<` tasks are `[done]`), add a short `A:` summary (commit hash if any, and
   which option the owner chose) inside the fold, and move the task to the top of the `[done]` group,
   then commit, push and merge as chosen (rule 10). Right after every push give
   the link to create the merge request, in the same reply and in the `A:` note, as `tf-task`
   says in `## After the push`; never cut the push output so that the link is lost. A `[job]` job is never closed: it
   stays in its group, its counter `#<runs>` goes up by one (a job worked the first time gets
   `#1`). Each task of the deps is closed on its own, with its own `A:`; when the deps were cut
   short, the goal stays open. With a live session (rule 12 of `tf`) send `tf session update
   <goal> <id> done` for each task closed, and `tf session end <goal>` when the last is. Later follow-ups (rule 6) keep the last choice unless the owner
   says otherwise.

## Rules

6. Session follow-ups: a later owner message that is about a task already worked in the session
   (rule 7 of `tf` decides what a message is) is a follow-up, and its outcome is appended as a new
   `A: Follow-up: ...` note on that task (it stays `[done]`; never `C:`). With several tasks worked, the
   follow-up goes to the item it concerns; ask if it is unclear. Write it for a human reader:

   * the first line is the outcome in one sentence; details follow in short paragraphs, a blank
     line between them;
   * names, paths and commands in single backticks; multi-line code or output in a fenced block;
   * several changes or steps as a list or an enumeration, not a long run of prose.

   * a last, separate paragraph `Deploy: ...` and/or `Note: ...`, only when needed. Deploy is meant
     broadly: whatever the owner must do to make the change take effect and be visible and working
     for the end user (build and release, restart a service or editor, upgrade or reload a
     package, run the installer or a migration, rebuild a library, clear a cache), not just a
     release to prod or test. `Note:` is anything non-obvious the owner should know. If the steps
     are obvious or there are none, leave the paragraph out. The same goes for the `A:` summary
     of a closed item.

   ```
   A: Follow-up: the installer now prints a status per destination.

      Statuses:

      * `created`
      * `updated`
      * `unchanged`, the copy is skipped

      Committed in 3352895.

      Deploy: run the install one-liner to get the new output.
   ```

8. Options: whenever the owner has to choose what happens next (closing a task, recording a job
   run, after a follow-up), build the numbered list from the context and
   what was done, never from a fixed template, and present it once, in one message, so that one
   answer with digits settles everything. Enumerate every sensible combination of the independent
   actions that apply here: record the item in `tf.md` (close, run, follow-up note),
   commit, push, each commit and push per repository when several changed, and doing nothing
   more. Leave out what is impossible, and say in one line what was left out and why (not a git
   repository, no changes, no remote, nothing to record). Several digits
   may be answered (`1,3`). After the answer do all the chosen actions and nothing else; never
   leave an action of the list for a later question. The three-way
   `close` / `close and commit` / `close, commit and push` is only the minimal case. Every push
   option names its branch (`push to <branch>`) and is followed by the merge request link. When a
   branch is ready to land, offer `merge into <default> and push` too, naming the default branch
   (rule 10): it is the owner's choice and never the agent's default. Say in the "left out" line
   what was left out and why (a merge option: no remote, nothing to merge).
