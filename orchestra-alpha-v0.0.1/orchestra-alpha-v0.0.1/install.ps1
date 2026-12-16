param([ValidateSet('GUI','Benchmark','Standard','Developer','Full','Portable')][string]$Profile='Benchmark',[string]$InstallDir=$PSScriptRoot,[switch]$DryRun,[switch]$Yes)
$ErrorActionPreference='Stop'
$root=$PSScriptRoot
$dest=[IO.Path]::GetFullPath($InstallDir)
$drive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($dest))
$system=[IO.DriveInfo]::new("$env:SystemDrive\")
Write-Host "Profile $Profile; destination $dest; free GiB $([math]::Round($drive.AvailableFreeSpace/1GB,1))"
if($DryRun){Write-Host 'Would check Python, Rust, MSVC, copy project, test and build. No models downloaded.';return}
if($drive.AvailableFreeSpace -lt 15GB -or $system.AvailableFreeSpace -lt 10GB){throw 'Need at least 15 GiB destination and 10 GiB system free; MSVC may require more.'}
if(!$Yes -and (Read-Host 'Install missing dependencies and build? [y/N]') -ne 'y'){return}
function Run([string]$Exe,[string[]]$Arguments){& $Exe @Arguments;if($LASTEXITCODE -ne 0){throw "$Exe failed: $LASTEXITCODE"}}
if(!(Get-Command winget -ErrorAction SilentlyContinue)){throw 'Install Windows App Installer first'}
if(!(Get-Command python -ErrorAction SilentlyContinue)){Run winget @('install','--id','Python.Python.3.12','-e')}
if(!(Get-Command git -ErrorAction SilentlyContinue)){Run winget @('install','--id','Git.Git','-e')}
if(!(Get-Command rustup -ErrorAction SilentlyContinue)){Run winget @('install','--id','Rustlang.Rustup','-e')}
$env:Path += ';'+$env:USERPROFILE+'\.cargo\bin;'+[Environment]::GetEnvironmentVariable('Path','Machine')+';'+[Environment]::GetEnvironmentVariable('Path','User')
$vswhere="${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs=$null
if(Test-Path $vswhere){$vs=& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath}
if(!$vs){Run winget @('install','--id','Microsoft.VisualStudio.2022.BuildTools','-e','--override','--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')}
if(!(Get-Command python -ErrorAction SilentlyContinue) -or !(Get-Command cargo -ErrorAction SilentlyContinue)){throw 'Restart PowerShell and rerun installer to refresh PATH'}
if($dest.StartsWith($root.TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'InstallDir must not be inside source tree'}
if($dest -ne $root){New-Item -ItemType Directory -Force $dest | Out-Null; Get-ChildItem $root -Force | Where-Object Name -notin @('.git','data','target','rust-target','cargo-cache','rustup-cache','__pycache__') | Copy-Item -Destination $dest -Recurse -Force}
Set-Location $dest
$env:CARGO_TARGET_DIR=Join-Path $dest 'rust-target'
$env:CARGO_HOME=Join-Path $dest 'cargo-cache'
Run python @('build_guard.py','--storage-only')
if(!(Get-Command rustup -ErrorAction SilentlyContinue)){throw 'Rustup required; install it and rerun'}
Run rustup @('toolchain','install','1.88.0','--profile','minimal','--component','rustfmt','--component','clippy')
Run python @('-m','unittest','discover','-s','tests','-v')
Run python @('build.py','--bootstrap-locks')
Run python @('adaptive.py','--apply')
$exe=Join-Path $env:CARGO_TARGET_DIR 'release\ai-orchestra-desktop.exe'
$shell=New-Object -ComObject WScript.Shell
$link=$shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'AI Orchestra.lnk'));$link.TargetPath=$exe;$link.Arguments='"'+$dest+'"';$link.WorkingDirectory=$dest;$link.Save()
if($Profile -eq 'Full'){Write-Warning 'External engines and models require manual setup.'}
Write-Host 'Installed. Launch AI Orchestra from Start menu. Optional LibreHardwareMonitor setup in README.'
