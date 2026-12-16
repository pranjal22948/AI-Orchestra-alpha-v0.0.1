# Adaptive alpha: Linux 32 GB / 64 GB

Based exclusively on the supplied Refined archive. Windows installers from later editions are not included. Existing model registry is unchanged.

## Setup
Ubuntu Server or Debian: `bash install.sh --profile headless --yes`.
CachyOS/Arch and Fedora use the same command with their package manager. Desktop: install Rust first, then `bash install.sh --profile desktop --yes`. Preview with `--dry-run`. The installer installs baseline dependencies, not GPU drivers, engines or models. RAM policy is auto-detected; `--ram-profile 32gb` is an assertion of intent, not a forced memory override. Do not use on a nearly full disk. WSL virtual capacity is not host free space.

`python3 adaptive.py --headless` previews policy; `python3 adaptive.py --headless --apply` writes settings and backs up the previous file to config/settings.json.bak. Restore by copying that backup while engines are stopped. 32 GB starts with two slots, 8192 tokens per slot and 5120 MiB available host reserve (6144 desktop). 64 GB starts with four slots. These are not measured fit guarantees. Stop engines before changing settings.

## Engines
Install a compatible llama.cpp CUDA build as described in README. Start with a small verified GGUF:

```
python3 adaptive.py --engine llama --binary /path/to/llama-server --model /path/to/model.gguf
```

Basalt is experimental. Obtain a verified compatible executable and configuration from its upstream documentation. Ensure loopback binding, port 8080, model alias local-main, and server context/concurrency consistent with config/settings.json. Start with one slot if uncertain. The launcher assumes `serve --config` syntax; verify with your installed version. No automatic pack conversion or expert placement is implemented.

```
python3 adaptive.py --engine basalt --binary /path/to/basalt --basalt-config /path/to/config.json
```

Only one supervised engine can run at once. Stop it with Ctrl+C before switching. The supervisor polls available memory, swap-out, PSI and GPU temperature; it terminates its child process group on sustained pressure or missing/hot GPU telemetry. It cannot guarantee prevention of rapid OOM. It does not supervise engines launched outside this command. No automatic fallback or engine tournament is implemented. Use existing benchmark scripts to compare manually. No hardware power settings are changed.

## Headless dashboard
`python3 monitor.py` or `bash headless-service.sh` for a systemd user service (requires user systemd). It starts at user login, not necessarily at boot. Stop with `systemctl --user disable --now ai-orchestra-monitor.service`. Remote access: `ssh -L 8765:127.0.0.1:8765 user@server`, then open localhost:8765. No public listener or remote execution API. Dashboard includes swap and PSI. Existing GUI remains optional.

## Validation
Run `python3 -m unittest discover -s tests -v`. Real CUDA, Basalt, distro installs, GUI and systemd need target testing. No automatic model downloads. No Windows support added in this branch.
