param(
  [int]$StartupTimeoutSeconds = 90,
  [int]$CloseWaitSeconds = 10,
  [string]$WindowTitle = "Codex Usage Monitor"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$logRoot = Join-Path $env:TEMP "codex-usage-monitor-smoke"
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$stdoutPath = Join-Path $logRoot "tauri-dev-$stamp.out.log"
$stderrPath = Join-Path $logRoot "tauri-dev-$stamp.err.log"

New-Item -ItemType Directory -Path $logRoot -Force | Out-Null

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class CodexUsageMonitorSmokeUser32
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

function Get-LogTail {
  param([string]$Path)

  if (-not (Test-Path -LiteralPath $Path)) {
    return ""
  }

  return (Get-Content -LiteralPath $Path -Tail 80 -ErrorAction SilentlyContinue) -join [Environment]::NewLine
}

function Stop-ProcessTree {
  param([int]$ProcessId)

  $children = Get-CimInstance Win32_Process -Filter "ParentProcessId = $ProcessId" -ErrorAction SilentlyContinue
  foreach ($child in $children) {
    Stop-ProcessTree -ProcessId ([int]$child.ProcessId)
  }

  Stop-Process -Id $ProcessId -Force -ErrorAction SilentlyContinue
}

function Wait-ProcessExit {
  param(
    [int]$ProcessId,
    [int]$TimeoutSeconds
  )

  $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
  while ((Get-Date) -lt $deadline) {
    if ($null -eq (Get-Process -Id $ProcessId -ErrorAction SilentlyContinue)) {
      return $true
    }

    Start-Sleep -Milliseconds 250
  }

  return $false
}

function Get-MonitorWindowProcess {
  param([string]$Title)

  $matches = New-Object System.Collections.Generic.List[object]
  $callback = [CodexUsageMonitorSmokeUser32+EnumWindowsProc]{
    param([IntPtr]$hWnd, [IntPtr]$lParam)

    if (-not [CodexUsageMonitorSmokeUser32]::IsWindowVisible($hWnd)) {
      return $true
    }

    $text = New-Object System.Text.StringBuilder 512
    [CodexUsageMonitorSmokeUser32]::GetWindowText($hWnd, $text, 512) | Out-Null
    if ($text.ToString() -notlike "*$Title*") {
      return $true
    }

    $processId = 0
    [CodexUsageMonitorSmokeUser32]::GetWindowThreadProcessId($hWnd, [ref]$processId) | Out-Null
    $process = Get-Process -Id $processId -ErrorAction SilentlyContinue
    if ($null -ne $process) {
      $matches.Add([pscustomobject]@{
        Handle = $hWnd
        Process = $process
      }) | Out-Null
    }

    return $true
  }
  [CodexUsageMonitorSmokeUser32]::EnumWindows($callback, [IntPtr]::Zero) | Out-Null

  return $matches | Sort-Object { $_.Process.Id } -Descending | Select-Object -First 1
}

function New-SmokeFailure {
  param([string]$Message)

  $stdoutTail = Get-LogTail -Path $stdoutPath
  $stderrTail = Get-LogTail -Path $stderrPath
  return @"
$Message

stdout tail:
$stdoutTail

stderr tail:
$stderrTail
"@
}

$devProcess = $null
$windowProcess = $null

try {
  $npm = (Get-Command npm.cmd -ErrorAction Stop).Source

  Write-Host "Starting desktop smoke test with npm run tauri:dev..."
  $devProcess = Start-Process `
    -FilePath $npm `
    -ArgumentList @("run", "tauri:dev") `
    -WorkingDirectory $repoRoot `
    -RedirectStandardOutput $stdoutPath `
    -RedirectStandardError $stderrPath `
    -WindowStyle Hidden `
    -PassThru

  $deadline = (Get-Date).AddSeconds($StartupTimeoutSeconds)
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 750

    if ($devProcess.HasExited) {
      throw (New-SmokeFailure "tauri dev exited before the desktop window appeared.")
    }

    $windowProcess = Get-MonitorWindowProcess -Title $WindowTitle
    if ($null -ne $windowProcess) {
      break
    }
  }

  if ($null -eq $windowProcess) {
    throw (New-SmokeFailure "Timed out waiting for a '$WindowTitle' desktop window.")
  }

  $windowHandle = $windowProcess.Handle
  $processId = $windowProcess.Process.Id
  Write-Host "Found desktop window in PID $processId. Sending WM_CLOSE..."

  $wmClose = 0x0010
  if (-not [CodexUsageMonitorSmokeUser32]::PostMessage($windowHandle, $wmClose, [IntPtr]::Zero, [IntPtr]::Zero)) {
    throw "Failed to post WM_CLOSE to the desktop window."
  }

  if (-not (Wait-ProcessExit -ProcessId $processId -TimeoutSeconds $CloseWaitSeconds)) {
    throw "The desktop process stayed alive after WM_CLOSE; debug close-to-exit did not work."
  }

  $devExitTimeoutMs = [Math]::Max(1000, $CloseWaitSeconds * 1000)
  if (-not $devProcess.WaitForExit($devExitTimeoutMs)) {
    throw "tauri dev stayed alive after the desktop process exited; dev server cleanup may have failed."
  }

  Write-Host "Desktop smoke test passed: startup and debug close-to-exit behavior are working."
}
finally {
  if ($null -ne $windowProcess) {
    Stop-Process -Id $windowProcess.Process.Id -Force -ErrorAction SilentlyContinue
  }

  if ($null -ne $devProcess) {
    Stop-ProcessTree -ProcessId $devProcess.Id
  }

  Write-Host "Smoke logs:"
  Write-Host "  stdout: $stdoutPath"
  Write-Host "  stderr: $stderrPath"
}
