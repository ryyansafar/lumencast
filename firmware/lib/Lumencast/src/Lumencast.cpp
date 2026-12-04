// Lumencast firmware: shared node code (see Lumencast.h).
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
// Uses WiFiManager by tzapu (MIT licence, https://github.com/tzapu/WiFiManager).

#include "Lumencast.h"

#include <Preferences.h>
#include <Ticker.h>
#include <WiFiManager.h>

#if LUMENCAST_OTA
#include <ArduinoOTA.h>
#ifndef LUMENCAST_OTA_PASSWORD
#define LUMENCAST_OTA_PASSWORD "lumencast"
#endif
#endif

namespace lumencast {

static const uint32_t HELLO_MS = 2000;
static const uint32_t RESOLVE_MS = 30000;
static const uint32_t RECONNECT_MS = 10000;
static const uint32_t SETUP_HOLD_MS = 3000;
static const uint16_t PORTAL_SECONDS = 180;
static const uint16_t DEFAULT_PORT = 9100;

// The LED blinks from a timer while the (blocking) setup portal is open.
static Ticker portalBlink;
static int blinkPin = -1;
static bool blinkState = false;

static void blinkTick() {
  blinkState = !blinkState;
  if (blinkPin >= 0) digitalWrite(blinkPin, blinkState ? HIGH : LOW);
}

static void copyString(char* dst, size_t cap, const char* src) {
  strncpy(dst, src ? src : "", cap - 1);
  dst[cap - 1] = '\0';
}

Node::Node(const NodeOptions& options) : opt_(options) {
  memset(&settings_, 0, sizeof settings_);
  settings_.port = DEFAULT_PORT;
  copyString(settings_.name, sizeof settings_.name, options.defaultName);
}

void Node::loadSettings() {
  Preferences p;
  p.begin("lumencast", true);
  if (p.isKey("host")) p.getString("host", settings_.host, sizeof settings_.host);
  if (p.isKey("name")) p.getString("name", settings_.name, sizeof settings_.name);
  settings_.port = p.getUShort("port", DEFAULT_PORT);
  p.end();
  if (settings_.name[0] == '\0') copyString(settings_.name, sizeof settings_.name, opt_.defaultName);
  if (settings_.port == 0) settings_.port = DEFAULT_PORT;
}

void Node::saveSettings() {
  Preferences p;
  p.begin("lumencast", false);
  p.putString("host", settings_.host);
  p.putString("name", settings_.name);
  p.putUShort("port", settings_.port);
  p.end();
}

void Node::led(bool on) {
  if (opt_.ledPin < 0) return;
  digitalWrite(opt_.ledPin, (on != opt_.ledActiveLow) ? HIGH : LOW);
}

// Slow blink: looking for Wi-Fi. On: connected. A short flicker off: a message went out.
void Node::updateLed() {
  uint32_t now = millis();
  if (!connected()) {
    led((now / 500) % 2 == 0);
  } else {
    led(now - lastActivity_ > 30);
  }
}

bool Node::portal(bool onDemand) {
  char port[8];
  snprintf(port, sizeof port, "%u", settings_.port);
  WiFiManager wm;
  WiFiManagerParameter host("host", "Lumencast computer (IP address or name; empty = whole network)", settings_.host,
                            sizeof settings_.host - 1);
  WiFiManagerParameter portParam("port", "Lumencast UDP port", port, 6);
  WiFiManagerParameter name("name", "Device name (unique, e.g. radar-1)", settings_.name, sizeof settings_.name - 1);
  wm.addParameter(&host);
  wm.addParameter(&portParam);
  wm.addParameter(&name);
  bool save = false;
  wm.setSaveParamsCallback([&save]() { save = true; });
  wm.setSaveConfigCallback([&save]() { save = true; });
  wm.setBreakAfterConfig(true);
  wm.setConnectTimeout(20);
  wm.setConfigPortalTimeout(PORTAL_SECONDS);
  wm.setTitle("Lumencast");

  char ap[48];
  snprintf(ap, sizeof ap, "Lumencast-%s", settings_.name);
  if (opt_.ledPin >= 0) {
    blinkPin = opt_.ledPin;
    portalBlink.attach_ms(100, blinkTick);
  }
  Serial.printf("[lumencast] %s: join Wi-Fi '%s' and open http://192.168.4.1 to set up\n",
                onDemand ? "setup portal" : "no Wi-Fi yet", ap);
  bool ok = onDemand ? wm.startConfigPortal(ap) : wm.autoConnect(ap);
  portalBlink.detach();
  if (save) {
    copyString(settings_.host, sizeof settings_.host, host.getValue());
    copyString(settings_.name, sizeof settings_.name, name.getValue());
    long p = atol(portParam.getValue());
    settings_.port = (p > 0 && p < 65536) ? static_cast<uint16_t>(p) : DEFAULT_PORT;
    if (settings_.name[0] == '\0') copyString(settings_.name, sizeof settings_.name, opt_.defaultName);
    saveSettings();
    haveTarget_ = false;
    Serial.printf("[lumencast] saved: name %s, host '%s', port %u\n", settings_.name, settings_.host, settings_.port);
  }
  return ok && connected();
}

void Node::runPortal() { portal(true); }

bool Node::begin() {
  if (opt_.ledPin >= 0) pinMode(opt_.ledPin, OUTPUT);
  if (opt_.setupButtonPin >= 0) pinMode(opt_.setupButtonPin, INPUT_PULLUP);
  led(false);
  loadSettings();
  WiFi.mode(WIFI_STA);
  WiFi.setAutoReconnect(true);
  WiFi.setHostname(settings_.name);
  bool ok = portal(false);
  // A Wi-Fi network with power saving on adds 100+ ms of delay to every packet.
  WiFi.setSleep(false);
  udp_.begin(0);
#if LUMENCAST_OTA
  ArduinoOTA.setHostname(settings_.name);
  ArduinoOTA.setPassword(LUMENCAST_OTA_PASSWORD);
  ArduinoOTA.begin();
#endif
  if (ok) {
    Serial.printf("[lumencast] %s connected as %s, sending to %s:%u\n", settings_.name,
                  WiFi.localIP().toString().c_str(), settings_.host[0] ? settings_.host : "(broadcast)", settings_.port);
  }
  resolveHost();
  return ok;
}

void Node::resolveHost() {
  lastResolve_ = millis();
  if (settings_.host[0] == '\0') {
    target_ = IPAddress(255, 255, 255, 255);
    haveTarget_ = true;
    return;
  }
  IPAddress ip;
  if (ip.fromString(settings_.host) || (connected() && WiFi.hostByName(settings_.host, ip) == 1)) {
    target_ = ip;
    haveTarget_ = true;
  } else {
    haveTarget_ = false;
  }
}

void Node::setUrl(const char* url) { copyString(url_, sizeof url_, url); }

void Node::sendHello() {
  char buf[384];
  JsonOut j(buf, sizeof buf);
  if (writeHello(j, settings_.name, opt_.kind, opt_.firmware, opt_.caps, opt_.ncaps, url_)) send(j);
}

bool Node::send(const char* json, size_t len) {
  if (!connected()) return false;
  if (!haveTarget_ && millis() - lastResolve_ > 2000) resolveHost();
  if (!haveTarget_) return false;
  if (!udp_.beginPacket(target_, settings_.port)) return false;
  udp_.write(reinterpret_cast<const uint8_t*>(json), len);
  bool ok = udp_.endPacket() == 1;
  if (ok) lastActivity_ = millis();
  return ok;
}

void Node::loop() {
  uint32_t now = millis();
#if LUMENCAST_OTA
  ArduinoOTA.handle();
#endif
  if (!connected() && now - lastReconnect_ > RECONNECT_MS) {
    lastReconnect_ = now;
    WiFi.reconnect();
  }
  if (now - lastHello_ >= HELLO_MS) {
    lastHello_ = now;
    sendHello();
  }
  if (settings_.host[0] && now - lastResolve_ > RESOLVE_MS) resolveHost();
  if (opt_.setupButtonPin >= 0) {
    if (digitalRead(opt_.setupButtonPin) == LOW) {
      if (buttonSince_ == 0) buttonSince_ = now ? now : 1;
      if (now - buttonSince_ > SETUP_HOLD_MS) {
        buttonSince_ = 0;
        portal(true);
      }
    } else {
      buttonSince_ = 0;
    }
  }
  updateLed();
}

}  // namespace lumencast
