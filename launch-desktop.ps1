$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$env:CARGO_TARGET_DIR=Join-Path $PSScriptRoot 'rust-target'
cargo run --release --manifest-path desktop/Cargo.toml -- $PSScriptRoot
exit $LASTEXITCODE
