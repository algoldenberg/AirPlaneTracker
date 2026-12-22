<div align="center">

# Florentin Planes

**A tiny airport board for your Windows, Mac or Linux desktop.**
When a plane flies low over Florentin, Tel Aviv, on its way to land, the board slides out and tells you who it is and where it came from.

<img src="desktop/docs/demo.gif" width="460" alt="The board slides out, the letters flip, and a click opens the details">

### [⬇ Download for Windows](https://github.com/algoldenberg/AirPlaneTracker/releases/latest/download/FlorentinPlanes-Setup.exe) &nbsp; · &nbsp; [⬇ Download for Mac](https://github.com/algoldenberg/AirPlaneTracker/releases/latest/download/FlorentinPlanes-Mac.zip) &nbsp; · &nbsp; [⬇ Download for Linux](https://github.com/algoldenberg/AirPlaneTracker/releases/latest/download/FlorentinPlanes-Linux.deb)

Windows 10 or 11 · macOS 11 or newer · Ubuntu, Mint, Debian and [other Linux](#linux) · free · tiny · [Русская версия](README.ru.md)

**[Install](#how-to-install)** · **[Use](#how-to-use-it)** · **[Questions](#questions)** · **[Privacy](#privacy)** · **[For developers](#for-developers)**

</div>

## What it shows

- **Flight** and **aircraft type**, with the airline's logo
- **Where it came from**: the city, not just the airport code
- **Altitude, speed, descent and heading**, updated while you watch
- **Tail number** and a button that opens the flight on Flightradar24

It uses very little memory, hides by itself and can live at any edge of the screen. Don't want to install anything? The same flights are on the website: **[roshpinaoverhead.online](https://roshpinaoverhead.online)**.

## How to install

You don't need to know anything about computers. It takes a couple of minutes.

**[I have Windows](#windows)** · **[I have a Mac](#mac)** · **[I have Linux](#linux)**

### Windows

**1.** Press **[Download for Windows](https://github.com/algoldenberg/AirPlaneTracker/releases/latest/download/FlorentinPlanes-Setup.exe)**. A file called `FlorentinPlanes-Setup.exe` lands in your Downloads folder.

> If the browser says the file "isn't commonly downloaded", open the list of downloads, find the file, press **⋯** next to it and choose **Keep**.

**2.** Double-click the file.

**3.** Windows will probably show a blue window. Press **More info**, then **Run anyway**.

<img src="desktop/docs/smartscreen.png" width="720" alt="First press More info, then Run anyway">

> **Why does it appear?** Windows shows it for new programs that don't have a paid digital signature yet. This one doesn't. The whole code is open in this repository. Only do this for a file you downloaded from this page.

**4.** Press **Finish**. The board slides out with `WAITING FOR PLANES`. Done!

From now on it starts by itself together with Windows.

### Mac

**1.** Press **[Download for Mac](https://github.com/algoldenberg/AirPlaneTracker/releases/latest/download/FlorentinPlanes-Mac.zip)**. `FlorentinPlanes-Mac.zip` lands in your Downloads folder.

**2.** Double-click it. The **Florentin Planes** app with a yellow plane appears next to it.

**3.** Drag the app into the **Applications** folder. This matters: from Downloads it can't start by itself.

**4.** Open **Applications** and double-click **Florentin Planes**. The Mac will say that it can't check the app. Press **Done** (or **Cancel**), not "Move to Trash".

**5.** Open the Apple menu **→ System Settings → Privacy & Security**, scroll down and press **Open Anyway** next to "Florentin Planes". Confirm with your password or fingerprint. Mac asks this again after each update.

> **Why?** Apple asks this about every app without a paid Apple signature. This one doesn't have it. The whole code is open in this repository. Only do this for a file you downloaded from this page.

The board slides out with `WAITING FOR PLANES`, and a small plane appears at the top of the screen, near the clock. Done!

### Linux

For 64-bit Intel and AMD computers.

**Ubuntu, Linux Mint, Debian and similar**

**1.** Press **[Download for Linux](https://github.com/algoldenberg/AirPlaneTracker/releases/latest/download/FlorentinPlanes-Linux.deb)**. `FlorentinPlanes-Linux.deb` lands in your Downloads folder.

**2.** Double-click it, press **Install** and enter your password.

> Nothing happens on double-click? Open the **Terminal** and paste this line:
> ```bash
> sudo apt install ~/Downloads/FlorentinPlanes-Linux.deb
> ```

**3.** Open the list of applications, find **Florentin Planes** and click it. The board slides out with `WAITING FOR PLANES`. Done!

From now on it starts by itself when you log in.

**Fedora, Arch, openSUSE and any other Linux**

Download **[FlorentinPlanes-Linux.tar.gz](https://github.com/algoldenberg/AirPlaneTracker/releases/latest/download/FlorentinPlanes-Linux.tar.gz)** and run this in the Terminal. No administrator password needed:

```bash
cd ~/Downloads
tar xzf FlorentinPlanes-Linux.tar.gz
./FlorentinPlanes/install.sh
```

## How to use it

You don't have to do anything. A plane comes, the board slides out for 10 seconds, then hides.

<img src="desktop/docs/desktop.png" width="720" alt="The board in the corner of the desktop">

**Want to see it right now?** Move the mouse to the top left corner of the screen and hold it there for a moment. If there is no plane, you will see this:

<img src="desktop/docs/waiting.png" width="720" alt="Waiting for planes">

### What you can press

<img src="desktop/docs/controls.png" width="720" alt="Parts of the board, numbered">

| | What it does |
|---|---|
| **1** | **Click the board** to open the details: city, airline, aircraft, altitude, speed. Click again to close them |
| **2** | Sound on or off |
| **3** | Hide the board |
| **4** | Pull this corner to make the board bigger or smaller. The mouse wheel does the same (on a Mac, two fingers on the trackpad) |
| **5** | Grab the board anywhere and **drag it to any edge of the screen**. It will live and hide there |

Buttons 2 and 3 appear when the mouse is over the board.

### Two styles

Classic flipping board or pixel retro, each with its own sounds.

<img src="desktop/docs/styles.png" width="720" alt="Split-flap and pixel styles">

### All the settings

**Windows:** find the little yellow plane near the clock (it may be hidden behind the **^** arrow) and click it with the **right** mouse button.<br>**Mac:** click the little plane at the top of the screen.<br>**Linux:** click the little yellow plane in the panel. No plane there? Some desktops, such as plain GNOME, hide these icons. Then right-click **Florentin Planes** in the list of applications: the main actions are there too.

| Menu | What it does |
|---|---|
| Last plane | Shows the last plane that flew over |
| Open live board | Opens the website with all flights |
| Style | Split-flap or pixel retro |
| Size | From 75% to 200% |
| Sound | Off, quiet, medium, loud |
| Reset size and position | Puts the board back in the top left corner |
| Pause notifications | The board stops popping up by itself |
| Start with Windows / Start at login | Start automatically or not |
| Check for updates | Looks for a new version |
| Quit | Closes the program |

## Questions

**Nothing is flying!**
The app watches just one place: the landing path over Florentin. Sometimes planes land from another side, and it can stay quiet for hours. Choose **Last plane** in the menu to check that everything works.

**I live somewhere else. Will it show my planes?**
No, only the ones over Florentin.

**Why question marks instead of a flight?**
Some planes, private and military ones for example, hide where they are going.

**How do I update?**
The board will say `UPDATE AVAILABLE`. Click it and download the new file. On Windows, just run it. On Mac, drag the new app to **Applications**, choose **Replace** and open it: the new version closes the old one by itself. If you are updating from 1.1.0 or older, first press the plane at the top of the screen and choose **Quit**. Your settings stay.

**How do I remove it?**
**Windows:** Settings → Apps → Installed apps → Florentin Planes → Uninstall.<br>**Mac:** turn off **Start at login** in the menu, choose **Quit**, then drag the app from Applications to the Trash.<br>**Linux:** `sudo apt remove florentin-planes`, or `./FlorentinPlanes/install.sh --remove` if you used the archive.

**My antivirus doesn't like it.**
That happens with new unsigned programs. If you are not sure, don't run it, and [tell me about it](https://github.com/algoldenberg/AirPlaneTracker/issues).

## Privacy

No accounts, no ads, no tracking. The app only talks to:

- `roshpinaoverhead.online` for the planes overhead;
- `raw.githubusercontent.com` for airline logos;
- `api.github.com` once a day, to see if there is a new version.

Like any website, these servers can see your IP address.

## For developers

This repository holds the whole project: the server that watches the sky, the website, the Telegram bot and the desktop app.

| Folder | What is inside |
|---|---|
| [`desktop/`](desktop) | Florentin Planes for Windows, Mac and Linux: Rust, no webview. [Build and release notes](desktop/DEVELOPMENT.md) (in Russian) |
| [`services/tracker`](services/tracker) | Polls Flightradar24 every 5 seconds and keeps flights in Redis (Python) |
| [`services/api`](services/api) | REST API (FastAPI) |
| [`services/bot`](services/bot) | Telegram bot |
| [`frontend/`](frontend) | The website, [roshpinaoverhead.online](https://roshpinaoverhead.online) (React) |
| [`nginx/`](nginx) | Reverse proxy settings |

<details>
<summary><b>Server architecture</b></summary>

```
┌─────────────┐     ┌───────┐     ┌─────────────┐     ┌──────────┐
│   tracker   │────▶│ Redis │────▶│     api     │────▶│ frontend │
│  (Python)   │     │       │     │  (FastAPI)  │     │  (React) │
└─────────────┘     └───────┘     └─────────────┘     └──────────┘
                                                              │
                                                       ┌──────────┐
                                                       │  nginx   │
                                                       │ (proxy)  │
                                                       └──────────┘
```

- **tracker** — polls FlightRadar24 every 5 seconds, saves flights to Redis
- **api** — FastAPI service, reads from Redis and exposes REST endpoints
- **frontend** — React app, production build served by nginx
- **redis** — message store between tracker and api
- **nginx** — reverse proxy, routes `/api/` to backend and `/` to frontend

Every push to `master` is deployed to the server by GitHub Actions.

</details>

<details>
<summary><b>Run the server yourself</b></summary>

#### Requirements
- Docker + Docker Compose

#### Run
```bash
docker-compose up --build
```

App will be available at `http://localhost:8080`  
API will be available at `http://localhost:8080/api`

</details>

<details>
<summary><b>API</b></summary>

| Method | URL | Description |
|--------|-----|-------------|
| GET | `/api/flights` | All current flights overhead |
| GET | `/api/flights/history` | All flights seen in last 24h |
| GET | `/api/flights/{id}` | Single flight by ID |
| GET | `/api/status` | Tracker status |

</details>

## Credits

Made by [Alex Goldenberg](https://github.com/algoldenberg). [MIT License](LICENSE).

Flight data comes through [FlightRadarAPI](https://github.com/JeanExtreme002/FlightRadarAPI), an unofficial library. Airline logos come from [airline-logos](https://github.com/Jxck-S/airline-logos) and belong to the airlines. This project is not affiliated with Flightradar24 or any airline. Board typeface: Barlow (SIL OFL).
