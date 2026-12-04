// Lumencast firmware: a generic sensor node. A VL53L1X time-of-flight distance (`value
// distance`), a button (`value button`) and a capacitive or piezo touch input (`touch`), each
// switched on in config.h, sent to Lumencast over UDP with a `hello` every 2 s.
//
// Copyright (C) 2026 Ryyan Safar and the Lumencast contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//
// This program is free software: you can redistribute it and/or modify it under the terms of
// the GNU General Public License as published by the Free Software Foundation, either version 3
// of the License, or (at your option) any later version. This program is distributed in the
// hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for
// more details. You should have received a copy of the GNU General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.
//
// Uses the VL53L1X library by Pololu (BSD 3-clause, https://github.com/pololu/vl53l1x-arduino).

#include <Arduino.h>
#include <Lumencast.h>

#include "config.h"

#if TOF_ENABLED
#include <VL53L1X.h>
#include <Wire.h>
#endif

#define FIRMWARE_VERSION "0.1.0"

static const char* const CAPS[] = {
#if TOF_ENABLED
    "value:distance",
#endif
#if BUTTON_ENABLED
    "value:button",
#endif
#if TOUCH_MODE != TOUCH_NONE
    "touch",
#endif
    "value"};
static lumencast::Node node({"sensor-node", FIRMWARE_VERSION, "node-1", CAPS, sizeof CAPS / sizeof CAPS[0],
                             STATUS_LED_PIN, STATUS_LED_ACTIVE_LOW != 0, SETUP_BUTTON_PIN});

[[maybe_unused]] static void sendValue(const char* name, double value) {
  char buf[160];
  lumencast::JsonOut j(buf, sizeof buf);
  if (lumencast::writeValue(j, node.name(), name, value)) node.send(j);
}

[[maybe_unused]] static void sendTouch(const char* phase, double pressure) {
  char buf[200];
  lumencast::JsonOut j(buf, sizeof buf);
  if (lumencast::writeTouch(j, node.name(), TOUCH_ID, TOUCH_SURFACE, TOUCH_U, TOUCH_V, pressure, phase)) node.send(j);
}

// ---- Distance ----
#if TOF_ENABLED
static VL53L1X tof;
static bool tofOk = false;
static double lastDistance = -1;
static uint32_t lastDistanceMs = 0, lastValidMs = 0, lastTofRetry = 0;

static bool startTof() {
  Wire.begin(TOF_SDA_PIN, TOF_SCL_PIN);
  Wire.setClock(400000);
  tof.setTimeout(500);
  if (!tof.init()) {
    Serial.println("[lumencast] VL53L1X not found: check SDA/SCL and 3.3 V");
    return false;
  }
  tof.setDistanceMode(TOF_LONG_RANGE ? VL53L1X::Long : VL53L1X::Short);
  tof.setMeasurementTimingBudget(TOF_TIMING_BUDGET_MS * 1000UL);
  tof.startContinuous(1000 / TOF_RATE_HZ);
  return true;
}

static void pollTof() {
  uint32_t now = millis();
  if (!tofOk) {
    if (now - lastTofRetry > 5000) {
      lastTofRetry = now;
      tofOk = startTof();
    }
    return;
  }
  if (!tof.dataReady()) {
    if (now - lastValidMs > 1000 && now - lastDistanceMs > 1000) {
      lastDistanceMs = now;
      sendValue("distance", TOF_NOTHING_M);
    }
    return;
  }
  uint16_t mm = tof.read(false);
  if (tof.timeoutOccurred()) {
    tofOk = false;
    return;
  }
  bool valid = tof.ranging_data.range_status == VL53L1X::RangeValid;
  double d = valid ? mm / 1000.0 : TOF_NOTHING_M;
  if (valid) lastValidMs = now;
  bool changed = fabs(d - lastDistance) >= TOF_MIN_CHANGE_M;
  if ((valid && changed) || now - lastDistanceMs > 1000) {
    lastDistance = d;
    lastDistanceMs = now;
    sendValue("distance", d);
  }
}
#endif

// ---- Button ----
#if BUTTON_ENABLED
static bool buttonDown = false, buttonRaw = false;
static uint32_t buttonChanged = 0, buttonSent = 0;

static void pollButton() {
  uint32_t now = millis();
  bool raw = (digitalRead(BUTTON_PIN) == LOW) == (BUTTON_ACTIVE_LOW != 0);
  if (raw != buttonRaw) {
    buttonRaw = raw;
    buttonChanged = now;
  }
  bool settled = now - buttonChanged >= BUTTON_DEBOUNCE_MS;
  if ((settled && buttonRaw != buttonDown) || now - buttonSent > 1000) {
    if (settled) buttonDown = buttonRaw;
    buttonSent = now;
    sendValue("button", buttonDown ? 1 : 0);
  }
}
#endif

// ---- Touch ----
#if TOUCH_MODE != TOUCH_NONE
static bool touching = false;
static uint32_t lastTouchMs = 0;
static float restLevel = 0;

static void calibrateTouch() {
  float sum = 0;
  for (int i = 0; i < 32; ++i) {
#if TOUCH_MODE == TOUCH_CAPACITIVE
    sum += touchRead(TOUCH_CAP_PIN);
#else
    sum += analogRead(TOUCH_PIEZO_PIN);
#endif
    delay(5);
  }
  restLevel = sum / 32;
  Serial.printf("[lumencast] touch resting level %.0f\n", restLevel);
}

static void pollTouch() {
  uint32_t now = millis();
  float pressure = 0;
#if TOUCH_MODE == TOUCH_CAPACITIVE
  float v = touchRead(TOUCH_CAP_PIN);
  bool active = v < restLevel * TOUCH_CAP_PERCENT / 100.0f;
  if (active) pressure = constrain((restLevel - v) / (restLevel * 0.5f), 0.1f, 1.0f);
  // Follow slow drift (humidity, temperature) while nobody touches it.
  if (!active && !touching) restLevel += (v - restLevel) * 0.001f;
#else
  float v = analogRead(TOUCH_PIEZO_PIN);
  bool active = v - restLevel > TOUCH_PIEZO_THRESHOLD;
  if (active) pressure = constrain((v - restLevel) / (4095.0f - restLevel), 0.05f, 1.0f);
#endif
  if (active) {
    lastTouchMs = now;
    if (!touching) {
      touching = true;
      sendTouch("down", pressure);
    }
  } else if (touching && now - lastTouchMs > TOUCH_RELEASE_MS) {
    touching = false;
    sendTouch("up", 0);
  }
}
#endif

void setup() {
  Serial.begin(115200);
  Serial.printf("\n[lumencast] sensor node %s\n", FIRMWARE_VERSION);
#if BUTTON_ENABLED
  pinMode(BUTTON_PIN, BUTTON_ACTIVE_LOW ? INPUT_PULLUP : INPUT_PULLDOWN);
#endif
#if TOUCH_MODE == TOUCH_PIEZO
  analogReadResolution(12);
#endif
  node.begin();
#if TOF_ENABLED
  tofOk = startTof();
#endif
#if TOUCH_MODE != TOUCH_NONE
  calibrateTouch();
#endif
}

void loop() {
#if TOF_ENABLED
  pollTof();
#endif
#if BUTTON_ENABLED
  pollButton();
#endif
#if TOUCH_MODE != TOUCH_NONE
  pollTouch();
#endif
  node.loop();
  delay(2);
}
