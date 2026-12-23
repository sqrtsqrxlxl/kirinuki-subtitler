# Builds the app on Windows with its own copy of Node, so the versions installed on the PC
# don't matter and don't change. Rust's version is fixed the same way by rust-toolchain.toml.
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = "Tls12"
$root = (Resolve-Path "$PSScriptRoot/..").Path
Set-Location -LiteralPath $root

$version = "v24.24.0"
$node = Join-Path $root ".tools/node-$version-win-x64"
if (-not (Test-Path -LiteralPath "$node/node.exe")) {
  Write-Host "Getting Node $version"
  New-Item "$root/.tools" -ItemType Directory -Force | Out-Null
  $zip = "$root/.tools/node.zip"
  Invoke-WebRequest "https://nodejs.org/dist/$version/node-$version-win-x64.zip" -OutFile $zip -UseBasicParsing
  if ((Get-FileHash -LiteralPath $zip).Hash -ne "97cde0e6f2bfc44422cdb37ea507ca06f257b8bd70852ee532d44684e46561fc") { throw "Node has the wrong checksum" }
  Expand-Archive -LiteralPath $zip "$root/.tools" -Force
  Remove-Item -LiteralPath $zip
}
$env:PATH = "$node;$env:PATH"

function Invoke-Step($what, [scriptblock]$run) {
  Write-Host $what
  # Programs report progress on the error stream, which must not count as a failure.
  $ErrorActionPreference = "Continue"
  & $run
  if ($LASTEXITCODE -ne 0) { throw "$what did not work" }
}

if (-not (Test-Path "src-tauri/bin/llama/llama-server.exe")) {
  Write-Host "Getting ffmpeg, the speech program and the translation program"
  & "$PSScriptRoot/fetch-tools.ps1"
}
Invoke-Step "Getting the packages the window uses" { npm.cmd ci --no-fund --no-audit }
Invoke-Step "Building the app" { npx.cmd tauri build --no-bundle }
