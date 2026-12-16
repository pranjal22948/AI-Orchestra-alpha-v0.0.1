# Model advisor validation | Alpha v0.0.1

Scope: Python and browser HTTP regression tests executed in a Linux authoring container, not on the user's Windows laptop or future RTX 5080. The existing validation-local reports are historical Reliability Edition evidence.

| Test | Result |
|---|---|
| Full Python regression suite | PASS, 31 tests |
| Advisor-specific unit tests | PASS, 6 tests (synthetic fixtures) |
| CPU-only example and RTX 5080/32 GiB scenario | PASS, simulated |
| Low disk and unknown WSL host RAM rejection | PASS, fixtures |
| Benchmark import accepts matching operator-attested fixture; rejects mock, wrong hardware, low RAM, high temperature and low accuracy | PASS, synthetic fixtures, not model performance |
| Live inventory command | PASS, container only; no fitting candidate suggested |
| Browser dashboard HTTP API includes candidate shortlist | PASS, loopback integration test, no model |
| Dashboard JavaScript syntax | PASS, node --check |
| Existing model registry comparison | PASS, byte-for-byte identical to Reliability Edition |
| Native Rust GUI button compile/render | BLOCKED, Cargo and graphical environment unavailable |
| Native Windows, WSL real hardware, NVML sensor accuracy | NOT TESTED |
| Actual LLM throughput, quality and target GPU performance | NOT TESTED; no models downloaded or engines launched |

The advisor uses fixed, conservative memory allowances, not architecture-specific cache sizing. The benchmark schema consumes operator-attested evidence; there is no new automatic real-model benchmark collector. The hardware ranking is advisory only.
