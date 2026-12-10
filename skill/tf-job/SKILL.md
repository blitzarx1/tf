---
name: tf-job
description: Run a 🔁 job of tf.md of the nearest .tf (`tf -j <ref>`, or a task that has it as a `<` link). Loaded by the tf skill.
---

# tf-job

Rule numbers refer to the numbered rules of the skill `tf` (rules 6 and 8 are in `tf-followup`).

## Run a job (`-j <ref>`)

6. Run a job (`-j <ref>`): the job is a 🔁 task; read its description (the instructions) and the `A:` and
   `C:` notes. Take the values of its parameters from the text the owner gave after the job's
   reference, and ask the owner explicitly for every parameter that has no value and no
   default. Plan (plan mode, rule 3) the run, naming the parameter values, ask about anything
   else left open (a job starts in the folder of its first project chip), run it after the owner
   approves the plan, and refine the instructions the run showed to be wrong or missing, the
   parameter list included. A job with no instructions yet is drafted by its first run.
   Then, as in `tf-followup`, report and offer the options of rule 8, with "record the run" in
   place of "close".

   Only after the answer, raise the run counter `#<runs>` of the job by one (a job that has never
   run gets `#1`), put the refined instructions in its description and a short `A:` note of the run
   (commit hash if any, and the option chosen) inside the fold, then commit and push as chosen
   (to the feature branch, rule 10). The job stays 🔁 where it is. The session belongs to the job
   (rules 6 and 7).

A task that has a job as a `<` link is worked by running that job (as above, in the plan of the
task, with the parameter values from the task's description), before the task's own work. The job is not
closed and does not hold the task open.

After the push of a feature branch give the merge request link as `tf-task` says (section "After the push").
