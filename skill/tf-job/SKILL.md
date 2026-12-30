---
name: tf-job
description: Create and run a job (`!job`) of tf.md of the nearest .tf (`tf -j <ref>`, or a task that has it as a `<` link). Loaded by the tf skill.
---

# tf-job

Rule numbers refer to the numbered rules of the skill `tf` (rules 6 and 8 are in `tf-followup`).

## Create a job

Custom skills (rule 11 of `tf`) may add steps to creating and running a job. They are discovered
first: if `tf skills` was not run in this session yet, run it now, before plan mode; the plan names
the custom skills it applies, or says none was found.

A job is written as `[todo]` with the type `!job` right after its id, in the last group of the file, when the owner or the agent proposes it and the owner approves
(`base.md`, `## jobs`, and rule 2): `tf new <title> --agent --job -d -` does it. The owner may also write one
in the window `new task` of the live page. The plan that creates it says which kind it is; approving the
plan approves the kind.

Prefer a script job for a mechanical, repeatable step: it is deterministic and saves tokens. Keep
`job.py` plain and readable, working on local files with no service of its own.

* an agent job: the description holds the instructions and the agent does the work from them, as
  it sees fit. Nothing else is created;
* a script job: the work is scripted so that any agent runs it the same way. Create the folder
  `.tf/.jobs/<job id>/` in the `.tf` whose `tf.md` holds the job, with:
  * `job.py`: a simple Python script that gets the job done. It takes the parameters of the job as
    arguments; it is a dry run by default and writes only with `--apply`;
  * `requirements.txt`: the pinned versions of what the script imports;
  * `.venv/`: built from `requirements.txt` (`python3 -m venv .venv`, then
    `.venv/bin/pip install -r requirements.txt`). It is never committed.

  Run the script once as a dry run and check the result before the job is recorded. The description
  of the job says what the script does, names `job.py` and lists the parameters.

## Run a job (`-j <ref>`)

6. Run a job (`-j <ref>`): the job is a task of the type `!job` (`tf list --type job`); read its description and the `A:` and `C:` notes.
   Take the values of its parameters from the text the owner gave after the job's reference, and
   ask the owner explicitly for every parameter that has no value and no default. Plan (plan mode,
   rule 3) the run, naming the kind of the job and the parameter values, ask about anything else
   left open (a job starts in the folder of its first project chip), and run it after the owner
   approves the plan.

   First look for `.tf/.jobs/<job id>/job.py` in the `.tf` that holds the job:

   * there is none: an agent job. Do the work from the description as it sees fit, and refine the
     instructions the run showed to be wrong or missing, the parameter list included. A job with no
     instructions yet is drafted by its first run. If the description names `job.py` but the file
     is missing (a fresh clone, a deleted folder), the job is a script job that lost its script:
     stop and report, and never do the job by hand;
   * there is one: a script job. Do no work yourself: only get the parameters and start the
     script with them as arguments, from the folder of the job, with `.venv/bin/python job.py`.
     Build the venv from `requirements.txt` first when it is missing. Never activate the venv: an
     activation does not survive between the commands of an agent. Pass `--apply` only when the
     plan names the writing run and the owner approved it; otherwise it is a dry run. The cli will
     start the script instead (task 1796916241). When the script fails, report it and stop: the job
     is never done by hand, and the fix of the script is a task. The description of a script job is
     not rewritten after a run: the script is what gets refined.

   The plan has asked how the session ends, with the options of rule 8 of `tf-followup` and "record the run" in
   place of "close". After the run report, and do that end as its rule 5 says, or ask again when it no longer fits.

   Then raise the run counter `#<runs>` of the job by one (a job that has never
   run gets `#1`), put the refined instructions of an agent job in its description and a short `A:`
   note of the run (commit hash if any, and the option chosen) inside the fold, then commit and
   push and merge as chosen (rule 10). The job stays `[todo]` where it is. The session
   belongs to the job (rules 6 and 7).

A task that has a job as a `<` link is worked by running that job (as above, in the plan of the
task, with the parameter values from the task's description), before the task's own work. The job is not
closed and does not hold the task open.

After the push of the session branch give the merge request link as `tf-task` says (section "After the push").
