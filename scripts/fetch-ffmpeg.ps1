$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

# When PowerShell 7 starts this script in Windows PowerShell, as GitHub does, the
# module folders of version 7 come along and hide commands such as Get-FileHash.
$env:PSModulePath = Join-Path $PSHOME "Modules"

$version = "9.1"
$sha256  = "d010a19b78d5eae62dca8d4c7f195acd56dae8ed6fb85f72821edd9437da2898"
$name    = "ffmpeg-$version-full_build-shared"
$url     = "https://github.com/GyanD/codexffmpeg/releases/download/$version/$name.zip"

$root   = Split-Path -Parent $PSScriptRoot
$target = Join-Path $root "src-tauri/vendor/ffmpeg"
$marker = Join-Path $target "VERSION"

if ((Test-Path $marker) -and ((Get-Content $marker -Raw).Trim() -eq $version)) {
  Write-Host "FFmpeg $version is already installed."
  exit 0
}

$temp = Join-Path ([IO.Path]::GetTempPath()) ("Quark-" + [guid]::NewGuid())
New-Item -ItemType Directory -Force $temp | Out-Null
try {
  $zip = Join-Path $temp "ffmpeg.zip"
  Write-Host "Downloading FFmpeg $version..."
  Invoke-WebRequest $url -OutFile $zip -UseBasicParsing

  $actual = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
  if ($actual -ne $sha256) { throw "Checksum does not match: $actual" }

  Expand-Archive $zip -DestinationPath $temp
  if (Test-Path $target) { Remove-Item $target -Recurse -Force }
  New-Item -ItemType Directory -Force $target | Out-Null

  $source = Join-Path $temp $name
  Copy-Item (Join-Path $source "bin/*.dll") $target
  Copy-Item (Join-Path $source "bin/ffmpeg.exe") $target
  Copy-Item (Join-Path $source "bin/ffprobe.exe") $target
  Copy-Item (Join-Path $source "LICENSE") (Join-Path $target "LICENSE.txt")
  Set-Content $marker $version
  Write-Host "FFmpeg $version is ready."
}
finally {
  Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue
}
