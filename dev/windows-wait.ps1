# Wait-Until, for the Windows workflow's checks:
#
#   . ./dev/windows-wait.ps1
#   Wait-Until 'the guard is running' { (Get-Service VoucherGuard).Status -eq 'Running' }
#
# GitHub's runners are sometimes several times slower than usual, so a fixed
# Start-Sleep followed by a check fails at random. This moves on as soon as the
# condition holds, and fails only once the time is up. An error inside the
# condition (a service not there yet, a port not open yet) counts as not yet,
# and the last one is named if the time runs out.
function Wait-Until([string]$What, [scriptblock]$Condition, [int]$Seconds = 120) {
  $clock = [Diagnostics.Stopwatch]::StartNew()
  while ($true) {
    $lastError = $null
    try { $met = [bool](& $Condition | Select-Object -Last 1) }
    catch { $met = $false; $lastError = $_ }
    if ($met) { "${What}: after $([math]::Round($clock.Elapsed.TotalSeconds, 1)) s"; return }
    if ($clock.Elapsed.TotalSeconds -ge $Seconds) {
      throw "waited $Seconds s, but not yet true: $What$(if ($lastError) { " ($lastError)" })"
    }
    Start-Sleep -Milliseconds 500
  }
}
