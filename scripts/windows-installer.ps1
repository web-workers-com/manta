# Builds Manta's Windows installer: optimised release build, then Inno Setup.
#
#   pwsh scripts/windows-installer.ps1    -> dist\Manta-<version>-x64-setup.exe
#                                            dist\Manta-<version>-x64-setup.exe.sha256
#   pwsh scripts/windows-installer.ps1 -Fast
#       the same installer from a quicker build (the profile "perf": no LTO, every
#       core), to try the installer itself. Not for a release: the program is a
#       little slower and bigger.
#
# Needs: the Rust toolchain (x86_64-pc-windows-msvc), a Perl for the bundled OpenSSL
# (Strawberry Perl; OPENSSL_SRC_PERL names another one) and Inno Setup 6 (ISCC.exe on
# the PATH, in its usual folder, or named by MANTA_ISCC). With cwebp on the PATH the
# screenshots of the manual are embedded as WebP (about a third smaller).
#
# The installer is not code-signed: Windows SmartScreen warns on the first start of a
# download until the file has a reputation. Updates are checked by their Ed25519
# signature (scripts/stage-update.sh windows <installer>), not by a code signature.
param([switch]$Fast)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$root = (Get-Location).Path

$version = ((cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages |
    Where-Object { $_.name -eq 'manta' }).version
if (-not $version) { throw 'no version for the package manta' }
# Version resources are four numbers; a pre-release suffix (-beta.1) is left out.
$numeric = ($version -replace '-.*$', '') + '.0'

$iscc = $env:MANTA_ISCC
if (-not $iscc) {
    $found = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($found) { $iscc = $found.Source }
}
if (-not $iscc) {
    $iscc = @(
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    ) | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $iscc) { throw 'Inno Setup 6 not found (ISCC.exe); install it or set MANTA_ISCC' }

if (Get-Command cwebp -ErrorAction SilentlyContinue) { $env:MANTA_REQUIRE_CWEBP = '1' }
$profile_ = if ($Fast) { 'perf' } else { 'release' }
cargo build --profile $profile_ -p manta
if ($LASTEXITCODE -ne 0) { throw 'the build failed' }

# The program must not need the Visual C++ runtime: Windows doesn't bring it, and the
# machines that build and test have it, so a start test doesn't notice (.cargo/config.toml).
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$root\target\$profile_\manta.exe"))
if ($text -match '(?i)(vcruntime|msvcp)\d+(_\d+)?\.dll') {
    throw "manta.exe needs $($Matches[0]), which is not part of Windows (crt-static is missing)"
}

New-Item -ItemType Directory -Force dist | Out-Null
& $iscc /Qp "/DAppVersion=$version" "/DAppVersionNumeric=$numeric" "/DSourceDir=$root" "/DBinDir=$root\target\$profile_" `
    "/DOutputDir=$root\dist" packaging\windows\manta.iss
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed' }

$name = "Manta-$version-x64-setup.exe"
$out = Join-Path $root "dist\$name"
if (-not (Test-Path $out)) { throw "Inno Setup did not produce $out" }
$hash = (Get-FileHash $out -Algorithm SHA256).Hash.ToLower()
# The same format as sha256sum writes: "<hash>  <name>", LF.
[IO.File]::WriteAllText("$out.sha256", "$hash  $name`n")
Get-Item $out | Format-List Name, Length
Get-Content "$out.sha256"
