<p align="center">
  <img src="docs/images/banner.png" alt="Lamplit: your games, from the couch" width="100%">
</p>

<p align="center">
  <a href="https://github.com/YordiLorenzo/lamplit/actions/workflows/ci.yml"><img src="https://github.com/YordiLorenzo/lamplit/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/YordiLorenzo/lamplit/releases/latest"><img src="https://img.shields.io/github/v/release/YordiLorenzo/lamplit?label=release&color=FCA545" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-PolyForm%20Noncommercial-AB84DE" alt="Licence: PolyForm Noncommercial 1.0.0"></a>
</p>

**Lamplit is a console-style home screen for the games on a Windows PC, made for the TV and a controller.**

A gaming PC under the TV usually comes with a handful of store apps, sign-in windows and Windows pop-ups, most of
them made for a mouse. Lamplit shows every game you have installed in one row of covers, whatever store it came from.
Press Cross and it starts the store apps the game needs, waits while they sign in or update, and gets out of the way
while you play. When the game closes, Lamplit is back on screen.

[Download for Windows](https://github.com/YordiLorenzo/lamplit/releases/latest) ·
[What it changes on your PC](docs/security-and-privacy.md) · [How it compares](#how-it-compares)

![Lamplit's home screen: a row of game covers along the bottom, the focused game's art and logo filling the screen](docs/images/home.jpg)

<table>
  <tr>
    <td width="50%"><img src="docs/images/launch.jpg" alt="The starting screen: Lamplit checks that Steam and the EA app are signed in and up to date, then starts Titanfall 2"><br><sub>Starting a game: each store app it needs, and what it needs from you.</sub></td>
    <td width="50%"><img src="docs/images/settings.jpg" alt="The Settings panel under the batteries, volume and time: Sound, Headset, Controllers, Overlay and pop-ups, Stores, Screensaver, System, Add a game and Power, each with a one-line summary"><br><sub>Settings: each section with a one-line summary.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/sound.jpg" alt="The Sound section: output and microphone devices, volume, mute and the sound-follows switch"><br><sub>Sound: output, microphone and volume, from the sofa.</sub></td>
    <td width="50%"><img src="docs/images/controllers.jpg" alt="The Controllers section: a Bluetooth DualSense with its battery, headphones and Turn off, and a wireless Xbox controller with its battery level"><br><sub>Controllers: every controller, with its battery.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/find.jpg" alt="Find a game: an on-screen keyboard with rdr typed, store and sort choices, and the row narrowed to Red Dead Redemption 2"><br><sub>Find a game: "rdr" finds Red Dead Redemption 2.</sub></td>
    <td width="50%"><img src="docs/images/details.jpg" alt="A game's menu: its cover lifted over the blurred home screen, and beside it the store, last played, play time and folder, with Play, About this game, Favourite, Change art and Hide this game"><br><sub>A game's menu: its cover lifted, its details and choices beside it.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/dock.jpg" alt="The in-game dock over Cyberpunk 2077: the game's cover and play time, the volume, batteries and time, and Resume, TV, Quiet, Stats, Home and Close game"><br><sub>The in-game dock: hold PS over a game.</sub></td>
    <td width="50%"><img src="docs/images/screensaver.jpg" alt="The screensaver's Gallery scene: Far Cry 6, EA SPORTS FC 26, Red Dead Redemption 2 and Titanfall 2 covers in a dark room, reflected on a glossy floor"><br><sub>The screensaver: your covers in a dark gallery.</sub></td>
  </tr>
</table>

## What it does

### Your library

- **Every installed game in one row.** Lamplit reads what Steam, the Epic Games Launcher, GOG, the EA app, Ubisoft
  Connect, the Rockstar Games Launcher, Battle.net, the Amazon Games app, itch.io and the Xbox app have installed, and
  finds games outside any store too. There is nothing to import, connect or sign in to.
- **Favourites first, then last played,** then by name, so the game you're in the middle of is near the front.
- **A game's menu.** Options lifts the focused game's cover toward you and blurs the rest of the screen. Beside the
  cover are the game's store, when it was last played, its play time and folder, and its choices: Play, About this
  game, favourites, Change art, Your captures, HDR and Hide this game.
- **Trailers.** Stay on a cover for a few seconds and the game's trailer from Steam plays behind it, muted. Any
  button stops it. **Settings > Sound > Trailers** turns the sound on, or trailers off.
- **About this game,** in a game's menu: Steam's description, the developers and publisher, the release date, genres
  and up to eight screenshots. Cross shows a screenshot full screen. Trailers and About this game need **Find art
  online**.
- **Your captures,** in a game's menu when you have screenshots of the game: the ones Steam, Game Bar and NVIDIA
  saved, newest first. Cross shows one full screen, and Left and Right move through them.
- **HDR per game.** On a screen that can show HDR, a game's menu has **HDR**: As it was (the default), On or Off.
  Lamplit switches Windows HDR before the game opens and puts it back to how it was when the game closes.
- **Favourites and hidden games.** In a game's menu (Options), add it to your favourites to keep it at the front,
  or hide something Lamplit found that isn't a game. **Settings > Hidden games** shows a hidden game again.
- **Play time** for each game, on the home screen and in its details. For a Steam game it is Steam's own count, which
  includes play outside Lamplit. For other games it is the time Lamplit has seen the game running, from version
  0.2.0 on.
- **Find a game.** Square opens a search with an on-screen keyboard, and the row keeps only the games that match as
  you type. A search matches the start of any word in a game's name, or its first letters: "red dead" and "rdr" both
  find Red Dead Redemption 2. You can also show one store's games, or sort the row A to Z. Above the row, Lamplit
  shows what it is narrowed by, and Circle brings every game back.
- **Cover, background and logo art.** Lamplit takes it from Steam's own library cache when it can, and otherwise
  from Steam's public store, which it also searches by name for games from other stores. A game with no match shows
  its name instead. You can switch online art off.
- **Change art** when Steam's match is the wrong game. In a game's menu, Change art shows what Steam's store finds for
  the game's name as covers to pick from, and the lifted cover shows the one you are on. You can edit the search on
  the on-screen keyboard, or choose no art, which shows the game's name. **Back to automatic** undoes the choice. Lamplit
  keeps it through restarts and new scans. The screen's colours follow the new art as soon as you choose it.
- **Add a game by hand.** **Settings > Add a game** lists the installed programs Lamplit didn't take for games, and
  lets you browse the PC's drives and folders for a game's exe, all with a controller. Name the game on the on-screen
  keyboard, then choose its art. Lamplit starts it from its exe, as it does games outside any store, and its menu has
  **Remove from Lamplit**. When Lamplit finds no games at all, Cross on the empty home screen adds one. For a game
  that starts from a script, choose its .bat or .cmd file: Lamplit runs it in its own folder without a console
  window, and the game counts as running while the programs the script started run. When the script opens the game
  through a program that was already running, such as a store app, Lamplit can't tell when the game ends.
- **Emulated games.** Lamplit finds the emulators it knows (RetroArch, Dolphin, PCSX2, DuckStation and more, listed
  under [Emulators](#emulators)), reads the game folders and game lists each one already keeps, and puts every game
  in the row, named without its region and dump tags. A game on several discs shows once. Play starts the emulator
  full screen with that game, and the game's menu shows its platform and its emulator. **Settings > Emulators**
  switches an emulator's games off. For any other emulator, **Settings > Add a game > Add an emulator** takes its exe,
  a folder of games and the types of file to list, and, if it needs more than the game's path, arguments with
  `{rom}`. Lamplit doesn't download emulators, BIOS files or games.
- **New installs show up by themselves.** Lamplit looks again every time it comes back to the front. If a store's
  list cannot be read, its games stay in the row until a later scan can read it.
- **Steam's install and update state** on the game: "Installing" or "Update pending".

### Launching

- **The store apps a game needs, started for you.** That is the game's own store, plus the launcher some publishers
  add on top: the EA app for some Steam games, Ubisoft Connect for others, the Rockstar Games Launcher for Rockstar
  titles. Lamplit starts each one and waits for it to sign in.
- **Sign-in and updates on screen.** If a store app isn't signed in, Lamplit says so and can open it for you, then
  carries on once you have signed in. A Steam update shows its progress before the game starts.
- **No desktop in between.** From Play until the game's window covers the screen, the starting screen stays in front:
  store apps' windows, a game's splash and Windows' taskbar stay behind it. Then it fades to black and the game gets
  the screen. While you play, Lamplit waits behind the game, so the desktop doesn't show when the game closes either.
  A launcher that hands over to the game a few seconds after starting doesn't fool it.
- **Windows that may need you.** A window that opens and stays without covering the screen (a launcher with a Play
  button, a sign-in, a licence question) gets a line on the starting screen, and Cross (A) shows it. A game's own
  window gets the screen by itself after 12 seconds, so a game that runs in a window starts too.
- **Hold the PS button over a game for the dock,** or View and Menu together on an Xbox controller: see
  [The in-game dock](#the-in-game-dock). With the dock switched off, Lamplit itself appears over the running game;
  press Cross (A) to return to the game.
- **Awake while it waits.** The PC and the TV don't go to sleep while a store app starts or Steam downloads an
  update.
- **Steam stays in the background.** While **Keep the Guide button for Lamplit** is on (the default), Lamplit closes
  Steam's Big Picture mode whenever Steam opens it. It also minimises Steam's window after a Steam game.

### The in-game dock

- **Hold PS while you play** (or View and Menu on an Xbox controller) and a small dock rises from the bottom edge of
  the screen, over the game, rather than the whole home screen. It opens on Resume, so Cross (A) goes straight back.
- **What it holds:** Resume, the sound output, quiet mode, NVIDIA's performance stats when NVIDIA's overlay is
  installed, Home for the whole home screen, and Close game. Home fades the game under a veil in its colours, and the
  home screen settles in behind it. Quiet mode and the stats light up when they are on. Above them are the game with
  its cover and how long you have been playing, the volume, each controller's battery and the headset's, and the time.
  Up goes to the volume, which opens into a slider: Left and Right change it, Cross mutes. Cross on the sound output
  lists your outputs; the one in use has a check, and Cross on another moves the check there and switches to it. The
  dock takes its colours from the game's art. On Windows 11 22H2 or later, with transparency effects on (Settings >
  Personalisation > Colours), it rests on Windows' own glass, a live blur of the game behind it; elsewhere, and while
  it springs open or changes size, on a blur of the game's art.
- **Close game:** hold Cross (A) until the ring around its icon is full, about a second. The game is then asked to
  close, as its own close button does, so it can save or ask you first. Let go earlier and nothing happens. A game
  that isn't responding, or still runs 10 seconds after you asked, gets **Force close** instead, held the same way,
  which ends it as Task Manager's End task does. Unsaved progress is lost. When Lamplit can't be sure which program
  is the game (it found it only by the folder it runs from), the dock has no Close game: close it in the game.
- Circle (B), a second hold or Resume closes the dock, and the game is in front again.
- **News while you play:** the folded dock shows for a few seconds when the headset turns on or off, a controller
  connects or disconnects, or a battery runs low (15% or less). It doesn't take the game's focus, and clicks go
  through it.
- Switch the dock off in **Settings > Overlay and pop-ups**; holding PS then brings the whole home screen, as before.

How it works, and its limits:

- The dock is Lamplit's own window, transparent and above the game. Nothing is drawn inside the game, and no code
  goes into it.
- While the dock is open, it is the window in front, as the home screen is when you hold PS. Many games pause, or
  ignore the controller, while another window is in front, which keeps the presses you make in the dock out of the
  game. A game that reads the controller in the background still sees them. A dock that left the game in front
  would have every game see every press, so Lamplit doesn't do that.
- Windows shows no other window over a game in exclusive full screen. When Windows reports one, holding PS brings
  the home screen as before. For the dock, choose borderless or windowed full screen in the game's settings.
- A game that minimises or leaves full screen when another window comes in front does the same for the dock.
- Over a game that stopped responding, Windows may keep the game in front. The dock still opens, and the controller
  works in it, so Force close is in reach; the keyboard then still goes to the game.
- The dock is tested with a stand-in game window on Windows 11, and not yet with real games in each kind of full
  screen.

### Sound and accessories

- **Sound settings on the TV:** choose the output and the microphone, change the volume, mute either.
- **Sound that follows you.** Turn the PRO X 2 headset on and the sound moves to it. Plug headphones into a
  controller on a USB cable and the sound moves there. When they go, it moves back, even after Lamplit restarts.
  This is on by default.
- **Interface sounds:** Off, Quiet or Normal in **Settings > Sound**. The home screen and dock use the same level.
- **Headset settings, for the Logitech G PRO X 2 LIGHTSPEED only (for now):** whether it is on, its battery,
  sidetone (how much of your own voice you hear) and its auto-off timer. Other headsets work as normal Windows sound
  devices.
- **DualSense:** battery, whether headphones are plugged in, and Turn off for a controller on Bluetooth.
- **Xbox and other controllers:** name, connection and battery, as far as Windows reports them.
- **The touchpad as a mouse,** for store apps and Windows dialogs. One finger moves the pointer, pressing the left
  or right half of the pad clicks, two fingers scroll. Off by default, and never active over a full-screen game.
- **NVIDIA's performance stats** (frame rate, GPU and CPU load) on and off, when NVIDIA's overlay is installed.

### Quiet

- **Quiet mode** stops pop-ups over your games and over Lamplit: Windows' notification banners, tips and
  suggestions, Game Bar's start-up tips and controller button, Ubisoft Connect's notifications and overlay, and
  Steam's notifications (that part needs Steam's DevTools port, see
  [What Lamplit changes on your PC](#what-lamplit-changes-on-your-pc)). It also turns off Game Bar's recording.
  Switch it off and every setting goes back to what it was. Settings that were already quiet before stay quiet, and
  Settings says so.

### Power

- **Sleep, restart and shut down** from **Settings > Power**. Sleep takes one press; hold Cross (A) to restart or
  shut down. If a game is running, Lamplit names it first, since either action closes it. Apps get the chance to
  close, as with the Start menu.
- **Exit to Windows** in the same menu closes Lamplit. Hold Cross (A) to confirm. Running games stay open.

### Screensaver

- **Art that moves while nobody plays.** After five minutes without a press on the controller, the keyboard or the
  mouse, while Lamplit is in front and no game runs, a screensaver covers the home screen, so a still picture can't
  mark an OLED TV. It draws seven scenes live: your covers in a dark gallery, your hero art coming apart into points
  of light, a desert at the end of the day, the open sea at sunset, coloured ink, a nebula to drift through, and an
  aurora over a lake. Every minute and a half or so the next scene comes in: in a crossfade, through the dark parts
  first, through drifting noise, or pushing in.
- **Made from your games.** Each scene takes its colours from the art of one of your games, favourites and the most
  recently played first, and that game's logo or name drifts faintly through it. Gallery shows your covers on a
  glossy floor, and Drift turns one game's hero art into another's through thousands of points of light. Night scenes
  keep a deep blue dark, and no scene lets a yellow fade to olive. Lamplit gets the screensaver ready in the background
  while it sits unused for a moment, or as Settings > Screensaver opens, so it comes and goes without a stutter.
- **Easy on the TV.** Nothing on it stands still, its average brightness is held down, and after an hour it fades to
  black. It draws at part of the screen's resolution and at most 30 frames a second, and stops the moment a game
  starts. Without WebGL2 it shows a slowly moving gradient instead.
- **The first press only ends it.** It never also moves the row or starts a game.
- **Settings > Screensaver** sets the delay (Off, 2, 5, 10 or 20 minutes) and shows it now.

### Controller

- **DualSense, Xbox, the new Steam Controller and other controllers,** several at once. Lamplit only reads a
  controller: it doesn't touch its lights, rumble or mode, so Steam and your games see it as before.
- **Hints in your controller's buttons:** PlayStation symbols on a PlayStation controller, A, B and Y on the others.
- **Two hints to get started:** how to open a game's menu, and how to come back from a game. Each stops once you
  have done it, or after it has appeared on three starts.
- **Console-style navigation:** a held direction repeats and speeds up, and L1 and R1 (LB and RB) jump five games at a
  time.
- **A keyboard and mouse work too.**

### System

- **Updates from the sofa.** **Settings > Check for updates** downloads a newer version when you choose it, checks
  its signature and installs once no game is starting or running and Lamplit is in front. Automatic checks are on
  by default and can be switched off. See [Updating](#updating).
- **Save a report** in **Settings > System** previews a plain-text file for a bug report, then saves it to Downloads.
  Nothing is uploaded. See [Where are the logs?](#where-are-the-logs).

## Supported stores and hardware

### Stores

| Store | How Lamplit finds its games | Before the game starts |
| --- | --- | --- |
| Steam | The app manifest in each Steam library folder | Starts Steam, checks who is signed in, shows update progress |
| Epic Games Launcher (original and new Preview) | The original launcher's install manifests, or the Preview's installed-game records and cached names | Starts the installed launcher, checks for a saved sign-in |
| EA app | The installer data every EA game carries | Starts the EA app, checks for a saved sign-in |
| Ubisoft Connect | The launcher's list of installs | Starts Ubisoft Connect, checks for a saved sign-in |
| Rockstar Games Launcher | The launcher's list of titles | Starts the launcher, checks for a saved sign-in |
| Battle.net | Battle.net's list of installed games | Starts Battle.net, waits for it to sign in, then asks it to start the game |
| GOG (GOG Galaxy or GOG's offline installers) | GOG's list of installed games | Nothing: GOG games start from their own exe |
| Amazon Games app | The app's list of installed games | Starts the Amazon Games app |
| itch.io (the itch app) | The itch app's list of installed games | Nothing: itch.io games start from their own exe, as the game's launch manifest names it. A game set to run in itch's sandbox, that asks itch for an API key, that may still need prerequisites itch installs (on its first start, say), or that has a command template set in itch starts through the itch app's launcher (itch 26.20 or newer) |
| Xbox app, including PC Game Pass | The Xbox games installed for your Windows account | Nothing: Xbox games start without the app |
| No store | Folders in `<drive>:\Games`, installed programs that look like games, games Windows' Game Bar has seen, and games you add by hand | Starts the game's exe, or the script you added it by |

Steam says live who is signed in, and Battle.net's own log says whether it has signed in. For the other store apps
Lamplit checks whether they keep a saved sign-in, and if it can't confirm one, it lets you go ahead anyway. Lamplit
can't tell whether the Amazon Games app is signed in, so it starts the app and then the game, and the app asks you to
sign in if it needs to.

A Battle.net game starts with a code Battle.net doesn't keep on the PC, so Lamplit carries a list of them. For a game
newer than that list, Lamplit opens Battle.net on the game's page, and you press Play there.

Epic's new launcher, in preview since 14 October 2026, has not yet been checked against a real install.

Other stores aren't read yet. Their games can still turn up as games outside any store, but Lamplit then starts the
game's exe directly, which some of those games refuse.

### Emulators

Lamplit finds an emulator wherever it is: installed, through Scoop or WinGet, in a Start menu shortcut, or unpacked
in `Program Files`, `%LOCALAPPDATA%\Programs`, or `Emulators`, `Games` or `Games\Emulators` on any drive. It reads
the emulator's own settings, beside its exe for a portable copy, and lists the games found there.

| Emulator | Platforms | Where Lamplit finds its games |
| --- | --- | --- |
| RetroArch | Every system it has a core for | Its playlists, each game with the core it was scanned with |
| Dolphin | GameCube, Wii | The game folders in its settings |
| PCSX2 | PlayStation 2 | The game list folders in its settings |
| DuckStation | PlayStation | The game list folders in its settings |
| PPSSPP | PSP | Its recent games, its pinned folders and its memory stick's games |
| Cemu | Wii U | The game paths in its settings, and the titles installed in it |
| Ryujinx, Ryubing | Switch | The game folders in its settings |
| RPCS3 | PlayStation 3 | Its game list and the games installed in it |
| Xenia Canary | Xbox 360 | The last ten games it played |
| xemu | Xbox | Its games folder and the disc in its drive |
| mGBA | Game Boy, Game Boy Color, Game Boy Advance | Its library |
| melonDS | Nintendo DS | None of its own: add its folder of games in **Add an emulator** |
| Flycast | Dreamcast | The content folders in its settings |
| Azahar, Lime3DS | Nintendo 3DS | The game folders in its settings |
| Vita3K | PS Vita | The games installed in it |
| shadPS4 | PlayStation 4 | The game folders in its settings |

[docs/emulators.md](docs/emulators.md) names the settings each one is read from, and the command line it starts.

### Controllers

| | DualSense | Xbox and Xbox-style | Other controllers |
| --- | --- | --- | --- |
| Buttons, d-pad and left stick | Yes | Yes | Yes, while Lamplit or its dock is in front (see below) |
| Open the dock over a running game | Hold PS for 0.6 seconds | Hold View and Menu for 1 second | No |
| Button hints | Cross, Circle, Triangle | A, B, Y | A, B, Y; PlayStation symbols on a Sony controller |
| Battery level | Over USB; over Bluetooth usually (see below) | A rough level, when wireless | When Windows reports it |
| Touchpad as a mouse | Over USB; over Bluetooth usually | No | No |
| Sound through the headphone jack | Over USB only | No | No |
| Turn off from Lamplit | Over Bluetooth only | No | No |
| Back and Fn buttons | DualSense Edge: each can act as a Lamplit button | No | No |

**DualSense and DualSense Edge,** over USB or Bluetooth, read over HID. Over Bluetooth, a DualSense sends its battery
level and touchpad only after a program has asked for its full reports. Steam usually has done this already. Lamplit
never asks itself: the switch lasts until the controller turns off, and older games that read the controller through
DirectInput stop working with it. The sound reaches the headphone jack only over USB, where the controller is a sound
device. A DualSense Edge's back buttons and Fn buttons do nothing in Lamplit until you give each one a Lamplit button
(Cross, Circle, Triangle, Square, L1, R1 or Options) in Settings > Controllers. Over Bluetooth this also needs the
full reports.

**Xbox controllers, and the many that work like one** (8BitDo, PowerA and others in their X mode), over USB,
Bluetooth or Microsoft's wireless adapter, read through XInput. The Xbox button belongs to Windows' Game Bar, so hold
View and Menu together to bring Lamplit forward. Windows reports only a rough battery level for them: empty, low,
medium or full.

**The new Steam Controller (2026),** over USB, Bluetooth or its receiver, is read over HID alongside Steam without
changing the controller's mode. It uses Xbox-style button hints; hold View and Menu for one second to open the dock.
The Steam button stays with Steam. Battery, touchpads and extra grip buttons are not read. It has not yet been tested
on real hardware, including whether it sends input with Steam closed on every connection.

**Other controllers** Windows knows, such as a DualShock 4, a Switch Pro Controller or a plain USB pad, are read
through Windows.Gaming.Input. Windows hands their input only to the window in front, so they move around Lamplit but
can't bring it over a game: use Alt+Tab or another controller. Once the dock is open, they move through it too.
Windows names the buttons of only some of them; for the rest Lamplit takes the order most of them use, the
DualShock 4's. If yours confirms with the wrong button, please open an issue with its name from Settings > Controllers.

While a Steam game runs, Steam Input adds a virtual Xbox controller for each controller it handles. Lamplit leaves
those out, since it reads the real one. Tools such as DS4Windows that add virtual controllers of their own can make
one controller count twice; hide the real one from other programs (HidHide does this) or close the tool.

The DualSense is tested over USB and Bluetooth. The DualSense Edge sends the same reports and is read the same way,
but hasn't been tested, nor have its back and Fn buttons. Xbox and other controllers have not yet been tested on real hardware either.

### Headset

One headset is supported for now: the Logitech G PRO X 2 LIGHTSPEED, through its USB receiver (USB id `046D:0AF7`).
Lamplit implements the receiver's protocol (Logitech's Centurion protocol) for it: it knows when the headset turns on
or off, reads the battery and charging state, and changes sidetone and the auto-off timer. It talks to the receiver
directly, so G HUB isn't needed, and both can run side by side. If something doesn't behave, an issue with the
`headset:` lines from `lamplit.log` helps.

Any other headset works as an ordinary Windows sound device: pick it in Settings > Sound. Support for more headsets
is welcome; [docs/accessories.md](docs/accessories.md) shows how the PRO X 2 protocol is handled.

### PC

- Windows 10 or Windows 11, 64-bit (x64).
- The Microsoft Edge WebView2 Runtime. Windows 11 includes it, and the installer downloads it from Microsoft when it
  is missing.

## Install

1. Download `Lamplit-setup.exe` from the
   [latest release](https://github.com/YordiLorenzo/lamplit/releases/latest).
2. Run it. The installer installs Lamplit for your Windows account only, by default into `%LOCALAPPDATA%\Lamplit`
   (the folder that also holds its settings, logs and art), and adds it to the Start menu. It doesn't ask for admin
   rights.
3. Start Lamplit and switch on **Settings > System > Start when I sign in** if you want it to start with Windows.
   [First-time setup](#first-time-setup) also covers Steam's separate service repair.

### Windows warns about the installer

Lamplit's builds aren't code-signed yet, so Windows doesn't recognise the publisher:

- **Your browser** may say the file isn't commonly downloaded. In Edge, open the download's **...** menu, choose
  **Keep**, then **Show more** and **Keep anyway**.
- **SmartScreen** shows "Windows protected your PC" with "Unknown publisher". Click **More info**, then
  **Run anyway**.
- **Smart App Control**, if it is on, blocks unsigned apps and offers no way past. This build can't be installed
  while it is on. Switching it off (Windows Security > App & browser control) is a system-wide security change, so
  weigh it before you do.

Every new version starts with no reputation, so expect the same warnings when you update.

### First-time setup

Open Settings (Triangle or Y, or C on a keyboard), then **System**:

1. **Start when I sign in** is a switch, off on a fresh install. Switching it on creates Lamplit's sign-in task
   without an admin prompt. Lamplit still runs with your normal rights. Switching it off removes the task; a task
   made by 0.3 or earlier may ask for admin rights once when removed.
2. **Repair Steam's background service** is a separate step, using Valve's own repair tool. It asks Windows for
   admin rights once, so Steam need not stop for a service repair prompt when you play. Answer with a mouse or
   keyboard: the prompt runs on a secure screen that a controller can't reach. On a standard Windows account,
   it asks for an administrator's password.

You can also run the Steam repair from PowerShell opened as administrator. The pipe makes PowerShell wait and
show what the repair did:

```powershell
& "$env:LOCALAPPDATA\Lamplit\lamplit.exe" --setup | Out-Host
```

The repair does not change the sign-in switch. With that switch off, you start Lamplit yourself.

### Updating

Open **Settings > Check for updates**. Choose **Check**, or **Download and install** if a version is already shown.
If a newer version exists, Lamplit downloads it and checks its signature. It installs only when no game is starting
or running and Lamplit is in front, then starts again by itself. Closing Lamplit before installation discards the
download.

Automatic checks are on by default, at most once every 24 hours after a start. They only show whether an update is
available. Switch **Check by itself** off in that section to stop them; the manual check still works. After a
version change, a short **What's new** card shows three highlights once Lamplit has a previous version recorded.

You can still run the new version's installer into the same folder. Both methods keep your settings, art and
sign-in task. Update signatures are separate from the Windows publisher signing described above.

### Uninstalling

Uninstall Lamplit from Windows **Settings > Apps > Installed apps**. The uninstaller first runs **Restore Lamplit's
changes**: quiet mode, Steam's Guide button setting and DevTools flag, and the sign-in task. A protected task from
an older install may ask for admin rights. If a step cannot finish, the saved settings and `restore.log` stay on disk,
even if you chose **Delete the application data**.

To restore those changes without uninstalling, hold **Settings > System > Restore Lamplit's changes**. It turns
quiet mode and Lamplit's automatic Steam changes off, and shows each result and anything that needs attention.
It does not undo sound choices or Steam's service repair. Older versions did not save every Steam setting's original
value; the restore report explains what to check yourself.
[What Lamplit changes on your PC](docs/security-and-privacy.md#removing-lamplit) has the full list.

## Controls

| | DualSense | Xbox controller | Keyboard |
| --- | --- | --- | --- |
| Move along the row | D-pad or left stick, left and right | D-pad or left stick, left and right | Left and Right arrows |
| Jump five games | L1, R1 | LB, RB | Page Up, Page Down |
| Play the game, or return to it while it runs | Cross | A | Enter |
| Game menu | Options | Menu | I |
| Settings | Triangle | Y | C |
| Find a game | Square | X | F |
| Back, close, or cancel a launch | Circle | B | Esc or Backspace |
| Every game again, after a search | Circle | B | Esc |
| Return to the running game from the row | Circle | B | Esc |
| Open the dock over a running game | Hold PS for 0.6 seconds | Hold View and Menu for 1 second | |
| Bring Lamplit over a running game | Home in the dock, or hold PS with the dock off | Home in the dock, or hold View and Menu with the dock off | Alt+Tab |
| Close Lamplit | Settings > Power > Exit to Windows; hold Cross | Settings > Power > Exit to Windows; hold A | Alt+F4, or hold Enter on Exit to Windows |

Other controllers follow the same layout by position: the bottom face button plays, the right one goes back, the top
one opens Settings and the left one opens Find.

While a game starts, Cross (A) opens the store app or shows the window that needs you, Triangle (Y) goes ahead without
a confirmed sign-in, and Circle (B) cancels. In Settings, Up and Down move, Cross or Right opens a section, Left and
Right change the volume, sidetone and auto-off timer, Circle goes back, and Triangle closes Settings. In Find, Cross
types the key or picks the choice you're on, Square (X) deletes, Triangle (Y) adds a space, and Circle closes Find on
the games it found. In the dock, Left and Right move along the row, Up goes to the volume, where Left and Right change
it, Cross does what the focused tile says (held, on Close game), and Circle goes back to the game. On a keyboard, type
the name and press
Enter.

In a game's menu, Up and Down move and Cross picks; Circle or Options closes it. On **HDR**, Cross steps to the next
choice, and Left and Right step too. **Remove from Lamplit** asks first:
press Cross once more to remove the game. In Change art, the d-pad moves between the covers and the choices below
them, Cross picks one, Square (X) edits the search, and Circle goes back to the menu.

In Add a game, Up and Down move through the list, and L1 and R1 (LB and RB) jump eight rows. Cross or Right opens a
drive or folder; Circle or Left goes up a level. Cross on an exe, a script or a program goes on to its name. The
keyboard for a name or a search works as Find's does, with two more keys: **Shift** switches the next letter between a
capital and a small letter (each word starts with a capital), and **Done** takes what you typed. Circle goes back
without it.

With a mouse, click a cover to select it and click it again to play. Settings rows, the choices in a game's menu,
Change art's covers and Add a game's rows and keys take a click too. A click beside a game's menu closes it.

## What Lamplit changes on your PC

| Change | When | How to undo it |
| --- | --- | --- |
| A logon task, `lamplit-<your account's SID>`, that starts Lamplit at sign-in | **Start when I sign in** is switched on | Switch it off in Settings > System, restore changes or uninstall; removing an older task may ask for admin rights |
| Steam's background service repaired with Valve's `SteamService.exe /repair` | **Repair Steam's background service** in Settings > System | Nothing to undo: it is Steam's own repair |
| Windows notification, tips and Game Bar settings; Ubisoft Connect's and Steam's notification settings | While quiet mode is on | Switch quiet mode off, restore changes or uninstall; follow any pending steps |
| The file `.cef-enable-remote-debugging` in Steam's folder, and Steam started with `-cef-enable-debugging` | While **Steam's DevTools port** is on (off by default) | Switch it off in Settings > Stores and restart Steam to close the port; restore changes or uninstall puts back the flag's saved original state |
| Steam's **Guide Button Focuses Steam** turned off | While **Keep the Guide button for Lamplit** is on (the default) and Steam's DevTools port is open | Restore changes or uninstall; for changes from before 0.4, check Steam > Settings > Controller yourself |
| Windows' default sound output and microphone | When chosen in Settings, or when the headset or controller headphones come and go (**Sound follows**, on by default) | Switch **Sound follows** off to stop automatic changes, then choose the devices you want in Settings > Sound |
| Windows HDR (**Use HDR**) on the screen Lamplit is on | While a game whose menu sets **HDR** to On or Off runs | It goes back to how it was when the game closes; restore changes or uninstall puts it back too |
| Mouse input from the DualSense touchpad | While **Touchpad as mouse** is on (off by default) | Switch it off in Settings > Controllers |
| Prefs, favourites, hidden games, play time, the art you chose, the games you added, saved originals, logs and art in `%LOCALAPPDATA%\lamplit` | Always; JSON files keep a previous good `.bak` copy, and a damaged file is kept as `.damaged` | Tick **Delete the application data** when you uninstall; pending restoration keeps these files |
| A plain-text report in Downloads | When you preview and save it in Settings > System | Delete the report when you no longer need it |

Lamplit goes online for game art, details and trailers from Steam, and app updates from GitHub. You can switch off
online art and automatic update checks separately. No accounts, no telemetry.
[What Lamplit changes on your PC, and what it sends](docs/security-and-privacy.md) has every detail, including the
risk of Steam's DevTools port.

## How it compares

|  | Lamplit | Steam Big Picture | Playnite (fullscreen mode) |
| --- | --- | --- | --- |
| Price and source | Free, source on GitHub (noncommercial licence) | Free, closed source | Free, MIT licence |
| Runs on | Windows | Windows, macOS, Linux, SteamOS | Windows |
| Games it lists | Installed games from ten stores and outside any store, and the games your emulators know, found by itself, and games you add by hand | Steam games; others as shortcuts you add by hand | Games from the libraries you connect through its add-ons, and emulated games |
| Before a game starts | Starts the store apps it needs, waits for sign-in, shows Steam's update progress | Steam updates its own games first | Starts the game through its store or its exe |
| Controllers | DualSense, Xbox, the new Steam Controller and other controllers Windows knows; keyboard and mouse | Most controllers, through Steam Input | Many controllers, through SDL |
| Themes, add-ons, emulators | Emulators, found with their games; no themes or add-ons | No themes or add-ons; emulators as shortcuts you add | Yes, with an add-on browser |
| Also does | Trailers, a page for each game, your screenshots, quiet mode, sound that follows the headset, PRO X 2 headset settings, NVIDIA stats switch | Store, friends and chat, Steam Input remapping, Remote Play | Metadata, filters and collections, play time |

Choose Big Picture if nearly everything you play is on Steam. Choose Playnite if you want themes, add-ons, or a
library you shape yourself. Lamplit is for a TV PC that already has games in several stores and should show them all
without setup.

What comes next: [ROADMAP.md](ROADMAP.md).

## FAQ

### Does Lamplit replace Steam?

No. Steam games still start through Steam, which has to be installed and signed in. Lamplit only takes over Steam's
job as the big-screen interface: with **Keep the Guide button for Lamplit** on, it closes Big Picture whenever Steam
opens it. With the DevTools port open too, it stops the PS button from opening Big Picture. You don't need Steam
at all for games from other stores; art still comes from Steam's public store website.

### Is it safe to use with anti-cheat?

Lamplit doesn't inject code into games, hook them or draw inside them. The in-game dock is a separate window that
Windows shows above the game. To know when a game starts and closes, Lamplit reads the list of running processes and
the folder each one runs from, as other launchers do. If a game's anti-cheat ever
objects to Lamplit, please open an issue.

### Which controllers work?

The DualSense and DualSense Edge, Xbox controllers and the many that work like one, the new Steam Controller, and
other controllers Windows knows, such as a DualShock 4 or a Switch Pro Controller. A DualSense (hold PS), an Xbox-style
controller or the new Steam Controller (hold View and Menu) can bring Lamplit over a game. Other controllers work
only while Lamplit is in front. The headphone and Turn off rows in Settings are a DualSense's.
[Controllers](#controllers) has what each kind can do. Better support
for a controller you have is welcome: see [CONTRIBUTING.md](CONTRIBUTING.md).

### Why only Windows?

Most gaming PCs run Windows, and the EA app, Ubisoft Connect, the Rockstar Games Launcher and the Xbox app exist only
there. Lamplit is built on Windows' own interfaces: the registry where stores record their games, Task Scheduler,
Windows' sound devices and its Bluetooth stack. A version for another system would be a different program. On Linux,
SteamOS's game mode already does this job for Steam.

### Does it replace the Windows shell?

No. Windows starts as usual. With **Start when I sign in** on, the logon task starts Lamplit after you sign in.
If Lamplit crashes, it starts again within seconds; after five crashes in two minutes it stops trying until the
next start.

### How do I stop it starting at sign-in?

Switch **Settings > System > Start when I sign in** off. It removes Lamplit's task without an admin prompt on new
installs. Removing a task made by 0.3 or earlier may ask for admin rights once. The switch reads Task Scheduler,
so a task disabled or deleted there also shows as off.

### A game is missing, or shows up twice.

You can add a missing game by hand: **Settings > Add a game**. To help Lamplit find it by itself, please open an issue
with the store, the game's install folder, and the `discovery` lines from `lamplit.log`.

### Where are the logs?

For a bug report, use **Settings > System > Save a report**. Read the preview, then choose **Save** and attach the
text file from Downloads to your issue. It includes versions, screen, controller and store details, selected settings,
and the last 50 warnings and errors. It removes paths, account and device names, and replaces current library game
names with ids. Nothing is uploaded by Lamplit.

Raw logs are in `%LOCALAPPDATA%\lamplit`: `lamplit.log` for the app, `supervisor.log` for the process that restarts it,
`setup.log` for Steam repair and old task removal, and `restore.log` for restoration during uninstall or from the
command line. An elevated helper writes to the account that ran it. Raw logs name games, devices and folders, so
read them before posting one. If Lamplit cannot open, attach the relevant log instead.

### Does it send anything online?

Game art requests go to Steam's store while **Find art online** is on: names of games that aren't from Steam or an
emulator, Change art searches, Steam app ids and your country. For an emulated game, the system and the game's name go
to libretro's thumbnail server and libretro's copy of it on GitHub instead. About this game and trailers send the game's Steam app id to Steam's
store, and trailers stream from Steam's video servers. Update checks go to GitHub while **Check by itself** is on, or
when you choose a manual check. The automatic check sends no installed version, game names or device identifiers, and
downloads no installer. Both switches start on. Details are in
[the privacy section](docs/security-and-privacy.md#network-game-art-details-trailers-and-app-updates).

## Build from source

You need Windows, Rust 1.95 or newer with the MSVC toolchain, and the Visual Studio Build Tools.

```powershell
git clone https://github.com/YordiLorenzo/lamplit.git
cd lamplit\src-tauri
cargo build --release
```

That gives `target\release\lamplit.exe`, which runs without installing: the page is built into the exe. For the
installer, install the Tauri CLI and build the NSIS bundle:

```powershell
cargo install tauri-cli --version '^2' --locked
cargo tauri build --bundles nsis
```

The installer lands in `target\release\bundle\nsis\`. Cross-building from macOS or Linux, the tests and the code
layout are covered in [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/architecture.md](docs/architecture.md).

## Contributing

Bug reports, games Lamplit misses, new stores, other controllers and headsets are all welcome.
[CONTRIBUTING.md](CONTRIBUTING.md) explains how to build, test and send a change. Please report security problems
privately, as [SECURITY.md](SECURITY.md) describes, not in a public issue.

## Support Lamplit

If Lamplit is how you start your games now, you can support it through
[GitHub Sponsors](https://github.com/sponsors/YordiLorenzo). Sponsorship pays for code signing, so Windows names the
publisher and each new version keeps the trust SmartScreen gave the last one. It also buys more headsets and
controllers for Lamplit to support, and time to work on it.

## Licence

Lamplit is free to use, change and share for any noncommercial purpose, under the
[PolyForm Noncommercial License 1.0.0](LICENSE). Playing games with it at home is exactly what it's for. Selling
it, or bundling it into something you sell, isn't allowed; for any commercial use, open an issue to ask.

It is built with [Tauri](https://tauri.app). The DualSense and headset code follows protocol notes published by
[HeadsetControl](https://github.com/Sapd/HeadsetControl), [Solaar](https://github.com/pwr-Solaar/Solaar),
[SDL](https://github.com/libsdl-org/SDL), [SpecialK](https://github.com/SpecialKO/SpecialK) and the Linux kernel's
`hid-playstation` driver; [docs/accessories.md](docs/accessories.md) lists the sources. The store logos come from
[Simple Icons](https://simpleicons.org) (CC0), and the Xbox logo from
[Material Design Icons](https://pictogrammers.com/library/mdi/) (Apache License 2.0). Neither has Amazon's logo, so
the Amazon Games app shows its name alone.

Lamplit is not affiliated with or endorsed by Sony, Valve, Microsoft, Logitech, NVIDIA, Epic Games, Electronic Arts,
Ubisoft, Rockstar Games, GOG, Blizzard Entertainment, Amazon or itch.io. Their names, logos and products are
trademarks of their owners and appear here only to say what Lamplit works with. Game art in the screenshots belongs
to its publishers.
