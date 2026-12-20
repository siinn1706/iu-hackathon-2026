$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$dataRoot = Join-Path $repoRoot "data\ITHackathon"
$trainDir = Join-Path $dataRoot "train"
$repoUrl = "https://github.com/miqua2308/ITHackathon.git"

function Test-DatasetComplete {
    param([string]$Dir)
    if (-not (Test-Path $Dir)) {
        return $false
    }
    for ($i = 0; $i -lt 1000; $i++) {
        $file = Join-Path $Dir ("set_{0:D6}.json" -f $i)
        if (-not (Test-Path $file)) {
            return $false
        }
        $info = Get-Item $file
        if ($info.Length -le 0) {
            return $false
        }
    }
    return $true
}

if (-not (Test-DatasetComplete -Dir $trainDir)) {
    New-Item -ItemType Directory -Force -Path (Join-Path $repoRoot "data") | Out-Null
    if (Test-Path $dataRoot) {
        Write-Host "Incomplete dataset directory found; refreshing from $repoUrl ..."
        Remove-Item -Recurse -Force $dataRoot
    }
    Write-Host "Cloning official training dataset into $dataRoot ..."
    git clone --depth 1 $repoUrl $dataRoot
    if ($LASTEXITCODE -ne 0) {
        throw "git clone failed with exit code $LASTEXITCODE"
    }
}

$missing = 0
$empty = 0
for ($i = 0; $i -lt 1000; $i++) {
    $file = Join-Path $trainDir ("set_{0:D6}.json" -f $i)
    if (-not (Test-Path $file)) {
        $missing++
        continue
    }
    if ((Get-Item $file).Length -le 0) {
        $empty++
    }
}

if ($missing -gt 0 -or $empty -gt 0) {
    throw "Dataset verification failed: missing=$missing, empty=$empty"
}

Write-Host "1000/1000 dataset files verified in $trainDir"
exit 0
