## What's new in v0.1.8

- **Antigravity is now read live with `agy usage`**: the overlay used to read agy's status-line hook, which only updated while agy ran on this PC. Quota spent anywhere else (another computer, the IDE) never showed up and, once the windows reset, it read 0 %. agy 1.5.26 added an official `agy usage --json` command: the app now runs it with no window on every refresh. No prompt, no quota used, no token stored, and nothing written to agy's settings.
- The old hook and its files are removed from agy's folder automatically.
- Needs agy 1.5.26 or later (agy updates itself; or run `agy update`).

## Novedades de la v0.1.8

- **Antigravity se lee en vivo con `agy usage`**: el overlay leía el gancho de línea de estado de agy, que solo se actualizaba mientras agy corría en este PC. La cuota gastada en otro sitio (otro equipo, el IDE) no aparecía y, al reiniciarse las ventanas, marcaba 0 %. agy 1.5.26 trae un comando oficial, `agy usage --json`: la app ahora lo ejecuta sin ventana en cada actualización. Sin prompt, sin gastar cuota, sin guardar tokens y sin tocar los ajustes de agy.
- El gancho viejo y sus ficheros se quitan solos de la carpeta de agy.
- Necesita agy 1.5.26 o posterior (agy se actualiza solo; o ejecuta `agy update`).

## v0.1.7

- Leaving agy with `/exit` no longer blanks the saved quota. A limit that is already used up shows when it comes back (↻ 2 h 15 min).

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
