param(
  [switch]$SkipBuild,
  [string]$OutputRoot
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$releaseExe = Join-Path $repoRoot "src-tauri\target\release\codex-usage-monitor.exe"

if ([string]::IsNullOrWhiteSpace($OutputRoot)) {
  $OutputRoot = Join-Path $repoRoot "src-tauri\target\portable"
}
elseif (-not [System.IO.Path]::IsPathRooted($OutputRoot)) {
  $OutputRoot = Join-Path $repoRoot $OutputRoot
}

$OutputRoot = [System.IO.Path]::GetFullPath($OutputRoot)
$packageInfo = Get-Content -LiteralPath (Join-Path $repoRoot "package.json") -Encoding UTF8 | ConvertFrom-Json
$version = [string]$packageInfo.version
$stageName = "CodexUsageMonitor-portable"
$stageDir = Join-Path $OutputRoot $stageName
$zipPath = Join-Path $OutputRoot "CodexUsageMonitor-portable-$version-win-x64.zip"

function Invoke-CheckedCommand {
  param(
    [string]$FilePath,
    [string[]]$ArgumentList
  )

  $process = Start-Process `
    -FilePath $FilePath `
    -ArgumentList $ArgumentList `
    -WorkingDirectory $repoRoot `
    -Wait `
    -PassThru `
    -NoNewWindow

  if ($process.ExitCode -ne 0) {
    throw "$FilePath $($ArgumentList -join ' ') failed with exit code $($process.ExitCode)."
  }
}

function Assert-PathInside {
  param(
    [string]$Path,
    [string]$Root
  )

  $fullPath = [System.IO.Path]::GetFullPath($Path)
  $fullRoot = [System.IO.Path]::GetFullPath($Root).TrimEnd("\", "/") + "\"
  if (-not $fullPath.StartsWith($fullRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
    throw "Refusing to modify path outside output root: $fullPath"
  }
}

function Format-FileSize {
  param([long]$Bytes)

  if ($Bytes -lt 1KB) {
    return "$Bytes B"
  }
  if ($Bytes -lt 1MB) {
    return "$([Math]::Round($Bytes / 1KB, 1)) KB"
  }
  if ($Bytes -lt 1GB) {
    return "$([Math]::Round($Bytes / 1MB, 1)) MB"
  }
  return "$([Math]::Round($Bytes / 1GB, 1)) GB"
}

if (-not $SkipBuild) {
  Write-Host "Running npm run portable:build..."
  Invoke-CheckedCommand -FilePath ((Get-Command npm.cmd -ErrorAction Stop).Source) -ArgumentList @("run", "portable:build")
}

if (-not (Test-Path -LiteralPath $releaseExe)) {
  throw "Release executable was not found: $releaseExe"
}

New-Item -ItemType Directory -Path $OutputRoot -Force | Out-Null
Assert-PathInside -Path $stageDir -Root $OutputRoot

if (Test-Path -LiteralPath $stageDir) {
  Remove-Item -LiteralPath $stageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $stageDir -Force | Out-Null

Copy-Item -LiteralPath $releaseExe -Destination (Join-Path $stageDir "codex-usage-monitor.exe") -Force
Set-Content -LiteralPath (Join-Path $stageDir "portable.json") -Encoding UTF8 -Value @"
{
  "portable": true
}
"@
Set-Content -LiteralPath (Join-Path $stageDir "README.PORTABLE.txt") -Encoding UTF8 -Value @"
Codex Usage Monitor portable package

Run codex-usage-monitor.exe from this folder.

portable.json enables portable data mode. Settings, the SQLite database, and
report exports are stored under the sibling data directory after the app writes
them.

Codex OAuth credentials are still read from the normal Codex auth path unless
you configure an override in Settings.

WebView2 Runtime is required on Windows.
"@

if (Test-Path -LiteralPath $zipPath) {
  Remove-Item -LiteralPath $zipPath -Force
}

Compress-Archive -Path (Join-Path $stageDir "*") -DestinationPath $zipPath -Force

$exeInfo = Get-Item -LiteralPath (Join-Path $stageDir "codex-usage-monitor.exe")
$zipInfo = Get-Item -LiteralPath $zipPath

Write-Host "Portable package staged:"
Write-Host "  $stageDir"
Write-Host "  exe: $($exeInfo.FullName) ($((Format-FileSize -Bytes $exeInfo.Length)))"
Write-Host "  zip: $($zipInfo.FullName) ($((Format-FileSize -Bytes $zipInfo.Length)))"
