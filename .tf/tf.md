# todo

- [ ] `tf-ts-mode` for the new format
  - id       : 1796901679
  - tags     : format emacs

  **D :** The mode works on the same `markdown` grammar; the text it matches changes (task
          1796901673).

    * faces: the pics, a face per header line, the field labels with their pastel stripes;
    * indentation: 3 columns under a label; a paragraph indented 4 or more is flagged;
    * a task without an id is flagged as an error; the command for a new task always writes the id;
    * the fold: the `<summary>` is kept in step with the fields after `D:`, and a summary that
      differs is flagged;
    * commands: new task, change of state (it also moves the task to its group), worktree, `M-.` on
      an id chip and on a path chip; the priority commands are removed;
    * links: `C-c C-l` asks for `<` or `>` and writes the other end on the other task;
    * the weight of a task is shown next to its links;
    * the epic code (`tf-ts-mode--sync-epic`, `tf-ts-mode-split-epic`) is removed (task 1796901675).

  **L :**

    * 1796901673
    * 1796901675
    * 1796901676
--------------------------------

- [ ] migrate every `tf.md` under `~/` to the new format
  - id       : 1796901680
  - tags     : format

  **D :** Convert every task file under `~/` to the format of task 1796901673 with a script, as the
          migration to markdown was done (`~/.tf/migrate-md.py`, task 1796893624): a dry run by
          default, `--apply` to write. It is applied when the tasks tagged `format` are installed.

    The script:

    1. Finds every `.tf/tf.md` under the root (`~/` by default); skips the worktrees and the copies
       inside packages.
    2. Converts each file:
       * state, section and type to the pic: an open task of `# todo` is ⬜, of type `q` ❔; `[x]` is
         ✅; a cancelled task is 🪦, with the strikethrough around its title only; an open task of
         `# backlog` is 💤; a task of `# jobs` and any task of type `j` is 🔁, and the `[<n>]` of a
         job becomes `#<n>`; a split epic `[<n>]` is ⬜;
       * a wrapped title becomes one heading line;
       * the property lines become the header lines; the priority and the type are dropped;
       * a task without an id gets one: the time of the run, one second later for each next task, so
         that the ids stay unique;
       * a tag `e<id>` becomes a link: `>` to the epic on the task, `<` to the task on the epic;
       * an item of `L :` becomes a link: `<` on the task that held it, `>` on the other. The tasks
         written for this format list in `L :` the tasks they are blocked by; an older `L :` has no
         direction, so the dry run lists those links for the owner to check;
       * the body fields get the 3-column hang, and the fields after `D:` go inside a fold; the
         `J :` of a job becomes its `D:`, after the text of its `D :` if it has one;
       * the section headings and the separators are dropped; the order of the groups is kept.
    3. Verifies each result against its original: the same tasks, ids, states and field texts.
    4. With `--apply`, backs the originals up to `~/.tf-backup-<date>-<name>/` and writes.

    This is the third migration of the task files (local `.tf`, markdown, now this format), which is
    why the script becomes a job in task 1796901681.

  **L :**

    * 1796901678
    * 1796901679
--------------------------------

- [ ] two kinds of job: a script job with its script in `.tf/.jobs`, and an agent job
  - id       : 1796901682
  - tags     : jobs

  **D :** A job is not deterministic today: its instructions are read anew on every run, and the
          reading depends on the agent. A job that can be scripted becomes a script that any agent
          runs the same way.

    Decided:

    * there are two kinds of job: a script job is deterministic and has a script; an agent job is
      not, the agent does it relying only on the body of the job;
    * creating a script job produces its folder: `.tf/.jobs/<job id>/` with `job.py` (a simple
      Python script that gets the job done), `requirements.txt` and `.venv/`;
    * the folder lives in the `.tf` whose `tf.md` holds the job;
    * the venv is never committed: it is built on the first run from the pinned versions of
      `requirements.txt`, so nothing is installed into the system;
    * the kind is picked when the job is created, by the agent in plan mode, as for any other work:
      the plan says which kind, and approving the plan approves it;
    * to run a job the agent first looks for `.tf/.jobs/<job id>/job.py`; when there is none, the
      job is an agent job and the agent does it as it sees fit; when there is one, the agent only
      gets the required parameters from the owner and starts the script with them;
    * the script is started through the cli, by the owner and by the agent alike (task 1796916241);
      until the cli can do it the agent starts `.venv/bin/python job.py` itself. It does not
      activate the venv, because an activated venv does not survive between the commands of an
      agent;
    * a script that writes is a dry run by default and writes only with `--apply`;
    * when the script fails the agent reports it and never does the job by hand; the fix of the
      script is a task;
    * the `D:` of a script job says what the script does and lists its parameters; the script is
      what gets refined, not the `D:`.

    To decide in the plan:

    * what keeps a script job from being done by hand when its folder is missing (a fresh clone, a
      deleted folder): the task file does not say which kind a job is; proposed: the `D:` of a
      script job names `job.py`, and an agent that finds the name but no file stops and reports.

    Where the rules go: the skill `tf-job`. It exists and today only runs a job, so it is modified,
    not created:

    * a new section for creating a job: the kind, and for a script job its folder, with one verified
      dry run before the job is recorded;
    * the run section: the look for the script, the two ways from there, the parameters, and the
      rule for a failed script;
    * recording a run: one more in `#<runs>` and an `A:` note; the `D:` of a script job is not
      rewritten after a run;
    * `skill/base.md` keeps only the layout of `.tf/.jobs`.

    The first job to get a script is 1796901681.

  **L :**

    * 1796901678
--------------------------------

- [ ] convert the task files of a folder tree to the format of `base.md`
  - id       : 1796901681
  - type     : j
  - tags     : jobs

  **D :** The script of the migration (task 1796901680) becomes the first script job (task
          1796901682): it moves to `.tf/.jobs/1796901681/job.py`, with its `requirements.txt`, so
          that the next change of the format is one more run of this job and not one more script
          written from nothing.

  **J :** Convert the task files of a folder tree to the current format.

    Parameters:

    * `root`: the folder to search, default: `~/`
    * `apply`: write the result, default: no (dry run)

    Steps:

    1. Find every `.tf/tf.md` under `root`; skip the worktrees and the copies inside packages.
    2. Convert each file to the format of `base.md`.
    3. Verify each result against its original: the same tasks, ids, states and field texts.
    4. With `apply`, back the originals up to `~/.tf-backup-<date>-<name>/` and write.

  **L :**

    * 1796901680
    * 1796901682
--------------------------------

- [ ] can the cli replace the skills, or how do the two live together
  - id       : 1796916243
  - type     : q
  - tags     : cli

  **D :** From the first description of the cli (task 1796916239): "We can ship only cli, which has
          all the needed logic and scripts baked. User gets only `.tf/tf.md` after he runs
          `tf init`", and "think how cli co-lives with commands functionality, maybe one can be
          replaced with other".

    * what stays with the agent (the plan, the work, the notes) and what moves to the cli (reading,
      ordering and changing `tf.md`, running a script job);
    * whether the skills are baked into the binary and written by `tf init`, or stay files of
      `$HOME/.tf/skill`;
    * whether `install.sh` and `update.sh` stay scripts or become commands of the cli.
--------------------------------

- [ ] the cli starts in Rust: the binary `.tf/bin/tf` and the command `tf init`
  - id       : 1796916238
  - tags     : cli

  **D :** The first task of the cli (task 1796916239): the project, the place of the binary and one
          command that works from end to end.

    Decided:

    * the cli is written in Rust; this replaces the C with `flag.h` of the first description of the
      cli, and the Zig project that `cli/` holds today (untracked, the generated start only);
    * the binary is named `tf` and lives in `.tf/bin/tf`;
    * the first command is `tf init`: it creates the `.tf` folder of the current project. Inside a
      git repository the folder is created in the root of the repository, from whichever folder of
      it the command is started; outside one, in the current folder.

    To decide in the plan:

    * which `.tf` holds `bin/`; proposed: `$HOME/.tf/bin/tf`, because the service files of tf live
      only in `$HOME/.tf` and a project `.tf` has to exist before anything can be in it;
    * how the binary gets there and onto the `PATH`: `install.sh` and `update.sh` build it with
      `cargo` (every user needs the Rust toolchain) or fetch a released binary;
    * what `tf init` writes; proposed: only `.tf/tf.md`, from the template;
    * a `.tf` that exists already; proposed: nothing is written, the command says where the `.tf` is
      and fails;
    * `tf init --ignore` of the first description, which adds `.tf` to `.gitignore`: kept or
      dropped;
    * the root of a git worktree or of a submodule: its own root, as `git rev-parse --show-toplevel`
      gives it, or the root of the main repository.
--------------------------------

- [ ] the cli lists, filters and orders the tasks of `tf.md`
  - id       : 1796901684
  - tags     : cli

  **D :** Without sections the grouping of the tasks lives only in their order, which is fragile
          when a file is edited by hand. The cli gives the agent, the owner and the editor
          integrations one way to filter and order the tasks. It is the task that makes the cli read
          `tf.md`; the commands that change the file build on it.

    * `tf list` filters by state, project, tag, link and word pattern;
    * it orders by position in the file, id, weight and by the graph: what is ready, what is blocked
      and by which task;
    * the output names the file and the line of each task, so that an editor can jump to it;
    * the agent can ask the cli for the next task the graph gives instead of reading the whole file.

    The first description of the cli had these options; their names are settled in the plan:

    * `tf list [--backlog] [--regex <pattern>]` returns the list of task headers with the relative
      file path and the line number, to jump from vim or emacs;
    * `--backlog, -b` includes the backlog;
    * `--head-only, -h` shows only the task headers, `--title-only, -t` only the titles and
      `--id-only, -i` only the ids;
    * `--regex, -r <pattern>` filters the list by a pattern;
    * the example `tf list -hb -r auth` shows the headers, the backlog included, where `auth` is
      found in the header.

  **L :**

    * 1796916238
    * 1796901673
--------------------------------

- [ ] a linter and a formatter for `tf.md`
  - id       : 1796901683
  - tags     : cli

  **D :** The format of task 1796901673 has rules that are easy to break by hand. The formatter puts
          a file back in shape, and the linter reports what the formatter cannot fix.

    The formatter:

    * wraps at 100 columns and hangs the lines of a field at column 3;
    * orders the header lines and the links (`<` before `>`), puts the `\` at the end of every
      header line but the last, and orders the groups: ⬜ and ❔, then ✅ and 🪦, then 💤, then 🔁;
    * makes the `<summary>` of a fold match the fields inside it;
    * leaves the heading line alone: a title may pass the 100 columns, because a `##` heading cannot
      continue on the next line.

    The linter reports, and each of these is a violation that fails the run:

    * a task without an id: the id is required, and the formatter never invents one; it is written
      by whoever creates the task (the agent, `tf new`, the editor);
    * a paragraph indented 4 or more inside a field: it would turn into a code block;
    * a link that has only one end or names an id that does not exist, a cycle of links, and a
      duplicate id;
    * an unknown pic or a chip on the wrong header line, and a rip title that is not struck through.

    To decide in the plan:

    * where the two live; proposed: in the cli, as `tf fmt` and `tf lint`, so that the agent, the
      owner and the editors share one implementation;
    * when the linter runs; proposed: `tf` runs it before it picks a task and stops on a violation,
      and the editor runs it on save.

  **L :**

    * 1796901684

# done

- [x] new `tf.md` format: state pics, header lines of chips and hanging body fields
  - id       : 1796901673
  - tags     : format

  **D :** The task file stays GFM markdown, but a task is no longer a list item: it is a `##`
          heading with a state pic, up to three header lines of backticked chips and body fields
          that hang at column 3. This task holds the whole format and is its reference. The work is
          to write it into `skill/base.md`, the template `tf.md` and `README.md`; the other tasks
          tagged `format` bring the skills, the Emacs mode and the existing files to it.

    Layout:

    * the file is a flat list of tasks: no sections, no separators, no tables;
    * a task is a `##` heading, its header lines right under it, a blank line and the body; a blank
      line stands between tasks;
    * the file is wrapped at 100 columns, with spaces only and no trailing whitespace; the heading
      line is exempt, because a `##` heading cannot continue on the next line: a title is one line,
      however long.

    State: the pic that starts the heading, then a space and the title:

    * ⬜ open;
    * ❔ open question: it is answered, not implemented, and closes as ✅;
    * ✅ done;
    * 🪦 rip (was cancelled); its title is also struck through, with the `~~` around the title only:
      `## 🪦 ~~<title>~~`;
    * 💤 backlog: it waits for the owner;
    * 🔁 job: a job has this pic from the moment it is created, and never another.

    The pics replace the sections `# todo`, `# done`, `# backlog` and `# jobs` and the types `q`,
    `e` and `j`. The tasks stay grouped by state, in the order of the old sections: ⬜ and ❔ first,
    in the order of the owner's priority; then ✅ and 🪦, newest first; then 💤; then 🔁.

    Header: up to three lines under the heading. A chip is a value in backticks; a line holds one
    kind of property, and the lines go in this order:

    ```
        ## ⬜ <title>
        `<id>` `<tag>` `<tag>`\
        `/<path>` `/<path>`\
        `<<id>` `<<id>` `><id>`
    ```

    1. the id, then the tags. The id is required: every task has one, in every state, from the
       moment it is written, and a task without an id is a violation that the linter rejects (task
       1796901683). The id is a unix timestamp in seconds, unique in the file; it is recognised by
       being all digits, so a tag may not be all digits. A job has its run counter `#<runs>` right
       after the id, so a tag may not start with `#`; a job that has never run has no counter;
    2. the projects, each path with a leading `/`, relative to the home folder of the `.tf`;
    3. the links: first the tasks this task is blocked by (`<`), then the tasks it blocks (`>`).

    A line that has nothing to say is left out; the first one always exists. Every header line but
    the last ends with `\`, so that a preview keeps them on separate lines. A links line that passes
    100 columns continues on the next line, with no `\` between its parts.

    Links:

    * `<123` is "previous": task 123 is done first, and this task is blocked by it;
    * `>123` is "next": task 123 is done after, and this task blocks it;
    * a chain reads in the order of the work: in `123 > 345 > 857` the task 123 is done first and
      857 last;
    * every link has a direction and is written on both tasks: `>345` on task 123 means `<123` on
      task 345;
    * a task lists only its direct links; the deeper ones are reached through them;
    * the links replace `L :`, the tag `e<id>` and the epics; nothing else ties tasks together, and
      there is no priority: the graph of links orders the work (task 1796901675).

    Body:

    * a field starts at column 0 with `D: `, `C: ` or `A: `, and everything that belongs to it hangs
      at column 3, under the value; paragraphs, lists and fenced blocks are ordinary markdown there.
      The hang is 3 columns on purpose: markdown reads a paragraph indented 4 or more as a code
      block, which is why the label is `D: ` and not `D : `;
    * `D:` is the description, `C:` the owner's comment and `A:` the agent's note; there is no
      `J :`, the instructions of a job are its `D:`;
    * `D:` is always in the open. The fields after it are wrapped in a `<details>` fold, and its
      `<summary>` names them in order, as in `C · A · A`; the blank line after the `<summary>` line
      and the one before `</details>` are required. A task with no field after `D:` has no fold.

    An example with every state:

    ```
        ## ⬜ deploy the new schema
        `1790000003` `db`\
        `/backend`\
        `<1790000002` `>1790000004`

        D: Apply the migration on production.

           1. Take a backup.
           2. Run the migration with `make migrate`:
              * on the replica first;
              * then on the primary.

        <details><summary>C · A</summary>

        C: Do it outside of the working hours.

        A: Planned for Sunday night.

        </details>

        ## ❔ does the migration lock the table
        `1790000005` `db`

        D: Check it for the size of the production table.

        ## ✅ write the migration
        `1790000002` `db`\
        `/backend`\
        `>1790000003`

        D: One migration for the three new columns.

        <details><summary>A</summary>

        A: Committed in 0a1b2c3 on the branch `write-the-migration`.

        </details>

        ## 🪦 ~~keep both schemas in parallel~~
        `1790000001`

        D: Write to the old and to the new schema for a month.

        <details><summary>A</summary>

        A: Rip by the owner: one switch is enough.

        </details>

        ## 💤 drop the old columns
        `1790000004`\
        `<1790000003`

        D: A month after the deploy.

        ## 🔁 write the release notes for a version
        `1795000000` `#3` `release`

        D: Write the release notes for a version.

           Parameters:

           * `version`: the version to describe, no default
           * `since`: the previous tag, default: the latest tag

        <details><summary>A</summary>

        A: Run 3: the notes for `0.9.0` are in `CHANGELOG.md`.

        </details>
    ```

    Where it is written:

    * `skill/base.md`: `## format`, `## task header`, `## task state`, `## task body`, `## tags` and
      `## jobs` follow this task, `## task type` goes away, and "the property lines are optional"
      becomes "the id is required";
    * the template `tf.md`;
    * `README.md`: its text on the format, and its top says what tf is, in these words: local
      deterministic agentic task tracker `tf.md`. Proposed place: right under the `# tf` title,
      above the italic line, in place of "A task list your coding agent works through".

    The rules that stay: the id is a unix timestamp, the title is one sentence that starts with a
    lowercase letter, and `## projects` with its worktrees and branches.

    Builds on the branch `use-markdown-for-tasks` (task 1796893624), which is not merged to `main`.
    Proposed: the tasks tagged `format` share one branch and reach `main` together, and the
    migration (task 1796901680) is applied right after. Until then the installed skills and the
    Emacs mode read the current format, and this file stays in it.

  **L :**

    * 1796893624
    * 1796901674

  **A :** The format is written down in `skill/base.md`, the template `tf.md` and `README.md`.
          Committed in e285160 and 1df68b4, pushed to the branch `new-tf-md-format` of `origin`
          (options 1,2,3; not merged to `main`). Worked in the project folder, no worktree.

    * `base.md`: `##` heading with a state pic, header lines of chips, `D:`/`C:`/`A:` fields hanging
      at column 3, the `<details>` fold, `#<runs>` for jobs; `## task type` is gone and the id is
      required;
    * the template `tf.md` is one example task, not one per state, because it becomes the user's
      file; `README.md` starts with "local deterministic agentic task tracker `tf.md`";
    * the Emacs mode was removed for now by the owner (fe2568a): `emacs/` is gone and task
      1796901679 is not worked; the branch was made from `use-markdown-for-tasks` with `main` merged.

    MR link: https://github.com/blitzarx1/tf/compare/new-tf-md-format?expand=1

    Deploy: merge the branch to `main`, then run `~/.tf/update.sh` and migrate the task files
    (task 1796901680); until then the installed skills read the old format.

--------------------------------

- [x] remove epics, types and the priority: the graph of links orders the work
  - id       : 1796901675
  - tags     : format

  **D :** There is no epic, no split, no type and no priority any more. Tasks are tied together only
          by the links of task 1796901673, and the graph they make decides the order of the work.
          This task writes the rules below into `skill/base.md` and removes what they replace; the
          skills follow in task 1796901678 and the Emacs mode in task 1796901679.

    Removed:

    * the type `e`, the tag `e<id>`, the state `[<n>]` and the skill `tf-epic`;
    * the types `q` and `j`: the pic says what a task is, ❔ a question and 🔁 a job;
    * the priority: there is no priority line;
    * the plain link `L :`: every link has a direction, `<` or `>`.

    The graph orders the work:

    * `tf` takes the first ⬜ or ❔, or the task named by `tf -t <ref>`, and checks its `<` chips.
      When any of those tasks is open, the agent plans their work too, in the same plan: the deepest
      first, in the order of the `<` chips, then the task itself. The plan tells the owner so
      explicitly and names every task it covers;
    * a task is done only when all its `<` tasks are done: it is never ✅ while one of them is open;
      each task of the plan is closed on its own, with its own `A:` note;
    * the order of the file is the owner's priority among goals: what stands first is done first,
      with everything it is blocked by;
    * ✅ unblocks; 🪦 unblocks too, and the agent names it in the plan, because the task that was
      blocked by it may make no sense any more;
    * a `<` to a 🔁 job means "run it as part of the work": a job is never done, so it never holds a
      task open. It is the same link as any other, and the job gets a `>` chip from every task that
      runs it;
    * a `<` task that is in the backlog (💤) is planned with the rest: the plan promotes it and tells
      the owner so explicitly;
    * when the whole chain is too much for one go, the plan still lists all of it and its order, and
      says where the agent proposes to stop; the tasks that get finished are closed and the goal
      stays open;
    * a cycle can never be worked; the linter rejects it (task 1796901683);
    * the agent decides when to link tasks, in plan mode: when `tf <description>` turns into several
      tasks it links them, and when it spots related tasks in `tf.md` it links those too; approving
      the plan approves the links;
    * the weight of a task is the number of its `<` chips; it is counted, never written.

    To decide in the plan:

    * whether `<` and `>` may cross `.tf` files; today `L :` goes only down the tree.

  **L :**

    * 1796901673

  **A :** `skill/base.md` has no epics, types, `[<n>]`, priority or `L :` any more; the graph rules
          are written in `## links` and in the skills. Committed in e285160 on the branch
          `new-tf-md-format`.

    * decided in the plan: `<` and `>` join tasks of the same `tf.md` only (the old rule that links
      go down the tree is dropped);
    * `skill/tf-epic/` is deleted and nothing points to it; the skill `tf` lists the sub-skills
      `tf-task`, `tf-job`, `tf-followup`, `tf-update`.

    Note: `update.sh` does not delete skill folders, so `~/.tf/skill/tf-epic` stays after an update
    until it is removed by hand.

--------------------------------

- [x] rename the state `cancelled` to `rip`
  - id       : 1796901676
  - tags     : format

  **D :** The state is called `rip` and its pic is 🪦; the title stays struck through, with the `~~`
          around the title only.

    Rename it everywhere: `skill/base.md`, the skills, `README.md`, the Emacs mode
    (`tf-ts-cancelled-face`, the commands and their messages) and the tests. Not covered: the
    wording of the notes of closed tasks.

  **L :**

    * 1796901673

  **A :** `cancelled` is now `rip` (pic 🪦, `## 🪦 ~~<title>~~`) in `skill/base.md`, the skills and
          `README.md`. Committed in e285160 on the branch `new-tf-md-format`. The Emacs part of the
          task fell away: the mode was removed (fe2568a).

--------------------------------

- [x] the skills read and write the new format
  - id       : 1796901678
  - tags     : format

  **D :** `tf`, `tf-task`, `tf-followup` and `tf-job` read and write the format of task 1796901673
          and follow the rules of task 1796901675; `tf-epic` is gone.

    * `tf` takes the first ⬜ or ❔, or the task `-t` names, and plans its open `<` tasks with it in
      one plan, the deepest first, in the order of the chips; the plan says so explicitly; a task is
      closed only after all its `<` tasks;
    * a ❔ is answered, not implemented: its answer is an `A:` and it closes as ✅;
    * `-t` and `-j` match the heading and the id;
    * closing turns the pic to ✅ and moves the task to the top of the ✅ group;
    * a new job is written into the 🔁 group; every run adds one to its `#<runs>`;
    * a task that names a 🔁 job with `<` is worked by running that job;
    * `tf <description>` writes the new task as a heading, its header lines and a `D:`;
    * every task the agent writes has an id. A task without an id is caught by the linter (task
      1796901683): the skills have no rule of their own for it;
    * when the plan of `tf <description>` makes several tasks, the agent links them; when it spots
      related tasks in `tf.md`, it links those too; a link is written on both tasks;
    * the plan names the order the graph gives, a 🪦 task among the `<` tasks, a 💤 task it promotes,
      and where it proposes to stop when the chain is too long for one go;
    * a `C:` or an `A:` goes inside the fold, which is made with the first of them, and its letter
      is added to the `<summary>`;
    * the descriptions of the skills name the pics, not the sections `# todo` and `# jobs`.

  **L :**

    * 1796901673
    * 1796901675
    * 1796901676

  **A :** `skill/SKILL.md`, `tf-task`, `tf-followup` and `tf-job` read and write the new format;
          `tf-epic` is deleted. Committed in e285160 on the branch `new-tf-md-format`.

    * `SKILL.md` has a section `## the chain`: the open `<` tasks are planned with the task, the
      deepest first; the plan names a rip task, a promoted backlog task, a job it runs and where it
      stops; each task is closed on its own;
    * ❔ is answered and closes as ✅; closing turns the pic and moves the task to the top of the ✅
      group; a job is never closed, its `#<runs>` goes up; `-t`/`-j` match heading and id;
    * `C:`/`A:` go in the fold; `tf <description>` writes heading, header lines and `D:`, and links
      several tasks it makes (written on both).

    Not covered: the linter (task 1796901683), so a task without an id is not checked by anything yet.

--------------------------------

- [x] the meaning of `<` and `>` in `README.md`, with examples
  - id       : 1796901685
  - tags     : format

  **D :** `README.md` gets a section on the links, so that the meaning of `<` and `>` is written
          down once, with examples, and not worked out again. What the section says:

    * `<123` is "previous": task 123 is done first, and this task is blocked by it;
    * `>123` is "next": task 123 is done after, and this task blocks it;
    * a chain reads in the order of the work: in `123 > 345 > 857` the task 123 is done first and
      857 last; 857 is blocked by 345, and 345 is blocked by 123;
    * a link is written on both tasks, on the links line of the header, the `<` chips before the `>`
      chips;
    * a task lists only the tasks directly behind it; the deeper ones are reached through them;
    * `tf` takes the first ⬜ and follows its `<` chips back: the plan covers every open task behind
      it, the deepest first, in the order of the chips, and the task itself is closed last;
    * ✅ no longer blocks; 🪦 does not block either and is named in the plan; a 🔁 job never blocks, a
      `<` to it means "run it"; a 💤 task is promoted in the plan.

    The first example, the chain above as three tasks; `tf` on 857 plans 123, then 345, then 857:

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

    The second example, a goal: a task that only gathers other tasks has a `<` chip for each of them
    and is closed last. Show one with three tasks behind it, one of them reached only through
    another.

  **L :**

    * 1796901675

  **A :** `README.md` has a new `## Links` section: the meaning of `<` and `>`, the rules, the
          chain 123 > 345 > 857 as three tasks and a goal (900) with three tasks behind it, one of
          them (903) only through 902. Committed in 1df68b4 on the branch `new-tf-md-format`.

--------------------------------

- ~~[ ] does the 3-column hang of a body field render as plain markdown~~
  - id       : 1796901674
  - type     : q
  - tags     : format

  **D :** The new format of `tf.md` (task 1796901673) rests on one CommonMark rule: a line indented
          up to 3 spaces is still a paragraph, a list item or a fence, and only 4 spaces make a code
          block. It was not checked in a renderer.

    Check a task that has paragraphs, a nested list, a fenced block with a language tag, header
    lines that end with `\`, a links line wrapped over two lines and a `<details>` fold after the
    `D:`:

    * on GitHub and in the VS Code preview;
    * in the tree of the `markdown` tree-sitter grammar, which `tf-ts-mode` works on.

    Check also that the `\` at the end of a header line breaks the line in both previews, and that a
    paragraph that starts with a label (`D: text`) is read as a plain paragraph.

    If it fails anywhere, the fallback is a list item per field: `- **D :** text`.

  **A :** Partly checked, still open. Rendered with markdown-it 14 (CommonMark, `html: true`; it is
          what the VS Code preview uses): the 3-column hang is read as plain markdown.

    * works: paragraphs, a nested list and a fenced block with a language tag under a `D:` hang at
      column 3 and do not become code blocks; `D: text` is a plain paragraph; the `\` at the end
      of a header line gives a `<br>`; the `<details>` fold keeps its paragraphs; a links line
      wrapped over two lines was not tried;
    * not checked: GitHub (cmark-gfm, same CommonMark rules, expected to match) and the tree of the
      tree-sitter `markdown` grammar, which is not installed here (`~/.config/emacs/tree-sitter`
      has go, json, tfmd, yaml and zig only); the risk left is in how `tf-ts-mode` reads an
      indented fence or nested list, not in rendering;
    * the fallback (`- **D :** text`) is not needed on this evidence.

  **A :** Cancelled by the owner: the markdown-it check above is enough, the rest is not worth
          checking.

--------------------------------

- [x] use markdown grammar and file extension for tasks instead of custom grammar and extension
  - id       : 1796893624

  **D :** The main `tasks.tfmd` file becomes `tf.md`.

    Choose markdown flavor.

    Choose markdown compatible symbol for every task header and body property.

    Custom higlighting becomes an extension for basic markdown highighting.

    This task should also cover migration of the existing `tasks.tfmd` across the system (file
    tree starting from `~/`) to the new format.

  **A :** `tasks.tfmd` becomes `tf.md`, plain GFM markdown, and the Emacs mode derives from
          `markdown-ts-mode`. Committed in 212292c and pushed to the branch `use-markdown-for-tasks`
          of `origin` (options 1,2,3,4; not merged to `main`). Worked in `.worktrees/1796893624/tf`.

    * format: header properties are a nested list with aligned colons (`  - id       : 123`),
      body fields have bold labels (`  **D :** text`), states and separators are unchanged;
      `base.md`, the skills, `README.md`, `install.sh` and `update.sh` follow, and the template
      is `tf.md`; `update.sh` only warns about a leftover `tasks.tfmd`;
    * Emacs: `tf-ts-mode` works on the text over `markdown-ts-mode` (Emacs 30+), on
      `/.tf/tf.md`; the typed-marker snap is replaced by padding the label when its `:` is
      typed; `tree-sitter-tfmd/` is gone and `update-grammar.sh` builds the `markdown` and
      `markdown-inline` grammars; 65 tests pass;
    * migration script `scratchpad/migrate-md.py` (dry run by default, `--apply` backs up to
      `~/.tf-backup-<date>-md/`): 15 files under `~/` verify; not applied yet, and the scratchpad
      may be cleared.

    MR link: https://github.com/blitzarx1/tf/compare/use-markdown-for-tasks?expand=1

    Deploy: merge the branch to `main`, run `~/.tf/update.sh`, `package-vc-upgrade tf-ts-mode`
    and `C-c C-u` (builds the markdown grammars), restart Emacs and the agent, then run the
    migration.

    Note: not checked in a renderer or in a live Emacs; the copies under
    `~/.config/emacs/elpa/tf-ts-mode` belong to the package, decide whether to convert them.

  **A :** Follow-up: 12 task files are migrated to `tf.md`; the migration is applied.

    * converted (all verified against the originals): `~/.tf`, `dev/tf/.tf`, `dev/unlost/.tf`,
      `dev/exness/.tf`, the 7 `dev/exness/*/.tf` and `~/.config/emacs/.tf`;
    * left alone: the `package-vc` copy `~/.config/emacs/elpa/tf-ts-mode` (it is replaced by the
      upgrade), the template `dev/tf/tasks.tfmd` (renamed to `tf.md` on the branch) and 3
      worktree copies;
    * originals are in `~/.tf-backup-20261210-md/`; the script is kept at `~/.tf/migrate-md.py`
      (`python3 -I ~/.tf/migrate-md.py` is a dry run); the rename of `dev/tf/.tf/tasks.tfmd` is
      staged, not committed.

    Deploy: until the branch is merged and `~/.tf/update.sh` has run, the installed skills still
    read `tasks.tfmd`; to work with them now, run `~/.tf/update.sh` after the merge.

--------------------------------

- [x] `/tf <task description in natural language>` should create task in `tasks.tfmd` and implement
      in 1 go
  - id       : 1796826931

  **D :** This new approach make the task creation process frictionless in fully agentic DX.

    After the command is supplied to agent it should go to plan mode as usual and start thinking
    of the task implementation. The plan should include task creation as the first item.

  **A :** `tf <description>` now creates the task from your words and works it in one go.

    Committed in 5f7b2de and pushed to the branch `tf-description-creates-task` of `origin`
    (options 2, 3, 4; not merged to `main`).

    * rule 4 of `skill/SKILL.md` no longer rejects free text: it is the description of a new
      task; the new section `tf <description>` makes "create the task" the first item of the
      plan, and approving the plan approves writing it;
    * `skill/tf-task/SKILL.md` and `README.md` mention the new form.

    Merge request: https://github.com/blitzarx1/tf/compare/tf-description-creates-task?expand=1

    Deploy: sync `~/.tf/skill` with `skill/` (or run `$HOME/.tf/update.sh` after the merge); it is
    not done yet.

--------------------------------

- [x] return to local .tf files
  - id       : 1796719998

  **D :** Return to project local `.tf` approach. The domain of the `.tf` is the file tree under the
          `.tf` directory including it.

    Put the current tasks from this file to the corresponding projects from the `/` task header
    property. If the project directory does not exist - leave the task in the current file. As
    this `~/.tf` is also valid it just has as a project dir the whole `$HOME` directory.

    Lets discuss the diff between current approach and the target approach and decide what to do
    with differences.

    The `.worktrees` appraoch stays the same - if task requires multiple repos to be implemented
    do it in a worktree if not - separate branch.

  **A :** Project-local `.tf` is implemented in the tf repo; the migration of your tasks is not run
          yet. Committed in c001eb9 and pushed to the branch `local-tf-per-project` of `origin`
          (option 5, not merged to `main`).

    * the agent works the `tasks.tfmd` of the nearest `.tf` walking up (no search below), `/ :` is
      relative to the folder that holds that `.tf`; a task goes to its project's `.tf`, several
      projects to their nearest common ancestor (else `~/.tf`), a missing project folder stays
      in `~/.tf`; links go to the same file or `.tf` below, never above;
    * `~/.tf` keeps the skills, `VERSION`, `update.sh` and the one `.worktrees`; a project `.tf`
      holds only `tasks.tfmd`; `update.sh` and `install.sh` needed no change;
    * Emacs: `tf-ts-mode--root` is the home of the nearest `.tf`, new `tf-ts-mode--service-root`
      for worktrees and `update.sh`; 102 tests pass. `L :` completion is still one file only;
    * migration script `scratchpad/migrate.py` (dry run by default, `--apply` backs up to
      `~/.tf-backup-<date>-local/`): 197 tasks, 46 `homeradar` stay in `~/.tf`, missing
      `dev/exness/*` folders go to `~/dev/exness/.tf`. Not applied.

    MR link: https://github.com/blitzarx1/tf/compare/local-tf-per-project?expand=1

    Deploy: merge the branch to `main`, run `~/.tf/update.sh` and restart the agent; then run the
    migration (`migrate.py --apply`; the scratchpad may be cleared, say so and I rewrite it) and
    decide per project whether its `.tf` is git-tracked or excluded.

    Note: one link crosses scope, 1795186758 to 1793348630 (`configuration-router` to `hmr`);
    decide before migrating.

--------------------------------

- [x] `tf-ts-mode-update` should also do `package-vc-upgrade tf-ts-mode`
  - id       : 1796721974

  **A :** `C-c C-u` now runs `package-vc-upgrade tf-ts-mode` before `.tf/update.sh` and the grammar
          script. Committed in 010fd32 and pushed to the branch `tf-ts-mode-update-vc-upgrade` of
          `origin` (option 3, not merged to `main`). Worked in `.worktrees/1796721974/tf`.

    * `tf-ts-mode--upgrade-package` upgrades only a vc-installed `tf-ts-mode`, otherwise it
      skips with a message; a failure is reported and the update goes on;
    * the grammar script is looked up after the upgrade, so the fresh one runs;
    * the prompt, docstring and README say so; 5 new tests, all 101 pass. Not run in a live
      Emacs against a real upgrade.

    Deploy: merge the branch to `main`, run `package-vc-upgrade` once by hand and restart Emacs;
    later `C-c C-u` runs also need a restart to load the new code.

  **A :** Follow-up: running `C-c C-u` created `~/.emacs.d/`, which made Emacs ignore
          `~/.config/emacs`; fixed.

    The cause was `emacs/update-grammar.sh`: it always installed the grammar into
    `~/.emacs.d/tree-sitter`, and Emacs prefers `~/.emacs.d` over the XDG dir when it exists.

    * the script now installs into `~/.config/emacs/tree-sitter` when that dir exists and
      `~/.emacs.d` does not; `TF_TS_DIR` still overrides;
    * the stray `~/.emacs.d` was removed and the grammar rebuilt into the XDG dir (a second run
      reported `unchanged`);
    * only the XDG branch was run, the case of an existing `~/.emacs.d` was not.

    Committed in 20021ab and pushed to the branch `update-grammar-xdg-dir` of `origin` (not
    merged to `main`).

    Deploy: merge the branch to `main`, run `package-vc-upgrade tf-ts-mode` and restart Emacs.

--------------------------------

- [x] split large agent.md for tf skill into set of separate prefixed skills: `tf-task`, `tf-epic`,
      `tf-agentic-follow-up`, `tf-job`, `tf-update` etc ...
  - id       : 1796373042

  **D :** First we need to come to the aggreemenf on the list of skills.

    In the `tf-task` and `tf-epic` inlcude the instruction that after the branch is pushed agent
    should give user the MR link to create mr manually by user for convenience.

  **A :** The skill is split into `tf` and five sub-skills. Committed in 3e6676e and pushed to the
          branch `tf-static-counter-section-order-skill-split` of `origin` (option 2,4, not merged
          to `main`).

    Agreed list: `tf` (entry, commands, shared rules), `tf-task`, `tf-epic`, `tf-job`,
    `tf-followup` (closing, rules 6 and 8) and `tf-update`. `base.md` keeps the format only.

    * `tf-task` and `tf-epic` give the MR link after a push, built from the `origin` url;
    * `tf update` is a new built-in command that runs `update.sh`;
    * `update.sh` and `install.sh` link every sub-skill next to `tf`; a sandbox run of `update.sh`
      created all links.

    MR link: https://github.com/blitzarx1/tf/compare/tf-static-counter-section-order-skill-split?expand=1

    Deploy: merge the branch to `main`, run `~/.tf/update.sh` and restart the agent.

--------------------------------

- [x] stop decrementing counter for epics, it should be static
  - id       : 1795819205

  **A :** `[<n>]` of a split epic is now the number of its tasks and never changes. Committed in
          a46f6cf and pushed to the branch `tf-static-counter-section-order-skill-split` of `origin`
          (option 2,4, not merged to `main`).

    The uncommitted work found in `~/dev/tf` was taken as a patch, finished and committed;
    `base.md`, the README, `tf-ts-mode--sync-epic` and the tests changed. The 96 Emacs tests pass.
    An epic is still closed by the owner or by `tf` when none of its tasks is open.

    Deploy: after merge, `package-vc-upgrade`, `C-c C-u` in a `.tfmd` buffer and restart Emacs.

    Note: the dirty `~/dev/tf` (branch `static-epic-counter`) is left as is, its changes are now
    duplicated in the pushed branch.

--------------------------------

- [x] reorder tasks sections: after `# todo` section should follow `# done` section
  - id       : 1796387139

  **A :** The section order is now `# todo`, `# done`, `# backlog`, `# jobs`. Committed in 6587d0a
          and pushed to the branch `tf-static-counter-section-order-skill-split` of `origin` (option
          2,4, not merged to `main`).

    `base.md`, the README and the corpus test say the new order; the grammar and the Emacs mode
    work by heading and needed no change. The `# done` block of `~/.tf/tasks.tfmd` is moved above
    `# backlog` (backup in the session scratchpad). The tree-sitter corpus test was not run
    (no `tree-sitter` cli).

--------------------------------

- [x] emacs freezes on `M-.` while cursor over project path in `/` header property
  - id       : 1795689778

  **D :** There is alos a permission request appers to allow emacs access other projects folder. But
          when I press allow, emacs is still hanged.

  **A :** `M-.` on a path of the `/ ` line no longer hangs: the `tf` xref backend now takes the
          line. Committed in 7772fbc and pushed to the branch `worktree-by-id-and-project-nav` of
          `origin` (option 3, not merged to `main`).

    Cause (from the code, not reproduced in a live Emacs): on that line no `tf` backend answered,
    so `M-.` fell through to the default `etags` backend, which scans folders; that fits the macOS
    folder-access prompt and the hang. The backend now answers on every `/ ` path and declines
    elsewhere.

    Deploy: merge the branch to `main`, then `package-vc-upgrade`, `C-c C-u` in a `.tfmd` buffer
    and restart Emacs.

--------------------------------

- [x] worktrees reference rework
  - id       : 1795689902

  **D :**

    1. Worktrees folders should be called by task id. Now they are called with natural language -
       replace with task id.

    2. Remove `R :` body property. When cursor over id or title part of the task pressing
       `C-cC-w` should navigate to worktree folder if exists. If not exist - message that the
       worktree is not exisists.

    3. Migrate existing worktrees under the new format.

  **A :** Worktrees are named by task id and `R :` and `summary.tfmd` are gone. Committed in 7772fbc
          and pushed to the branch `worktree-by-id-and-project-nav` of `origin` (option 3, not
          merged to `main`).

    Changes:

    * folder `~/.tf/.worktrees/<id>/`, and `<id1>-<id2>/` (ids ascending) when several tasks share
      one; `base.md` and `README.md` say so, and that the agent renames a folder when a task
      joins it;
    * `C-c C-w` on a task opens its worktree in dired, or says it does not exist (the lookup
      matches a whole id inside a folder name);
    * `R :` removed from the grammar, the mode, the highlights and the docs; an old `R :` is
      flagged as a stray field; `summary.tfmd` removed from the docs;
    * tests: 96 Emacs tests and 16 grammar corpus tests pass.

    Migration: the 19 folders of `~/.tf/.worktrees` renamed (4 shared ones got several ids:
    `1794832333-1794834219`, `1795096658-1795096659`, `1794910475-1794923980`,
    `1794997488-1794997522-1795012660`), the `summary.tfmd` files deleted, 23 `R :` fields removed
    and the paths in `A :` notes rewritten. Backup: `~/.tf-backup-20261126-wt/`. The note of
    "stylize filters" still names a folder that was gone before.

    Deploy: merge the branch to `main`, then `package-vc-upgrade`, `C-c C-u` in a `.tfmd` buffer
    and restart Emacs (the grammar changed).

--------------------------------

- [x] pressing `M-.` over the project path should navigate to the project
  - id       : 1795690107

  **A :** `M-.` on a path of the `/ ` line opens that project folder in dired (the path under point,
          also when the line has several). Committed in 7772fbc and pushed to the branch
          `worktree-by-id-and-project-nav` of `origin` (option 3, not merged to `main`); a missing
          folder gives an error message.

    Deploy: merge the branch to `main`, then `package-vc-upgrade` and restart Emacs.

--------------------------------

- [x] simplify the `.tf` tree work logic
  - id       : 1795685372

  **D :**

    * The `/tf` command  should should stop searching the directory tree and work only with
      `$HOME/.tf`.

      This will simplify the agent instructions and reduce the number of errors connected with the
      current complex two way `.tf` search procedure.

    * `.tf-worktrees` should change its location to `$HOME/.tf/.worktrees`.

    * `update.sh` and `install.sh` should be simplified and remapped to the new location -
      `$HOME/.tf`.

    * All the metadata of `tf` should be stored in 1 loc - `.tf`. All the skills originals
      should be stored there and symlinks from home folder skills should be mapped to that skills
      location.

    In the future with cli we should make it very easy for user to filter tasks by any property,
    project, tag or just word pattern.

  **C :** In this task we should migrate all the `.tf` with it's `.tf-worktrees` to the `$HOME/.tf`.
          All subfolder `.tf` and `.tf-worktrees` should be cleared and migrated to the 1
          `$HOME/.tf`

  **A :** tf now lives only in `~/.tf`: no tree search, one `tasks.tfmd`, one skill original, one
          worktrees folder. Code committed in 28017d8 and pushed to the branch `single-home-tf` of
          `origin` (option 4, not merged to `main`).

    Changes in `~/dev/tf`:

    * `skill/base.md`, `SKILL.md`, `AGENTS.md`: the `.tf` is always `$HOME/.tf`; `/ :` holds one
      or more paths relative to `$HOME`; a task on one project with a clean git folder gets a
      feature branch in the project folder, several projects or a dirty folder get a worktree
      in `~/.tf/.worktrees`; links and `-t`/`-j` work within the one file;
    * `install.sh` and `update.sh` work on `$HOME/.tf` only, ask nothing, and link
      `~/.claude/skills/tf` and `~/.agents/skills/tf` to `~/.tf/skill`;
    * `README.md` and the Emacs mode (`tf-ts-mode-home`, links within the file, project path
      completion from git folders under `$HOME`); 93 tests pass.

    Migration: 11 old `.tf` folders merged into this file (9 todo, 14 backlog, 146 done, 1 job;
    paths relative to `$HOME`; the done list is ordered by id, not by closing time); the 19
    worktrees moved to `~/.tf/.worktrees` with their `summary.tfmd` paths fixed; old `.tf`
    folders, `.tf-worktrees`, `~/dev/CLAUDE.md`, `~/dev/AGENTS.md` and the stale skill copies
    deleted. Backup: `~/.tf-backup-20261126/`. In `~/dev/homeradar` and `~/dev/unlost`, which
    tracked their `.tf`, the removal is on the branch `remove-tf-folder` (5634ea8, 72af797 and
    5be8d51), pushed (option 4).

    Deploy: merge `single-home-tf` to `main`, then `package-vc-upgrade`, `C-c C-u` in a
    `.tfmd` buffer and restart Emacs. Until the merge `~/.tf/update.sh` would fetch the old
    `main`.

    Note: the `R :` of the homeradar task "stylize filters" points to a worktree that was gone
    before the migration. The 30 old `dev/tf` tasks without an id were only given a project.

--------------------------------

- [x] do not create `.tf-worktrees` in the project `.tf`
  - id       : 1795450010
  - tags     : worktrees

  **D :** The `.tf-worktrees` are only make sense outside of the project. So project `.tf` should
          not have sibling `.tf-worktrees`.

    When running from a project folder isolation in the form of feature branch is enough.

  **A :** A project `.tf` (home folder is a git repository) no longer uses `.tf-worktrees`: the
          agent works on a feature branch in the project folder. Committed in 66c2797 and pushed to
          the branch `no-worktrees-in-project-tf` of `origin` (option 1,2,3, not merged to `main`).

    Changes in `skill/base.md` and `README.md`:

    * `## projects`: defines a project `.tf` and a multi-project one; the worktree rule is for
      multi-project `.tf` only; a project `.tf` branches in its home folder, with no clone, no
      `summary.tfmd` and no `R :`;
    * step 3, step 5 and rule 8 of `tf` say `summary.tfmd` and `R :` are for worktree tasks only.

    Worked on the branch in `~/dev/tf` itself, not in a worktree.

    Deploy: merge the branch to `main`, then run `.tf/update.sh` in the installed projects to get
    the new `base.md`.

--------------------------------

- [x] do explicit requirement to push the changes only to the feature branch
  - id       : 1795435729

  **D :** No pushes to main are allowed except explicit task requirement.

  **A :** `base.md` now forbids pushing to the default branch unless the task explicitly requires
          it. Committed in 6917580 and pushed to the branch `push-only-to-feature-branch` of
          `origin` (option 3, not merged to `main`).

    Changes in `skill/base.md` and `README.md`:

    * `## projects`, Branches: the agent creates a feature branch right after cloning, commits
      only there and pushes only that branch;
    * rule 10: never push or force-push the default branch (`main`, `master`, `origin/HEAD`);
      the exception is an explicit requirement in `D : ` or `C : `, and an approved plan or an
      earlier "push" answer is not one;
    * rule 8: every push option names its branch, and the "left out" line says when rule 10
      removed an option;
    * steps 5 and 6 of `tf`: commit and push go to the feature branch.

    Worked in `.worktrees/1795435729`.

    Deploy: merge the branch to `main`, then run `.tf/update.sh` in the installed projects to get
    the new `base.md`.

--------------------------------

- [x] add body prop `L :` which for list of linked tasks by id
  - id       : 1795012660

  **D :** Add the `L :` body prop with grammar and emacs highlighting, indentatation giving full
          support as any other body field.

    It should contain the list of task ids the current task is connected to.

    The `C-c C-l` should create the section or next list element if the section already exists.

    Agent can advice user to connect some tasks on the stage of the initial task
    planning/analysis.

    When agent does the task it should check the available list to expand its context.

  **A :** `L :` is a new body field holding the ids of linked tasks, and `C-c C-l` adds a link.
          Committed in 535795a, pushed to `main` (option 1, force-push after the author rewrite).

    Changes:

    * grammar: `L :` is a field label; tests added in the corpus;
    * `tf-ts-mode`: `tf-ts-mode-add-link` (completion from this file and the `.tf` folders below
      it; creates the field before `R :`, or appends an item), a pastel orange label, `M-.` and
      eldoc on an id of an `L :` item;
    * links go only down the tree: an upper `.tf` links lower ones, never the reverse;
    * `base.md`: the field, the direction rule and rule 9 (the agent reads linked tasks before
      planning and advises links, written after approval).

    Note: priority up/down moved to `C-c >` / `C-c <`, `C-c C-h` is unbound.

    Deploy: `package-vc-upgrade`, then `C-c C-u` in a `.tfmd` buffer, restart Emacs, and run
    `.tf/update.sh` in the installed projects to get the new `base.md`.

--------------------------------

- [x] fix the invalid paths in R : body prop
  - id       : 1794997522
  - priority : 100

  **D :** Whey the `R :` is created by agent it usually puts path relative to the agent working dir,
          but it is placed into `.tf/tasks.tfmd` - on level lower than agent working dir, which
          makes the path invalid, when I try to jump to it with `M-.`.

    Maybe we can always write full paths relative to $HOME? Or second option is to take into
    account that path will be placed one level lower than agent working dir and adding `../`
    prefix to it should fix it. If we choose second option make sure it is not a bandage (just
    adding `../` prefix to the wrongly computed path), but it should be rework of path computing
    functionality to compute it correctly from the very begining.

  **A :** `R :` paths are now relative to the home folder of the `.tf`, like `/ :`.
          Committed in 30bea3c, pushed to `main` (option 1, force-push after the author rewrite).

    Changes:

    * `M-.` resolves a reference against the home folder (`tf-ts-mode--ref-base`), falling back
      to the file's folder outside a `.tf`;
    * `base.md`: the agent computes the path as the absolute path of the file minus the home
      folder, never from the working directory; no `../` patch;
    * the existing `R :` path of an older task was converted to the new base.

    Deploy: reload `tf-ts-mode` and run `.tf/update.sh` in the installed projects.

--------------------------------

- [x] remove task types as they are not used
  - id       : 1794997488
  - priority : 90

  **A :** Types `t` and `b` are removed; `q`, `e` and `j` stay. Committed in eb13609, pushed to
          `main` (option 1, force-push after the author rewrite).

    Changes:

    * grammar: `type_value` is `q`, `e` or `j`; any other letter is a `bad_type_value`, shown
      as a warning;
    * `tf-ts-mode`: the bug face is gone; `base.md` and `README.md` say a task without a type is
      a plain task, a bug too;
    * the `; b` lines of two older tasks were removed.

    Deploy: `C-c C-u` in a `.tfmd` buffer, restart Emacs, and run `.tf/update.sh` in the
    installed projects.

--------------------------------

- [x] fix `summary.tfmd` layout
  - id       : 1794922452

  **D :** Right now the layout of `summary.tfmd` is not supported by tf-ts-mode and i see invalid
          highlighting.

    What can u suggest? Either we transform layout to recongnizable with `.tfmd` or use plain
    `.md`, or modify the `.tfmd` grammar and highlighting to make the current layout recognizable
    by `.tfmd`.

    Give me some options and lets fix this.

  **A :** `summary.tfmd` now has a fixed layout and the grammar accepts its disclaimer. Committed in
          cbf0bed, pushed to `main` (option 1,2,3).

    Changes:

    * `base.md`: one disclaimer paragraph with the `.tf` path, a blank line, `# done`, then the
      mirrored tasks; no other sections;
    * grammar: an optional `preamble` of free text before the first section, shown as a comment;
      text after a section is still an error;
    * tests added in the corpus and in `tf-ts-mode-test.el`.

    Worked in `.worktrees/1794922452`.

    Deploy: `C-c C-u` in a `.tfmd` buffer, restart Emacs, then run `.tf/update.sh` in installed
    projects to get the new `base.md`.

  **A :** Follow-up: copying `summary.tfmd` and `R :` is now part of closing a worktree task, never
          an option.

    Changes in `base.md`:

    * `## projects`: every worktree task ends with a `summary.tfmd` entry and an `R :`, and
      follow-ups refresh the entry;
    * step 5 of `tf` and rule 8: the summary is no longer in the options list; one line says it
      is written;
    * rule 8 rewrapped to 100 columns.

    Committed in d818818 and 1d800b7, pushed to `main`.

    Deploy: run `.tf/update.sh` in the installed projects to get the new `base.md`.

--------------------------------

- [x] agent should do ANY task ONLY in .tf-worktrees
  - id       : 1794912891

  **D :** Enforce the rule for the agent when doing task with `/tf` it should do it not in
          project path but in the `.tf-worktrees` directory, creaing the corresponding folder.

    This is for ANY task. The old rule where agent could modify source code in the project folder
    should be deleted.

  **A :** Code changes are now done only in `.tf-worktrees`, never in the project folder.
          Committed in 5a953ba, pushed (option 1,2,3).

    Changes in `skill/base.md` and `README.md`:

    * `## projects`: one rule for one or several projects, a fresh clone of each into
      `.tf-worktrees/<task-folder>/<project>/`, link from the project's `origin` or asked;
    * not covered: `tasks.tfmd` edits and `q` questions;
    * step 3 and step 5 of `tf` follow.

    Deploy: run `.tf/update.sh` to get the new `base.md`.

--------------------------------

- [x] error on opening `tf-ts-mode`
  - id       : 1794909480

  **D :** Got the followin error when open `tf-ts-mode`:

    ```
        ⛔ Warning (treesit-font-lock-rules-mismatch): Emacs cannot compile every font-lock rules because a mismatch between the grammar and the rules.  This is most likely due to a mismatch between the font-lock rules defined by the major mode and the tree-sitter grammar.

        This error can be fixed by either downgrading the grammar (tree-sitter-tfmd) on your system, or upgrading the major mode package.  The following are the temporarily disabled features:

        - `error' for tfmd,
        - `field' for tfmd.
    ```

  **A :** The grammar installed in Emacs predates the `R :` task, so `tf-ts-mode` could not compile
          its `field` and `error` rules; a new script rebuilds it. Committed in 624d56e, pushed
          (option 3).

    Cause: `package-vc-upgrade` updates only the Elisp, never the compiled grammar.

    Changes:

    * `emacs/update-grammar.sh` builds the `tfmd` grammar with `cc` and installs it in
      `~/.emacs.d/tree-sitter/`;
    * `C-c C-u` (`tf-ts-mode-update`) runs `.tf/update.sh` and then that script;
    * `update.sh` stays the general update of the agent instructions only.

    Deploy: `package-vc-upgrade`, then `C-c C-u` in a `.tfmd` buffer, then restart Emacs.

--------------------------------

- [x] fix the vertical limit visual for triple quote block
  - id       : 1794908780

  **D :** Check the current `tasks.tfmd` the task with id `1794834219` has 2 issues regarding
          vertical limit for triple quote block visual:

    1. First block successfully shows `... 50 more lines`, which is good, BUT when the block opens
       there is a red highlightin like with wrong indentation, howeverw the indentation is
       correct.

    2. Second block for some reason is not showing how many lines are hidden... And it has the
       same red highlighting problem, when the block opens.

  **A :** Both fixes are in `emacs/tf-ts-mode.el`; not committed (option 1).

    Causes:

    * the red lines: the indent check used `current-indentation`, which reads 0 for lines hidden
      by a fold, so they were flagged; `tf-ts-mode--text-indent` now counts from the raw text;
    * the missing count: the marker was a `display` overlay on the first hidden line, which was
      blank in the second block, so nothing drew; the marker is now the `after-string` at the
      end of the hidden range.

    Two tests added, the line-fold tests adapted; all 83 pass.

    Deploy: reload `tf-ts-mode` in emacs; rebuild the `tfmd` grammar library, the installed one
    is stale (no `ref_label`).

--------------------------------

- [x] `R :` body property - task references
  - id       : 1794906029

  **D :** Add new `R :` body propery which holds a list of references for the current task.

    It should always be the last item in task body. So we need emacs error highlighting to
    validate order, like it is done for header properties. We also need to make sure
    that emacs will be able to jump to the provided address in vimgrep (or `grep -rn`) format.

    In current flow this will be usually filled by the agent which will refer to `.tf-worktree`
    task in corresponding `summary.tfmd`. When copying task to `summary.tfmd` the `R :` body
    property should be ommitted.

    In future we will store here source code references in vimgrep format for navigating to
    code's `TODO`s or `FIXME`s.

    The path should be relative to the current `tasks.tfmd` file and contain line number.

  **A :** `R :` is a new last body field of a task: a list of `path:line` references, which `M-.`
          jumps to in emacs. Not committed (option 1).

    Changes:

    * `base.md` documents the field and the `summary.tfmd` rule;
    * the grammar parses `R :` and flags a field after it (`stray_field`) or a list line that
      is not a reference (`bad_ref`); the highlights and the emacs mode follow;
    * `tf-ts-mode` has an xref backend, so `M-.` on a reference opens the file at the line.

    Deploy: rebuild and reinstall the `tfmd` grammar library, reload `tf-ts-mode`, and run
    `.tf/update.sh` in the installed projects to get the new `base.md`.

--------------------------------

- ~~[ ] install.sh copies extra files which it has not copied before~~
  - id       : 1794900072

  **D :** Check why the latest version of `install.sh` stopped removing directories like emacs or
          ts... Compare with version in ~/dev/exness/instrument-management

  **A :** Cancelled by the owner: no leftover files were found in `~/dev/.tf` or any installed
          `.tf`, and `install.sh` still cleans the clone. No code changed.

--------------------------------

- [x] hide ``` block content not only horizontaly, but also vertically if it exceeds 10 lines
  - id       : 1794835017

  **D :** When the cursor is not on the ``` block or its content, the content should be hidden in
          vertical dimension as well as in the horizontal.

  **A :** Fenced blocks past `tf-ts-mode-max-block-lines` (default 10, nil disables) fold into one
          `... N more lines` row when point is outside; the block at point is shown whole.
          Committed in bf4a279, pushed (option 1,2,3).

    Deploy: reload `tf-ts-mode` in emacs.

--------------------------------

- [x] discard `root` in favor of `closest-root` approach; dynamic hierarchy tree
  - id       : 1794834432

  **D :** We should allow user to have `.tf` folder on any level.

    The `/tf` command should find the closest `.tf` in the current directory or closest in the
    parents tree and search tasks in it and modify them accordingly. For the context the `/tf`
    command should load all `closest-root` and `children` `.tf`, so it is aware of any task and
    jobs up to `closest-root` `.tf`.

    This way user can have some local project `.tf` and global multiproject `.tf` without single
    `root` tf approach.

  **A :** `base.md` now works the closest `.tf` and loads every `.tf` below its home folder; `/ :`
          is relative to the owning `.tf`'s home folder; `-t`/`-j` also search children and edit the
          file that holds the item. README and scripts reworded (`TF_PROJECTS_DIR` kept). Committed
          in bf4a279, pushed (option 1,2,3).

    Deploy: run `.tf/update.sh` to get the new `base.md`.

  **A :** Follow-up: `update.sh` and `install.sh` now know the tf tree, so its `.tf` folders keep
          one version.

    * `update.sh` updates its `.tf` and every `.tf` below its home folder from one clone; a
      `.tf` above is only reported when its version differs;
    * `install.sh` takes `skill/`, `VERSION` and `update.sh` from the nearest ancestor `.tf`,
      offline (`TF_FRESH=1` uses the clone's version);
    * rule 1 of `base.md` makes the agent warn once when the `VERSION` files of the tree differ.

    Committed in 73583cb, pushed (option 1,2,3).

    Deploy: run `.tf/update.sh` to get the new `base.md` and the new script.

--------------------------------

- [x] fix write confirmation option
  - id       : 1794834219

  **D :** Demonstration of the real conversation with current `base.md`:

    ```
        ok, do what u suggestr

        Ran 2 shell commands

        hmr now has the generated code from a clean regeneration with the local swagger v0.32.3, with the unrelated churn reverted. The build and all ./internal/... tests pass, and gofmt is clean.

        The generated diff has only coefficient changes:
        - safeguard_preset_leverage_coefficient_parameters.go: the new description, Minimum: 1e-08 in the comments, and validate.Minimum(..., 1e-08, false) for all five fields.
        - embedded_spec.go: the new description and "minimum": 1e-8 in both embedded spec copies. It also adds the minimum key to the first copy. That is the generator's own output, not a hand edit.

        I reverted two unrelated changes the regeneration produced: the field-order change in period_flexible_h_m_r_parameter_values.go and the matching hunk in embedded_spec.go.

        Both repos are ready, and nothing is committed. In news-management, tsc is clean and all 172 jest tests pass. I haven't run the hmr lint or the itests, and I haven't applied the migration to a database. The 4 broken FEAT1 events still need manual recovery.

        Choose how to close the task:
        1. close the task;
        2. close and commit;
        3. close, commit and push.

        I'll also write a summary.tfmd in the worktree folder if you want one.

        ✻ Cooked for 48s · done 3:01 PM

        ❯ 3

        Pushed to TOMS-5677-hmr-sg-leverage-coef, ran 2 shell commands

        Two lines went over 100 columns. I'll rewrap them.

        Ran 1 shell command

        The task is closed with option 3 (close, commit and push).

        - hmr: 3d2d2f98 is pushed to TOMS-5677-hmr-sg-leverage-coef.
        - news-management: 7ef81023 is pushed to the same branch name.
        - .tf/tasks.tfmd: the task is [x] at the top of # done, with an A : summary covering the notes and deploy steps.

        I did not write summary.tfmd in the worktree folder, because you didn't ask for it. Say if you want it.

        ✻ Crunched for 34s · done 3:02 PM

        ❯ please write it

        ⏺ Write(~/dev/exness/.worktrees/1794832333-1794834219/summary.tfmd)
        Wrote 38 lines to ~/dev/exness/.worktrees/1794832333-1794834219/summary.tfmd
        This is a reader's summary and only a reference to the root `.tf` (`/Users/dmitrii.samsonov/dev/exness/.tf`).
        The root `.tf/tasks.tfmd` is the source of truth; nothing here is read for state.

        # done

        - [x] fix validation for fhmr sg leverage field, make it > 0
        . 1794832333
        : TOMS-5764

        D : Using jira skill check the task. The error in the task is supposedly from public api.
        … +28 lines

        I wrote summary.tfmd in /Users/dmitrii.samsonov/dev/exness/.worktrees/1794832333-1794834219/. It opens with a note that it's only a reference to the root .tf. Below that is the closed task in tasks.tfmd format, copied from the root .tf/tasks.tfmd.

        ✻ Sautéed for 8s · done 3:02 PM
    ```

    As u see from the example the strict option like 1. write, 2. write and commit, 3. write and
    commit and push. Are not covering all the possible cases and causes additional questions. I
    want u to form options dynamically depending on the context of the task and what has been
    done. The goal is to present use all the possible options and let him chose in 1 prompt with
    digit in it.

    Second problem with confirmations:
    I asked to fix integration tests, after agent commited and pushed to repo. And this is his
    answer:

    ```

        The failure is mine. The itest inserts a leverage_coefficient_costly value below 1e-8, and the new migration check rejects it. I'll find the zero values the itest uses.

        Ran 1 shell command

        The itest at service_test.go:1193 stored Costly as 0, which is now invalid, so I'm switching it to check that the smallest allowed value is stored unchanged. · summary

        Ran 1 shell command

        go vet -tags integration is clean, and no other itest uses a zero coefficient. I'm committing and pushing the fix.

        Pushed to TOMS-5677-hmr-sg-leverage-coef

        I fixed the failing integration test and pushed it as fd371297. I couldn't run the itests here (no Docker), so the CI pipeline is the check.

        Cause: the failing case was TestPeriodService_Update/create_flexible_period_and_assign_custom_parameters. It stored Costly: 0 and asserted explicit 0 must be stored as 0. The migration check now requires >= 0.00000001, so Postgres rejected the insert (safeguard_parameters_leverage_coefficient_costly_check). I changed it to 1e-8 and asserted that the value is stored unchanged. The other itests use no zero coefficient, and go vet -tags integration compiles. Only that test and its assertion changed.

        I missed this before. I had noted that the itests weren't run, but I never searched them for zero coefficients.

        Everything else in the job passed, including the new unit tests TestLeverageCoefficientValidation_RequiredAndAtLeastPublicAPIMinimum and TestChangeLogUpdating_LeverageCoefficientPerStatus.

        I haven't added a follow-up note to the closed task in tasks.tfmd about this CI fix. Tell me if you want one.

        ✻ Cooked for 35s · done 3:12 PM

        ❯ add follow up note, commit and push

        Ran 2 shell commands

        I added the follow-up A : note to the closed task in .tf/tasks.tfmd, and the same note to summary.tfmd in the worktree. There is nothing to commit or push for it. Neither file is in a git repo, because .tf and the .tf-worktrees folder are outside both. The code fix is already committed and pushed as fd371297.
    ```
    Why he has not explicitly shown the option list, asking user to pick the action? Think what
    channge to do to `base.md` to avoid such cases in the future

  **A :** `base.md` has a new rule 8: every choice point offers one numbered list built from the
          context (record, worktree summary, commit and push per repo, combinations), answered once
          with digits; step 5, step 6 and the epic split refer to it.
          Committed in bf4a279, pushed (option 1,2,3).

    Deploy: run `.tf/update.sh` to get the new `base.md`.

--------------------------------

- [x] remove `migrate` sub-command from `/tf` command
  - id       : 1794833660

  **D :** Lets later rethink the migration mechanism if needed, now it is overcomplication.

  **A :** `tf migrate` removed from `base.md`, `SKILL.md` and `README.md`.
          Committed in bf4a279, pushed (option 1,2,3).

--------------------------------

- [x] multi-project source management
  - id       : 1794826815
  - tags     : e1794820364

  **D :** When `/tf` works a task, the agent analyzes the scope and the `projects directory` and
          decides whether it needs one project or several.

    * one project: find it in the projects directory, or ask for the git clone link and clone
      it there; modify the code inside that folder
    * several projects: ensure the `.tf-worktrees` folder in the projects directory, create in
      it a folder named after the task title and clone the projects there
    * after the task is done the agent asks to create or update `summary.tfmd` in the worktree
      folder: a disclaimer that it only refs the root `.tf`, then a mirror of the tasks of that
      worktree
    * the source of truth stays the root `.tf`; `summary.tfmd` is just a summary for the owner

  **A :** Done: `## projects` in `base.md` describes the multi-project source management.

    * one project: find it in the projects directory, else ask for the clone link and clone it
    * several: `.tf-worktrees/<task title>` with a clone of each project; the path goes in an
      `A : ` note of the task
    * step 5 asks separately whether to write `summary.tfmd` in the worktree (a disclaimer plus a
      mirror of its tasks); the root `.tf` stays the source of truth
    * README has a `## Projects` section

    Chosen: close.

    Deploy: run `.tf/update.sh` in installed projects to get the new rules.

--------------------------------

- [x] `tf migrate <dir>` merges nested `.tf` folders into the root `.tf`
  - id       : 1794826814
  - tags     : e1794820364

  **D :** If the path is a directory, walk it recursively looking for `.tf` folders.

    * add their tasks to the root `.tf` with their existing tags, `/ :` set to the relative path
      of the project (the folder that held that `.tf`)
    * after a successful merge delete each migrated old `.tf` folder, so they do not break the
      hierarchy of the root `.tf`; the preview lists them and they are deleted only after the
      owner approves

  **A :** Done: `tf migrate <dir>` merges old `.tf` folders into the root `.tf`.

    * their tasks keep sections, state, ids (next free second on a clash), type, priority, tags
      and fields, and get `/ :` from the folder that held the `.tf`
    * the preview lists the `.tf` folders to delete; they are deleted after the owner approves
    * the agent names the `CLAUDE.md`, `AGENTS.md` and skill copies next to them and leaves them
      to the owner; README updated

    Chosen: close.

    Deploy: run `.tf/update.sh` in installed projects to get the new rules.

--------------------------------

- [x] root `.tf` discovery in the agent flow
  - id       : 1794826813
  - tags     : e1794820364

  **D :** `/tf` finds the nearest root `.tf`, to process tasks wherever in the projects directory it
          is started.

    * jobs run from the `/ :` path of the task
    * the agent reads `/ :` to decide which project or projects a task needs
    * the `tf` command definitions in `base.md` and `SKILL.md` updated

  **A :** Done: the agent finds the root `.tf` by walking up and scopes `tf` to the project.

    * rule 1 of `base.md`: the nearest `.tf/tasks.tfmd` is the root, `/ :` is relative to it
    * step 1: inside a project folder only items whose `/ :` is that folder or below count
      (also for `tf <n>` and `-t`; `-j` is not filtered)
    * steps 3 and 6: work and jobs run in the folder of `/ :`
    * `AGENTS.md`, `SKILL.md` updated; copies synced

    Chosen: close.

    Deploy: run `.tf/update.sh` in installed projects to get the new rules.

--------------------------------

- [x] install and update for a projects-directory root
  - id       : 1794826812
  - tags     : e1794820364

  **D :** `install.sh` asks the owner to confirm or edit the `projects directory`; the default is
          the `pwd` of the script. It is the root of the `.tf`, and `$HOME` is allowed.

    * `install.sh` installs the root `.tf` there
    * `update.sh` works from the root `.tf` and keeps the skill copies working for the projects
      below it
    * README updated

  **A :** Done: install and update work with a projects directory as the root.

    * `install.sh` asks for the projects directory (default: where `.tf` was cloned;
      `TF_PROJECTS_DIR` answers in advance) and moves `.tf` there if it differs; skill copies and
      the `CLAUDE.md`/`AGENTS.md` lines go in the root only
    * `update.sh` updates the `.tf` next to itself, so `../.tf/update.sh` works from a project
      folder, and prints the root
    * checked in scratch dirs: default, edited path, update from a subfolder; README updated

    Chosen: close.

    Deploy: run `.tf/update.sh` in installed projects.

--------------------------------

- [x] create a task in 3 steps with `C-c C-t`
  - id       : 1794826811
  - tags     : e1794820364

  **D :** Make the new task interactive.

    1. the title, one line, cannot be blank
    2. the project path with autocomplete (from the `/ :` values and the directories of the
       projects directory); blank means no `/ :`
    3. the tags with autocomplete from the tags of the root `.tf`, separated by `, `; blank
       means no tags

    After the third step the task is created in the existing way, with the new property.

  **A :** Done: `C-c C-t` asks for the title, the project path and the tags.

    * the title is one line and is asked again while blank; the path completes from the `/ :`
      values in use and the folders of the root, blank means none; the tags complete from the
      tags in use, separated by `, `, blank means none
    * the task gets the id, the `/ :` and the `: ` lines in order; from Lisp
      `tf-ts-mode-new` still works without arguments
    * 4 ert tests added, 78 pass; README and header comment updated

    Chosen: close.

    Deploy: `M-x package-vc-upgrade` for `tf-ts-mode`, then reopen the `.tfmd` buffer.

--------------------------------

- [x] support the `/ :` property in the Emacs mode
  - id       : 1794826810
  - tags     : e1794820364

  **D :** Account for `/ :` in `tf-ts-mode`.

    * a face for the property line in font-lock
    * indentation and the header-end regexps know the line
    * typing `/ ` on a header line moves it to its place (right after the id)
    * eldoc and `C-c C-i` show it
    * ert tests and the README

  **A :** Done: `tf-ts-mode` knows the `/ :` header line.

    * font-lock: path marker as a delimiter, the path as a string
    * property ranks are now id 0, path 1, priority 2, type 3, tags 4; the priority, type, tags
      and epic code, the property regexps and the snap of a typed `/ ` use them
    * eldoc on a `/ ` line shows the folder it resolves to (new `tf-ts-mode--root`); splitting an
      epic gives its subtasks the epic's path
    * 5 ert tests added, 74 pass; README and header comment updated

    Chosen: close.

    Deploy: `M-x package-vc-upgrade` for `tf-ts-mode`, then reopen the `.tfmd` buffer.

--------------------------------

- [x] add the `/ :` header property to `base.md` and the tree-sitter grammar
  - id       : 1794826809
  - tags     : e1794820364

  **D :** Project path moves out of the tags into a header property `/ :`.

    * the value is a path relative to the root `.tf`; empty or absent means the `projects
      directory` itself
    * the order of header lines becomes `.`, `/`, `!`, `;`, `:`
    * `base.md`: `## task header` describes the property and the order; jobs are run from the
      `/ :` path
    * `grammar.js`: the property line, a `stray_property` when out of order; regenerate `src/`,
      update `queries/highlights.scm` and the corpus tests

  **A :** Done: `/ :` is a header property, between the id and the priority.

    * `base.md`: `## task header` describes it (a path relative to the root `.tf`, empty or
      absent = the projects directory) and the new order; a job runs from its `/ :` folder
    * grammar: `path` node, `/` in `stray_marker`, highlights, a corpus case; 11 corpus tests
      pass and `tasks.tfmd` parses with 0 errors
    * copies of `base.md` synced

    Chosen: close.

    Deploy: run `.tf/update.sh` in installed projects; rebuild the grammar library with
    `tree-sitter build -o ~/.emacs.d/tree-sitter/libtree-sitter-tfmd.dylib`.

--------------------------------

- [x] unified `.tf` directory in user $HOME folder
  - id       : 1794820364
  - type     : e

  **D :** Replace current per-project with user wide `.tf`, where project functionality stays on the
          level of tags.

    Installation and migration:

    * change `install.sh` script to install the `.tf` user-wide
    * during installation the user should confirm or edit the `projects directory`
    * correspondingly change the `update.sh`
    * if `/tf migrate` is provided path arg which is a directory it should recursively walk
      directory searching for `.tf` and migrating them to user-wide `.tf`; it should add tasks to
      `~/.tf` with existing tags and adding to the first place tag which is the parent folder name
      of the processed `.tf` (project name).

    New task creation:

    * when creating new task with `C-c C-t` in user-wide `.tf` it should be interactive:
      * first step asking user to provide a tag, with autocomplete from the tags from `~/.tf`;
        if left blank - no error, just no tags; multiple tags are provided with `, ` separator;
      * second step is the task title; this should be more convenient for the user as task tile is
        supposed to be oneline, so he is not needed multiline support in the buffer. can not be
        left blank;
      * after second step is completed the task should be created in the existing way.

    The new source code management approach:

    * if the task is being performed by the agent with `/tf` command, the agent should analyze
      the scope and `projects directory`; it should decide if the task requires only 1 project
      source code or more.
      * if the task requires only 1 project source code, it either find the source code in the
        `project directory` or asking user to provide the git clone link and clones the project
        into the `projects directory`; after that it modifies code inside the project folder.
      * if the task requires several projects then inside `projects directory` we ensure the
        existence of `.tf-worktrees` folder; after that the agent creates folder which summarizes
        task title and clones inside this folder the required projects for code modifications.
      * after the task is done the agent as usual explicitly asks to modify or create
        `.tf-summary` file inside the worktree folder and puts the corresponding task inside;
        inside `.tf-cut` there should be disclaimer that the file is only a ref to the `~/.tf`
        file with the corresponding refs for the current worktree task. the following content of
        the `.tf-cut` file should mirror `.tf` file with all the corresponding tasks to the
        worktree.
      * the source of truth for future runs for the agents should always be the `~/.tf`, the
        worktree's `.tf-cut` should serve just as a summary for the user. all the relevant and
        up to date information should be store in `~/.tf`

  **C :** Lets change approach from user-wide to just multi-project. Lets interpete the above
          requirement as speaking not about `~/.tf` but about `<projects directory>/.tf`. The
          `~/.tf` in this case is just a subcase which is possible if user picks the
          `projects directory` to be $HOME.

    The multi-project approach will allow to have multiple `/.tf` for sets of projects.

    The `/tf` command should be aware where the current root `.tf` folder is, to be able to
    process tasks.

    When user runs `install.sh` he should be asked to edit or confirm the `projects directory`
    by default it is the `pwd` of the `install.sh` script. The `project directory` is the root
    directory for the current `.tf`.

  **C :** Looks like we need to extract project name from the tags to separate header property. Let
          it be signified as `/ :`.

    Empty or absent `/ :` is interpeted as `projects directory` path.

    This will allow for jobs to have a `pwd` for their runs. So jobs
    should be ran from `/ :`. The value of `/ :` is the relative path from the root `.tf`.

    When creating new tasks wiht `C-c C-t` we now have 3 steps:

    1. title
    2. project path (with autocomplete)
    3. tags with autocomplete

    The new param shouls be accounted for in emacs styles, indentations and ts grammar as well.

  **A :** Split into 7 tasks, in dependency order, all tagged `e1794820364`:

    1. `/ :` header property in `base.md` and the grammar
    2. `/ :` in the Emacs mode
    3. `C-c C-t` creates a task in 3 steps
    4. `install.sh` and `update.sh` for a projects-directory root
    5. root `.tf` discovery in the agent flow, jobs run from `/ :`
    6. `tf migrate <dir>` merges nested `.tf` folders and deletes them
    7. multi-project source management with `.tf-worktrees` and `summary.tfmd`

    Decisions: `/ :` goes right after `. ` (order `.`, `/`, `!`, `;`, `:`); the worktree file is
    `summary.tfmd` (was `.tf-cut` / `.tf-summary`); migrated old `.tf` folders are deleted.
    Chosen: write the split.

--------------------------------

- [x] `/tf` command when the first item in todo was a job has not started in plan mode
  - id       : 1794581802

  **D :** Every call to `/tf` especially in clean session should enable plan mode. Independently
          from task type

  **A :** Done: every execution plan is now made in plan mode, auto mode included.

    Root cause: rule 3 of `base.md` only said "Plan in plan mode when your agent has one", which
    the agent treated as optional in auto mode.

    * rule 3 is mandatory: steps 3, 4 and 6 of `tf` and the plan of `tf <n>`, in any permission
      mode, entered before investigating, left only on the owner's approval, never replaced by
      a plan in chat
    * those steps carry a "(plan mode, rule 3)" pointer; `SKILL.md` has a line about it
    * copies in `.tf/skill`, `.claude/skills/tf` and `.agents/skills/tf` synced

    Chosen: close, commit and push, in 108d47c.

    Deploy: run `.tf/update.sh` in installed projects to get the new rule.

--------------------------------

- [x] hihglighting of task body section: replace stripe up to 100th line with stripe over the block
      type
  - id       : 1794581362

  **D :** The highlight for `A :` and `C :` should only highlight from the beginigs of line up to
          the `:` sign.

    Add new light pasterl green highlight for `J :` type

  **A :** Done: the `C :`, `A :` and `J :` highlight covers only the label, from the line start to
          the `:`, and `J :` has a new pastel green face.

    * `tf-ts-job-face`: light `#e0f5e0`, dark `#223a26`
    * continuation lines and the text after the `:` are not painted; the padding to column 100
      (`tf-ts-mode--pad-fields`) is gone
    * the header comment, the README and the field-background test are updated; 69 ert tests
      pass

    Chosen: close, commit and push.

    Deploy: `M-x package-vc-upgrade` for `tf-ts-mode`, then reopen the `.tfmd` buffer.

--------------------------------

- [x] new `/tf` parameters `-t`, `-j` which accepts either id or natural language description of a
      task in `# todo` or job in `# jobs`
  - id       : 1794580486

  **D :** This way we can specify the exact task or job to be taken by `tf` and make the
          identification less formal by allowing a natural language identification.

  **A :** Done: `tf` takes the flags `-t <ref>` and `-j <ref>`, rule 5 of `base.md`.

    `<ref>` is an id or natural-language words, matched against titles and descriptions; one
    match is named in the plan, several or none make the agent ask. `-t` works that open
    `# todo` item instead of the first; `-j` runs that job from `# jobs` (step 6 of `tf`). Both
    refuse to combine with `tf <n>`. README and `SKILL.md` updated, copies synced. Chosen:
    close, commit and push.

    Deploy: run `.tf/update.sh` in installed projects to get the new flags.

--------------------------------

- [x] rethink `-h` parameter approach
  - id       : 1794579957

  **D :** On everyt `/tf` call agent should load all the `tasks.tfmd` file into context. It is
          needed for the agent to be aware about all the tasks in the project, to effectively
          perform on current task.

    `-h` should be used to limit the agent and not to load all context, but only last `<n>`
    tasks.

  **A :** Done: `-h` is dropped, as the owner decided, instead of limiting the context.

    Rule 1 of `base.md` now says every command loads the whole `tasks.tfmd` into context; rule
    5 (history flag) became the `-t`/`-j` rule, and `[-h <n>]` is gone from the `tf` and
    `tf <n>` headings, `SKILL.md` and the README. Copies synced. Chosen: close, commit and
    push.

    Deploy: run `.tf/update.sh` in installed projects.

--------------------------------

- [x] new task type: job `; j`
  - id       : 1794578833

  **D :** Introduce new task type: Job, with identificator `; j`.

    What it does:

    * automates some tasks which can be called multiple times in the future;
    * makes the job logic explicit either expressed in plain words as agentic instructions
      or explicit script which agent will use for the task;
    * loads into agent context giving him additional tools he can advice user to use while solving
      other tasks;

    Can be created explicitly as a task of corresponding type. In this case it may not have the
    explicit instructions from the very begining. These instructions can appear as agentic follow
    ups.

    Job task is handled with `/tf` command as any other task. When  `/tf` command sees this type
    of task it understands that the agent should perform some job and that it should refine the
    instructions for future use.

    Create separate section `# jobs` after the `#done` section.

    Job task lifecycle: everything the same as normal task, but instead of `# done` job goest to
    `# jobs` section, where it stays permanently. Job can be refined in the future by adding
    agentic follow ups or user comments, `A :` and `C :` correspondingly.

    If any actions which is done by the agent during solving any task agent recognizes as
    it can offer the user to make it a job. If user agrees agent creates job in the `#jobs`
    section after refining its parameters with user.

    We can use new sign jobs in `#jobs` section: `-[<n>]` where `<n>` is number of times the job
    has been ran.

  **A :** Done: new task type `j` (job) with its own section `# jobs`.

    * `base.md` has `## jobs`: the `J : ` instructions field, the lifecycle (a closed job goes
      to the top of `# jobs` as `- [1]`, never `[x]`; `[<n>]` there counts runs), `tf` reading
      `# jobs` as tools and offering to make a repeatable action a job
    * `tf` step 6 runs a job (`-j`), then offers record, commit and push options and raises
      `[<n>]`
    * grammar: `# jobs` heading, `J` field label, corpus case; 10 corpus tests pass
    * Emacs: `C-c C-v` moves a todo job to `# jobs` as `[1]` and refuses a job in `# jobs`;
      `J` is indented like the other fields; 69 ert tests pass

    Chosen: close, commit and push.

    Deploy: run `.tf/update.sh` in installed projects; `M-x package-vc-upgrade` for
    `tf-ts-mode` and reopen the `.tfmd` buffer; rebuild the grammar library with
    `tree-sitter build -o ~/.emacs.d/tree-sitter/libtree-sitter-tfmd.dylib`.

  **A :** Follow-up: a job can take parameters, listed in its `J : `.

    The list is a paragraph `Parameters:` with one bullet per parameter, `` `name`: meaning,
    default: <value> `` or `no default`, and the steps refer to the names. `tf -j <job> <values
    in words>` fills them; the agent asks explicitly for the missing ones (step 6 of `tf`).

  **A :** Follow-up: `C-c C-j` in Emacs adds a `J : ` field from a template with `Parameters:` and
          `Steps:` lists, or goes to the existing one. README keys table updated.

--------------------------------

- [x] change bug type highlighting from red font to pastel red background highlight, for consistency
      with other highighting we have in the project
  - id       : 1794561251

  **A :** Done: `tf-ts-bug-face` is a pastel red background on the `b` of a `; b` line.

    Light `#ffd9d9`, dark `#4a2323`; the red font and bold are gone. Test renamed to
    `tf-ts-mode-test-bug-type-is-highlighted`; 65 ert tests pass. Committed and pushed in
    c022c9d.

    Deploy: `M-x package-vc-upgrade` for `tf-ts-mode`, then reopen the `.tfmd` buffer.

--------------------------------

- [x] include in agents followups the instructions for deployment (where applicable)
      or important notes the user should be aware of
  - id       : 1794560898

  **A :** Done: rule 6 of `base.md` says a follow-up or closing summary may end with a separate
          `Deploy: ...` and/or `Note: ...` paragraph, only when needed.

    The paragraph is left out when the steps are obvious. A `Deploy:` line was added to the
    rule's example. Copies synced. Committed and pushed in c022c9d.

    Deploy: run `.tf/update.sh` in installed projects to get the new rule.

  **A :** Follow-up: "deploy" is meant broadly, not just a release to prod or test.

    It covers whatever makes the change take effect and be visible and working for the end
    user: build and release, restart a service or editor, upgrade or reload a package, run
    `update.sh` or a migration, rebuild a library, clear a cache. Rule 6 now says so.

--------------------------------

- [x] explicit ask to edit `tasks.tfmd` after agent thinks he finished the work on the task
  - id       : 1794560723

  **D :** We need this to provide the promised opportunity to be able to plan agents next moves
          while he is working on the task. Because now there is high possibility of conflicting
          changes as agent may edit the `tasks.tfmd` while u writing "next moves" in it.

  **A :** Done: step 5 of `tf` in `base.md` now makes the agent ask before it edits `tasks.tfmd`.

    After the work is finished and verified, the agent reports in chat and asks which to do:

    1. close the task;
    2. close and commit;
    3. close, commit and push.

    Only then it edits the file and commits or pushes as chosen. The `A : ` summary records the
    choice; later follow-ups keep the last choice unless the owner says otherwise. README `tf`
    row updated. Copies synced. Chosen: close, commit and push, in c022c9d.

    Deploy: run `.tf/update.sh` in installed projects to get the new rule.

  **A :** Follow-up: the three options came from the owner's answer while planning; the log note
          of the chosen option is part of the `A : ` summary.

  **A :** Follow-up: every edit of `tasks.tfmd` by the agent now needs the owner's explicit
          approval, not only the closing of a task.

    Rule 2 of `base.md` says: say what you are about to write and wait for the answer; an
    approved plan is not that approval. The option chosen in step 5 of `tf` covers the
    follow-ups of that task's session. Step 2 (questions) now asks before recording the answer,
    and step 4 (epic split) needs the approval to write after the plan is approved. Copies
    synced. Committed and pushed in e4d7399, as chosen in step 5.

    Deploy: run `.tf/update.sh` in installed projects to get the new rule.

  **A :** Follow-up: the agent offers the close options as a numbered list, so the owner answers
          with a number.

    Step 5 of `tf` in `base.md` now says "offer the numbered options" instead of asking the
    owner to type the wording; a number or the option's words is accepted. Copies synced.
    Committed and pushed in 04f4496, reflowed in 453c29e, as chosen in step 5.

  **A :** Follow-up: an epic split asks with its own numbered options, "close" replaced by
          "write the split".

    Step 4 of `tf` in `base.md`: after the owner approves the split plan, the agent offers

    1. write the split, 2. write the split and commit, 3. write the split, commit and push,

    and writes `tasks.tfmd` only after the answer. Copies synced. Committed and pushed in
    47132ee, as chosen in step 5.

    Deploy: run `.tf/update.sh` in installed projects to get the new rule.

--------------------------------

- [x] background highlight `C :` and `A :` sections
  - id       : 1794560427

  **D :** Do background highlight in emacs with pastel yellow and pastel blue `C :` and `A :`
          correspondingly.

  **A :** Done: `C :` fields get a pastel yellow background and `A :` fields a pastel blue one.

    * faces `tf-ts-comment-face` and `tf-ts-agent-face`, light and dark values
    * painted by `tf-ts-mode--fontify-fields` from the label's line to the field's last
      non-blank line, `D :` untouched
    * short rows padded to column 100 by overlays in `tf-ts-mode--update-folds`
    * fenced blocks and inline code keep their grey

    README updated; 65 ert tests pass (one added, two adjusted for the new faces). Not
    committed.

  **A :** Follow-up: committed and pushed to `main` in 014cd4c.

    To pick it up in Emacs: `M-x package-vc-upgrade` for `tf-ts-mode`, then restart or reopen
    the `.tfmd` buffer.

--------------------------------

- [x] epic subtasks id should be real and not just increment of parent id
  - id       : 1794219793

  **D :** Right now when epic is splitted into subtask each subtask gets id as increment of parent
          id. This is not correct and should be fixed so epic subtask get it't true id which equals
          to current timestamp.

  **A :** Done: step 4 of `tf` in `base.md` now says each new task gets its own id.

    Root cause: the spec only said how to make the epic's id, so the agent derived the
    subtasks' ids from it. The new bullet: the id is the current unix time in seconds
    (`date +%s`) at creation, never the epic's id plus a number; if taken, the next free
    second. Copies in `.tf/skill`, `.claude/skills/tf` and `.agents/skills/tf` synced. The
    Emacs split already used the current time. Not committed.

  **A :** Follow-up: dropped the "never the epic's id plus a number" clause from the new bullet.

    The rule "current unix time at creation" already excludes it. Copies synced.

  **A :** Follow-up: step 4 of `tf` now points to `## task header` for ids instead of repeating
          the rule.

    Both the epic's own id and each new task's id are "created as `## task header` says"; the
    separate id bullet is gone. Copies synced.

--------------------------------

- [x] agents follow ups improvements
  - id       : 1794219111

  **D :** Agent should create follow ups to be readable by humans. Meaning it could split the follow
          up in paragrpahs, use single tick wrapper blocks and tripple ticks wrapper blocks along
          with lists and enumerations to make the follow up easier to read by human.

  **A :** Done: rule 6 of `base.md` now says how to write a follow-up for a human.

    * first line is the outcome in one sentence, details in short paragraphs
    * names, paths and commands in single backticks, multi-line code in a fenced block
    * several changes or steps as a list or an enumeration

    A fenced example is in the rule. Copies in `.tf/skill`, `.claude/skills/tf` and
    `.agents/skills/tf` synced; README updated. Not committed.

--------------------------------

- [x] session per task approach improvements
  - id       : 1794219004

  **D :** Take into consideration that the last task could be epic split and we should not impose
          session per task approach restriction on it in this case, meaning user can consequently
          make the next `/tf` call for epic or splitted tasks.

  **A :** Done: rule 7 of `base.md` has an exception to one `tf` per session.

    If the session's last `tf` split an epic or worked a task tagged `e<id>`, a new `tf` is
    allowed when it picks that epic or another task of it. Any other item is still declined
    with the warning. Copies synced; README row updated. Not committed.

--------------------------------

- [x] enhance agentic workflow
  - id       : 1794215641

  **D :** Session per task:

    * `-h <n>` history param for `/tf` command, where `n` is number of tasks in `# done` to put
      into context
    * follow ups in the same session puts results as `A :` to the current task of the session
    * rename agent session to the summarized title of the session's task

  **A :** Done: `base.md` (`skill/` and `.tf/skill/`, copies in `.claude/skills/tf` and
          `.agents/skills/tf` synced): `tf [-h <n>]` and `tf <n> [-h <k>]` read the n newest
          `# done` items as context (rule 5); later messages in the session are follow-ups, appended
          as `A : Follow-up: ...` on the session's task (rule 6); a second `tf` in the same session
          is declined with a warning and a request to start a fresh session (rule 7). `SKILL.md` and
          README updated. Session rename skipped by decision (agent can't run `/rename`). Not
          committed.

--------------------------------

- [x] do not use symlink for referencing skills, copy the folder to destinations
  - id       : 1794212954

  **A :** Done: `install.sh` and `update.sh` now remove `.claude/skills/tf` and `.agents/skills/tf`
          (an old symlink included) and `cp -R .tf/skill` into them; `update.sh` refreshes the
          copies after updating `.tf/skill`. README updated. Checked in a scratch repo with pre-made
          symlinks: both became real folders identical to `.tf/skill`. Committed in 18f31de.

  **A :** Follow-up: `update.sh` prints a status line per destination (`created`, `updated`,
          `unchanged`, `symlink replaced by a copy`) and skips the copy when it is unchanged.
          Committed in 3352895.

--------------------------------

- [x] agent comments and follow ups in task body should be `A :`
  - id       : 1793372522

  **D :** Right now agents uses plain `C :` body prop for leaving comments and follow ups. It should
          use `A :` instead

  **A :** Done: `A : ` is the agent's field. base.md (`skill/` and `.tf/skill/`, kept identical):
          task body explains `D`/`C`/`A`, `tf` steps 1-5 write `A : `, `tf migrate` keeps `C : `.
          Grammar `field_label` takes `A`; corpus case added; emacs indent and header-end regexps
          take `A`, ert test added; README updated; dylib rebuilt. `.tf/skill/base.md` had been
          overwritten by `update.sh` with the stale `skill/base.md`: restored and synced. 9 corpus
          and 64 ert tests pass. Not committed.

--------------------------------

- [x] `C-c v` for epic
  - id       : 1793363948

  **D :** `C-c v` for epic should have additional checks. The goal is to minimize the state loss
          on accidental `C-c v` over epic in # todo.

    Allowed states:

    * Epic in todo, all subtasks in todo
    * Epic in todo, some subtasks in todo, some in done
    * Epic in backlog, all subtasks in backlog
    * Epic in done, all subtasks in done

    Allowed states dictate the following rules for `C-c v` over the epic task:

    * Epic in done: move epic and all subtasks
    * Epic in backlog: move epic and all subtasks
    * Epic in todo:
      * Some subtasks in todo, some in done: do nothing
      * All subtasks in done, move epic

  **C :** Done: `C-c C-v` on an epic moves it with its subtasks (tagged `e<id>`): backlog -> todo,
          todo -> done when all are in todo, done -> cancelled, cancelled -> backlog; with some open
          and some done it refuses, with none open the epic alone goes to done. A moved subtask
          updates the epic's `[<n>]`; the last one doesn't close the epic. Not committed.

--------------------------------

- [x] split epic with emacs interactive func
  - id       : 1793363846
  - tags     : epic pre-cli emacs

  **D :** Add a manual way to split epic.

    Before, we need to remove mapping from `C-c C-s` and `C-c C-a` for separators, as we will
    use `C-c C-s` for splitting epic, and separator actions have additional keybindings.

    When user presses `C-c C-s`  he is asked for titles of subtasks. After user types first
    subtitle he presses enter and is asked for the second subttitle, and so on. if user leaves
    empty the subttitle and presses enter, we assume that we collected all subtitles and we
    subtasks for the epic in the same section where the epic task is located, below the epic
    task, with corresponding props.

    The agent should use this function under the hood.

  **C :** Done: reshaped with the owner. A split epic is `- [<n>]`, <n> = open subtasks (todo +
          backlog); grammar `state_split` takes digits (corpus updated, dylib rebuilt). `C-c C-s` is
          `tf-ts-mode-split-epic`: asks titles until an empty one, turns any open task into an epic
          (`; e`, id created if missing), subtasks below it tagged `e<id>` plus the epic's tags;
          separators stay on `C-c SPC` / `C-c S-SPC`. base.md: `[<n>]` state, `tf` asks before
          working an epic's first todo task, `[0]` is closed only on the owner's say, the agent
          splits only unsplit `; e` tasks. README updated. 8 corpus and 63 ert tests pass.
          Not committed.

--------------------------------

- [x] bug task type should be highlighted as red letter `b`
  - id       : 1793356148

  **C :** Done: `tf-ts-bug-face` (error colour, bold) on the `b` of a `; b` line; the `;` marker and
          the other types keep their look. ert test added; 47 tests pass. Not committed.

--------------------------------

- [x] background color should highlight full tripple quote block
  - id       : 1793355894

  **D :** Right now highlight spreads only on text and stops after 100th column.

    Highlight should spread on the whole area between and including tripple quotes lines from
    left side of screen to the right side of screen.

  **C :** Done: `tf-ts-code-face` is `:extend`ed and a font-lock function paints each fenced block
          from the start of the opening fence's line through the newline after the closing fence
          (indent, blank lines, line ends). The past-100 overflow face is skipped inside blocks, so
          the band is not broken. ert test added; 47 tests pass. Not committed.

--------------------------------

- [x] fix tree-sitter err
  - id       : 1793355115
  - type     : b

  **D :** got error:

    ```
        Warning (treesit-font-lock-rules-mismatch): Emacs cannot compile every font-lock rules because a mismatch between the grammar and the rules.  This is most likely due to a mismatch between the font-lock rules defined by the major mode and the tree-sitter grammar.

        This error can be fixed by either downgrading the grammar (tree-sitter-tfmd) on your system, or upgrading the major mode package.  The following are the temporarily disabled features:

        - `title' for tfmd,
        - `state' for tfmd.
    ```

  **C :** Root cause: the installed `~/.emacs.d/tree-sitter/libtree-sitter-tfmd.dylib` was built
          before `state_split` was added to the grammar, so the `state` and `title` rules that use
          it failed to compile. Rebuilt it with `tree-sitter build -o`; no repo change. No warning
          on loading `tasks.tfmd`, 45 ert tests pass.

--------------------------------

- [x] hide any text after 100th column
  - id       : 1793353280
  - tags     : ref pre-cli emacs

  **D :** Usefull for hiding tripple quote block text, which will be used for raw abstracts, which
          can exeed the 100 column limit.

    When cursor is on the tripple quote block - show the full content.

    Tripple block quotes block should be forbidden in task title

  **C :** Done: in fenced blocks the text past column 100 is hidden behind an ellipsis overlay
          (`tf-ts-fold`), refreshed when Emacs is idle after a command; the block at point is shown
          whole. `tf-ts-mode-hide-overflow` turns it off. Triple backticks in a title (or wrapped
          title line) get the warning face; base.md title rule updated. ert tests added; 49 pass.
          Not committed.

--------------------------------

- ~~[ ] ref body property for storing bulk data~~
  - id       : 1793352903
  - tags     : ref pre-cli emacs

  **D :** Add ref body prop: `R :` for storing bulk data references: links, logs, task definitions
          from other systems and other data which is better to reference in separte block
          than keep inline or inside tripplec quotes in the task `D :` or `C :`

    Add new kbd `C-c r` for creating new ref.

    Ref is forbidden in task title.

    In task body `D :` or `C :` every ref should be marked as `R<index>` for example:

    ```
        D : error from logs: `R1`

        R : big big error text multuple times big big error text multuple times big big error textsdf sdklfj sdlkjf lksdj
    ```

    if cursor is on `R<index>` pressing `M-.` (standard go to def in xref emacs) should send
    curso to ref line. Pressing `M-,` return to location before pressing `M-.`.

    When cursor in on the ref, show full line without hiding after 100th column.

    Same highlight as for tripple quotes block.

--------------------------------

- [x] remove # tags and # commands section from the `tasks.tfmd` file
  - id       : 1793289049
  - priority : 70

  **D :** We do not need these sections as they are no use:

    * tags do not need description and the list can be get from the tasks itself
    * commands. we need to think about separate file to list custom commands. skip for now

  **C :** Done: `# tags` and `# commands` removed from `.tf/tasks.tfmd` and the template
          `tasks.tfmd`; base.md, AGENTS.md, SKILL.md and README now describe three sections,
          free-form tags (no registration) and built-in commands only (an unknown `tf <name>` lists
          the built-ins). Grammar loses `text_section` and entries (`src/` regenerated, highlights
          and corpus trimmed); the emacs mode drops the column-0 fence case and its tests moved to
          task bodies. 7 corpus and 44 ert tests pass; `.tf/tasks.tfmd` parses with 0 errors. Not
          committed.

--------------------------------

- ~~[ ] extensibility and customization~~
  - type     : e

  **D :** We need to allow user to create his own commands and extend the functionality of the tf

    * a separate file for custom commands
    * Implement custom plugins - for example transform tasks to folders, or code-first-plugin
      wich searchs for todos and creates tasks for them, binding task to location in the code.
      This plugins can we different executables which are triggerd by custom commands and
      store its state in their dedicated folders inside .tf. In tf.md they can only create
      custom commands and tags

--------------------------------

- [x] divide tags and task type
  - tags     : pre-cli

  **D :** We need to separate task tags from tasks type

    Lets add new prop `;` for enumerating task types (`q (question), b (bug), e (epic)`)

    ```
        - [ ] some task title
            . 1792321201
            ! 100
            ; q
            : cli task_id
    ```

  **C :** We need to have handle the task type token in treesitter grammar and emacs.
          Check for integration with task tag autosnap.

  **C :** Add type `t` (task), the default for `;`. A new task creates only the title line
          `- [ ]` and the `.` id; the other props are implied to have default values: `!` is 50,
          `;` is `t`, `:` is no tags. When sorting by priority (if we get it), an absent `!` means
          50.

  **C :** Done: base.md has `## task type` (`t` default, `q`, `b`, `e`); the tags `?`, `b`, `epic`
          are gone, `tf` steps 2-4 and `tf migrate` use the types; absent `!` is 50, absent `;` is
          `t`, absent `:` is no tags. Grammar and emacs already handled `;`; `C-c C-t` now writes
          only the id (tests updated). Old tags in this file converted to `; ` lines. README
          updated. Not committed.

--------------------------------

- [x] epics format and splitted tasks
  - tags     : pre-cli

  **D :** When epic is split into tasks by agent, the original epic should stay at todo with
          the following format

    ```
        - [-] <title>
            . <task_id>
            : epic
    ```

    If epic had no task id it should be created automatically. Because it will be used
    in the splitted tasks for linking them to epic.

    The tasks which were splitted from it should get tag `e<epic task_id>` which links them to it.
    When all the tasks linked to an epic are done, the epic should be marked as done.

  **C :** Done: a split epic stays in `# todo` as `- [-] <title>` with its id and `; e`, and `tf`
          skips it; its tasks carry the tag `e<epic id>`, and closing the last one closes the epic
          (base.md `tf` steps 1, 4, 5; `## task state`). Grammar: `state_split`, corpus case;
          emacs: font-lock, `C-c C-v` refuses a `[-]` task, test added. README updated. 8 corpus
          and 45 ert tests pass. Not committed.

--------------------------------

- [x] task id and title format
  - tags     : pre-cli

  **D :** We may also want to introduce some task ids. So we can use cli to move tasks across
          statuses. Task id can be represented as unixtimestamp, and be placed in header before
          priority. The format can be the following

    ```
        - [ ] some task title
            . 1792321201
            ! 100
            : cli task_id
    ```
    The task id should be able to be represented as human readable date in UTC in RFC3339 format.
    After we have task id. We can add commands like:

    * `tf new [--tag,t <tag>] [--priority,p <priority>] [--todo,!] <title>`
      which creates new task in backlog unless `!` flag is passed, in which case the task
      is created in todo section. The command returns task id as a result.
    * `tf backlog|todo|done|cancel <task_id>` self described command

    This is a good place to also fixate the title format:
    one sentence, starts with lower case, can be multiline, no empty lines

  **C :** We shall also add task id generation when using emacs command tf-ts-mode-new, and priority
          50. We shall also check if we have corresponding grammar to check task id and priority
          format. We also need to automatically add priority 50 to new task with this command. We
          also need to add keybinding for increase/decrease priority by 10. `C-c h/l` should be
          good. We also need to make sure that tags autosnap puts tag to the last line of header,
          skipping id and priority lines if they are present.

  **C :** Done: base.md documents the id (unix timestamp, UTC, unique; reads as RFC3339) and the
          title format (one sentence, lowercase start, may wrap, no empty lines). Grammar: header
          lines only in the order id, priority, type, tags; a line out of place, repeated or after a
          blank line is a `stray_property` node (warning face), corpus case added. Emacs: `C-c t`
          writes an id (unix time, unique in the buffer) and `! 50`; `C-c h`/`C-c l` priority -/+10
          (0 to 100); `C-c C-i` and eldoc show the id as a date; typing `. `, `! `, `; ` or `: ` on
          a header line moves it to its place. 44 ert tests and 8 corpus tests pass. README updated.
          `tf new` and `tf backlog|todo|done|cancel` left for the cli. Not committed.

--------------------------------

- ~~[ ] C-j is not making proper indent~~
  - tags     : emacs

  **C :** Cancelled: C-j is Emacs's newline without indent when `electric-indent-mode` is on (RET
          indents); kept on purpose. The mode's indenter itself is correct.

--------------------------------

- [x] run update.sh from emacs
  - tags     : emacs

  **D :** Add `tf-ts-mode-update`: asks for confirmation (`yes-or-no-p`), runs `.tf/update.sh` from
          the project root (the directory with `.tf/tasks.tfmd`) asynchronously with its output in a
          buffer, then offers to revert the open `.tfmd` buffers. Errors out if `.tf/update.sh` is
          missing. Test the declined and not-found paths only.

  **C :** Done: `tf-ts-mode-update` on `C-c C-u` asks for confirmation, runs `.tf/update.sh` from
          the project root asynchronously with its output in `*tf update*`, then reverts the
          unmodified `.tfmd` buffers. Tests cover the declined, missing-script and confirmed paths.

--------------------------------

- [x] advance task stage in emacs
  - tags     : emacs

  **D :** Add `tf-ts-mode-advance-task` on `C-c C-v`: moves the task at point one stage forward in
          the loop backlog -> todo -> done -> cancelled -> backlog, with no prompt.

    * find the section (`# todo`, `# backlog`, `# done`) and the state (open, `[x]`, cancelled)
      of the task at point;
    * cut the task and the separator it leaves behind, rewrite the header (`[ ]` for todo and
      backlog, `[x]` for done, `~~[ ] title~~` for cancelled, which stays in `# done`) and
      insert it at the top of the target section with a separator below it; point stays on
      the task;
    * edge cases: empty target section, last task of a section, one undo step for a move;
    * ERT tests for the 4 transitions, an empty target, separators, and the full loop
      returning the original text;
    * document the key in the header of `tf-ts-mode.el` and in the README.

  **C :** Done: `tf-ts-mode-advance-task` on `C-c C-v` moves the task at point one stage on in the
          loop, to the top of the next section, rewriting the header (`~~[ ] ~~` for cancelled, kept
          in `# done`). One undo reverts a move. ERT tests cover the transitions, the empty target
          section and the full loop; the keys are in the file header and the README.

--------------------------------

- [x] emacs mode
  - type     : e
  - tags     : emacs

  **D :** We need to create emacs-mode package for easier integration with emacs.
          For now we can use the `markdown-mode` with corresponding config for `tf.md` files.

    * keybindigs
      * run update.sh with confirmation
      * navigation: jump to next/prev task
      * control: create new task (inserts delimiter and `- [ ]`, putting cursor to correct
        location for title)
      * control: move tags under cursor changing thei status:
        backlog->todo, todo->backlog, todo->done, todo->cancelled. Doing housekeeping
        along the way (marking tasks, removing/adding delimiters).
      * control: add description (check that description does not exist, if it does - add new
        paragraph to description instead)
      * control: add comment
    * set word wrap at 100
    * try to implement proper indenration
    * show vertical ruler at 100
    * set indentation with whitespaces

  **C :** Split into `advance task stage in emacs` and `run update.sh from emacs`, both in `# todo`.
          The other items (navigation, new task, description, comment, wrap at 100, ruler,
          indentation, spaces) were already built.

--------------------------------

- [x] implement ts grammar and indentation and keybindings for emacs
  - tags     : ts

  **D :** We need to implement `grammar.js` and other files in the `tree-sitter-tfmd` dir,
          which I inited as starting point. What should be parsed:

    Indentation:

    * only spaces
    * 2 spaces per indent level
    * when indenting in the indented paragraph, the line break indents the same level as paragraph
      text starts (check indentation in lists, in multiline task titles, in any typed block)

    Task header:

    * `- [ ] <title>`, `- [x] <title>`, `- [ ] ~~title~~`:

    (state open, state closed, state cancelled, title can be multiline)
      *

    * `.`, `!`, `;`, `:`: (id, priority, task type (check in the backlog for reference), tags)

    Task body

    * `D :`, `C :` should have correct spacing and indent
    * numbered and unnumbered lists with indentation and text paragraph indenation

    Keybindings should be limited. We will add more when the tf cli will be ready (backlog)

  **C :** `tree-sitter-tfmd/`: `grammar.js` (line based, no extras; sections, tasks, states incl.
          `- ~~[ ] t~~`, wrapped titles, `. ! ; :` property lines, `D :`/`C :` fields, nested lists,
          fenced blocks, `# tags`/`# commands` entries; any tab, 1- or 3-space indent or
          whitespace-only line becomes one `invalid` node so the rest of the file keeps parsing),
          `queries/highlights.scm`, corpus `test/corpus/sections.txt` (delimiters carry the `:sep`
          suffix because the task separator is a dash line), generated `src/`. Real `.tf/tf.md`
          parses with 0 ERROR nodes (tabs and odd indents show as `invalid`), the tab-expanded copy
          with none. `emacs/tf-ts-mode.el` (Emacs 29+, `.tfmd` only, else `M-x tf-ts-mode`):
          font-lock, spaces-only indentation by tree context (RET aligns to the paragraph's text:
          title 6/8, field 6, list item text, nested lists, opaque fenced blocks), auto-fill at 100,
          101st column, trailing spaces and tabs highlighted, keys `C-c C-n`/`C-p` next/prev task,
          `C-t` new task, `C-d` D field (new paragraph if D exists), `C-m` C field, `C-s`/`C-a`
          separator below/above. `emacs/tf-ts-mode-test.el`: 17 ert tests pass; 6 corpus tests
          pass. Build the library with `tree-sitter build -o DIR/libtree-sitter-tfmd.dylib` first.
          `whitespace-mode` is not used (it is a no-op in batch); `package.json` still has the
          Node binding leftovers. Not committed.

--------------------------------

- [x] maybe still consider using own format, for example `.tfmd`: `tf.md` -> `tasks.tfmd`
  - tags     : pre-emacs

  **D :** `.tfmd` expresses the main name and markdown association as the grammar is simmilar
          to markdown, but is not supposed to be rendered outside a text highlighting and
          indentation help

  **C :** Decided to use custome tree-sitter grammar to support `.tfmd` extension

--------------------------------

- [x] how treesitter helps in tokens colorization and creating your own mode
  - type     : q
  - tags     : pre-emacs

  **D :** Can we implement our own treesitter grammar to add color-mode and indendation styles?
          How smartindent integrated with treesitter?

  **C :** Yes. Write `grammar.js` (sections, task headers, separators, fields) and generate the
          parser; colors come from a `highlights.scm` query, indentation from `indents.scm`
          (Neovim) or `treesit-simple-indent-rules` (Emacs 29+, where highlighting is
          `treesit-font-lock-rules` in elisp). Vim's `smartindent` is a legacy C-like heuristic and
          is not tied to treesitter: Neovim uses `indentexpr` from nvim-treesitter, Emacs uses
          `treesit-indent`. Field continuations aligned at fixed columns may need column rules or
          an external scanner. Cheaper start: reuse the markdown grammar with extra queries.

--------------------------------

- [x] install should not add .tf to .gitignore, fix readme as well;

  **C :** install.sh no longer writes `.gitignore` (dropped `.tf/`, `.claude/skills/tf`,
          `.agents/skills/tf`), so the task list, skill and links are shared through the repo;
          existing lines in installed repos stay. README: the install list loses the gitignore
          bullet and gets a note on how to keep the list private; "Why" drops the gitignore
          remark. Dry-run install in a scratch repo: no `.gitignore`, links and CLAUDE.md/AGENTS.md
          lines in place. Not committed.

--------------------------------

- [x] update README.md

  **D :** We need to add some explicit examples, describe ideology more clearly
          and why someone needs it.
          Be short and clear. Ideology is code-first, llm control, human-first etc...

  **C :** README: the feature bullets became `## Why` (code-first, you control the llm,
          human-first with the git log of `tf.md` as task history, minimal setup); new
          `## Example` with a task before and after `tf` in the current header format; the `tf`
          row in Use mentions questions for epics. Not committed.

--------------------------------

- [x] document rendered-view conventions in base.md
  - tags     : md

  **D :** A short `## markdown` section: the raw view comes first; hard wraps join into
          paragraphs; real breaks are blank lines or list items; no tables, HTML, trailing-space
          or `\` breaks; separators need blank lines (otherwise you get a heading); header lines
          render inline after the title.

  **C :** New `## markdown` section in base.md after `## tags`: raw view first, no raw-side tricks;
          hard wraps join, real breaks are blank lines or list items (no double-space, `\` or
          HTML breaks); no tables or HTML; separators need blank lines; header lines render inline;
          angle brackets in backticks (moved from `## format`), templates in fences; a `#` at line
          start is a heading; a blank-line paragraph inside a field renders as code, or after a
          bullet list as part of its last item. Checked with markdown-it. Not committed.

--------------------------------

- [x] lists inside fields render as nested lists
  - tags     : md

  **D :** Lists at the field's text column (6 spaces) render as a code block. Put list markers 2
          spaces deeper than the field (column 4), wrapping under their own text; reflow
          base.md's command steps and the items in this file. Check with a renderer.

  **C :** base.md `## task body`: lists in a field start after a blank line, marker at column 4,
          wrapped lines under the item's text, nested markers under the parent's text; fenced
          example added. Steps of `tf`, `tf <n>`, `tf migrate` moved to column 4. In this file every
          list moved to that layout, tabs (read as 4) became spaces: the 3 backlog epics, the
          markdown epic, 2 older done items, "update README.md"; `# commands` in the extensibility
          epic got backticks (at line start it rendered as a heading). Checked with markdown-it.
          Not committed.

--------------------------------

- [x] placeholders render in Markdown
  - tags     : md

  **D :** Bare `<var>` is parsed as HTML and disappears in rendered view. Put base.md's templates
          and the tf.md template's `# commands` example in code fences, put prose placeholders in
          backticks, and add a format rule that angle brackets in titles and text go in backticks.

  **C :** base.md: new format rule (angle brackets in titles and text go in backticks, templates
          in code fences); task header, state, body and command entry templates fenced; command
          entry headers are the command in backticks (`` - `tf <n>` ``), including the built-ins;
          `## commands` text says so. tf.md template's `# commands` example the same. In this file,
          bare `<...>` in two `# done` titles and the markdown epic's text got backticks. Checked
          with markdown-it. Not committed.

--------------------------------

- [x] header lines: `! <priority>` and `: <tags>`
  - tags     : md

  **D :** Header becomes the title, then an optional `! <0-100>` line (default 50, higher is more
          urgent; it doesn't change pick order) and an optional `: tag1, tag2` line, both indented
          4 spaces. Built-in tags go back to plain `?`, `b`, `epic` (replaces the `:tag` format).
          Update base.md (task header, tags list, `tf` and `tf migrate` references, `# tags` entry
          form), the tf.md template and the tag lines in this file. Example:

    - [ ] fix login redirect
        ! 100
        : auth, user-flow

  **C :** Header is the title, then optional `! <0-100>` (default 50, higher is more urgent, no
          effect on pick order) and `: tag1, tag2`, both at 4 spaces. base.md: task header,
          built-in tags back to `?`, `b`, `epic`, `tf` steps, `tf migrate` (priority scaled to
          0-100, own tags as `- <tag> <meaning>`); tf.md template `# tags` line; this file's tag
          lines and `# tags` entry converted. Not committed.

--------------------------------

- [x] thought out better integration with markdown features
  - type     : e

  **D :** Consider the following:

    * summarize current usage and think what can be improved for better rendered view
    * we are code-first so unrendered view is our priority:
      * we do not use table or impose stricter rules to make them readable in code view
      * we use explicit delimiter '-'x32 to this end
      * what other limitation can arise from the code-first approach?

    Known problems:

    * the placeholder format we use `<var>` generates problems in rendered view, for example:
      `<n>` in the description of `tf <n>` command is not shown in rendered view.
    * to make a newline the markdown needs double space, we do not want to do it
      as a code-first approach ideology

  **C :** Split (tag `:md`) after questions in plan mode. Checked with markdown-it: bare `<var>`
          disappears as HTML; lists at the field's 6-space column render as a code block (4 spaces
          works); a separator right after a text line becomes a heading; header lines run onto
          the title's line. Code-first limits: no tables, HTML, trailing-space or `\` breaks;
          real breaks are blank lines or list items. New tasks: header lines `! <priority>` and
          `: <tags>`; placeholders render in Markdown; lists inside fields render as nested lists;
          document rendered-view conventions in base.md. base.md `tf` step 4 now asks questions
          in plan mode and says where split tasks go.

--------------------------------

- [x] change tags format from `<tag>` to `:<tag>`

  **D :** Multiple tags version: `:tag1 :tag2 :tag3`

  **C :** Tags line is now `:tag1 :tag2` (each tag starts with `:`, separated by a space). base.md:
          task header, built-in tags `:?`, `:b`, `:epic`, `tf` steps and `tf migrate` mapping
          (own tags as `- :<tag> <meaning>`); tf.md template `# tags` line; this file's epic tags
          converted to `:epic`. Not committed.

--------------------------------

- [x] restructure the .tf folder

  **D :** Leave tf.md file in the root, all other goes to some dir (need to create name for it)

  **C :** `.tf/` now holds tf.md, update.sh, VERSION and `skill/` (SKILL.md, AGENTS.md, base.md);
          the skill links point to `.tf/skill`, CLAUDE.md/AGENTS.md lines to
          `.tf/skill/AGENTS.md`; install.sh also deletes README.md from `.tf`. Same layout in
          the repo. This repo's wiring (CLAUDE.md, AGENTS.md pointer, .gitignore) untracked and
          kept in .git/info/exclude. Not committed.

--------------------------------

- [x] add file VERSION with explicit version of the tf

  **C :** `.tf/VERSION` is generated by install.sh and update.sh from the clone's git: line 1 the
          tag of the commit without `v` (untagged: nearest tag + `-dev`; no tags: empty), line 2
          the full commit hash. update.sh clones with --filter=blob:none (tags needed), replaces
          VERSION with the other files and prints `old -> new`; install.sh prints the version.
          README updated. No release tag created yet. Not committed.

--------------------------------

- [x] possibility for user-defined custom comands in section # commands

  **D :** User may want to create custom commands, or some plugins (in the future)
          may use it as well.

    * The format should be explicitly described as it is done for the # tags section.
    * Make sure all existing commands like `tf`, `tf migrate`, `tf <number>`are described
      in correspondace with the format.

  **C :** New `# commands` section in tf.md: entries `- tf <name> <args>` + `D : `. format.md
          renamed to base.md (format, built-in tags, built-in commands `tf`, `tf <n>`,
          `tf migrate <path>` in the same format). AGENTS.md "Custom commands" section (the
          description decides on approval, else plan first), SKILL.md trigger, README,
          update.sh file list updated. Not committed.

--------------------------------

- [x] extract # info section to separate file, called format.md

  **D :** This will easen the update process and will not litter in tf.md file

    * we can now rename ## custom tags to just # tags as it will not collide with # info ## tags

  **C :** `# info` is now `.tf/format.md`; tf.md is flat: `# todo`, `# backlog`, `# done`, `# tags`
          (`# tasks` wrapper and `## custom tags` gone). update.sh replaces format.md, AGENTS.md,
          SKILL.md and itself, never touches tf.md (no .bak). AGENTS.md, SKILL.md, README.md
          updated. Not committed.

--------------------------------

- [x] add command `tf <integer>` which allows to plan implementation of several tasks from the
      # todo section

  **C :** Added `tf <n>`: AGENTS.md section "Working several items" (first n open `## todo`
          items, questions answered at once, one combined plan and one approval, then each
          item implemented and closed in order; stop if one gets blocked); SKILL.md trigger;
          README Use table row. Not committed.

--------------------------------

- [x] add command `tf migrate` which accepts path and transforms user previous task tracker to .tf

  **D :** If path is a we need to iterate through all files, infer the format and fill tf.md with
          those tasks in the corresponding state. If it is a file - the same.

  **C :** If user previous task tracker had no explicit todo or backlog sections, and infer also
          was not possible to identify tasks as scoped for implementation or backlog than all the
          not done tasks should get to backlog.

  **C :** Document this command and add it to readme in install section

  **C :** Added `tf migrate <path>`: AGENTS.md section "Migrating a tracker" (file or folder,
          format inference, mapping to todo/backlog/done, unplaceable open tasks to backlog,
          preview before writing, appended below existing items, sources untouched); SKILL.md
          trigger; README Install paragraph and Use table row. Not committed.

--------------------------------

- [x] lets be more markdown friednly and use `~[ ] <title>~` for cancelled tasks

  **D :** There are no install yet, so we can freely change # info section, making sure the
          corresponding readme and agents instruction sections are aware of this change.

  **C :** States are now `[ ]` not done, `[x]` done (was `[v]`), `~~[ ] <title>~~` cancelled
          (GFM strikethrough; was `[x]`). Updated `# info` and AGENTS.md (pick only `[ ]`,
          mark done `[x]`, never cancel yourself); done items here converted to `[x]`. README
          and SKILL.md had no state markers. Not committed.

--------------------------------

- [x] remove command tf new, as it is not needed, as the ideology is user
      manages new tasks himself either in todod or backglog section being aware
      of context around

  **D :** Make sure the references to it are removed from other files

  **C :** Removed `tf new` from AGENTS.md (its section), SKILL.md (description and bullet),
          README.md (Use table row; the text after it now says you add items yourself) and
          install.sh's closing message. Not committed.

--------------------------------

- [x] user section name: # Tasks

  **D :** We have name for the # Info - a section which is managed externaly,
          but we have no name for the user section, which is managed by user.
          Lets name it # Tasks

  **C :** tf.md now has `# tasks` (owner's: `## todo`, `## backlog`, `## done`, `## custom tags`)
          above `# info`. AGENTS.md, SKILL.md, README.md and the update.sh comment use the new
          headings; update.sh logic unchanged. Not committed.

--------------------------------

- [x] use in the README.md: `Agents control plane`, `While agent works you plan next moves`

  **C :** Tagline now starts with "Agents control plane:"; added the line "While the agent works,
          you plan the next moves." under it. Not committed.

# backlog

- [ ] tf cli
  - id       : 1796916239
  - tags     : cli

  **D :** One binary, `tf`, for the owner, the agent and the editors: it reads and changes `tf.md`
          the same way for all of them. This task is the goal: each command is a task of its own,
          and this one is closed when they are.

    * `tf init`: task 1796916238, which also starts the project (Rust, the binary `.tf/bin/tf`);
    * `tf list`: task 1796901684;
    * `tf fmt` and `tf lint`: task 1796901683;
    * `tf new` and `tf todo|backlog|done|rip`: task 1796916240;
    * `tf job`: task 1796916241;
    * `tf update` and `tf version`: task 1796916242;
    * `tf migrate <path>` of the first description is not a command: the migration is the job
      1796901681, started with `tf job`.

    The first three are in `# todo`, with the question whether the cli can replace the skills (task
    1796916243); the others wait here.

  **L :**

    * 1796916238
    * 1796901684
    * 1796901683
    * 1796916240
    * 1796916241
    * 1796916242
    * 1796916243

--------------------------------

- [ ] the cli creates a task and moves it between the states
  - id       : 1796916240
  - tags     : cli

  **D :** Left for the cli when the task ids were introduced: `tf new` and
          `tf backlog|todo|done|cancel`.

    * `tf new <title>` writes a task with a fresh id at the top of the ⬜ group, or of the 💤 group
      with `--backlog`;
    * `tf todo|backlog|done|rip <ref>` changes the pic and moves the task to its group; `rip` also
      strikes the title through (task 1796901676);
    * `tf done` refuses while a `<` task is open, and names it (task 1796901675);
    * the editors call these commands instead of keeping their own copy of the rules.

  **L :**

    * 1796901684

--------------------------------

- [ ] the cli runs a job
  - id       : 1796916241
  - tags     : cli

  **D :** `tf job <ref> [<parameter>=<value>]` starts the script of a script job (task 1796901682),
          for the owner and for the agent alike.

    * it builds `.tf/.jobs/<job id>/.venv` from `requirements.txt` when the venv is missing, and
      starts `job.py` with the parameters as arguments;
    * a dry run by default, `--apply` is passed on to the script;
    * an agent job has no script: the command says so and starts nothing;
    * after a run it adds one to `#<runs>` of the job.

    To decide in the plan:

    * the name of the command and the way the parameters are written; not urgent, the agent starts
      the script itself until then.

  **L :**

    * 1796916238
    * 1796901682

--------------------------------

- [ ] the cli updates tf and shows its version
  - id       : 1796916242
  - tags     : cli

  **D :** From the first description of the cli:

    * `tf update` runs `update.sh`, which can then leave the folder the user sees;
    * `tf version` shows the version.

  **L :**

    * 1796916238

# jobs
