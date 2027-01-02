#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra V18.4 — Optional OpenVINO NPU / CPU / iGPU Inference Adapter.

Target future hardware: Intel Core Ultra 9 290HX Plus (~13 TOPS Intel AI Boost NPU).
On hosts without `/dev/accel/accel0` or OpenVINO runtime (such as the Intel i5-1235U
development host), this adapter NEVER fakes NPU execution: it honestly reports
`HARDWARE_BLOCKED_NO_PHYSICAL_NPU` and falls back to verified CPU/ONNX backends.
"""

from __future__ import annotations

import json
import os
from pathlib import Path


def probe_openvino_npu() -> dict:
    accel_exists = Path("/dev/accel/accel0").exists()
    dri_exists = Path("/dev/dri/renderD128").exists()
    cache_dir = Path(os.environ.get("ORCHESTRA_OPENVINO_CACHE_DIR", Path.home() / ".cache/ai-orchestra/openvino"))
    ov_available = False
    ov_version = None
    devices: list[str] = []
    try:
        import openvino as ov  # type: ignore

        ov_available = True
        ov_version = getattr(ov, "__version__", "unknown")
        devices = list(ov.Core().available_devices)
    except Exception:
        pass

    npu_operational = accel_exists and ov_available and any("NPU" in d.upper() for d in devices)
    return {
        "adapter": "openvino_npu_optional",
        "accel_device_present": accel_exists,
        "igpu_render_node_present": dri_exists,
        "openvino_python_installed": ov_available,
        "openvino_version": ov_version,
        "openvino_devices": devices,
        "npu_operational": npu_operational,
        "status": "OPERATIONAL_NPU" if npu_operational else "HARDWARE_BLOCKED_NO_PHYSICAL_NPU",
        "fallback_backend": "cpu_p_cores_ollama_and_onnxruntime",
        "supported_precisions": ["INT8", "INT4", "FP16"],
        "compiled_cache_dir": str(cache_dir),
        "candidate_workloads": [
            "opic_compile",
            "intent_classification",
            "embeddings_bge_small_minilm",
            "semantic_reranking",
            "silero_vad",
            "openwakeword",
        ],
    }


if __name__ == "__main__":
    print(json.dumps(probe_openvino_npu(), indent=2))
