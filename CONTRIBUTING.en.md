<h1 align="center">Contributing to Pocket Box</h1>

<p align="center">
  <a href="CONTRIBUTING.md">Tiếng Việt</a> | <b>English</b>
</p>

> This page was automatically translated from Vietnamese by AI. If anything is unclear or differs, the [Vietnamese version](CONTRIBUTING.md) takes precedence.

Thanks for your interest. This guide explains how to report bugs, run the project locally and send changes.

For features, system requirements and the folder structure, see [README.en.md](README.en.md).

## Reporting bugs and suggesting features

Before opening an issue, check whether someone has already reported it. For bugs, please include:

- Your computer's operating system (macOS / Windows, with version) and your PowerPoint version if you use it
- The device and browser on your phone / iPad
- The network type: Wi-Fi, hotspot or USB
- Steps to reproduce, what you expected and what actually happened
- Screenshots; if a slide looks wrong, add the slide number and a small `.pptx` file that reproduces the problem

Don't attach presentations with private content, or QR codes and OTPs that are still valid.

**Security issues** (bypassing the QR/OTP, taking over a session, reading slides without pairing, and so on): don't post exploit details publicly. Contact the repo owner privately first.

## Setting up

1. Install **Rust / Cargo** (stable) and **Tauri CLI v2**:

   ```bash
   cargo install tauri-cli --version "^2" --locked
   ```

2. Get the source, run the tests, then open the app in development mode:

   ```bash
   git clone https://github.com/TinhLogic/pocket-presenter.git
   cd pocket-presenter
   make test
   make dev
   ```

You don't need Node.js. To build the Windows installer from macOS (`make exe`), see **Installation** in the README.

## What to know before changing code

- **The UI is embedded in the app.** Files in `public/` are compiled into the binary with `include_bytes!`, so you need to rebuild to see changes. New files must be declared and given a route in `src-tauri/src/server.rs`.
- **The UI is plain HTML/CSS/JS**, with no framework or build step. The CSP only allows scripts from the app itself, so don't use inline scripts or CDNs.
- **The app runs on both macOS and Windows.** Put platform-specific code behind `#[cfg(target_os = "...")]`. In shared UI text, say "máy tính" (computer), not "máy Mac" (Mac).
- **UI text needs both Vietnamese and English.** Write the Vietnamese directly in the HTML/JS (in JS, wrap it in `t('…')` and use `{name}` for the parts that change), then add the English to `public/i18n.js`. Text produced by Rust goes in `src-tauri/src/i18n.rs`. `make test` fails if a translation is missing. If you only write one of the two languages, say so in your pull request and ask for help with the other.
- **Treat `.pptx` data as untrusted.** Escape every string that goes into SVG/HTML, and limit sizes when reading files.
- **Don't loosen authentication** (single-use QR, OTP, IP binding, one device session, Origin check) without discussing it in an issue first.

## Testing

Run this before sending changes:

```bash
make test
```

- When you fix a bug or add logic, add a test to `src-tauri/tests/presenter_test.rs`. Tests must not depend on PowerPoint: set `enable_powerpoint_polling: false`, `enable_live_modules: false` and use `port: 0`.
- Automated tests can't check the on-screen keyboard, Safari or real PowerPoint. If your change affects any of these, test it by hand and say in the pull request which devices you used:
  - Scan the QR code, enter the OTP, then drop the network and reconnect
  - Change slides from both the phone and PowerPoint
  - Enlarge a slide in portrait and landscape
  - The soft dark, black and light themes

## Branches and commits

Branch from the latest `main` and name the branch `<type>/<short-description>`, for example `fix/otp-keyboard-ios`.

Commits follow [Conventional Commits](https://www.conventionalcommits.org/), are written in English and don't need a ticket code:

```text
fix: open otp keyboard on first tap after qr scan

iOS and Android only show the virtual keyboard when focus happens inside a user gesture.

- Blur then refocus the OTP input on tap when the keyboard is not open yet
- Extend the tap area to the whole OTP overlay, excluding buttons
```

- `type` is one of: `feat`, `fix`, `refactor`, `docs`, `style`, `test`, `chore`, `perf`
- Keep the first line to 50 characters or fewer, with no period at the end
- In the body, give the reason first, then the changes; wrap lines at 100 characters
- One purpose per commit; keep `refactor` separate from `feat` and `fix`
- Don't commit `output/`, `src-tauri/target/`, secrets or personal presentations

## Sending a pull request

1. For large changes, open an issue first to discuss the approach.
2. Keep the pull request small and focused on one goal.
3. Describe the problem, your solution and how you tested it. For UI changes, include before and after screenshots.
4. Update both `README.md` and `README.en.md` if you change installation, usage or the app's limitations. If you change the contribution process, update both `CONTRIBUTING.md` and `CONTRIBUTING.en.md`.
