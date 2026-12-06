# Use your phone as a camera

An Android phone can be a live camera for Lumencast, with no app to install: the phone opens a page in Chrome and sends its camera over Wi-Fi. The phone's camera then works everywhere a webcam does: the Cameras panel, people tracking and silhouettes, **Align webcam to projector**, tap calibration and every people effect.

Contents: [Connect a phone](#connect-a-phone) · [On the phone](#on-the-phone) · [In Lumencast](#in-lumencast) · [Several phones](#several-phones) · [Mounting and power](#mounting-and-power) · [Troubleshooting](#troubleshooting) · [Command](#command)

## Connect a phone

1. Open **View > Cameras Panel** and click **Add phone camera**. A card opens with a QR code, an address like `https://192.168.1.20:9103/camera` and a four-digit **PIN**.
2. Scan the QR code with the phone (the phone must be on the same Wi-Fi as the computer). Open the link in **Chrome**.
3. The first time, Chrome warns that the connection is not private. That is expected: Lumencast made its own certificate. Tap **Advanced**, then **Proceed to 192.168.1.20 (unsafe)**. Chrome remembers this for a while; when it asks again, do the same.
4. Type the PIN, give the camera a name if you like (`Phone` by default, `Stage left` is clearer with several phones), and tap **Start camera**. Tap **Allow** when Chrome asks for the camera.
5. The page says `Live in Lumencast as Phone: Stage left`, and the camera appears in the Cameras panel by itself.

The PIN is the same as the [phone remote](14-cues.md#phone-remote)'s. **New PIN** changes both.

## On the phone

- **Back camera** / **Front camera**: the back camera is the default (it is the better one). The front camera's preview is mirrored on the phone, but Lumencast gets the real picture; tick **Mirror** in the Cameras panel if you want it the other way.
- **480p** / **720p**: 480p (640×480) is quick and plenty for tracking people. 720p is sharper for alignment and calibration, but heavier on Wi-Fi and the phone.
- The top line shows the pictures sent per second, their size and how long each took to reach Lumencast (`15 fps · 640×480 · 38 ms`).
- Turn the phone any way you like: pictures always arrive the right way up.
- The page keeps the screen on while the camera runs. Keep it open in front: if you switch apps or the screen locks, the camera stops, and the page needs **Start camera** again.

## In Lumencast

The phone is a camera called `Phone: <name>`. Choose it like any webcam: as the camera of a people effect in Look, in **Align webcam to projector…**, in the camera calibration wizard, or for [Don't light people](15-keep-light-off-people.md). Phone cameras need no camera permission on the computer.

When a phone stops sending for 2 seconds, its picture freezes on the last frame, the Cameras panel says the phone stopped, and **Health** shows `Phone camera "Stage left" stopped sending.` Press **Start camera** on the phone again and it picks up where it left off.

The phone camera keeps listening (port 9103) until you click **Turn off** on the card. It only answers phones on the local network, and only with the PIN; five wrong PINs from one phone lock it out for a minute.

## Several phones

Each phone with its own name is its own camera, so two phones can watch the room from two sides. Give each a different name on its page. Up to 16 phones can send at once (the Wi-Fi gives out well before that: two or three at 480p is comfortable).

## Mounting and power

- Fix the phone: a phone clamp on a microphone or light stand, or tape on a shelf. A phone that moves loses its alignment and calibration.
- Plug in a charger. Streaming the camera for an hour drains a battery fast and makes the phone warm; a warm phone slows down. Take it out of a thick case for long shows, and keep it out of direct sun and away from the projector's exhaust.
- Turn off battery saver: it can stop the page. Auto-lock can stay on, the page keeps the screen awake.

## Troubleshooting

- **The page does not load at all.** The phone and computer must be on the same network. Venue and hotel Wi-Fi often keep devices apart (client isolation): use the **phone's hotspot** instead, with the computer joined to it, and scan the new QR code (the address changes). A firewall on the computer may also block port 9103: allow Lumencast in the firewall settings.
- **The certificate warning has no Proceed.** Tap **Advanced** first. If Chrome still offers no way on, use the setting below.
- **"Chrome won't open the camera on this page".** The page was opened as `http://` or Chrome refuses the camera there. Open the `https://` address from the QR code. If that still does not work: open `chrome://flags/#unsafely-treat-insecure-origin-as-secure` on the phone, paste `http://192.168.1.20:9103` (the page shows your exact address), set it to **Enabled**, tap **Relaunch**, then open `http://192.168.1.20:9103/camera`.
- **Camera blocked.** Tap the icon left of the address, **Permissions**, allow **Camera**, then **Start camera**.
- **Wrong PIN.** The PIN is on the card in the Cameras panel. After five wrong PINs wait a minute.
- **Slow or jerky.** Choose **480p**, move closer to the Wi-Fi router, or use the phone's hotspot. Lumencast always shows the newest picture and never builds up a delay.
- **A new address after changing networks.** Lumencast makes a new certificate that names the new address, so the phone asks to **Proceed** once more.
- **iPhone.** Safari may work but is not tested; Chrome on Android is.

## Command

`phone-camera on`, `phone-camera off`, and `phone-camera` alone for the address, the PIN and the phones sending. `status` and `people` also list the phones. See [Command line](11-command-line.md).
