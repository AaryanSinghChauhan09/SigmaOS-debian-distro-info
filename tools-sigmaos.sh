#!/usr/bin/env bash
# SigmaOS interconnect hook for SigmaOS-debian-distro-info.
set -euo pipefail
cmd="${1:-status}"
case "$cmd" in
  status) echo "debian-distro-info: $(command -v debian-distro-info || echo 'sigmaos build pending')" ;;
  *) echo "usage: tools-sigmaos.sh {status}" >&2; exit 2 ;;
esac
