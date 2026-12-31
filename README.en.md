<p align="center">
  <img src="public/icon.svg" alt="Pocket Presenter icon" width="112" height="112" />
</p>

<h1 align="center">Pocket Presenter</h1>

<p align="center">
  Turn your phone or iPad into a slide remote and speaker notes screen for PowerPoint.
</p>

<p align="center">
  <a href="README.md">Tiếng Việt</a> | <b>English</b>
</p>

<p align="center">
  <a href="#installation"><img src="https://img.shields.io/badge/INSTALL%20ON-MACOS-2F3B49?style=for-the-badge" alt="Install on macOS" /></a>
  <a href="#installation"><img src="https://img.shields.io/badge/INSTALL%20ON-WINDOWS-0078D6?style=for-the-badge" alt="Install on Windows" /></a>
</p>

<p align="center">
  <a href="src-tauri/Cargo.toml"><img src="https://img.shields.io/badge/version-v0.1.0-fe7d37" alt="Version v0.1.0" /></a>
  <a href="#for-developers"><img src="https://img.shields.io/badge/macOS%20%C2%B7%20Windows-Rust%20%C2%B7%20Tauri%20v2-CE422B" alt="macOS · Windows - Rust · Tauri v2" /></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/iOS%20%C2%B7%20iPadOS%20%C2%B7%20Android-Web%20Browser-2ea44f" alt="iOS · iPadOS · Android - Web Browser" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-007ec6" alt="MIT License" /></a>
</p>

<table>
  <tbody>
    <tr>
      <td nowrap><img src="docs/images/control-panel-en.png" alt="Control panel on the computer: QR code to connect, the open file and the present buttons" width="588" />&nbsp;&nbsp;<img src="docs/images/presenting-en.png" alt="Illustration of a talk: the audience sees the slide on the big screen, while you see that slide plus the next one, your notes and a timer on your phone" width="676" />&nbsp;&nbsp;<img src="docs/images/phone-en.png" alt="Phone screen: current slide, next slide, large speaker notes and slide buttons" width="187" /></td>
    </tr>
  </tbody>
</table>

> This page was automatically translated from Vietnamese by AI. If anything is unclear or differs, the [Vietnamese version](README.md) takes precedence.

## What is Pocket Presenter?

When you present, your audience watches the slides while you need to see your notes. Pocket Presenter puts those notes on your phone or iPad, along with slide buttons and a timer. You can step away from the computer, move around and talk to people, and still know where you are in your talk.

You only install the app on your computer (macOS or Windows). Your phone or iPad **needs no app**: scan the QR code, enter the OTP and it runs in the browser.

It's a good fit if you:

- Teach, give reports, defend a thesis or speak to a large room
- Meet over Zoom or Google Meet and want your notes off the shared screen
- Need a slide remote but don't want to buy another gadget

## What it does for you

- **Comfortable notes.** Large, adjustable text that keeps the bold words and lists you wrote in PowerPoint.
- **See what's coming.** The current and next slides sit side by side. Tap to enlarge, swipe to move on.
- **Change slides from anywhere in the room.** Use your phone or the computer. They stay in step, even when PowerPoint is behind another window.
- **Stay on time.** The timer turns yellow with 20% of your time left and red when you run over. Android phones also vibrate, so you don't have to look down.
- **Bring attention back to you.** One button blacks out the projector. Press it again to carry on.
- **Find a slide fast.** When someone asks about an earlier point, search by number, title or notes and jump straight there.
- **Easy on the eyes in dark rooms.** The dark background doesn't light up your face, and the screen stays on while you speak.

The interface is available in English and Vietnamese.

## Requirements

| | What you need |
| :--- | :--- |
| **Computer** | macOS 12 or later, or Windows 10 / 11 (x64) |
| **Phone / iPad** | The built-in browser: Safari on iPhone and iPad, or Chrome on Android |
| **Connection** | Both devices on the same Wi-Fi, hotspot or USB cable. No internet needed |
| **PowerPoint** | Needed to present. Without it, you can still drop a `.pptx` file into the app to view its slides and notes on your phone |

## Installation

There is no prebuilt installer yet, so you need to build the app from source (the steps below run on a Mac). This requires [Rust](https://www.rust-lang.org/tools/install) and the Tauri CLI:

```bash
cargo install tauri-cli --version "^2" --locked
```

**macOS**: get the source, build it and install it to Applications:

```bash
git clone https://github.com/TinhLogic/pocket-presenter.git
cd pocket-presenter
make install
```

**Windows**: create the installer on a Mac, then copy the `-setup.exe` file from `output/` to your Windows computer and run it:

```bash
brew install llvm nsis
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-xwin
make exe
```

### First launch

The app isn't code-signed, so your system may ask for confirmation. Allow the following so it can work:

- **macOS:** allow **Local Network** access so your phone can connect, and control of **Microsoft PowerPoint** so the app can change slides. If macOS won't open the app, go to **System Settings → Privacy & Security → Open Anyway**.
- **Windows:** if SmartScreen shows a warning, choose **More info → Run anyway**. When Windows Defender Firewall asks, allow network access.

## Getting started

### 1. Open your presentation

Open Pocket Presenter, then open your deck in PowerPoint. The app detects it on its own. You can also drag a `.pptx` file into the app window.

For a quick try, use the sample file in [`samples/`](samples).

### 2. Connect your phone or iPad

1. On the computer, choose the network both devices share under **Network**.
2. Open the camera on your phone, scan the QR code and open the link.
3. Enter the 6-digit OTP that appears on the computer, then press **Connect**.

If you closed the OTP, press **Show OTP** on the computer. If your phone loses connection before the OTP is entered, the computer shows a new QR code after about 10 seconds so you can scan again. To switch to another device, press **End current session**.

### 3. Present

| To | Do this |
| :--- | :--- |
| Change slides | Press **Back** / **Next** |
| Start or exit the slide show, or black out the screen | Use the two middle buttons at the bottom. Press and hold to see what each one does |
| Enlarge a slide | Tap its image. Swipe left / right to change slides, press **✕** to go back |
| Find a slide | Press the slide number, for example `02 / 04` |
| Set your speaking time | Press the timer and choose 5 to 60 minutes |
| Change text size or theme | Press the settings button at the top right |

With a keyboard attached to your iPad: `←` / `→` changes slides, `B` blacks out the screen and `/` searches.

When you close the window on the computer, the app keeps running in the menu bar (macOS) or system tray (Windows) so you stay connected. To close it completely, click that icon and choose **Quit Pocket Presenter**.

## If the venue Wi-Fi won't connect

Many public networks stop devices from seeing each other. Test before your talk, and have one of these ready:

- **Use a hotspot:** turn on Personal Hotspot on your phone, or Mobile Hotspot on Windows, and connect both devices to it.
- **Plug a cellular iPad into your Mac:** turn on Personal Hotspot on the iPad, then choose **Hotspot USB (iPhone / iPad)** in the app.
- **Plug a Wi-Fi iPad into your Mac:** open **System Settings → General → Sharing → Internet Sharing**, share to **iPad USB**, then choose **Hotspot / USB macOS** in the app.

After changing networks, create and scan a new QR code.

## Privacy and security

- Your presentation only travels between your computer and your device on the local network. The app needs no account and doesn't upload files to the internet.
- Each QR code works once and also needs an OTP. Only one device can be in control at a time.
- The local connection uses HTTP and is **not encrypted**. For sensitive content, use your own hotspot instead of public Wi-Fi.

## Known limits

- Slides on the phone look close to the original but don't show animations. Charts and SmartArt appear as labeled boxes. The projected slides aren't affected.
- After editing in PowerPoint, save the file so your phone shows the changes.
- Unsaved decks and decks opened from OneDrive may show text only, without slide images or notes formatting.
- iPhone and iPad don't support timer vibration.

## Disclaimer

Pocket Presenter is made to support presentations, teaching and meetings. Before you download and use it, please note:

- **Please don't use the app for unlawful or improper purposes.** The author doesn't condone such use and isn't responsible for it. Examples include cheating in exams, controlling someone else's computer or viewing their presentation without permission, accessing networks or devices without authorization, and distributing content that breaks the law or infringes copyright.
- **You are responsible for how you use the app**, including the content you present and compliance with the law and the rules of your school, company or venue.
- **The app is provided "as is", without warranty of any kind.** To the extent permitted by law, the author and contributors are not liable for damages, data loss or disputes arising from use of the app, including when it is misused, or modified or redistributed by others.

These notes don't change your rights under the [MIT License](LICENSE).

## For developers

Pocket Presenter is written in Rust with [Tauri v2](https://tauri.app) and [Axum](https://github.com/tokio-rs/axum). The interface is plain HTML, CSS and JavaScript embedded in the app, so Node.js isn't needed. The app talks to PowerPoint through AppleEvents on macOS and COM Automation on Windows, and syncs with the phone over WebSocket.

```bash
make dev     # Run in development mode
make test    # Run the automated tests
make build   # Build Pocket Presenter.app into output/
make dmg     # Also build the .dmg installer
make exe     # Create the Windows installer from macOS
make clean   # Remove output/ and the build cache
```

<details>
<summary>Project structure</summary>

```text
pocket-presenter/
├── Makefile                        # Builds .app/.dmg/.exe (cargo-xwin), macOS install, dev & test
├── docs/images/                    # Screenshots used in the READMEs
├── output/                         # Pocket Presenter.app, .dmg and *-setup.exe after a build
├── public/                         # Static web UI (embedded in the Rust binary with include_bytes!)
│   ├── host.html / host.js         # Desktop control panel (Liquid Glass on macOS, dark UI on Windows)
│   ├── index.html / app.js         # Remote control & speaker notes UI for phone / iPad
│   ├── i18n.js                     # Vietnamese -> English table for both UIs above
│   ├── styles.css                  # IPS / OLED / Light themes, desktop & tablet layouts
│   ├── icon.svg                    # Vector icon for browsers & PWA
│   ├── favicon-32x32.png           # 32×32 PNG favicon for browser tabs
│   ├── apple-touch-icon.png        # iOS / iPadOS home screen icon (180×180)
│   ├── icon-192.png / icon-512.png # Android PWA icon set (any & maskable)
│   ├── manifest.webmanifest        # Standalone PWA settings
│   └── keepawake.mp4               # Silent 1.5 KB video that keeps the screen on over LAN HTTP
├── samples/                        # Sample .pptx file for quick testing
└── src-tauri/
    ├── tauri.conf.json             # Shared Tauri v2 config, bundle icons & Windows NSIS
    ├── tauri.macos.conf.json       # macOS-only Liquid Glass / Overlay window config
    ├── tauri.windows.conf.json     # Windows 10/11-only dark window config
    ├── Info.plist                  # Automation (PowerPoint) & Local Network permission text (macOS)
    ├── macos/                      # Permission text per system language (*.lproj)
    ├── icons/                      # .icns, .ico, PNG icons, tray-template.png & tray-windows.png
    ├── src/
    │   ├── lib.rs                  # Tauri app setup, tray / menu bar icon & server lifecycle
    │   ├── server.rs               # Axum HTTP/WebSocket server & static assets
    │   ├── auth.rs                 # Two-step pairing: single-use QR + 6-digit OTP (IP-bound, TTL)
    │   ├── powerpoint_bridge.rs    # Two-way PowerPoint bridge (AppleEvents macOS & COM Windows)
    │   ├── powershell_worker.rs    # Shared PowerShell process that talks to PowerPoint (Windows)
    │   ├── pptx_parser.rs          # Extracts slides + speaker notes from .pptx
    │   ├── slide_render.rs         # Renders .pptx slides to near-original SVG
    │   ├── slide_svg.rs            # Text-only preview, used when a slide can't be rendered
    │   ├── i18n.rs                 # Language selection & Rust-side strings (tray, errors, labels)
    │   ├── network.rs              # Detects LAN / Wi-Fi / hotspot / VPN interfaces (macOS & Windows)
    │   └── types.rs                # Data types shared by the server, bridge and client
    └── tests/
        └── presenter_test.rs       # Integration tests (2FA IP/TTL, WS, Range 206, parser, rendering, UI)
```

</details>

## Contributing

Feedback is welcome. You can [report a bug or suggest a feature](https://github.com/TinhLogic/pocket-presenter/issues), or read [CONTRIBUTING.en.md](CONTRIBUTING.en.md) to start sending pull requests.

## License

Pocket Presenter is released under the [MIT License](LICENSE). You're free to use, modify and redistribute it, as long as you keep the copyright notice and license text.
