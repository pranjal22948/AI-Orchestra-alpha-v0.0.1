# Model Advisor test isolation — Alpha v0.0.1

Base archive SHA-256: `47a8c6f11579c9eedd364c1263818f593b3bfaaa4d7598b4f758bdbf55409cd8`.

The agent reported a failure at the first benchmark-order assertion. The clean base archive passed all six advisor tests and 31 total Python tests. The first assertion uses 70 C for both candidates, not 81 C; the latter temperature is introduced for the second assertion. The clean fixture returns Q6, then Q4 after Q6 reaches 81 C, then no result after Q4 accuracy drops to 0.5.

A reproducible potential cause: in a disposable extraction only, changing `min_ram_mib` from 8192 to 10240 produced `AssertionError: None != 'rana-9b-q6'` at the first assertion. The fixture reports only 10000 MiB minimum available RAM, so the safety guard correctly rejects both results. The agent's actual configuration and full traceback were not provided; this is not a confirmed diagnosis of its specific run.

Changes: advisor unit tests use a temporary explicit RAM-policy fixture, not the user's live settings. A new regression test verifies that an increased reserve still rejects otherwise valid evidence. No production code or safety policy is altered.

Execution in the Linux authoring environment: 32/32 Python tests passed with original settings; 7/7 advisor tests passed when the source-tree settings were temporarily set to 10240 MiB. Original settings restored. Test logs supplied separately. No real inference, Rust compilation, Windows/WSL execution or physical GPU testing was performed in this round.

The reported WSL cache `SQLITE_IOERR_CORRUPTFS`, `EIO`, and executable-format errors are not a successful storage-health assessment. Stop large builds, back up important files to healthy storage, verify Windows host drive and WSL virtual disk health, and do not run filesystem repair on a mounted filesystem. Respect the existing build guard. The reported actual lockfiles and compiler logs were not attached, so no lockfile has been added from another edition.
