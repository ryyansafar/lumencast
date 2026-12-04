# Lumencast ESP32 firmware

Small Wi-Fi sensors for interactive projection. Each one sends JSON lines over UDP to Lumencast; the format is in [`crates/lumencast-sensors/PROTOCOL.md`](../crates/lumencast-sensors/PROTOCOL.md).

| Project | Board | What it sends |
|---|---|---|
| [`ld2450-radar/`](ld2450-radar/) | ESP32 DevKit + HLK-LD2450 24 GHz radar | Up to 3 people as positions on the floor, 10 times a second. It works in the dark and isn't confused by projector light. |
| [`esp32-cam/`](esp32-cam/) | AI-Thinker ESP32-CAM | An MJPEG camera stream for Lumencast camera surfaces and tracking. |
| [`sensor-node/`](sensor-node/) | ESP32 DevKit + VL53L1X, a button, a touch pad or piezo | `value distance`, `value button` and `touch` messages. |

All three share [`lib/Lumencast`](lib/Lumencast/), which handles:

- **Wi-Fi setup in a captive portal.** On first boot, or when the saved Wi-Fi can't be reached, the board opens a Wi-Fi network called `Lumencast-<name>`. Join it from a phone; a setup page opens (or go to `http://192.168.4.1`). Pick your Wi-Fi and fill in:
  - **Lumencast computer:** its IP address or name. Leave it empty to broadcast to the whole network, which works on most home and venue networks.
  - **port:** 9100.
  - **device name:** for example `radar-1`. It must be unique on the network.

  The settings are stored in the ESP32's flash (NVS), and the portal closes after 3 minutes. To open it again later, hold **BOOT** for 3 s (DevKit boards) or go to `http://<camera>/setup` (ESP32-CAM).
- **`hello` every 2 seconds,** so Lumencast lists the device even when nothing is happening.
- **Status LED.** Slow blink: looking for Wi-Fi. Fast blink: setup portal open. On: connected, with a short flicker off for each message sent.
- **Over-the-air updates (optional).** Set `-D LUMENCAST_OTA=1` and a password in `platformio.ini`, flash once over USB, then upload over Wi-Fi with `pio run -t upload --upload-port <name>.local` after adding `upload_protocol = espota` and `upload_flags = --auth=<password>`.

## Building and flashing

You need [PlatformIO](https://platformio.org/install/cli): the VS Code extension, or `pipx install platformio`.

```bash
cd firmware/ld2450-radar        # or esp32-cam, sensor-node
pio run                         # build
pio run -t upload               # flash over USB
pio device monitor              # serial log at 115200 baud
```

PlatformIO downloads the ESP32 toolchain and the libraries the first time.

Each project's README covers wiring, parts and how to see the device in Lumencast.

## Seeing devices in Lumencast

The editor's Inputs panel is still being built. Until it lands, run the bus listener on the Lumencast computer:

```bash
cargo run -p lumencast-sensors --example listen
```

It prints every device with its status (LIVE / silent / ERROR), every message, and the merged people. Allow incoming connections if the firewall asks (UDP 9100, TCP 9101, UDP 9000).

To test the whole chain without hardware, run `cargo run -p lumencast-sensors --example simulate` instead.

## Host tests

The LD2450 parser and the JSON writer are plain C++, so they're tested on the computer:

```bash
cd firmware
c++ -std=c++17 -Wall -Wextra -I ld2450-radar/src -I lib/Lumencast/src host-tests/host_test.cpp -o /tmp/lumencast_fw_test && /tmp/lumencast_fw_test
```

## Licences and credits

This firmware is GPL-3.0-or-later, like Lumencast. It builds on:

- [WiFiManager](https://github.com/tzapu/WiFiManager) by tzapu: MIT licence (the setup portal).
- [VL53L1X](https://github.com/pololu/vl53l1x-arduino) by Pololu, based on ST's VL53L1X API: BSD 3-clause licence (sensor-node only).
- [Arduino-ESP32](https://github.com/espressif/arduino-esp32), the [esp32-camera](https://github.com/espressif/esp32-camera) driver and the ESP-IDF HTTP server by Espressif: LGPL-2.1 and Apache-2.0.

All of these licences are GPL-3.0 compatible. The LD2450 parser was written for Lumencast from Hi-Link's published serial protocol (V1.03).

## Support and socials

- Portfolio: <https://ryyansafar.site>
- GitHub: <https://github.com/ryyansafar>
- Buy me a coffee: <https://buymeacoffee.com/ryyansafar>
- PayPal: <https://www.paypal.com/paypalme/ryyansafar>
- Razorpay: <https://razorpay.me/@ryyansafar>
