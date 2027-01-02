#!/usr/bin/env bash
# Deletes what Cortex keeps on a Linux computer: the folders with its own name, and its entries in the
# keyring. Asks before each of the two. It deletes nothing else, and says what it leaves.
#
#   uninstall-linux.sh [--dry-run]      # --dry-run shows what there is and deletes nothing
set -euo pipefail

ID=io.github.morgadoo.cortex-desktop
case "${1:-}" in
  "" | --dry-run) ;;
  *) echo "Unknown option: $1. There is only --dry-run." >&2; exit 2 ;;
esac
if [ "$(id -u)" = 0 ] || [[ "${HOME:-}" != /?* ]]; then
  echo "Run this as yourself, without sudo: the data is in your own home folder." >&2
  exit 1
fi
if pgrep -u "$(id -u)" -x cortex-desktop > /dev/null; then
  echo "Cortex is running. Quit it first, from its menu or the tray." >&2
  exit 1
fi

# A folder that is not an absolute path is ignored, as the app does.
base() { if [[ "$1" == /* ]]; then echo "$1"; else echo "$HOME/$2"; fi; }
config=$(base "${XDG_CONFIG_HOME:-}" .config)
found=()
# The second is what an older version left, which this one set aside. The last is the Flatpak's.
for path in "$config/$ID" "$config/$ID-antes-da-v1-"* "$(base "${XDG_DATA_HOME:-}" .local/share)/$ID" \
  "$(base "${XDG_CACHE_HOME:-}" .cache)/$ID" "$HOME/.var/app/$ID"; do
  if [ -e "$path" ] || [ -L "$path" ]; then found+=("$path"); fi
done

# Only a typed yes counts: no answer is a no.
confirm() {
  local reply=""
  read -r -p "$1 Type yes to delete: " reply || echo
  [ "$reply" = yes ]
}

if [ ${#found[@]} = 0 ]; then
  echo "Cortex has no folders here."
else
  echo "Cortex's folders on this computer:"
  du -sh -- "${found[@]}"
  echo "They hold your chats, settings, downloaded models, and the working copies of code tasks, with any work not committed."
fi
if [ "${1:-}" = --dry-run ]; then
  echo "Nothing was deleted."
  exit 0
fi
if [ ${#found[@]} -gt 0 ]; then
  # The keyring has the key of encrypted data, so the keys stay when the data does.
  confirm "This cannot be undone." || { echo "Nothing was deleted."; exit 0; }
  rm -rf --one-file-system -- "${found[@]}"
  echo "The folders were deleted."
fi

if ! command -v secret-tool > /dev/null; then
  echo "Keys may be left: search for $ID in your keyring app and delete what it finds."
elif confirm "Delete the keys and passwords Cortex saved in your keyring too?"; then
  secret-tool clear service "$ID" || true
  # Only whether there is an answer counts, and it is never shown. `lookup` finds nothing in a locked keyring.
  if [ -n "$(secret-tool search --all service "$ID" 2>&1 | head -c 1)" ]; then
    echo "The keys could not all be deleted. Unlock your keyring and run this again." >&2
    exit 1
  fi
  echo "No keys of Cortex are left in the keyring."
else
  echo "The keys stay in your keyring, under $ID."
fi

if [ -e "$HOME/.config/autostart/Cortex.desktop" ]; then
  echo "Left: $HOME/.config/autostart/Cortex.desktop, which starts Cortex when you sign in. Delete it if it is this app's."
fi
echo "Also left: the app itself, your exports, and the containers and volumes of agents (cortex-agent-…)."
