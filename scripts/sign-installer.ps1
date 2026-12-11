# Signs the Clipbord installer and the application executable.
#
# Two modes:
#   * Real certificate  - set CLIPBORD_PFX (path to a .pfx) and
#                         CLIPBORD_PFX_PASSWORD, and the artefacts are signed with
#                         a trusted, SmartScreen-recognised signature.
#   * Self-signed       - run with -SelfSigned to generate/use a development
#                         certificate. The signature is genuine and tamper-evident,
#                         but SmartScreen still warns because the issuer is not a
#                         trusted CA. Use this for testing only.
#
# Usage:
#   .\scripts\sign-installer.ps1 -SelfSigned
#   $env:CLIPBORD_PFX='C:\certs\clipbord.pfx'; $env:CLIPBORD_PFX_PASSWORD='...'
#   .\scripts\sign-installer.ps1

[CmdletBinding()]
param(
  [switch]$SelfSigned,
  [string]$PfxPath = $env:CLIPBORD_PFX,
  [string]$PfxPassword = $env:CLIPBORD_PFX_PASSWORD,
  [string]$TimestampUrl = 'http://timestamp.digicert.com'
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$bundle = Join-Path $repo 'src-tauri\target\release\bundle\nsis'
$appExe = Join-Path $repo 'src-tauri\target\release\clipbord.exe'

function Find-SignTool {
  $onPath = Get-Command signtool.exe -ErrorAction SilentlyContinue
  if ($onPath) { return $onPath.Source }

  $kits = 'C:\Program Files (x86)\Windows Kits\10\bin'
  if (Test-Path $kits) {
    $candidate = Get-ChildItem $kits -Directory |
      Sort-Object Name -Descending |
      ForEach-Object { Join-Path $_.FullName 'x64\signtool.exe' } |
      Where-Object { Test-Path $_ } |
      Select-Object -First 1
    if ($candidate) { return $candidate }
  }
  throw 'signtool.exe was not found. Install the Windows SDK signing tools.'
}

function Get-SelfSignedCert {
  $subject = 'CN=Saptarshi Ghosh, O=Clipbord Development, C=IN'
  $existing = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert -ErrorAction SilentlyContinue |
    Where-Object { $_.Subject -eq $subject -and $_.NotAfter -gt (Get-Date).AddDays(30) } |
    Select-Object -First 1
  if ($existing) {
    Write-Host "Reusing development certificate $($existing.Thumbprint)"
    return $existing
  }

  Write-Host 'Creating a self-signed development code-signing certificate...'
  return New-SelfSignedCertificate `
    -Type CodeSigningCert `
    -Subject $subject `
    -CertStoreLocation Cert:\CurrentUser\My `
    -KeyUsage DigitalSignature `
    -KeyAlgorithm RSA `
    -KeyLength 4096 `
    -HashAlgorithm SHA256 `
    -NotAfter (Get-Date).AddYears(3) `
    -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
}

$signTool = Find-SignTool
Write-Host "Using signtool: $signTool"

$targets = @()
if (Test-Path $appExe) { $targets += $appExe }
$targets += Get-ChildItem $bundle -Filter '*.exe' -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName }

if ($targets.Count -eq 0) {
  throw "Nothing to sign. Build the installer first: npm run tauri build -- --bundles nsis"
}

foreach ($target in $targets) {
  Write-Host "`nSigning $(Split-Path -Leaf $target)"

  if ($SelfSigned) {
    $cert = Get-SelfSignedCert
    & $signTool sign /sha1 $cert.Thumbprint /fd SHA256 /td SHA256 /tr $TimestampUrl $target
  }
  elseif ($PfxPath) {
    if (-not (Test-Path $PfxPath)) { throw "Certificate not found: $PfxPath" }
    & $signTool sign /f $PfxPath /p $PfxPassword /fd SHA256 /td SHA256 /tr $TimestampUrl $target
  }
  else {
    throw 'No certificate supplied. Pass -SelfSigned, or set CLIPBORD_PFX and CLIPBORD_PFX_PASSWORD.'
  }

  if ($LASTEXITCODE -ne 0) { throw "signtool failed for $target with exit code $LASTEXITCODE" }
}

Write-Host "`nVerifying signatures:"
foreach ($target in $targets) {
  $sig = Get-AuthenticodeSignature $target
  $name = Split-Path -Leaf $target
  Write-Host ("  {0,-40} {1}" -f $name, $sig.Status)
  if ($sig.SignerCertificate) {
    Write-Host ("  {0,-40} signed by {1}" -f '', $sig.SignerCertificate.Subject)
  }
}

if ($SelfSigned) {
  Write-Host @"

NOTE: this is a SELF-SIGNED development signature. It proves the file has not been
modified since signing, but Windows does not trust the issuer, so SmartScreen will
still show a warning on other machines. To remove that warning, sign with a
certificate issued by a trusted CA and re-run this script without -SelfSigned.
"@
}
