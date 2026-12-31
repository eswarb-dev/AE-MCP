[CmdletBinding()] param([switch]$DryRun)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$aeRoot = if ($env:AE_MCP_AE_ROOT) { $env:AE_MCP_AE_ROOT } else { 'D:\After Effects' }
$exe = Get-ChildItem -LiteralPath $aeRoot -Filter AfterFX.exe -File -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $exe) { throw "AfterFX.exe was not found under $aeRoot" }
$version = $exe.VersionInfo.ProductVersion
$target = Join-Path $exe.DirectoryName 'Scripts\Startup'
$source = Join-Path $repo 'bridge\extendscript\ae-mcp-startup.jsx'
$dest = Join-Path $target 'AE-MCP-Startup.jsx'
Write-Host "After Effects: $($exe.FullName) (version $version)"
Write-Host "Bridge target: $dest"
Write-Host 'Manual prerequisite: After Effects > Preferences > Scripting & Expressions > Allow Scripts to Write Files and Access Network.'
if ($DryRun) { Write-Host 'Dry run: no files changed.'; exit 0 }
New-Item -ItemType Directory -Force -Path $target | Out-Null
if (Test-Path $dest) { throw "Refusing to overwrite existing file: $dest" }
Copy-Item -LiteralPath $source -Destination $dest
Write-Host 'Installed project-owned bridge. Restart After Effects to load it.'

