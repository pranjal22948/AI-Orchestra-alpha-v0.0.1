$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
if(!$env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR=Join-Path $PSScriptRoot 'rust-target'}
$exe=Join-Path $env:CARGO_TARGET_DIR 'release\ai-orchestra-desktop.exe'
if(!(Test-Path $exe)){
    python build_guard.py
    if($LASTEXITCODE){exit $LASTEXITCODE}
    cargo build --release --locked --manifest-path desktop/Cargo.toml
    if($LASTEXITCODE){exit $LASTEXITCODE}
}
& $exe $PSScriptRoot
exit $LASTEXITCODE
