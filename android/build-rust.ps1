param(
    [switch]$Release,
    [string[]]$Abis = @("arm64-v8a", "armeabi-v7a", "x86_64")
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$manifestPath = Join-Path $repoRoot "crates\Cargo.toml"
$jniLibsDir = Join-Path $PSScriptRoot "app\src\main\jniLibs"
$kotlinOutDir = Join-Path $PSScriptRoot "app\src\main\java"

# Ensure Rust + MinGW host tools (including libclang.dll for rquickjs bindgen) are on PATH
$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
$mingwBin = Join-Path $env:USERPROFILE ".mingw64\bin"
if (Test-Path $mingwBin) {
    $env:PATH = "$mingwBin;$env:PATH"
    if (-not $env:LIBCLANG_PATH) {
        $env:LIBCLANG_PATH = $mingwBin
    }
}
if (Test-Path $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }

# Resolve ANDROID_NDK_HOME if unset
if (-not $env:ANDROID_NDK_HOME -or -not (Test-Path $env:ANDROID_NDK_HOME)) {
    $sdkRoot = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { Join-Path $env:LOCALAPPDATA "Android\Sdk" }
    $ndkParent = Join-Path $sdkRoot "ndk"
    if (Test-Path $ndkParent) {
        $latestNdk = Get-ChildItem -Path $ndkParent -Directory | Sort-Object Name -Descending | Select-Object -First 1
        if ($latestNdk) {
            $env:ANDROID_NDK_HOME = $latestNdk.FullName
        }
    }
}

if (-not $env:ANDROID_NDK_HOME -or -not (Test-Path $env:ANDROID_NDK_HOME)) {
    throw "ANDROID_NDK_HOME could not be resolved. Install Android NDK and set ANDROID_NDK_HOME."
}

Write-Host "Using ANDROID_NDK_HOME=$env:ANDROID_NDK_HOME"
New-Item -ItemType Directory -Force -Path $jniLibsDir | Out-Null
New-Item -ItemType Directory -Force -Path $kotlinOutDir | Out-Null

$ndkArgs = @("ndk")
foreach ($abi in $Abis) {
    $ndkArgs += @("-t", $abi)
}
$ndkArgs += @(
    "-o", $jniLibsDir,
    "--platform", "26",
    "build",
    "--manifest-path", $manifestPath,
    "-p", "ytm-android-ffi"
)
if ($Release) {
    $ndkArgs += "--release"
}

Write-Host "Running: cargo $($ndkArgs -join ' ')"
& cargo @ndkArgs
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$arm64So = Join-Path $jniLibsDir "arm64-v8a\libytm_android_ffi.so"
if (-not (Test-Path $arm64So)) {
    $firstAbi = $Abis[0]
    $arm64So = Join-Path $jniLibsDir "$firstAbi\libytm_android_ffi.so"
}
if (-not (Test-Path $arm64So)) {
    throw "Expected compiled shared library not found at $arm64So"
}

$bindgenLib = $arm64So
if ($Release) {
    Write-Host "Building unstripped host ytm-android-ffi for UniFFI metadata extraction..."
    & cargo build --manifest-path $manifestPath -p ytm-android-ffi
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
    $hostDll = Join-Path $repoRoot "crates\target\debug\ytm_android_ffi.dll"
    if (Test-Path $hostDll) {
        $bindgenLib = $hostDll
    }
}

Write-Host "Generating UniFFI Kotlin bindings from $bindgenLib..."
& cargo run --manifest-path $manifestPath --bin uniffi-bindgen -- generate `
    --library $bindgenLib `
    --language kotlin `
    --out-dir $kotlinOutDir
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

Write-Host "Rust Android build and UniFFI binding generation succeeded."
