#!/bin/sh
# Drop the runner image's Microsoft apt source before any `apt-get` in CI.
#
# GitHub's ubuntu runner images ship a source for packages.microsoft.com. When that repository answers `403 Forbidden`
# or "is no longer signed", `apt-get update` exits 100 and kills every step that runs apt: the desktop bundle's
# libraries and Playwright's `install --with-deps`. This repository installs nothing from that source, so the root-cause
# fix is to remove it, here, in one place. Every step that runs apt calls this script first.
#
# Only that source goes. Any other apt error still fails the step (`set -e`).
#
#   sh tools/ci/apt-sources.sh        # needs sudo (the runner has it) unless run as root
set -eu

dir=/etc/apt/sources.list.d
sudo=""
[ "$(id -u)" -eq 0 ] || sudo="sudo"

[ -d "$dir" ] || exit 0

# Deb822 (`*.sources`) and one-line (`*.list`) files that point at the Microsoft package repository.
for f in "$dir"/*.list "$dir"/*.sources; do
  [ -f "$f" ] || continue
  if grep -q 'packages\.microsoft\.com' "$f"; then
    echo "apt-sources: removing $f (packages.microsoft.com)"
    $sudo rm -f -- "$f"
  fi
done

# The main file may name it too; strip only the matching lines.
if [ -f /etc/apt/sources.list ] && grep -q 'packages\.microsoft\.com' /etc/apt/sources.list; then
  echo "apt-sources: removing packages.microsoft.com lines from /etc/apt/sources.list"
  $sudo sed -i '/packages\.microsoft\.com/d' /etc/apt/sources.list
fi
