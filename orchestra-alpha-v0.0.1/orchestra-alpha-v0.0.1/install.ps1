# SPDX-License-Identifier: Apache-2.0
param(
  [ValidateSet('GUI','Benchmark','Standard','Developer','Full','Portable')][string]$Profile='Benchmark',
  [ValidateSet('source','prebuilt')][string]$Mode='source',
  [string]$InstallDir=$PSScriptRoot,
  [switch]$DryRun,
  [switch]$Yes,
  [switch]$Uninstall,
  [switch]$Recover
)
$ErrorActionPreference='Stop'
$root=$PSScriptRoot
$dest=[IO.Path]::GetFullPath($InstallDir)
$drive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($dest))
$system=[IO.DriveInfo]::new("$env:SystemDrive\")

if($Uninstall){
  Write-Host "Uninstalling AI Orchestra local build artifacts and Start Menu shortcut (preserving models and user data)..."
  if($DryRun){Write-Host '[dry-run] Would remove rust-target, desktop-run.log, and Start Menu shortcut.'; return}
  $lnk=Join-Path ([Environment]::GetFolderPath('Programs')) 'AI Orchestra.lnk'
  if(Test-Path $lnk){Remove-Item -Force $lnk}
  if(Test-Path (Join-Path $dest 'rust-target')){Remove-Item -Recurse -Force (Join-Path $dest 'rust-target')}
  Write-Host 'Uninstall complete.'
  return
}

if($Recover){
  Write-Host 'Recovering from interrupted installation...'
  if(!$DryRun){
    Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $dest 'desktop-run.log')
  }
}

$llama = if(Get-Command llama-server -ErrorAction SilentlyContinue){'found'}else{'none'}
$ollama = if(Get-Command ollama -ErrorAction SilentlyContinue){'found'}else{'none'}
Write-Host "Profile $Profile; mode $Mode; destination $dest; free GiB $([math]::Round($drive.AvailableFreeSpace/1GB,1)); engines(llama-server=$llama, ollama=$ollama)"
if($DryRun){Write-Host 'Would check Python, Rust 1.89.0, MSVC, copy project, test and build. No large models downloaded without authorization.';return}
if($drive.AvailableFreeSpace -lt 15GB -or $system.AvailableFreeSpace -lt 10GB){throw 'Need at least 15 GiB destination and 10 GiB system free; MSVC may require more.'}
if(!$Yes -and (Read-Host 'Install missing dependencies and build? [y/N]') -ne 'y'){return}
function Run([string]$Exe,[string[]]$Arguments){& $Exe @Arguments;if($LASTEXITCODE -ne 0){throw "$Exe failed: $LASTEXITCODE"}}
if(!(Get-Command winget -ErrorAction SilentlyContinue)){throw 'Install Windows App Installer first'}
if(!(Get-Command python -ErrorAction SilentlyContinue)){Run winget @('install','--id','Python.Python.3.12','-e')}
if(!(Get-Command git -ErrorAction SilentlyContinue)){Run winget @('install','--id','Git.Git','-e')}
if($Mode -eq 'source'){
  if(!(Get-Command rustup -ErrorAction SilentlyContinue)){Run winget @('install','--id','Rustlang.Rustup','-e')}
  $env:Path += ';'+$env:USERPROFILE+'\.cargo\bin;'+[Environment]::GetEnvironmentVariable('Path','Machine')+';'+[Environment]::GetEnvironmentVariable('Path','User')
  $vswhere="${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
  $vs=$null
  if(Test-Path $vswhere){$vs=& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath}
  if(!$vs){Run winget @('install','--id','Microsoft.VisualStudio.2022.BuildTools','-e','--override','--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')}
  if(!(Get-Command python -ErrorAction SilentlyContinue) -or !(Get-Command cargo -ErrorAction SilentlyContinue)){throw 'Restart PowerShell and rerun installer to refresh PATH'}
}
if($dest.StartsWith($root.TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'InstallDir must not be inside source tree'}
if($dest -ne $root){New-Item -ItemType Directory -Force $dest | Out-Null; Get-ChildItem $root -Force | Where-Object Name -notin @('.git','data','target','rust-target','cargo-cache','rustup-cache','__pycache__') | Copy-Item -Destination $dest -Recurse -Force}
Set-Location $dest
$env:CARGO_TARGET_DIR=Join-Path $dest 'rust-target'
$env:CARGO_HOME=Join-Path $dest 'cargo-cache'
Run python @('build_guard.py','--storage-only')
if($Mode -eq 'source'){
  if(!(Get-Command rustup -ErrorAction SilentlyContinue)){throw 'Rustup required; install it and rerun'}
  Run rustup @('toolchain','install','1.89.0','--profile','minimal','--component','rustfmt','--component','clippy')
  Run python @('-m','unittest','discover','-s','tests','-v')
  Run python @('build.py','--bootstrap-locks')
  Run python @('adaptive.py','--apply')
} else {
  Write-Host 'Prebuilt mode selected: extract verified orchestra-alpha-windows-x86_64.zip binaries into rust-target\release\ and verify SHA256SUMS.txt.'
}
$exe=Join-Path $env:CARGO_TARGET_DIR 'release\ai-orchestra-desktop.exe'
if(Test-Path $exe){
  $shell=New-Object -ComObject WScript.Shell
  $link=$shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'AI Orchestra.lnk'));$link.TargetPath=$exe;$link.Arguments='"'+$dest+'"';$link.WorkingDirectory=$dest;$link.Save()
}
if($Profile -eq 'Full'){Write-Warning 'External engines and models require manual setup.'}
Write-Host 'Installed. Launch AI Orchestra from Start menu.'
