param([switch]$Rebuild, [switch]$Demo)
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath("$PSScriptRoot\..")
$exe = Join-Path $root 'target\release\pi-harness-gui.exe'
if ($Rebuild -or !(Test-Path $exe)) {
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    $cargoPath = if ($cargo) { $cargo.Source } else { Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
    if (!(Test-Path $cargoPath)) { throw 'Install Rust stable and Windows C++ build prerequisites first.' }
    Push-Location $root
    try {
        & $cargoPath build --locked --release
        if ($LASTEXITCODE -ne 0) { throw "Build failed with exit code $LASTEXITCODE" }
    } finally { Pop-Location }
}
if ($Demo) {
    Start-Process -FilePath $exe -WorkingDirectory $root -ArgumentList '--demo'
} else {
    Start-Process -FilePath $exe -WorkingDirectory $root
}
