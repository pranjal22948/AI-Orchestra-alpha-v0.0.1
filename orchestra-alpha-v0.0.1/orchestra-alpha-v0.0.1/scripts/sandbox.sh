#!/usr/bin/env bash
set -euo pipefail
[[ $# -ge 2 ]] || { echo 'Usage: sandbox.sh DEDICATED_FIXTURE COMMAND [ARGS...]' >&2; exit 2; }
command -v bwrap >/dev/null || { echo 'Bubblewrap unavailable; execution blocked' >&2; exit 3; }
repo=$(realpath -e -- "$1"); shift
[[ -d "$repo" && "$repo" != / && "$repo" != "$(realpath -- "$HOME")" && "$repo" != /home && "$repo" != /mnt && "$repo" != /usr && "$repo" != /etc && "$repo" != /proc && "$repo" != /sys && "$repo" != /dev ]] || { echo 'Refusing broad host mount' >&2; exit 2; }
# Explicit workspace is visible read-only. Use a disposable fixture without secrets.
# No host root, home, network, GPU, or writable host mount. No direct-execution fallback.
args=(--unshare-all --die-with-parent --new-session --clearenv --cap-drop ALL --ro-bind /usr /usr --proc /proc --dev /dev --tmpfs /tmp --tmpfs /home --dir /workspace --ro-bind "$repo" /workspace --chdir /workspace --setenv PATH /usr/bin:/bin --setenv HOME /tmp --setenv TMPDIR /tmp)
for d in /bin /lib /lib64 /sbin; do [[ ! -e "$d" ]] || args+=(--ro-bind "$d" "$d"); done
exec bwrap "${args[@]}" -- "$@"
