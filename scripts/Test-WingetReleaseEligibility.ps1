param(
    [string]$EventName,
    [string]$Repository,
    [string]$Tag,
    [bool]$Prerelease
)

$EventName -eq 'workflow_dispatch' -or (
    $EventName -eq 'release' -and
    $Repository -eq 'crafter-station/Muelle' -and
    -not $Prerelease -and
    $Tag -cmatch '\Av(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\z'
)
