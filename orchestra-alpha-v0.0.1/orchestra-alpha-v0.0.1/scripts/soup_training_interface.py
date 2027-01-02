#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""V18.3 Phase 12 — Soup v0.78.0 Experimental Offline Training Interface.

Prepares curated verified training datasets, enforces provenance + privacy redaction,
deterministic train/dev/held-out separation, and LoRA adapter registry with rollback.
NEVER downloads large weights or executes unauthorized GPU training.
Prefers resident QLoRA when the target model fits in VRAM; selects Soup layer streaming
only when VRAM is constrained (e.g., 14B-32B+ on 4-8 GB VRAM).
"""

from __future__ import annotations

import hashlib
import json
import re
from dataclasses import asdict, dataclass
from pathlib import Path

SECRET_RE = re.compile(r"(sk-[A-Za-z0-9]{16,}|ghp_[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]+ PRIVATE KEY-----)")


@dataclass(frozen=True)
class VerifiedTrainingExample:
    example_id: str
    prompt: str
    completion: str
    provenance: str
    level6_verified: bool


def privacy_filter_ok(example: VerifiedTrainingExample) -> bool:
    if not example.level6_verified or not example.provenance.strip():
        return False
    combined = f"{example.prompt}\n{example.completion}"
    return SECRET_RE.search(combined) is None


def split_curated_dataset(
    examples: list[VerifiedTrainingExample],
) -> dict[str, list[dict]]:
    splits: dict[str, list[dict]] = {"train": [], "dev": [], "held_out": []}
    for ex in examples:
        if not privacy_filter_ok(ex):
            continue
        bucket = int(hashlib.sha256(ex.example_id.encode("utf-8")).hexdigest()[:8], 16) % 10
        if bucket < 7:
            splits["train"].append(asdict(ex))
        elif bucket < 9:
            splits["dev"].append(asdict(ex))
        else:
            splits["held_out"].append(asdict(ex))
    return splits


def recommend_training_backend(model_params_b: float, available_vram_gb: float) -> str:
    """Prefer resident QLoRA when model fits in VRAM; use Soup layer streaming only when constrained."""
    est_qlora_vram_gb = model_params_b * 0.75 + 1.5
    if available_vram_gb >= est_qlora_vram_gb:
        return "resident_qlora"
    return "soup_v0_78_layer_streaming_experimental"


def register_adapter(registry_path: Path, adapter_id: str, base_model: str, eval_score: float, sha256: str) -> dict:
    reg = json.loads(registry_path.read_text(encoding="utf-8")) if registry_path.is_file() else {"active": None, "adapters": []}
    reg["adapters"].append({
        "adapter_id": adapter_id,
        "base_model": base_model,
        "eval_score": eval_score,
        "sha256": sha256,
    })
    reg["active"] = adapter_id
    registry_path.write_text(json.dumps(reg, indent=2), encoding="utf-8")
    return reg


def rollback_adapter(registry_path: Path) -> str | None:
    reg = json.loads(registry_path.read_text(encoding="utf-8"))
    if len(reg.get("adapters", [])) < 2:
        return None
    reg["adapters"].pop()
    reg["active"] = reg["adapters"][-1]["adapter_id"]
    registry_path.write_text(json.dumps(reg, indent=2), encoding="utf-8")
    return reg["active"]
