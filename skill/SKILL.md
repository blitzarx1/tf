---
name: tf
description: Work the task file of the nearest .tf (the registered one that holds the current directory, else $HOME/.tf). Use when the owner types "tf" (open the ui and wait for the prompt), "tf <n>" (plan and work the first n open tasks together, with the tasks they are blocked by; `tf 1` is the first), "tf -t <ref>" (works the open task with that id or description), "tf -j <ref>" (runs the job (`!job`) with that id or description), "tf -p <session>" (implements the plan the owner saved in that session, with no planning), "tf <description>" (create a new task from the words and work it in one go) or "tf update".
---

# tf

Read `$HOME/.tf/skill/base.md` (the format, states and links) and query the `tf.md` of the nearest
`.tf` (rule 1) from disk before acting. A command is typed by the owner and run by the agent. The
work of each kind of item is described in its own skill, which you load with the Skill tool when
step 1 below sends you there: `tf-task` (questions, tasks, bugs), `tf-job`,
`tf-followup` (closing, follow-ups, options), `tf-update`.

Plans are made in plan mode (rule 3), also in auto mode.

## what tf gives you

Use these instead of loading everything or working it out: the cli answers by rule, the same way
every time, and what it answers costs no reasoning.

| what | use it | it saves |
|-|-|-|
| levels of context (rule 1) | `tf context <id>...`, then wider only when needed | reading a project to find the few tasks that matter |
| the work of a finished task | `tf work <id>`, then `--diff <path>` or `--plan` | searching the code for what a task made and why |
| the index | `tf list` with its filters, `tf deps`, `tf skills`, `tf roots` | opening files, following links by hand, guessing an order |
| the index of the code, when the last line of `tf skills` is `tf code` | `tf code` prints how to ask it | searching and reading files to find where something is and what a change touches |
| the tags (`base.md`, `## tags`) | `tf tags`, `tf tags --search <text>` | reading tasks to guess what a tag means |
| saved plans (rule 13) | write the plan so that it is enough by itself; `tf -p <session>` implements it | the conversation of the planning, which the implementation does not carry; investigating twice |
| parallel sessions (rule 12) | plan what the play names and nothing more; end your session | waiting: other plans go on beside yours, and the ui keeps implementations apart |

Run `tf` in Bash calls of its own: several `tf` commands and a pipe after one are fine, any other command
(`git`, `cat`, an edit) goes in another call. Say in the description of the call what you want to learn.
The log of the session on the page shows the owner each call, with that goal and with exactly the
output you got; the output of a call that is mixed with other commands is lost there.

## rules

Rules for every command. The numbers are kept; rules 6 and 8 are in `tf-followup`. Custom skills
(rule 11) may refine any step below, except as rule 11 says.

1. The service files of tf (skills, `base.md`, `bin/tf`, `.worktrees`) are always in `$HOME/.tf`;
   the custom skills of the owner are in `.claude/skills` beside a `.tf` (rule 11). The task file is the `tf.md`
   of the nearest `.tf`: of the `.tf` folders registered in the index (`$HOME/.tf/projects`,
   `base.md`, `## projects`), the one whose home folder holds the current directory with the longest
   path (a project's own `.tf`, or `$HOME/.tf` for a folder with none above it); outside `$HOME`,
   `$HOME/.tf/tf.md`. The index decides, not the disk: never search for a `.tf` yourself, above or
   below the current directory. `tf roots` prints the home folder of every registered `.tf` (its
   file is `<root>/.tf/tf.md`), for when you need the tasks of another project. A command that fails
   with `is not registered` met a `.tf` the index does not have: tell the owner, who runs `tf init`
   there (or `tf sync` for all of them); never register it yourself. Tell the owner which `tf.md`
   you work. Read `base.md` and that `tf.md` from disk, even if you read them earlier in the
   session: the owner edits them between commands, so a remembered state is stale. "Reading `tf.md`"
   always means queries of the cli, never the file itself. List available jobs with `tf list --type
   job`.

   **Context by levels.** A session starts with nothing of `tf.md` in the context, and widens it one
   level at a time; go to the next level only when the one before does not answer what you need:

   1. `tf context <id>...`: the headers of both cones of the tasks of the session (what they are
      blocked by and what they block, in every status);
   2. `tf context <id>... --level tags --limit 30`: the tasks that share a tag, the closest first;
   3. `tf list --state all --search <text>`: a fuzzy search by words, the same the page has;
   4. `tf context <id>... --level project`: the rest of the project;
   5. `tf context <id>... --level all`: every other registered `.tf`.

   The headers are your index: keep them, and when one of them looks like it holds what you need (a
   decision, how something was made) read that task alone with `tf list --full --id <id>`. A level
   leaves out the rows of the levels before it, so never print one twice, and never list a whole
   project (`tf list --state all`) to look around.

   **What was done for a finished task** is in its commits and its session. When the work builds on such a
   task, or changes what it made, run `tf work <id>` before you search the code: it prints the files its
   commits changed, in a few lines. `tf work <id> --diff <path>...` shows how it was made, for the files
   you need (a whole diff may be long). `tf work <id> --plan` prints the plan the owner approved: read it
   only when the reasons matter and the description, the notes and the `!question` tasks around it do not
   say them. A diff and a plan are of their day: read a file as it is now before you change it. Never load
   the transcript of an old session, and never resume or fork one for its context: to go on in an old
   conversation is the choice of the owner, on the page (rule 12).

   * For `tf <n>` use `tf list --limit <n>` (`tf 1`: `--limit 1`). These are goals
     in file order. `tf list --next` gives the first work item, which may be a prerequisite.
     Always plan the goal with its dependencies in `tf deps` order.
   * For rule 5, use `tf list --id <id>` and verify the state, or narrow candidates with
     `tf list --scope text -r <pattern>` (add `--type job` for jobs). Escape literal regex
     characters and broaden the search as needed before deciding a reference is unique.
   * Read each selected task or job in full with `tf list --full --id <id>` (repeat
     `--id` for several), with its open prerequisites. The other tasks around it stay headers
     until you need one of them.
   * For rule 9 go by the levels above: the cones, `--level tags`, then `--search` with the words
     of the task. `tf list --state all --scope all -r <pattern>` finds an exact pattern in the
     notes too (a file name, a commit). `tf tags` is the vocabulary: the
     tags and what each means; `tf list --state all --tag <tag> --limit 3` shows tasks of
     one. Recheck affected entries before edits. Report query errors instead of treating them as empty results.
   * For the tasks of other projects never open their `tf.md` by hand: add `--all` (every
     registered `.tf`, in the order of `tf roots`) or `--root <path>` (one of them, a line of
     `tf roots`) to any of the queries above; each row then starts with the path of its `tf.md`.

   The next step is always rule 11 (the custom skills), before plan mode and before any
   investigation. Reading the `tf.md` and the skills is not the plan: do both first.

2. Touch only the items the command works on. Keep the owner's wording and the other items as they
   are; reflow only to stay within the format. The one exception to the wording is a draft
   (`[draft]`): its title and description are reworked, and the cli keeps the original in a note
   (`tf-task`, `## Draft`). Never rip an item (`[rip]`, `~~...~~`) yourself.
   Edit a `tf.md` only after the owner explicitly approves that edit, since the owner may
   be writing in it: say what you are about to write and wait for the answer. An approved plan is
   not that approval, but the end chosen as rule 8 says, in the planning or later, is the one for the close
   and its notes, and covers the follow-ups on the task. Every task you write has an id.

3. Every execution plan (the plans of `tf-task` and `tf-job`, the plan of `tf <n>`) is made in plan
   mode (Claude Code: `EnterPlanMode`), even if the session is in auto mode or another permission
   mode: enter it before investigating (the custom skills of rule 11 come first: reading them is
   not investigating), and leave it only when the owner approves the plan. Never
   write the plan in chat instead. The one exception is `tf -p`: its plan was approved when the owner
   saved it.

4. If the owner types `tf <something>` that is not `update`, a number `<n>`, or a `-t`/`-j`/`-p` flag,
   it is the description of a new task: work it as `tf <description>` says. If nothing follows
   `tf` that makes sense as a description, say so and list the built-ins.

5. Flags `-t <ref>` and `-j <ref>` of `tf` pick an item. `<ref>` is
   a task or job id, or natural-language words. An id matches exactly; words are matched against
   the headings and descriptions of the candidates (`-t`: open tasks, `[todo]` and `[draft]` of any type but `!job`; `-j`: the
   jobs, `!job`). Name the one match in the plan; if several or none match, ask. Several ids after `-t`
   (`tf -t <id> <id>`: the tasks of one play of the page) are worked together, as `tf <n>`
   works its tasks. They don't combine
   with `tf <n>` or `tf <description>` (say so). The text after `-j` may also hold
   the parameter values of the job in natural language (`tf -j release notes for version 2.1`):
   the words that name the job are the reference, the rest are the values; if the split is
   unclear, ask.

7. Session mode: the first `tf` of a session turns it into a tf session, and it stays one: every
   later owner message is judged by the agent, the owner never says what kind it is. By its
   nature:

   * a question about the project: answer it as `tf-task` says (`!question`), recorded when the owner
     approves;
   * work to do (a change, a bug, an idea): a new task, worked as `tf <description>` says: plan
     mode (rule 3), the agent picks the tags, links and projects from the context and the words,
     and keeps the owner's wording in the description; something that works wrong is written as
     a bug (`!bug`, `tf new --agent --bug`);
   * the words of a job (`-j`): `tf-job`;
   * about the task just worked: a follow-up (rule 6);
   * a command of `tf` typed again (`tf <n>`, `-t`; a bare `tf` only says the view is open): worked as the command says, in the same
     session. Its tasks join the ui session only when rule 12 lets them.

   After `tf session end` the owner may go on talking, on the page or in the terminal: the session stays
   ended. Answer, and do the small things they ask for; new work and bugs become drafts in their words
   (`tf new`, without `--agent`), which tf attaches to that session: the owner starts their planning. A
   typed `tf` command works as ever.

   One branch per session: all the tasks of the session are worked on one branch (`## projects`,
   Branches), without asking the owner about it. When the nature is unclear, ask in one line. Every task created or worked is
   handed to a ui session (rule 12) and closed as `tf-followup` says. While the plan is open, new work is
   proposed with it (`tf plan add`; a bug gets its type with `tf type bug <id>` after the commit), so
   that it joins the session; later it has a ui session of its own, started when the one before it ended.

9. Links: the `<` and `>` chips of a task (`base.md`, `## links`) tie it to other tasks, of the
   same `tf.md` or of another registered `.tf` (the id is enough; find such a task with `tf list
   --all`, and link it when the work really depends on it, as for a task of the same file). Before
   planning a task (`tf-task`, `tf-job`, and every item of `tf <n>`), read the headers of
   its cones (`tf context <id>`) and, of the tasks its chips name, the ones the work builds on. While
   analysing and planning, search for the connected tasks by the levels of rule 1 (words, tags and
   the files the work touches) and link every obvious one: the plan names each link in a line of its own,
   with the id, the title and the reason, and approving the plan approves them (rule 2). An
   obvious link is never left out for later, and "linked to nothing" is written in a plan only
   after that search and says what was searched. A new task is written with its links in the
   same step (`--after`, `--before`, or the `<` chips in the text), never without them; a ui
   session of a task with no links shows it alone, which is the symptom. A task counts whatever its state: a `[done]` (or `[rip]`)
   task the work directly builds on is linked too, so that the dependency stays visible once it is
   done. Only direct dependencies: never link the blockers of a blocker, they are reached through
   its chips (one level). A link is written on one task only, `<id` on the
   blocked one (`base.md`, `## links`); never write the other side. To see the deps of a task, and
   what it affects, run `tf deps` (`## deps`) instead of following the chips by hand.
   Where a task came from is another link, `^<id>` (`--cause`): a bug names the task that caused it, a
   question the one that left its case open. It orders nothing, so never write `<` for it: `<` is only for
   what must be done first or what the work builds on.

   State changes and new tasks go through the cli when `tf` is on the `PATH`: `tf new <title> --agent
   [--first] [-t <tag>...] [-d <description>|-d -] [--after <id>...] [--before <id>...]
   [--cause <id>...] [--priority <level>] [-b] [-q|--bug|--job]` (a description is markdown, pass a long one with `-d -` and a heredoc), `tf
   todo|backlog|done|rip <id>...`, `tf type task|bug|question <id>...`, `tf priority
   high|medium|low|none <id>...` (it moves an open task to its priority; `--priority <level>` of `tf new` does the
   same; only when the owner says how important a task is). `tf new --batch <title>...` makes one task of each quoted
   title, with no description (several pieces of work at once). A new task goes to the end of its
   group, as in a queue (the owner's priority is the order of the file, and what is typed later
   waits its turn), before the ones of a low priority; `--first` puts it before the first task of its
   priority, and the agent passes it
   only for a task the session works at once (`tf <description>`, rule 7). The state commands move the task to its group (a
   task that is in it already keeps its place), strike a rip title and refuse a `done` while a `<`
   task is open. `--bug` writes a bug (`!bug`) `-q` a question (`!question`) and `--job` a job (`!job`, `tf-job`); `tf type` sets the type of
   a task that exists, in any status. The type is no status: a state command never changes it, and a
   closed bug stays a bug (`base.md`, `## task type`). An agent always passes `--agent`: without it
   the cli writes a `[draft]` draft, which is what a task typed by the owner is. A title of an agent has at most 50 characters, for it is
   the title of the commit: the cli refuses a longer one. `-t` writes the tags it is
   given and nothing else: the cli never chooses a tag, the agent does (`base.md`, `## tags`), and an
   owner who knows what they are doing may pass `-t` too. With `-t` the commands print what each tag
   means: compare the task with it every time, give a task that does not match another tag, and
   describe a tag that has no description (`tf tags set <tag> <description>`, 10 to 30 words).
   The plan names every description it writes or corrects, with its text; approving the plan approves them, and
   they are written right after `tf plan commit`. Rule 2 still holds: ask before running
   them on `tf.md`. A draft is reworked in the plan (rule 13) and written by `tf plan
   commit`, or with no ui by `tf prepare <id> --title <title> [-d -] [-t <tag>...]
   [--after <id>...] [--before <id>...] [--cause <id>...] [--bug|-q|--task]` (`tf-task`, `## Draft`).

10. Pushes: the work goes on the session branch (`## projects`, Branches) and is pushed there. A
    push or a merge to the default branch of a repository (`main`, `master`, or what `origin/HEAD`
    points to) happens only when the owner chose that option in the question `End session` (rule 8), in the planning
    or after the work; the option names the branch and is marked (`[warning] ... merge into main and push`). The approval of a plan, or an earlier choice of "push",
    is not that choice. Never force-push the default branch.

11. Custom skills: the owner flavors tf with skills of their own. Each is a skill of Claude Code in the home
    folder of a `.tf`, `.claude/skills/tf-<project>-<name>/SKILL.md` (`base.md`, `## custom skills`).
    Discovery is a required step of every command but `update`: it
    comes right after rule 1 and before plan mode (rule 3), in every command and in the first
    message of a session that works an item, also when the current project has none: the
    skills are often in a `.tf` above it. Run `tf skills`: it takes from the index every registered
    `.tf` whose home folder holds the current folder, up to `$HOME` (not including it), the same
    way every time, and prints
    `<name>`, the path of `SKILL.md` and the description, nearest `.tf` first (a line ending in
    `shadowed by <path>` is replaced by the nearer skill: do not load it). `$HOME/.tf/skill` is the
    shipped set, not custom. A last line `tf code` is no skill: the project has an index of its code, so run
    `tf code` before you search or read the code. Without `tf` on the `PATH`, do by hand what the command does: every
    `.claude/skills/tf-*/SKILL.md` in the home folder of the nearest `.tf` and of each registered `.tf` above it (the lines of
    `$HOME/.tf/projects` that hold the current folder), one by one, up to `$HOME`.
    Tell the owner which ones you found
    and where (or that none was found, with the command that said so), and load the ones whose
    description fits the step you are on (the plan, writing a task, a branch, the merge request,
    the close). Load one with the Skill tool, by its `<name>`; read its file only when Claude Code does not
    know that name (a `claude` that was started below a repository does not see a skill above it). When the owner
    wants a new one, `tf skills new <name> -d <description>` makes it, and you write its text.
    The plan names the custom skills it applies and what each changes. Reading these
    files changes nothing, so plan mode does not stop it. They have priority
    over the shipped skills: on a conflict the custom skill wins, the nearest `.tf` over the
    farther ones, and a custom skill whose own `<name>` is the one of a shipped skill (`tf-app-tf-job`) replaces it. Exception: rules 2, 3
    and 10 (the owner's approval before a `tf.md` edit, plan mode, the
    owner's choice before a push to the default branch) cannot be overridden by a custom skill. A custom skill never changes
    the format of `base.md`.

12. Ui session: required, not optional. When `tf` is on the `PATH`, the first action of every
    command of `tf` (but `update`) is `tf ui --quiet` (a bare `tf` runs `tf ui`; `tf ui --no-open` for an agent with
    no screen at hand). It returns at once, so it is a plain command, not a background one. There
    is one ui for the whole machine, with the tasks of every registered `.tf` and the
    sessions of every agent; `tf ui --quiet` starts its server when none runs, opens the ui
    only when it is open nowhere yet, and prints the url; without `--quiet` it also brings the open window to the front. The server is also the orchestrator of the plays:
    a play starts a Claude Code in the background, in plan mode, in a new session or in the one its tasks have; so many plans go on at once. Never stop or restart it (`tf stop`,
    `tf ui restart`) unless the owner asks: the agents of other sessions talk to it, and their questions wait on it
    (the sessions themselves are kept in `$HOME/.tf/.tf.db` and are there again when it starts). An option
    with a deploy that restarts it, chosen by the owner at the end of a session, is such an ask. A
    bare `tf` stops there (`### tf`). The next
    action of `tf <n>`, `-t`, `-j` and `<description>` is the discovery of the custom skills, `tf
    skills` (rule 11); then, for `tf <n>`, `-t` and `-j`, to hand the tasks it picked to the running
    `tf ui`, before plan mode (rule 3) and before anything else: `tf session start <id>...` with
    the picked tasks and the open tasks behind them in the order of `tf deps` (the task the plan is
    for last, or all the tasks of `tf <n>` in file order). It
    changes nothing in `tf.md`, so plan mode does not stop it. For `tf <description>` the task does
    not exist yet: the page shows the session without it as soon as plan mode begins (rule 13), and
    `tf session start` names the task right after `tf plan commit` wrote it. A session belongs to the project of the folder the command is run
    from (the nearest `.tf`), and other sessions, of other agents and projects, may run beside it:
    run the `tf session` commands from the folder of the project, and touch only your own session.
    The owner may pick more tasks on the page (multiselect): run `tf session picked` right before
    `tf session start` (the picked tasks of your project, one id per line, nothing when none or with no
    ui) and start the session with them too: they are tasks of the plan, one line each. A task
    picked later does not join by itself: the owner may add it on the page, as rule 13 says. A ui that is down is no news: never tell the
    owner about it, and never check or start it yourself before the next command of `tf`. A task of a
    running session is locked on the page: it has no play, so nobody plays it a second time while you
    plan. Then plan mode (rule 3) and the plan in `tf deps` order.

    **A task is in one running session at most.** It may go through several, one after another: groomed in
    one, planned in the next, implemented in a third. The next one starts when the one before it is over, and
    from then on what an older agent says of the task is refused. What the approved plan writes joins by
    itself at `tf plan commit`, and an open blocker of a task of the session joins with `tf session update -
    --add <id>`. Any other task is refused, as is one that another running session has: the command prints
    `refused: <reason>` and fails. Do not try another way: go on without that task, and tell the owner the
    reason. `tf session start` prints `started <session>`, a number for the owner: you write `-`, your own running
    session, in every later command. The page plays only the open tasks (`[todo]`, `[draft]`, no job) that no
    running session has. While you work send `tf session update -
    <id> working|blocked|done` when a task starts, is blocked, and is closed, and `tf session step -
    <n>` when you start the step `n` of the plan (rule 13): the ones before it are done then. Send `tf session
    finalize -` when the work is verified and you begin the end the owner chose. An agent has one running
    session: a later `tf session start` with a task of it goes on in it, and one that shares none ends it. When the last task is closed and everything the owner chose
    at the end is done, a deploy included, the last action is `tf session end -`. With no ui running the commands print nothing and succeed: carry on. A
    session is the agent's word to the owner's screen; it changes nothing in `tf.md`. It is also what
    keeps implementations apart: the page starts none in a repository where a session implements, nor
    one that works or waits for a task of it. So always end yours; a session left behind holds the
    repository.

    An agent the ui started (the environment has `TF_AGENT`): you run in the background, for a play
    of the page (`tf -t <ids>`) or for a saved plan (`tf -p <session>`), with no terminal: what you write in chat waits for nobody, and the
    owner answers on the page only. Work the command as in any session: ask with `AskUserQuestion`,
    end the plan with `ExitPlanMode`, and wait there, however long the owner needs. After the
    approval commit the plan (`tf plan commit`), start the session (`tf session start <id>...`, in
    the order of the plan: it goes on in the one the ui registered for the play, whatever
    its tasks), implement, and end the session as the plan says in `## End` (`tf-followup`, rule 5).
    You are in the auto mode then: an action that would still need a permission is denied, so go on
    without it or ask the owner with `AskUserQuestion`. When a tool says that the owner goes on in a terminal, end
    the turn: they resume this session with the line of the page. `tf resume` sets `TF_AGENT_RUN`
    (never unset or change it), by which the ui knows the resumed session as the agent it started;
    from then on you work as any session does.

    The ui may resume your conversation, to plan the tasks of its session or to implement its saved plan: the
    owner chose to go on in it. The message is `/tf -t <ids>` or `/tf -p <session>`: work the open tasks, and
    leave the ones that are done. What you remember is of the day you stopped: read `tf.md` and the code
    again before you change anything. The branch is the one `base.md` says (`## projects`, Branches).

13. Plan-time channel: while you are in plan mode nothing is written to a `tf.md` (rules 2 and 3);
    what you derive goes to the page, in memory, through `tf plan <cmd> - ...` (`-`
    is your own session, also before it has a task, as in `tf <description>`; the
    commands change no `tf.md`, so plan mode allows them). Do it as soon as you know of a task, not
    at the end of the plan: the owner sees it in the graph, as a card with a dashed border.
    Begin with `tf plan guess -`: a line for each task whose tags and links a small model guessed
    before the planning (it may wait half a minute, and prints nothing when there is none). It saw titles
    only, so it is a hint of where to look: check each against the search of rule 9, and never copy it.
    The first step of every plan is its drafts (`[draft]`), before you read any code. The ui grooms them by
    itself when the session starts: `tf plan groomed -` prints what it made of each, with what it left
    open (it may wait a minute, and prints nothing when there is no draft). The plan and the page have these reworks
    already. Check each against the words of the owner and the search of rule 9, for a small model with no tools
    wrote it; what is open is a question of the plan, unless the search answers it. What you change, and a draft
    that was not groomed, you rework from its words and a search of `tf.md`, and send with `tf plan prepare - <id> --title
    <title> [-d -] [-t <tag>...] [--after <id|pN>...] [--before <id|pN>...] [--cause <id|pN>...] [--bug|-q]` (`tf-task`,
    `## Draft`). The page draws it so at once, in the tree of its links, and `tf.md` stays as it is.
    Send it again, in full, when the planning changes the title, the text or the mapping.
    A task that the work needs and that is not written (a blocker, a follow-up) is proposed with
    `tf plan add - <title> [-t <tag>...] [--after <id|pN>...] [-d <text>|-d -]`. Propose the
    tasks before you ask about them: the card of a question hangs after the task its text names (the
    key, `p2`, or the id), else after every open task of the session, else after the first proposal: with several
    tasks name the one it is about, for the answer blocks each task it hangs after. Every question for the owner goes through `AskUserQuestion`, with the
    options you would choose from, the one you recommend first; the owner may always answer in their
    own words. Never write a question in chat or only in the text of the plan.
    **The cause of a question** is found in plan mode, before you ask it: the earlier task that left its case
    open. Look for it by the levels of rule 1 and with `--search` and the words of the question, and
    name it at the end of the question as `^<id>`: `How are they kept apart? (from ^1790000001)`. When no earlier task
    did, name the task you plan: its id, or the key of your proposal (`^p1`). This is no note
    of what the question is about: that task is still named by its key or id without `^`. A question of a plan with no
    `^`, or with one that does not exist, is sent back to you by the hook before the owner sees it. The question
    how a session ends has none. The hooks of tf (`tf
    hook`) bring it to the page, and the owner's answer comes back as the result of the tool. The owner
    may change an answer until the plan is approved: your next question or plan then comes back with the
    new one, which replaces the old. Plan again with it, and ask or end the plan again. They
    may add tasks to the plan until then, too: your next question or plan, or the one that waits, comes back
    with their ids. They are in your session already: read them, make one plan for the old and the new, and
    ask or end the plan again. A plan
    is ended with `ExitPlanMode`, never with the plan as text: it goes the same way, and only it
    gives the owner the option to start the implementation. The owner may approve the plan on the
    page, or refuse it with words that you get as the reason; then change the plan and call it
    again. They may also save it for later (`save as plan`), or `queue` it, and the ui starts it in its turn: tf writes the tasks of the plan and
    keeps its text by itself, and your turn ends; do nothing more for it (no `tf plan commit`, no
    `tf session end`). Another agent implements it with nothing but that text and the tasks, so
    write every plan complete: the files, the decisions with their reasons, the answers of the
    owner, the verification. It may start long after it was made, on a repository that has moved. So the repository as
    it is now is the source of truth of the planning, and what is only so today is no question: never ask about the
    branch that is checked out, uncommitted changes or the work of another session, for the start settles them by
    rule (`base.md`, `## projects`). The first line under the title of every plan is `Base: <short commit of each repository>,
    <date and time> UTC`, and its first step is always `1. regroom: compare with the base (<id>)` (`### tf -p`).
    The last section of every plan is `## Steps`, a numbered list of what is done in
    which order, each step in one short line with its task at the end, by the id or the key:
    `2. the table and its queries (1790000001)`, `3. the docs (p1)`. Three to twelve steps, each one a piece
    of work whose end is seen. The page draws them as the progress of the implementation. A turn that ends in plan mode with neither is sent back to you once by the hook. How the session ends is the last question of
    every plan, with the header `End session` (`tf-followup`, rule 8: load it for the options); the answer is in the plan as `## End`, before
    `## Steps`, and is written as no task. `## End` has one line `Queue: yes` or `Queue: no, <reason>`: only a plan whose
    end merges may be queued (`tf-followup`, rule 8). Run `tf plan check <file of the plan>` before you end the plan: the
    queue makes the same check, and refuses a plan with no such line. A plan that did not ask is sent back to you by the hook. The owner declines, renames
    and answers on the page: read it with `tf plan answers -` and `tf plan list -` before
    you finish the plan, and plan with what stands. Run `tf plan changes <n>` (`n` is the number
    it printed last, `0` the first time) before the plan is final and after the approval: it lists
    the tasks that other agents wrote to the project meanwhile, so that you can re-evaluate the
    plan. At the approval of the plan, with the first action after it, run `tf plan commit -`:
    under the lock of the file it writes the proposals that stand as `[todo]` tasks, in order,
    prepares the drafts as `tf prepare` does, and writes
    every answered question as a closed question task (`[done]` `!question`, the answer as its `C:`, in the
    owner's words), a `<` link of the task it is about and with `^` for its cause: never write the answers anywhere else. The
    decisions behind a task are read there later (`tf context <id>` lists them);
    the approval of the plan is the approval of that edit. `tf plan discard -` forgets the plan.
    When the owner drops the plan and nothing is left to approve, run it, end the session when it has
    tasks (`tf session end -`), say so in chat and end the turn: no `ExitPlanMode` for a plan of nothing.
    A session with no task leaves the page by itself.
    The plan lives in the memory of the server only: a restart loses it, and you propose it
    again. With no ui the commands print nothing and succeed, and only `commit` says so and
    fails: write the tasks with `tf new` and the drafts with `tf prepare`, as the plan says.

## deps

The links order the work (`base.md`, `## links`). The deps of a task are its upper cone: the tasks
that block it, directly or through others. Whenever you work a task (`tf`, `tf <n>`, `tf
<description>`, `-t`) or answer a question about one, run `tf deps` for it instead of following the
chips by hand; it is the way to know what comes before the task and what the task affects.

* the dependencies, what must be done first: `tf deps <id>` prints the open tasks behind it
  (`[todo]` `[draft]` `[backlog]`; a type stands after the status, `123[todo !bug]`) in a valid order, the task last and marked `*`; `tf deps -f <id>` adds the closed
  ones, for the picture. Run it at the start of the plan;
* the impact, what the task affects: `tf deps -r <id>` prints the tasks it blocks, directly or
  through others, the task first (`-f` for the closed ones too). Name them in the plan: what waits
  for this task, what its close unblocks, and, when a change touches what those tasks assume, what
  to look at in them. Run it before closing too, to name in the options what the close unblocks;
* `tf deps --ref <ref> <id>` reads `tf.md` from a git ref (`main`) instead of the checkout, for the
  state of the default branch while another branch is checked out;
* a task printed as `<id>[<state>]@<folder>` is a task of another registered `.tf`, whose home
  folder is `<folder>` (relative to `$HOME`): read it with `tf list --all --full --id <id>`. It is
  a dep like any other: an open one is planned in the same plan, worked in
  its own project (`base.md`, `## projects`: several repositories mean a worktree) and closed with
  the cli run from that project, because a state command moves only the tasks of the nearest
  `tf.md`;
* `tf deps -t <id>` (a tree, `-tv` downwards) when the shape matters: which tasks are independent,
  where the branches rejoin (a task drawn again is planned once; `...` after it means its blockers
  are drawn elsewhere), where to stop. The line is one valid order of a graph that may have
  several.

For the task `tf` picks, the plan follows the output of `tf deps <id>`:

* every open task behind it (`[todo]`, `[draft]` or `[backlog]`) is planned in the same plan, in the order of the
  output, the deepest first, then the task itself. The plan says so explicitly and names every task
  it covers and the order;
* a `[rip]` task among them (`tf deps -f`) is named in the plan: it unblocks, but the task it blocked
  may make no sense any more; a `[backlog]` task is named as promoted by the plan; a `<` to a job (`!job`) means
  the job is run as part of the work (`tf-job`);
* each task of the plan is closed on its own (`tf-followup`), and never before all its `<` tasks
  are `[done]`;
* when the deps are too much for one go, the plan still lists all of them and says where it
  proposes to stop; the tasks that get finished are closed and the goal stays open.

## commands

### `tf`

Open the ui and wait for the owner. It is the entry of the tf session mode (rule 7): no
task is picked, nothing is planned.

1. Rule 12: run `tf ui` (one view for every project). Tell the owner which `tf.md` and the url of the view, and that you wait for a
   message here; a play on the page starts an agent of its own. Without `tf` on the `PATH` say
   so and wait for the message.
2. A message of the owner is judged as rule 7 says.

### `tf -t <ref>` and `tf -j <ref>`

Work the open task `-t` names (rule 5), or run the job `-j` names.

1. Rule 11: the custom skills first (`tf skills`), before anything else but `tf ui --quiet`. Then take
   the open task (`[todo]` or `[draft]`) that `<ref>` names. With `-j`, go to `tf-job` instead. Never
   pick a `[backlog]` task or a job otherwise. Work it with the tasks behind it, as `## deps` says.

Then, by the type (`tf list` prints it as the first chip) and the status:

* `!question` a question: load `tf-task`; it is answered, not implemented;
* no type, a task: load `tf-task`;
* `!bug` a bug: load `tf-task`, it finds the root cause first;
* `[draft]`, of any type, a draft of the owner, not prepared: load `tf-task`, its plan proposes the title, the description and the tags (`## Draft`);
* `-j <ref>`: load `tf-job`;
* when the work is finished: load `tf-followup`, it closes the item and handles later messages.

### `tf -p <session>`

Implement the plan the owner saved in the session with that number (`save as plan`), with no planning: the owner approved
this text, and starting it is the word to implement it. It is the one command that works a task without
plan mode (rule 3). The ui starts it on `start implementation` of a saved plan; the owner may type it
in a terminal too.

1. Rule 11: the custom skills (`tf skills`), for the branch and the close. Then `tf plan show <session>`
   prints the tasks and the plan. When it fails the plan is outdated or gone: change nothing, say
   which tasks were changed, and ask with `AskUserQuestion` whether to plan them again (`tf -t`).
2. `tf session start <id>...` with the tasks of the plan, in its order.
3. Regroom: the first step of every plan, also of one that starts right at its approval, where it mostly finds nothing. The
   repository as it is now is the source of truth, and the plan is adapted to it:
   * `git log --oneline <base>..` and `git diff --stat <base>` in each repository, with the commit of the line `Base:` (when
     git does not know it any more, `git log --since` with its time), and `tf list --state done --limit 20` for the tasks that were closed since;
   * nothing of it touches what the plan names: go on at once. Else read the files the plan names that changed, and
     the closed tasks it builds on, and no more;
   * what leaves the approved result and decisions as they are you adapt by yourself (moved code, another name, a
     helper that is there now), and say it in the `A:` note of the task;
   * ask with `AskUserQuestion`, all in one call, only when something the owner approved has to change (a decision, the
     scope, the result, the end), or when a task is done already or makes no sense any more. A question stops the
     implementation in the background and the queue behind it: ask nothing else.
4. Implement what the plan says, in its order. The plan is your context: but for the regrooming do not investigate again
   what it settles, and load more only by the levels of rule 1. When you find later that something the owner
   approved has to change, ask then, by the same measure.
5. Close each task and end the session as `## End` of the plan and `tf-followup` say (rule 5), without asking.

### `tf <n>`

Work the first `<n>` open tasks together (`tf 1` is the first one). Pick them in file order:
the tasks that are `[todo]` or `[draft]` (not `[done]`, `[rip]` or `[backlog]`, and no job); every open task of the loaded `tf.md` counts,
there is no filter by the current folder. The tasks behind them (`## deps`) are part of their plans
and are not counted. If fewer are open, take those and say so; if none, say so and stop.

0. Rule 11: the custom skills first (`tf skills`), before anything else but `tf ui --quiet`.
1. Questions (`!question`) among them: answer in the same reply and close them as `tf-task` and `tf-followup`
   say.
2. Tasks: one plan (plan mode, rule 3) for all of them, with a section per task in file order,
   plus what they share (common files, the order the links give, conflicts between their specs, one `## End`).
   Ask all open questions at once.
3. The ui session is already running (rule 12, started before the plan); after the owner approves
   the plan once, add the tasks the plan grows by, then implement the tasks one by one. Close them as `tf-followup` says, with the one end of the plan.
4. If a task gets blocked midway, stop there and report it; leave it and the tasks after it open.

### `tf <description>`

Create a task from the owner's words and work it in one go. The description is natural language
(not a number, not `update`, not starting with `-t`/`-j`/`-p`); rule 7 applies (it is worked in the session mode).
The new task is not picked from the file; it is made by this command.

1. Read `base.md` and the nearest `tf.md` (rule 1), then discover the custom skills (rule 11:
   `tf skills`). Read the tasks that look connected, and propose links in the plan (rule 9).
2. Enter plan mode (rule 3) and investigate. Propose the task with `tf plan add - ...` (rule 13)
   as soon as its title is clear. The first item of the plan is always "create the
   task": the heading with `[todo]`, the title, the type (`!bug` for a bug, `!question` for a question), the tags it picks (`base.md`, `## tags`) (one sentence, lowercase start), the
   id (a unix timestamp, unique in the file), the header lines that differ from the default and the
   description with the owner's words kept as they are; a job is not created this way. It also names the `.tf`
   that gets it and its projects (`## projects`), and puts it first of the open tasks (`tf new
   --first`: it is the work of this session, not a task that waits in the queue). When the
   words are several pieces of work, the plan makes several tasks and links them (rule 9). The next
   items are the plan of `tf-task`.
3. Right after the approval write the task with `tf plan commit -` (it prints the ids it wrote; put
   the task first of the open ones when others are open), then start the ui session (rule 12)
   with them. The owner's approval of the plan is the approval to write that task (the exception to
   rule 2: the plan holds the exact text). With no ui, or for a bug or a question, write it
   with `tf new`, and `tf plan discard -` the proposal. Then work it as `tf-task` says.
4. Close it as `tf-followup` says; until then it stays open.

### `tf update`

Update tf itself: load `tf-update`.
