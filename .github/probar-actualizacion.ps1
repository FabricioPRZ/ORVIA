# Instala la versión publicada, la abre y le pasa el instalador recién compilado como hace ORVIA.
$ErrorActionPreference = 'Stop'
$setup = Get-ChildItem target/release/bundle/nsis/*-setup.exe | Select-Object -First 1
$new = (Get-Content apps/desktop/src-tauri/tauri.conf.json | ConvertFrom-Json).version
$exe = "$env:LOCALAPPDATA\ORVIA\orvia.exe"

Invoke-WebRequest https://github.com/FabricioPRZ/ORVIA/releases/download/v0.9.0/ORVIA_0.9.0_x64-setup.exe -OutFile old.exe
Start-Process ./old.exe -ArgumentList '/S' -Wait
$old = Start-Process $exe -PassThru
Start-Sleep 8
if ($old.HasExited) { throw 'ORVIA 0.9.0 no se abrió' }

Start-Process $setup.FullName -ArgumentList '/P', '/R', '/UPDATE'
foreach ($i in 1..60) {
  Start-Sleep 2
  $version = (Get-Item $exe -ErrorAction SilentlyContinue).VersionInfo.ProductVersion
  $open = Get-Process orvia -ErrorAction SilentlyContinue | Where-Object Id -ne $old.Id
  if ($version -eq $new -and $open) { break }
}
"Instalada: $version. Abierta: $([bool]$open). Esperada: $new"
if ($version -ne $new -or -not $open) { throw 'La actualización no terminó' }
Stop-Process -Name orvia -Force
