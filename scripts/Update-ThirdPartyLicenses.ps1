$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path $PSScriptRoot -Parent
$manifestPath = Join-Path $repoRoot 'Cargo.toml'
$outputPath = Join-Path $repoRoot 'THIRD-PARTY-LICENSES.txt'
$target = 'x86_64-pc-windows-msvc'

$metadata = cargo +1.96.0 metadata --locked --format-version 1 --filter-platform $target | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
$treeOutput = @(cargo +1.96.0 tree --locked --target $target --edges normal,build --prefix none --format '{p}')
if ($LASTEXITCODE -ne 0) { throw 'cargo tree failed' }

$cliRevision = (Select-String -Path $manifestPath -Pattern '^creamchain_cli\s*=.*rev\s*=\s*"([0-9a-f]{40})"' | Select-Object -First 1).Matches.Groups[1].Value
if (-not $cliRevision) { throw 'Pinned CReamChainCLI revision was not found in Cargo.toml' }

$packageKeys = [Collections.Generic.HashSet[string]]::new()
foreach ($line in $treeOutput) {
    if ($line -match '^([A-Za-z0-9_-]+) v([^\s]+)') {
        [void]$packageKeys.Add("$($Matches[1])@$($Matches[2])")
    }
}
$packageMap = @{}
foreach ($package in $metadata.packages) {
    $key = "$($package.name)@$($package.version)"
    if ($package.name -ne 'creamchain-wallet' -and $packageKeys.Contains($key)) {
        $packageMap[$key] = $package
    }
}
$sortedPackageKeys = [string[]]@($packageMap.Keys)
[Array]::Sort($sortedPackageKeys, [StringComparer]::Ordinal)
$packages = @($sortedPackageKeys | ForEach-Object { $packageMap[$_] })

$cliPackage = @($packages | Where-Object { $_.name -eq 'creamchain_cli' -and $_.version -eq '0.1.2' }) | Select-Object -First 1
if (-not $cliPackage) { throw 'Pinned CReamChainCLI 0.1.2 package is not in the resolved dependency tree' }
$cliTreeLine = $treeOutput | Where-Object { $_ -match '^creamchain_cli v0\.1\.2 ' } | Select-Object -First 1
if (-not $cliTreeLine -or $cliTreeLine -notmatch [regex]::Escape($cliRevision)) {
    throw 'Cargo dependency tree does not match the pinned CReamChainCLI revision'
}

$licenseTexts = [ordered]@{}
$entries = @()
foreach ($package in $packages) {
    if (-not $package.license) { throw "Missing Cargo license metadata: $($package.name) $($package.version)" }
    $packageDir = Split-Path $package.manifest_path -Parent
    $legalDocFiles = @(Get-ChildItem -LiteralPath $packageDir -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE|COPYRIGHT|PATENTS)(\.|$|-)' })
    $sortedLegalDocNames = [string[]]@($legalDocFiles | ForEach-Object { $_.Name })
    [Array]::Sort($sortedLegalDocNames, [StringComparer]::Ordinal)
    $legalDocs = @($sortedLegalDocNames | ForEach-Object { Join-Path $packageDir $_ | Get-Item })
    $docHashes = @()
    foreach ($doc in $legalDocs) {
        $text = [IO.File]::ReadAllText($doc.FullName)
        $sha = [Security.Cryptography.SHA256]::Create()
        $hash = -join ($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($text)) | ForEach-Object { $_.ToString('x2') })
        $sha.Dispose()
        if (-not $licenseTexts.Contains($hash)) {
            $licenseTexts[$hash] = [pscustomobject]@{ FileName = "$($package.name)-$($package.version)-$($doc.Name)"; Text = $text }
        }
        $docHashes += $hash
    }
    $repository = $package.repository
    if (-not $repository) { $repository = $package.homepage }
    if (-not $repository) { $repository = "https://crates.io/crates/$($package.name)/$($package.version)" }
    $entries += [pscustomobject]@{
        Name = $package.name
        Version = $package.version
        License = $package.license
        Repository = $repository
        LegalDocs = $docHashes
    }
}

$cliDir = Split-Path $cliPackage.manifest_path -Parent
$cliLicensePath = Join-Path $cliDir 'LICENSE'
if (-not (Test-Path -LiteralPath $cliLicensePath -PathType Leaf)) {
    throw 'The pinned CReamChainCLI crate does not contain its MIT LICENSE file'
}
$cliLicenseText = [IO.File]::ReadAllText($cliLicensePath)
$cliSha = [Security.Cryptography.SHA256]::Create()
$cliLicenseHash = -join ($cliSha.ComputeHash([Text.Encoding]::UTF8.GetBytes($cliLicenseText)) | ForEach-Object { $_.ToString('x2') })
$cliSha.Dispose()
if (-not $licenseTexts.Contains($cliLicenseHash)) {
    $licenseTexts[$cliLicenseHash] = [pscustomobject]@{ FileName = 'CReamChainCLI-LICENSE-MIT'; Text = $cliLicenseText }
}

$buffer = [Text.StringBuilder]::new()
[void]$buffer.AppendLine('CReamWallet 0.1.1 - third-party license notices')
[void]$buffer.AppendLine('')
[void]$buffer.AppendLine('This inventory is generated for the x86_64-pc-windows-msvc Cargo dependency graph using Cargo.lock. It lists each resolved package, its Cargo license expression, repository, and standalone license/notice files found in the packaged crate. The pinned CReamChainCLI MIT license is included. The Wallet GPL-3.0-only text is provided separately in LICENSE. Review upstream terms and notices before redistribution; this inventory is not legal advice.')
[void]$buffer.AppendLine('')
[void]$buffer.AppendLine("Resolved packages: $($entries.Count)")
[void]$buffer.AppendLine("CReamChainCLI: v$($cliPackage.version), pinned revision $cliRevision")
[void]$buffer.AppendLine('')
[void]$buffer.AppendLine('Package inventory')
[void]$buffer.AppendLine('')
foreach ($entry in $entries) {
    [void]$buffer.AppendLine("- $($entry.Name) $($entry.Version) - $($entry.License) - $($entry.Repository)")
    if ($entry.LegalDocs.Count -gt 0) {
        [void]$buffer.AppendLine("  Included license/notice SHA256: $($entry.LegalDocs -join ', ')")
    }
    if ($entry.LegalDocs.Count -eq 0) {
        [void]$buffer.AppendLine('  No standalone LICENSE/NOTICE file was present in the packaged crate; the Cargo license expression is recorded above.')
    }
}
[void]$buffer.AppendLine('')
[void]$buffer.AppendLine('License and notice texts')
[void]$buffer.AppendLine('')
$index = 0
$sortedLicenseHashes = [string[]]@($licenseTexts.Keys)
[Array]::Sort($sortedLicenseHashes, [StringComparer]::Ordinal)
foreach ($hash in $sortedLicenseHashes) {
    $index++
    $document = $licenseTexts[$hash]
    [void]$buffer.AppendLine(('=' * 78))
    [void]$buffer.AppendLine("Document $index - $($document.FileName) - SHA256 $hash")
    [void]$buffer.AppendLine(('=' * 78))
    [void]$buffer.AppendLine($document.Text.TrimEnd())
    [void]$buffer.AppendLine('')
}
$output = $buffer.ToString().TrimEnd("`r", "`n") + "`n"
[IO.File]::WriteAllText($outputPath, $output, [Text.UTF8Encoding]::new($false))
Write-Host "Wrote $outputPath"
Write-Host "Resolved packages: $($entries.Count)"
Write-Host "Distinct license/notice documents: $($licenseTexts.Count)"
