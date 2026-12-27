# NOTPlayer

A Kurdish (Sorani) app for watching on Windows and Android, written in Rust with [Tauri 2](https://tauri.app).

- **Browser without ads.** Opens any website inside the app. Ads, trackers and pop-ups are blocked by the engine from the Brave browser with the EasyList and uBlock Origin lists, which also handle many "turn off your ad blocker" messages.
- **Kurdish subtitles on any page.** Finds the English subtitles a site loads, translates them to Sorani and draws them over the video.
- **Player** for your own video files, with the same subtitle tools.
- **Subtitle editor.** Open SRT, VTT, ASS or ZIP, translate, correct, and save as SRT.

## Get the .exe and .apk

1. Create an empty repository on GitHub and push this folder to its `main` branch:

   ```
   git init -b main
   git add .
   git commit -m "NOTPlayer"
   git remote add origin https://github.com/YOUR-NAME/NOTPlayer.git
   git push -u origin main
   ```

2. Open the **Actions** tab and wait for **Build** to finish.
3. Download **NOTPlayer-Windows** and **NOTPlayer-Android** from the bottom of that page.

To publish a version for everyone: `git tag v0.1.0`, then `git push origin v0.1.0`.

### Signing key for Android

Without a key of your own, each build is signed with a new temporary one, and phones refuse to update over the old version. Make a key once, and keep the file and password safe:

```
keytool -genkeypair -keystore key.jks -alias notplayer -keyalg RSA -keysize 2048 -validity 10000
base64 -w0 key.jks
```

In the repository's **Settings > Secrets and variables > Actions**, add the long text as `ANDROID_KEYSTORE` and the password as `ANDROID_KEYSTORE_PASSWORD`.

## Set up translation

Open **ڕێکخستنەکان** in the app.

- **Gemini:** paste a key from [Google AI Studio](https://aistudio.google.com/apikey).
- **Another service:** any server with an OpenAI-style API, including one on your own computer.
- **Offline (Windows):** download the model once, about 910 MB. It needs Microsoft's Visual C++ Redistributable, which most PCs already have.

Keys are saved as plain text in the app's settings file on your device. The subtitle text is sent to the service you choose.

## Font

Put `Rabar_021.ttf` in `ui/public/fonts/` and build again. Without it, the app uses Vazirmatn.

## Change it

| Where | What |
| --- | --- |
| `ui/src/lib/sites.ts` | Sites on the home screen |
| `ui/src` | Interface (Svelte) |
| `crates/core` | Ad blocking, subtitles and translation (Rust, no interface code) |
| `src-tauri` | The app, and the page view on Windows |
| `src-tauri/page/page.js` | Finds and draws subtitles inside web pages |
| `plugins/browser` | The page view on Android (Kotlin) |

Run it on your PC with `npm install`, `npm install --prefix ui`, then `npx tauri dev`. You need Rust, Node 22 and the [Tauri requirements](https://tauri.app/start/prerequisites/).

Tests: `cargo test -p notplayer-core`. The other checks are in `tests/`, each with its instructions at the top.

## Licenses

NOTPlayer's own code is MIT. The offline model is Meta's NLLB-200, licensed CC-BY-NC 4.0, so it may not be used in a paid app. Filter lists are downloaded from their projects and keep their own licenses.
