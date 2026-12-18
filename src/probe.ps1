[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ErrorActionPreference = 'Stop'
function Write-Notice($section,$cause) {
    $reason = if ($cause -is [UnauthorizedAccessException]) {'denied'} else {'unavailable'}
    Write-Output "notice`t$section`t$reason"
}
"os`tWindows"
try {
    $processes = @{}
    foreach ($item in Get-Process) { $processes[$item.Id] = $item.ProcessName }
    foreach ($item in Get-NetTCPConnection -State Listen) {
        $proc = $processes[[int]$item.OwningProcess]
        if (-not $proc) { $proc = '-' }
        "port`t$($item.LocalPort)`t$($item.LocalAddress)`t$($item.OwningProcess)`t$proc"
    }
} catch { Write-Notice ports $_.Exception }
try {
    foreach ($service in Get-Service -ErrorAction SilentlyContinue) {
        "service`t$($service.Name)`t$($service.Status)`t$($service.DisplayName)"
    }
} catch { Write-Notice services $_.Exception }
try {
    $docker = Get-Command docker.exe -CommandType Application -ErrorAction SilentlyContinue
    if (!$docker) { "notice`tdocker`tmissing" }
    else {
        $rows = & $docker.Source ps -a --format '{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}' 2>$null
        if ($LASTEXITCODE) { "notice`tdocker`tunavailable" }
        else { foreach ($row in $rows) { "container`t$row" } }
    }
} catch { Write-Notice docker $_.Exception }
'done'
