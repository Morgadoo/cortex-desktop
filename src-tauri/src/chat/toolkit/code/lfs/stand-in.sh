#!/bin/sh
# What the tests need of `git-lfs` where it is not installed, for a remote that is a folder:
# `push --object-id origin <id>...` and `smudge`, with Git LFS's layout of the content.
here=$(git rev-parse --git-common-dir)/lfs/objects
there=$(git remote get-url origin)/lfs/objects
at() { echo "$1" | sed 's|^\(..\)\(..\).*|\1/\2/&|'; }
copy() { mkdir -p "$(dirname "$2")" && cp "$1" "$2"; }
case $1 in
push)
    shift 3
    for id; do
        path=$(at "$id")
        [ -f "$here/$path" ] || { echo "Unable to stat $path" >&2; exit 2; }
        copy "$here/$path" "$there/$path" || exit 2
    done
    ;;
smudge)
    path=$(at "$(sed -n 's/^oid sha256://p')")
    [ -f "$here/$path" ] || copy "$there/$path" "$here/$path" || exit 2
    cat "$here/$path"
    ;;
*) exit 2 ;;
esac
