# PowerShell 7. Run from a complete checkout with local builds and FFmpeg.
# Package only explicitly listed files. Every ZIP entry is checked against its source.
param([ValidatePattern('^\d+\.\d+\.\d+$')][string]$MediaVersion,[ValidatePattern('^\d+\.\d+\.\d+$')][string]$FilmVersion)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$version=(Get-Content -Raw -LiteralPath (Join-Path $root 'package.json') | ConvertFrom-Json).version
if ($version -notmatch '^\d+\.\d+\.\d+$'){throw 'Invalid version'}
Push-Location $root
try {
$prefix="FrameTuck-$version"
$portable="$prefix-Windows-x64-Portable.zip"
$setup="$prefix-Windows-x64-Setup.exe"
$source="source-$version.zip"
$cli="$prefix-Windows-x64-CLI.zip"
$mediaPrefix=if($MediaVersion){"FrameTuck-$MediaVersion"}else{$prefix}
$examples="$mediaPrefix-Examples.zip"
$video=if($FilmVersion){"FrameTuck-$FilmVersion-Presentation.mp4"}else{"$prefix-Presentation.mp4"}
$gui=Get-Item 'FrameTuck.exe'
if ($gui.VersionInfo.ProductVersion -ne $version -or (Get-Item "releases/$setup").VersionInfo.ProductVersion -ne $version){throw 'Version mismatch'}
foreach ($pair in @(@('FrameTuck.exe','target/release/squeeze-video.exe'),@('bin/frametuck.exe','target/release/frametuck.exe'))){
 if ((Get-FileHash -LiteralPath $pair[0]).Hash -ne (Get-FileHash -LiteralPath $pair[1]).Hash){throw "Stale file $($pair[0])"}
}
$info=& .\bin\frametuck.exe check --json | ConvertFrom-Json
if ($LASTEXITCODE -or $info.version -ne $version){throw 'CLI build or tools not ready'}
$commandLine=@('bin/frametuck.exe','portable.ini.example','docs/CLI.md','THIRD-PARTY-NOTICES.txt','LICENSE','docs/examples/profiles/archive-96.json','docs/examples/profiles/vmaf-92.json','docs/linux-intel.md','docs/nas.md','docs/vmaf-cuda.md','docs/CLI.fr.md','docs/nas.fr.md','docs/linux-intel.fr.md')
if(Test-Path 'bin/frametuck-vmaf-cuda.exe'){$commandLine+=@('bin/frametuck-vmaf-cuda.exe','bin/VMAF-NOTICES.txt')}
$application=$commandLine+@('FrameTuck.exe','docs/START-HERE.md','docs/START-HERE.fr.md')
$project=@(
 '.github/dependabot.yml'
 '.github/workflows/docs.yml'
 'SECURITY.md'
 'docs/PRIVACY.md'
 'docs/SHA256SUMS-1.26.0.txt'
 'docs/assets/frametuck.svg'
 'docs/assets/desktop.png'
 'packaging/release.py'
 '.dockerignore'
 '.github/ISSUE_TEMPLATE/bug_report.yml'
 '.github/ISSUE_TEMPLATE/feature_request.yml'
 '.github/pull_request_template.md'
 '.github/workflows/container.yml'
 '.github/workflows/desktop.yml'
 '.gitignore'
 'CHANGELOG.md'
 'CONTRIBUTING.md'
 'Cargo.lock'
 'Cargo.toml'
 'Dockerfile'
 'docker-compose.yml'
 'docs/SYNOLOGY.md'
 'docs/SYNOLOGY.fr.md'
 'LICENSE'
 'README.md'
 'THIRD-PARTY-NOTICES.txt'
 'build.rs'
 'cli/Cargo.toml'
 'cli/src/args.rs'
 'cli/src/main.rs'
 'docs/CHANGELOG.fr.md'
 'docs/CLI.fr.md'
 'docs/CLI.md'
 'docs/README.fr.md'
 'docs/ROADMAP.fr.md'
 'docs/ROADMAP.md'
 'docs/START-HERE.fr.md'
 'docs/START-HERE.md'
 'docs/VALIDATION.fr.md'
 'docs/VALIDATION.md'
 'docs/examples/profiles/archive-96.json'
 'docs/examples/profiles/vmaf-92.json'
 'docs/linux-intel.fr.md'
 'docs/linux-intel.md'
 'docs/nas.fr.md'
 'docs/nas.md'
 'docs/vmaf-cuda.md'
 'package-lock.json'
 'package.json'
 'packaging/Dockerfile.intel'
 'packaging/build.mjs'
 'packaging/check-installer.mjs'
 'packaging/demo.mjs'
 'packaging/icons/128x128.png'
 'packaging/icons/128x128@2x.png'
 'packaging/icons/32x32.png'
 'packaging/icons/icon.icns'
 'packaging/icons/icon.ico'
 'packaging/icons/icon.png'
 'packaging/icons/mark.svg'
 'packaging/notices.mjs'
 'packaging/package-windows.ps1'
 'packaging/portable.ini.example'
 'packaging/verify.ps1'
 'packaging/vmaf-cuda.c'
 'src/batch.rs'
 'src/engine.rs'
 'src/lib.rs'
 'src/main.rs'
 'src/media.rs'
 'src/media/analysis.rs'
 'src/media/audit.rs'
 'src/media/benchmark.rs'
 'src/media/formats.rs'
 'src/media/index.rs'
 'src/media/optimize.rs'
 'src/media/picture.rs'
 'src/media/playback.rs'
 'src/media/predict.rs'
 'src/media/replacement.rs'
 'src/media/routing.rs'
 'src/media/stages.rs'
 'src/media/tracks.rs'
 'src/media/transform.rs'
 'src/media/vmaf.rs'
 'src/profiles.rs'
 'src/queue.rs'
 'src/services.rs'
 'src/smoke.rs'
 'src/source.rs'
 'src/system.rs'
 'src/tests.rs'
 'src/watch.rs'
 'src/windows_bin.rs'
 'tauri.conf.json'
 'tests/test-cli.mjs'
 'tests/test-formats.mjs'
 'tests/test-scan.mjs'
 'tests/test-ui.mjs'
 'ui/advisor.js'
 'ui/app.js'
 'ui/assets/Inter-LICENSE.txt'
 'ui/assets/Tabler-LICENSE.txt'
 'ui/assets/adjustments-horizontal.svg'
 'ui/assets/arrow-right.svg'
 'ui/assets/chevron-left.svg'
 'ui/assets/chevron-right.svg'
 'ui/assets/columns.svg'
 'ui/assets/dots.svg'
 'ui/assets/folder-open.svg'
 'ui/assets/folder.svg'
 'ui/assets/inter-latin-ext-wght-normal.woff2'
 'ui/assets/inter-latin-wght-normal.woff2'
 'ui/assets/layout-sidebar-right.svg'
 'ui/assets/list.svg'
 'ui/assets/maximize.svg'
 'ui/assets/minimize.svg'
 'ui/assets/movie.svg'
 'ui/assets/player-pause.svg'
 'ui/assets/player-play.svg'
 'ui/assets/plus.svg'
 'ui/assets/scan.svg'
 'ui/assets/shield-check.svg'
 'ui/assets/x.svg'
 'ui/automation.js'
 'ui/backups.js'
 'ui/compare.js'
 'ui/desktop.js'
 'ui/i18n.js'
 'ui/index.html'
 'ui/library.js'
 'ui/presets.js'
 'ui/profiles.js'
 'ui/replacement.js'
 'ui/services.js'
 'ui/session.js'
 'ui/studio.css'
 'ui/studio.js'
 'ui/style.css'
 'ui/translations.js'
 'ui/watch.js'
 'ui/workflows.js'
)
function Get-PackageSource($entry) {
 if ($entry -eq 'portable.ini.example') { return (Join-Path $root 'packaging/portable.ini.example') }
 return (Join-Path $root $entry)
}
function New-VerifiedLocalArchive($name,$items){
 $path=Join-Path $root "releases/$name"
 $temp=Join-Path $root ("target/"+[guid]::NewGuid().ToString()+'.zip')
 $zip=[System.IO.Compression.ZipFile]::Open($temp,'Create')
 try {
  foreach($relative in $items){
   $from=Get-PackageSource $relative
   [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$from,$relative,[System.IO.Compression.CompressionLevel]::Fastest) | Out-Null
  }
 }finally{$zip.Dispose()}
 $zip=[System.IO.Compression.ZipFile]::OpenRead($temp)
 try{
  if($zip.Entries.Count -ne $items.Count){throw 'Entry count mismatch'}
  foreach($item in $items){
   $entry=$zip.GetEntry($item)
   $stream=$entry.Open()
   try{if((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash -LiteralPath (Get-PackageSource $item)).Hash){throw "Mismatch $item"}}finally{$stream.Dispose()}
  }
 }finally{$zip.Dispose()}
 if ([IO.Path]::GetDirectoryName([IO.Path]::GetFullPath($path)) -ne (Join-Path $root 'releases')){throw 'Unexpected output path'}
 [System.IO.File]::Move($temp,$path,$true)
 "$name $($items.Count) entries verified"
}
New-VerifiedLocalArchive $cli $commandLine
New-VerifiedLocalArchive $portable $application
New-VerifiedLocalArchive $source $project
$artifacts=@($portable,$setup,$source,$cli)
if ($MediaVersion) { $artifacts+=$examples }
if ($FilmVersion) { $artifacts+=$video }
$lines=foreach($name in $artifacts){(Get-FileHash -LiteralPath (Join-Path 'releases' $name)).Hash.ToLowerInvariant()+'  '+$name}
$lines | Set-Content -LiteralPath "releases/SHA256SUMS-$version.txt" -Encoding ascii
$lines
$folder=Join-Path $root ('target/simulated portable '+[guid]::NewGuid().ToString())
[System.IO.Compression.ZipFile]::ExtractToDirectory((Join-Path $root "releases/$portable"),$folder)
if(Test-Path (Join-Path $folder 'Essai')){throw 'Sample pack should be separate'}
if ($MediaVersion) {
 [System.IO.Compression.ZipFile]::ExtractToDirectory((Join-Path $root "releases/$examples"),$folder)
} else {
 # Generate synthetic inputs in isolation, never read the user's media.
 $scripts=New-Item -ItemType Directory -Path (Join-Path $folder 'packaging')
 Copy-Item -LiteralPath 'packaging/demo.mjs' -Destination $scripts.FullName
 node (Join-Path $scripts.FullName 'demo.mjs')
 if ($LASTEXITCODE){throw 'Demo generation failed'}
}
$binary=Join-Path $folder 'FrameTuck.exe'
& $binary --check | Out-Null
if($LASTEXITCODE){throw "Portable --check $LASTEXITCODE"}
"Portable check succeeded"
$tool=Join-Path $folder 'bin/frametuck.exe'
$backgroundArgs=if ($env:FRAMETUCK_BACKGROUND) { @('--gpu','cpu','--threads','2') } else { @() }
$est=& $tool estimate (Join-Path $folder 'Essai') --recursive --smart @backgroundArgs --json | ConvertFrom-Json
if($LASTEXITCODE -or $est.estimated -ne 3 -or $est.skipped -ne 1 -or $est.failed){throw 'Portable CLI demo failed'}
"Portable CLI demo passed"
$cliFolder=Join-Path $root ('target/cli-standalone-'+[guid]::NewGuid().ToString())
[System.IO.Compression.ZipFile]::ExtractToDirectory((Join-Path $root "releases/$cli"),$cliFolder)
& (Join-Path $cliFolder 'bin/frametuck.exe') check --json
if($LASTEXITCODE){throw "CLI ZIP check failed"}
$sourceFolder=Join-Path $root ('target/source-check-'+[guid]::NewGuid().ToString())
[System.IO.Compression.ZipFile]::ExtractToDirectory((Join-Path $root "releases/$source"),$sourceFolder)
cargo metadata --offline --locked --format-version 1 --no-deps --manifest-path (Join-Path $sourceFolder 'Cargo.toml') | ConvertFrom-Json | ForEach-Object {"Source metadata "+$_.packages[0].version}
if ($LASTEXITCODE){throw 'Source verification failed'}
} finally {
 Pop-Location
}
