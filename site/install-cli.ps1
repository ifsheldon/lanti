# Installs Lanti on Windows: the desktop app and its CLI, lanti, with the release's per-user
# installer (no administrator), from its GitHub releases.
#
#   irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
#   & ([scriptblock]::Create((irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1))) -Uninstall
#
# install-cli.ps1, which the website serves (scripts/site-docs.py), is this script too, with $cliOnly
# set (render-install.sh): it installs lanti.exe alone, without the app, in READER_INSTALL (default
# %LOCALAPPDATA%\Programs\Lanti CLI), and puts that folder on the user's PATH.
#
# READER_VERSION, READER_RELEASE_URL and READER_ALLOW_UNVERIFIED as install.sh takes them
# (environment variables, since `irm | iex` passes no arguments).
#
# Every download must match the release's SHA256SUMS, and SHA256SUMS must carry the ed25519 signature
# (SHA256SUMS.sshsig) of the release key this script holds, checked with ssh-keygen -Y
# verify from OpenSSH 8.1 or later, which Windows 10 1809 and later and Windows 11 include. Without
# it nothing is installed unless READER_ALLOW_UNVERIFIED=1 or -AllowUnverified says to go on with
# the checksums alone.
param([switch]$Uninstall, [switch]$AllowUnverified)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$name = 'Lanti'
$id = 'reifying.lanti'
$cli = 'lanti'
$repo = 'ifsheldon/lanti'
$sshKey = 'AAAAC3NzaC1lZDI1NTE5AAAAIIYW74whshGiQvxw2euvOtMM9Ygzut2c1XmtJrIpayJc'
$cliOnly = '1' -ne ''
# The setup's Apps & features entry (apps/setup/src/register.rs).
$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$id"

function Fail([string]$message) {
  Write-Host "$cli`: $message" -ForegroundColor Red
  throw "$cli`: $message"
}

function Flag([string]$var) { (Get-Item "env:$var" -ErrorAction SilentlyContinue).Value -in @('1', 'true', 'yes') }

$cliDir = if ($env:READER_INSTALL) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($env:READER_INSTALL).TrimEnd('\') } else { Join-Path $env:LOCALAPPDATA "Programs\$name CLI" }

# Whether <file> is this app's CLI, as install.sh asks: a program, not a link to one, that holds the
# app's id. It isn't asked for its version: that would run whatever has the name.
function Ours([string]$file) {
  if ((Get-Item -Force -LiteralPath $file).Attributes -band ([IO.FileAttributes]::Directory -bor [IO.FileAttributes]::ReparsePoint)) { return $false }
  # One character a byte, whatever it is.
  $text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($file))
  $text.StartsWith('MZ', [StringComparison]::Ordinal) -and $text.Contains($id)
}

# What the program just installed says it is; it must run.
function Installed([string]$exe) {
  $version = try { & $exe --version } catch { $null }
  if (-not $version -or $LASTEXITCODE -ne 0) { Fail "$exe is installed, but doesn't run on this computer" }
  $version
}

# The user's PATH with $cliDir added or removed, its %VARIABLES% kept as they are written; the
# setup's `edit_path` does the same (apps/setup/src/register.rs).
function Edit-UserPath([bool]$add) {
  $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
  try {
    $current = [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    $parts = @($current -split ';' | Where-Object { $_ -and $_.TrimEnd('\') -ne $cliDir })
    if ($add) { $parts += $cliDir }
    $next = $parts -join ';'
    if ($next -eq $current) { return }
    $key.SetValue('Path', $next, [Microsoft.Win32.RegistryValueKind]::ExpandString)
  } finally { $key.Close() }
  # Setting any variable this way (this one is only removed) tells the open programs, so a new
  # terminal has the new PATH without signing out.
  [Environment]::SetEnvironmentVariable("$cli-install", [NullString]::Value, 'User')
}

if ($Uninstall -and $cliOnly) {
  if (-not (Test-Path -LiteralPath "$cliDir\$cli.exe")) { Write-Host "$cliDir\$cli.exe isn't there."; return }
  if (-not (Ours "$cliDir\$cli.exe")) { Write-Warning "Left $cliDir\$cli.exe alone: it isn't $name's."; return }
  try { Remove-Item -Force -LiteralPath "$cliDir\$cli.exe" } catch { Fail "can't remove $cliDir\$cli.exe; if it is running, stop it and try again" }
  # A folder with anything else in it is the person's, and so is its place on the PATH.
  if (-not (Get-ChildItem -Force -LiteralPath $cliDir)) {
    Remove-Item -LiteralPath $cliDir
    Edit-UserPath $false
  }
  Write-Host "Removed $cliDir\$cli.exe"
  return
}

if ($Uninstall) {
  $entry = Get-ItemProperty $uninstallKey -ErrorAction SilentlyContinue
  if (-not $entry) { Write-Host "$name isn't installed."; return }
  $p = Start-Process -FilePath cmd.exe -ArgumentList '/d', '/s', '/c', "`"$($entry.QuietUninstallString)`"" -Wait -PassThru -WindowStyle Hidden
  if ($p.ExitCode -ne 0) { Fail "the uninstaller stopped (exit $($p.ExitCode))" }
  Write-Host "Removed $name. Settings and the saved session stay where $name keeps them."
  return
}

if ($cliOnly) {
  $app = Get-ItemProperty $uninstallKey -ErrorAction SilentlyContinue
  if ($app -and (Test-Path -LiteralPath "$($app.InstallLocation.TrimEnd('\'))\bin\$cli.exe")) {
    Write-Host "$cli is there already: $name, the app, brought it and updates it."
    return
  }
  if ((Test-Path -LiteralPath "$cliDir\$cli.exe") -and -not (Ours "$cliDir\$cli.exe")) {
    Fail "$cliDir\$cli.exe isn't $name's, and nothing is installed. Move it away, or set READER_INSTALL to another folder"
  }
}

# Windows PowerShell 5.1 speaks TLS 1.0 unless told.
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$machine = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
$arch = switch ($machine) { 'AMD64' { 'x64' } 'ARM64' { 'arm64' } default { Fail "unsupported architecture $machine" } }

# Every file comes from $base/<name>.
$releases = "https://github.com/$repo/releases"
$base = if ($env:READER_RELEASE_URL) { $env:READER_RELEASE_URL.TrimEnd('/') }
elseif ($env:READER_VERSION) { "$releases/download/v$($env:READER_VERSION.TrimStart('v'))" }
else { "$releases/latest/download" }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("$cli-install-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $tmp | Out-Null
# cmd (below) can't start in a UNC folder; its own temporary one it can.
Push-Location $tmp
try {
  # Get <file> into $tmp (file:// URLs copied as they are).
  function Get-ReleaseFile([string]$file) {
    $to = Join-Path $tmp $file
    if ($base -match '^file://') {
      Copy-Item -LiteralPath ([Uri]"$base/$file").LocalPath -Destination $to
    } else {
      Invoke-WebRequest -UseBasicParsing -Uri "$base/$file" -OutFile $to
    }
    $to
  }
  try { $sums = Get-ReleaseFile 'SHA256SUMS' } catch { Fail "no SHA256SUMS at $base" }

  $unverified = $null
  $keygen = (Get-Command ssh-keygen.exe -ErrorAction SilentlyContinue).Source
  if (-not $keygen -and (Test-Path "$env:SystemRoot\System32\OpenSSH\ssh-keygen.exe")) { $keygen = "$env:SystemRoot\System32\OpenSSH\ssh-keygen.exe" }
  # OpenSSH before 8.1 has no -Y, and says so; any other failure is the signature's. What it says goes
  # through a file: over SSH, Windows' ssh-keygen never ends when its output is a pipe.
  $hasY = $false
  if ($keygen) {
    $said = Join-Path $tmp 'ssh-keygen.txt'
    & cmd.exe /d /c "`"$keygen`" -Y verify <NUL >`"$said`" 2>&1"
    $hasY = -not ((Get-Content $said) -match 'illegal option|unknown option|unsupported operation')
  }
  if ($hasY) {
    try { $sig = Get-ReleaseFile 'SHA256SUMS.sshsig' } catch { Fail "the release at $base has no signature ssh-keygen reads (no SHA256SUMS.sshsig)" }
    $signers = Join-Path $tmp 'signers'
    [IO.File]::WriteAllText($signers, "release namespaces=`"$id`" ssh-ed25519 $sshKey`n", [Text.Encoding]::ASCII)
    # The checksums go in byte for byte: cmd's redirection, not PowerShell's pipe, which re-encodes.
    & cmd.exe /d /c "`"$keygen`" -Y verify -f `"$signers`" -I release -n $id -s `"$sig`" < `"$sums`" >NUL 2>&1"
    if ($LASTEXITCODE -ne 0) { Fail "SHA256SUMS does not carry the release key's signature; refusing to install" }
    Write-Host "Verified the release's signature (ssh-keygen)."
  } else {
    $unverified = if ($keygen) { "this ssh-keygen has no -Y verify (OpenSSH before 8.1)" } else { 'no ssh-keygen (Settings > Apps > Optional features > OpenSSH Client)' }
    if (-not ($AllowUnverified -or (Flag 'READER_ALLOW_UNVERIFIED'))) {
      Fail "can't check the release's signature: that needs ssh-keygen from OpenSSH 8.1 or later, and this system has $unverified. Install it, or run again with READER_ALLOW_UNVERIFIED=1 (or -AllowUnverified) to install on the checksums alone"
    }
    Write-Warning "the release's signature was NOT verified ($unverified); the downloads are checked against SHA256SUMS only, as you asked."
  }

  # The installer (or the CLI alone) for this machine, from SHA256SUMS. A version starts with a digit.
  $prefix = if ($cliOnly) { "$cli-cli-" } else { "$cli-setup-" }
  $line = Get-Content $sums | Where-Object { $_ -match "^([0-9a-f]{64})\s+\*?($([regex]::Escape($prefix))([0-9].*)-windows-$arch\.exe)$" } | Select-Object -First 1
  if (-not $line) { Fail "the release at $base has no $prefix*-windows-$arch.exe" }
  $null = $line -match "^([0-9a-f]{64})\s+\*?(\S+)$"
  $expected = $Matches[1]; $setupName = $Matches[2]
  $version = $setupName -replace "^$([regex]::Escape($prefix))", '' -replace "-windows-$arch\.exe$", ''
  # This release's own address from here on: a newer one may come out meanwhile.
  if ($base -eq "$releases/latest/download") { $base = "$releases/download/v$version" }
  Write-Host "Downloading $(if ($cliOnly) { $cli } else { $name }) $version for windows-$arch..."
  try { $setup = Get-ReleaseFile $setupName } catch { Fail "could not download $setupName from $base" }
  $actual = (Get-FileHash -Algorithm SHA256 $setup).Hash.ToLowerInvariant()
  if ($actual -ne $expected) { Fail "checksum mismatch for $setupName (expected $expected, got $actual)" }

  if ($cliOnly) {
    New-Item -ItemType Directory -Force $cliDir | Out-Null
    # Renamed into place whole: a copy cut short is never what's installed.
    Copy-Item -Force -LiteralPath $setup -Destination "$cliDir\$cli.exe.partial"
    try { Move-Item -Force -LiteralPath "$cliDir\$cli.exe.partial" -Destination "$cliDir\$cli.exe" } catch {
      Remove-Item -Force -LiteralPath "$cliDir\$cli.exe.partial" -ErrorAction SilentlyContinue
      Fail "can't replace $cliDir\$cli.exe; if it is running, stop it and try again"
    }
  } else {
    $p = Start-Process -FilePath $setup -ArgumentList '--silent' -Wait -PassThru
    if ($p.ExitCode -ne 0) { Fail "the installer stopped (exit $($p.ExitCode))" }
  }
} finally {
  Pop-Location
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

if ($cliOnly) {
  Edit-UserPath $true
  # This window's own PATH, so that the command runs here too.
  if (($env:Path -split ';') -notcontains $cliDir) { $env:Path = "$env:Path;$cliDir" }
  Write-Host "Installed $(Installed "$cliDir\$cli.exe") to $cliDir"
  if ($unverified) { Write-Host "Signature NOT verified ($unverified)." }
  Write-Host "Run $cli here or in a new terminal. To update it later, run $cli update"
  return
}

$entry = Get-ItemProperty $uninstallKey -ErrorAction SilentlyContinue
$dir = if ($entry) { $entry.InstallLocation.TrimEnd('\') } else { Join-Path $env:LOCALAPPDATA "Programs\$name" }
Write-Host "Installed $(Installed "$dir\bin\$cli.exe") to $dir"
if ($unverified) { Write-Host "Signature NOT verified ($unverified)." }
Write-Host "Open $name from the Start menu; $cli is on your PATH in new terminals."
