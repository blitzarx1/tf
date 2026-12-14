#!/usr/bin/env bash
# Installs or updates tf in $HOME/.tf. It is not kept there: fetch and run it from the repository.
#   curl -fsSL https://raw.githubusercontent.com/blitzarx1/tf/main/install.sh | bash
# Running it again is the update. Needs git and cargo; asks nothing. Never touches an existing
# tf.md or .worktrees, and never makes $HOME/.tf a git repository.
# TF_REPO overrides the repository to clone, TF_REF the branch or tag of it (default: the default
# branch). To try a feature branch, give both the script and the ref of that branch:
#   curl -fsSL .../<branch>/install.sh | TF_REF=<branch> bash
set -euo pipefail

# A missing dependency fails with an error and a link, before anything is changed.
need() {
	command -v "$1" >/dev/null 2>&1 || { echo "tf install: $1 is required, install it: $2" >&2; exit 1; }
}
need git https://git-scm.com
need cargo https://rustup.rs

repo="${TF_REPO:-https://github.com/blitzarx1/tf}"
tf="$HOME/.tf"

# write_version REPO OUT: writes the tf version of the clone REPO to OUT. Line 1 is the release
# tag of the commit (no leading "v"), or the nearest earlier tag plus "-dev", or empty if there are
# no tags; line 2 is the commit hash.
write_version() {
	local tag
	tag="$(git -C "$1" describe --tags --exact-match 2>/dev/null)" \
		|| { tag="$(git -C "$1" describe --tags --abbrev=0 2>/dev/null)" && tag="$tag-dev"; } \
		|| tag=""
	printf '%s\n%s\n' "${tag#v}" "$(git -C "$1" rev-parse HEAD)" > "$2"
}

# show_version FILE: "0.1.0 (a4ac87d)" from a VERSION file, "unknown" if there is none.
show_version() {
	[ -f "$1" ] || { echo unknown; return; }
	local tag hash
	{ read -r tag; read -r hash; } < "$1"
	echo "${tag:+$tag }(${hash:0:7})"
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
# No --depth: describe needs the tags and history (blobs of old versions are still skipped).
git clone -q --filter=blob:none ${TF_REF:+--branch "$TF_REF"} "$repo" "$tmp/tf"
[ -f "$tmp/tf/cli/Cargo.toml" ] || { echo "tf install: no cli/ in ${TF_REF:-the default branch} of $repo" >&2; exit 1; }
write_version "$tmp/tf" "$tmp/tf/VERSION"
old="$(show_version "$tf/VERSION")"
new="$(show_version "$tmp/tf/VERSION")"

# Build first: if it fails, nothing in $tf has changed.
cargo build -q --release --manifest-path "$tmp/tf/cli/Cargo.toml"

mkdir -p "$tf/bin" "$tf/skill"
# Each file is replaced by a rename, never rewritten in place: a running binary or script may be
# reading it.
put() { cp "$1" "$2.new" && mv "$2.new" "$2"; }
put "$tmp/tf/cli/target/release/tf" "$tf/bin/tf"
chmod +x "$tf/bin/tf"
echo "  $tf/bin/tf: installed"
put "$tmp/tf/VERSION" "$tf/VERSION"

# The skills: every file of skill/ (AGENTS.md, SKILL.md, base.md and the sub-skills).
subskills=""
for d in "$tmp/tf/skill"/*/; do
	[ -f "$d/SKILL.md" ] || continue
	name="$(basename "$d")"
	subskills="$subskills $name"
	mkdir -p "$tf/skill/$name"
	put "$d/SKILL.md" "$tf/skill/$name/SKILL.md"
done
for f in AGENTS.md SKILL.md base.md; do put "$tmp/tf/skill/$f" "$tf/skill/$f"; done
echo "  $tf/skill: updated"

# link_skill DIR NAME TARGET: DIR/NAME is a symlink to TARGET (a copy or a wrong link is replaced).
link_skill() {
	if [ -L "$1/$2" ] && [ "$(readlink "$1/$2")" = "$3" ]; then return; fi
	mkdir -p "$1"
	rm -rf "$1/$2"
	ln -s "$3" "$1/$2"
	echo "  $1/$2 -> $3"
}
for dir in "$HOME/.claude/skills" "$HOME/.agents/skills"; do
	link_skill "$dir" tf "$tf/skill"
	for name in $subskills; do link_skill "$dir" "$name" "$tf/skill/$name"; done
done

# add_line FILE LINE: appends LINE to FILE (created if missing) unless it is already there; says
# which of the two happened.
add_line() {
	touch "$1"
	grep -qxF "$2" "$1" && { echo "  $1: unchanged"; return; }
	[ -s "$1" ] && [ -n "$(tail -c1 "$1")" ] && echo >> "$1"
	# Instructions files get a blank line first, so the line isn't glued to the last section.
	case "$1" in *.md) [ -s "$1" ] && echo >> "$1" ;; esac
	echo "$2" >> "$1"
	echo "  $1: added $2"
}
add_line "$HOME/CLAUDE.md" "@.tf/skill/AGENTS.md"                             # Claude Code imports it
add_line "$HOME/AGENTS.md" "Tasks: follow .tf/skill/AGENTS.md (tf task flow)." # Codex reads only the root AGENTS.md

# The task file is the owner's: created only when there is none.
[ -e "$tf/tf.md" ] || { : > "$tf/tf.md"; echo "  $tf/tf.md: created"; }

if [ "$old" = "$new" ]; then
	echo "tf $new in $tf (already up to date)"
else
	echo "tf $old -> $new in $tf"
fi
# The cli on the PATH: the line goes into the startup file of the login shell, once, whatever the
# PATH of this run holds (a caller may have inherited it).
case "$(basename "${SHELL:-}")" in
zsh) rc="$HOME/.zshenv" ;;
bash) rc="$HOME/.bashrc" ;;
*) rc="$HOME/.profile" ;;
esac
add_line "$rc" 'export PATH="$HOME/.tf/bin:$PATH"'
case ":$PATH:" in
*":$tf/bin:"*) ;;
*) echo "open a new shell (or: source $rc) to get tf on the PATH" ;;
esac
