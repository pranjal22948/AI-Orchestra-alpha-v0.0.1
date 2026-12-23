<!-- SPDX-License-Identifier: Apache-2.0 -->

# Google Colab Runtime Recovery Procedure (AI Orchestra 2.0)

Colab runtimes are ephemeral. Never rely exclusively on `/content` for permanent storage.

## Checkpointing Before Disconnect

1. Commit all verified changes on `orchestra-2.0-dev` (or the active feature branch).
2. Create a fresh compact Git bundle inside `/content`:
   ```bash
   git bundle create /content/orchestra-checkpoint.bundle --all
   sha256sum /content/orchestra-checkpoint.bundle
   ```
3. Download `/content/orchestra-checkpoint.bundle` and `/content/remote-build-report.json` to `D:\AI-Orchestra-Dev\transfer\` (never `C:`).
4. Verify locally with `git bundle verify` and fetch into the local repository (`D:\AI-Orchestra-Dev\workspace\AI-Orchestra`).
5. Release the Colab session when idle (`colab stop -s orchestra-cpu-dev`) to preserve compute units.

## Recovery After Disconnect

1. Create a fresh CPU session: `colab new -s orchestra-cpu-dev`.
2. Upload the latest verified bundle from `D:\AI-Orchestra-Dev\transfer\` and `colab_setup.py`.
3. Run `colab_setup.py` to reinstall Rust `1.89.0`, apt headers, clone from the bundle, and verify all branch hashes (`git show-ref`).
4. Resume development from the exact recorded commit hash in `PROGRESS.md` / `NEXT-TASKS.md`.
