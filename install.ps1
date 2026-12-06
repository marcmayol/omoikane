# Installs omoi on Windows and sets up Omoikane in Claude Code.
#   irm https://raw.githubusercontent.com/marcmayol/omoikane/master/install.ps1 | iex
#
# Optional variables:
#   OMOIKANE_INSTALL_DIR   where the binary goes (default %LOCALAPPDATA%\Programs\omoikane)
#   OMOIKANE_VERSION       a specific version, e.g. v0.1.0 (default: the latest)
#   OMOIKANE_NO_MODEL=1    don't download the light model (~150 MB; without it, search by words only). The meaning model (~450 MB) is never downloaded here: omoi fetches it by itself once the memory reaches 1,500 memories
#   OMOIKANE_NO_SETUP=1    don't touch Claude Code
#   OMOIKANE_NO_AUTO_UPDATE=1  don't turn on the automatic update (omoi's daily one and the plugin's)
#   OMOIKANE_NO_PATH=1     don't add the folder to the user PATH
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'  # without the progress bar, Invoke-WebRequest is much faster on PowerShell 5.1

$repo = 'marcmayol/omoikane'
$dir = if ($env:OMOIKANE_INSTALL_DIR) { $env:OMOIKANE_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\omoikane' }
$base = if ($env:OMOIKANE_VERSION) { "https://github.com/$repo/releases/download/$($env:OMOIKANE_VERSION)" } else { "https://github.com/$repo/releases/latest/download" }
# Windows on ARM runs the x64 binary through emulation.
$package = 'omoi-x86_64-pc-windows-msvc.zip'

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("omoikane-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    Write-Host "Downloading $package..."
    Invoke-WebRequest -UseBasicParsing "$base/$package" -OutFile (Join-Path $tmp $package)
    Invoke-WebRequest -UseBasicParsing "$base/SHA256SUMS" -OutFile (Join-Path $tmp 'SHA256SUMS')

    # The checksum must match before anything is installed.
    $line = Get-Content (Join-Path $tmp 'SHA256SUMS') | Where-Object { $_ -match " $([regex]::Escape($package))$" }
    $expected = if ($line) { ($line -split ' ')[0] } else { '' }
    $actual = (Get-FileHash (Join-Path $tmp $package) -Algorithm SHA256).Hash.ToLower()
    if (-not $expected -or $expected -ne $actual) { throw "the SHA-256 checksum of $package doesn't match; nothing was installed" }

    # The checksum only proves the download is whole: SHA256SUMS comes from the same place. Its Ed25519
    # signature proves it is Omoikane's (the same key `omoi upgrade` checks). Windows has no Ed25519 of
    # its own: it is checked with OpenSSL 3 if there is one (Git for Windows brings it); if not, it says so.
    $openssl = Get-Command openssl -ErrorAction SilentlyContinue
    foreach ($c in @("$env:ProgramFiles\Git\mingw64\bin\openssl.exe", "$env:ProgramFiles\Git\usr\bin\openssl.exe")) {
        if (-not $openssl -and (Test-Path $c)) { $openssl = Get-Command $c }
    }
    if ($openssl -and ((& $openssl version) -match '^OpenSSL [3-9]')) {
        Invoke-WebRequest -UseBasicParsing "$base/SHA256SUMS.sig" -OutFile (Join-Path $tmp 'SHA256SUMS.sig')
        $pem = Join-Path $tmp 'omoikane.pem'
        [IO.File]::WriteAllText($pem, "-----BEGIN PUBLIC KEY-----`nMCowBQYDK2VwAyEAN58YHBFelYt4PAxtPJ+qmBYzq9702MN8Nh1KsBpqCbk=`n-----END PUBLIC KEY-----`n")
        & $openssl pkeyutl -verify -pubin -inkey $pem -rawin -in (Join-Path $tmp 'SHA256SUMS') -sigfile (Join-Path $tmp 'SHA256SUMS.sig') *> $null
        if ($LASTEXITCODE -ne 0) { throw "the release signature doesn't match Omoikane's key; nothing was installed" }
    } else {
        Write-Warning "no OpenSSL 3 here, so the release signature wasn't checked (the SHA-256 checksum was)."
    }

    Expand-Archive (Join-Path $tmp $package) -DestinationPath $tmp -Force
    New-Item -ItemType Directory -Path $dir -Force | Out-Null
    $exe = Join-Path $dir 'omoi.exe'
    try {
        Copy-Item (Join-Path $tmp 'omoi.exe') $exe -Force
    } catch {
        throw "can't replace ${exe}: an open Claude Code session is probably using it. Close them and run the installer again."
    }
    Write-Host "Installed: $exe ($(& $exe --version))"

    if (-not $env:OMOIKANE_NO_PATH) {
        $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
        if (-not (($userPath -split ';') -contains $dir)) {
            [Environment]::SetEnvironmentVariable('Path', ($(if ($userPath) { "$userPath;" }) + $dir), 'User')
            Write-Host "Added to your user PATH: $dir (new terminals will see it)."
        }
        if (-not (($env:Path -split ';') -contains $dir)) { $env:Path = "$env:Path;$dir" }
    }

    if (-not $env:OMOIKANE_NO_MODEL) {
        & $exe model install
        if ($LASTEXITCODE -ne 0) { Write-Warning "couldn't install the model; try again with: omoi model install" }
    }
    if (-not $env:OMOIKANE_NO_SETUP) {
        if ($env:OMOIKANE_NO_AUTO_UPDATE) { & $exe setup claude --yes --no-auto-update } else { & $exe setup claude --yes }
        if ($LASTEXITCODE -ne 0) { Write-Warning "Claude Code isn't set up yet; once you have it, run: omoi setup claude" }
    }
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
