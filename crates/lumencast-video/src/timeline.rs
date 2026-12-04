//! Maps play time (seconds since the clip started, growing forever at the playback speed) to a
//! place in the clip, for each [`LoopMode`].
//!
//! The play timeline is cut into segments: one pass through the clip, forwards or backwards.
//! A segment starts at play time `base`; a forward segment shows clip time `m` at `base + m`, a
//! backward one (the second half of a [`LoopMode::PingPong`] cycle) at `base + 2d - m`.

use crate::LoopMode;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Segment {
    pub base: f64,
    pub reverse: bool,
}

impl Segment {
    /// Play times during which the clip span `[start, end)` is on screen.
    pub fn span(&self, start: f64, end: f64, d: f64) -> (f64, f64) {
        if self.reverse {
            (self.base + 2.0 * d - end, self.base + 2.0 * d - start)
        } else {
            (self.base + start, self.base + end)
        }
    }

    /// The segment after this one (`None` once a [`LoopMode::Once`] clip has played).
    pub fn next(&self, d: f64, mode: LoopMode) -> Option<Segment> {
        match (mode, self.reverse) {
            (LoopMode::Once, _) => None,
            (LoopMode::Loop, _) => Some(Segment { base: self.base + d, reverse: false }),
            (LoopMode::PingPong, false) => Some(Segment { base: self.base, reverse: true }),
            (LoopMode::PingPong, true) => Some(Segment { base: self.base + 2.0 * d, reverse: false }),
        }
    }
}

/// The segment playing at play time `t` and the clip time shown then.
pub(crate) fn place(t: f64, d: f64, mode: LoopMode) -> (Segment, f64) {
    let t = t.max(0.0);
    if d <= 0.0 {
        return (Segment { base: 0.0, reverse: false }, 0.0);
    }
    match mode {
        LoopMode::Once => (Segment { base: 0.0, reverse: false }, t.min(d)),
        LoopMode::Loop => {
            let base = (t / d).floor() * d;
            (Segment { base, reverse: false }, (t - base).clamp(0.0, d))
        }
        LoopMode::PingPong => {
            let base = (t / (2.0 * d)).floor() * 2.0 * d;
            let p = t - base;
            if p < d {
                (Segment { base, reverse: false }, p)
            } else {
                (Segment { base, reverse: true }, (2.0 * d - p).clamp(0.0, d))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn once_stops_at_the_end() {
        assert!(close(place(3.0, 10.0, LoopMode::Once).1, 3.0));
        assert!(close(place(25.0, 10.0, LoopMode::Once).1, 10.0));
        assert_eq!(Segment { base: 0.0, reverse: false }.next(10.0, LoopMode::Once), None);
    }

    #[test]
    fn loop_wraps() {
        let (seg, m) = place(23.0, 10.0, LoopMode::Loop);
        assert_eq!(seg, Segment { base: 20.0, reverse: false });
        assert!(close(m, 3.0));
        assert_eq!(seg.next(10.0, LoopMode::Loop), Some(Segment { base: 30.0, reverse: false }));
    }

    #[test]
    fn ping_pong_goes_back_and_forth() {
        let (seg, m) = place(13.0, 10.0, LoopMode::PingPong);
        assert_eq!(seg, Segment { base: 0.0, reverse: true });
        assert!(close(m, 7.0));
        let (seg, m) = place(23.0, 10.0, LoopMode::PingPong);
        assert_eq!(seg, Segment { base: 20.0, reverse: false });
        assert!(close(m, 3.0));
        let back = Segment { base: 0.0, reverse: true };
        assert_eq!(Segment { base: 0.0, reverse: false }.next(10.0, LoopMode::PingPong), Some(back));
        assert_eq!(back.next(10.0, LoopMode::PingPong), Some(Segment { base: 20.0, reverse: false }));
        // The last frame (clip time 9.5..10) is the first one shown going back.
        let (a, b) = back.span(9.5, 10.0, 10.0);
        assert!(close(a, 10.0) && close(b, 10.5));
    }

    #[test]
    fn clip_time_matches_the_player() {
        use std::time::Duration;
        let ten = Duration::from_secs(10);
        let s = Duration::from_secs;
        assert_eq!(crate::clip_time(s(23), ten, LoopMode::Loop), s(3));
        assert_eq!(crate::clip_time(s(13), ten, LoopMode::PingPong), s(7));
        assert_eq!(crate::clip_time(s(99), ten, LoopMode::Once), ten);
    }

    #[test]
    fn empty_clips_do_not_divide_by_zero() {
        assert_eq!(place(5.0, 0.0, LoopMode::Loop).1, 0.0);
        assert_eq!(place(-1.0, 10.0, LoopMode::PingPong).1, 0.0);
    }
}
