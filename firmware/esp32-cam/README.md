# ESP32-CAM network camera

Turns an **AI-Thinker ESP32-CAM** (OV2640 camera) into a Wi-Fi camera for Lumencast:

| Address | What it serves |
|---|---|
| `http://<camera>:81/stream` | MJPEG stream (`multipart/x-mixed-replace`). Use this one in Lumencast. |
| `http://<camera>/stream` | The same stream on port 80. The other pages wait while it runs. |
| `http://<camera>/snapshot` | One JPEG picture. |
| `http://<camera>/` | A status page with a preview and the size and quality settings. |
| `http://<camera>/control?framesize=svga&quality=10` | Changes the settings (they are remembered). |
| `http://<camera>/setup` | Reopens the Wi-Fi setup portal. |

The camera also answers at **`lumencast-<name>.local`** over mDNS, for example `lumencast-cam-1.local`. It sends a `hello` with its stream URL every 2 s, so Lumencast lists it as a network camera by itself.

- **Default size:** VGA (640×480) at JPEG quality 12. That's about 15 to 25 fps on decent Wi-Fi.
- **Other sizes:** `qvga` (320×240, the fastest), `svga` (800×600), `xga` and `hd` (1280×720, slow).
- **Quality:** 4 to 63, where lower is sharper and bigger.
- **Defaults:** set them in `platformio.ini` (`CAM_FRAME_SIZE`, `CAM_JPEG_QUALITY`, `CAM_FLIP`).

## Parts

- AI-Thinker ESP32-CAM with its OV2640 camera, usually sold together.
- **A programmer**, because the ESP32-CAM has no USB port. Either:
  - an "ESP32-CAM-MB" USB adapter board that it plugs into (easiest), or
  - a 3.3 V USB-serial adapter (FTDI FT232RL / CP2102 / CH340) and 5 jumper wires.
- A 5 V supply of at least 1 A. Brown-outs are the most common ESP32-CAM problem.
- Optional: a wide-angle OV2640 lens (120° or 160°) to cover a room from a wall.

## Wiring for flashing with a USB-serial adapter

With the ESP32-CAM-MB board you don't need this: plug the camera in and use its USB port.

```
  USB-serial (3.3 V logic)        ESP32-CAM (AI-Thinker)
 ┌──────────────┐               ┌──────────────────┐
 │           5V ├───────────────┤ 5V               │
 │          GND ├───────────────┤ GND              │
 │           TX ├───────────────┤ U0R (GPIO3, RX)  │
 │           RX ├───────────────┤ U0T (GPIO1, TX)  │
 └──────────────┘          ┌────┤ IO0              │
                           └────┤ GND  (only while flashing)
                                └──────────────────┘
```

1. Connect **IO0 to GND**, press **RST**, and flash.
2. Remove the IO0–GND wire, then press **RST** again to run.

For normal use, the camera only needs 5 V and GND.

## Flashing

```bash
cd firmware/esp32-cam
pio run -t upload && pio device monitor
```

On first boot the setup portal opens as the `Lumencast-cam-1` Wi-Fi network (see [../README.md](../README.md)). With more than one camera, name them `cam-1`, `cam-2`, and so on. That also gives each one its own `lumencast-cam-N.local` name.

The small red LED on the back shows Wi-Fi status. The white flash LED is never turned on.

## Seeing it in Lumencast

- **Check the picture first.** Open `http://lumencast-cam-1.local/` in a browser.
- **In a Lumencast project,** use the stream address as the camera name of a camera surface, from the command console:

  ```
  source <surface> camera http://lumencast-cam-1.local:81/stream
  ```

  You can also type it as the surface's `device` in the `.ron` file. Any address that starts with `http://` is opened as a network camera:
  - MJPEG streams, as from this firmware or phone apps such as "IP Webcam".
  - Still-picture addresses, such as `/snapshot`, which are fetched over and over.

  Network cameras reconnect every 2 s after they drop out, and keep showing the last picture meanwhile.
- **Listing:** `cargo run -p lumencast-sensors --example listen` shows the camera's `hello` and its stream URL.

## Notes

- For the lowest delay, keep the camera close to the Wi-Fi access point and use QVGA or VGA.
- The camera's Wi-Fi power saving is turned off.
- Enable PSRAM (on by default here). Without it, the camera is limited to VGA with a single frame buffer.
