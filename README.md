# llm-usage-overlay

[![release](https://img.shields.io/github/v/release/jiru-labs/llm-usage-overlay?label=release&color=1f6feb)](https://github.com/jiru-labs/llm-usage-overlay/releases/latest)
[![license](https://img.shields.io/github/license/jiru-labs/llm-usage-overlay?label=license&color=1f6feb)](LICENSE)
[![Build](https://img.shields.io/github/actions/workflow/status/jiru-labs/llm-usage-overlay/release.yml?label=Build&logo=github)](https://github.com/jiru-labs/llm-usage-overlay/actions/workflows/release.yml)
<br>
[![platform](https://img.shields.io/badge/platform-Windows-0078D4)](https://github.com/jiru-labs/llm-usage-overlay/releases/latest)
[![built with](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![downloads](https://img.shields.io/github/downloads/jiru-labs/llm-usage-overlay/total?color=2ea043)](https://github.com/jiru-labs/llm-usage-overlay/releases)

**Know how much AI you're using — without handing your data to anyone else.**

A small always-on-top Windows overlay for people who code with AI CLIs. It shows, at a glance, how much of your plan's limits you've used in **Claude Code**, **Codex CLI**, **OpenCode** and **Antigravity CLI**, plus the **Gemini app** and your **Anthropic / OpenAI API** spend. Local-first, no telemetry, no account of ours, open source.

The limits belong to your plan, not to the tool: Claude Code shares them with claude.ai, Codex CLI with the rest of Codex in your ChatGPT plan. So each row below is a plan, and the CLI that uses it.

Built with [Tauri 2](https://tauri.app) (Rust + WebView2), about 40 MB of RAM.

## Principles

- **Privacy-first.** No servers of ours, no analytics, no crash reports, nothing phones home. The app only talks to the providers you add.
- **No impersonation.** We never pretend to be Claude Code, Codex, Chrome or anyone else, and never read your browser's cookies.
- **Your secrets stay yours.** Admin keys live in Windows Credential Manager. Plan sign-ins live in a private browser profile per account, deleted when you remove the account.
- **KISS.** One way to do each thing. Few providers, done properly.
- **Honest about what's unofficial.** See [SECURITY.md](SECURITY.md).

## What it shows

| Measures | Plan | You see | You add |
|---|---|---|---|
| **Claude Code** (and claude.ai, Claude desktop) | Claude Pro / Max | 5-hour and weekly limits (%), reset countdowns. Account-wide: every device counts | Sign in to claude.ai in the window that opens |
| **Codex CLI** (and the Codex IDE extension, Codex cloud) | ChatGPT Plus / Pro | Your plan's Codex limits: 5-hour and weekly (%) | Sign in to chatgpt.com in the window that opens |
| **OpenCode** | OpenCode Go / Zen | Go / Go Plus limits (5 h, weekly, monthly) and your Zen balance | Sign in to opencode.ai in the window that opens |
| **Antigravity CLI** (`agy`) | Google AI Pro / Ultra | Gemini model quota in Antigravity: 5-hour and weekly (%); the Claude/GPT group once you use it | Have agy installed and signed in. See below |
| **Gemini app** (gemini.google.com, mobile) | Google AI free / Plus / Pro / Ultra | Gemini app limits: 5-hour and weekly (%). Separate from Antigravity's quota | Sign in to your Google account in the window that opens |
| **Anthropic API** | Organization spend today / this week / this month (USD) | An Admin key (`sk-ant-admin…`) |
| **OpenAI API** | Organization spend today / this week / this month (USD) | An Admin key |

Web-plan accounts need nothing else installed: no CLI, no browser extension. API spend uses the providers' official Admin APIs. Periods are UTC, as the providers count them.

### Antigravity CLI

Antigravity has no web page or API for its quota. It does have an official [status-line hook](https://antigravity.google/docs/cli/statusline/): whenever the agent changes state, agy runs a command and hands it a JSON report that includes your quota. Adding the account writes this to `%USERPROFILE%.geminiantigravity-clisettings.json`:

```json
"statusLine": { "type": "command", "command": "more > C:\Users\you\.gemini\antigravity-cli\llm-usage-overlay-statusline.json", "stack_with_default": true }
```

(with the real path). That's Windows' own `more` copying agy's report to a file in agy's folder, which this app reads: nothing installed, no token, nothing sent anywhere, and agy's own status line stays as it was. It won't touch a status line you already have. Removing the account removes the hook and the file (remove it before uninstalling the app; if you don't, the hook just keeps writing that small file and nothing breaks). The numbers are as fresh as the last time you used agy; the account's note says how old they are.

## Install

Download the installer from [Releases](https://github.com/jiru-labs/llm-usage-overlay/releases). It installs for your user only, no admin rights needed.

Every installer is built by GitHub Actions from the tagged source, never on anyone's PC. Check it before running it:

```powershell
gh attestation verify llm-usage-overlay_<version>_x64-setup.exe -R jiru-labs/llm-usage-overlay
```

Releases up to v0.1.3 were built before the repository moved from `nyakojiru` to `jiru-labs`; their attestations stay with the old owner, so check those with `--owner nyakojiru` instead of `-R …`.

or compare its SHA-256 with `SHA256SUMS.txt` in the release. The installer is not Authenticode-signed (that needs a paid certificate), so Windows SmartScreen will warn the first time: **More info → Run anyway**.

## Language

English and Spanish (Latin America). By default it follows your Windows display language; you can pick one in settings.

## Use

- One line per limit: the bar is where you are; its faint extension is where you'll be at reset at your current pace. Colour only means trouble: amber when heading to 80 %+, red when you'll run out before the reset (the right column then shows how soon, ⚠).
- Drag the header to move it and its right edge to change the width; the height follows the content. It remembers where you left it.
- **▭** or double-click the header: compact mode, one line per account.
- **Ctrl+Alt+U**: click-through. The overlay dims and lets the mouse pass, so it can sit over your editor or a game.
- **Ctrl+Alt+H**: show / hide. The tray icon has the same, plus Quit.
- It doesn't appear over exclusive-fullscreen games; use borderless windowed.

## Build

Requirements: Node 18+, Rust (stable, MSVC), Visual Studio Build Tools with the C++ workload, WebView2 (built into Windows 11).

```powershell
npm install
npm run dev      # run
npm run build    # installer in src-tauri/target/release/bundle/nsis/
```

## Layout

```
ui/                          plain HTML/CSS/JS, no bundler
src-tauri/src/lib.rs         window, tray, shortcuts, commands
src-tauri/src/config.rs      accounts (JSON in %APPDATA%) + keys (Credential Manager)
src-tauri/src/web_session.rs plan sign-ins (claude.ai, chatgpt.com, opencode.ai, gemini.google.com)
src-tauri/src/providers/     Admin API spend (Anthropic, OpenAI), Antigravity CLI hook
src-tauri/capabilities/      what each window may call
```

## License

MIT
