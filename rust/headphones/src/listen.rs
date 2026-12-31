// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The listen bus of the monitor controller: while a PFL (pre-fader listen) or AFL (after-fader listen) key of the
//! console is in, the monitor hears that bus in front of its programme, and goes back when all keys are out.
//!
//! The console says which bus in `LISTEN_FILE`, in the folder of the MXL (Media eXchange Layer) rings, which every
//! process of the Tap has (the console and the monitor are two processes when the Tap runs split). Each feed reads that
//! flow itself and puts it in place of what it reads from its bus, with a short crossfade. Nothing else changes: the
//! programme buses and what goes to air stay as they are. The level, DIM, MUTE, MONO, the ceiling and the limiter of the
//! M475A act on the listen bus too. A bus is heard only while its flow moves, so a file left by a console that stopped
//! does nothing.
//!
//! Why a separate file: the listen bus is one job, apart from the threads and child processes of the feeds (watch.rs).

use std::time::{Duration, Instant};
use wbs_rackio::{HeldReader, Reader};

/// The file that names the listen bus to play ("" for none). The console (crate wbs-faders) writes it.
const LISTEN_FILE: &str = "wbs-console-listen";
/// The flows that the file may name: PFL and AFL.
const LISTEN_FLOWS: [&str; 2] = ["wbs-faders-pfl", "wbs-faders-afl"];
/// The time between two reads of the file.
const LOOK_AGAIN: Duration = Duration::from_millis(100);
/// A flow that did not move for this long is not heard.
const STILL_FOR: Duration = Duration::from_millis(300);

/// Gives the listen flow that the file at `path` names, or None.
fn named_in(path: &std::path::Path) -> Option<&'static str> {
    let text = std::fs::read_to_string(path).ok()?;
    LISTEN_FLOWS.into_iter().find(|flow| *flow == text.trim())
}

/// Gives the key name of a listen flow: "pfl" or "afl" (the word at its end). Why: GET /api/headphones says it.
pub(crate) fn key_of(flow: &str) -> &str {
    flow.rsplit('-').next().unwrap_or(flow)
}

/// The frames that must wait in the flow before a read starts, after it opened or ran out. Why: the console writes in
/// bursts, so a read at the write head has gaps.
const CUSHION: usize = 1024;
/// The most frames that may wait (100 milliseconds at 48 kHz). More is old audio: the reader goes forward.
const MOST_WAITING: usize = 4800;
/// The part of the crossfade done in each frame (10 milliseconds from the programme to the listen bus).
const CROSSFADE_STEP: f32 = 1.0 / 480.0;
/// The time between two tries to open a flow that is not there.
const TRY_AGAIN: Duration = Duration::from_secs(1);

/// What one feed holds of the listen bus.
#[derive(Default)]
pub(crate) struct Listener {
    /// The flow that `reader` reads.
    flow: Option<&'static str>,
    reader: Option<HeldReader>,
    /// The cushion was there: the reads go on.
    is_running: bool,
    tried: Option<Instant>,
    /// What the file said last, and when it was read.
    wanted: Option<&'static str>,
    looked: Option<Instant>,
    /// The write head that the reader saw, and when it last moved (None: not moved since the flow opened).
    head: Option<usize>,
    moved: Option<Instant>,
    /// The part of the listen bus in what is heard: 0 (programme) … 1.
    share: f32,
    left: Vec<f32>,
    right: Vec<f32>,
}

impl Listener {
    /// Gives the flow that the console wants heard, from its file, not more often than each `LOOK_AGAIN`.
    pub(crate) fn wanted(&mut self) -> Option<&'static str> {
        if self.looked.is_none_or(|looked| looked.elapsed() >= LOOK_AGAIN) {
            self.looked = Some(Instant::now());
            let folder = wbs_mxl::engine().shared_memory_base_folder();
            self.wanted = named_in(&std::path::Path::new(&folder).join(LISTEN_FILE));
        }
        self.wanted
    }

    /// Tells if the open flow moved in the last `STILL_FOR`.
    fn moves(&mut self) -> bool {
        let Some(head) = self.reader.as_ref().and_then(HeldReader::head) else { return false };
        if self.head.replace(head).is_some_and(|before| before != head) {
            self.moved = Some(Instant::now());
        }
        self.moved.is_some_and(|moved| moved.elapsed() < STILL_FOR)
    }

    /// Takes the next `frame_count` frames of the flow `wanted`. Gives the flow that this feed now hears, or None when
    /// it hears its programme: no key is in, or the flow cannot be read.
    ///
    /// Why: a lamp must say PFL or AFL only while the monitor really plays that bus.
    pub(crate) fn take(&mut self, wanted: Option<&'static str>, frame_count: usize) -> Option<&'static str> {
        if wanted != self.flow || self.reader.as_ref().is_some_and(HeldReader::is_let_go) {
            (self.flow, self.reader, self.is_running, self.tried) = (wanted, None, false, None);
            (self.head, self.moved) = (None, None);
        }
        self.open();
        self.left.clear();
        self.right.clear();
        self.read(frame_count);
        self.left.resize(frame_count, 0.0);
        self.right.resize(frame_count, 0.0);
        let moves = self.moves();
        self.flow.filter(|_| moves)
    }

    /// Opens the wanted flow, not more often than each `TRY_AGAIN`.
    fn open(&mut self) {
        let Some(flow) = self.flow.filter(|_| self.reader.is_none()) else { return };
        if self.tried.is_some_and(|tried| tried.elapsed() < TRY_AGAIN) {
            return;
        }
        self.tried = Some(Instant::now());
        // The open also asks the writer's process for the ring, when the flow has none yet.
        self.reader = Reader::open(flow).and_then(HeldReader::new);
    }

    /// Reads one block into `left` and `right`, when the cushion is there.
    fn read(&mut self, frame_count: usize) {
        let Some(reader) = &mut self.reader else { return };
        let Some(waiting) = reader.available_up_to(MOST_WAITING) else { return };
        if waiting < frame_count {
            self.is_running = false;
        } else if waiting >= CUSHION.max(frame_count) {
            if waiting >= MOST_WAITING {
                reader.keep(CUSHION);
            }
            self.is_running = true;
        }
        if !self.is_running {
            return;
        }
        let block = reader.read(frame_count, frame_count);
        if let Some(first) = block.first() {
            self.left.extend_from_slice(first);
            self.right.extend_from_slice(block.get(1).unwrap_or(first));
        }
    }

    /// Gives frame `frame_index` of what is heard: the programme (`left`, `right`), the listen bus, or both during the
    /// crossfade. `is_listening`: the last `take` gave a flow.
    pub(crate) fn heard(&mut self, is_listening: bool, frame_index: usize, left: f32, right: f32) -> (f32, f32) {
        let target = if is_listening { 1.0 } else { 0.0 };
        self.share += (target - self.share).clamp(-CROSSFADE_STEP, CROSSFADE_STEP);
        if self.share <= 0.0 {
            return (left, right);
        }
        let clean = |sample: Option<&f32>| sample.copied().filter(|value| value.is_finite()).unwrap_or(0.0);
        let (listen_left, listen_right) = (clean(self.left.get(frame_index)), clean(self.right.get(frame_index)));
        (left + (listen_left - left) * self.share, right + (listen_right - right) * self.share)
    }
}

#[cfg(test)]
#[path = "listen_tests.rs"]
mod tests;
