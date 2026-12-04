// Lumencast firmware: HLK-LD2450 24 GHz radar node. Reads up to 3 people from the radar on
// UART2 and sends them to Lumencast as `people` messages (frame_space "device", metres) at
// the radar's rate (10 per second), plus a `hello` every 2 s.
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

#include <Arduino.h>
#include <Lumencast.h>

#include "ld2450.h"

// Pins and options; override any of them with -D flags in platformio.ini.
#ifndef RADAR_RX_PIN
#define RADAR_RX_PIN 16  // ESP32 GPIO16 (RX2) <- LD2450 TX
#endif
#ifndef RADAR_TX_PIN
#define RADAR_TX_PIN 17  // ESP32 GPIO17 (TX2) -> LD2450 RX
#endif
#ifndef RADAR_BAUD
#define RADAR_BAUD 256000
#endif
// 1 if people walking to the radar's right show up moving left in Lumencast (radar mounted
// upside down, or the other convention): mirrors x.
#ifndef LD2450_FLIP_X
#define LD2450_FLIP_X 0
#endif
#ifndef STATUS_LED_PIN
#define STATUS_LED_PIN 2  // the blue LED on most ESP32 DevKit boards
#endif
#ifndef SETUP_BUTTON_PIN
#define SETUP_BUTTON_PIN 0  // BOOT: hold 3 s to open the Wi-Fi setup portal
#endif

#define FIRMWARE_VERSION "0.1.0"

static const char* const CAPS[] = {"people"};
static lumencast::Node node(
    {"ld2450", FIRMWARE_VERSION, "radar-1", CAPS, 1, STATUS_LED_PIN, false, SETUP_BUTTON_PIN});
static ld2450::Parser parser;
static uint32_t frameNumber = 0;
static uint32_t lastFrameMs = 0;
static uint32_t lastWarnMs = 0;

static void sendPeople(const ld2450::Frame& f) {
  char buf[512];
  lumencast::JsonOut j(buf, sizeof buf);
  j.raw("{").key("type").str("people").raw(",").key("device").str(node.name());
  j.raw(",").key("frame").uint(++frameNumber).raw(",").key("t").num(millis() / 1000.0, 3);
  j.raw(",").key("frame_space").str("device").raw(",").key("people").raw("[");
  bool first = true;
  for (size_t i = 0; i < ld2450::TARGETS; ++i) {
    const ld2450::Target& t = f.targets[i];
    if (!t.present) continue;
    if (!first) j.raw(",");
    first = false;
    // Device frame: x across the radar's front, z straight out from it, metres. No y: the
    // person stands on the floor.
    double x = (LD2450_FLIP_X ? -t.x_mm : t.x_mm) / 1000.0;
    double z = t.y_mm / 1000.0;
    j.raw("{").key("id").uint(i + 1).raw(",").key("x").num(x).raw(",").key("z").num(z);
    j.raw(",").key("speed").num(t.speed_cms / 100.0, 2).raw("}");
  }
  j.raw("]}");
  node.send(j);
}

void setup() {
  Serial.begin(115200);
  Serial2.setRxBufferSize(1024);
  Serial2.begin(RADAR_BAUD, SERIAL_8N1, RADAR_RX_PIN, RADAR_TX_PIN);
  Serial.printf("\n[lumencast] LD2450 radar node %s, radar on RX %d / TX %d at %d baud\n", FIRMWARE_VERSION,
                RADAR_RX_PIN, RADAR_TX_PIN, RADAR_BAUD);
  node.begin();
  lastFrameMs = millis();
}

void loop() {
  while (Serial2.available() > 0) {
    if (parser.push(static_cast<uint8_t>(Serial2.read()))) {
      lastFrameMs = millis();
      sendPeople(parser.frame());
    }
  }
  uint32_t now = millis();
  if (now - lastFrameMs > 3000 && now - lastWarnMs > 5000) {
    lastWarnMs = now;
    Serial.printf("[lumencast] no reports from the radar for %lu s (frames %lu, broken %lu): check wiring and 5 V\n",
                  static_cast<unsigned long>((now - lastFrameMs) / 1000), static_cast<unsigned long>(parser.frames()),
                  static_cast<unsigned long>(parser.errors()));
  }
  node.loop();
}
