#!/usr/bin/env python3
"""Verify that a standalone release ZIP archive builds and passes tests in a fresh repository.

Works identically inside the nested development repo or inside an already-extracted
standalone repository without assuming any parent directory layout.
"""
import hashlib
import pathlib
import shutil
import subprocess
import sys
import tempfile
import zipfile

EXCLUDE_DIRS = {"target", "rust-target", "validation-ci", "__pycache__", "data", ".git"}
EXCLUDE_SUFFIXES = (".zip", ".pyc")


def _find_workflow_source(project_root: pathlib.Path) -> pathlib.Path:
    local_wf = project_root / ".github" / "workflows" / "rust-ci.yml"
    if local_wf.is_file():
        return local_wf
    for parent in project_root.parents:
        cand = parent / ".github" / "workflows" / "rust-ci.yml"
        if cand.is_file():
            return cand
    raise FileNotFoundError("Could not locate authoritative .github/workflows/rust-ci.yml")


def _normalized_standalone_workflow(wf_path: pathlib.Path) -> str:
    txt = wf_path.read_text(encoding="utf-8")
    txt = txt.replace("orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/", "")
    txt = txt.replace("orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1", ".")
    return txt


def _sha256_file(p: pathlib.Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    project_root = pathlib.Path(__file__).resolve().parent.parent
    wf_src = _find_workflow_source(project_root)
    standalone_wf_text = _normalized_standalone_workflow(wf_src)

    td = pathlib.Path(tempfile.mkdtemp(prefix="orch-standalone-archive-"))
    try:
        stage = td / "stage" / "orchestra-alpha-v0.0.1"
        shutil.copytree(
            project_root,
            stage,
            ignore=shutil.ignore_patterns(*EXCLUDE_DIRS, *("*" + s for s in EXCLUDE_SUFFIXES)),
        )
        dst_wf = stage / ".github" / "workflows" / "rust-ci.yml"
        dst_wf.parent.mkdir(parents=True, exist_ok=True)
        dst_wf.write_text(standalone_wf_text, encoding="utf-8")

        # Verify no nested-repo path references remain in the standalone workflow
        if "orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1" in standalone_wf_text:
            raise RuntimeError("Standalone workflow still contains nested repository path")

        # Regenerate MANIFEST.sha256 for the staged standalone tree
        manifest_path = stage / "MANIFEST.sha256"
        if manifest_path.exists():
            manifest_path.unlink()
        entries = []
        for f in sorted(p for p in stage.rglob("*") if p.is_file()):
            rel = f.relative_to(stage).as_posix()
            entries.append(f"{_sha256_file(f)}  {rel}")
        manifest_path.write_text("\n".join(entries) + "\n", encoding="utf-8")

        # Pack into a real release ZIP archive
        archive_zip = td / "orchestra-alpha-v0.0.1-standalone-check.zip"
        with zipfile.ZipFile(archive_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
            for f in sorted(p for p in stage.rglob("*") if p.is_file()):
                zf.write(f, f.relative_to(td / "stage").as_posix())

        # Extract the ZIP into a completely separate directory and initialize a fresh git repo
        extract_dir = td / "extracted"
        with zipfile.ZipFile(archive_zip, "r") as zf:
            zf.extractall(extract_dir)
        extracted_root = extract_dir / "orchestra-alpha-v0.0.1"

        # Verify every MANIFEST.sha256 entry in the extracted archive
        manifest_lines = (extracted_root / "MANIFEST.sha256").read_text(encoding="utf-8").splitlines()
        if not manifest_lines:
            raise RuntimeError("Empty MANIFEST.sha256 in extracted archive")
        for line in manifest_lines:
            expected_hash, rel_path = line.split("  ", 1)
            actual_hash = _sha256_file(extracted_root / rel_path)
            if actual_hash != expected_hash:
                raise RuntimeError(f"MANIFEST mismatch for {rel_path}: {actual_hash} != {expected_hash}")

        subprocess.run(["git", "init", "-q"], cwd=extracted_root, check=True)
        subprocess.run(["cargo", "check", "--locked", "--manifest-path", "rust-core/Cargo.toml"], cwd=extracted_root, check=True)
        subprocess.run(["cargo", "test", "--locked", "--manifest-path", "rust-core/Cargo.toml"], cwd=extracted_root, check=True)
        subprocess.run(["cargo", "test", "--locked", "--manifest-path", "desktop/Cargo.toml"], cwd=extracted_root, check=True)
        subprocess.run([sys.executable, "-m", "unittest", "discover", "-s", "tests"], cwd=extracted_root, check=True)
        print(f"STANDALONE_ARCHIVE_VERIFIED_OK manifest_entries={len(manifest_lines)}")
        return 0
    finally:
        shutil.rmtree(td, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
