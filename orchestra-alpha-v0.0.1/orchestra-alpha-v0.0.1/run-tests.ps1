param([switch]$Rust)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
python -m unittest discover -s tests -v
if($LASTEXITCODE){exit $LASTEXITCODE}
if($Rust){python build_guard.py;if($LASTEXITCODE){exit $LASTEXITCODE};cargo test --locked --manifest-path rust-core/Cargo.toml;exit $LASTEXITCODE}
