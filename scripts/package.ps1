# Run with PowerShell 7 after cargo build --release.
param([string]$Destination = (Join-Path $PSScriptRoot '..\out'))
$ErrorActionPreference = 'Stop'
$binary = Join-Path $PSScriptRoot '..\target\release\smooth.exe'
$Destination = (New-Item -ItemType Directory -Path $Destination -Force).FullName
$asset = Join-Path $Destination 'Smooth-U-Evo.exe'
$archive = Join-Path $Destination 'Smooth-U-Evo-x64.zip'
Copy-Item -LiteralPath $binary -Destination $asset -Force
$zip = [IO.Compression.ZipFile]::Open($archive, [IO.Compression.ZipArchiveMode]::Create)
try {
    $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $asset, 'Smooth-U-Evo/Smooth-U-Evo.exe', [IO.Compression.CompressionLevel]::Optimal)
} finally {
    $zip.Dispose()
}
Get-FileHash -LiteralPath $asset,$archive -Algorithm SHA256
