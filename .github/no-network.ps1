# Tara makes no network calls. This fails the build if a networking crate gets into the
# Windows dependency graph, if a Cargo.toml turns on the windows crate's networking
# features, or if our own source uses a socket API.
$ErrorActionPreference = 'Stop'
$banned = 'reqwest', 'hyper', 'ureq', 'tokio', 'rustls', 'openssl', 'native-tls', 'socket2', 'mio',
          'curl', 'isahc', 'attohttpc', 'surf', 'async-std', 'smol', 'tungstenite'
$json = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
$packages = ($json | ConvertFrom-Json).packages.name
if ($packages -notcontains 'slint') { throw 'The package list looks wrong: slint is not in it' }
$hit = $packages | Where-Object { $banned -contains $_ } | Sort-Object -Unique
if ($hit) { throw "Networking crate(s) in the dependency graph: $($hit -join ', ')" }

$files = git ls-files '*.toml' '*.rs'
$net = $files | Where-Object { $_ -like '*Cargo.toml' } | ForEach-Object { Select-String -Path $_ -Pattern 'Networking|WinSock|WinInet|WinHttp' }
if ($net) { throw "Windows networking feature enabled: $($net -join '; ')" }
$sock = $files | Where-Object { $_ -like '*.rs' } | ForEach-Object { Select-String -Path $_ -Pattern 'TcpStream|TcpListener|UdpSocket|std::net\b' }
if ($sock) { throw "Networking API used in source: $($sock -join '; ')" }
Write-Host "ok: no networking crates, features or socket APIs ($($packages.Count) packages checked)"
