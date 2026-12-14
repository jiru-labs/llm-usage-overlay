## What's new in v0.1.10

- **Abliteration AI**: works with either an Organization Admin API key (`billing:read` → today / week / month USD spend plus spendable prepaid balance) or a Project API key (`ak_…` → prepaid credits bar and remaining balance, with 80 % / 95 % alerts).
- **OpenCode**: wait through transient non-JSON responses (such as a Cloudflare check on startup) before reporting `not signed in`.

## Novedades de la v0.1.10

- **Abliteration AI**: funciona tanto con una Admin API key (`billing:read` → gasto hoy / semana / mes en USD más saldo prepago disponible) como con una Project API key (`ak_…` → barra de créditos prepagos y saldo restante, con avisos al 80 % / 95 %).
- **OpenCode**: espera ante respuestas transitorias sin JSON (como una comprobación de Cloudflare al arrancar) antes de marcar que no has iniciado sesión.

## v0.1.9

- **No more console window flashing**: every few refreshes, agy's own update check started a background updater with a console of its own, which Windows showed as a window opening and closing at once. The overlay's runs now skip agy's self-update (`AGY_CLI_DISABLE_AUTO_UPDATE`); agy still updates itself whenever you use it.

## v0.1.8

- **Antigravity is now read live with `agy usage`** instead of agy's status-line hook, so quota spent anywhere shows up. Needs agy 1.5.26 or later.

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
