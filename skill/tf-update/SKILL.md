---
name: tf-update
description: Update tf itself in $HOME/.tf with the cli command `tf update`. Loaded by the tf skill.
---

# tf-update

Update the tf skills, `base.md` and the cli binary `bin/tf` of `$HOME/.tf` with the
command `tf update` of the cli. It works from any folder, never touches `tf.md` or `.worktrees`, and
needs `git` and `cargo` (it fails with an error and an install link if one is missing).

1. Say what you are about to run, and run it after the owner agrees: `tf update`. If `tf` is not on
   the PATH, run `$HOME/.tf/bin/tf update`; if there is no cli yet, the installer:
   `curl -fsSL https://raw.githubusercontent.com/blitzarx1/tf/main/install.sh | bash`
2. Report its output. When it says tf is already the latest it changed nothing (`tf update --force`
   updates anyway). Otherwise: the old and new version and the list of files it touched (it lists every
   one).
3. Tell the owner what is left to do by hand, if anything: restart the agent so it re-reads the
   skills; open a new shell if it added the `PATH` line to the shell startup file.
