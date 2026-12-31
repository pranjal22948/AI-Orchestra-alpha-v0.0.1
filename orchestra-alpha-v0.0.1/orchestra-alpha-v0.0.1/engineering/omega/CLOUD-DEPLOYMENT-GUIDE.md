# AI Orchestra Headless Cloud — Deployment Guide (V16)

## Architecture
Headless Orchestra Cloud runs the exact same audited `orchestra-core` Rust binary with **zero graphical dependencies** (`gui_enabled: false`), **zero competing databases** (single SQLite WAL + sqlite-vec + FTS5 + Loro CRDT store), and **loopback-only default binding** (`127.0.0.1:7878`).

## Three Measured Resource Profiles
Verify host admission before starting the service:
```bash
orchestra-core omega cloud-profile micro-relay
orchestra-core omega cloud-profile standard-cloud
orchestra-core omega cloud-profile full-personal-cloud
```

| Profile | Target Host RAM | Min Admitted RAM | Max RSS Budget | Local LLM | Included Capabilities |
|---|---:|---:|---:|---|---|
| **`micro-relay`** | `1–2 GiB` | `512 MiB` | `256 MiB` | Disabled | Authenticated device coordination, memory sync, mission queue, lightweight API, health monitoring |
| **`standard-cloud`** | `4–6 GiB` | `2,048 MiB` | `1,024 MiB` | Disabled | Micro Relay + Persistent Memory Fabric, Orchestra Wiki, Nexus gateway, scheduled research, lightweight Web Intelligence |
| **`full-personal-cloud`** | `8–12 GiB` | `6,144 MiB` | `4,096 MiB` | Optional small CPU | Standard Cloud + expanded agent coordination, optional small CPU inference, optional offline speech, resource-aware scheduling |

## Security & Untrusted-Host Posture
1. **Treat every remote VPS as potentially untrusted.** Never replicate private Vault keys or raw personal documents unless explicitly authorized.
2. **Loopback-only by default:** `orchestra-core serve --bind 127.0.0.1:7878` exposes zero public ports. Expose only over an owner-authorized encrypted tunnel (SSH port-forwarding, WireGuard, or owner-approved overlay).
3. **Cryptographic Pairing & Revocation:** Use `orchestra-core omega cloud-invite`, `cloud-complete-pair`, `cloud-verify-session`, and `cloud-revoke` for scoped device access and instant session revocation.
4. **Hardened Systemd & Container Artifacts:**
   - [deploy/cloud/orchestra-cloud.service](../../deploy/cloud/orchestra-cloud.service) (`MemoryMax`, `ProtectSystem=strict`, `NoNewPrivileges=true`, `PrivateTmp=true`)
   - [deploy/cloud/Dockerfile](../../deploy/cloud/Dockerfile) (non-root UID `10001`, `HEALTHCHECK`)
   - [deploy/cloud/logrotate-orchestra.conf](../../deploy/cloud/logrotate-orchestra.conf) (`14` daily rotations, `50M` cap)
5. **Encrypted Backups:** Export `$ORCHESTRA_DATA_ROOT` snapshots encrypted client-side with `age` or `gpg` before offsite upload.
