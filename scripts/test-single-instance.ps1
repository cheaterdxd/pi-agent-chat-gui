param(
    [string]$Executable = "$PSScriptRoot\..\target\ui-review\release\pi-harness-gui.exe",
    [string]$SecondaryExecutable = $Executable,
    [string]$Report = "$PSScriptRoot\..\.local\single-instance-native.json"
)
$ErrorActionPreference = 'Stop'
$exe = [IO.Path]::GetFullPath($Executable)
$secondaryExe = [IO.Path]::GetFullPath($SecondaryExecutable)
$reportPath = [IO.Path]::GetFullPath($Report)
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Executable not found: $exe" }
if (!(Test-Path -LiteralPath $secondaryExe -PathType Leaf)) { throw "Secondary executable not found: $secondaryExe" }
if ([IO.Path]::GetFileName($exe) -ine 'pi-harness-gui.exe' -or [IO.Path]::GetFileName($secondaryExe) -ine 'pi-harness-gui.exe') {
    throw 'Use the original executable filename so process-count checks remain valid.'
}
$existing = @(Get-Process -Name 'pi-harness-gui' -ErrorAction SilentlyContinue)
if ($existing.Count) { throw "Close the existing PI GUI before this isolated demo test (PID $($existing.Id -join ', ')). No process was changed." }

Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class InstanceSmoke {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr GetProp(IntPtr window, string name);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr window, int command);
}
'@

$checks = [ordered]@{
    executable = $exe
    secondaryExecutable = $secondaryExe
    sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    secondarySha256 = (Get-FileHash -LiteralPath $secondaryExe -Algorithm SHA256).Hash.ToLowerInvariant()
    mode = 'demo; no PI or model calls'
    startup = $false
    primaryMarker = $false
    duplicateExited = $false
    onePrimary = $false
    minimizedRestored = $false
    foregroundRestored = $false
    reopenedAfterClose = $false
    status = 'running'
    limitation = $null
}
$primary = $null
$secondary = $null

function Wait-Window([Diagnostics.Process]$process) {
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    do {
        $process.Refresh()
        if ($process.HasExited) { throw "Demo exited during startup: $($process.ExitCode)" }
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) { return $process.MainWindowHandle }
        Start-Sleep -Milliseconds 50
    } while ([DateTime]::UtcNow -lt $deadline)
    throw 'Demo window was not ready within eight seconds.'
}

function Wait-Registration([Diagnostics.Process]$process, [string]$propertyName) {
    # A native window may exist before eframe finishes GL/app initialization.
    # The property is the app-ready barrier, not MainWindowHandle alone.
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    do {
        $process.Refresh()
        if ($process.HasExited) { throw "Demo exited before registration: $($process.ExitCode)" }
        $handle = $process.MainWindowHandle
        if ($handle -ne [IntPtr]::Zero) {
            $marker = [InstanceSmoke]::GetProp($handle, $propertyName).ToInt64()
            if ($marker -eq $process.Id) { return $handle }
            if ($marker -ne 0) { throw "Primary marker has another PID: $marker" }
        }
        Start-Sleep -Milliseconds 25
    } while ([DateTime]::UtcNow -lt $deadline)
    throw 'Primary window exists but has no matching marker after eight seconds.'
}

function Close-OwnedDemo([Diagnostics.Process]$process) {
    if (!$process) { return }
    $process.Refresh()
    if ($process.HasExited) { return }
    if (![String]::Equals($process.Path, $exe, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Refusing to close a process outside this test executable.'
    }
    $command = (Get-CimInstance Win32_Process -Filter "ProcessId = $($process.Id)").CommandLine
    if ($command -notmatch '(?:^|\s)--demo(?:\s|$)') { throw 'Refusing to close a non-demo process.' }
    if (!$process.CloseMainWindow() -or !$process.WaitForExit(8000)) {
        throw "Demo did not close gracefully (PID $($process.Id)); no process was killed."
    }
}

function Open-Secondary([switch]$Demo) {
    # This duplicate launch is the action under test. A successful singleton
    # exits before creating another window or PI; this test emits no user input.
    $options = @{ FilePath = $secondaryExe; WorkingDirectory = (Split-Path $PSScriptRoot -Parent); PassThru = $true }
    if ($Demo) { $options.ArgumentList = '--demo' }
    $process = Start-Process @options
    if (!$process.WaitForExit(5000)) { throw "Duplicate did not exit (PID $($process.Id)); inspect it manually." }
    if ($process.ExitCode -ne 0) { throw "Duplicate exited with code $($process.ExitCode)." }
    return $process
}

try {
    $primary = Start-Process -FilePath $exe -ArgumentList '--demo' -WorkingDirectory (Split-Path $PSScriptRoot -Parent) -PassThru
    $hwnd = Wait-Window $primary
    $checks.startup = $true
    $sid = [Security.Principal.WindowsIdentity]::GetCurrent().User
    $binary = New-Object byte[] $sid.BinaryLength
    $sid.GetBinaryForm($binary, 0)
    $scope = ([BitConverter]::ToString($binary)).Replace('-', '').ToLowerInvariant()
    $propertyName = "PI-GUI.Window.v1.$scope"
    $hwnd = Wait-Registration $primary $propertyName
    $checks.primaryMarker = $true

    # Read-only startup/marker checks are valid without foreground access.
    # Do not bypass the desktop guard to minimize, activate, send input or capture.
    if ([InstanceSmoke]::GetForegroundWindow() -ne $hwnd) {
        $checks.status = 'partial'
        $checks.limitation = 'Primary started and registered, but it is not foreground. Duplicate/restore checks were skipped; no forced foreground or input was used.'
    } else {
        # A default/live launch must focus the existing demo, not change its mode.
        $secondary = Open-Secondary
        $checks.duplicateExited = $true
        $primary.Refresh()
        $running = @(Get-Process -Name 'pi-harness-gui' -ErrorAction SilentlyContinue)
        if ($running.Count -ne 1 -or $running[0].Id -ne $primary.Id -or $primary.MainWindowHandle -ne $hwnd) {
            throw 'Duplicate changed the primary process/window or created another GUI.'
        }
        $descendants = @(Get-CimInstance Win32_Process -Filter "ParentProcessId = $($primary.Id)")
        if ($descendants.Count) { throw 'The demo unexpectedly started a backend/child process.' }
        $checks.onePrimary = $true

        if ([InstanceSmoke]::GetForegroundWindow() -ne $hwnd) {
            $checks.status = 'partial'
            $checks.limitation = 'Duplicate exited safely, but foreground access was lost. Minimize/restore checks were skipped.'
        } else {
            [InstanceSmoke]::ShowWindowAsync($hwnd, 6) | Out-Null
            Start-Sleep -Milliseconds 200
            if (![InstanceSmoke]::IsIconic($hwnd)) { throw 'Primary did not minimize.' }
            if ([InstanceSmoke]::GetForegroundWindow() -eq [IntPtr]::Zero) {
                $checks.status = 'partial'
                $checks.limitation = 'Foreground became unavailable after minimize; restore launch was skipped.'
            } else {
                $secondary = Open-Secondary -Demo
                $deadline = [DateTime]::UtcNow.AddSeconds(2)
                while ([InstanceSmoke]::IsIconic($hwnd) -and [DateTime]::UtcNow -lt $deadline) { Start-Sleep -Milliseconds 25 }
                if ([InstanceSmoke]::IsIconic($hwnd)) { throw 'Duplicate did not restore the minimized primary.' }
                $checks.minimizedRestored = $true
                $checks.foregroundRestored = [InstanceSmoke]::GetForegroundWindow() -eq $hwnd
                if (!$checks.foregroundRestored) {
                    $checks.status = 'partial'
                    $checks.limitation = 'Window restored; Windows did not grant foreground. Check taskbar notification manually.'
                }
            }
        }
        Close-OwnedDemo $primary
        $primary = Start-Process -FilePath $exe -ArgumentList '--demo' -WorkingDirectory (Split-Path $PSScriptRoot -Parent) -PassThru
        $reopened = Wait-Registration $primary $propertyName
        $checks.reopenedAfterClose = $true
        if ($checks.status -eq 'running') { $checks.status = 'passed' }
    }
} catch {
    $checks.status = 'failed'
    $checks.limitation = $_.Exception.Message
    throw
} finally {
    try { Close-OwnedDemo $primary } finally {
        [IO.Directory]::CreateDirectory((Split-Path $reportPath -Parent)) | Out-Null
        $json = $checks | ConvertTo-Json
        [IO.File]::WriteAllText($reportPath, $json, [Text.UTF8Encoding]::new($false))
        Write-Output $json
    }
}
