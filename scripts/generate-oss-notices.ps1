$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$webDir = Join-Path $repoRoot "web"
$webOut = Join-Path $webDir "src\generated\oss-licenses.json"
$docsOut = Join-Path $repoRoot "docs\oss-licenses.json"

# Whole-string allowlist. "<id> WITH <exception>" entries only approve that exact pairing.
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

# Verdict ranks: OR keeps the most favourable branch, AND keeps the least favourable operand.
$RankStrongCopyleft = 0
$RankUnapproved = 1
$RankDevWeakCopyleft = 2
$RankPermissive = 3

# Recursive-descent SPDX evaluator. Precedence (lowest to highest):
#   OR and the legacy Cargo "/" separator  <  AND  <  parenthesised group / "<id> [WITH <exception>]".
# Operators are matched case-insensitively for compatibility with older npm/Cargo metadata.
class SpdxEvaluator {
    [string[]]$Tokens
    [int]$Pos
    [string[]]$Allowlist
    [string]$Scope

    SpdxEvaluator([string]$expr, [string[]]$allowlist, [string]$scope) {
        $this.Tokens = @([regex]::Matches($expr, '\(|\)|/|[^\s()/]+') | ForEach-Object { $_.Value })
        $this.Pos = 0
        $this.Allowlist = $allowlist
        $this.Scope = $scope
    }

    [string] Peek() {
        if ($this.Pos -lt $this.Tokens.Count) { return $this.Tokens[$this.Pos] }
        return $null
    }

    [bool] PeekKeyword([string]$kw) {
        $t = $this.Peek()
        return ($null -ne $t) -and ($t -ieq $kw)
    }

    [string] Next() {
        $t = $this.Peek()
        if ($null -eq $t) { throw "unexpected end of expression" }
        $this.Pos++
        return $t
    }

    [int] ParseAll() {
        if ($this.Tokens.Count -eq 0) { throw "empty expression" }
        $rank = $this.ParseOr()
        if ($this.Pos -ne $this.Tokens.Count) { throw "unexpected token '$($this.Peek())'" }
        return $rank
    }

    [int] ParseOr() {
        $rank = $this.ParseAnd()
        while ($this.PeekKeyword("OR") -or $this.Peek() -eq "/") {
            $this.Pos++
            $rhs = $this.ParseAnd()
            $rank = [math]::Max($rank, $rhs)
        }
        return $rank
    }

    [int] ParseAnd() {
        $rank = $this.ParseAtom()
        while ($this.PeekKeyword("AND")) {
            $this.Pos++
            $rhs = $this.ParseAtom()
            $rank = [math]::Min($rank, $rhs)
        }
        return $rank
    }

    [int] ParseAtom() {
        $t = $this.Next()
        if ($t -eq "(") {
            $rank = $this.ParseOr()
            if ($this.Next() -ne ")") { throw "unbalanced parentheses" }
            return $rank
        }
        if ($t -eq ")" -or $t -eq "/" -or $t -ieq "AND" -or $t -ieq "OR" -or $t -ieq "WITH") {
            throw "expected license identifier but found '$t'"
        }
        $id = $t
        $leaf = $id
        if ($this.PeekKeyword("WITH")) {
            $this.Pos++
            $exception = $this.Next()
            if ($exception -in @("(", ")", "/") -or $exception -ieq "AND" -or $exception -ieq "OR" -or $exception -ieq "WITH") {
                throw "expected exception identifier after WITH but found '$exception'"
            }
            $leaf = "$id WITH $exception"
        }
        return $this.RankLeaf($id, $leaf)
    }

    [int] RankLeaf([string]$id, [string]$leaf) {
        if ($this.Allowlist -contains $leaf) { return 3 }
        if ($leaf -ieq "MPL-2.0" -and $this.Scope -eq "dev") { return 2 }
        if ($id -match '^(A|L)?GPL(-|\+|$)' -or $id -match '^SSPL(-|$)') { return 0 }
        return 1
    }
}

function Test-SpdxExpression {
    param(
        [string]$Expr,
        [string]$Scope,
        [string]$PkgName
    )
    if ([string]::IsNullOrWhiteSpace($Expr) -or $Expr.Trim() -ieq "UNKNOWN") {
        return @{ ok = $false; classification = "unlicensed"; reason = "Missing or UNKNOWN license for $PkgName" }
    }
    try {
        $rank = ([SpdxEvaluator]::new($Expr.Trim(), $PermissiveAllowlist, $Scope)).ParseAll()
    } catch {
        return @{ ok = $false; classification = "invalid-spdx"; reason = "Unparseable SPDX expression '$Expr' on $PkgName ($Scope): $($_.Exception.Message)" }
    }
    switch ($rank) {
        $RankPermissive {
            return @{ ok = $true; classification = "permissive"; reason = "Approved permissive SPDX license" }
        }
        $RankDevWeakCopyleft {
            return @{ ok = $true; classification = "dev-weak-copyleft"; reason = "Build-tool-only MPL-2.0 (not linked into runtime binaries)" }
        }
        $RankStrongCopyleft {
            return @{ ok = $false; classification = "blocked-copyleft"; reason = "Copyleft license '$Expr' on $PkgName ($Scope)" }
        }
    }
    return @{ ok = $false; classification = "blocked-license"; reason = "Unapproved license '$Expr' on $PkgName ($Scope)" }
}

# Guard the evaluator against regressions before trusting its verdicts on real metadata.
function Assert-SpdxEvaluator {
    $cases = @(
        @{ expr = "MIT"; scope = "runtime"; expect = "permissive" },
        @{ expr = "MIT/Apache-2.0"; scope = "runtime"; expect = "permissive" },
        @{ expr = "MIT / Apache-2.0"; scope = "runtime"; expect = "permissive" },
        @{ expr = "(MIT OR Apache-2.0) AND Unicode-3.0"; scope = "runtime"; expect = "permissive" },
        @{ expr = "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT"; scope = "runtime"; expect = "permissive" },
        @{ expr = "Apache-2.0 WITH LLVM-exception"; scope = "runtime"; expect = "permissive" },
        @{ expr = "MIT OR GPL-3.0-only"; scope = "runtime"; expect = "permissive" },
        # AND binds tighter than OR: "MIT AND GPL" fails, but the "Apache-2.0" alternative satisfies the whole.
        @{ expr = "MIT AND GPL-3.0-only OR Apache-2.0"; scope = "runtime"; expect = "permissive" },
        # Without the alternative, the AND clause must fail.
        @{ expr = "MIT AND (GPL-3.0-only OR AGPL-3.0-only)"; scope = "runtime"; expect = "blocked-copyleft" },
        @{ expr = "MIT AND GPL-2.0+"; scope = "runtime"; expect = "blocked-copyleft" },
        @{ expr = "LGPL-2.1-or-later"; scope = "runtime"; expect = "blocked-copyleft" },
        @{ expr = "SSPL-1.0"; scope = "dev"; expect = "blocked-copyleft" },
        @{ expr = "GPL-2.0-only WITH Classpath-exception-2.0"; scope = "runtime"; expect = "blocked-copyleft" },
        @{ expr = "Apache-2.0 WITH Commons-Clause"; scope = "runtime"; expect = "blocked-license" },
        @{ expr = "MIT WITH LLVM-exception"; scope = "runtime"; expect = "blocked-license" },
        @{ expr = "MPL-2.0"; scope = "dev"; expect = "dev-weak-copyleft" },
        @{ expr = "MPL-2.0"; scope = "runtime"; expect = "blocked-license" },
        @{ expr = "MIT AND MPL-2.0"; scope = "dev"; expect = "dev-weak-copyleft" },
        @{ expr = "(MIT OR Apache-2.0"; scope = "runtime"; expect = "invalid-spdx" },
        @{ expr = "MIT OR"; scope = "runtime"; expect = "invalid-spdx" },
        @{ expr = "MIT Apache-2.0"; scope = "runtime"; expect = "invalid-spdx" },
        @{ expr = "UNKNOWN"; scope = "runtime"; expect = "unlicensed" }
    )
    $failures = foreach ($c in $cases) {
        $got = (Test-SpdxExpression -Expr $c.expr -Scope $c.scope -PkgName "self-test").classification
        if ($got -ne $c.expect) { "'$($c.expr)' ($($c.scope)): expected $($c.expect), got $got" }
    }
    if ($failures) {
        throw ("SPDX evaluator self-check failed:`n - " + (@($failures) -join "`n - "))
    }
}

Assert-SpdxEvaluator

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

# Returns $true when a resolve edge is linked into or executed while building shipped binaries.
function Test-RuntimeCargoEdge {
    param($Dep)
    foreach ($dk in @($Dep.dep_kinds)) {
        if ($null -eq $dk.kind -or $dk.kind -eq "build") {
            return $true
        }
    }
    return $false
}

# Breadth-first walk of resolve.nodes from the given roots, optionally following only runtime edges.
function Get-ReachableCargoIds {
    param(
        [hashtable]$NodesById,
        [string[]]$Roots,
        [bool]$RuntimeOnly
    )
    $seen = New-Object 'System.Collections.Generic.HashSet[string]'
    $queue = New-Object 'System.Collections.Generic.Queue[string]'
    foreach ($r in $Roots) {
        if ($seen.Add($r)) { $queue.Enqueue($r) }
    }
    while ($queue.Count -gt 0) {
        $id = $queue.Dequeue()
        if (-not $NodesById.ContainsKey($id)) {
            throw "cargo metadata resolve graph is missing node '$id'"
        }
        foreach ($dep in @($NodesById[$id].deps)) {
            if ($RuntimeOnly -and -not (Test-RuntimeCargoEdge -Dep $dep)) {
                continue
            }
            if ($seen.Add([string]$dep.pkg)) { $queue.Enqueue([string]$dep.pkg) }
        }
    }
    return , $seen
}

# 1. Cargo metadata: the root workspace (nesting-core, nesting-cli) and the standalone nesting-server
#    workspace, which the root workspace excludes and which therefore has its own Cargo.lock.
#    Metadata is deliberately unfiltered (no --filter-platform) so platform-specific crates for
#    every target OS are audited, not only those of the machine running this script.
$cargoManifests = @(
    (Join-Path $repoRoot "Cargo.toml"),
    (Join-Path $repoRoot "crates\nesting-server\Cargo.toml")
)

foreach ($manifest in $cargoManifests) {
    $metaJson = cargo metadata --manifest-path $manifest --format-version 1 --locked | Out-String
    if ($LASTEXITCODE -ne 0) {
        throw "cargo metadata failed for $manifest"
    }
    $meta = $metaJson | ConvertFrom-Json
    if ($null -eq $meta.resolve -or $null -eq $meta.resolve.nodes) {
        throw "cargo metadata for $manifest has no resolve graph"
    }
    $memberIds = @([string[]]$meta.workspace_members)
    if ($memberIds.Count -eq 0) {
        throw "cargo metadata for $manifest lists no workspace members"
    }

    $nodesById = @{}
    foreach ($node in $meta.resolve.nodes) {
        $nodesById[[string]$node.id] = $node
    }
    $runtimeIds = Get-ReachableCargoIds -NodesById $nodesById -Roots $memberIds -RuntimeOnly $true
    $reachableIds = Get-ReachableCargoIds -NodesById $nodesById -Roots $memberIds -RuntimeOnly $false

    foreach ($pkg in $meta.packages) {
        $pkgId = [string]$pkg.id
        # First-party crates (workspace members and local path dependencies) are not third-party OSS.
        if ($memberIds -contains $pkgId -or $null -eq $pkg.source) {
            continue
        }
        if (-not $reachableIds.Contains($pkgId)) {
            throw "Package $($pkg.name)@$($pkg.version) in $manifest is not reachable from any workspace member"
        }
        $scope = if ($runtimeIds.Contains($pkgId)) { "runtime" } else { "dev" }
        $lic = if ($pkg.license) { [string]$pkg.license } else { "" }
        $repo = if ($pkg.repository) { [string]$pkg.repository } elseif ($pkg.homepage) { [string]$pkg.homepage } else { "" }
        Add-PackageEntry -Ecosystem "cargo" -Name $pkg.name -Version $pkg.version -License $lic -Scope $scope -Repository $repo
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

$cargoRuntimeCount = @($sortedList | Where-Object { $_.ecosystem -eq "cargo" -and $_.scope -eq "runtime" }).Count
$cargoDevCount = @($sortedList | Where-Object { $_.ecosystem -eq "cargo" -and $_.scope -eq "dev" }).Count
$npmRuntimeCount = @($sortedList | Where-Object { $_.ecosystem -eq "npm" -and $_.scope -eq "runtime" }).Count
$npmDevCount = @($sortedList | Where-Object { $_.ecosystem -eq "npm" -and $_.scope -eq "dev" }).Count
$devWeakCount = @($sortedList | Where-Object { $_.classification -eq "dev-weak-copyleft" }).Count

if ($cargoRuntimeCount -lt 5 -or ($npmRuntimeCount + $npmDevCount) -lt 5) {
    throw "Unexpectedly low package count: cargo_runtime=$cargoRuntimeCount, npm_runtime=$npmRuntimeCount, npm_dev=$npmDevCount"
}
if (($cargoRuntimeCount + $cargoDevCount + $npmRuntimeCount + $npmDevCount) -ne $sortedList.Count) {
    throw "Scope counters do not partition the inventory: cargo_runtime=$cargoRuntimeCount + cargo_dev=$cargoDevCount + npm_runtime=$npmRuntimeCount + npm_dev=$npmDevCount != total=$($sortedList.Count)"
}

$manifestOut = [ordered]@{
    generated_at    = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    policy          = "Permissive SPDX allowlist for runtime; build-tool-only MPL-2.0 documented; strong copyleft (GPL/AGPL/SSPL) blocked"
    summary         = [ordered]@{
        total_packages     = $sortedList.Count
        cargo_runtime      = $cargoRuntimeCount
        cargo_dev          = $cargoDevCount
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

Write-Host "OSS license inventory verified: total=$($sortedList.Count) (cargo_runtime=$cargoRuntimeCount, cargo_dev=$cargoDevCount, npm_runtime=$npmRuntimeCount, npm_dev=$npmDevCount, dev_mpl2=$devWeakCount, violations=0)"
exit 0
