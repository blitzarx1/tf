---
name: tf-job
description: Run a job from the "# jobs" section of tf.md of the nearest .tf (`tf -j <ref>`). Loaded by the tf skill.
---

# tf-job

Rule numbers refer to the numbered rules of the skill `tf` (rules 6 and 8 are in `tf-followup`).

## Run a job (`-j <ref>`)

6. Run a job (`-j <ref>`): the job is in `# jobs`; read its `J : ` and the `A : ` and `C : `
   notes. Take the values of its parameters from the text the owner gave after the job's
   reference, and ask the owner explicitly for every parameter that has no value and no
   default. Plan (plan mode, rule 3) the run, naming the parameter values, ask about anything
   else left open (a job starts in the folder of its `project :`), run it after the owner approves
   the plan, and refine the instructions
   the run showed to be wrong or missing, the parameter list included.
   Then, as in `tf-followup`, report and offer the options of rule 8, with "record the run" in
   place of "close".

   Only after the answer, raise the job's `[<n>]` by one, put the refined instructions in
   `J : ` and a short `A : ` note of the run (commit hash if any, and the option chosen),
   then commit and push as chosen (to the feature branch, rule 10). The job stays where it
   is. The session belongs to the job (rules 6 and 7).

After the push of a feature branch give the merge request link as `tf-task` says (section "After the push").
