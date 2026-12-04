// Lumencast firmware: what every Lumencast ESP32 node shares. Wi-Fi setup through a captive
// portal (WiFiManager), settings in NVS, UDP to the Lumencast computer, a `hello` every 2 s,
// a status LED and optional over-the-air updates.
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

#pragma once

#include <Arduino.h>
#include <WiFi.h>
#include <WiFiUdp.h>

#include "lumencast_json.h"

namespace lumencast {

// Kept in NVS (namespace "lumencast"); edited in the setup portal.
struct Settings {
  // The Lumencast computer's IP address or name. Empty: broadcast to the whole network.
  char host[64];
  uint16_t port;
  // This device's name in Lumencast, e.g. "radar-1". Must be unique on the network.
  char name[32];
};

struct NodeOptions {
  const char* kind;          // "ld2450", "esp32-cam", "sensor-node"
  const char* firmware;      // version string
  const char* defaultName;   // used until one is set in the portal
  const char* const* caps;   // what it sends, for `hello`
  size_t ncaps;
  int ledPin;                // -1: no LED
  bool ledActiveLow;
  int setupButtonPin;        // held 3 s at runtime: opens the setup portal. -1: none.
};

class Node {
 public:
  explicit Node(const NodeOptions& options);

  // Reads the settings, connects to Wi-Fi (opening the setup portal "Lumencast-<name>" when it
  // cannot), starts UDP and OTA. Returns false when Wi-Fi is not connected yet; `loop()` keeps
  // trying in the background.
  bool begin();

  // Call often: sends `hello` every 2 s, drives the LED, handles OTA, the setup button and
  // Wi-Fi reconnects.
  void loop();

  // Sends one JSON line to the Lumencast computer. False if not connected or the send failed.
  bool send(const char* json, size_t len);
  bool send(const JsonOut& j) { return j.ok() && send(j.c_str(), j.len()); }

  // Extra `url` announced in `hello` (the ESP32-CAM's stream address).
  void setUrl(const char* url);

  const Settings& settings() const { return settings_; }
  const char* name() const { return settings_.name; }
  bool connected() const { return WiFi.status() == WL_CONNECTED; }

  // Opens the setup portal now (blocks until saved or 3 minutes pass).
  void runPortal();

 private:
  void loadSettings();
  void saveSettings();
  bool portal(bool onDemand);
  void resolveHost();
  void sendHello();
  void led(bool on);
  void updateLed();

  NodeOptions opt_;
  Settings settings_;
  WiFiUDP udp_;
  IPAddress target_;
  bool haveTarget_ = false;
  uint32_t lastHello_ = 0;
  uint32_t lastResolve_ = 0;
  uint32_t lastActivity_ = 0;
  uint32_t buttonSince_ = 0;
  uint32_t lastReconnect_ = 0;
  char url_[96] = {0};
};

}  // namespace lumencast
