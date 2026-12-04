# LD2450 radar node

An ESP32 reads the **HLK-LD2450** 24 GHz mmWave radar and sends up to 3 people to Lumencast, 10 times a second. Each person is a position on the floor in metres, in the radar's own frame: `people` messages with `"frame_space":"device"`. The node also sends a `hello` every 2 s.

The radar sees people in the dark, through thin fabric, and while a projector is shining on them. It can't see height, hands or heads: Lumencast merges it with the camera for those.

## Parts

- ESP32 DevKit (ESP32-WROOM-32 "DevKitC" or "DOIT ESP32 DevKit V1").
- HLK-LD2450 radar module. It comes with a 4-pin 1.25 mm cable, or buy a pigtail.
- 4 jumper wires (female–female for a DevKit with pins).
- A USB cable and a 5 V USB power supply of at least 1 A.

## Wiring

```
  HLK-LD2450                ESP32 DevKit
 ┌───────────┐            ┌──────────────┐
 │        5V ├────────────┤ 5V (VIN)     │
 │       GND ├────────────┤ GND          │
 │        TX ├────────────┤ GPIO16 (RX2) │
 │        RX ├────────────┤ GPIO17 (TX2) │
 └───────────┘            └──────────────┘
   front (antennas) faces into the room
```

- The radar needs **5 V** (about 100 mA). Its serial lines are 3.3 V, so it connects straight to the ESP32.
- It talks at **256000 baud**. The pins and options can be changed in `platformio.ini`: `RADAR_RX_PIN`, `RADAR_TX_PIN`, `LD2450_FLIP_X`.

## Mounting

Mount the radar on or near the main wall at about **1.0 to 1.5 m** high, facing into the room, level or tilted slightly down.

- Its field of view is about ±60° and its range is up to about 6 m.
- x in its frame is across its front, and z is straight out from it.
- Measure where it sits and enter that as the device's mount in Lumencast: position in metres from the wall's bottom-left corner, yaw if it is turned, and pitch if it is tilted down.

Walk to the radar's right. If Lumencast shows you moving left, set `-D LD2450_FLIP_X=1`.

## Flashing

```bash
cd firmware/ld2450-radar
pio run -t upload && pio device monitor
```

On first boot the setup portal opens as the `Lumencast-radar-1` Wi-Fi network (see [../README.md](../README.md)). Name each radar uniquely: `radar-1`, `radar-2`, and so on.

The serial log shows the IP address, and warns if the radar sends nothing (wiring, or no 5 V).

## Seeing it in Lumencast

Run `cargo run -p lumencast-sensors --example listen` on the Lumencast computer. You should see:

```
radar-1  ld2450  udp  ...  2 people  [LIVE]
   12.104  radar-1   people [Device] #1 (-0.42, 2.31)  #2 (0.90, 3.05)
```

An empty room shows `nobody`. If the device never appears:

- Check that the computer and the ESP32 are on the same Wi-Fi.
- Allow UDP 9100 in the firewall.
- If broadcasts are blocked, set the computer's IP address in the setup portal.

## How the parser works

[`src/ld2450.h`](src/ld2450.h) was written from Hi-Link's serial protocol (V1.03). Each report is 30 bytes:

```
AA FF 03 00 | target 1 | target 2 | target 3 | 55 CC
```

- Each target is 8 bytes: x (mm), y (mm), speed (cm/s) and distance resolution (mm), all little-endian.
- x, y and speed are sign-magnitude: the top bit set means positive.
- An empty target slot is all zeros.
- The parser resynchronises after lost bytes and skips command acknowledgements.

It is tested on the host: see [../README.md](../README.md#host-tests).
