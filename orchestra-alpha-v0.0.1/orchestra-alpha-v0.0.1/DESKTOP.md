# Native desktop application (experimental)

This is a Rust/egui native Linux frontend, not a browser wrapper. Existing Python orchestration, benchmarks, SQLite and shell tooling remain intact. No Rust compiler or graphical session was available during packaging; the Rust build and GUI are unverified. No performance improvement is claimed. GPU inference still runs in the external engine.

## Setup
Install a current stable Rust toolchain (cargo and rustc) using your distribution or rustup. Install Python 3 and the existing prerequisites in README.md. Native build dependencies vary: Ubuntu/Debian: build-essential pkg-config libgl1-mesa-dev libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev; Fedora: gcc pkgconf-pkg-config mesa-libGL-devel libxkbcommon-devel wayland-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel; Arch: base-devel mesa libxkbcommon wayland libx11 libxcursor libxi libxrandr. For other distributions use equivalent packages or a supported desktop development environment. These package lists are guidance, not tested recipes. Cargo downloads dependencies on first build.

Run `./launch-desktop.sh` from the extracted project. To add a desktop menu entry, run `./install-desktop-entry.sh`. Remove the entry with `rm ~/.local/share/applications/ai-orchestra.desktop`. Keep the project directory in place. No root installation is performed by these scripts.

The native app displays RAM, CPU load averages and NVIDIA telemetry, runs preflight and short machine benchmarks, and launches review-only orchestration for a supplied repository and task. It does not start the inference engine automatically; follow README.md first. It allows one foreground job at a time. Closing the app does not terminate a running job; wait for completion. Logs are written to desktop-run.log and may contain sensitive project findings. Do not share without review. The existing browser dashboard remains available for graphs and historical agent data. Advanced stress tests remain CLI-only and require explicit approval.

## Rust migration policy
Port scheduling and telemetry hot paths only after profiling. Keep Python reference behavior and compare outputs, failure handling, memory, CPU time and end-to-end task latency before replacing it. Native Rust frontend is the first step; no full backend rewrite has been completed. Use cargo check and cargo test on the target before deploying. Existing model and GPU validation limitations remain.
