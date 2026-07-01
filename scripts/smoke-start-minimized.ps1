param(
  [switch]$SkipBuild,
  [int]$WaitSeconds = 8,
  [int]$SecondLaunchTimeoutSeconds = 20,
  [string]$WindowTitle = "Codex Usage Monitor"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$exePath = Join-Path $repoRoot "src-tauri\target\debug\codex-usage-monitor.exe"

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class CodexUsageMonitorStartMinimizedSmokeUser32
{
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);

    [DllImport("user32.dll")]
    public static extern int GetWindowText(IntPtr hWnd, System.Text.StringBuilder text, int count);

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
  $callback = [CodexUsageMonitorStartMinimizedSmokeUser32+EnumWindowsProc]{
    param([IntPtr]$hWnd, [IntPtr]$lParam)

    if (-not [CodexUsageMonitorStartMinimizedSmokeUser32]::IsWindowVisible($hWnd)) {
      return $true
    }

    $text = New-Object System.Text.StringBuilder 512
    [CodexUsageMonitorStartMinimizedSmokeUser32]::GetWindowText($hWnd, $text, 512) | Out-Null
    if ($text.ToString() -notlike "*$Title*") {
      return $true
    }

    $processId = 0
    [CodexUsageMonitorStartMinimizedSmokeUser32]::GetWindowThreadProcessId($hWnd, [ref]$processId) | Out-Null
    if ($Baseline -contains $processId) {
      return $true
    }

    $matches.Add([pscustomobject]@{
      Handle = $hWnd
      ProcessId = [int]$processId
      Title = $text.ToString()
    }) | Out-Null

    return $true
  }
  [CodexUsageMonitorStartMinimizedSmokeUser32]::EnumWindows($callback, [IntPtr]::Zero) | Out-Null

  return @($matches.ToArray())
}

if (-not $SkipBuild) {
  Write-Host "Building frontend and debug desktop binary..."
  Invoke-CheckedCommand -FilePath ((Get-Command npm.cmd -ErrorAction Stop).Source) -ArgumentList @("run", "check")
  Invoke-CheckedCommand -FilePath ((Get-Command cargo.exe -ErrorAction Stop).Source) -ArgumentList @("build", "--manifest-path", "src-tauri\Cargo.toml")
}

if (-not (Test-Path -LiteralPath $exePath)) {
  throw "Debug desktop binary was not found: $exePath"
}

$baseline = @(
  Get-Process -Name "codex-usage-monitor" -ErrorAction SilentlyContinue |
    Select-Object -ExpandProperty Id
)

try {
  Write-Host "Starting desktop instance with --minimized..."
  Start-Process -FilePath $exePath -ArgumentList @("--minimized") -WorkingDirectory (Split-Path $exePath) | Out-Null
  Start-Sleep -Seconds $WaitSeconds

  $newProcesses = @(Get-NewMonitorProcesses -Baseline $baseline)
  if ($newProcesses.Count -ne 1) {
    $ids = ($newProcesses | Select-Object -ExpandProperty Id) -join ", "
    throw "Expected one hidden tray process, found: $ids"
  }
  $firstProcessId = $newProcesses[0].Id
  Write-Host "Hidden instance PID: $firstProcessId"

  $visibleWindows = @(Get-VisibleMonitorWindows -Baseline $baseline -Title $WindowTitle)
  if ($visibleWindows.Count -ne 0) {
    $ids = ($visibleWindows | ForEach-Object { "$($_.ProcessId):$($_.Title)" }) -join ", "
    throw "Expected no visible dashboard windows, found: $ids"
  }

  Write-Host "Starting second desktop instance with --minimized..."
  $secondProcess = Start-Process -FilePath $exePath -ArgumentList @("--minimized") -WorkingDirectory (Split-Path $exePath) -PassThru

  if (-not $secondProcess.WaitForExit($SecondLaunchTimeoutSeconds * 1000)) {
    throw "Second minimized instance did not exit after signaling the first instance."
  }

  $remainingProcesses = @(Get-NewMonitorProcesses -Baseline $baseline)
  if ($remainingProcesses.Count -ne 1 -or $remainingProcesses[0].Id -ne $firstProcessId) {
    $ids = ($remainingProcesses | Select-Object -ExpandProperty Id) -join ", "
    throw "Expected only the first hidden tray process to remain, found: $ids"
  }

  $visibleWindows = @(Get-VisibleMonitorWindows -Baseline $baseline -Title $WindowTitle)
  if ($visibleWindows.Count -ne 0) {
    $ids = ($visibleWindows | ForEach-Object { "$($_.ProcessId):$($_.Title)" }) -join ", "
    throw "Expected minimized second launch to keep dashboard hidden, found: $ids"
  }

  Write-Host "Start-minimized smoke test passed: hidden startup and minimized relaunch behavior are working."
}
finally {
  Get-NewMonitorProcesses -Baseline $baseline |
    Stop-Process -Force -ErrorAction SilentlyContinue
}
