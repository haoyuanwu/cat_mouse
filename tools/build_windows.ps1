param([switch]$Launch)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    python tools/build_web.py
    if ($LASTEXITCODE -ne 0) { throw 'Could not package the offline motion viewer' }
    cargo build --release --locked --bin mewstep
    if ($LASTEXITCODE -ne 0) { throw 'Windows build failed' }
    $dir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $built = Join-Path $dir 'release\mewstep.exe'
    $exe = Join-Path $PWD 'dist\Mewstep.exe'
    $running = Get-CimInstance -ClassName Win32_Process -Filter "Name='Mewstep.exe'" |
        Where-Object { $_.ExecutablePath -eq $exe -and $_.CommandLine -notmatch '--cursor-guard' } |
        Select-Object -First 1
    if ($null -ne $running) {
        if (-not $Launch) {
            Write-Output "Mewstep is running. The new executable is at $built"
            return
        }
        & "$PSScriptRoot\windows_probe.ps1" -Close -ExpectedId $running.ProcessId
    }
    Copy-Item -LiteralPath $built -Destination $exe -Force
    Write-Output $exe
    if ($Launch) {
        Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -WindowStyle Normal
    }
} finally {
    Pop-Location
}
