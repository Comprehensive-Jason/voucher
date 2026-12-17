# Lists the places a Windows program can leave things behind: the top of
# each program and data folder (machine-wide and every user's), desktops
# and Start menus, services, top-level registry keys, browser policy, and
# programs started at sign-in. The Windows workflow lists them before
# installing Voucher and again after uninstalling it, and the two lists
# must match.
#
#   pwsh dev/windows-footprint.ps1 > before.txt

$ErrorActionPreference = 'SilentlyContinue'

$folders = @(
  'C:\Program Files', 'C:\Program Files (x86)', 'C:\ProgramData',
  "$env:PUBLIC\Desktop", "$env:ProgramData\Microsoft\Windows\Start Menu\Programs"
)
foreach ($user in Get-ChildItem C:\Users -Directory -Force) {
  $folders += "$($user.FullName)\AppData\Local", "$($user.FullName)\AppData\Roaming",
    "$($user.FullName)\Desktop", "$($user.FullName)\AppData\Roaming\Microsoft\Windows\Start Menu\Programs"
}
$lines = foreach ($folder in $folders) {
  Get-ChildItem -LiteralPath $folder -Force | ForEach-Object { "file: $($_.FullName)" }
}

$keys = 'HKLM:\SOFTWARE', 'HKLM:\SOFTWARE\WOW6432Node', 'HKCU:\Software',
  'Registry::HKEY_USERS\S-1-5-18\Software',
  'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall'
$lines += foreach ($key in $keys) { Get-ChildItem $key | ForEach-Object { "key: $($_.Name)" } }
# Windows registers drivers (types 1 and 2) by itself at any time, as it does
# for the runner's network card, so they are left out. Voucher installs a
# service and no drivers.
$lines += Get-ChildItem HKLM:\SYSTEM\CurrentControlSet\Services |
  Where-Object { $_.GetValue('Type') -notin 1, 2 } | ForEach-Object { "key: $($_.Name)" }
$lines += Get-ChildItem HKLM:\SOFTWARE\Policies -Recurse | ForEach-Object { "key: $($_.Name)" }

$startup = 'Microsoft\Windows\CurrentVersion\Run', 'Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
foreach ($hive in 'HKLM:\SOFTWARE', 'HKCU:\Software') {
  foreach ($key in $startup) {
    $lines += (Get-Item "$hive\$key").Property | ForEach-Object { "value: $hive\$key\$_" }
  }
}

# Firefox on the runner can create its own profile folders and settings key
# at any time, so they are left out. Voucher never writes there; its Firefox
# policy lives under HKLM\SOFTWARE\Policies\Mozilla, which is still listed.
$firefoxOwn = '\\AppData\\(Local|Roaming)\\Mozilla$|^key: HKEY_CURRENT_USER\\Software\\Mozilla$'
$lines | Where-Object { $_ -notmatch $firefoxOwn } | Sort-Object -Unique
