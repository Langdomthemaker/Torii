#!/bin/bash
# Runs in the chroot BEFORE the overlay is copied.
# Divert Debian's identity files so base-files upgrades never overwrite Torii's versions.
set -euo pipefail
for f in /usr/lib/os-release /etc/issue /etc/issue.net; do
  dpkg-divert --package torii --no-rename --quiet --add "$f"
done
