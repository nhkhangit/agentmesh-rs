param(
    [string]$Version = "latest",
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\agentmesh-rs"
)

$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$base = if ($Version -eq "latest") {
    "https://github.com/nhkhangit/agentmesh-rs/releases/latest/download"
} else {
    "https://github.com/nhkhangit/agentmesh-rs/releases/download/$Version"
}

$url = "$base/agentmesh-windows-x86_64.exe"
$dest = Join-Path $InstallDir "agentmesh.exe"

Write-Host "Downloading AgentMesh-RS ($Version) from $url ..."
Invoke-WebRequest -Uri $url -OutFile $dest

$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not ($userPath -split ";" | Where-Object { $_ -eq $InstallDir })) {
    [Environment]::SetEnvironmentVariable("Path", "$userPath;$InstallDir", "User")
    $env:Path = "$env:Path;$InstallDir"
}

Write-Host ""
Write-Host "Installed: $dest" -ForegroundColor Green
Write-Host "Quickstart:" -ForegroundColor Cyan
Write-Host "  $dest serve --port 8090 --demo --open"
Write-Host "  $dest mcp-stdio --profile cto-admin"
