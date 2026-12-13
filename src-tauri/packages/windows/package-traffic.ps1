# Run after a default-feature Windows release build with the production web assets.
[CmdletBinding()]
param(
    [switch]$Fixture,
    [string]$Compiler = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath "$PSScriptRoot\..\..\..").Path
$release = "$repo\target\release\clash-verge.exe"
$definition = "$PSScriptRoot\traffic-upgrade.iss"
$supported = [regex]::Matches([IO.File]::ReadAllText($definition), '#define R[12]SHA "([A-F0-9]{64})"') |
    ForEach-Object { $_.Groups[1].Value }
$releaseHash = (Get-FileHash -LiteralPath $release).Hash
if ($supported.Count -ne 2 -or $releaseHash -in $supported -or (Get-Item -LiteralPath $release).VersionInfo.FileVersion -notmatch '^2\.5\.10(\.0)?$') {
    throw 'Unexpected release executable.'
}
$fingerprint = Get-ChildItem "$repo\target\release\.fingerprint\clash-verge-*\lib-app_lib.json" |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
$features = (Get-Content -LiteralPath $fingerprint.FullName -Raw | ConvertFrom-Json).features | ConvertFrom-Json
if ('custom-protocol' -notin $features -or 'default' -notin $features -or $features.Count -ne 2) {
    throw "Unexpected Cargo features $features"
}
$out = "$repo\dist"
$options = @("/DTrafficSHA=$releaseHash")
if ($Fixture) {
    $out = "$repo\target\traffic-installer-fixture-r4"
    $options += "/DFixtureRoot=$out"
}
[void][IO.Directory]::CreateDirectory($out)
& $Compiler @options $definition
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed' }
$name = 'Clash-Verge-2.5.10-Traffic-R4-Upgrade-x64.exe'
$hash = (Get-FileHash -LiteralPath "$out\$name").Hash
[IO.File]::WriteAllText("$out\$name.sha256", "$hash  $name" + [Environment]::NewLine, [Text.Encoding]::ASCII)
