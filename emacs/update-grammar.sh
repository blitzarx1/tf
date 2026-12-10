#!/usr/bin/env bash
# Builds the markdown tree-sitter grammars (`markdown' and `markdown-inline') and installs them for
# Emacs: tf-ts-mode derives from markdown-ts-mode, which needs both. Needs git and a C compiler
# (cc). Run it once after installing tf-ts-mode and again when you want newer grammars; `C-c C-u`
# in a tf.md buffer runs it after .tf/update.sh.
# The grammars are taken from a fresh clone of $TF_MD_REPO at $TF_MD_REF.
# The libraries go to $TF_TS_DIR. Default: ~/.emacs.d/tree-sitter if ~/.emacs.d exists, else
# ~/.config/emacs/tree-sitter when that dir exists (XDG), else ~/.emacs.d/tree-sitter.
# Emacs keeps a loaded library: restart it afterwards.
set -euo pipefail

repo="${TF_MD_REPO:-https://github.com/tree-sitter-grammars/tree-sitter-markdown}"
ref="${TF_MD_REF:-v0.5.4}"
if [ -z "${TF_TS_DIR:-}" ]; then
	# Emacs uses ~/.emacs.d when it exists, else the XDG dir: never create ~/.emacs.d next to it.
	xdg="${XDG_CONFIG_HOME:-$HOME/.config}/emacs"
	if [ ! -d "$HOME/.emacs.d" ] && [ -d "$xdg" ]; then
		TF_TS_DIR="$xdg/tree-sitter"
	else
		TF_TS_DIR="$HOME/.emacs.d/tree-sitter"
	fi
fi
dest="$TF_TS_DIR"
case "$(uname)" in
	Darwin) ext=dylib ;;
	MINGW*|MSYS*|CYGWIN*) ext=dll ;;
	*) ext=so ;;
esac

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
git clone -q --depth 1 --branch "$ref" "$repo" "$tmp/md"
echo "grammar source: $repo $ref"

mkdir -p "$dest"
for name in markdown markdown-inline; do
	src="$tmp/md/tree-sitter-$name"
	files=("$src/src/parser.c")
	[ -f "$src/src/scanner.c" ] && files+=("$src/src/scanner.c")
	out="$dest/libtree-sitter-$name.$ext"
	# Replaced by a rename, never rewritten in place: a running Emacs may have it mapped.
	cc -shared -fPIC -O2 -I "$src/src" "${files[@]}" -o "$out.new"
	if [ -f "$out" ] && cmp -s "$out.new" "$out"; then
		rm "$out.new"
		echo "$out: unchanged"
	else
		status=created
		[ -f "$out" ] && status=updated
		mv "$out.new" "$out"
		echo "$out: $status"
	fi
done
echo "Restart Emacs to load the grammars."
