//! The unit tests of listen.rs: the monitor hears the listen bus, sample by sample, and goes back to its programme.
//! Run them with `WBS_SHM_BASE` set to a folder of their own: they make MXL (Media eXchange Layer) flows.

use super::{key_of, named_in, Listener, CUSHION};
use std::sync::Arc;
use wbs_mxl::{engine, MxlFlow};

/// The frames of one block of a feed.
const BLOCK: usize = 256;

/// A feed takes the bus in place of its programme while a key is in, and its programme again after.
#[test]
fn the_monitor_hears_the_listen_bus_and_goes_back() {
    let media_engine = engine();
    let id = "wbs-test-monitor-pfl";
    let flow = Arc::new(MxlFlow::new(&media_engine.shared_memory_base_folder(), &media_engine.domain_id(), id, id, 48000, 2, 48000, 256, "rack"));
    flow.birth();
    flow.set_clock_locked(false);
    wbs_mxl::register_flow(flow.clone());

    let mut listener = Listener::default();
    assert_eq!(listener.take(None, BLOCK), None);
    assert_eq!(listener.heard(false, 0, 0.5, -0.5), (0.5, -0.5), "no key: the programme");

    let wanted = Some("wbs-test-monitor-pfl");
    assert_eq!(listener.take(wanted, BLOCK), None, "a flow that does not move is not claimed");
    let mut last = (0.0, 0.0);
    for _block in 0..8 {
        flow.write_planar(&[vec![0.25; CUSHION], vec![-0.125; CUSHION]]);
        let heard = listener.take(wanted, BLOCK);
        for frame_index in 0..BLOCK {
            last = listener.heard(heard.is_some(), frame_index, 0.5, -0.5);
        }
    }
    assert_eq!(listener.take(wanted, BLOCK), wanted);
    assert_eq!(last, (0.25, -0.125), "after the crossfade: the bus alone");

    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(listener.take(wanted, BLOCK), None, "the flow stopped: the programme again");

    assert_eq!(listener.take(None, BLOCK), None);
    for frame_index in 0..1000 {
        last = listener.heard(false, frame_index, 0.5, -0.5);
    }
    assert_eq!(last, (0.5, -0.5), "all keys out: the programme again");
}

/// A flow that is not there is not claimed: the programme goes on.
#[test]
fn a_missing_flow_is_not_heard() {
    let mut listener = Listener::default();
    assert_eq!(listener.take(Some("wbs-test-missing-afl"), BLOCK), None);
    assert_eq!(key_of("wbs-faders-afl"), "afl");
}

/// The file names PFL (pre-fader listen), AFL (after-fader listen) or nothing: never another flow.
#[test]
fn the_file_names_only_a_listen_bus() {
    let path = std::env::temp_dir().join(format!("wbs-test-listen-{}", std::process::id()));
    assert_eq!(named_in(&path), None, "no file");
    std::fs::write(&path, "wbs-faders-afl").unwrap();
    assert_eq!(named_in(&path), Some("wbs-faders-afl"));
    std::fs::write(&path, "wbs-faders-master").unwrap();
    assert_eq!(named_in(&path), None);
    let _ = std::fs::remove_file(&path);
}
