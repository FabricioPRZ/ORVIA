; ORVIA abre las apps web en Brave. Si falta, se instala con winget, incluido en Windows 10 y 11.
!macro NSIS_HOOK_POSTINSTALL
  IfFileExists "$PROGRAMFILES64\BraveSoftware\Brave-Browser\Application\brave.exe" orvia_brave_ready
  IfFileExists "$PROGRAMFILES32\BraveSoftware\Brave-Browser\Application\brave.exe" orvia_brave_ready
  IfFileExists "$LOCALAPPDATA\BraveSoftware\Brave-Browser\Application\brave.exe" orvia_brave_ready
  DetailPrint "Instalando Brave..."
  nsExec::ExecToLog 'winget install --id Brave.Brave --exact --silent --accept-package-agreements --accept-source-agreements'
  Pop $0
  orvia_brave_ready:
!macroend
