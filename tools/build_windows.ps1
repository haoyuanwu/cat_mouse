param([switch]$Launch, [switch]$Installer)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    $dir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $buildArgs = @('build', '--release', '--locked', '--bin', 'mewstep')
    if ($Installer) {
        $compiler = Join-Path $env:ProgramFiles 'Inno Setup 7\ISCC.exe'
        if (-not (Test-Path -LiteralPath $compiler -PathType Leaf)) {
            $compiler = (Get-Command ISCC.exe -CommandType Application -ErrorAction SilentlyContinue).Source
        }
        if (-not $compiler) { throw 'Install Inno Setup 7 or add its ISCC.exe to PATH.' }
        $buildArgs += @('--target', 'x86_64-pc-windows-msvc')
        $dir = Join-Path $dir 'x86_64-pc-windows-msvc'
    }
    python tools/build_web.py
    if ($LASTEXITCODE -ne 0) { throw 'Could not package the offline motion viewer' }
    $previousFlags = $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS
    try {
        if ($Installer) {
            # Include the C runtime in both Windows downloads.
            $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = "$previousFlags -C target-feature=+crt-static".Trim()
        }
        cargo @buildArgs
        if ($LASTEXITCODE -ne 0) { throw 'Windows build failed' }
    } finally {
        if ($Installer) { $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = $previousFlags }
    }
    $built = Join-Path $dir 'release\mewstep.exe'
    if ($Installer) {
        # A running portable app can lock dist\Mewstep.exe. Always package the new binary.
        $payload = (Resolve-Path -LiteralPath $built).ProviderPath
        & $compiler "--define=MewstepExe=$payload" "$PSScriptRoot\Mewstep.iss"
        if ($LASTEXITCODE -ne 0) { throw 'Windows installer build failed' }
    }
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
