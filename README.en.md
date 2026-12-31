<p align="center">
  <img src="public/icon.svg" alt="Pocket Box icon" width="112" height="112" />
</p>

<h1 align="center">Pocket Box</h1>

<p align="center">
  Turn your phone or iPad into a wireless second screen for your computer: clock, weather, music controls and PowerPoint remote.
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

<p align="center">
  <img src="docs/images/home-en.png" alt="Home screen in landscape: a large clock, the date and weather on the left, the music card on the right and the Dock at the bottom" height="300" />
  <img src="docs/images/phone-en.png" alt="Presenting screen in portrait: the current slide, the next slide, notes and slide buttons" height="300" />
</p>

> This page was automatically translated from Vietnamese by AI. If anything is unclear or differs, the [Vietnamese version](README.md) takes precedence.

## What is Pocket Box?

Got a phone or iPad sitting idle next to your computer? Pocket Box turns it into a second screen:

- **While you work:** a desk clock with the weather, your computer's battery and music controls.
- **While you present:** a slide remote and speaker notes screen for PowerPoint.

You only install the app on your computer (macOS or Windows). Your phone or iPad **needs no app**: scan the QR code, enter the OTP and it runs in the browser. The interface is available in English and Vietnamese.

## Features

### Home screen

- **Everything at a glance.** A large clock, the date, the weather, your computer's battery and what's playing.
- **Colors that follow the cover art.** Translucent glass cards float over a glow taken from the song you're listening to.
- **Three themes.** Soft dark for IPS screens, pure black for OLED screens and light for bright rooms.
- **Works in landscape and portrait**, from small phones to iPads.

### Music

<p align="center">
  <img src="docs/images/music-en.png" alt="Music screen: large cover art, song title, progress bar, 10-second skip buttons, track buttons and volume" width="640" />
</p>

- **Control the music on your computer from your phone.** Play, pause, change tracks, jump 10 seconds back or forward, or drag to any point.
- **Adjust your computer's volume** or mute it with one tap.
- **Works with many sources:** the Spotify and Apple Music apps, and music sites in your browser.

### PowerPoint

<p align="center">
  <img src="docs/images/presenting-en.png" alt="A talk in progress: the audience sees the slide on the projector, while you see that slide, the next one, your notes and a timer on your phone" width="640" />
</p>

- **Comfortable notes.** Large, adjustable text that keeps the bold words and lists you wrote.
- **See what's coming.** Tap a slide image to enlarge it, swipe to move on.
- **Change slides from anywhere in the room.** Your phone and computer stay in step, even when PowerPoint is behind another window.
- **Stay on time.** The timer turns yellow with 20% of your time left and red when you run over. Android phones also vibrate.
- **Black out the projector** with one button when you want everyone looking at you.
- **Find a slide fast** by number, title or notes.

## Requirements

| | What you need |
| :--- | :--- |
| **Computer** | macOS 12 or later, or Windows 10 / 11 (x64) |
| **Phone / iPad** | Safari on iPhone and iPad, or Chrome on Android |
| **Connection** | Both devices on the same Wi-Fi, hotspot or USB cable |
| **Internet** | Only for the weather and cover art. Presenting works offline |
| **PowerPoint** | Only for presenting. Without it, you can still open a `.pptx` file to view its slides and notes on your phone |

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

The app isn't code-signed, so your system may show a warning:

- **macOS:** if the app won't open, go to **System Settings → Privacy & Security → Open Anyway**.
- **Windows:** if SmartScreen shows a warning, choose **More info → Run anyway**. When Windows Defender Firewall asks, allow network access.

On macOS, the app asks for each permission when it needs it. Allow only the ones you use:

| macOS permission | Used to |
| :--- | :--- |
| **Local Network** | Connect to your phone. Required |
| **Automation** | Control PowerPoint, music apps and browsers |
| **Location Services** | Show the weather where you are |
| **Accessibility** | Play or change tracks in a browser when the JavaScript setting in [Music](#2-music) is off |

## Getting started

### 1. Connect your phone or iPad

<p align="center">
  <img src="docs/images/control-panel-en.png" alt="Control panel on the computer: the QR code, network picker, open file and slide show button" width="640" />
</p>

1. Open Pocket Box on your computer and choose the network both devices share under **Network**.
2. Open the camera on your phone, scan the QR code and open the link.
3. Enter the 6-digit OTP that appears on the computer, then press **Connect**.

If you closed the OTP, press **Show OTP** on the computer. To disconnect every device, press **Disconnect device**.

> **Don't want to enter an OTP every time?** On the computer, open **Extras**, turn on **Remember devices** and pair again. Next time, just open the page on your phone. Only use this with your own devices. To undo it, press **Forget device**.

Once connected, the Dock at the bottom takes you to **Home**, **Music**, **Present** and **Settings**. In **Settings** you can change the theme and notes text size, and keep the screen awake.

#### Go full screen, without the address bar

Add Pocket Box to your phone's Home Screen to open it like an app:

1. **iPhone, iPad:** in Safari, tap **Share → Add to Home Screen**. **Android:** in the Chrome menu, choose **Add to Home screen**.
2. Open Pocket Box from the new icon. If it asks you to connect, press **Show OTP on computer** and enter the 6 digits. There's no need to scan the QR code again.

If it says another device is connected, press **New QR code** on the computer and try again. On iPad and Android you can also try **Phone full screen** in **Settings**, but some browsers block it.

> **Using a Mac?** Before you scan the QR code, choose **Local hostname (.local)** under **Network**. The icon on your phone will keep working when your Mac's IP address changes.

### 2. Music

Play something on your computer and it appears on your phone.

| Computer | Supported sources |
| :--- | :--- |
| **macOS** | The Spotify and Apple Music apps. In Chrome or Safari: YouTube, YouTube Music, Spotify, SoundCloud, Apple Music, TIDAL, Deezer, Bandcamp, Zing MP3, NhacCuaTui |
| **Windows** | Apps and browsers that appear in the Windows media controls |

If you listen in a browser on macOS, turn on **Allow JavaScript from Apple Events** so you can seek and see the track length:

- **Chrome:** the **View → Developer** menu
- **Safari:** **Settings → Developer**

### 3. Weather

The weather follows your computer's location. Without **Location** access, it defaults to Ho Chi Minh City.

To see another place, open **Extras → Weather** on the computer, enter a city and press **Save**. Leave the field empty to go back to your computer's location.

### 4. Present

1. Open your deck in PowerPoint and the app detects it on its own. You can also drag a `.pptx` file into the app window, or try the sample file in [`samples/`](samples).
2. On your phone, choose **Present** in the Dock.

| To | Do this |
| :--- | :--- |
| Change slides | Press **Back** / **Next** |
| Black out the screen, or start or exit the slide show | Use the two middle buttons at the bottom. Press and hold to see what each one does |
| Enlarge a slide | Tap its image. Swipe left / right to change slides, press **✕** to go back |
| Find a slide | Press the slide number, for example `02 / 04` |
| Set your speaking time | Press the timer and choose 5 to 60 minutes |
| Change the notes text size | Press the settings button at the top right |
| Go back to Home | Press the house icon at the top left |

The Dock is hidden while you present to prevent accidental taps. With a keyboard attached to your iPad: `←` / `→` changes slides, `B` blacks out the screen and `/` searches.

### Quitting the app

When you close the window on the computer, the app keeps running in the menu bar (macOS) or system tray (Windows) so you stay connected. To close it completely, click that icon and choose **Quit Pocket Box**.

## If the venue Wi-Fi won't connect

Many public networks stop devices from seeing each other. Test before your talk, and have one of these ready:

- **Use a hotspot:** turn on Personal Hotspot on your phone, or Mobile Hotspot on Windows, and connect both devices to it.
- **Plug a cellular iPad into your Mac:** turn on Personal Hotspot on the iPad, then choose **Hotspot USB (iPhone / iPad)** in the app.
- **Plug a Wi-Fi iPad into your Mac:** open **System Settings → General → Sharing → Internet Sharing**, share to **iPad USB**, then choose **Hotspot / USB macOS** in the app.

After changing networks, create and scan a new QR code.

## Privacy and security

**Your data**

- The app needs no account. Your presentation only travels between your computer and phone on the local network, and is never uploaded to the internet.
- **Weather:** while a phone is connected, the app sends your computer's location, rounded to about 1 km, to [Open-Meteo](https://open-meteo.com) for the forecast. On macOS, Apple provides the place name. If you enter a city, the app uses only that city.
- **Browser music on macOS:** the app looks at the address and title of your tabs to find music sites, and only reads the content of the sites listed above. Chrome incognito windows are skipped. Cover art is downloaded from the music service itself.

**The connection**

- Each QR code works once. Whether you scan it or open the app from your Home Screen, a new device always needs the OTP shown on the computer.
- Remembering devices is off by default. Remembered devices skip the OTP for 90 days and can be connected alongside another device.
- The local connection uses HTTP and is **not encrypted**. For sensitive content, use your own hotspot instead of public Wi-Fi.

## Known limits

- **Slides on the phone** look close to the original but don't show animations. Charts and SmartArt appear as labeled boxes. The projected slides aren't affected.
- **After editing in PowerPoint**, save the file so your phone shows the changes. Unsaved decks and decks opened from OneDrive may show text only.
- **The phone battery** usually shows `--`, because browsers don't let web pages read it over HTTP.
- **iPhone and iPad** don't support timer vibration.
- **Remembered devices** are tied to your computer's network address. If the computer gets a new address, scan the QR code and enter the OTP once more. On a Mac, choose the **Local hostname (.local)** network when pairing to avoid this.
- **On Windows**, weather based on the computer's location doesn't show a place name.

## For developers

Pocket Box is written in Rust with [Tauri v2](https://tauri.app) and [Axum](https://github.com/tokio-rs/axum). The interface is plain HTML, CSS and JavaScript embedded in the app, so Node.js isn't needed. The computer and phone stay in sync over WebSocket.

| | macOS | Windows |
| :--- | :--- | :--- |
| **PowerPoint** | AppleEvents | COM Automation |
| **Music** | AppleScript / JXA | GSMTC |
| **Location** | CoreLocation | Windows.Devices.Geolocation |

```bash
make dev     # Run in development mode
make test    # Run the automated tests
make build   # Build Pocket Box.app into output/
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
├── output/                         # Pocket Box.app, .dmg and *-setup.exe after a build
├── public/                         # Static web UI (embedded in the Rust binary with include_bytes!)
│   ├── host.html / host.js         # Desktop control panel (Liquid Glass on macOS, dark UI on Windows)
│   ├── index.html                  # Phone / iPad UI
│   ├── app.js                      # Pairing, WebSocket connection & presenter screen
│   ├── box.js                      # Dock, home screen, music & weather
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
    ├── Info.plist                  # Automation, Local Network & Location permission text (macOS)
    ├── macos/                      # Permission text per system language (*.lproj)
    ├── icons/                      # .icns, .ico, PNG icons, tray-template.png & tray-windows.png
    ├── src/
    │   ├── lib.rs                  # Tauri app setup, tray / menu bar icon & server lifecycle
    │   ├── server.rs               # Box Core: Axum HTTP/WebSocket, pairing & module coordination
    │   ├── modules/                # presenter, media, weather, location, system_info
    │   ├── auth.rs                 # Single-use QR + 6-digit OTP pairing & remembered devices
    │   ├── settings.rs             # Stores preferences & remembered devices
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

## Disclaimer

Pocket Box is made to support work, presentations, teaching and meetings. Before you download and use it, please note:

- **Please don't use the app for unlawful or improper purposes.** The author doesn't condone such use and isn't responsible for it. Examples include cheating in exams, controlling someone else's computer or viewing their presentation without permission, accessing networks or devices without authorization, and distributing content that breaks the law or infringes copyright.
- **You are responsible for how you use the app**, including the content you present and compliance with the law and the rules of your school, company or venue.
- **The app is provided "as is", without warranty of any kind.** To the extent permitted by law, the author and contributors are not liable for damages, data loss or disputes arising from use of the app, including when it is misused, or modified or redistributed by others.

These notes don't change your rights under the [MIT License](LICENSE).

## Contributing

Feedback is welcome. You can [report a bug or suggest a feature](https://github.com/TinhLogic/pocket-presenter/issues), or read [CONTRIBUTING.en.md](CONTRIBUTING.en.md) to start sending pull requests.

## License

Pocket Box is released under the [MIT License](LICENSE). You're free to use, modify and redistribute it, as long as you keep the copyright notice and license text.
