<p align="center">
  <img src="public/icon.svg" alt="Pocket Box icon" width="112" height="112" />
</p>

<h1 align="center">Pocket Box</h1>

<p align="center">
  Turn your phone or iPad into a wireless second screen: clock, weather, music controls and PowerPoint remote.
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

## What is Pocket Box?

Pocket Box turns your phone or iPad into a wireless second screen for your computer. While you work, it's a desk clock with the weather and music controls. When you present, it's a slide remote and speaker notes screen for PowerPoint.

You only install the app on your computer (macOS or Windows). Your phone or iPad **needs no app**: scan the QR code, enter the OTP and it runs in the browser.

## What it does for you

### Home screen and music

- **Everything at a glance.** A large clock, the date, the weather and your computer's battery on one screen. It looks best in landscape.
- **Control music on your computer.** See the title and cover art, seek, skip and change the volume without going back to the music window.
- **Switch screens with one tap.** The Dock at the bottom takes you to Home, Music, Present or Settings.

### Presenting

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
| **Connection** | Both devices on the same Wi-Fi, hotspot or USB cable. Only the weather and cover art need the internet |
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

- **macOS:** allow **Local Network** access so your phone can connect, control of **Microsoft PowerPoint** so the app can change slides, and control of your music app or browser if you want to control music. If macOS won't open the app, go to **System Settings → Privacy & Security → Open Anyway**.
- **Windows:** if SmartScreen shows a warning, choose **More info → Run anyway**. When Windows Defender Firewall asks, allow network access.

## Getting started

### 1. Connect your phone or iPad

1. On the computer, choose the network both devices share under **Network**.
2. Open the camera on your phone, scan the QR code and open the link.
3. Enter the 6-digit OTP that appears on the computer, then press **Connect**.

If you closed the OTP, press **Show OTP** on the computer. If your phone loses connection before the OTP is entered, the computer shows a new QR code after about 10 seconds so you can scan again. To disconnect every device, press **Disconnect device**.

**Don't want to enter an OTP every time?** On the computer, open **Extras**, turn on **Remember devices** and pair again. Next time, just open the page on your phone. Only use this with your own devices. To undo it, press **Forget device** in the same place.

### 2. Music and weather

Play something on your computer and the music card on your phone shows it.

- **macOS:** works with Spotify, Apple Music, and the YouTube, YouTube Music, Spotify, SoundCloud, Apple Music, TIDAL, Deezer, Bandcamp, Zing MP3 and NhacCuaTui websites in Chrome or Safari. To get cover art and seeking from a browser, turn on **Allow JavaScript from Apple Events**: in Chrome under **View → Developer**, in Safari under **Settings → Developer**.
- **Windows:** works with the apps and browsers that appear in the Windows media controls.

The weather follows your computer's location, so the first time it asks for **Location** access. If you don't allow it, the app guesses from your network and may show the wrong city. To choose another place, enter a city under **Extras** on the computer.

### 3. Present

Open your deck in PowerPoint and the app detects it on its own. You can also drag a `.pptx` file into the app window, or try the sample file in [`samples/`](samples). On your phone, choose **Present**. The Dock is hidden while you present to prevent accidental taps. Press the house icon at the top to bring it back.

| To | Do this |
| :--- | :--- |
| Change slides | Press **Back** / **Next** |
| Start or exit the slide show, or black out the screen | Use the two middle buttons at the bottom. Press and hold to see what each one does |
| Enlarge a slide | Tap its image. Swipe left / right to change slides, press **✕** to go back |
| Find a slide | Press the slide number, for example `02 / 04` |
| Set your speaking time | Press the timer and choose 5 to 60 minutes |
| Change the notes text size | Press the settings button at the top right |
| Change the theme or keep the screen on | Open the Dock and choose **Settings** |

With a keyboard attached to your iPad: `←` / `→` changes slides, `B` blacks out the screen and `/` searches.

When you close the window on the computer, the app keeps running in the menu bar (macOS) or system tray (Windows) so you stay connected. To close it completely, click that icon and choose **Quit Pocket Box**.

## If the venue Wi-Fi won't connect

Many public networks stop devices from seeing each other. Test before your talk, and have one of these ready:

- **Use a hotspot:** turn on Personal Hotspot on your phone, or Mobile Hotspot on Windows, and connect both devices to it.
- **Plug a cellular iPad into your Mac:** turn on Personal Hotspot on the iPad, then choose **Hotspot USB (iPhone / iPad)** in the app.
- **Plug a Wi-Fi iPad into your Mac:** open **System Settings → General → Sharing → Internet Sharing**, share to **iPad USB**, then choose **Hotspot / USB macOS** in the app.

After changing networks, create and scan a new QR code.

## Privacy and security

- Your presentation only travels between your computer and your device on the local network. The app needs no account and doesn't upload files to the internet.
- The weather does use the internet: the app gets the location from your computer's location service, rounds it to about 1 km and sends it to Open-Meteo for the forecast. On macOS, Apple provides the place name. Without location access, the app guesses from the IP address with ipwho.is. If you enter a city, the app uses only that city. It only asks while a phone is connected. Cover art is downloaded from the music service itself.
- To find what's playing in a browser on macOS, the app looks at the address and title of your tabs, and only reads the content of the music sites listed above. Chrome incognito windows are skipped.
- Each QR code works once and also needs an OTP. Remembered devices skip the OTP for 90 days and can be connected alongside another device. Remembering devices is off by default.
- The local connection uses HTTP and is **not encrypted**. For sensitive content, use your own hotspot instead of public Wi-Fi.

## Known limits

- Slides on the phone look close to the original but don't show animations. Charts and SmartArt appear as labeled boxes. The projected slides aren't affected.
- After editing in PowerPoint, save the file so your phone shows the changes.
- Unsaved decks and decks opened from OneDrive may show text only, without slide images or notes formatting.
- iPhone and iPad don't support timer vibration.
- The phone battery usually shows `--`, because browsers don't let web pages read it over HTTP.
- A remembered device is tied to your computer's address. If the computer gets a new address, scan the QR code and enter the OTP once more.

## Disclaimer

Pocket Box is made to support work, presentations, teaching and meetings. Before you download and use it, please note:

- **Please don't use the app for unlawful or improper purposes.** The author doesn't condone such use and isn't responsible for it. Examples include cheating in exams, controlling someone else's computer or viewing their presentation without permission, accessing networks or devices without authorization, and distributing content that breaks the law or infringes copyright.
- **You are responsible for how you use the app**, including the content you present and compliance with the law and the rules of your school, company or venue.
- **The app is provided "as is", without warranty of any kind.** To the extent permitted by law, the author and contributors are not liable for damages, data loss or disputes arising from use of the app, including when it is misused, or modified or redistributed by others.

These notes don't change your rights under the [MIT License](LICENSE).

## For developers

Pocket Box is written in Rust with [Tauri v2](https://tauri.app) and [Axum](https://github.com/tokio-rs/axum). The interface is plain HTML, CSS and JavaScript embedded in the app, so Node.js isn't needed. The app talks to PowerPoint through AppleEvents on macOS and COM Automation on Windows, reads music through AppleScript/JXA on macOS and GSMTC on Windows, and syncs with the phone over WebSocket.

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
    ├── Info.plist                  # Automation & Local Network permission text (macOS)
    ├── macos/                      # Permission text per system language (*.lproj)
    ├── icons/                      # .icns, .ico, PNG icons, tray-template.png & tray-windows.png
    ├── src/
    │   ├── lib.rs                  # Tauri app setup, tray / menu bar icon & server lifecycle
    │   ├── server.rs               # Box Core: Axum HTTP/WebSocket, pairing & module coordination
    │   ├── modules/                # presenter, media (macOS / Windows), weather, system_info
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

## Contributing

Feedback is welcome. You can [report a bug or suggest a feature](https://github.com/TinhLogic/pocket-presenter/issues), or read [CONTRIBUTING.en.md](CONTRIBUTING.en.md) to start sending pull requests.

## License

Pocket Box is released under the [MIT License](LICENSE). You're free to use, modify and redistribute it, as long as you keep the copyright notice and license text.
