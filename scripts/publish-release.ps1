<#
.SYNOPSIS
    Self-hosted Windows build, packaging, manifest generation, and GitHub Release upload for Zalo Rust.
#>
param(
    [string]$Version = "",
    [string]$Repo = "khuongnv/zalo-rust",
    [string]$Notes = "",
    [switch]$SkipBuild,
    [switch]$Publish
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $RepoRoot

if ([string]::IsNullOrWhiteSpace($Version)) {
    $verMatch = Select-String -Path (Join-Path $RepoRoot "Cargo.toml") -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $verMatch) {
        throw "Could not read version from Cargo.toml"
    }
    $Version = $verMatch.Matches[0].Groups[1].Value.TrimStart('v', 'V')
} else {
    $Version = $Version.TrimStart('v', 'V')
}

$Tag = "v$Version"
if ([string]::IsNullOrWhiteSpace($Notes)) {
    $Notes = "Zalo Rust $Tag (self-hosted release)"
}

if (-not $SkipBuild) {
    $vcvars = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
    if (Test-Path $vcvars) {
        $extraPath = "C:\Program Files\CMake\bin;C:\Strawberry\perl\bin;$env:LOCALAPPDATA\bin\NASM"
        cmd /c "`"$vcvars`" && set `"PATH=$extraPath;%PATH%`" && cargo build --release --bin zalo-rust"
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release --bin zalo-rust failed with exit code $LASTEXITCODE"
        }
    } else {
        cargo build --release --bin zalo-rust
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release --bin zalo-rust failed with exit code $LASTEXITCODE"
        }
    }
}

$ExePath = Join-Path $RepoRoot "target\release\zalo-rust.exe"
if (-not (Test-Path $ExePath)) {
    throw "Release binary not found at $ExePath"
}

$StageDir = Join-Path $RepoRoot "dist\zalo-rust-windows-x64"
$AssetsDir = Join-Path $RepoRoot "dist\release-assets"
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
if (Test-Path $AssetsDir) { Remove-Item -Recurse -Force $AssetsDir }
New-Item -ItemType Directory -Force -Path (Join-Path $StageDir "bin") | Out-Null
New-Item -ItemType Directory -Force -Path $AssetsDir | Out-Null

Copy-Item $ExePath (Join-Path $StageDir "zalo-rust.exe") -Force
Copy-Item (Join-Path $RepoRoot "assets\zalo-rust.ico") (Join-Path $StageDir "zalo-rust.ico") -Force
Copy-Item (Join-Path $RepoRoot "assets\zalo-rust.png") (Join-Path $StageDir "zalo-rust.png") -Force

# Bundle local ffmpeg/ffprobe if available (from PATH or WinGet Gyan.FFmpeg package)
$ffmpeg = Get-Command ffmpeg.exe -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
$ffprobe = Get-Command ffprobe.exe -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
if (-not $ffmpeg) {
    $ffmpeg = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\Gyan.FFmpeg*" -Recurse -Filter "ffmpeg.exe" -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $ffprobe) {
    $ffprobe = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\Gyan.FFmpeg*" -Recurse -Filter "ffprobe.exe" -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
}
if ($ffmpeg -and (Test-Path $ffmpeg)) {
    Copy-Item $ffmpeg (Join-Path $StageDir "bin\ffmpeg.exe") -Force
}
if ($ffprobe -and (Test-Path $ffprobe)) {
    Copy-Item $ffprobe (Join-Path $StageDir "bin\ffprobe.exe") -Force
}

$ZipPath = Join-Path $AssetsDir "zalo-rust-windows-x64.zip"
Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -Force

$Iscc = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
if ((Test-Path $Iscc) -and (Test-Path (Join-Path $StageDir "bin\ffmpeg.exe")) -and (Test-Path (Join-Path $StageDir "bin\ffprobe.exe"))) {
    & $Iscc "/DMyAppVersion=$Version" (Join-Path $RepoRoot "packaging\windows\zalo-rust.iss")
    $SetupOut = Join-Path $RepoRoot "dist\ZaloRust-Setup-x64.exe"
    if (Test-Path $SetupOut) {
        Copy-Item $SetupOut (Join-Path $AssetsDir "ZaloRust-Setup-x64.exe") -Force
    }
}

python (Join-Path $RepoRoot "scripts\generate-latest-json.py") `
    --version $Version `
    --repo $Repo `
    --assets-dir $AssetsDir `
    --notes $Notes
if ($LASTEXITCODE -ne 0) {
    throw "generate-latest-json.py failed with exit code $LASTEXITCODE"
}

Get-ChildItem $AssetsDir | Select-Object Name, Length

if ($Publish) {
    $existing = gh release view $Tag --repo $Repo 2>$null
    if ($LASTEXITCODE -eq 0) {
        $files = Get-ChildItem $AssetsDir -File | ForEach-Object { $_.FullName }
        gh release upload $Tag @files --repo $Repo --clobber
    } else {
        $files = Get-ChildItem $AssetsDir -File | ForEach-Object { $_.FullName }
        gh release create $Tag @files --repo $Repo --title "Zalo Rust $Tag" --notes $Notes
    }
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to publish GitHub Release $Tag"
    }
}
