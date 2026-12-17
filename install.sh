#!/usr/bin/env bash
# Installs or updates tf in $HOME/.tf. It is not kept there: fetch and run it from the repository.
#   curl -fsSL https://raw.githubusercontent.com/blitzarx1/tf/main/install.sh | bash
# Running it again is the update. Needs git and cargo, and for the live ui the wasm32 target and
# wasm-bindgen-cli (the build fails with the commands to install them); asks nothing. Never touches an existing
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

# show_version BIN: "0.1.0 (a4ac87d)" from `tf version` of the binary BIN, "unknown" if it has none.
show_version() {
	"$1" version 2>/dev/null || echo unknown
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
# No --depth: describe needs the tags and history (blobs of old versions are still skipped).
echo "cloning $repo"
git clone -q --filter=blob:none ${TF_REF:+--branch "$TF_REF"} "$repo" "$tmp/tf"
[ -f "$tmp/tf/cli/Cargo.toml" ] || { echo "tf install: no cli/ in ${TF_REF:-the default branch} of $repo" >&2; exit 1; }
old="$(show_version "$tf/bin/tf")"

# Build first: if it fails, nothing in $tf has changed.
# The live ui is the long part and the nested cargo of build.rs is hidden: build it here, in sight.
echo "building the live ui for wasm (the first build takes minutes)"
CARGO_TARGET_DIR="$tmp/tf/live-target" cargo build --release --locked --target wasm32-unknown-unknown \
	--manifest-path "$tmp/tf/live/Cargo.toml"
echo "building tf"
TF_LIVE_TARGET_DIR="$tmp/tf/live-target" cargo build --release --manifest-path "$tmp/tf/cli/Cargo.toml"
echo "installing"
new="$(show_version "$tmp/tf/cli/target/release/tf")"

mkdir -p "$tf/bin" "$tf/skill"
# Each file is replaced by a rename, never rewritten in place: a running binary or script may be
# reading it.
put() { cp "$1" "$2.new" && mv "$2.new" "$2"; }
put "$tmp/tf/cli/target/release/tf" "$tf/bin/tf"
chmod +x "$tf/bin/tf"
echo "  $tf/bin/tf: installed"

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

# Codex has no slash commands of skills: a custom prompt makes `/prompts:tf <args>` (`tf <args>`) work.
# Only where Codex is installed; the text is the same on every run, so a run changes nothing.
if [ -d "$HOME/.codex" ]; then
	prompt="$HOME/.codex/prompts/tf.md"
	mkdir -p "$HOME/.codex/prompts"
	printf '%s\n' '---' 'description: tf, the task flow of the nearest .tf: tf, tf <n>, tf <description>, tf -t <ref>, tf -j <ref>, tf update' 'argument-hint: [n | description | -t ref | -j ref | update]' '---' \
		'Use the skill `tf` and run its command `tf $ARGUMENTS` as the skill says.' > "$tmp/codex-tf.md"
	if [ -f "$prompt" ] && cmp -s "$tmp/codex-tf.md" "$prompt"; then echo "  $prompt: unchanged"
	else put "$tmp/codex-tf.md" "$prompt"; echo "  $prompt: installed"; fi
fi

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
