# Store listing text

## Name
SA Map

## Subtitle (30 characters)
Map and progress from your PC

## Short description (Android, 80 characters)
Your game map on your phone, served by SA Mod Manager on your PC in the same Wi-Fi.

## Full description
SA Map shows the map of your game on your phone while you play on your PC.

Open SA Mod Manager on your PC, go to the Map tab, click the phone icon ("Map on your phone"),
turn "Show the map on a phone" on, and scan the QR code with the app or type the address.
The phone has to be on the same Wi-Fi as the PC.

On the phone you see the map, where you are, what is left, the next stop and the way to it,
which way the map turns with you, and what your newest save does not have yet. You can choose
which kinds of places are shown and what is done or comes later. The phone page is read-only:
nothing in your game or save can be changed from the phone.

Privacy: the app connects only to the PC you chose, on your home network. No accounts, no ads,
no analytics, nothing sent to us.

## Keywords (iOS, 100 characters)
map,companion,phone,progress,checklist,mod manager,second screen,companion map,game map

## Category
Utilities (both stores) / Secondary: Navigation or Entertainment if asked

## What's new (1.0.0)
First release: scan the QR code from SA Mod Manager on your PC, open your map full screen,
keep recent PCs, and the page stays awake while it shows the map.

## Google Play — App content / Data safety
- Data collected: none. Data shared: none.
- Security practices: data is not encrypted in transit (plain HTTP on the user's own local
  network, because the PC serves the page locally); users can request data deletion — the app
  stores only the recent PC addresses on the device, removed with "Forget" or by clearing app data.
- Ads: no. In-app purchases: no. Target age: 13+ / utility.
- Permissions: Camera (QR code only), Internet (to reach the PC on the local network).
- App access: no login needed for the app itself; the app needs a PC on the same Wi-Fi running
  SA Mod Manager to show anything. Reviewers: use the typed address field or scan the QR code
  from the manager's "Map on your phone" card; the "About" text on the first screen explains it.

## Apple App Store — App Privacy
- Data Not Collected.
- Privacy policy URL: https://github.com/kevinmettias/sa-mod-manager/blob/dev/mobile/sa-mod-map/PRIVACY.md
  (the repository is public, so this page is public; a GitHub Pages copy can replace it later).
- App Review Notes: SA Map is a local-network companion: start SA Mod Manager on a Windows PC on
  the same Wi-Fi, open Map → "Map on your phone", and scan the QR code shown there with the app
  (or type the address shown under it, e.g. 192.168.1.20:8080/AbCdEf/). The app then shows the
  map served by that PC. Without a PC the launcher explains the steps and the typed address
  field validates input.
- Export compliance: uses no non-exempt encryption.

## Upload key (keep private, not in the repository)
The release was signed with an upload key generated at `F:\build\app-release-key\sa-map-upload.jks`
(alias `samap`, certificate SHA-256 `df21658746439b32f6c3e0898e9f126839a72158f1caff0a6982df47821673d9`),
passwords in `F:\build\app-release-key\keystore.properties`. Back both up before the first Play
upload; losing the upload key means a new upload key request with Google.
