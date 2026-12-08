---
name: tf-update
description: Update tf itself in $HOME/.tf with update.sh (`tf update`). Loaded by the tf skill.
---

# tf-update

Update the tf skills, `base.md`, `VERSION` and `update.sh` of `$HOME/.tf`. It never touches `tasks.tfmd`
or `.worktrees`.

1. Say what you are about to run: `$HOME/.tf/update.sh`. It clones the tf repository and replaces the
   skill files; run it after the owner agrees.
2. Report its output: the old and new version, and the status of each file (`updated`, `unchanged`),
   and of each skill link.
3. Tell the owner what is left to do by hand, if anything: restart the agent so it re-reads the skills;
   in Emacs `package-vc-upgrade`, `C-c C-u` in a `.tfmd` buffer and a restart when the grammar changed.
