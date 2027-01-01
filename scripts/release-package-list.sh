#!/usr/bin/env bash
# Makes the list of reported packages that every package of one release carries (design D10 of
# openspec/changes/trusted-packages). When OSV's files cannot be fetched, or give a list far too
# short, it takes the one attached to the newest release that has one, and says so.
#
#   scripts/release-package-list.sh src-tauri/package-list.gz
#
# The second way needs `gh` with GH_TOKEN and GITHUB_REPOSITORY. src-tauri/tauri.packages.conf.json
# puts the file among the package's resources; it is never committed.
set -euo pipefail

out=$(realpath -m "${1:?usage: scripts/release-package-list.sh path/to/package-list.gz}")
here=$(cd "$(dirname "$0")" && pwd)
# On 31 December 2026 there were 264,338 reports, and they are seldom taken away.
least=200000
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

whole() { # a list that opens to its end, of the layout the app reads, with enough reports
    gzip -t "$1" 2>/dev/null || return 1
    zcat "$1" | awk -F '\t' -v least="$least" \
        'NR == 1 { good = $1 == "cortex-package-list" && $2 == 2 && $5 >= least; rows = $4 } END { exit !(good && NR == rows + 1) }'
}

for try in 1 2 3; do
    if python3 "$here/build-package-list.py" --download --from "$tmp/osv" --out "$tmp/new.gz" && whole "$tmp/new.gz"; then
        mv "$tmp/new.gz" "$out"
        if zcat "$out" | awk 'NR == 1 { missing = $NF == "no-attacks" } END { exit !missing }'; then
            echo "::warning::ENISA's file could not be used, so this list does not say what is already used in attacks."
        fi
        exit 0
    fi
    echo "release-package-list: try $try gave no whole list" >&2
    sleep $((try * ${CORTEX_LIST_WAIT:-20}))
done

for tag in $(gh release list --repo "$GITHUB_REPOSITORY" --exclude-drafts --limit 20 --json tagName --jq '.[].tagName'); do
    rm -f "$tmp/package-list.gz"
    if gh release download "$tag" --repo "$GITHUB_REPOSITORY" --pattern package-list.gz --dir "$tmp" 2>/dev/null && whole "$tmp/package-list.gz"; then
        mv "$tmp/package-list.gz" "$out"
        echo "::warning::OSV's files gave no whole list, so this build carries the one of $tag."
        exit 0
    fi
done
echo "::error::No list of reported packages: OSV's files gave none, and no release has one." >&2
exit 1
