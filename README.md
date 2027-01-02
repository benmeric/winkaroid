<p align="center">
  <a href="https://github.com/benmeric/winkaroid/releases/latest"><img src="docs/cover.png" alt="WinKaroid: live tiles are back" width="100%"></a>
</p>

<h1 align="center">WinKaroid</h1>

<p align="center"><b>The live tile home screen, on your Android phone.</b></p>

<p align="center">
  <a href="https://github.com/benmeric/winkaroid/releases/latest"><b>Download</b></a> ·
  <a href="#install">Install</a> ·
  <a href="https://github.com/benmeric/winkaroid/releases">What's new</a> ·
  <a href="https://github.com/benmeric/winkaroid/issues">Report an issue</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

I loved the tiles of Windows Phone but could not give up Android, so I put the two together. WinKaroid is a complete
home screen written in Rust: tiles that turn and show what is going on, an app list a swipe away, and a look you can
change down to a single tile. The whole app is about 7.3 MB. No ads, no account, nothing locked.

<p align="center"><img src="docs/demo.webp" alt="Tiles turning, themes changing, the app list and the left page" width="300"></p>

| | |
|---|---|
| **Size** | about 7.3 MB |
| **Runs on** | Android 8.0 and later, 64 and 32 bit ARM |
| **Speaks** | English and Turkish |
| **Price** | free, every feature included |
| **Code** | Rust, open source under GPL-3.0 |

## Tiles that live

<img src="docs/tiles.jpg" alt="Four home screens in different themes" width="100%">

Move, resize and colour any tile, or drop one on another to make a folder. Clocks, weather, calendar, battery, to-do
lists and dozens more are built in, and widgets from your other apps fit in the same grid.

## Everything one swipe away

<img src="docs/pages.jpg" alt="The left page, the app list and quick actions" width="100%">

- **Swipe right** for search, weather, tasks, rates and news.
- **Swipe left** for every app, with groups and an alphabet strip.
- **Quick actions** put the switches and your notifications on one page. Set it to open when you pull down, in *Settings > gestures*.

## Make it yours

<img src="docs/customise.jpg" alt="Tile editor, tile gallery and colour schemes" width="100%">

Start from a ready-made theme or mix your own: colour schemes, backgrounds, effects, corner shapes, icon styles, bars and
gestures. Keep three looks of your own, and copy your whole setup as text to back it up.

## The lock screen you remember

<img src="docs/lock.jpg" alt="Four lock screen layouts" width="100%">

Big time, day and date over a photo, detailed status from one app and counts from five others. Swipe up and the whole
page follows your finger. Four layouts: Windows Phone, Windows 10, centred and slanted.

- **Behind it:** a new photo every day, living scenery that follows your time and weather, your own photos, or a plain colour.
- **On it:** music keys, notifications that arrive while locked (with or without their content), and camera and torch shortcuts.
- **Your security stays with Android.** Your PIN, pattern and fingerprint still do the unlocking; WinKaroid never sees them.

If your phone has no PIN, Android's own swipe lock screen is turned off so only this one shows. It is on by default and needs Android's *Appear on top* permission. Turn it off any time in *Settings > lock screen*.

## Bars you can change, in every app

<img src="docs/bars.jpg" alt="Top and bottom bars in four styles" width="100%">

Background, size, clock position, notification icons, a battery line, back icon, key order and what each key does when
held. Turn on *In every app* and they replace the phone's own bars everywhere, hiding in full-screen videos and games.
That needs Android's accessibility permission, used only to draw the bars and press back, home and recents. WinKaroid does
not ask for the right to read your screen. The bottom keys need the phone's 3-button navigation.

A **Google search bar** tile, in the flat white style of Windows Phone, searches by text or voice.

## A store of its own

<img src="docs/store.jpg" alt="The store, Weather, Notes and Radio" width="100%">

The store from the Lumia days is back, with small apps written in Rust. They are **not APKs**: each one is a signed
WebAssembly package that runs inside WinKaroid. An app can draw, take touches and keep its own notes. It cannot see your
files, contacts or notifications. It reaches the web or your photos only if its page in the store says so.

- **Internet** is a browser in the spirit of Windows Phone that leaves no trace. Frequent sites on tiles, the address bar
  at the bottom, up to 8 tabs with previews. Extensions are built in: ad and tracker blocker, cookie pop-up hider, dark
  pages (the site's own dark theme when it has one), data saver and more, plus a reading view and translation. One red button wipes history, cookies and cache.
  Android's own WebView draws the pages. There is no built-in VPN: WinKaroid has no servers, so it shows and opens the
  phone's own VPN instead.
- **Photos** groups your pictures by month and album, zooms with two fingers, and edits a copy: crop, rotate, light,
  colour and filters. Android asks for access when you first open it. The app has no internet.
- **Calculator** has standard, scientific and programmer keys, a history, and a converter for units and currencies.
- **Weather** opens where you are and covers 14 days, hour by hour, with air quality, pollen, sun and moon. Weather tiles open it.
- **Radio** starts with stations from your country and tunes them on the FM dial from the Lumia. 60 countries, 20 genres, favourites, and it keeps playing with the screen off.
- **Clock** rings its own alarms, full screen and over the lock screen, with repeat days and any sound you like. World clock, stopwatch with laps and several timers.
- **Notes** is a full-page editor with no length limit: headings, to-dos, pictures, 16 papers and folders. Any note can be a tile on the home screen. They stay on the phone.

Once installed, these apps take over from the phone's own: the clock tile opens Clock, the weather tiles open Weather. Change it
under **Settings > my apps**. Permissions are granted once for all of them, under **Settings > permissions and system**.

## Easy on the battery

<img src="docs/saver.jpg" alt="Battery saver settings" width="260" align="right">

WinKaroid draws only when something moves. **Battery saver** goes further: tiles hold still, effects and background
refreshes stop, and clocks hide their seconds. Turn it on with a tile, or let it start by itself when the charge is low.

Measured on a real phone, home screen open, by the app's own test:

| | Every effect on | Battery saver |
|---|---|---|
| Current, whole phone | 283 mA | **146 mA** |
| Processor, one core | 33.7% | **1.1%** |
| Frames per second | 42 | **1.1** |
| Memory | 110 MB | 107 MB |

*One 20-second run per mode, screen included; "every effect on" forces more motion than the default settings. Your numbers
will differ.* Try it yourself: *Settings > battery and speed > start measuring*.

<br clear="right">

## Install

1. Download `WinKaroid.apk` from [Releases](https://github.com/benmeric/winkaroid/releases/latest) and open it on the phone. Allow installing from this source if Android asks.
2. Press the home button and choose **WinKaroid**. If the phone does not ask, look for *Default apps > Home app* in the phone's settings.
3. To see notifications on tiles, turn on **notification access** in WinKaroid's settings.

<details>
<summary><b>Android says "Restricted setting" or "App was denied access"</b></summary>

Android 13 and later lock notification access for apps installed outside the store. Open the phone's
*Settings > Apps > WinKaroid*, tap the three dots at the top, choose **Allow restricted settings**, then try again.

</details>
<details>
<summary><b>The phone closes WinKaroid in the background</b></summary>

Turn off battery restrictions for WinKaroid in the phone's app settings.

</details>

New versions announce themselves with a notification and on the home screen. **Settings > about > update now** downloads from this repository,
and Android asks you to confirm. Your layout stays.

## Privacy
There is no account, no tracking and no WinKaroid server. The contents of your notifications never leave the phone.
Data comes straight from these public sources, and only for the features you use:

- Weather and city search: `api.open-meteo.com`, `geocoding-api.open-meteo.com`, `air-quality-api.open-meteo.com`, with `api.met.no` as a backup. Only coordinates are sent: of the city you choose, or your approximate location (rounded to about 1 km) if you allow it. The place name comes from Android.
- Exchange rates: `api.frankfurter.dev` · Crypto: `api.coingecko.com` · Gold and silver: `api.gold-api.com`
- News: the RSS feeds switched on in settings, and their pictures
- Earthquakes: `servisnet.afad.gov.tr` · Facts: Wikipedia
- Free games and deals: `store-site-backend-static.ak.epicgames.com`, `store.steampowered.com`
- Subscriber counter: the public `www.youtube.com` page of the channel you type
- Store: the app list and packages come from this repository through `raw.githubusercontent.com`, when you open the store or install an app
- Internet: the pages you open, Google Translate when you ask for a translation, and the search engine you pick (DuckDuckGo unless you change it). Android's WebView may check addresses with Google Safe Browsing. Your provider and the sites still see your visit.
- Radio: the station list comes from `*.api.radio-browser.info`, which also counts the station you open. The sound comes straight from the station, and some stations stream without encryption. This is the only unencrypted traffic.
- Daily lock screen photo: `tr.wikipedia.org` or `en.wikipedia.org`, and the picture from `thumb.wikimedia.org` or `upload.wikimedia.org`, once a day and only on Wi-Fi after the first one. Other backgrounds use no internet.
- Search suggestions while you type: `suggestqueries.google.com` when searching Google, `duckduckgo.com` for every other engine. Turn off in *Settings > left page*.
- Updates: `api.github.com` about every 12 hours, also in the background so it can notify you (off in *Settings > about*), and a download from `github.com` only when you ask for it. The about page also reads the donation link from `raw.githubusercontent.com`.
- AI: only if you enter **your own** API key and ask something. The key is kept in WinKaroid's private folder on the phone and is sent only to the service you chose. This repository and the APK contain no API keys.

## Build from source

No Android SDK, NDK, Gradle or Java is needed:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi
cargo run --release -p karo-pack
```

The first build creates your own signing key in `anahtar/`. Keep it safe and never share it: Android only installs an
update signed with the same key. For the same reason, your own build will not install over the APK from this page. If you
fork the project, change `REPO` in `crates/core/src/update.rs`.

## What's in the repo

```
crates/core      layout, touch, animation and drawing; no platform code
crates/gl        OpenGL ES 3 renderer
crates/android   the activity and system services, through JNI
crates/pack      writes the manifest, dex, signature and APK
crates/kit       what a store app is written with
apps             the store apps
store            their signed packages and the list the phone reads
crates/preview   screenshots and stress tests without a phone (Linux + Mesa)
stubs            empty libraries used only for linking
```

The code comments are in Turkish.

To build the store packages: `rustup target add wasm32-unknown-unknown`, then `cargo run --release -p karo-pack -- magaza`.
This signs them with your own key and puts its public half into WinKaroid, so build the APK again afterwards.

## Issues and ideas

Found a bug, or miss something from Windows Phone? [Open an issue](https://github.com/benmeric/winkaroid/issues).
`adb logcat -s WinKaroid` shows the log. Screenshots on this page use sample data.

## Licence

© 2026 Meriç Yüzaklı. WinKaroid is licensed under [GPL-3.0](LICENSE).

| Bundled or used | Licence |
|---|---|
| Open Sans | OFL 1.1 |
| Material Symbols | Apache 2.0 |
| Weather by Open-Meteo.com and MET Norway | CC BY 4.0 |
| Station list by Radio Browser | public domain |

An independent project, not affiliated with Microsoft or Google. Windows and Android are trademarks of their owners.
