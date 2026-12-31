[CmdletBinding()] param()
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot '..\target\release\ae-mcp.exe'
if (-not (Test-Path $exe)) { throw 'Build target not found. Run cargo build --release first.' }
$psi = [Diagnostics.ProcessStartInfo]::new()
$psi.FileName = (Resolve-Path $exe)
$psi.UseShellExecute = $false
$psi.RedirectStandardInput = $true
$psi.RedirectStandardOutput = $true
$psi.RedirectStandardError = $true
$p = [Diagnostics.Process]::new(); $p.StartInfo = $psi
$sw = [Diagnostics.Stopwatch]::StartNew(); [void]$p.Start()
$p.StandardInput.WriteLine('{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"benchmark","version":"0.1"}}}')
$null = $p.StandardOutput.ReadLine(); $sw.Stop(); $p.Refresh()
Write-Output ('release_initialize_ms={0:N2}' -f $sw.Elapsed.TotalMilliseconds)
Write-Output ('working_set_mb={0:N2}' -f ($p.WorkingSet64 / 1MB))
$p.StandardInput.Close(); $null=$p.StandardOutput.ReadToEnd(); $null=$p.StandardError.ReadToEnd(); $p.WaitForExit()
Write-Output 'idle_cpu_percent and bridge p50/p95/p99 require a live, restarted AE bridge; this script does not emit synthetic values.'
