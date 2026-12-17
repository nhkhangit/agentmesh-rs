param(
    [string]$Version = "v0.100.0",
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\agentmesh-rs"
)
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
$url = "https://github.com/nhkhangit/agentmesh-rs/releases/download/$Version/agentmesh-$Version-windows-x86_64.exe"
$dest = Join-Path $InstallDir "agentmesh.exe"
Invoke-WebRequest -Uri $url -OutFile $dest
Write-Host "Installed $dest. Add '$InstallDir' to PATH and run: agentmesh serve --demo"
