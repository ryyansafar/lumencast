// Lumencast firmware: host tests for the LD2450 parser and the JSON writer.
//   cd firmware && c++ -std=c++17 -Wall -Wextra -I ld2450-radar/src -I lib/Lumencast/src host-tests/host_test.cpp -o /tmp/lumencast_fw_test && /tmp/lumencast_fw_test
//
// Copyright (C) 2026 Ryyan Safar and the Lumencast contributors
// SPDX-License-Identifier: GPL-3.0-or-later

#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "ld2450.h"
#include "lumencast_json.h"

static size_t feed(ld2450::Parser& p, const uint8_t* bytes, size_t n) {
  size_t frames = 0;
  for (size_t i = 0; i < n; ++i) frames += p.push(bytes[i]) ? 1 : 0;
  return frames;
}

static void vendor_example() {
  // From the protocol document: one target at x -782 mm, y 1713 mm, -16 cm/s, 320 mm gates.
  const uint8_t f[] = {0xAA, 0xFF, 0x03, 0x00, 0x0E, 0x03, 0xB1, 0x86, 0x10, 0x00, 0x40, 0x01, 0, 0, 0, 0, 0,
                       0,    0,    0,    0,    0,    0,    0,    0,    0,    0,    0,    0x55, 0xCC};
  static_assert(sizeof f == ld2450::FRAME_BYTES, "30 bytes");
  ld2450::Parser p;
  assert(feed(p, f, sizeof f) == 1);
  const ld2450::Target& t = p.frame().targets[0];
  assert(t.present && t.x_mm == -782 && t.y_mm == 1713 && t.speed_cms == -16 && t.resolution_mm == 320);
  assert(!p.frame().targets[1].present && !p.frame().targets[2].present);
  assert(p.frame().count() == 1);
  // The user guide's example: (-272, 850).
  const uint8_t g[] = {0xAA, 0xFF, 0x03, 0x00, 0x10, 0x01, 0x52, 0x83, 0x00, 0x00, 0x68, 0x01, 0, 0, 0, 0, 0,
                       0,    0,    0,    0,    0,    0,    0,    0,    0,    0,    0,    0x55, 0xCC};
  assert(feed(p, g, sizeof g) == 1);
  assert(p.frame().targets[0].x_mm == -272 && p.frame().targets[0].y_mm == 850);
  assert(ld2450::decode(0x8000 | 1234) == 1234 && ld2450::decode(1234) == -1234 && ld2450::decode(0) == 0);
}

static void resynchronises_after_noise() {
  const uint8_t good[] = {0xAA, 0xFF, 0x03, 0x00, 0x0E, 0x83, 0xB1, 0x86, 0x10, 0x80, 0x40, 0x01, 0, 0, 0, 0, 0,
                          0,    0,    0,    0,    0,    0,    0,    0,    0,    0,    0,    0x55, 0xCC};
  uint8_t stream[200];
  size_t n = 0;
  // Junk, a command ACK, a half frame, then two good frames.
  const uint8_t junk[] = {0x00, 0xAA, 0xAA, 0xFF, 0x13, 0xFD, 0xFC, 0xFB, 0xFA, 0x04, 0x00, 0xFF, 0x01, 0x04, 0x03, 0x02, 0x01};
  memcpy(stream + n, junk, sizeof junk);
  n += sizeof junk;
  memcpy(stream + n, good, 12);
  n += 12;
  memcpy(stream + n, good, sizeof good);
  n += sizeof good;
  memcpy(stream + n, good, sizeof good);
  n += sizeof good;
  ld2450::Parser p;
  size_t frames = feed(p, stream, n);
  // The half frame swallows the start of the next one (bad tail), then the parser recovers.
  assert(frames >= 1);
  assert(p.frame().targets[0].x_mm == 782 && p.frame().targets[0].speed_cms == 16);
  // A frame with a broken tail is counted, not reported.
  uint8_t bad[30];
  memcpy(bad, good, sizeof bad);
  bad[29] = 0x00;
  ld2450::Parser q;
  assert(feed(q, bad, sizeof bad) == 0 && q.errors() == 1);
  assert(feed(q, good, sizeof good) == 1 && q.frames() == 1);
}

static void json() {
  char buf[256];
  lumencast::JsonOut j(buf, sizeof buf);
  const char* caps[] = {"people"};
  assert(lumencast::writeHello(j, "radar-1", "ld2450", "0.1.0", caps, 1, nullptr));
  assert(strcmp(j.c_str(), "{\"type\":\"hello\",\"device\":\"radar-1\",\"kind\":\"ld2450\",\"fw\":\"0.1.0\",\"caps\":[\"people\"]}") == 0);
  lumencast::JsonOut v(buf, sizeof buf);
  assert(lumencast::writeValue(v, "node \"1\"", "distance", 1.2300001));
  assert(strcmp(v.c_str(), "{\"type\":\"value\",\"device\":\"node \\\"1\\\"\",\"name\":\"distance\",\"value\":1.23}") == 0);
  lumencast::JsonOut z(buf, sizeof buf);
  z.num(-0.0001).raw(",").num(2.0).raw(",").num(-1.5);
  assert(strcmp(z.c_str(), "0,2,-1.5") == 0);
  lumencast::JsonOut nan(buf, sizeof buf);
  assert(!nan.num(NAN).ok());
  char tiny[16];
  lumencast::JsonOut small(tiny, sizeof tiny);
  assert(!lumencast::writeValue(small, "node-1", "distance", 1.0));
  assert(strlen(tiny) < sizeof tiny);
  lumencast::JsonOut t(buf, sizeof buf);
  assert(lumencast::writeTouch(t, "node-1", 0, -1, 0.5, 0.25, 1.0, "down"));
  assert(strstr(t.c_str(), "surface") == nullptr && strstr(t.c_str(), "\"phase\":\"down\"") != nullptr);
}

int main() {
  vendor_example();
  resynchronises_after_noise();
  json();
  puts("ld2450 and json host tests passed");
  return 0;
}
