# PowerShell 7. Run from a complete checkout with the media pack and local builds.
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
$commandLine=@('bin/frametuck.exe','portable.ini.example','CLI.md','THIRD-PARTY-NOTICES.txt','LICENSE','examples/profiles/archive-96.json','examples/profiles/vmaf-92.json','docs/linux-intel.md','docs/nas.md','docs/vmaf-cuda.md','CLI.fr.md','docs/nas.fr.md','docs/linux-intel.fr.md')
if(Test-Path 'bin/frametuck-vmaf-cuda.exe'){$commandLine+=@('bin/frametuck-vmaf-cuda.exe','bin/VMAF-NOTICES.txt')}
$application=$commandLine+@('FrameTuck.exe','START-HERE.md','START-HERE.fr.md')
$demos=@('Essayer le studio.cmd','Exemple/Dolomites/01 - Lac_Braies.mov','Exemple/Dolomites/02 - Lacets_du_col.mp4',
 'Exemple/Dolomites/03 - Forêt.mkv','Exemple/Dolomites/04 - Refuge.mov','Tester FrameTuck.cmd','Essai/01 - Mouvement.mp4',
 'Essai/Portrait/02 - Couleurs.mkv','Essai/03 - Mire compacte.mp4','Essai/04 - Pistes.mkv')
$project=@(
 '.dockerignore'
 '.github/ISSUE_TEMPLATE/bug_report.md'
 '.github/ISSUE_TEMPLATE/feature_request.md'
 '.github/pull_request_template.md'
 '.github/workflows/desktop.yml'
 '.github/workflows/container.yml'
 '.gitignore'
 'CHANGELOG.md'
 'CLI.md'
 'CONTRIBUTING.md'
 'Cargo.lock'
 'Cargo.toml'
 'Dockerfile'
 'Dockerfile.intel'
 'LICENSE'
 'portable.ini.example'
 'README.en.md'
 'README.fr.md'
 'CLI.fr.md'
 'START-HERE.fr.md'
 'VALIDATION.fr.md'
 'CHANGELOG.fr.md'
 'ROADMAP.fr.md'
 'docs/linux-intel.fr.md'
 'docs/nas.fr.md'
 'README.md'
 'ROADMAP.md'
 'START-HERE.md'
 'THIRD-PARTY-NOTICES.txt'
 'Tester FrameTuck.cmd'
 'VALIDATION.md'
 'build.rs'
 'cli/Cargo.toml'
 'cli/src/args.rs'
 'cli/src/main.rs'
 'design-qa.md'
 'docs/advisor.png'
 'docs/backups.png'
 'docs/compare.png'
 'docs/frametuck-1.8.jpg'
 'docs/linux-intel.md'
 'docs/nas.md'
 'docs/parcours/01-clip.png'
 'docs/parcours/02-settings.png'
 'docs/parcours/03-output.png'
 'docs/parcours/04-return.png'
 'docs/parcours/11-clip.png'
 'docs/parcours/12-compare.png'
 'docs/parcours/12-settings.png'
 'docs/parcours/13-list.png'
 'docs/parcours/14-return.png'
 'docs/parcours/15-batch.png'
 'docs/parcours/back16.png'
 'docs/parcours/both16.png'
 'docs/start.png'
 'docs/vision/before.png'
 'docs/vision/library.png'
 'docs/vision/reference.png'
 'docs/vision/settings.png'
 'docs/vision/side.png'
 'docs/vision/studio-920.png'
 'docs/vision/studio-light.png'
 'docs/vision/studio.png'
 'docs/vision/zoom.png'
 'examples/profiles/archive-96.json'
 'examples/profiles/vmaf-92.json'
 'icons/128x128.png'
 'icons/128x128@2x.png'
 'icons/32x32.png'
 'icons/icon.icns'
 'icons/icon.ico'
 'icons/icon.png'
 'icons/mark.svg'
 'package-lock.json'
 'package.json'
 'packaging/build.mjs'
 'packaging/check-installer.mjs'
 'packaging/demo.mjs'
 'packaging/film/README.md'
 'packaging/film/capture.mjs'
 'packaging/film/index.html'
 'packaging/film/score.mjs'
 'packaging/notices.mjs'
 'packaging/package-windows.ps1'
 'packaging/verify.ps1'
 'src/batch.rs'
 'src/lib.rs'
 'src/main.rs'
 'src/queue.rs'
 'ui/automation.js'
 'src/media.rs'
 'src/media/audit.rs'
 'src/media/benchmark.rs'
 'src/media/formats.rs'
 'src/media/index.rs'
 'src/media/optimize.rs'
 'src/media/predict.rs'
 'src/media/analysis.rs'
 'src/media/routing.rs'
 'src/media/stages.rs'
 'packaging/vmaf-cuda.c'
 'docs/vmaf-cuda.md'
 'src/media/picture.rs'
 'src/media/playback.rs'
 'src/media/replacement.rs'
 'src/media/tracks.rs'
 'src/media/transform.rs'
 'src/media/vmaf.rs'
 'src/profiles.rs'
 'src/services.rs'
 'src/smoke.rs'
 'src/source.rs'
 'src/system.rs'
 'src/tests.rs'
 'src/watch.rs'
 'src/windows_bin.rs'
 'tauri.conf.json'
 'test-cli.mjs'
 'test-scan.mjs'
 'test-formats.mjs'
 'test-ui.mjs'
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
function New-VerifiedLocalArchive($name,$items){
 $path=Join-Path $root "releases/$name"
 $temp=Join-Path $root ("target/"+[guid]::NewGuid().ToString()+'.zip')
 $zip=[System.IO.Compression.ZipFile]::Open($temp,'Create')
 try {
  foreach($relative in $items){
   $from=Join-Path $root $relative
   [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$from,$relative,[System.IO.Compression.CompressionLevel]::Fastest) | Out-Null
  }
 }finally{$zip.Dispose()}
 $zip=[System.IO.Compression.ZipFile]::OpenRead($temp)
 try{
  if($zip.Entries.Count -ne $items.Count){throw 'Entry count mismatch'}
  foreach($item in $items){
   $entry=$zip.GetEntry($item)
   $stream=$entry.Open()
   try{if((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash -LiteralPath (Join-Path $root $item)).Hash){throw "Mismatch $item"}}finally{$stream.Dispose()}
  }
 }finally{$zip.Dispose()}
 if ([IO.Path]::GetDirectoryName([IO.Path]::GetFullPath($path)) -ne (Join-Path $root 'releases')){throw 'Unexpected output path'}
 [System.IO.File]::Move($temp,$path,$true)
 "$name $($items.Count) entries verified"
}
New-VerifiedLocalArchive $cli $commandLine
New-VerifiedLocalArchive $portable $application
# Public source packages exclude design references, recordings and film production files.
$project=$project | Where-Object {$_ -notmatch '^(docs/.+\.(png|jpg)|packaging/film/.+|design-qa\.md)$'}
New-VerifiedLocalArchive $source $project
if (!$MediaVersion){New-VerifiedLocalArchive $examples $demos}
$lines=foreach($name in @($portable,$setup,$source,$cli,$examples,$video)){(Get-FileHash -LiteralPath (Join-Path 'releases' $name)).Hash.ToLowerInvariant()+'  '+$name}
$lines | Set-Content -LiteralPath "releases/SHA256SUMS-$version.txt" -Encoding ascii
$lines
$folder=Join-Path $root ('target/simulated portable '+[guid]::NewGuid().ToString())
[System.IO.Compression.ZipFile]::ExtractToDirectory((Join-Path $root "releases/$portable"),$folder)
if(Test-Path (Join-Path $folder 'Essai')){throw 'Sample pack should be separate'}
[System.IO.Compression.ZipFile]::ExtractToDirectory((Join-Path $root "releases/$examples"),$folder)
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
