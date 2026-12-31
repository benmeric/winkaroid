# WinKaroid

English · **[Türkçe](README.tr.md)**

A fast, live tile home screen for Android, written in Rust. **Free, no ads, no locked features, open source (GPL-3.0).**
The app speaks English and Turkish. It runs on Android 8.0 and later, on 64 and 32 bit ARM phones.

**[Download the latest version](https://github.com/benmeric/winkaroid/releases/latest)**

![Home screen and the left page](docs/ana-sayfa.jpg)
![App list, tile editor and the about page](docs/menu-ve-ayarlar.jpg)

*Screenshots are rendered on a computer with sample data.*

## Features
- Live tiles you can move, resize, colour and group into folders
- Many built-in widgets: weather, clocks, calendar, battery, rates, to-do lists and more
- Widgets from your other apps, as they are or matched to your theme
- An app list with several styles, sorting, groups and an alphabet strip
- A page on the left with search, weather, tasks and news
- Ready-made themes and layouts, multicolour schemes, backgrounds and effects, plus three slots for your own themes
- Backup and restore of the whole setup as text

## Install
1. Download `WinKaroid.apk` from [Releases](https://github.com/benmeric/winkaroid/releases/latest) and open it on the phone. Allow installing from this source if Android asks.
2. Press the home button and choose **WinKaroid**. If the phone does not ask, look for *Default apps > Home app* in the phone's settings.
3. For live tiles with your notifications, open WinKaroid's settings and turn on **notification access**.
   Android 13 and later lock this for apps installed outside the store. If you see *Restricted setting* or *App was denied access*, open the phone's *Settings > Apps > WinKaroid*, tap the three dots and choose **Allow restricted settings**, then try again.
4. If the phone closes WinKaroid in the background, turn off battery restrictions for it.

## Updates
When a new version is out, a note appears on the home screen. **Settings > about > update now** downloads it from this
repository, and Android asks you to confirm. Your settings and layout stay. You can turn the check off on the same page.

## How to use it
| Do this | To |
|---|---|
| Hold a tile | move, resize, edit or remove it |
| Drop a tile on the middle of another | make a folder |
| Swipe left | open the app list |
| Hold an app in the list | pin, group, hide or uninstall it |
| Swipe right | open search, weather and news |
| Pull down at the top of the home screen | open the notification shade |
| Settings > add a tile | see every widget |

## Privacy
There is no account, no tracking and no WinKaroid server. The contents of your notifications never leave the phone.
Data comes straight from these public sources, and only for the features you use:

- Weather and city search: `api.open-meteo.com`, `geocoding-api.open-meteo.com`, `air-quality-api.open-meteo.com`, with `api.met.no` as a backup. Only the coordinates of the city you choose are sent.
- Exchange rates: `api.frankfurter.dev` · Crypto: `api.coingecko.com` · Gold and silver: `api.gold-api.com`
- News: the RSS feeds switched on in settings, and their pictures
- Earthquakes: `servisnet.afad.gov.tr` · Facts: Wikipedia
- Free games and deals: `store-site-backend-static.ak.epicgames.com`, `store.steampowered.com`
- Subscriber counter: the public `www.youtube.com` page of the channel you type
- Updates: `api.github.com` about every 12 hours, and a download from `github.com` only when you ask for it. The about page also reads the donation link from `raw.githubusercontent.com`.
- AI: only if you enter **your own** API key and ask something. The key is kept in WinKaroid's private folder on the phone and is sent only to the service you chose. This repository and the APK contain no API keys.

## Build
No Android SDK, NDK, Gradle or Java is needed:

    rustup target add aarch64-linux-android armv7-linux-androideabi
    cargo run --release -p karo-pack

The first build creates your own signing key in the `anahtar/` folder. Keep it safe and never share it: Android only
installs an update that is signed with the same key. For the same reason, your own build will not install over the APK from
this page. If you fork the project, change `REPO` in `crates/core/src/update.rs`.

- `crates/core` layout, touch, animation and drawing, independent of the platform
- `crates/gl` OpenGL ES 3 renderer
- `crates/android` the activity and system services through JNI
- `crates/pack` manifest, dex, signing and the APK
- `crates/preview` screenshots and stress tests without a phone (Linux + Mesa)
- `stubs` empty libraries used only for linking

The code comments are in Turkish.

## Problems and ideas
Open an [issue](https://github.com/benmeric/winkaroid/issues). `adb logcat -s WinKaroid` shows the log.

## Licence
© 2026 Meriç Yüzaklı. WinKaroid is licensed under [GPL-3.0](LICENSE). The font is Open Sans (OFL 1.1) and the icons are
Material Symbols (Apache 2.0); their licences are in `crates/core/assets`. Weather data by Open-Meteo.com (CC BY 4.0) and MET Norway.

This is an independent project, not affiliated with Microsoft or Google. Windows and Android are trademarks of their owners.
