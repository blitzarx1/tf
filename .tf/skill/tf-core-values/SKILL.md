---
name: tf-core-values
description: Use when planning a task of the tf repository, proposing a feature, a job, a script, a custom skill or a cli extension, or when what the owner asks may contradict the core values of tf (deterministic, approachable, local) in `AGENTS.md`.
---

# tf-core-values

Custom skill of this repository (rule 11 of `tf`), for developing tf itself. It is not shipped:
users of tf have their own values. The values and their order are in `## core values` of
`AGENTS.md`; this skill is how to apply them.

1. Check the request and the plan against the three values, in order.
2. When the request contradicts one, say so before planning, naming the value and what it
   conflicts with. The owner decides; a higher value wins over a lower one.
3. In the plan, name for each proposal the value it serves and the value it trades away.
4. A proposed job, script, cli command or extension is checked the same way: the same input must
   give the same result for every agent, whatever extension or cache is there.
