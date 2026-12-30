<p align="center">
  <img src="public/icon.svg" alt="Pocket Presenter icon" width="128" height="128" />
</p>

<h1 align="center">Pocket Presenter</h1>

<p align="center">
  <a href="README.md">Tiếng Việt</a> | <b>English</b>
</p>

> This page was automatically translated from Vietnamese by AI. If anything is unclear or differs, the [Vietnamese version](README.md) takes precedence.

A wireless slide remote and Presenter View that connects your phone or **iPad** to **macOS / Windows**. It is written **entirely in Rust (`Tauri v2` + `Axum`)** and ships as a single desktop + system tray / menu bar app (`Pocket Presenter.app` on macOS, a `-setup.exe` installer on Windows). You don't need a terminal or Node.js to use it.

The desktop control panel uses a dark interface (**Liquid Glass** / **Vibrancy** on macOS, a matching dark UI on Windows). The phone and tablet interface keeps a black or near-black background (**OLED black `#000000`** on iPhone, **soft IPS dark `#111316`** on Android / iPad), so the screen doesn't light up the presenter's face in a dark room.

---

## Highlights

- **Standalone desktop app (macOS menu bar & Windows system tray)**: Double-click `Pocket Presenter` to start both the LAN server (port `4321` by default, or a free port if that one is busy) and the control window. Closing the window only hides it to the **menu bar** (macOS) or **system tray** (Windows), so your connection survives mid-talk. From there you can reopen the control panel, create a new QR code, pause or resume the server, or quit.
- **Two-step pairing (single-use QR + 6-digit OTP)**:
  - The QR code locks after the first scan (`410 Gone` for any other device that scans it).
  - After a valid scan, the computer shows a **6-digit OTP**. It is valid for 5 minutes. Five wrong attempts lock that IP for 60 seconds, and 10 wrong attempts in total replace the QR + OTP pair.
  - **Only one device session is active** at a time (12-hour lifetime, `HttpOnly; SameSite=Strict` cookie, WebSocket Origin check against CSWSH).
- **Two-way sync with Microsoft PowerPoint (macOS & Windows)**: Uses native AppleEvents (`osascript`) on macOS and COM Automation (`PowerPoint.Application`) on Windows. Slides change even when PowerPoint isn't focused, such as during a Zoom / Google Meet call, and the notes on your device follow when you change slides on the computer.
- **Works with standalone `.pptx` files**: Drag a `.pptx` file into the app to read its titles, main content, speaker notes and slide visuals without opening PowerPoint, or press **Open & present full screen**.
- **Near-original slides on your phone / iPad**: The app renders slides from the `.pptx` file (backgrounds, shapes, pictures, tables, text, theme colors) to SVG, with no image export from PowerPoint. Tap a slide to enlarge it to full screen.
  - Native PowerPoint charts and SmartArt appear only as labeled boxes. Animations aren't shown, and fonts missing from the device are replaced with system fonts.
  - When syncing live with PowerPoint, **save the file** for new edits to appear on the device. If the file can't be found on the computer or can't be rendered, the app shows a text-only preview.
- **Keeps the screen awake on iOS Safari and Android Chrome**: Combines the `Screen Wake Lock API` with a silent `1.5 KB` video (`/keepawake.mp4`, with `206 Partial Content` support) that starts on your first tap over LAN HTTP.
- **English and Vietnamese interface**: The desktop app follows your operating system's language and has a switch in the control panel. Phones and iPads follow their own browser language. Any language other than Vietnamese shows English.
- **Phones and tablets optimized for presenting**:

| Device | Size & panel | CSS viewport | Automatic adjustments |
| :--- | :--- | :--- | :--- |
| **Sony Xperia XZ2** | 5.7" IPS LCD (18:9, `1080×2160`) | `360 × 720 pt` (`@3x`) | **Soft IPS dark (`#111316`)** background, reduced text glare, `Vibration API` haptics, native Fullscreen API |
| **iPhone 15** | 6.1" Super Retina XDR OLED (19.5:9, `1179×2556`) | `393 × 852 pt` (`@3x`) | **OLED black (`#000000`)** background, safe-area padding on all four sides for the **Dynamic Island & Home Indicator**, **Taptic Engine** haptics (iOS 18+) |
| **iPhone 17 Pro** | 6.3" Super Retina XDR OLED 120Hz (19.5:9, `1206×2622`) | `402 × 874 pt` (`@3x`) | **OLED black (`#000000`)** background, roomier layout for the `874 pt` height, safe-area padding in portrait and landscape, **Taptic Engine** haptics |
| **iPad Gen 11 (A16)** | 11" Liquid Retina IPS LCD (`2360×1640`, 264 ppi) | `820 × 1180 pt` (portrait) / `1180 × 820 pt` (landscape, `@2x`) | Detects iPadOS Safari (`Macintosh` + multi-touch), **soft IPS dark (`#111316`)** background, two-column landscape layout for the podium, `24 px` default notes size, hardware keyboard shortcuts (`←`/`→`, `B`, `/`, `Cmd+K`), LAN keep-awake |

---

## Requirements

- **Operating system**:
  - **macOS 12.0 or later** (uses Liquid Glass on macOS 26+ and falls back to `hudWindow` blur on macOS 12–15).
  - **Windows 10 / 11 (x64)** with Microsoft Edge WebView2 (included with Windows 11; the NSIS installer adds it if missing).
- **Live presenting**: **Microsoft PowerPoint** (optional; without it, you can drag a `.pptx` file straight into the app).
- **System permissions (first launch)**:
  - **macOS**: **Local Network** (so devices on your network can connect) and **Automation (`Microsoft PowerPoint`)**.
  - **Windows**: Allow `Pocket Presenter` on Private/Public networks when **Windows Defender Firewall** asks. The `.exe` installer isn't code-signed, so **Windows SmartScreen** may appear; choose *More info -> Run anyway*.
- **Building from source**: Requires **Rust / Cargo** and **Tauri CLI v2** (`cargo tauri`). To cross-compile the Windows `.exe` installer from macOS, you also need `brew install llvm nsis`, `rustup target add x86_64-pc-windows-msvc` and `cargo install --locked cargo-xwin`.

---

## Installation

### Option 1: Prebuilt app (`.app` / `.dmg` / `-setup.exe`)

**On macOS:**
1. Get the app from the `output/` folder (`Pocket Presenter.app` or the `.dmg` file).
2. Drag **`Pocket Presenter.app`** into **`Applications`** (`/Applications`).
3. Open it from Launchpad, Applications or Spotlight.
   > **macOS Gatekeeper**: If the app isn't signed with an Apple Developer ID and macOS says it can't verify the developer on first launch, right-click `Pocket Presenter.app` and choose **Open** (or go to **System Settings -> Privacy & Security -> Open Anyway**).

**On Windows 10 / 11 (x64):**
1. Run `Pocket Presenter_0.1.0_x64-setup.exe` from the `output/` folder.
2. If Windows SmartScreen warns that the app isn't signed, choose **More info -> Run anyway**.
3. When Windows Defender Firewall asks for network access on first launch, allow it so your phone / iPad can reach the computer over Wi-Fi or a hotspot.

### Option 2: Build and install from source

```bash
# 1. Get the source
git clone https://github.com/TinhLogic/pocket-presenter.git
cd pocket-presenter

# 2. Run the automated tests
make test

# 3. Build Pocket Presenter.app into ./output/ and install it to /Applications
make install
```

Other `Makefile` commands:

```bash
make build   # Build Pocket Presenter.app into ./output/ only
make dmg     # Build both Pocket Presenter.app and the .dmg installer into ./output/
make exe     # Cross-compile the Windows NSIS installer (*-setup.exe) from macOS into ./output/
make dev     # Run in development mode (cargo tauri dev)
make clean   # Remove output/ and the build cache in src-tauri/target/
```

---

## How to use

### Step 1: Open the app and prepare your presentation

1. Open **`Pocket Presenter`** on macOS or Windows. The control window opens and an icon appears in the **menu bar** / **system tray**.
2. Choose where your presentation comes from:
   - **Live sync**: Open your deck in **Microsoft PowerPoint**. The app detects it and syncs both ways (AppleEvents on macOS, COM Automation on Windows).
   - **Standalone file**: Drag a `.pptx` file onto the drop zone in the control panel (or click to pick one). When you're ready, press **Open & present full screen** or **Present in a window**.
3. To change the desktop app's language, press **Tiếng Việt** / **English** at the top right of the control panel. Your choice is remembered and doesn't affect your phone / iPad.
4. Press **ⓘ** next to the language buttons to see the app version, open the source code or report a problem on GitHub.

### Step 2: Connect your phone / iPad with the QR code and OTP

1. Under **Network** in the desktop app, choose the network your device shares with the computer: **Main Wi-Fi / LAN**, **Hotspot / USB macOS**, **Hotspot Windows** or **Hotspot USB (iPhone / iPad)**.
2. Scan the **QR code** on the computer with the built-in camera on your iPhone, iPad Gen 11 or Android device, then open the link.
3. Right after the scan, the computer shows a **6-digit OTP** (valid for 5 minutes). Enter it on your device and press **Connect**.
   - If the keyboard doesn't appear, tap the screen once (iOS and Android don't let web pages open the keyboard on their own).
   - If you closed the OTP dialog, press **Show OTP on the computer again** on your device, or **Show OTP** in the desktop app.
   - To disconnect the current device and pair another one, press **End current session** / **Create new QR code**. The latter is also in the **menu bar** / **system tray** menu.

### Step 3: Control your slides from the phone / iPad

- **Top toolbar**:
  - **Slide number (`01 / 01`)**: Opens the full slide list, with quick search by number, title or notes (shortcuts: `/`, or `Cmd+K` / `Ctrl+K`).
  - **Timer (`00:00`)**: Start, pause or reset your speaking time and choose a target length (`5`–`60 minutes`). The timer turns yellow when `20%` of the time is left and red when you run over, with a vibration at each point on Android (Safari on iPhone / iPad doesn't support timed vibration).
  - **Show / hide slide previews**: Collapses the current and next slide previews to leave more room for speaker notes.
  - **Settings**: Change the notes text size (`16–36 px`), switch the theme (**Soft dark (IPS)** / **Black (OLED)** / **Light (Meeting room)**), turn on keep-awake manually, and start or stop the PowerPoint slide show.
- **Enlarged slide view**: Tap a slide image to view it full screen. Portrait shows the current and next slides; landscape gives nearly the whole screen to the current slide. You can still change slides while enlarged, using the buttons or by swiping left / right. Press **✕** (or `Esc`) to return to your notes.
- **Thumb bar at the bottom**:
  - **Back / Next**: Change slides, with light haptic feedback and instant sync over WebSocket.
  - **Black screen** & **full-screen slide show** (the two middle buttons): Black out the projector, or start / exit the slide show. Press and hold to see what each button does.

### Presenting at a venue (Wi-Fi with client isolation)

Many public and venue Wi-Fi networks stop devices on the same network from seeing each other. In that case:

- **Wireless (iPhone, iPad & Android)**: Turn on **Personal Hotspot** on your phone (or a cellular iPad), or **Mobile Hotspot** on Windows, and connect your devices to it. Then choose the matching network (**Main Wi-Fi / LAN** or **Hotspot Windows**) under **Network** and scan the QR code.
- **Wired over USB-C with iPad Gen 11**:
  - **Wi-Fi + Cellular iPad Gen 11**: Connect it to your MacBook with a USB-C cable, turn on **Personal Hotspot** on the iPad, choose **Hotspot USB (iPhone / iPad)** in the Mac app and scan the QR code.
  - **Wi-Fi iPad Gen 11**: Connect it to your MacBook with a USB-C cable, open **System Settings -> General -> Sharing -> Internet Sharing**, share to **iPad USB** and turn on Internet Sharing. Then choose **Hotspot / USB macOS** in the Mac app and scan the QR code.

---

## Project structure

```text
pocket-presenter/
├── Makefile                        # Builds .app/.dmg/.exe (cargo-xwin), macOS install, dev & test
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
    │   ├── pptx_parser.rs          # Extracts slides + speaker notes from .pptx
    │   ├── slide_render.rs         # Renders .pptx slides to near-original SVG
    │   ├── slide_svg.rs            # Text-only preview, used when a slide can't be rendered
    │   ├── i18n.rs                 # Language selection & Rust-side strings (tray, errors, labels)
    │   ├── network.rs              # Detects LAN / Wi-Fi / hotspot / VPN interfaces (macOS & Windows)
    │   └── types.rs                # Data types shared by the server, bridge and client
    └── tests/
        └── presenter_test.rs       # Integration tests (2FA IP/TTL, WS, Range 206, parser, rendering, UI)
```

---

## Contributing

See [CONTRIBUTING.en.md](CONTRIBUTING.en.md) for how to report bugs, run the project locally and send pull requests.
