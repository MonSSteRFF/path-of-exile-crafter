$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
function Run-Cargo {
    & cargo @args
    if ($LASTEXITCODE) { throw "cargo $args failed" }
}
$meta = Run-Cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$pkg = $meta.packages | Where-Object name -eq 'poe_crafter'
if (!$pkg.version) { throw 'Missing package version' }
$name = "PoE-Crafter-$($pkg.version)"
$desktop = [Environment]::GetFolderPath('Desktop')
$folder = Join-Path $desktop $name
$zip = "$folder.zip"
$target = Join-Path $meta.target_directory 'ui-redesign'
Run-Cargo fmt --check
Run-Cargo clippy --locked --all-targets '--' -D warnings
Run-Cargo test --locked '--' --include-ignored --test-threads=1
Run-Cargo build --locked --release --target-dir $target

# Only package explicitly listed files, even when the desktop copy has been used.
$stage = Join-Path $meta.target_directory ('package-' + [guid]::NewGuid())
[IO.Directory]::CreateDirectory($stage) | Out-Null
$files = @('poe_crafter.exe','README.md')
Copy-Item -LiteralPath "$target/release/poe_crafter.exe" -Destination $stage
$readme = [IO.File]::ReadAllText((Resolve-Path README.md).Path)
$url = 'https://github.com/MonSSteRFF/path-of-exile-crafter/blob/release/'
$readme = $readme.Replace('(docs/',"(${url}docs/").Replace('(CONTRIBUTING.md)',"(${url}CONTRIBUTING.md)")
[IO.File]::WriteAllText("$stage/README.md",$readme,[Text.UTF8Encoding]::new($false))
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::Open("$stage/package.zip",'Create')
try {
    foreach ($file in $files) {
        [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,"$stage/$file","$name/$file") | Out-Null
    }
    $archive.CreateEntry("$name/saves/") | Out-Null
} finally { $archive.Dispose() }
$archive = [IO.Compression.ZipFile]::OpenRead("$stage/package.zip")
try {
    if ($archive.Entries.Count -ne 3 -or !$archive.GetEntry("$name/saves/")) { throw 'Unexpected ZIP layout' }
    foreach ($file in $files) {
        $stream = $archive.GetEntry("$name/$file").Open()
        try {
            if ((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash "$stage/$file").Hash) {
                throw "ZIP verification failed for $file"
            }
        } finally { $stream.Dispose() }
    }
} finally { $archive.Dispose() }
[IO.Directory]::CreateDirectory("$folder/saves") | Out-Null
foreach ($file in $files) {
    Copy-Item -LiteralPath "$stage/$file" -Destination "$folder/$file" -Force
}
Copy-Item -LiteralPath "$stage/package.zip" -Destination $zip -Force
if ((Get-FileHash $zip).Hash -ne (Get-FileHash "$stage/package.zip").Hash) { throw 'Desktop ZIP mismatch' }
foreach ($file in ($files + 'package.zip')) { [IO.File]::Delete("$stage/$file") }
[IO.Directory]::Delete($stage)
Write-Host "Ready:`n$folder`n$zip"
