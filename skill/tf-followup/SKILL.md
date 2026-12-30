---
name: tf-followup
description: Close a finished task of tf.md of the nearest .tf (pic `[done]`), ask how the session ends (close, commit, push), and handle every later owner message of the session as a follow-up. Loaded by the tf skill.
---

# tf-followup

Rule numbers refer to the numbered rules of the skill `tf` (rules 6 and 8 are in `tf-followup`).

## Closing

Custom skills (rule 11 of `tf`) may refine the closing and the push (for example how the merge
request is made); the options of rule 8 and rule 10 stay. Check that they were discovered in this
session (`tf skills`); if not, do it before the report.

5. When the work is finished and verified, do not touch `tf.md` yet: the owner may be
   writing in it. Report in chat and ask with the options of rule 8 (close the task, commit,
   push, and their combinations): on the live page or in the terminal, the owner picks one. Run `tf deps -r <id>` first
   and name in the report the tasks that the close unblocks (`## deps` of `tf`).

   Only after the answer (an option or the owner's own words), commit the work when that is
   chosen (one commit for each task: its title is the title of the task, and its description is the seed of the message), then turn the pic of the task to `[done]` (with `tf done <id> --commit <ref>` when the cli is there, run in the repository of the commit, with a `--commit` for each commit of the task and none when nothing was committed: it also writes the id of this session as the session chip of the task, and the commits beside it; a task is
   closed only when all its `<` tasks are `[done]`), add a short `A:` summary (commit hash if any, and
   which option the owner chose) inside the fold, and move the task to the top of the `[done]` group,
   then commit the `tf.md`, push and merge as chosen (rule 10). Right after every push give
   the link to create the merge request, in the same reply and in the `A:` note, as `tf-task`
   says in `## After the push`; never cut the push output so that the link is lost. A job (`!job`) is never closed: it
   stays in its group, its counter `#<runs>` goes up by one (a job worked the first time gets
   `#1`). Each task of the deps is closed on its own, with its own `A:`; when the deps were cut
   short, the goal stays open. With a live session (rule 12 of `tf`) send `tf session update
   <goal> <id> done` for each task closed. `tf session end <goal>` is the very last action, when
   everything the owner chose is done: the commits, the pushes, the merge and the deploy (rule 8,
   Deploy). Until then the page shows the session as running, for it is. The owner goes on with a task that
   stays open from the card of the session. Later follow-ups (rule 6) keep the last choice unless the owner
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
   run, after a follow-up), report in chat first, then ask once with `AskUserQuestion`, so that one
   answer settles everything. It is one question, with no `multiSelect` and with the header `End
   session`, exactly: by it the live shows the question on the session card, where the owner picks an
   option or writes what to do, as in the terminal. The text of the question says in a line or two
   what is finished. Build the options from the context and what was done, never from a fixed
   template: each is a whole combination of the independent actions that apply here (record the item in
   `tf.md`: close, run, follow-up note; commit; push; each per repository when several changed). The
   tool takes two to four: give the sensible ones, the smallest first (`close`, `close and commit`,
   `close, commit and push to <branch>`), and name in the text of the question what else can be asked for in
   the owner's own words (doing nothing more is always one). Say in one line of the report what was
   left out as impossible and why (not a git repository, no changes, no remote, nothing to merge).
   Every push option names its branch and is followed by the merge request link. When a branch is
   ready to land, offer `close, commit, push, merge into <default> and push` too, naming the default
   branch (rule 10): it is the owner's choice and never the agent's default. When the project has settings
   (`tf-<project>-settings`, a custom skill), what is `never` there is in no option.

   **Deploy.** When the project has a deploy, one of the options always has it. A deploy is what makes the
   finished work run on the setup of the owner or of the users. What it is depends on the project; look for
   it in this order and take the first that says it:

   1. a custom skill (rule 11 of `tf`): first the deploy commands of `tf-<project>-settings`, then any other;
   2. `## deploy` in the `AGENTS.md` or the `CLAUDE.md` of the project;
   3. the project itself: its README, its scripts, its CI. What you worked out so is your own finding: say
      so in the description of the option, and offer to write it down (`tf config deploy-commands -`).

   With none, say in one line of the report that no deploy was found. The option is a whole combination, as
   any other: it holds what the deploy needs before it (`close, commit, push, merge into main and push,
   deploy`), and its description names the commands and what they interrupt. When the four options of the
   tool are not enough, leave out a smaller one and name it in the text of the question. The deploy comes
   after the close and the pushes, and before `tf session end`, also when it restarts the live: a running
   session is stored and is there again after the restart. Report its output. A deploy that fails is said
   so, and the task stays closed; end the session when nothing more is tried.

   **Danger.** The label of an option that deserves care starts with a mark, in the terminal and on the
   page, where it is a coloured badge:

   * `[warning]`: a merge into the default branch and its push;
   * `[danger]`: a deploy.

   An option with several actions has the strongest mark, once: `[danger] close, commit, push, merge into
   main and push, deploy`. Mark another action the same way when it is as hard to take back. An option that
   needs no care has no mark.

   After the answer do all the chosen actions and nothing else; never leave an action of an option
   for a later question. Words of the owner's own are an instruction: do what they say; when they ask
   for more work, do it, verify it, report and ask again. They choose a push or a merge to the default
   branch only when they say so (rule 10). An answer that settles nothing (`later`) closes nothing.
   Without the tool, give the same options as a numbered list in chat.
