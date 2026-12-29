# Builds `adl-server` with a static CRT for Rune packaging (and dev builds).
#
# Why `+crt-static`: the server binary is compiled outside any bundle tool, so
# without this flag it dynamically imports VCRUNTIME140.dll /
# api-ms-win-crt-runtime-l1-1-0.dll and fails on machines without the VC++
# redistributable. Rune packaging copies `target/<profile>/adl-server.exe`
# byte-for-byte, so the flag must be applied here.
#
# Usage (run from `adlo/`):
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-stage-sidecar.ps1 [-Profile release]

param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "release"
)

$ErrorActionPreference = "Stop"

$WorkspaceRoot = Split-Path -Parent $PSScriptRoot            # adlo/
$Manifest = Join-Path $WorkspaceRoot "Cargo.toml"

# Fail fast when a dev instance holds the debug server image. Cargo would
# otherwise fail halfway through with an opaque "拒绝访问" on the output file.
$DebugServer = Join-Path $WorkspaceRoot "target\debug\adl-server.exe"
if (Test-Path -LiteralPath $DebugServer) {
    $locked = $true
    for ($attempt = 1; $attempt -le 5; $attempt += 1) {
        try {
            $probe = [System.IO.File]::Open(
                $DebugServer,
                [System.IO.FileMode]::Open,
                [System.IO.FileAccess]::ReadWrite,
                [System.IO.FileShare]::None
            )
            $probe.Close()
            $locked = $false
            break
        } catch {
            Start-Sleep -Milliseconds 400
        }
    }
    if ($locked) {
        Write-Error "target\debug\adl-server.exe is locked by a running dev instance. Run 'pnpm run dev:stop' from adlo/ and retry."
        exit 1
    }
}

# Preserve any caller-provided flags (e.g. CI's `-D warnings`) and append the
# static CRT requirement.
$env:RUSTFLAGS = (@($env:RUSTFLAGS, "-C target-feature=+crt-static") |
    Where-Object { -not [string]::IsNullOrWhiteSpace($_) }) -join " "

if ($Profile -eq "release") {
    & cargo build -p adl-server --manifest-path $Manifest --release
} else {
    & cargo build -p adl-server --manifest-path $Manifest
}
if ($LASTEXITCODE -ne 0) {
    Write-Error "cargo build -p adl-server failed (profile: $Profile)"
    exit $LASTEXITCODE
}

$Binary = Join-Path $WorkspaceRoot "target\$Profile\adl-server.exe"
if (-not (Test-Path -LiteralPath $Binary)) {
    Write-Error "adl-server binary not found at $Binary after build"
    exit 1
}

Write-Host "Built static-CRT sidecar: $Binary"
Write-Host "Static-CRT check (no dumpbin needed) - these must both print False:"
Write-Host "  `$s=[Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes('$Binary'))"
Write-Host "  `$s.Contains('VCRUNTIME140.dll'); `$s.Contains('api-ms-win-crt-runtime-l1-1-0.dll')"
