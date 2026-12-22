# Windows developer setup. Do not enter personal account passwords or session tokens.
[CmdletBinding()]
param(
    [string] $Directory = (Split-Path -Parent $PSScriptRoot),
    [switch] $Replace
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Security
$destination = Join-Path (Resolve-Path -LiteralPath $Directory).Path 'Gameshelf.clients'
if ((Test-Path -LiteralPath $destination) -and !$Replace) {
    throw 'Existing store clients kept. Use -Replace only when changing both client values.'
}
function Read-StoreClientValue([string] $Prompt) {
    $value = Read-Host $Prompt -AsSecureString
    $pointer = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($value)
    try {
        $text = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($pointer).Trim()
        if (!$text) { throw 'Both client values are required.' }
        return $text
    } finally {
        [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($pointer)
        $value.Dispose()
    }
}
$clients = @{
    epic = Read-StoreClientValue 'Epic application Basic header including the Basic prefix'
    gog = Read-StoreClientValue 'GOG application client secret'
}
if ($clients.epic -notmatch '^Basic [A-Za-z0-9+/]+=*$') { throw 'Invalid Epic header.' }
$bytes = [Text.Encoding]::UTF8.GetBytes(($clients | ConvertTo-Json -Compress))
$scope = [Security.Cryptography.DataProtectionScope]::CurrentUser
$protected = [Security.Cryptography.ProtectedData]::Protect($bytes, $null, $scope)
$check = [Security.Cryptography.ProtectedData]::Unprotect($protected, $null, $scope)
if ([Convert]::ToBase64String($check) -ne [Convert]::ToBase64String($bytes)) { throw 'DPAPI validation failed.' }
[Array]::Clear($bytes, 0, $bytes.Length)
[Array]::Clear($check, 0, $check.Length)
$clients.Clear()
$content = 'gs-dpapi-v1:' + ([BitConverter]::ToString($protected) -replace '-', '').ToLowerInvariant()
$staging = $destination + '.tmp.' + [Guid]::NewGuid().ToString('N')
[IO.File]::WriteAllText($staging, $content, [Text.Encoding]::ASCII)
if ($Replace -and (Test-Path -LiteralPath $destination)) {
    $backup = $staging + '.previous'
    [IO.File]::Replace($staging, $destination, $backup)
    Remove-Item -LiteralPath $backup
} else {
    [IO.File]::Move($staging, $destination)
}
Write-Output 'Store clients protected for the current Windows user.'
