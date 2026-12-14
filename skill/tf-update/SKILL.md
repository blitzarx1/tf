---
name: tf-update
description: Update tf itself in $HOME/.tf by running the installer again (`tf update`). Loaded by the tf skill.
---

# tf-update

Update the tf skills, `base.md`, `VERSION` and the cli binary `bin/tf` of `$HOME/.tf`. It never
touches `tf.md` or `.worktrees`. The installer is not kept in `$HOME/.tf`; it is fetched from the
repository each time. It needs `git` and `cargo`, and fails with an error and an install link if
one is missing.

1. Say what you are about to run, and run it after the owner agrees:
   `curl -fsSL https://raw.githubusercontent.com/blitzarx1/tf/main/install.sh | bash`
2. Report its output: the old and new version, what was installed, and the status of the skill links.
3. Tell the owner what is left to do by hand, if anything: restart the agent so it re-reads the
   skills; open a new shell so the `PATH` line the installer added to the shell startup file takes effect.
