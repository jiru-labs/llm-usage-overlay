## What's new in v0.1.7

- **Antigravity fix**: leaving agy with `/exit` blanked the saved quota, so the overlay kept showing old numbers. The hook now writes to a temp file and only replaces the snapshot when it got data. Existing setups are upgraded automatically.
- A limit that is already used up now shows when it comes back (↻ 2 h 15 min) instead of «⚠ 0 min».

## Novedades de la v0.1.7

- **Arreglo de Antigravity**: salir de agy con `/exit` dejaba en blanco la cuota guardada y el overlay seguía con números viejos. El gancho ahora escribe en un temporal y solo reemplaza el dato si recibió algo. Las instalaciones existentes se actualizan solas.
- Un límite ya agotado muestra cuándo vuelve (↻ 2 h 15 min) en vez de «⚠ 0 min».

## v0.1.5

- **Antigravity CLI (`agy`)**: your Google AI plan's Antigravity quota (Gemini models, 5 h and weekly), read from agy's official status-line hook. Nothing to install, no token, no impersonation. See the README.
- Clearer names: each account now says which CLI it measures (Claude Code, Codex CLI, OpenCode, Antigravity CLI) and which plan the limits belong to. The Gemini app is listed as such, separate from Antigravity.

## v0.1.5 (español)

- **Antigravity CLI (`agy`)**: la cuota de Antigravity de tu plan de Google AI (modelos Gemini, 5 h y semanal), leída del gancho oficial de línea de estado de agy. Sin instalar nada, sin tokens, sin suplantar a nadie. Detalles en el README.
- Nombres más claros: cada cuenta dice qué CLI mide (Claude Code, Codex CLI, OpenCode, Antigravity CLI) y de qué plan son los límites. La app Gemini aparece como tal, aparte de Antigravity.

## Install

1. Download `llm-usage-overlay_*_x64-setup.exe` below.
2. Optional, check it: in PowerShell, `Get-FileHash .\llm-usage-overlay_*_x64-setup.exe` must match `SHA256SUMS.txt`.
   With the GitHub CLI you can also prove it was built here from this tag:
   `gh attestation verify .\llm-usage-overlay_*_x64-setup.exe -R jiru-labs/llm-usage-overlay`
3. Run it. The installer isn't code-signed, so Windows SmartScreen will say
   "Windows protected your PC": click **More info → Run anyway**.
   It installs for your user only (no admin rights).

The overlay opens in the top-right corner; add an account in ⚙.
To remove it: Settings → Apps → Installed apps → LLM Usage Overlay → Uninstall.
Tick "Delete the application data" to also erase your sign-in sessions.

## Instalar

1. Descarga `llm-usage-overlay_*_x64-setup.exe` aquí abajo.
2. Opcional, verifícalo: en PowerShell, `Get-FileHash .\llm-usage-overlay_*_x64-setup.exe` debe coincidir con `SHA256SUMS.txt`.
3. Ejecútalo. El instalador no está firmado, así que SmartScreen dirá
   «Windows protegió tu PC»: pulsa **Más información → Ejecutar de todas formas**.
   Se instala solo para tu usuario (sin permisos de administrador).

Para quitarlo: Configuración → Aplicaciones → Aplicaciones instaladas → LLM Usage Overlay → Desinstalar.
Marca «Delete the application data» (borrar los datos) para borrar también tus sesiones.
