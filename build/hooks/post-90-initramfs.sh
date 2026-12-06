#!/bin/bash
# Rebuild initramfs last, so it contains live-boot.
set -euo pipefail
update-initramfs -u -k all
