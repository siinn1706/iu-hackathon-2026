$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$webDir = Join-Path $repoRoot "web"
$webOut = Join-Path $webDir "src\generated\oss-licenses.json"
$docsOut = Join-Path $repoRoot "docs\oss-licenses.json"

$PermissiveAllowlist = @(
    "MIT",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Unicode-3.0",
    "Unicode-DFS-2016",
    "Zlib",
    "0BSD",
    "Unlicense",
    "BSL-1.0",
    "CC0-1.0",
    "CC-BY-4.0",
    "BlueOak-1.0.0",
    "Python-2.0"
)

function Test-SpdxExpression {
    param(
        [string]$Expr,
        [string]$Scope,
        [string]$PkgName
    )
    if ([string]::IsNullOrWhiteSpace($Expr) -or $Expr -eq "UNKNOWN") {
        return @{ ok = $false; classification = "unlicensed"; reason = "Missing or UNKNOWN license for $PkgName" }
    }

    # Normalize parentheses and whitespace, split compound AND clauses
    $clean = $Expr.Trim() -replace '^\((.*)\)$', '$1'
    $andClauses = [regex]::Split($clean, '\s+AND\s+', [System.Text.RegularExpressions.RegexOptions]::IgnoreCase)
    $usedDevWeakCopyleft = $false

    foreach ($clause in $andClauses) {
        $c = $clause.Trim().Trim('(', ')').Trim()
        # Support slash-separated legacy Cargo expressions like "MIT/Apache-2.0" as OR
        $orBranches = [regex]::Split($c, '\s+OR\s+|/', [System.Text.RegularExpressions.RegexOptions]::IgnoreCase)
        $clauseSatisfied = $false
        $hasStrongCopyleftOnly = $true

        foreach ($branch in $orBranches) {
            $b = $branch.Trim().Trim('(', ')').Trim()
            if ($PermissiveAllowlist -contains $b) {
                $clauseSatisfied = $true
                $hasStrongCopyleftOnly = $false
                break
            }
            if ($b -eq "MPL-2.0" -and $Scope -eq "dev") {
                $clauseSatisfied = $true
                $hasStrongCopyleftOnly = $false
                $usedDevWeakCopyleft = $true
                break
            }
            if ($b -notmatch '(^|-)(GPL|AGPL|SSPL)') {
                $hasStrongCopyleftOnly = $false
            }
        }

        if (-not $clauseSatisfied) {
            if ($hasStrongCopyleftOnly) {
                return @{ ok = $false; classification = "blocked-copyleft"; reason = "Strong copyleft license '$Expr' on $PkgName ($Scope)" }
            }
            return @{ ok = $false; classification = "blocked-license"; reason = "Unapproved license '$Expr' on $PkgName ($Scope)" }
        }
    }

    if ($usedDevWeakCopyleft) {
        return @{ ok = $true; classification = "dev-weak-copyleft"; reason = "Build-tool-only MPL-2.0 (not linked into runtime binaries)" }
    }
    return @{ ok = $true; classification = "permissive"; reason = "Approved permissive SPDX license" }
}

$entries = @{}
$violations = New-Object System.Collections.Generic.List[string]

function Add-PackageEntry {
    param(
        [string]$Ecosystem,
        [string]$Name,
        [string]$Version,
        [string]$License,
        [string]$Scope,
        [string]$Repository
    )
    $key = "$Ecosystem|$Name|$Version"
    if ($entries.ContainsKey($key)) {
        # Upgrade scope from dev to runtime if referenced at runtime
        if ($Scope -eq "runtime" -and $entries[$key].scope -ne "runtime") {
            $entries[$key].scope = "runtime"
        }
        return
    }
    $entries[$key] = [ordered]@{
        ecosystem      = $Ecosystem
        name           = $Name
        version        = $Version
        license        = $License
        scope          = $Scope
        classification = ""
        repository     = $Repository
    }
}

# 1. Cargo metadata: root workspace (nesting-core, nesting-cli) + standalone nesting-server
$cargoManifests = @(
    (Join-Path $repoRoot "Cargo.toml"),
    (Join-Path $repoRoot "crates\nesting-server\Cargo.toml")
)

$workspaceNames = @("nesting-core", "nesting-cli", "nesting-server")
foreach ($manifest in $cargoManifests) {
    $metaJson = cargo metadata --manifest-path $manifest --format-version 1 | Out-String
    if ($LASTEXITCODE -ne 0) {
        throw "cargo metadata failed for $manifest"
    }
    $meta = $metaJson | ConvertFrom-Json
    $memberIds = @{}
    foreach ($id in $meta.workspace_members) {
        $memberIds[$id] = $true
    }
    foreach ($pkg in $meta.packages) {
        if ($memberIds.ContainsKey($pkg.id) -or ($workspaceNames -contains $pkg.name)) {
            continue
        }
        $lic = if ($pkg.license) { [string]$pkg.license } else { "" }
        $repo = if ($pkg.repository) { [string]$pkg.repository } elseif ($pkg.homepage) { [string]$pkg.homepage } else { "" }
        Add-PackageEntry -Ecosystem "cargo" -Name $pkg.name -Version $pkg.version -License $lic -Scope "runtime" -Repository $repo
    }
}

# 2. Frontend pnpm licenses (runtime --prod vs build-time dev)
Push-Location $webDir
try {
    $prodJson = pnpm licenses list --prod --json | Out-String
    if ($LASTEXITCODE -ne 0) {
        throw "pnpm licenses list --prod --json failed"
    }
    $allJson = pnpm licenses list --json | Out-String
    if ($LASTEXITCODE -ne 0) {
        throw "pnpm licenses list --json failed"
    }
} finally {
    Pop-Location
}

$prodMap = $prodJson | ConvertFrom-Json
$allMap = $allJson | ConvertFrom-Json

function Import-PnpmLicenseMap {
    param(
        $MapObj,
        [string]$Scope
    )
    foreach ($prop in $MapObj.PSObject.Properties) {
        $licKey = [string]$prop.Name
        $pkgs = $prop.Value
        foreach ($pkg in $pkgs) {
            $pkgLic = if ($pkg.license) { [string]$pkg.license } else { $licKey }
            $repo = if ($pkg.homepage) { [string]$pkg.homepage } else { "" }
            $versions = @()
            if ($pkg.versions) {
                $versions = @($pkg.versions)
            } elseif ($pkg.version) {
                $versions = @([string]$pkg.version)
            } else {
                $versions = @("0.0.0")
            }
            foreach ($ver in $versions) {
                Add-PackageEntry -Ecosystem "npm" -Name ([string]$pkg.name) -Version ([string]$ver) -License $pkgLic -Scope $Scope -Repository $repo
            }
        }
    }
}

Import-PnpmLicenseMap -MapObj $prodMap -Scope "runtime"
Import-PnpmLicenseMap -MapObj $allMap -Scope "dev"

# Validate every resolved third-party dependency against SPDX policy
$sortedList = New-Object System.Collections.Generic.List[object]
foreach ($k in ($entries.Keys | Sort-Object)) {
    $item = $entries[$k]
    $check = Test-SpdxExpression -Expr $item.license -Scope $item.scope -PkgName "$($item.ecosystem):$($item.name)@$($item.version)"
    $item.classification = $check.classification
    if (-not $check.ok) {
        $violations.Add($check.reason)
    }
    $sortedList.Add($item)
}

if ($violations.Count -gt 0) {
    Write-Error ("OSS license policy check failed:`n - " + ($violations -join "`n - "))
    exit 1
}

$cargoCount = ($sortedList | Where-Object { $_.ecosystem -eq "cargo" }).Count
$npmRuntimeCount = ($sortedList | Where-Object { $_.ecosystem -eq "npm" -and $_.scope -eq "runtime" }).Count
$npmDevCount = ($sortedList | Where-Object { $_.ecosystem -eq "npm" -and $_.scope -eq "dev" }).Count
$devWeakCount = ($sortedList | Where-Object { $_.classification -eq "dev-weak-copyleft" }).Count

if ($cargoCount -lt 5 -or ($npmRuntimeCount + $npmDevCount) -lt 5) {
    throw "Unexpectedly low package count: cargo=$cargoCount, npm_runtime=$npmRuntimeCount, npm_dev=$npmDevCount"
}

$manifestOut = [ordered]@{
    generated_at    = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    policy          = "Permissive SPDX allowlist for runtime; build-tool-only MPL-2.0 documented; strong copyleft (GPL/AGPL/SSPL) blocked"
    summary         = [ordered]@{
        total_packages     = $sortedList.Count
        cargo_runtime      = $cargoCount
        npm_runtime        = $npmRuntimeCount
        npm_dev            = $npmDevCount
        dev_weak_copyleft  = $devWeakCount
        blocked_violations = 0
    }
    packages        = $sortedList
}

$jsonText = $manifestOut | ConvertTo-Json -Depth 6
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $webOut) | Out-Null
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $docsOut) | Out-Null
Set-Content -Path $webOut -Value $jsonText -Encoding UTF8
Set-Content -Path $docsOut -Value $jsonText -Encoding UTF8

Write-Host "OSS license inventory verified: total=$($sortedList.Count) (cargo=$cargoCount, npm_runtime=$npmRuntimeCount, npm_dev=$npmDevCount, dev_mpl2=$devWeakCount, violations=0)"
exit 0
