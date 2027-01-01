# Updates an installed and a portable ttlcd with the packages in dist, offered by a local server
# as version 99.0.0. They hold the same program, so an extra byte marks the old one.
$ErrorActionPreference = 'Stop'
$web = "$env:RUNNER_TEMP\web"; New-Item -ItemType Directory -Force $web | Out-Null
$assets = foreach ($end in 'windows-x64-setup.exe', 'windows-x64.zip') {
  $n = "ttlcd-99.0.0-$end"
  Copy-Item (Get-Item "dist\ttlcd-*-$end") "$web\$n"
  @{ name = $n; size = (Get-Item "$web\$n").Length; digest = 'sha256:' + (Get-FileHash "$web\$n").Hash.ToLower(); browser_download_url = "http://127.0.0.1:8123/$n" }
}
@{ tag_name = 'v99.0.0'; assets = @($assets) } | ConvertTo-Json -Depth 4 | Set-Content "$web\latest.json"
$srv = Start-Process python -ArgumentList '-m', 'http.server', '8123', '--bind', '127.0.0.1', '--directory', $web -PassThru -WindowStyle Hidden
$env:TTLCD_UPDATE_API = 'http://127.0.0.1:8123/latest.json'
Get-Process ttlcd -ErrorAction SilentlyContinue | Stop-Process

function Test-Update($dir) {
  $exe = "$dir\ttlcd.exe"
  $good = (Get-FileHash $exe).Hash
  [IO.File]::AppendAllText($exe, 'x')
  Remove-Item -Recurse -Force "$env:LOCALAPPDATA\ttlcd\update" -ErrorAction SilentlyContinue
  $p = Start-Process $exe -ArgumentList '--headless' -PassThru
  foreach ($i in 1..60) {
    Start-Sleep 1
    $now = Get-Process ttlcd -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $p.Id -and $_.Path -eq $exe }
    if ($now -and $p.HasExited) { break }
  }
  Start-Sleep 3
  $ok = (Get-FileHash $exe).Hash -eq $good
  $up = @(Get-Process ttlcd -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe -and $_.Id -ne $p.Id }).Count
  "$dir after $i s: program replaced: $ok, running again: $up, ping: $(& "$dir\ttlcd-cli.exe" ctl ping)"
  & "$dir\ttlcd-cli.exe" ctl quit | Out-Null
  Start-Sleep 3
  if (-not $ok -or $up -ne 1) { Get-ChildItem -Recurse "$env:LOCALAPPDATA\ttlcd\update"; throw 'the update did not work' }
}
try {
  # LibreHardwareMonitor stays open during the update, as it does when it runs as administrator
  $lhm = Start-Process "$env:LOCALAPPDATA\Programs\ttlcd\sensores\LibreHardwareMonitor.exe" -PassThru
  Test-Update "$env:LOCALAPPDATA\Programs\ttlcd"
  "LibreHardwareMonitor still open: $(-not $lhm.HasExited)"
  Stop-Process $lhm -ErrorAction SilentlyContinue
  Expand-Archive (Get-Item dist\*-windows-x64.zip) "$env:RUNNER_TEMP\portable"
  Test-Update "$env:RUNNER_TEMP\portable"
} finally { Stop-Process $srv }
