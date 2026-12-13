#!/usr/bin/env bash
set -euo pipefail
repo=$(realpath "$1"); shift
# No host home, network, GPU, or writable host project mount.
args=(--unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr --proc /proc --dev /dev --tmpfs /tmp --tmpfs /home --dir /workspace --ro-bind "$repo" /workspace --chdir /workspace --setenv PATH /usr/bin:/bin --setenv HOME /tmp)
for d in /bin /lib /lib64 /sbin; do [[ ! -e "$d" ]] || args+=(--ro-bind "$d" "$d"); done
exec bwrap "${args[@]}" "$@"
