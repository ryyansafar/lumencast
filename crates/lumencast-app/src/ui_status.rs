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
