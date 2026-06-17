param(
  [switch]$SkipBuild
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$releaseDir = Join-Path $repoRoot "src-tauri\target\release"
$releaseExe = Join-Path $releaseDir "codex-usage-monitor.exe"
$bundleDir = Join-Path $releaseDir "bundle"
$bundleExtensions = @(".msi", ".exe", ".dmg", ".deb", ".rpm", ".appimage")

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

function Get-RepoRelativePath {
  param([string]$Path)

  $basePath = $repoRoot.TrimEnd("\", "/") + "\"
  $fullPath = [System.IO.Path]::GetFullPath($Path)

  if ($fullPath.StartsWith($basePath, [System.StringComparison]::OrdinalIgnoreCase)) {
    return $fullPath.Substring($basePath.Length)
  }

  return $fullPath
}

if (-not $SkipBuild) {
  Write-Host "Running npm run tauri:build..."
  Invoke-CheckedCommand -FilePath ((Get-Command npm.cmd -ErrorAction Stop).Source) -ArgumentList @("run", "tauri:build")
}

if (-not (Test-Path -LiteralPath $releaseExe)) {
  throw "Release executable was not found: $releaseExe"
}

if (-not (Test-Path -LiteralPath $bundleDir)) {
  throw "Bundle directory was not found: $bundleDir"
}

$bundleArtifacts = @(
  Get-ChildItem -LiteralPath $bundleDir -Recurse -File |
    Where-Object { $bundleExtensions -contains $_.Extension.ToLowerInvariant() }
)

if ($bundleArtifacts.Count -eq 0) {
  throw "No installer/package artifacts were found under: $bundleDir"
}

$releaseExeInfo = Get-Item -LiteralPath $releaseExe
Write-Host "Release executable:"
Write-Host "  $($releaseExeInfo.FullName) ($((Format-FileSize -Bytes $releaseExeInfo.Length)))"
Write-Host "Bundle artifacts:"

foreach ($artifact in $bundleArtifacts) {
  $relativePath = Get-RepoRelativePath -Path $artifact.FullName
  Write-Host "  $relativePath ($((Format-FileSize -Bytes $artifact.Length)))"
}

Write-Host "Release smoke test passed: build outputs are present."
