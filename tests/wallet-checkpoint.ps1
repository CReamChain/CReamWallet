param(
    [string]$WalletExe = (Join-Path $PSScriptRoot '..\target\debug\creamchain-wallet.exe'),
    [string]$DevnetProfile = (Join-Path $env:LOCALAPPDATA 'CReamWallet')
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$WalletExe = (Resolve-Path -LiteralPath $WalletExe).Path
$descendants = [Windows.Automation.TreeScope]::Descendants
$textCondition = [Windows.Automation.PropertyCondition]::new(
    [Windows.Automation.AutomationElement]::ControlTypeProperty,
    [Windows.Automation.ControlType]::Edit
)

function Wait-For([string]$Description, [scriptblock]$Probe) {
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    do {
        $result = & $Probe
        if ($result) { return $result }
        Start-Sleep -Milliseconds 100
    } until ([DateTime]::UtcNow -ge $deadline)
    throw "Timed out waiting for $Description"
}

function Read-Result($Window) {
    $edit = $Window.FindFirst($descendants, $textCondition)
    if ($edit) {
        $edit.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value
    }
}

function Open-Blocks([bool]$ExpectConflict) {
    $process = Start-Process -FilePath $WalletExe -PassThru
    try {
        $window = Wait-For 'the Wallet window' {
            $process.Refresh()
            if ($process.HasExited) { throw 'Wallet exited early.' }
            if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
                $candidate = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
                if ($candidate.FindFirst($descendants, $textCondition)) { $candidate }
            }
        }
        $buttonCondition = [Windows.Automation.PropertyCondition]::new(
            [Windows.Automation.AutomationElement]::NameProperty, 'View blocks'
        )
        try {
            $button = Wait-For 'connected node status and the View blocks button' {
                $element = $window.FindFirst($descendants, $buttonCondition)
                if ($element -and $element.Current.IsEnabled -and (Read-Result $window) -match '(?m)^Height: \d+\r?$') {
                    $element
                }
            }
        } catch {
            $details = $window.FindAll($descendants, [Windows.Automation.Condition]::TrueCondition) |
                ForEach-Object { $_.Current.Name } | Where-Object { $_ }
            throw "$_. Wallet output: $(Read-Result $window) $($details -join ' | ')"
        }
        $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        if ($ExpectConflict) {
            $errorCondition = [Windows.Automation.PropertyCondition]::new(
                [Windows.Automation.AutomationElement]::ControlTypeProperty,
                [Windows.Automation.ControlType]::Text
            )
            $null = Wait-For 'the checkpoint refusal' {
                $window.FindAll($descendants, $errorCondition) |
                    Where-Object { $_.Current.Name -like '*shorter or divergent chain*' } |
                    Select-Object -First 1
            }
            if (Read-Result $window) { throw 'Wallet displayed data from the rejected snapshot.' }
        } else {
            $null = Wait-For 'verified blocks' {
                (Read-Result $window) -match '(?m)^Verified against the local devnet manifest\r?$'
            }
        }
    } finally {
        if (!$process.HasExited) {
            $null = $process.CloseMainWindow()
            if (!$process.WaitForExit(3000)) { $process.Kill() }
        }
        $process.Dispose()
    }
}

$original = $env:LOCALAPPDATA
$fixture = Join-Path ([IO.Path]::GetTempPath()) ('creamwallet-checkpoint-' + [guid]::NewGuid())
$profile = Join-Path $fixture 'CReamWallet'
$checkpointPath = Join-Path $profile 'devnet-checkpoint.json'
try {
    $null = New-Item -ItemType Directory -Path $profile
    foreach ($name in 'devnet-ca.pem', 'devnet-manifest.json') {
        Copy-Item -LiteralPath (Join-Path $DevnetProfile $name) -Destination $profile
    }
    $env:LOCALAPPDATA = $fixture
    Open-Blocks $false
    $saved = [IO.File]::ReadAllText($checkpointPath)
    Open-Blocks $false
    if ([IO.File]::ReadAllText($checkpointPath) -cne $saved) {
        throw 'Checkpoint changed across restart. Keep the devnet snapshot stable during this test.'
    }

    $checkpoint = ConvertFrom-Json -InputObject $saved
    $checkpoint.tip_hash = if ($checkpoint.tip_hash -eq ('0' * 64)) { '1' * 64 } else { '0' * 64 }
    $conflict = $checkpoint | ConvertTo-Json -Depth 32 -Compress
    [IO.File]::WriteAllText($checkpointPath, $conflict, [Text.UTF8Encoding]::new($false))
    Open-Blocks $true
    if ([IO.File]::ReadAllText($checkpointPath) -cne $conflict) { throw 'Wallet replaced the conflicting checkpoint.' }

    'Wallet accepted the matching history after restart and rejected conflicting history without replacing the checkpoint.'
} finally {
    $env:LOCALAPPDATA = $original
    if (Test-Path -LiteralPath $fixture) { Remove-Item -LiteralPath $fixture -Recurse -Force }
}
