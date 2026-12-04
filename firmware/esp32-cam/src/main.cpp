// Lumencast firmware: AI-Thinker ESP32-CAM as a network camera for Lumencast. MJPEG stream at
// http://<camera>:81/stream (also /stream on port 80, which blocks the other pages while it
// runs), a still picture at /snapshot, settings at /control, mDNS name lumencast-<name>.local,
// and a `hello` over UDP every 2 s announcing the stream so Lumencast lists it by itself.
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
// Uses Espressif's esp32-camera driver and ESP-IDF HTTP server (Apache-2.0), bundled with the
// Arduino-ESP32 core.

#include <Arduino.h>
#include <ESPmDNS.h>
#include <Lumencast.h>
#include <Preferences.h>

#include "camera_pins.h"
#include "esp_camera.h"
#include "esp_http_server.h"
#include "esp_timer.h"

// Defaults; /control changes them at runtime and remembers them.
#ifndef CAM_FRAME_SIZE
#define CAM_FRAME_SIZE "vga"  // qvga 320x240, vga 640x480, svga 800x600, xga 1024x768, hd 1280x720
#endif
#ifndef CAM_JPEG_QUALITY
#define CAM_JPEG_QUALITY 12  // 4..63: lower is sharper and bigger. 10-15 suits Wi-Fi.
#endif
#ifndef CAM_FLIP
#define CAM_FLIP 0  // 1: turn the picture upside down (camera mounted the other way up)
#endif

#define FIRMWARE_VERSION "0.1.0"
#define STREAM_PORT 81
#define BOUNDARY "lumencastframe"

static const char* const CAPS[] = {"mjpeg", "snapshot"};
// GPIO0 is the camera clock on this board, so there is no setup button: the setup portal
// opens when Wi-Fi fails at boot, or from http://<camera>/setup.
static lumencast::Node node({"esp32-cam", FIRMWARE_VERSION, "cam-1", CAPS, 2, RED_LED_GPIO_NUM, true, -1});

struct Size {
  const char* name;
  framesize_t size;
};
static const Size SIZES[] = {{"qvga", FRAMESIZE_QVGA}, {"vga", FRAMESIZE_VGA}, {"svga", FRAMESIZE_SVGA},
                             {"xga", FRAMESIZE_XGA},   {"hd", FRAMESIZE_HD}};

static char sizeName[8] = CAM_FRAME_SIZE;
static int quality = CAM_JPEG_QUALITY;
static volatile uint32_t streamedFrames = 0;
static volatile bool wantPortal = false;
static IPAddress announcedIp;

static const Size* findSize(const char* name) {
  for (const Size& s : SIZES)
    if (strcasecmp(s.name, name) == 0) return &s;
  return nullptr;
}

static void loadCameraSettings() {
  Preferences p;
  p.begin("lumencast-cam", true);
  if (p.isKey("size")) p.getString("size", sizeName, sizeof sizeName);
  quality = p.getInt("quality", quality);
  p.end();
  if (!findSize(sizeName)) strcpy(sizeName, "vga");
  quality = constrain(quality, 4, 63);
}

static void saveCameraSettings() {
  Preferences p;
  p.begin("lumencast-cam", false);
  p.putString("size", sizeName);
  p.putInt("quality", quality);
  p.end();
}

static bool startCamera() {
  camera_config_t c = {};
  c.ledc_channel = LEDC_CHANNEL_0;
  c.ledc_timer = LEDC_TIMER_0;
  c.pin_d0 = Y2_GPIO_NUM;
  c.pin_d1 = Y3_GPIO_NUM;
  c.pin_d2 = Y4_GPIO_NUM;
  c.pin_d3 = Y5_GPIO_NUM;
  c.pin_d4 = Y6_GPIO_NUM;
  c.pin_d5 = Y7_GPIO_NUM;
  c.pin_d6 = Y8_GPIO_NUM;
  c.pin_d7 = Y9_GPIO_NUM;
  c.pin_xclk = XCLK_GPIO_NUM;
  c.pin_pclk = PCLK_GPIO_NUM;
  c.pin_vsync = VSYNC_GPIO_NUM;
  c.pin_href = HREF_GPIO_NUM;
  c.pin_sccb_sda = SIOD_GPIO_NUM;
  c.pin_sccb_scl = SIOC_GPIO_NUM;
  c.pin_pwdn = PWDN_GPIO_NUM;
  c.pin_reset = RESET_GPIO_NUM;
  c.xclk_freq_hz = 20000000;
  c.pixel_format = PIXFORMAT_JPEG;
  c.frame_size = findSize(sizeName)->size;
  c.jpeg_quality = quality;
  // Two buffers in PSRAM and "latest" grabbing: the stream always sends the newest picture.
  bool psram = psramFound();
  c.fb_count = psram ? 2 : 1;
  c.fb_location = psram ? CAMERA_FB_IN_PSRAM : CAMERA_FB_IN_DRAM;
  c.grab_mode = psram ? CAMERA_GRAB_LATEST : CAMERA_GRAB_WHEN_EMPTY;
  if (!psram && c.frame_size > FRAMESIZE_VGA) c.frame_size = FRAMESIZE_VGA;
  esp_err_t err = esp_camera_init(&c);
  if (err != ESP_OK) {
    Serial.printf("[lumencast] camera init failed: 0x%x (check the ribbon cable)\n", err);
    return false;
  }
  sensor_t* s = esp_camera_sensor_get();
  if (CAM_FLIP) {
    s->set_vflip(s, 1);
    s->set_hmirror(s, 1);
  }
  return true;
}

static esp_err_t streamHandler(httpd_req_t* req) {
  httpd_resp_set_type(req, "multipart/x-mixed-replace;boundary=" BOUNDARY);
  httpd_resp_set_hdr(req, "Access-Control-Allow-Origin", "*");
  httpd_resp_set_hdr(req, "Cache-Control", "no-cache");
  char part[160];
  esp_err_t res = ESP_OK;
  while (res == ESP_OK) {
    camera_fb_t* fb = esp_camera_fb_get();
    if (!fb) {
      Serial.println("[lumencast] camera capture failed");
      res = ESP_FAIL;
      break;
    }
    int64_t us = esp_timer_get_time();
    int n = snprintf(part, sizeof part,
                     "\r\n--" BOUNDARY "\r\nContent-Type: image/jpeg\r\nContent-Length: %u\r\nX-Timestamp: %lld.%06lld\r\n\r\n",
                     static_cast<unsigned>(fb->len), us / 1000000, us % 1000000);
    res = httpd_resp_send_chunk(req, part, n);
    if (res == ESP_OK) res = httpd_resp_send_chunk(req, reinterpret_cast<const char*>(fb->buf), fb->len);
    esp_camera_fb_return(fb);
    streamedFrames = streamedFrames + 1;
  }
  return res;
}

static esp_err_t snapshotHandler(httpd_req_t* req) {
  camera_fb_t* fb = esp_camera_fb_get();
  if (!fb) {
    httpd_resp_send_500(req);
    return ESP_FAIL;
  }
  httpd_resp_set_type(req, "image/jpeg");
  httpd_resp_set_hdr(req, "Access-Control-Allow-Origin", "*");
  httpd_resp_set_hdr(req, "Cache-Control", "no-cache");
  esp_err_t res = httpd_resp_send(req, reinterpret_cast<const char*>(fb->buf), fb->len);
  esp_camera_fb_return(fb);
  return res;
}

static void statusJson(char* buf, size_t cap) {
  lumencast::JsonOut j(buf, cap);
  j.raw("{").key("device").str(node.name()).raw(",").key("kind").str("esp32-cam").raw(",").key("fw").str(FIRMWARE_VERSION);
  j.raw(",").key("framesize").str(sizeName).raw(",").key("quality").uint(quality);
  j.raw(",").key("frames").uint(streamedFrames).raw(",").key("rssi").num(WiFi.RSSI(), 0);
  j.raw(",").key("psram").raw(psramFound() ? "true" : "false").raw("}");
}

// /control?framesize=svga&quality=10
static esp_err_t controlHandler(httpd_req_t* req) {
  char query[96] = {0}, value[16] = {0};
  if (httpd_req_get_url_query_str(req, query, sizeof query) == ESP_OK) {
    sensor_t* s = esp_camera_sensor_get();
    if (httpd_query_key_value(query, "framesize", value, sizeof value) == ESP_OK) {
      const Size* size = findSize(value);
      if (!size || (!psramFound() && size->size > FRAMESIZE_VGA)) {
        httpd_resp_send_err(req, HTTPD_400_BAD_REQUEST, "framesize: qvga, vga, svga, xga or hd (above vga needs PSRAM)");
        return ESP_FAIL;
      }
      s->set_framesize(s, size->size);
      strcpy(sizeName, size->name);
    }
    if (httpd_query_key_value(query, "quality", value, sizeof value) == ESP_OK) {
      quality = constrain(atoi(value), 4, 63);
      s->set_quality(s, quality);
    }
    saveCameraSettings();
  }
  char buf[256];
  statusJson(buf, sizeof buf);
  httpd_resp_set_type(req, "application/json");
  httpd_resp_set_hdr(req, "Access-Control-Allow-Origin", "*");
  return httpd_resp_sendstr(req, buf);
}

static esp_err_t setupHandler(httpd_req_t* req) {
  wantPortal = true;
  httpd_resp_set_type(req, "text/plain");
  return httpd_resp_sendstr(req, "Opening the Wi-Fi setup portal: join the Lumencast-... network.\n");
}

static esp_err_t indexHandler(httpd_req_t* req) {
  char page[1400];
  String ip = WiFi.localIP().toString();
  snprintf(page, sizeof page,
           "<!doctype html><meta name=viewport content='width=device-width'><title>Lumencast %s</title>"
           "<body style='font-family:sans-serif;max-width:40em;margin:1em auto'>"
           "<h1>Lumencast camera %s</h1>"
           "<p>Stream for Lumencast: <code>http://%s:%d/stream</code> (or <code>http://lumencast-%s.local:%d/stream</code>)"
           "<p><img src='/snapshot' style='max-width:100%%'>"
           "<form action='/control'><p>Size <select name=framesize>"
           "<option%s>qvga<option%s>vga<option%s>svga<option%s>xga<option%s>hd</select> "
           "Quality <input name=quality type=number min=4 max=63 value=%d> (lower is sharper) "
           "<button>Apply</button></form>"
           "<p><a href='/snapshot'>Snapshot</a> &middot; <a href='/control'>Status</a> &middot; "
           "<a href='/setup'>Wi-Fi setup</a> &middot; firmware %s",
           node.name(), node.name(), ip.c_str(), STREAM_PORT, node.name(), STREAM_PORT,
           strcmp(sizeName, "qvga") ? "" : " selected", strcmp(sizeName, "vga") ? "" : " selected",
           strcmp(sizeName, "svga") ? "" : " selected", strcmp(sizeName, "xga") ? "" : " selected",
           strcmp(sizeName, "hd") ? "" : " selected", quality, FIRMWARE_VERSION);
  httpd_resp_set_type(req, "text/html");
  return httpd_resp_sendstr(req, page);
}

static httpd_handle_t startServer(uint16_t port, uint16_t ctrlPort, bool all) {
  httpd_config_t cfg = HTTPD_DEFAULT_CONFIG();
  cfg.server_port = port;
  cfg.ctrl_port = ctrlPort;
  cfg.max_uri_handlers = 8;
  cfg.lru_purge_enable = true;
  httpd_handle_t h = nullptr;
  if (httpd_start(&h, &cfg) != ESP_OK) {
    Serial.printf("[lumencast] could not start the web server on port %u\n", port);
    return nullptr;
  }
  httpd_uri_t stream = {"/stream", HTTP_GET, streamHandler, nullptr};
  httpd_register_uri_handler(h, &stream);
  if (all) {
    httpd_uri_t pages[] = {{"/", HTTP_GET, indexHandler, nullptr},
                           {"/snapshot", HTTP_GET, snapshotHandler, nullptr},
                           {"/control", HTTP_GET, controlHandler, nullptr},
                           {"/setup", HTTP_GET, setupHandler, nullptr}};
    for (httpd_uri_t& u : pages) httpd_register_uri_handler(h, &u);
  }
  return h;
}

static void announce() {
  IPAddress ip = WiFi.localIP();
  if (ip == announcedIp) return;
  announcedIp = ip;
  char url[96];
  snprintf(url, sizeof url, "http://%s:%d/stream", ip.toString().c_str(), STREAM_PORT);
  node.setUrl(url);
  Serial.printf("[lumencast] streaming at %s\n", url);
}

void setup() {
  Serial.begin(115200);
  Serial.printf("\n[lumencast] ESP32-CAM node %s\n", FIRMWARE_VERSION);
  pinMode(FLASH_LED_GPIO_NUM, OUTPUT);
  digitalWrite(FLASH_LED_GPIO_NUM, LOW);
  loadCameraSettings();
  if (!startCamera()) {
    delay(3000);
    ESP.restart();
  }
  node.begin();
  char host[48];
  snprintf(host, sizeof host, "lumencast-%s", node.name());
  if (MDNS.begin(host)) {
    MDNS.addService("http", "tcp", 80);
    MDNS.addServiceTxt("http", "tcp", "lumencast", "esp32-cam");
    Serial.printf("[lumencast] also at http://%s.local\n", host);
  }
  startServer(80, 32768, true);
  startServer(STREAM_PORT, 32769, false);
}

void loop() {
  if (wantPortal) {
    wantPortal = false;
    node.runPortal();
  }
  if (node.connected()) announce();
  node.loop();
  delay(5);
}
