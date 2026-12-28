$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$tools = Join-Path $root 'target\setup-tools'
New-Item -ItemType Directory -Force -Path $tools | Out-Null

function Get-Tool($Url, $Name, $Hash) {
    $file = Join-Path $tools $Name
    if (!(Test-Path -LiteralPath $file)) {
        curl.exe --fail --show-error --silent --location --output "$file.part" $Url
        if ($LASTEXITCODE) { throw "Download failed: $Name" }
        Move-Item -Force "$file.part" $file
    }
    if ($Hash -and (Get-FileHash -Algorithm SHA256 $file).Hash -ne $Hash) {
        throw "Unexpected SHA256: $Name"
    }
}

function Assert-Signer($File, $Signer) {
    $signature = Get-AuthenticodeSignature -FilePath $File
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notlike "*$Signer*") {
        throw "Unexpected Authenticode signature: $File"
    }
}

Push-Location $root
try {
    $project = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read Cargo metadata' }
    $version = $project.packages[0].version
    cargo build --locked --release
    if ($LASTEXITCODE) { throw 'Release build failed' }

    Get-Tool 'https://registry.npmjs.org/innosetup-compiler/-/innosetup-compiler-6.3.1.tgz' 'innosetup-compiler-6.3.1.tgz' 'dddd8f1f4ee10c65f88b41cef5f9dd88454e5b23795126264b1b529e2305f0bc'
    tar.exe -xf "$tools\innosetup-compiler-6.3.1.tgz" -C $tools package/bin
    if ($LASTEXITCODE) { throw 'Cannot extract Inno Setup' }
    Assert-Signer "$tools\package\bin\ISCC.exe" 'Martijn Laan'
    Get-Tool 'https://raw.githubusercontent.com/jrsoftware/issrc/is-6_3_1/Files/Languages/Unofficial/ChineseSimplified.isl' 'ChineseSimplified.isl' '4040443dc615c140791951106404bd4ecbbf362db675658212d913ebe101f1f2'
    Get-Tool 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' 'MicrosoftEdgeWebview2Setup.exe' $null
    Assert-Signer "$tools\MicrosoftEdgeWebview2Setup.exe" 'CN=Microsoft Corporation,'
    & "$tools\package\bin\ISCC.exe" /Qp "/DAppVersion=$version" "/DTools=$tools" "$PSScriptRoot\agent-mux.iss"
    if ($LASTEXITCODE) { throw 'Installer build failed' }
    Get-Item "dist\Agent-Mux-$version-windows-x64-setup.exe" | Select-Object FullName, Length
} finally {
    Pop-Location
}
