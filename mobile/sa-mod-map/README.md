# SA Map — the phone app (iOS and Android)

The native shell for the phone map. It opens the map page that SA Mod Manager on a PC serves to
the phone over the home Wi-Fi. The app stores the addresses of the PCs it connected to, reads the
QR code that the manager shows, checks the address, and opens the page in its own full-screen
window. It talks only to the PC the user chose; there is no server of ours and no account.

The manager side is the `sa-mod-manager-phone-map` crate and the "Map on your phone" card on the
PC. Nothing in the PC side has to change for the app: the QR code on the PC already holds the
complete address (`http://<pc>:<port>/<key>/`).

## Layout

- `www/` — the shell page (plain HTML/CSS/JS, no framework): QR scanner button, address field,
  recently opened PCs.
- `capacitor.config.json` — app id `com.kevinmettias.samodmap`, name `SA Map`, cleartext HTTP to
  the home network, `allowNavigation: ["*"]` so the PC's address opens inside the WebView instead
  of the browser.
- `android/` — the Android Studio / Gradle project (Capacitor 9, Kotlin). `AndroidManifest.xml`
  allows cleartext HTTP for the LAN PC and declares the camera for the QR scanner.
- `ios/` — the Xcode project (Capacitor 9, Swift, Swift Package Manager). `Info.plist` allows
  HTTP to the local network (`NSAllowsArbitraryLoads`, `NSAllowsLocalNetworking`) with the local
  network and camera usage descriptions.
- `assets/` — icon and splash source used by `@capacitor/assets` to make all platform icons.
- `store/` — store listing text, data-safety answers, review notes and the privacy policy.

## What is in the store build

- Launcher: "Scan the code on your PC" (Capacitor ML Kit Barcode Scanner — Google Code Scanner on
  Android, AVFoundation/ML Kit on iOS) and a typed address field, with recently opened PCs kept in
  the app's local storage on the phone.
- Opening a PC navigates the WebView to the manager's phone page, which is the complete map:
  current position, what is left, route and next stop, filters, and the "not saved yet" marks.
  The page's own manifest, icons and wake lock still work inside the WebView.
- Permissions asked: camera (only while scanning the QR code), local network (iOS prompt on first
  connection). No accounts, no analytics, no internet service of ours.

## Build and run

Needs Node 20+ for the Capacitor tooling. Then:

```
cd mobile/sa-mod-map
npm install
npx cap sync
```

### Android (Google Play)

Needs JDK 21 and Android Studio (SDK 37, build tools 37.0.0) installed. The debug APK was built
here with a portable JDK 21 and the Android command-line tools (platform android-37.0,
build-tools 37.0.0, Gradle 9.8.2): `app-debug.apk` (31 MB, minSdk 26, targetSdk 37, permissions
INTERNET, ACCESS_NETWORK_STATE, CAMERA) installed on a phone with `adb install`. A release build
for Play needs the owner's keystore, as below.

```
cd android
./gradlew assembleDebug            # install on a phone: adb install app/build/outputs/apk/debug/app-debug.apk
./gradlew bundleRelease            # the .aab for Google Play
```

For Play the release is signed from environment variables, so no key is kept in the repository:
`SA_MAP_KEYSTORE` (path to the upload keystore), `SA_MAP_KEYSTORE_PASSWORD`, `SA_MAP_KEY_ALIAS`,
`SA_MAP_KEY_PASSWORD`. Without `SA_MAP_KEYSTORE` a release build stays unsigned. The upload
keystore generated for this project is outside the repository at
`F:\build\app-release-key\sa-map-upload.jks` with its passwords in
`F:\build\app-release-key\keystore.properties` — back both up somewhere safe; Google Play
needs this same upload key for every later update (or enrol in Play App Signing and let Google
hold the app signing key). Signed artifacts from the last build are in `F:\build\sa-map-dist`:
`app-release.aab` (13 MB, upload this to Play Console) and `app-release.apk` (23 MB, can be
installed directly on a phone). Bump `versionCode` in `android/app/build.gradle` for each new
upload. A Play Console account costs 25 USD once; required listing items are in `store/`.

### iOS (App Store)

Needs a Mac with Xcode 16+ and an Apple Developer Program membership (99 USD a year). Open
`ios/App/App.xcworkspace` (or the generated Swift package project), set the team and a unique
bundle id under Signing & Capabilities, then Product → Archive → Distribute App → App Store
Connect. `ITSAppUsesNonExemptEncryption` is already false (only standard HTTPS/HTTP used by the
system). Required App Store Connect items are in `store/`. Apple may ask for a demo note: use
"Scan the code on your PC" with the manager's "Map on your phone" card, or type the address.

### On your own iPhone without the Apple Developer fee

You do not need the 99 USD membership for your own phone:

1. **No account at all (recommended):** skip the native app and use the phone map page in Safari
   (Map → "Map on your phone" → scan the QR code), then Safari → Share → **Add to Home Screen**.
   It opens full-screen with the map-pin icon and keeps the screen awake exactly like the app.
2. **The native app with a free Apple ID:** GitHub Actions builds an unsigned
   `sa-map-unsigned.ipa` (artifact of the iOS job in the Mobile app workflow). On Windows, install
   Apple Devices/iTunes and [Sideloadly](https://sideloadly.io/), connect the iPhone, drop the IPA
   in, choose your Apple ID and sign. On the iPhone enable Settings → Privacy & Security →
   Developer Mode and trust the developer certificate (Settings → General → VPN & Device
   Management). A free Apple ID signs for **7 days**; after that re-sign the same IPA the same way
   (the app's data, such as recent PCs, is kept). Free accounts allow at most a few sideloaded
   apps per device. On a Mac you can do the same from Xcode with a Personal Team.

## Store requirements checklist

- [x] App icon (all Android densities, iOS AppIcon) and dark splash (generated).
- [x] App id and display name; version 1.0 (1).
- [x] Camera and local-network usage descriptions; cleartext LAN access.
- [x] No tracking, no ads, no accounts; privacy policy in `store/privacy-policy.md`.
- [ ] Publish the privacy policy at a public URL (for example GitHub Pages from this repository)
      and paste that URL into both stores.
- [ ] Android keystore + signed App Bundle; Play Console listing (25 USD).
- [ ] iOS Team, bundle id, archive and App Store Connect listing (99 USD/year, Mac needed).
- [ ] Screenshots for both stores (taken from a phone connected to a running manager).
- [ ] Age rating questionnaires (both stores): utility, no user content, no ads.

## Continuous integration

`.github/workflows/mobile.yml` builds the app on every change under `mobile/sa-mod-map`: the Android
debug APK on Ubuntu (and the signed release when the keystore secrets are set), and the iOS app for the
simulator on a macOS runner. Both jobs pass: the Android debug APK builds on Ubuntu and the iOS
project compiles with Xcode on macOS (run 52903636634). Pushing a `mobile-v*` tag runs
`.github/workflows/mobile-release.yml`, which builds the signed Android release from the keystore
secrets and attaches the APK and AAB to a draft GitHub Release.

## Testing the shell without a phone

Serve `www/` with any static server (`npx http-server www`) and open it in a desktop browser; the
address field and recent list work there. The scanner button needs the native build.
