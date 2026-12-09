#!/bin/bash
# Rebuild initramfs last, so it contains live-boot.
set -euo pipefail
torii-splash-setup
update-initramfs -u -k all
