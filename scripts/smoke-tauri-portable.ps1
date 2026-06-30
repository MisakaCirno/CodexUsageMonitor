param(
  [switch]$SkipBuild,
  [int]$StartupTimeoutSeconds = 40,
  [int]$HiddenWaitSeconds = 8,
  [int]$ReopenTimeoutSeconds = 20,
  [int]$CloseWaitSeconds = 3,
  [string]$WindowTitle = "Codex Usage Monitor"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$releaseExe = Join-Path $repoRoot "src-tauri\target\release\codex-usage-monitor.exe"
$smokeRoot = Join-Path $repoRoot "src-tauri\target\portable-smoke"
$portableDir = Join-Path $smokeRoot "CodexUsageMonitor"
$portableExe = Join-Path $portableDir "codex-usage-monitor.exe"
$portableDataDir = Join-Path $portableDir "data"
$portableSettingsPath = Join-Path $portableDataDir "settings.json"

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class CodexUsageMonitorPortableSmokeUser32
{
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);

    [DllImport("user32.dll")]
    public static extern int GetWindowText(IntPtr hWnd, System.Text.StringBuilder text, int count);

    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hWnd, UInt32 msg, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);
}
"@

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
    throw "Refusing to modify path outside smoke root: $fullPath"
  }
}

function Reset-PortableSmokeDirectory {
  New-Item -ItemType Directory -Path $smokeRoot -Force | Out-Null
  Assert-PathInside -Path $portableDir -Root $smokeRoot

  if (Test-Path -LiteralPath $portableDir) {
    Remove-Item -LiteralPath $portableDir -Recurse -Force
  }

  New-Item -ItemType Directory -Path $portableDir -Force | Out-Null
  New-Item -ItemType Directory -Path $portableDataDir -Force | Out-Null
  Copy-Item -LiteralPath $releaseExe -Destination $portableExe -Force
  Set-Content -LiteralPath (Join-Path $portableDir "portable.json") -Encoding UTF8 -Value @"
{
  "portable": true
}
"@
}

function Write-PortableSettings {
  param([bool]$StartMinimizedToTray)

  $value = if ($StartMinimizedToTray) { "true" } else { "false" }
  New-Item -ItemType Directory -Path $portableDataDir -Force | Out-Null
  Set-Content -LiteralPath $portableSettingsPath -Encoding UTF8 -Value @"
{
  "startMinimizedToTray": $value
}
"@
}

function Get-NewMonitorProcesses {
  param([int[]]$Baseline)

  return @(
    Get-Process -Name "codex-usage-monitor" -ErrorAction SilentlyContinue |
      Where-Object { $Baseline -notcontains $_.Id }
  )
}

function Get-VisibleMonitorWindows {
  param(
    [int[]]$Baseline,
    [string]$Title
  )

  $matches = New-Object System.Collections.Generic.List[object]
  $expectedPath = [System.IO.Path]::GetFullPath($portableExe)
  $callback = [CodexUsageMonitorPortableSmokeUser32+EnumWindowsProc]{
    param([IntPtr]$hWnd, [IntPtr]$lParam)

    if (-not [CodexUsageMonitorPortableSmokeUser32]::IsWindowVisible($hWnd)) {
      return $true
    }

    $text = New-Object System.Text.StringBuilder 512
    [CodexUsageMonitorPortableSmokeUser32]::GetWindowText($hWnd, $text, 512) | Out-Null
    if ($text.ToString() -notlike "*$Title*") {
      return $true
    }

    $windowProcessId = 0
    [CodexUsageMonitorPortableSmokeUser32]::GetWindowThreadProcessId($hWnd, [ref]$windowProcessId) | Out-Null
    if ($Baseline -contains $windowProcessId) {
      return $true
    }

    $process = Get-Process -Id $windowProcessId -ErrorAction SilentlyContinue
    if ($null -eq $process -or $process.ProcessName -ne "codex-usage-monitor") {
      return $true
    }

    try {
      if (-not [string]::IsNullOrWhiteSpace($process.Path)) {
        $actualPath = [System.IO.Path]::GetFullPath($process.Path)
        if (-not $actualPath.Equals($expectedPath, [System.StringComparison]::OrdinalIgnoreCase)) {
          return $true
        }
      }
    }
    catch {
      return $true
    }

    $matches.Add([pscustomobject]@{
      Handle = $hWnd
      Process = $process
      Title = $text.ToString()
    }) | Out-Null

    return $true
  }
  [CodexUsageMonitorPortableSmokeUser32]::EnumWindows($callback, [IntPtr]::Zero) | Out-Null

  return @($matches.ToArray())
}

function Wait-NewMonitorWindow {
  param(
    [int[]]$Baseline,
    [string]$Title,
    [int]$TimeoutSeconds
  )

  $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 500
    $windows = @(Get-VisibleMonitorWindows -Baseline $Baseline -Title $Title)
    if ($windows.Count -gt 0) {
      return $windows | Sort-Object { $_.Process.Id } -Descending | Select-Object -First 1
    }
  }

  throw "Timed out waiting for a '$Title' portable desktop window."
}

function Stop-NewMonitorProcesses {
  param([int[]]$Baseline)

  Get-NewMonitorProcesses -Baseline $Baseline |
    Stop-Process -Force -ErrorAction SilentlyContinue
}

if (-not $SkipBuild) {
  Write-Host "Running npm run portable:build..."
  Invoke-CheckedCommand -FilePath ((Get-Command npm.cmd -ErrorAction Stop).Source) -ArgumentList @("run", "portable:build")
}

if (-not (Test-Path -LiteralPath $releaseExe)) {
  throw "Release executable was not found: $releaseExe"
}

Reset-PortableSmokeDirectory

$baseline = @(
  Get-Process -Name "codex-usage-monitor" -ErrorAction SilentlyContinue |
    Select-Object -ExpandProperty Id
)

$firstProcessId = $null
$firstWindowHandle = [IntPtr]::Zero

try {
  Write-PortableSettings -StartMinimizedToTray $true
  Write-Host "Starting portable instance with portable startMinimizedToTray=true..."
  Start-Process -FilePath $portableExe -WorkingDirectory $portableDir | Out-Null
  Start-Sleep -Seconds $HiddenWaitSeconds

  $hiddenProcesses = @(Get-NewMonitorProcesses -Baseline $baseline)
  if ($hiddenProcesses.Count -ne 1) {
    $ids = ($hiddenProcesses | Select-Object -ExpandProperty Id) -join ", "
    throw "Expected one hidden portable tray process, found: $ids"
  }

  $hiddenWindows = @(Get-VisibleMonitorWindows -Baseline $baseline -Title $WindowTitle)
  if ($hiddenWindows.Count -ne 0) {
    $ids = ($hiddenWindows | ForEach-Object { "$($_.Process.Id):$($_.Title)" }) -join ", "
    throw "Portable settings were not honored; expected no visible window, found: $ids"
  }

  Write-Host "Portable settings smoke passed: data/settings.json controls startup hiding."
  Stop-NewMonitorProcesses -Baseline $baseline
  Start-Sleep -Seconds 2

  Write-PortableSettings -StartMinimizedToTray $false
  Write-Host "Starting portable instance with visible window..."
  Start-Process -FilePath $portableExe -WorkingDirectory $portableDir | Out-Null

  $firstWindow = Wait-NewMonitorWindow `
    -Baseline $baseline `
    -Title $WindowTitle `
    -TimeoutSeconds $StartupTimeoutSeconds

  $firstProcessId = $firstWindow.Process.Id
  $firstWindowHandle = $firstWindow.Handle
  Write-Host "First portable instance PID: $firstProcessId"

  [CodexUsageMonitorPortableSmokeUser32]::PostMessage(
    $firstWindowHandle,
    0x0010,
    [IntPtr]::Zero,
    [IntPtr]::Zero
  ) | Out-Null

  Start-Sleep -Seconds $CloseWaitSeconds

  if ($null -eq (Get-Process -Id $firstProcessId -ErrorAction SilentlyContinue)) {
    throw "Portable instance exited after WM_CLOSE; close-to-tray failed."
  }

  if ([CodexUsageMonitorPortableSmokeUser32]::IsWindowVisible($firstWindowHandle)) {
    throw "Portable instance window is still visible after WM_CLOSE."
  }

  Write-Host "Starting second portable instance..."
  $secondProcess = Start-Process -FilePath $portableExe -WorkingDirectory $portableDir -PassThru

  $deadline = (Get-Date).AddSeconds($ReopenTimeoutSeconds)
  $visibleAgain = $false
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 500
    $visibleWindows = @(Get-VisibleMonitorWindows -Baseline $baseline -Title $WindowTitle)
    $visibleWindow = $visibleWindows |
      Where-Object { $_.Process.Id -eq $firstProcessId } |
      Select-Object -First 1
    if ($null -ne $visibleWindow) {
      $firstWindowHandle = $visibleWindow.Handle
      $visibleAgain = $true
      break
    }
  }

  if (-not $visibleAgain) {
    $remainingIds = (Get-NewMonitorProcesses -Baseline $baseline | Select-Object -ExpandProperty Id) -join ", "
    throw "Second portable launch did not reopen the first instance window. remaining=[$remainingIds]"
  }

  if (-not $secondProcess.WaitForExit(10000)) {
    throw "Second portable instance did not exit after signaling the first instance."
  }

  $remaining = @(Get-NewMonitorProcesses -Baseline $baseline)
  if ($remaining.Count -ne 1 -or $remaining[0].Id -ne $firstProcessId) {
    $remainingIds = ($remaining | Select-Object -ExpandProperty Id) -join ", "
    throw "Expected only the first portable instance to remain, found: $remainingIds"
  }

  Write-Host "Portable smoke test passed."
  Write-Host "Portable smoke directory: $portableDir"
}
finally {
  Stop-NewMonitorProcesses -Baseline $baseline
}
