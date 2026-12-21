<div align="center">

# Florentin Planes

**A tiny airport board for your Windows desktop.**
When a plane flies low over Florentin, Tel Aviv, on its way to land, the board slides out and tells you who it is and where it came from.

<img src="docs/demo.gif" width="460" alt="The board slides out, the letters flip, and a click opens the details">

### [⬇ Download for Windows](https://github.com/algoldenberg/AirPlaneTracker/releases/latest/download/FlorentinPlanes-Setup.exe)

Windows 10 or 11 · free · under 1 MB · [Русская версия](README.ru.md)

</div>

## How to install

You don't need to know anything about computers. It takes about a minute.

**1.** Press **[Download for Windows](https://github.com/algoldenberg/AirPlaneTracker/releases/latest/download/FlorentinPlanes-Setup.exe)**. A file called `FlorentinPlanes-Setup.exe` lands in your Downloads folder.

> If the browser says the file "isn't commonly downloaded", open the list of downloads, find the file, press **⋯** next to it and choose **Keep**.

**2.** Double-click the file.

**3.** Windows will probably show a blue window. Press **More info**, then **Run anyway**.

<img src="docs/smartscreen.png" width="720" alt="First press More info, then Run anyway">

> **Why does it appear?** Windows shows it for new programs that don't have a paid digital signature yet. This one doesn't. The whole code is open in this repository. Only do this for a file you downloaded from this page.

**4.** Press **Finish**. The board slides out with `WAITING FOR PLANES`. Done!

From now on it starts by itself together with Windows.

## How to use it

You don't have to do anything. A plane comes, the board slides out for 10 seconds, then hides.

<img src="docs/desktop.png" width="720" alt="The board in the corner of the desktop">

**Want to see it right now?** Move the mouse to the top left corner of the desktop and hold it there for a moment. If there is no plane, you will see this:

<img src="docs/waiting.png" width="720" alt="Waiting for planes">

### What you can press

<img src="docs/controls.png" width="720" alt="Parts of the board, numbered">

| | What it does |
|---|---|
| **1** | **Click the board** to open the details: city, airline, aircraft, altitude, speed. Click again to close them |
| **2** | Sound on or off |
| **3** | Hide the board |
| **4** | Pull this corner to make the board bigger or smaller. The mouse wheel does the same |
| **5** | Grab the board anywhere and **drag it to any edge of the screen**. It will live and hide there |

Buttons 2 and 3 appear when the mouse is over the board.

### Two styles

Classic flipping board or pixel retro, each with its own sounds.

<img src="docs/styles.png" width="720" alt="Split-flap and pixel styles">

### All the settings

Find the little yellow plane near the clock (it may be hidden behind the **^** arrow) and click it with the **right** mouse button:

| Menu | What it does |
|---|---|
| Last plane | Shows the last plane that flew over |
| Open live board | Opens the website with all flights |
| Style | Split-flap or pixel retro |
| Size | From 75% to 200% |
| Sound | Off, quiet, medium, loud |
| Reset size and position | Puts the board back in the top left corner |
| Pause notifications | The board stops popping up by itself |
| Start with Windows | Start automatically or not |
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
The board will say `UPDATE AVAILABLE`. Click it, download the new file and run it the same way. Your settings stay.

**How do I remove it?**
Windows **Settings → Apps → Installed apps → Florentin Planes → Uninstall**.

**My antivirus doesn't like it.**
That happens with new unsigned programs. If you are not sure, don't run it, and [tell me about it](https://github.com/algoldenberg/AirPlaneTracker/issues).

## Privacy

No accounts, no ads, no tracking. The app only talks to:

- `roshpinaoverhead.online` for the planes overhead;
- `raw.githubusercontent.com` for airline logos;
- `api.github.com` once a day, to see if there is a new version.

Like any website, these servers can see your IP address.

## Credits

Made by [Alex Goldenberg](https://github.com/algoldenberg). [MIT License](../LICENSE). For developers: [DEVELOPMENT.md](DEVELOPMENT.md) (in Russian).

Flight data comes through [FlightRadarAPI](https://github.com/JeanExtreme002/FlightRadarAPI), an unofficial library. Airline logos come from [airline-logos](https://github.com/Jxck-S/airline-logos) and belong to the airlines. This project is not affiliated with Flightradar24 or any airline. Board typeface: Barlow (SIL OFL).
