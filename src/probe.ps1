[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ErrorActionPreference = 'Stop'
function Write-Notice($section,$cause) {
    $reason = if ($cause -is [UnauthorizedAccessException]) {'denied'} else {'unavailable'}
    Write-Output "notice`t$section`t$reason"
}
"os`tWindows"
if ($env:DEVPANEL_PROBE_SECTION -eq 'ports') {
    try {
        $processes = @{}
        foreach ($item in Get-Process) { $processes[$item.Id] = $item.ProcessName }
        foreach ($item in Get-NetTCPConnection -State Listen) {
            $proc = $processes[[int]$item.OwningProcess]
            if (-not $proc) { $proc = '-' }
            "port`t$($item.LocalPort)`t$($item.LocalAddress)`t$($item.OwningProcess)`t$proc"
        }
    } catch { Write-Notice ports $_.Exception }
} elseif ($env:DEVPANEL_PROBE_SECTION -eq 'services') {
    try {
        foreach ($service in Get-Service -ErrorAction SilentlyContinue) {
            "service`t$($service.Name)`t$($service.Status)`t$($service.DisplayName)"
        }
    } catch { Write-Notice services $_.Exception }
} else {
    exit 2
}
'done'
