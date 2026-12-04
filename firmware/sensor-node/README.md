# Generic sensor node

An ESP32 with any combination of:

| Input | Sends |
|---|---|
| **VL53L1X** time-of-flight distance sensor | `value distance` in metres, up to 20 times a second. When nothing is in range it sends 4.0 (`TOF_NOTHING_M`), once a second. |
| **A button** | `value button`: 1 when pressed, 0 when released, on every change and once a second. |
| **A touch input**: a capacitive pad (foil, copper tape, a wire behind paint) or a **piezo disc** (knock or tap) | `touch` with phase `down` when touched and `up` when released, at a surface point you set |

Choose what is fitted, and the pins, thresholds and touch position, in [`src/config.h`](src/config.h).

The distance works as a "someone is close to the wall" or "how far is the hand" input. Lumencast can place the reading in the room with the node's mount: `Mount::ahead(distance)`.

## Parts

- ESP32 DevKit (ESP32-WROOM-32 DevKitC or DOIT DevKit V1).
- VL53L1X breakout (Pololu #3415, the Adafruit 4-pin board, or a "GY-VL53L1X" / "VL53L1X ToF" board with 3.3 V I²C).
- A momentary push button.
- For capacitive touch: a piece of copper tape, aluminium foil or any wire. For knock touch: a 27 mm piezo disc and a 1 MΩ resistor.
- Jumper wires and a USB cable or 5 V supply.

## Wiring

```
   VL53L1X               ESP32 DevKit
 ┌─────────┐           ┌──────────────┐
 │     VIN ├───────────┤ 3V3          │
 │     GND ├───────────┤ GND          │
 │     SDA ├───────────┤ GPIO21       │
 │     SCL ├───────────┤ GPIO22       │
 └─────────┘           │              │
                       │       GPIO27 ├────[ button ]──── GND
                       │              │
   touch pad ──────────┤ GPIO4 (T0)   │   (capacitive touch)
                       │              │
                       │       GPIO34 ├────┬──── piezo red     (piezo touch,
                       │              │  [1 MΩ]                 instead of the pad)
                       │          GND ├────┴──── piezo black
                       └──────────────┘
```

- **VL53L1X:** 3.3 V, I²C on GPIO21 (SDA) and GPIO22 (SCL).
- **Button:** between GPIO27 and GND. The internal pull-up is used.
- **Capacitive touch:** any conductor on GPIO4 (touch channel T0). Keep the wire short. It calibrates at boot, so don't touch it while it starts.
- **Piezo:** on GPIO34 (an input-only ADC pin), with a 1 MΩ resistor from GPIO34 to GND to drain the charge. Set `TOUCH_MODE TOUCH_PIEZO` in `config.h`.

## Flashing

```bash
cd firmware/sensor-node
pio run -t upload && pio device monitor
```

On first boot the setup portal opens as the `Lumencast-node-1` Wi-Fi network (see [../README.md](../README.md)). Hold **BOOT** for 3 s to reopen it later.

## Seeing it in Lumencast

Run `cargo run -p lumencast-sensors --example listen`. You should see:

```
node-1  sensor-node  udp  ...  distance 0.734  [LIVE]
   18.220  node-1   value distance = 0.734
   19.051  node-1   touch Down id 0 surface Some(0) uv (0.50, 0.50)
```

In code, `snapshot.value("node-1", "distance")` reads the newest distance. `bus.take_touches()` returns the touches.
