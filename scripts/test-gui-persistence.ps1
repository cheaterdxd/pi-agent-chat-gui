param(
    [string]$Executable = "$PSScriptRoot\..\target\ui-review\release\pi-harness-gui.exe",
    [string]$Report = "$PSScriptRoot\..\.local\gui-persistence-native.json"
)
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath("$PSScriptRoot\..")
$exe = [IO.Path]::GetFullPath($Executable)
$reportPath = [IO.Path]::GetFullPath($Report)
if (Test-Path -LiteralPath $reportPath) { throw 'Report exists; choose a fresh path to preserve prior evidence.' }
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Executable not found: $exe" }
if ([IO.Path]::GetFileName($exe) -ine 'pi-harness-gui.exe') { throw 'Keep the original executable filename for process checks.' }
if (@(Get-Process -Name 'pi-harness-gui' -ErrorAction SilentlyContinue).Count) { throw 'Close the existing PI GUI before this isolated storage smoke. No process was changed.' }
# A unique directory owned by this smoke: never read/write the real GUI workspace,
# PI installation, auth, config or conversation files. Fixtures are synthetic.
$base = Join-Path $root ('.local\gui-persistence-smoke-' + [Guid]::NewGuid().ToString('N'))
$cwd = Join-Path $base ("working folder $([char]0x0111)$([char]0x1ECF)")
[IO.Directory]::CreateDirectory($cwd) | Out-Null
$utf8 = [Text.UTF8Encoding]::new($false)
$checks = [ordered]@{
    executable = $exe
    sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    sizeBytes = (Get-Item -LiteralPath $exe).Length
    scope = 'Native process, asynchronous storage, normal-close ACK and restart; synthetic data only'
    dataRoot = $base
    cases = @()
    noPiOrModelCalls = $true
    maxGuiProcessCount = 0
    remainingGuiProcesses = $null
    status = 'running'
    nativeVisualKeyboard = 'not performed; this script emits no user input and captures no screenshot'
    limitation = 'File-state checks do not verify native composer text, keyboard, DPI, accessibility, real PI resume or power-loss durability. Deadlines are smoke safeguards, not performance measurements.'
}
$owned = $null

function Read-Snapshot([string]$directory) {
    return ([IO.File]::ReadAllText((Join-Path $directory 'workspace.json'), $utf8) | ConvertFrom-Json)
}
function Write-Snapshot([string]$path, $snapshot) {
    [IO.File]::WriteAllText($path, ($snapshot | ConvertTo-Json -Depth 12), $utf8)
}
function Open-Owned([string]$directory, [switch]$Demo) {
    if (@(Get-Process -Name 'pi-harness-gui' -ErrorAction SilentlyContinue).Count) { throw 'Another PI GUI is running; refusing a new launch.' }
    $arguments = "--gui-data-dir `"$directory`""
    if ($Demo) { $arguments += ' --demo' }
    $process = Start-Process -FilePath $exe -ArgumentList $arguments -WorkingDirectory $cwd -PassThru
    $script:owned = $process
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    do {
        $process.Refresh()
        if ($process.HasExited) { throw "Owned GUI exited during startup: $($process.ExitCode)" }
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 25
    } while ([DateTime]::UtcNow -lt $deadline)
    if ($process.MainWindowHandle -eq [IntPtr]::Zero) { throw 'Owned GUI has no window after the startup deadline.' }
    if (!$process.WaitForInputIdle(8000)) { throw 'Owned GUI did not reach its native message loop before the startup deadline.' }
    $count = @(Get-Process -Name 'pi-harness-gui' -ErrorAction SilentlyContinue).Count
    $checks.maxGuiProcessCount = [Math]::Max($checks.maxGuiProcessCount, $count)
    if ($count -ne 1) { throw "Expected one GUI, found $count." }
    if (@(Get-CimInstance Win32_Process -Filter "ParentProcessId = $($process.Id)").Count) {
        $checks.noPiOrModelCalls = $false
        throw 'Unexpected child process; this smoke must not start PI or a model.'
    }
    return $process
}
function Close-Owned([string]$directory) {
    if (!$script:owned) { return }
    $process = $script:owned
    $process.Refresh()
    if ($process.HasExited) { $script:owned = $null; return }
    $command = (Get-CimInstance Win32_Process -Filter "ProcessId = $($process.Id)").CommandLine
    if (![String]::Equals($process.Path, $exe, [StringComparison]::OrdinalIgnoreCase) -or $command -notmatch [Regex]::Escape($base)) { throw 'Refusing to close a process outside this isolated smoke.' }
    if (!$process.CloseMainWindow() -or !$process.WaitForExit(8000)) { throw "Owned GUI did not close gracefully (PID $($process.Id)); no process was killed. Inspect its save warning." }
    if ($process.ExitCode -ne 0) { throw "GUI exited with code $($process.ExitCode)." }
    $script:owned = $null
    if (@(Get-Process -Name 'pi-harness-gui' -ErrorAction SilentlyContinue).Count) { throw 'A GUI is still running after normal close.' }
}
function Wait-Saved([string]$directory) {
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    do {
        if (Test-Path -LiteralPath (Join-Path $directory 'workspace.json') -PathType Leaf) { return (Read-Snapshot $directory) }
        Start-Sleep -Milliseconds 25
    } while ([DateTime]::UtcNow -lt $deadline)
    throw 'Fresh workspace did not save before the smoke deadline.'
}
function Compare-State($actual, $expected) {
    if ($actual.version -ne 3 -or $actual.active_session -cne $expected.active_session) { throw 'Schema or active session changed during restore.' }
    if (($actual.settings | ConvertTo-Json -Compress) -cne ($expected.settings | ConvertTo-Json -Compress)) { throw 'GUI settings changed during restore.' }
    if (($actual.projects | ConvertTo-Json -Depth 8 -Compress) -cne ($expected.projects | ConvertTo-Json -Depth 8 -Compress)) { throw 'Project IDs, folders or last-session references changed.' }
    if (($actual.sessions | ConvertTo-Json -Depth 8 -Compress) -cne ($expected.sessions | ConvertTo-Json -Depth 8 -Compress)) { throw 'Session IDs, draft, recovered input or PI references changed.' }
}

try {
    $fresh = Join-Path $base 'fresh data'
    $null = Open-Owned $fresh
    $initial = Wait-Saved $fresh
    if ($initial.projects[0].folder.Replace('/','\') -ine $cwd.Replace('/','\')) { throw 'Fresh project did not use the explicit working directory.' }
    Close-Owned $fresh
    $closed = Read-Snapshot $fresh
    if ($closed.revision -le $initial.revision) { throw 'Normal close did not ACK a final save.' }
    Compare-State $closed $initial
    $checks.cases += [ordered]@{ name = 'fresh-start-and-normal-close'; passed = $true; activeSession = $closed.active_session; finalRevision = $closed.revision }

    # All non-ASCII fixture characters are JSON escapes so Windows PowerShell 5
    # can execute this UTF-8 source without a BOM or code-page assumptions.
    $texts = '{"title":"Phi\u00ean \u0111ang so\u1ea1n","draft":"Gi\u1eef nguy\u00ean b\u1ea3n nh\u00e1p\nKh\u00f4ng t\u1ef1 g\u1eedi \u0111\u1ebfn PI!","recovered":"Kh\u00f4i ph\u1ee5c th\u1ee7 c\u00f4ng"}' | ConvertFrom-Json
    $seeded = Join-Path $base 'restart data'
    [IO.Directory]::CreateDirectory($seeded) | Out-Null
    $secondFolder = Join-Path $cwd 'second project'
    [IO.Directory]::CreateDirectory($secondFolder) | Out-Null
    $expected = [pscustomobject][ordered]@{
        version = 3; revision = 20
        projects = @(
            [pscustomobject][ordered]@{ id = 'project-b'; name = 'Second project'; folder = $secondFolder; default_profile = 'Development'; last_session = 'session-c' },
            [pscustomobject][ordered]@{ id = 'project-a'; name = 'First project'; folder = $cwd; default_profile = 'Development'; last_session = 'session-b' }
        )
        sessions = @(
            [pscustomobject][ordered]@{ id = 'session-c'; project = 'project-b'; title = $texts.title; title_locked = $true; folder = $secondFolder; profile = 'Development'; pi_file = (Join-Path $base 'missing-pi-reference.jsonl'); draft = $texts.draft; recovered = @($texts.recovered); pinned = $true; archived = $true },
            [pscustomobject][ordered]@{ id = 'session-a'; project = 'project-a'; title = 'Earlier conversation'; title_locked = $true; folder = $cwd; profile = 'Development'; pi_file = $null; draft = 'Earlier draft'; recovered = @(); pinned = $false; archived = $true },
            [pscustomobject][ordered]@{ id = 'session-b'; project = 'project-a'; title = 'Last first-project session'; title_locked = $true; folder = $cwd; profile = 'Development'; pi_file = $null; draft = 'Independent draft'; recovered = @(); pinned = $true; archived = $false }
        )
        active_session = 'session-c'
        settings = [pscustomobject][ordered]@{ dark = $true; sidebar_open = $false; pi_path = (Join-Path $base 'never-launch-pi.exe'); read_only = $true; skip_project = $true }
    }
    Write-Snapshot (Join-Path $seeded 'workspace.json') $expected
    $null = Open-Owned $seeded
    # Closing while startup may still be loading must preserve the restored data.
    Close-Owned $seeded
    $restored = Read-Snapshot $seeded
    Compare-State $restored $expected
    if ($restored.revision -le 20) { throw 'Restart did not save restored application state on close.' }
    if (Test-Path -LiteralPath (Join-Path $base 'missing-pi-reference.jsonl')) { throw 'Restore created a replacement PI conversation.' }
    $checks.cases += [ordered]@{ name = 'restart-stable-ids-cwd-unicode-drafts-and-settings'; passed = $true; finalRevision = $restored.revision; activeSession = $restored.active_session; projectCount = @($restored.projects).Count; sessionCount = @($restored.sessions).Count }

    $recovery = Join-Path $base 'recovery data'
    [IO.Directory]::CreateDirectory($recovery) | Out-Null
    $corrupt = '{partial synthetic primary'
    [IO.File]::WriteAllText((Join-Path $recovery 'workspace.json'), $corrupt, $utf8)
    Write-Snapshot (Join-Path $recovery 'workspace.json.bak') $expected
    $null = Open-Owned $recovery
    Close-Owned $recovery
    $recovered = Read-Snapshot $recovery
    Compare-State $recovered $expected
    $quarantines = @(Get-ChildItem -LiteralPath $recovery -Filter 'workspace.corrupt-*.json')
    if ($quarantines.Count -ne 1 -or [IO.File]::ReadAllText($quarantines[0].FullName, $utf8) -cne $corrupt) { throw 'Corrupt primary was not preserved byte-for-byte.' }
    $checks.cases += [ordered]@{ name = 'native-backup-recovery-and-corrupt-file-preservation'; passed = $true; finalRevision = $recovered.revision }

    $migration = Join-Path $base 'legacy version one'
    [IO.Directory]::CreateDirectory($migration) | Out-Null
    $legacy = $expected | ConvertTo-Json -Depth 12 | ConvertFrom-Json
    $legacy.version = 1
    foreach ($session in $legacy.sessions) { $session.PSObject.Properties.Remove('pinned'); $session.PSObject.Properties.Remove('archived'); $session.PSObject.Properties.Remove('title_locked') }
    $migrationFile = Join-Path $migration 'workspace.json'
    Write-Snapshot $migrationFile $legacy
    $legacyHash = (Get-FileHash -LiteralPath $migrationFile -Algorithm SHA256).Hash
    $null = Open-Owned $migration
    Close-Owned $migration
    $migrated = Read-Snapshot $migration
    $migrationExpected = $expected | ConvertTo-Json -Depth 12 | ConvertFrom-Json
    foreach ($session in $migrationExpected.sessions) { $session.pinned = $false; $session.archived = $false }
    Compare-State $migrated $migrationExpected
    if ((Get-FileHash -LiteralPath ($migrationFile + '.bak') -Algorithm SHA256).Hash -cne $legacyHash) { throw 'Original version 1 commit was not preserved in the backup.' }
    $checks.cases += [ordered]@{ name = 'version-one-migration-preserves-drafts-references-and-original-backup'; passed = $true; finalRevision = $migrated.revision }

    $migrationTwo = Join-Path $base 'legacy version two'
    [IO.Directory]::CreateDirectory($migrationTwo) | Out-Null
    $legacyTwo = $expected | ConvertTo-Json -Depth 12 | ConvertFrom-Json
    $legacyTwo.version = 2
    foreach ($session in $legacyTwo.sessions) { $session.PSObject.Properties.Remove('title_locked') }
    $migrationTwoFile = Join-Path $migrationTwo 'workspace.json'
    Write-Snapshot $migrationTwoFile $legacyTwo
    $legacyTwoHash = (Get-FileHash -LiteralPath $migrationTwoFile -Algorithm SHA256).Hash
    $null = Open-Owned $migrationTwo
    Close-Owned $migrationTwo
    $migratedTwo = Read-Snapshot $migrationTwo
    Compare-State $migratedTwo $expected
    if ((Get-FileHash -LiteralPath ($migrationTwoFile + '.bak') -Algorithm SHA256).Hash -cne $legacyTwoHash) { throw 'Original version 2 commit was not preserved in the backup.' }
    $checks.cases += [ordered]@{ name = 'version-two-migration-preserves-organization-and-original-backup'; passed = $true; finalRevision = $migratedTwo.revision }

    $demo = Join-Path $base 'demo ignores data'
    [IO.Directory]::CreateDirectory($demo) | Out-Null
    $sentinel = Join-Path $demo 'workspace.json'
    [IO.File]::WriteAllText($sentinel, '{"version":999,"sentinel":"demo must not touch this"}', $utf8)
    $before = (Get-FileHash -LiteralPath $sentinel -Algorithm SHA256).Hash
    $null = Open-Owned $demo -Demo
    Close-Owned $demo
    if ((Get-FileHash -LiteralPath $sentinel -Algorithm SHA256).Hash -cne $before -or @(Get-ChildItem -LiteralPath $demo).Count -ne 1) { throw 'Demo accessed live GUI storage.' }
    $checks.cases += [ordered]@{ name = 'demo-storage-isolation'; passed = $true }
    $checks.status = 'passed'
} catch {
    $checks.status = 'failed'
    $checks['error'] = $_.Exception.Message
    throw
} finally {
    try { Close-Owned $base } finally {
        $checks.remainingGuiProcesses = @(Get-Process -Name 'pi-harness-gui' -ErrorAction SilentlyContinue).Count
        [IO.Directory]::CreateDirectory((Split-Path $reportPath -Parent)) | Out-Null
        [IO.File]::WriteAllText($reportPath, ($checks | ConvertTo-Json -Depth 12), $utf8)
        Write-Output "Native storage smoke: $($checks.status); report: $reportPath"
    }
}
