#!/usr/bin/env bash
# Updates tf in $HOME/.tf: replaces skill/ (AGENTS.md, SKILL.md, base.md and the sub-skills), VERSION and update.sh with
# the latest versions and makes sure the skill links exist. Run it as ~/.tf/update.sh.
# Never touches tf.md, tasks.tfmd or .worktrees.
set -euo pipefail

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

repo="${TF_REPO:-https://github.com/blitzarx1/tf}"
tf="$HOME/.tf"
[ -d "$tf" ] || { echo "no $tf; install first" >&2; exit 1; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
# No --depth: describe needs the tags and history (blobs of old versions are still skipped).
git clone -q --filter=blob:none "$repo" "$tmp/tf"
write_version "$tmp/tf" "$tmp/tf/VERSION"
old="$(show_version "$tf/VERSION")"
new="$(show_version "$tmp/tf/VERSION")"

# The sub-skills: every skill/<name>/SKILL.md of the clone (tf-task, tf-epic, ...).
subskills="$(cd "$tmp/tf/skill" && for d in */; do [ -f "$d/SKILL.md" ] && echo "${d%/}"; done)"
mkdir -p "$tf/skill"
# Each file is replaced by a rename, never rewritten in place: bash may be reading it.
files="skill/base.md skill/AGENTS.md skill/SKILL.md VERSION update.sh"
for s in $subskills; do files="$files skill/$s/SKILL.md"; mkdir -p "$tf/skill/$s"; done
for f in $files; do
	if cmp -s "$tmp/tf/$f" "$tf/$f"; then
		echo "  $f: unchanged"
	else
		cp "$tmp/tf/$f" "$tf/$f.new" && mv "$tf/$f.new" "$tf/$f"
		echo "  $f: updated"
	fi
done
chmod +x "$tf/update.sh"

# The skill links: DIR/tf must point to $tf/skill and DIR/<sub> to $tf/skill/<sub> (a copy or a
# wrong link is replaced).
for dir in "$HOME/.claude/skills" "$HOME/.agents/skills"; do
	for name in tf $subskills; do
		if [ "$name" = tf ]; then target="$tf/skill"; else target="$tf/skill/$name"; fi
		if [ -L "$dir/$name" ] && [ "$(readlink "$dir/$name")" = "$target" ]; then
			echo "  $dir/$name: unchanged"
			continue
		fi
		mkdir -p "$dir"
		rm -rf "$dir/$name"
		ln -s "$target" "$dir/$name"
		echo "  $dir/$name: linked"
	done
done

# tf.md is plain GFM markdown; a leftover tasks.tfmd is the old format and must be migrated.
for old_file in "$tf/tasks.tfmd"; do
	[ -f "$old_file" ] && echo "note: $old_file is in the old format; tf now reads tf.md (migrate it)"
done
if [ "$old" = "$new" ]; then
	echo "tf $new in $tf (already up to date)"
else
	echo "tf updated $old -> $new in $tf"
fi
