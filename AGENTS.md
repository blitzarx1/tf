# tf development

Rules for working on this repository (the cli, the skills, the installer). They are not shipped:
`skill/AGENTS.md` is the one installed for users.

## core values

Four values, in order of priority. Keep them in mind in every task: use them as guidelines when
you plan and when you propose features. When what the owner asks contradicts one of them, say so
before you plan, naming the value; the owner decides. A higher value wins over a lower one.

1. **Deterministic.** The same input gives the same result in every agentic flow: the `tf` cli, the
   scripts of jobs and the skills. It also covers indexing of tasks and code (solutions like
   `.codegraph`, maybe our own later): the agent asks an index instead of reading and guessing. It
   saves tokens: what the cli or an index can answer by rule, the agent
   does not work out by reasoning.
2. **Approachable.** Simple, modular, customizable: human-readable code, custom tf skills and
   pluggable extensions of the cli. It makes tf easy to fit into the flows people already have and
   to bend to complex ones.
3. **Local.** The local filesystem; later maybe a sqlite cache baked into the cli. A cache is
   derived from `tf.md`, rebuildable at any time, never the source of truth, and has no interface
   for the user (at most for extensions). It gives security and speed. The result of a command is
   the same with the cache and without it. The state of the ui (the sessions and their logs, the
   layout of the page) is not in `tf.md`: it lives in `$HOME/.tf/.tf.db`, written by the server only; it
   holds nothing about a task, and deleting it loses no task. A plan the owner saved for later is there
   too: its text only, for its tasks are written to `tf.md` when it is saved, so deleting the file loses
   the saved plans and no task. So is the queue of each project: the order in which its saved plans start. So are the last five texts of the window `new task` that were closed and not created:
   they are no tasks yet, and deleting the file loses them. And so are the custom base layers of the page: each is
   the filters and the focused tasks that the owner saved as one layer, and deleting the file loses them and no task.
4. **Small context.** An agent loads what its step needs and nothing twice: the cost of a step is what its
   agent reads. A feature says what it adds to the context of an agent, and what it saves; where a long
   conversation and a fresh agent both work, the owner sees the size and chooses.

## before 1.0.0

Versions before 1.0.0 (the first stable version) carry no backward-compatible code and no cleanup
code: no shims, no migrations, no removal of files of earlier versions, no support for old formats.
Exception: the task explicitly requires it. A one-time cleanup or migration is done manually, or by
an agent once, and is not written into the cli, the installer or the skills.

## times

Every time shown in any interface (the page, the cli, the skills) is in UTC and ends with `UTC`,
each one by itself: `2026-10-18 11:00 UTC`. An age (`5m ago`) has no zone.

## deploy

The deploy of tf puts the finished work on this machine. It needs the work merged into `main` and pushed,
because `tf update` builds what is there:

1. `tf update`: the skills, `base.md` and the cli in `$HOME/.tf`;
2. `tf ui restart`: the server and the page of the new version (an open window keeps its old binary until it is closed and `tf ui` opens it again);
3. `tf session end -`: the session of the agent that deploys is there after the restart, and ends now;
4. the open page loads the new version by itself, and an agent session that already runs keeps the old text of the skills.

The restart loses the plans that background agents are making at that moment: say so in the option. The
agents that implement go on, but the page does not see their end. The owner can do 1 and 2 on the page too
(`check for updates` under the logo): there the restart waits for these agents.
