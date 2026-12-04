param(
    [Parameter(Mandatory=$true)][ValidatePattern('^[a-zA-Z0-9-]+$')][string]$Label,
    [string]$Executable = '',
    [ValidateRange(1,10)][int]$Runs = 3,
    [string]$Report = ''
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $gui = @(Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'pi-harness-gui.exe' })
    if ($gui.Count) { throw 'A GUI is running. Measurement/build refused; no process was closed.' }
    $local = Join-Path $root '.local/transcript-performance'
    New-Item -ItemType Directory -Force -Path $local | Out-Null
    if (!$Report) { $Report = Join-Path $local "$Label.json" }
    if (Test-Path -LiteralPath $Report) { throw 'Report already exists. Choose a fresh label/report to preserve prior evidence.' }
    $builtFromCurrentSource = [string]::IsNullOrWhiteSpace($Executable)
    if ($builtFromCurrentSource) {
        if (Test-Path -LiteralPath (Join-Path $local "$Label-tests.exe")) { throw 'Pinned test executable already exists. Choose a fresh label.' }
        $env:Path = "$env:USERPROFILE/.cargo/bin;$env:Path"
        $buildLog = Join-Path $local "$Label-build.jsonl"
        & cargo test --offline --locked --release --no-run --message-format=json 1> $buildLog
        if ($LASTEXITCODE) { throw "Release test build failed: $LASTEXITCODE" }
        $artifacts = @(Get-Content $buildLog | ForEach-Object {
            $item = $_ | ConvertFrom-Json
            if ($item.reason -eq 'compiler-artifact' -and $item.profile.test -and $item.target.name -eq 'pi-harness-gui' -and $item.executable) { $item.executable }
        })
        if ($artifacts.Count -ne 1) { throw 'Expected exactly one release test artifact.' }
        $Executable = Join-Path $local "$Label-tests.exe"
        Copy-Item -LiteralPath $artifacts[0] -Destination $Executable
    }
    $Executable = (Resolve-Path -LiteralPath $Executable).Path
    $cpu = Get-CimInstance Win32_Processor | Select-Object Name,NumberOfCores,NumberOfLogicalProcessors,MaxClockSpeed
    $machine = Get-CimInstance Win32_ComputerSystem | Select-Object Manufacturer,Model,TotalPhysicalMemory
    $os = Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber
    $results = @()
    for ($run = 1; $run -le $Runs; $run++) {
        $log = Join-Path $local "$Label-run-$run.log"
        $errorLog = Join-Path $local "$Label-run-$run.err"
        $process = Start-Process -FilePath $Executable -ArgumentList @('--exact','app::transcript::tests::performance::measure_long_transcript_release','--ignored','--nocapture','--test-threads=1') -WorkingDirectory $root -RedirectStandardOutput $log -RedirectStandardError $errorLog -NoNewWindow -PassThru
        if (!$process.WaitForExit(60000)) { throw "Measurement run $run exceeded the safeguard; PID $($process.Id) was not killed." }
        $process.WaitForExit()
        if ($process.ExitCode) { throw "Measurement run $run failed: $($process.ExitCode). Inspect $log" }
        $prefix = 'PI_GUI_TRANSCRIPT_BENCH '
        $lines = @(Get-Content -LiteralPath $log -Encoding UTF8 | Where-Object { $_.StartsWith($prefix) })
        if ($lines.Count -ne 1) { throw "Missing single measurement JSON in run $run." }
        $results += ($lines[0].Substring($prefix.Length) | ConvertFrom-Json)
    }
    $sourcePaths = @('Cargo.toml','Cargo.lock') + @(Get-ChildItem -Path src,scripts,tests -Recurse -File | ForEach-Object { $_.FullName.Substring($root.Length + 1).Replace('\','/') })
    $sourceHashes = $sourcePaths | Sort-Object | ForEach-Object {
        [pscustomobject]@{path=$_;sha256=(Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash.ToLowerInvariant()}
    }
    $result = [ordered]@{
        schemaVersion=1; label=$Label; measuredAt=(Get-Date -Format o)
        executable=$Executable; sha256=(Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash.ToLowerInvariant()
        sizeBytes=(Get-Item -LiteralPath $Executable).Length
        scope='Release test executable; synthetic headless egui CPU/layout. Not the GUI release binary or a GPU/startup/native acceptance benchmark.'
        hardware=[ordered]@{cpu=$cpu;machine=$machine;os=$os}
        builtFromCurrentSource=$builtFromCurrentSource
        sourceProvenance=$(if ($builtFromCurrentSource) { 'Built here from current source; hashes recorded at invocation, including layout cache and fixtures.' } else { 'Supplied pinned executable. Invocation source/toolchain do not establish its build provenance.' })
        invocationToolchain=(& (Join-Path $env:USERPROFILE '.cargo/bin/rustc.exe') --version)
        sourceAtInvocation=$sourceHashes; runs=$results; noPiOrModelCalls=$true
    }
    $result | ConvertTo-Json -Depth 15 | Set-Content -LiteralPath $Report -Encoding UTF8
    [pscustomobject]@{report=$Report;label=$Label;runs=$Runs;sha256=$result.sha256;warmP50Ms=@($results | ForEach-Object {$_.warm.frameWallMsP50});streamingP95Ms=@($results | ForEach-Object {$_.streaming.frameWallMsP95})} | ConvertTo-Json -Depth 4
} finally { Pop-Location }
