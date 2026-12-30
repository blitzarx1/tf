---
name: tf-tf-core-values
description: Use when planning a task of the tf repository, proposing a feature, a job, a script, a custom skill or a cli extension, or when what the owner asks may contradict the core values of tf (deterministic, approachable, local, small context) in `AGENTS.md`.
---

# tf-tf-core-values

Custom skill of this repository (rule 11 of `tf`), for developing tf itself. It is not shipped:
users of tf have their own values. The values and their order are in `## core values` of
`AGENTS.md`; this skill is how to apply them.

1. Check the request and the plan against the four values, in order.
2. When the request contradicts one, say so before planning, naming the value and what it
   conflicts with. The owner decides; a higher value wins over a lower one.
3. In the plan, name for each proposal the value it serves and the value it trades away.
4. A proposed job, script, cli command or extension is checked the same way: the same input must
   give the same result for every agent, whatever extension or cache is there.

## what tf gives an agent

What there is already, by the value it serves. Use it while you work on tf, and build on it: a
proposal that makes an agent load or work out what one of these answers is against value 1.

* **Deterministic**: the levels of context (`tf context`: cones, tags, project, all) and the search
  (`tf list --search`, one matcher in `search/` for the cli and the page) give the same rows to
  every agent, and only the ones it asks for. The order of the work is `tf deps`. Whether a saved
  plan is outdated is a comparison of hashes, and whether two implementations may run together is
  one function of the server (`held` in `cli/src/live.rs`), and so is which session has a task
  (`attached`): none is judged by a model.
* **Approachable**: a plan is a text the owner reads, saves and starts later; the skills say how to
  use all of this in plain words, and a custom skill may refine it.
* **Local**: the tasks of a saved plan are in `tf.md`, its text in `$HOME/.tf/.tf.db`; parallel
  sessions meet in the live server of this machine and nowhere else.
* **Small context**: a task goes through several sessions, one for each stage when the owner wants it, and needs
  none of their conversations: the plan is enough by itself, so a fresh agent can implement it.

What each saves: a level of context saves the rest of the file (measure it: `tf context <id> | wc
-c` against `wc -c .tf/tf.md`), a saved plan saves the conversation that made it, parallel plans
save the owner's waiting. A new feature says in its plan which of these it saves, and how much.
