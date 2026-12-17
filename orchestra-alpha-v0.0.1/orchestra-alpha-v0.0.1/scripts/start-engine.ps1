param([Parameter(Mandatory=$true)][string]$Model,[string]$Engine='llama-server.exe',[int]$Port=8080,[int]$GpuLayers=99)
$ErrorActionPreference='Stop'
if(!(Test-Path -LiteralPath $Model -PathType Leaf)){throw 'Model file missing'}
$c=Get-Content (Join-Path $PSScriptRoot '../config/settings.json') -Raw | ConvertFrom-Json
& $Engine -m $Model --alias local-main --host 127.0.0.1 --port $Port -ngl $GpuLayers -c $c.context_pool --parallel $c.slots -fa on -ctk q8_0 -ctv q8_0
exit $LASTEXITCODE
