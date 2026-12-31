[CmdletBinding()] param([switch]$DryRun)
$ErrorActionPreference='Stop'; $aeRoot=if($env:AE_MCP_AE_ROOT){$env:AE_MCP_AE_ROOT}else{'D:\After Effects'}
$exe=Get-ChildItem -LiteralPath $aeRoot -Filter AfterFX.exe -File -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
if(-not $exe){throw "AfterFX.exe was not found under $aeRoot"}; $dest=Join-Path $exe.DirectoryName 'Scripts\Startup\AE-MCP-Startup.jsx'
if(-not(Test-Path $dest)){Write-Host 'No AE-MCP bridge file found.';exit 0}; if($DryRun){Write-Host "Would remove $dest";exit 0}; Remove-Item -LiteralPath $dest; Write-Host "Removed $dest"

