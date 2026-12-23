# Puts the helper programs the app ships with into src-tauri/bin (Windows).
# Versions and checksums are fixed, so a changed download is refused.
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$bin = Join-Path $PSScriptRoot "../src-tauri/bin"
$work = Join-Path ([IO.Path]::GetTempPath()) "subtitler-tools"
Remove-Item $bin, $work -Recurse -Force -ErrorAction SilentlyContinue
New-Item $bin, "$bin/cpu", "$bin/llama", "$bin/licenses", $work -ItemType Directory | Out-Null

function Get-Zip($name, $url, $sha256) {
  $zip = Join-Path $work "$name.zip"
  Invoke-WebRequest $url -OutFile $zip -UseBasicParsing
  $actual = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
  if ($actual -ne $sha256) { throw "$name has the wrong checksum: $actual" }
  Expand-Archive $zip (Join-Path $work $name)
  # Most archives hold a single folder, some hold the files directly.
  $folder = Get-ChildItem (Join-Path $work $name) -Directory | Select-Object -First 1
  if ($folder) { $folder.FullName } else { Join-Path $work $name }
}

$ffmpeg = Get-Zip "ffmpeg" "https://github.com/GyanD/codexffmpeg/releases/download/8.1.2/ffmpeg-8.1.2-essentials_build.zip" "db580001caa24ac104c8cb856cd113a87b0a443f7bdf47d8c12b1d740584a2ec"
Copy-Item "$ffmpeg/bin/ffmpeg.exe", "$ffmpeg/bin/ffprobe.exe" $bin
Copy-Item "$ffmpeg/LICENSE" "$bin/licenses/ffmpeg.txt"

$asr = "https://github.com/CrispStrobe/CrispASR/releases/download/v0.8.61"
$gpu = Get-Zip "crispasr" "$asr/crispasr-windows-x86_64-vulkan.zip" "528de6bcf1c98691a7c6900ab2599c194725b62613b77429ea534b43b70a8071"
$cpu = Get-Zip "crispasr-cpu" "$asr/crispasr-windows-x86_64-cpu.zip" "35dcb2920a5b0f8f2f9c4f70245baa3ba02b3ad67658e6415273898bb9ae7dee"
Copy-Item "$gpu/*" $bin -Include "crispasr.exe", "*.dll" -Exclude "whisper.dll"
Copy-Item "$cpu/*" "$bin/cpu" -Include "crispasr.exe", "*.dll" -Exclude "whisper.dll"
Copy-Item "$gpu/LICENSE" "$bin/licenses/crispasr.txt"
Copy-Item "$gpu/THIRD_PARTY_NOTICES.txt" "$bin/licenses/crispasr-third-party.txt"

# Translating on this computer.
$llama = Get-Zip "llama" "https://github.com/ggml-org/llama.cpp/releases/download/b13636/llama-b13636-bin-win-vulkan-x64.zip" "53b2798a10f5a336992037d8801986596dfb0050c068c7cfff16e9ee789596eb"
$parts = "llama-server.exe", "llama-server-impl.dll", "llama-common.dll", "llama.dll", "mtmd.dll", "ggml.dll", "ggml-base.dll", "ggml-vulkan.dll", "ggml-cpu-*.dll", "libomp.dll"
Copy-Item "$llama/*" "$bin/llama" -Include $parts
Copy-Item "$llama/LICENSE-LLVM-OpenMP" "$bin/licenses/openmp.txt"
Invoke-WebRequest "https://raw.githubusercontent.com/ggml-org/llama.cpp/b13636/LICENSE" -OutFile "$bin/licenses/llama.cpp.txt" -UseBasicParsing

# These programs need Microsoft's C++ runtime, which not every PC has.
foreach ($dll in "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll", "vcomp140.dll") {
  Copy-Item "$env:SystemRoot/System32/$dll" $bin
  Copy-Item "$env:SystemRoot/System32/$dll" "$bin/cpu"
  Copy-Item "$env:SystemRoot/System32/$dll" "$bin/llama"
}
# A missing DLL shows up here rather than on somebody's PC.
& "$bin/llama/llama-server.exe" --version
if ($LASTEXITCODE -ne 0) { throw "llama-server does not start" }
Get-ChildItem $bin -Recurse -File | Select-Object Length, Name | Format-Table
