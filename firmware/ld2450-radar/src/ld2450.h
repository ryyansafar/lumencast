// Lumencast firmware: parser for the HLK-LD2450 24 GHz radar's target reports.
// Written from the vendor's serial protocol (HLK-LD2450 串口通信协议 V1.03, 2023-10-17).
// Pure C++ with no Arduino dependency, so it is unit-tested on the host (see test/).
//
// Report frame, 30 bytes, little-endian, 10 per second at 256000 baud:
//   AA FF 03 00 | target 1 (8 bytes) | target 2 | target 3 | 55 CC
// Each target: x (mm), y (mm), speed (cm/s), distance resolution (mm), 16 bits each. x, y and
// speed are sign-magnitude, not two's complement: the top bit set means positive, clear means
// negative, and the other 15 bits are the size. A target slot of all zeros is empty.
// Command acknowledgements (FD FC FB FA ...) can appear in the same stream and are skipped.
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

#include <stddef.h>
#include <stdint.h>

namespace ld2450 {

static const size_t FRAME_BYTES = 30;
static const size_t TARGETS = 3;

struct Target {
  bool present;
  int16_t x_mm;        // across the radar's front
  int16_t y_mm;        // straight out from the radar (always >= 0)
  int16_t speed_cms;   // positive: moving away
  uint16_t resolution_mm;
};

struct Frame {
  Target targets[TARGETS];
  size_t count() const {
    size_t n = 0;
    for (const Target& t : targets) n += t.present ? 1 : 0;
    return n;
  }
};

// Sign-magnitude 16 bits to a signed value.
inline int16_t decode(uint16_t raw) {
  int16_t magnitude = static_cast<int16_t>(raw & 0x7FFF);
  return (raw & 0x8000) ? magnitude : static_cast<int16_t>(-magnitude);
}

// Feed it the serial bytes one at a time; `push` returns true when a full, valid report was
// read into `frame()`.
class Parser {
 public:
  bool push(uint8_t b) {
    static const uint8_t HEAD[4] = {0xAA, 0xFF, 0x03, 0x00};
    if (n_ < 4) {
      if (b == HEAD[n_]) {
        buf_[n_++] = b;
      } else {
        n_ = (b == HEAD[0]) ? 1 : 0;
        if (n_) buf_[0] = b;
      }
      return false;
    }
    buf_[n_++] = b;
    if (n_ < FRAME_BYTES) return false;
    n_ = 0;
    if (buf_[28] != 0x55 || buf_[29] != 0xCC) {
      ++errors_;
      return false;
    }
    for (size_t i = 0; i < TARGETS; ++i) {
      const uint8_t* p = buf_ + 4 + 8 * i;
      uint16_t rx = p[0] | (p[1] << 8), ry = p[2] | (p[3] << 8), rs = p[4] | (p[5] << 8), rr = p[6] | (p[7] << 8);
      Target& t = frame_.targets[i];
      t.present = (rx | ry | rs | rr) != 0;
      t.x_mm = t.present ? decode(rx) : 0;
      t.y_mm = t.present ? decode(ry) : 0;
      t.speed_cms = t.present ? decode(rs) : 0;
      t.resolution_mm = t.present ? rr : 0;
    }
    ++frames_;
    return true;
  }

  const Frame& frame() const { return frame_; }
  uint32_t frames() const { return frames_; }
  // Reports with a broken tail (lost bytes): resynchronised on the next header.
  uint32_t errors() const { return errors_; }

 private:
  uint8_t buf_[FRAME_BYTES] = {0};
  size_t n_ = 0;
  Frame frame_ = {};
  uint32_t frames_ = 0;
  uint32_t errors_ = 0;
};

}  // namespace ld2450
