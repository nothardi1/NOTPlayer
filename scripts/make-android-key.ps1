# Makes the key that signs NOTPlayer for Android, and helps put it into GitHub.
# Uses the openssl that comes with Git for Windows. Nothing is sent anywhere:
# you paste the two values into GitHub yourself.
$ErrorActionPreference = 'Stop'
$openssl = @("$env:ProgramFiles\Git\usr\bin\openssl.exe", "$env:LOCALAPPDATA\Programs\Git\usr\bin\openssl.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $openssl) { throw 'Git for Windows is needed. Install it with: winget install Git.Git' }

$folder = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'NOTPlayer key'
$key = Join-Path $folder 'notplayer.p12'
$note = Join-Path $folder 'password.txt'
if (Test-Path $key) {
    Write-Host "A key already exists in $folder. Using it." -ForegroundColor Yellow
    $password = (Get-Content $note -Raw).Trim()
} else {
    New-Item -ItemType Directory -Force $folder | Out-Null
    $bytes = New-Object byte[] 24
    $random = [Security.Cryptography.RandomNumberGenerator]::Create()
    $random.GetBytes($bytes)
    $password = [Convert]::ToBase64String($bytes) -replace '[^A-Za-z0-9]', ''
    $pem = Join-Path $folder 'temp-key.pem'
    $crt = Join-Path $folder 'temp-cert.pem'
    try {
        # openssl reports progress as if it were an error, so only its result counts.
        $ErrorActionPreference = 'Continue'
        & $openssl req -x509 -newkey rsa:3072 -sha256 -nodes -days 10950 -subj '/CN=NOTPlayer' -keyout $pem -out $crt 2>$null
        & $openssl pkcs12 -export -inkey $pem -in $crt -name notplayer -out $key -passout "pass:$password" 2>$null
        $made = $LASTEXITCODE -eq 0
        $ErrorActionPreference = 'Stop'
    } finally {
        Remove-Item $pem, $crt -Force -ErrorAction SilentlyContinue
    }
    if (-not $made) { throw 'The key could not be made.' }
    Set-Content $note $password -Encoding ascii
}

$page = 'https://github.com/nothardi1/NOTPlayer/settings/secrets/actions/new'
Write-Host "`nThe key is in: $folder" -ForegroundColor Green
Write-Host 'Keep a copy of that folder somewhere safe, and never share it.'

Set-Clipboard ([Convert]::ToBase64String([IO.File]::ReadAllBytes($key)))
Start-Process $page
Write-Host "`n1. In the browser, type this name:  ANDROID_KEYSTORE"
Write-Host '   Click in the Secret box, press Ctrl+V, then "Add secret".'
Read-Host '   Press Enter here when done'

Set-Clipboard $password
Start-Process $page
Write-Host "`n2. Do it again with this name:  ANDROID_KEYSTORE_PASSWORD"
Write-Host '   Press Ctrl+V in the Secret box, then "Add secret".'
Read-Host '   Press Enter here when done'

Set-Clipboard ' '
Write-Host "`nDone. The next version will be signed with your key." -ForegroundColor Green
