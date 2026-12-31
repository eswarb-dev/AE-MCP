$ErrorActionPreference='Continue'; Write-Host 'AE-MCP doctor'
foreach($c in 'git','cargo','rustc','node','pwsh'){ $x=Get-Command $c -ErrorAction SilentlyContinue; Write-Host ("{0}: {1}" -f $c, $(if($x){'available'}else{'MISSING'})) }
$root=if($env:AE_MCP_AE_ROOT){$env:AE_MCP_AE_ROOT}else{'D:\After Effects'}; $exe=Get-ChildItem -LiteralPath $root -Filter AfterFX.exe -File -Recurse -ErrorAction SilentlyContinue|Select-Object -First 1
if($exe){Write-Host "AfterFX.exe: $($exe.FullName) / $($exe.VersionInfo.ProductVersion)"}else{Write-Warning "AfterFX.exe not found under $root"}
$hb=Join-Path ([IO.Path]::GetTempPath()) 'ae-mcp\heartbeat.json'; if(Test-Path $hb){Write-Host "Heartbeat file: $hb"}else{Write-Warning 'No heartbeat: bridge is not installed, AE is stopped, or scripting permission is disabled.'}

