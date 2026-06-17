param(
  [switch]$SkipBuild,
  [int]$StartupTimeoutSeconds = 40,
  [int]$ReopenTimeoutSeconds = 20,
  [string]$WindowTitle = "Codex Usage Monitor"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$exePath = Join-Path $repoRoot "src-tauri\target\debug\codex-usage-monitor.exe"

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class CodexUsageMonitorSingleInstanceSmokeUser32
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

function Get-NewMonitorProcesses {
  param([int[]]$Baseline)

  return @(
    Get-Process -Name "codex-usage-monitor" -ErrorAction SilentlyContinue |
      Where-Object { $Baseline -notcontains $_.Id }
  )
}

function Get-NewMonitorWindowProcess {
  param(
    [int[]]$Baseline,
    [string]$Title
  )

  $matches = New-Object System.Collections.Generic.List[object]
  $callback = [CodexUsageMonitorSingleInstanceSmokeUser32+EnumWindowsProc]{
    param([IntPtr]$hWnd, [IntPtr]$lParam)

    if (-not [CodexUsageMonitorSingleInstanceSmokeUser32]::IsWindowVisible($hWnd)) {
      return $true
    }

    $text = New-Object System.Text.StringBuilder 512
    [CodexUsageMonitorSingleInstanceSmokeUser32]::GetWindowText($hWnd, $text, 512) | Out-Null
    if ($text.ToString() -notlike "*$Title*") {
      return $true
    }

    $processId = 0
    [CodexUsageMonitorSingleInstanceSmokeUser32]::GetWindowThreadProcessId($hWnd, [ref]$processId) | Out-Null
    if ($Baseline -contains $processId) {
      return $true
    }

    $process = Get-Process -Id $processId -ErrorAction SilentlyContinue
    if ($null -ne $process -and $process.ProcessName -eq "codex-usage-monitor") {
      $matches.Add([pscustomobject]@{
        Handle = $hWnd
        Process = $process
      }) | Out-Null
    }

    return $true
  }
  [CodexUsageMonitorSingleInstanceSmokeUser32]::EnumWindows($callback, [IntPtr]::Zero) | Out-Null

  return $matches | Sort-Object { $_.Process.Id } -Descending | Select-Object -First 1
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
    $process = Get-NewMonitorWindowProcess -Baseline $Baseline -Title $Title
    if ($null -ne $process) {
      return $process
    }
  }

  throw "Timed out waiting for a '$Title' desktop window."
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

$firstProcessId = $null
$firstWindowHandle = [IntPtr]::Zero

try {
  Write-Host "Starting first desktop instance..."
  Start-Process -FilePath $exePath -WorkingDirectory (Split-Path $exePath) | Out-Null

  $firstWindow = Wait-NewMonitorWindow `
    -Baseline $baseline `
    -Title $WindowTitle `
    -TimeoutSeconds $StartupTimeoutSeconds

  $firstProcessId = $firstWindow.Process.Id
  $firstWindowHandle = $firstWindow.Handle
  Write-Host "First instance PID: $firstProcessId"

  [CodexUsageMonitorSingleInstanceSmokeUser32]::PostMessage(
    $firstWindowHandle,
    0x0010,
    [IntPtr]::Zero,
    [IntPtr]::Zero
  ) | Out-Null

  Start-Sleep -Seconds 3

  if ($null -eq (Get-Process -Id $firstProcessId -ErrorAction SilentlyContinue)) {
    throw "First instance exited after WM_CLOSE; close-to-tray failed."
  }

  if ([CodexUsageMonitorSingleInstanceSmokeUser32]::IsWindowVisible($firstWindowHandle)) {
    throw "First instance window is still visible after WM_CLOSE."
  }

  Write-Host "Starting second desktop instance..."
  $secondProcess = Start-Process -FilePath $exePath -WorkingDirectory (Split-Path $exePath) -PassThru

  $deadline = (Get-Date).AddSeconds($ReopenTimeoutSeconds)
  $visibleAgain = $false
  $secondExitedDuringReopenWait = $false
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 500
    $visibleWindow = Get-NewMonitorWindowProcess -Baseline $baseline -Title $WindowTitle
    if ($null -ne $visibleWindow -and $visibleWindow.Process.Id -eq $firstProcessId) {
      $firstWindowHandle = $visibleWindow.Handle
      $visibleAgain = $true
      break
    }
    if ($secondProcess.HasExited) {
      $secondExitedDuringReopenWait = $true
    }
  }

  if (-not $visibleAgain) {
    $remainingIds = (Get-NewMonitorProcesses -Baseline $baseline | Select-Object -ExpandProperty Id) -join ", "
    throw "Second launch did not reopen the first instance window. secondExited=$secondExitedDuringReopenWait remaining=[$remainingIds]"
  }

  if (-not $secondProcess.WaitForExit(10000)) {
    throw "Second instance did not exit after signaling the first instance."
  }

  $remaining = @(Get-NewMonitorProcesses -Baseline $baseline)
  if ($remaining.Count -ne 1 -or $remaining[0].Id -ne $firstProcessId) {
    $remainingIds = ($remaining | Select-Object -ExpandProperty Id) -join ", "
    throw "Expected only the first instance to remain, found: $remainingIds"
  }

  Write-Host "Single-instance smoke test passed."
}
finally {
  Get-NewMonitorProcesses -Baseline $baseline |
    Stop-Process -Force -ErrorAction SilentlyContinue
}
