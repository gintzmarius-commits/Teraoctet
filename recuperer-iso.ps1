# Telecharge la derniere ISO construite par GitHub et la range sur le Bureau :
# la nouvelle va dans "Latest Version", la precedente part dans "Versions".
$ErrorActionPreference = 'Stop'
$gh     = 'C:\Program Files\GitHub CLI\gh.exe'
$repo   = 'gintzmarius-commits/Teraoctet'
$latest = 'C:\Users\gintz\Desktop\Teraoctet\Latest Version'
$old    = 'C:\Users\gintz\Desktop\Teraoctet\Versions'

$id, $num = & $gh run list -R $repo -w build-iso.yml -e push -s success -L 1 --json databaseId,number --jq '.[0].databaseId,.[0].number'
if (-not $id) { throw "Aucun build reussi pour l'instant." }

# Prefixe \\?\ : ce chemin peut depasser la limite Windows de 260 caracteres.
$desc = [IO.File]::ReadAllText("\\?\$PSScriptRoot\config\includes.chroot\etc\calamares\branding\teraoctet\branding.desc")
$version = [regex]::Match($desc, '(?m)^\s+shortVersion:\s+(\S+)').Groups[1].Value
if (-not $version) { throw "Version introuvable dans branding.desc." }
$name = "Teraoctet-$version-build$num.iso"
if (Test-Path (Join-Path $latest $name)) { "Deja a jour : $name"; return }

$tmp = Join-Path $env:TEMP "teraoctet-$id"
& $gh run download $id -R $repo -n teraoctet-iso -D $tmp
if ($LASTEXITCODE) { throw "Echec du telechargement." }

Get-ChildItem $latest -Filter *.iso | Move-Item -Destination $old
Move-Item (Join-Path $tmp 'teraoctet-amd64.hybrid.iso') (Join-Path $latest $name)
Remove-Item $tmp -Recurse -Force
"Nouvelle version : $name"
