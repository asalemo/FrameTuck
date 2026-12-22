param([switch]$Gpu,[switch]$Native)
$ErrorActionPreference='Stop'
if ($Gpu -and $env:FRAMETUCK_BACKGROUND) {throw 'GPU tests are disabled in background mode.'}
Push-Location (Split-Path -Parent $PSScriptRoot)
$previousGpu=$env:TEST_GPU
$previousConfig=$env:FRAMETUCK_TEST_CONFIG
$previousWebView=$env:WEBVIEW2_USER_DATA_FOLDER
try {
    if ($Gpu) { $env:TEST_GPU='1' } else { $env:TEST_GPU=$null }
    cargo fmt --all -- --check
    if ($LASTEXITCODE) {throw 'Formatting failed'}
    cargo test --workspace --locked
    if ($LASTEXITCODE) {throw 'Rust checks failed'}
    cargo clippy --locked --all-targets --features smoke -- -D warnings
    if ($LASTEXITCODE) {throw 'Clippy failed'}
    cargo clippy --locked -p frametuck --all-targets -- -D warnings
    if ($LASTEXITCODE) {throw 'CLI Clippy failed'}
    cargo build --locked -p frametuck
    if ($LASTEXITCODE) {throw 'CLI build failed'}
    node tests/test-scan.mjs
    if ($LASTEXITCODE) {throw 'Cache checks failed'}
    node tests/test-cli.mjs
    if ($LASTEXITCODE) {throw 'CLI checks failed'}
    node tests/test-formats.mjs
    if ($LASTEXITCODE) {throw 'Media format checks failed'}
    node tests/test-ui.mjs
    if ($LASTEXITCODE) {throw 'Frontend checks failed'}
    if ($Native) {
        cargo build --locked --features smoke
        if ($LASTEXITCODE) {throw 'Desktop build failed'}
        $env:FRAMETUCK_TEST_CONFIG=Join-Path $PWD 'target/integration-settings'
        $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $PWD 'target/integration-profile'
        $run=Start-Process -FilePath (Join-Path $PWD 'target/debug/squeeze-video.exe') -WindowStyle Hidden -Wait -PassThru
        if ($run.ExitCode -ne 0) {throw "Native check failed ($($run.ExitCode)), see target/integration.log"}
        Write-Output 'Native WebView check passed'
    }
} finally {
    $env:FRAMETUCK_TEST_CONFIG=$previousConfig
    $env:TEST_GPU=$previousGpu
    $env:WEBVIEW2_USER_DATA_FOLDER=$previousWebView
    Pop-Location
}
