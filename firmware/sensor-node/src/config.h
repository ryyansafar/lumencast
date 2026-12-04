// Lumencast firmware: what the generic sensor node reads and sends. Edit, then `pio run -t upload`.
//
// Copyright (C) 2026 Ryyan Safar and the Lumencast contributors
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

// ---- Board ----
#define STATUS_LED_PIN 2          // blue LED on most ESP32 DevKits (-1: none)
#define STATUS_LED_ACTIVE_LOW 0
#define SETUP_BUTTON_PIN 0        // BOOT: hold 3 s to open the Wi-Fi setup portal (-1: none)

// ---- VL53L1X time-of-flight distance -> `value distance` (metres) ----
#define TOF_ENABLED 1
#define TOF_SDA_PIN 21
#define TOF_SCL_PIN 22
#define TOF_RATE_HZ 20            // readings per second (at most 1000 / TOF_TIMING_BUDGET_MS)
#define TOF_TIMING_BUDGET_MS 33   // 20..1000: longer is steadier and reaches further
#define TOF_LONG_RANGE 1          // 1: up to ~4 m in the dark, 0: short mode, ~1.3 m, better in daylight
#define TOF_NOTHING_M 4.0         // sent when nothing is in range (once a second)
#define TOF_MIN_CHANGE_M 0.005    // smaller changes are not sent (except a refresh every second)

// ---- Button -> `value button` (1 pressed, 0 released) ----
#define BUTTON_ENABLED 1
#define BUTTON_PIN 27
#define BUTTON_ACTIVE_LOW 1       // button between the pin and GND, internal pull-up
#define BUTTON_DEBOUNCE_MS 25

// ---- Touch -> `touch` (phase down, then up) ----
#define TOUCH_NONE 0
#define TOUCH_CAPACITIVE 1        // a wire or foil pad on an ESP32 touch pin
#define TOUCH_PIEZO 2             // a piezo disc on an ADC pin (knock / tap)
#define TOUCH_MODE TOUCH_CAPACITIVE
#define TOUCH_CAP_PIN T0          // T0 = GPIO4
#define TOUCH_CAP_PERCENT 70      // touched below this % of the untouched reading
#define TOUCH_PIEZO_PIN 34        // ADC1 pin (input only)
#define TOUCH_PIEZO_THRESHOLD 400 // 0..4095 above the resting level
#define TOUCH_RELEASE_MS 120      // no touch for this long ends it
// Where the touch lands in Lumencast: a surface index (-1: none) and a point on it (0..1).
#define TOUCH_SURFACE 0
#define TOUCH_U 0.5
#define TOUCH_V 0.5
#define TOUCH_ID 0
