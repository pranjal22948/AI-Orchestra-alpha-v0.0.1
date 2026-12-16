#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
[[ "$PWD" != *%* && "$PWD" != *\"* && "$PWD" != *\\* ]] || exit 2
mkdir -p ~/.config/systemd/user
cat > ~/.config/systemd/user/ai-orchestra-monitor.service <<EOF
[Unit]
Description=AI Orchestra local monitor
[Service]
WorkingDirectory="$PWD"
ExecStart=/usr/bin/python3 "$PWD/monitor.py"
Restart=on-failure
RestartSec=5
[Install]
WantedBy=default.target
EOF
systemctl --user daemon-reload
systemctl --user enable --now ai-orchestra-monitor.service
