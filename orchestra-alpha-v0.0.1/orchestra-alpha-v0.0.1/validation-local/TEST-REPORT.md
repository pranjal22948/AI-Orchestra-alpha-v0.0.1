# AI Orchestra Alpha v0.0.1 - execution report

Environment: {'os': 'Linux-6.18.64-x86_64-with-glibc2.41', 'python': '3.13.5', 'wsl': False}

| Test | Status | Evidence |
|---|---|---|
| python-regression | PASS | {'command': ['/opt/pyvenv/bin/python', '-m', 'unittest', 'discover', '-s', 'tests', '-v'], 'exit_code': 0, 'log': 'logs/python-regression.log'} |
| shell-syntax | PASS | {'scripts': 16} |
| linux-sandbox-probe | BLOCKED | Linux Bubblewrap runtime unavailable |
| short-python-benchmark | PASS | {'sha256_mib_s': 1276.9847205290016, 'cached_copy_mib_s': 19833.10549685263, 'environment': 'Linux-6.18.64-x86_64-with-glibc2.41', 'scope': 'short Python proxy, not RTX 5080, GPU, disk or Rust comparison'} |
| installer-dry-run | PASS | {'command': ['bash', 'install.sh', '--profile', 'headless', '--dry-run'], 'exit_code': 0, 'log': 'logs/installer-dry-run.log'} |
| rust-cargo-tests | BLOCKED | Cargo unavailable |
| rust-model-free-dag | BLOCKED | Compiled Rust core unavailable |
| rust-monitor-http | BLOCKED | Compiled Rust core unavailable |
| rust-nvml-fallback | BLOCKED | Compiled Rust core unavailable |
| native-gui-rendering | BLOCKED | Requires interactive desktop |
| native-windows-vm-isolation | BLOCKED | Requires actual enabled Windows Sandbox and approved disposable fixture |
| nvml-physical-accuracy | BLOCKED | Requires NVIDIA GPU and driver |
| basalt-real-inference | BLOCKED | Requires verified engine and user supplied compatible model |
| llama-real-inference | BLOCKED | Requires verified engine and user supplied compatible model |
| rtx5080-32gb-tuning | BLOCKED | Requires target physical hardware |
