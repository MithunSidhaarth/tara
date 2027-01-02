# Gets Inno Setup 6.7.3 from its makers, checks it is the file we expect, and returns the path
# of its compiler. Used by build.yml and release.yml, so both build the installer the same way.
# Not from Chocolatey: it has no 6.7.3, and its error was easy to miss.
# To update: change the version and the hash together (the hash is on the GitHub release page).
$ErrorActionPreference = 'Stop'
$version = '6.7.3'
$sha256 = '9c73c3bae7ed48d44112a0f48e66742c00090bdb5bef71d9d3c056c66e97b732'

if ($env:GITHUB_ACTIONS -ne 'true' -or -not $env:RUNNER_TEMP) { throw 'This installs Inno Setup, so it only runs on GitHub Actions' }
$setup = "$env:RUNNER_TEMP\innosetup-$version.exe"
$dir = "$env:RUNNER_TEMP\innosetup-$version"
$tag = 'is-' + $version.Replace('.', '_')
Invoke-WebRequest "https://github.com/jrsoftware/issrc/releases/download/$tag/innosetup-$version.exe" -OutFile $setup
$got = (Get-FileHash $setup -Algorithm SHA256).Hash
if ($got -ne $sha256) { throw "Inno Setup $version has the wrong hash: $got" }
$p = Start-Process $setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/DIR=`"$dir`"" -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "Inno Setup's own setup exited with $($p.ExitCode)" }
if (-not (Test-Path "$dir\ISCC.exe")) { throw "No ISCC.exe in $dir" }
Write-Host "Inno Setup $version, hash checked"
"$dir\ISCC.exe"
