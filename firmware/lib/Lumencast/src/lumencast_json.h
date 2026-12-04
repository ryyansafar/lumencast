// Lumencast firmware: a tiny JSON writer for protocol messages (no heap, never overflows).
// Pure C++ with no Arduino dependency, so it is unit-tested on the host (see firmware/README.md).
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

#include <math.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

namespace lumencast {

// Writes JSON into a fixed buffer. Every call is safe when the buffer is full: ok() then turns
// false and the message must not be sent (Lumencast would refuse a truncated line anyway).
class JsonOut {
 public:
  JsonOut(char* buf, size_t cap) : buf_(buf), cap_(cap), len_(0), ok_(cap > 0) {
    if (cap_ > 0) buf_[0] = '\0';
  }

  // Raw text, e.g. punctuation.
  JsonOut& raw(const char* s) {
    while (*s) put(*s++);
    return *this;
  }

  // A quoted, escaped string.
  JsonOut& str(const char* s) {
    put('"');
    for (; *s; ++s) {
      unsigned char c = static_cast<unsigned char>(*s);
      if (c == '"' || c == '\\') {
        put('\\');
        put(static_cast<char>(c));
      } else if (c < 0x20) {
        char esc[8];
        snprintf(esc, sizeof esc, "\\u%04x", c);
        raw(esc);
      } else {
        put(static_cast<char>(c));
      }
    }
    put('"');
    return *this;
  }

  // `"key":` (keys are trusted literals).
  JsonOut& key(const char* k) {
    put('"');
    raw(k);
    put('"');
    put(':');
    return *this;
  }

  // A number with `decimals` digits after the point. NaN and infinity are not JSON: they
  // fail the message instead of sending garbage.
  JsonOut& num(double v, int decimals = 3) {
    if (!isfinite(v)) {
      ok_ = false;
      return *this;
    }
    char tmp[32];
    snprintf(tmp, sizeof tmp, "%.*f", decimals, v);
    // Trim trailing zeros: 1.230 -> 1.23, 2.000 -> 2.
    char* dot = strchr(tmp, '.');
    if (dot) {
      char* end = tmp + strlen(tmp) - 1;
      while (end > dot && *end == '0') *end-- = '\0';
      if (end == dot) *end = '\0';
    }
    if (strcmp(tmp, "-0") == 0) strcpy(tmp, "0");
    return raw(tmp);
  }

  JsonOut& uint(uint64_t v) {
    char tmp[24];
    snprintf(tmp, sizeof tmp, "%llu", static_cast<unsigned long long>(v));
    return raw(tmp);
  }

  bool ok() const { return ok_; }
  size_t len() const { return len_; }
  const char* c_str() const { return buf_; }

 private:
  void put(char c) {
    if (!ok_) return;
    if (len_ + 1 >= cap_) {
      ok_ = false;
      return;
    }
    buf_[len_++] = c;
    buf_[len_] = '\0';
  }

  char* buf_;
  size_t cap_;
  size_t len_;
  bool ok_;
};

// {"type":"hello","device":..,"kind":..,"fw":..,"caps":[..](,"url":..)}
inline bool writeHello(JsonOut& j, const char* device, const char* kind, const char* fw, const char* const* caps,
                       size_t ncaps, const char* url) {
  j.raw("{").key("type").str("hello").raw(",").key("device").str(device).raw(",").key("kind").str(kind);
  j.raw(",").key("fw").str(fw).raw(",").key("caps").raw("[");
  for (size_t i = 0; i < ncaps; ++i) {
    if (i) j.raw(",");
    j.str(caps[i]);
  }
  j.raw("]");
  if (url && *url) j.raw(",").key("url").str(url);
  j.raw("}");
  return j.ok();
}

// {"type":"value","device":..,"name":..,"value":..}
inline bool writeValue(JsonOut& j, const char* device, const char* name, double value, int decimals = 3) {
  j.raw("{").key("type").str("value").raw(",").key("device").str(device).raw(",").key("name").str(name);
  j.raw(",").key("value").num(value, decimals).raw("}");
  return j.ok();
}

// {"type":"touch","device":..,"id":..,("surface":..,)"u":..,"v":..,"pressure":..,"phase":..}
inline bool writeTouch(JsonOut& j, const char* device, uint32_t id, int surface, double u, double v, double pressure,
                       const char* phase) {
  j.raw("{").key("type").str("touch").raw(",").key("device").str(device).raw(",").key("id").uint(id);
  if (surface >= 0) j.raw(",").key("surface").uint(static_cast<uint32_t>(surface));
  j.raw(",").key("u").num(u).raw(",").key("v").num(v).raw(",").key("pressure").num(pressure);
  j.raw(",").key("phase").str(phase).raw("}");
  return j.ok();
}

}  // namespace lumencast
