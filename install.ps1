# Cakra installer untuk Windows (PowerShell 5.1+ / 7+)
#   irm https://raw.githubusercontent.com/zyvex-star/cakra/main/install.ps1 | iex
# Opsi (environment variable): CAKRA_VERSION, CAKRA_INSTALL_DIR, CAKRA_REPO, CAKRA_DOWNLOAD_BASE
$ErrorActionPreference = "Stop"
try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 } catch {}
$ProgressPreference = "SilentlyContinue"

$Repo = if ($env:CAKRA_REPO) { $env:CAKRA_REPO } else { "zyvex-star/cakra" }
$Version = if ($env:CAKRA_VERSION) { $env:CAKRA_VERSION } else { "latest" }
$InstallDir = if ($env:CAKRA_INSTALL_DIR) { $env:CAKRA_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "Programs\cakra" }

$arch = $env:PROCESSOR_ARCHITECTURE
if ($arch -ne "AMD64" -and $arch -ne "ARM64") { throw "Arsitektur '$arch' belum didukung" }
if ($arch -eq "ARM64") { Write-Host "! Windows ARM64: memakai build x64 (dijalankan lewat emulasi)" }
$asset = "cakra-x86_64-pc-windows-msvc.zip"

if ($env:CAKRA_DOWNLOAD_BASE) { $base = $env:CAKRA_DOWNLOAD_BASE }
elseif ($Version -eq "latest") { $base = "https://github.com/$Repo/releases/latest/download" }
else { $base = "https://github.com/$Repo/releases/download/v$($Version.TrimStart('v'))" }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("cakra-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    Write-Host "› mengunduh $asset ($Version)"
    $zip = Join-Path $tmp $asset
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$asset" -OutFile $zip

    try {
        $sums = (Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS").Content
        if ($sums -is [byte[]]) { $sums = [Text.Encoding]::UTF8.GetString($sums) }
        $line = ($sums -split "`n" | Where-Object { $_ -match [regex]::Escape($asset) + "\s*$" } | Select-Object -First 1)
        if (-not $line) { throw "checksum untuk $asset tidak ada di SHA256SUMS" }
        $want = ($line.Trim() -split "\s+")[0].ToLower()
        $got = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
        if ($got -ne $want) { throw "checksum tidak cocok (diharapkan $want, didapat $got)" }
        Write-Host "✓ checksum cocok"
    } catch [System.Net.WebException] {
        Write-Host "! SHA256SUMS tidak tersedia, verifikasi dilewati"
    }

    Expand-Archive -Force -Path $zip -DestinationPath $tmp
    if (-not (Test-Path (Join-Path $tmp "cakra.exe"))) { throw "arsip tidak berisi cakra.exe" }
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Copy-Item -Force (Join-Path $tmp "cakra.exe") (Join-Path $InstallDir "cakra.exe")
    Write-Host "✓ terpasang: $(Join-Path $InstallDir 'cakra.exe')"
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

# tambahkan ke PATH pengguna
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (($userPath -split ";") -notcontains $InstallDir) {
    [Environment]::SetEnvironmentVariable("Path", ($userPath.TrimEnd(";") + ";" + $InstallDir), "User")
    $env:Path += ";$InstallDir"
    Write-Host "✓ $InstallDir ditambahkan ke PATH (buka terminal baru agar berlaku di mana-mana)"
}

# cek Python
$py = $null
foreach ($c in @("python", "py", "python3")) {
    if (Get-Command $c -ErrorAction SilentlyContinue) {
        & $c -c "import sys; sys.exit(0 if sys.version_info >= (3, 9) else 1)" 2>$null
        if ($LASTEXITCODE -eq 0) { $py = $c; break }
    }
}
if (-not $py) {
    Write-Host ""
    Write-Host "! Python 3.9+ tidak ditemukan (dibutuhkan Cakra)."
    Write-Host "  Pasang:  winget install Python.Python.3.12   (atau dari python.org, centang 'Add to PATH')"
}
Write-Host ""
Write-Host "Selesai. Buka terminal baru lalu jalankan:  cakra   (cek instalasi: cakra doctor)"
