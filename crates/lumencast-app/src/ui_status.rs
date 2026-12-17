//! The running editor's `status` reply over the control port (GPU, skips without one): it must
//! say what the outputs really do.

use crate::ui_harness::*;

#[test]
fn status_reports_the_global_blackout() {
    if !gpu_available() {
        return;
    }
    let mut h = harness(false, false);
    close_output_windows(&mut h);
    h.run_steps(2);
    let status = control(&mut h, "status");
    assert!(!status.contains("BLACKOUT"), "{status}");
    assert_eq!(control(&mut h, "blackout on"), "blackout on: all projectors");
    let status = control(&mut h, "status");
    assert!(status.starts_with("BLACKOUT (all projectors); "), "{status}");
    control(&mut h, "blackout off");
    assert!(!control(&mut h, "status").contains("BLACKOUT"));
}

#[test]
fn status_and_list_show_where_events_go() {
    if !gpu_available() {
        return;
    }
    let mut h = harness(false, false);
    close_output_windows(&mut h);
    for line in ["events midi off", "events osc 127.0.0.1 9000", "zone add dancefloor floor 0 0 2 2"] {
        assert!(!control(&mut h, line).starts_with("error"), "{line}");
    }
    let off = "events off → osc 127.0.0.1:9000, midi off, zones: dancefloor";
    assert!(control(&mut h, "status").contains(off), "{}", control(&mut h, "status"));
    control(&mut h, "events on");
    let on = "events on → osc 127.0.0.1:9000, midi off, zones: dancefloor";
    assert!(control(&mut h, "status").contains(on), "{}", control(&mut h, "status"));
    assert!(control(&mut h, "list").lines().any(|l| l == on), "{}", control(&mut h, "list"));
}

#[test]
fn the_port_9000_loopback_warning_shows_in_status_once_sensors_listen() {
    if !gpu_available() {
        return;
    }
    let mut h = harness(false, false);
    close_output_windows(&mut h);
    for line in ["events midi off", "events osc 127.0.0.1 9000", "events on"] {
        assert!(!control(&mut h, line).starts_with("error"), "{line}");
    }
    h.run_steps(2);
    assert!(!control(&mut h, "status").contains("sensor input"), "no warning while the bus is off");
    assert!(control(&mut h, "sensors on").starts_with("ok sensors on"));
    h.run_steps(2);
    let Some(port) = h.state().remote.osc_input_port() else {
        eprintln!("the sensor bus could not bind its OSC port here (in use?); skipping the loopback check");
        return;
    };
    assert_eq!(port, 9000, "the bus listens for OSC on its default port");
    let status = control(&mut h, "status");
    assert!(
        status.contains("Music events are being sent to port 9000, which Lumencast's own sensor input is also using"),
        "{status}"
    );
    control(&mut h, "sensors off");
    h.run_steps(2);
    assert!(!control(&mut h, "status").contains("sensor input"), "gone once the bus stops");
}
