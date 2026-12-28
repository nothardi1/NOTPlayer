# NOTPlayer

A Kurdish (Sorani) app for watching on Windows and Android, written in Rust with [Tauri 2](https://tauri.app).

- **Browser without ads.** Opens any website inside the app. Ads, trackers and pop-ups are blocked by the engine from the Brave browser with the EasyList and uBlock Origin lists, which also handle many "turn off your ad blocker" messages.
- **Kurdish subtitles on any page.** Finds the English subtitles a site loads, translates them to Sorani and draws them over the video.
- **Lists.** The last film or episode is on top of the home screen and goes on where it stopped. Films can be marked as watched or kept for later, with name, episode and picture found from the page or a pasted link.
- **Watching time.** A diagram of each week, month and year, with the films and series of each day.
- **One search for all sites of the list.** Uses each site's own search, if needed by typing into it in a hidden page, and shows the results together. Where that finds nothing, one press opens the site's search. If the app does not find a site's search by itself, enter its address on the admin page.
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

## The admin page

`docs/admin` is a small website for adding, editing, sorting and removing the sites on the home screen. It saves to `data/sites.json`, which the app reads when it starts and when you come back to it. The app contains no sites of its own. Changes reach everyone in about five minutes, without a new version.

To put it online, open **Settings > Pages**, choose **Deploy from a branch**, branch `main`, folder `/docs`, and press **Save**. It is then at <https://nothardi1.github.io/NOTPlayer/admin/>.

Anyone can open the page, but saving needs a GitHub key with write access to this repository. The page explains how to make one. Treat it like a password: it can change everything in the repository, not only the list.

## Translation for everyone

Without this, every viewer needs a Gemini key. With it, the owner sets up one small server and nobody else needs anything.

There are two versions that do the same:

- **Ordinary web hosting with PHP 8.1 or newer, such as Hostinger:** upload `docs/admin/translate.php` to `public_html`, open it in a browser and enter a [Gemini key](https://aistudio.google.com/apikey). To change the key later, delete `notplayer-key.php` next to it and open the page again.
- **Cloudflare's free plan:** the folder `server/`. Press the button and paste the key into `GEMINI_KEY`.

  [![Deploy to Cloudflare](https://deploy.workers.cloudflare.com/button)](https://deploy.workers.cloudflare.com/?url=https%3A%2F%2Fgithub.com%2Fnothardi1%2FNOTPlayer%2Ftree%2Fmain%2Fserver)

Then enter the server's address on the admin page and save.

- The key stays on the server and is never sent to the app.
- Each film is translated once. Its lines are remembered for 120 days, so the next viewer gets them at once and costs nothing.
- `PER_PERSON` and `IN_TOTAL` limit the requests per day. Change them at the top of `translate.php`, or in Cloudflare under **Settings > Variables**.
- Viewers' addresses are not stored. Google may use what is sent with a free key to improve its products.
- [Google's terms](https://ai.google.dev/gemini-api/terms) ask for a paid key if the app is offered to people in the EU, Switzerland or the UK, and do not allow apps meant for people under 18.

## Accounts

With `translate.php` as the server, the owner can hand out accounts in the section **هەژماری بەکارهێنەران** of the admin page. Someone who signs in has the same lists and watching time on all devices. Without an account, the lists stay on the device.

- The server keeps names, scrambled passwords (bcrypt), and each account's lists, watching time and profile picture in `notplayer-data/films.sqlite` next to `translate.php`. Whoever can open that file can read what people watched. The admin page shows only how many films a list has.
- Forgotten passwords are replaced by the owner on the admin page. That signs the person out everywhere.
- The admin page proves to the server that it belongs to the owner through `data/admins.json`: a fingerprint that only someone with write access to this repository can put there. The GitHub key itself is never sent to the server.
- The version for Cloudflare has no accounts.

To test the servers on your computer: `python tests/server.py php` and `python tests/server.py <path to wrangler>`.

## Publish a new version

NOTPlayer looks for new versions in this repository's releases and updates itself on Windows and Android.

1. Raise `version` in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `crates/core/Cargo.toml` and `plugins/browser/Cargo.toml`.
2. Write what changed in `NEWS.md`. The app shows its first lines.
3. Commit and push. Then open **Releases > Draft a new release**, type the same number as the tag, for example `v0.4.0`, and press **Publish release**. The files are added about 15 minutes later. Pushing the tag with git does the same.

### Signing key for Android

Android only updates an app when both versions are signed with the same key. Until you add yours, releases have no APK, and the APK under **Actions** is signed with a new temporary key each time.

Open the admin page, and under **نوێکردنەوەی ئەندرۆید** press **دروستکردنی کلیل**. The key is made in your browser. The page then shows how to add it to this repository as a secret named `ANDROID_KEY`, and saves a copy as `NOTPlayer-android-key.txt`. Keep that file safe and private: without the key, everyone has to uninstall the app before they can install a newer version, and anyone who has it can make apps that pass for yours.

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

NOTPlayer's own code is MIT. The offline model is Meta's NLLB-200, licensed CC-BY-NC 4.0, so it may not be used in a paid app. Filter lists are downloaded from their projects and keep their own licenses. `data/ublock-resources.json` is made from [uBlock Origin](https://github.com/gorhill/uBlock) with `scripts/make-resources.mjs` and is under its license, GPL-3.0; the app downloads it like the lists.
