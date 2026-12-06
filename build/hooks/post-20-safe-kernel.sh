#!/bin/bash
# Add the Debian stable "safe" kernel next to the backports gaming kernel (boot menu fallback).
set -euo pipefail
/usr/sbin/torii-safe-kernel
