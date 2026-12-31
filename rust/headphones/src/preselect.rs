// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The pre-selects: four sources ready to hear, HEAR 1 to 4 (XTM (Ward-Beck XTM console) issue 436).
//!
//! Why a separate file: which source an M475A hears, how a flow is read in step with a feed and how the change is
//! faded are rules that the tests check with a made-up flow. lib.rs holds the four flows and the API (Application
//! Programming Interface); watch.rs calls `HearMix` in each feed.
//!
//! - A pre-select is an MXL (Media eXchange Layer) flow of the Tap, for example the master of the faders.
//! - The order of what an M475A hears: PFL (pre-fader listen), AFL (after-fader listen) or SOLO first (XTM issue
//!   398, not built here), then HEAR, then INPUT.
//! - A change is a fade of 10 milliseconds, with no restart of the feed.
//! - A flow that stops gives silence, and the status says that it is not there. Nothing else starts in its place.
//! - Six channels are folded to stereo; a mono flow goes to both sides; each other flow gives its channels 1 and 2.

use super::dsp::GainGlide;
use super::Settings;
use serde_json::{json, Value};
use wbs_plugin::services;

/// The number of pre-selects.
pub const PRESELECTS: usize = 4;
/// How far behind the writer a reader starts, in frames (20 milliseconds). Why: the writer works in blocks.
const LAND: usize = 960;
/// How far behind the writer a reader may fall before it lands again, in frames (100 milliseconds).
const FARTHEST: usize = 4800;
/// The number of blocks with no new sound after which a flow counts as stopped (about half a second).
const STOPPED_BLOCKS: u32 = 90;

/// Gives the pre-selects of a new Tap: HEAR 1 is the master of the faders, the others are empty.
pub fn default_flows() -> [String; PRESELECTS] {
    ["wbs-faders-master".to_string(), String::new(), String::new(), String::new()]
}

/// Gives the word of a pre-select for the parameters: 0 = "input", 1 … 4 = "1" … "4".
pub fn hear_word(preselect: u8) -> String {
    if preselect == 0 { "input".into() } else { preselect.to_string() }
}

/// Reads a pre-select from a POST value: a number 0 … 4, or the words "input", "1" … "4".
///
/// Why: the face sends a number, and an option parameter sends a word.
pub fn parse(value: &Value) -> Result<u8, String> {
    let number = match value {
        Value::String(word) if word == "input" => Some(0),
        Value::String(word) => word.parse::<u64>().ok(),
        other => other.as_u64(),
    };
    number.filter(|number| *number <= PRESELECTS as u64).map(|number| number as u8).ok_or_else(|| "preselect must be 0 (INPUT) to 4".to_string())
}

/// Gives the flow that the settings ask to hear, or None (INPUT). A HEAR key with no flow gives None too.
///
/// Why: the feed asks it for each block; the place for PFL, AFL and SOLO (XTM issue 398) is before this.
pub fn heard<'flows>(settings: &Settings, flows: &'flows [String; PRESELECTS]) -> Option<&'flows str> {
    let flow = flows.get((settings.preselect as usize).checked_sub(1)?)?;
    (!flow.is_empty()).then_some(flow.as_str())
}

/// Tells why the settings may not hear their pre-select, in words. None: they may.
///
/// Why: HEAR without a source, or on an M475A whose input is OFF (no feed runs), is refused with words.
pub fn refusal(settings: &Settings, flows: &[String; PRESELECTS]) -> Option<String> {
    if settings.preselect == 0 {
        return None;
    }
    if heard(settings, flows).is_none() {
        return Some(format!("HEAR {} has no source", settings.preselect));
    }
    settings.source.is_empty().then(|| "the input is OFF: pick an input first".to_string())
}

/// Gives the four pre-selects for GET /api/headphones: the flow, its label and whether it is there now.
pub fn status(flows: &[String; PRESELECTS], stopped: &[String]) -> Value {
    let listed: Vec<Value> = flows
        .iter()
        .map(|flow| {
            let information = (!flow.is_empty()).then(|| services::mxl().flow_information(flow)).flatten();
            json!({"flow": flow, "label": information.as_ref().map(|found| found.label.clone()).unwrap_or_default(), "there": information.is_some() && !stopped.contains(flow)})
        })
        .collect();
    json!(listed)
}

/// Reads the pre-selects from the saved file. No key: the defaults. Why: an old headphones.json has none.
pub fn parse_saved(saved: Option<&Value>) -> [String; PRESELECTS] {
    let Some(list) = saved.and_then(|object| object.get("preselect_flows")).and_then(Value::as_array) else { return default_flows() };
    std::array::from_fn(|index| list.get(index).and_then(Value::as_str).unwrap_or("").to_string())
}

/// Where the sound of a flow comes from. Why: the Tap's MXL engine in the feeds, a made-up flow in the tests.
pub trait FlowSource {
    /// Gives (the number of channels, the length of the ring in frames) of a flow, or None when it is not there.
    fn shape(&self, flow: &str) -> Option<(usize, usize)>;
    /// Gives the place in the ring where the writer writes next.
    fn head(&self, flow: &str) -> Option<usize>;
    /// Reads `count` frames from `start`, one vector for each channel.
    fn read(&self, flow: &str, start: usize, count: usize) -> Vec<Vec<f32>>;
}

/// The flows of the Tap's MXL engine (services::mxl).
pub struct TapFlows;

impl FlowSource for TapFlows {
    fn shape(&self, flow: &str) -> Option<(usize, usize)> {
        services::mxl().flow_information(flow).map(|information| (information.channel_count, information.buffer_length)).filter(|(channels, length)| *channels > 0 && *length > 0)
    }
    fn head(&self, flow: &str) -> Option<usize> {
        services::mxl().write_head(flow)
    }
    fn read(&self, flow: &str, start: usize, count: usize) -> Vec<Vec<f32>> {
        services::mxl().read_planar(flow, start, count)
    }
}

/// Gives the stereo frame `index` of the channels of a flow: six channels folded (ITU (International
/// Telecommunication Union), as the buses), one channel on both sides, else channels 1 and 2.
fn stereo_frame(channels: &[Vec<f32>], index: usize) -> (f32, f32) {
    let sample = |channel: usize| channels.get(channel).and_then(|samples| samples.get(index)).copied().filter(|value| value.is_finite()).unwrap_or(0.0);
    match channels.len() {
        0 => (0.0, 0.0),
        1 => (sample(0), sample(0)),
        6 => {
            let (left, right) = wbs_plugin::buses::fold_51(sample(0) as f64, sample(1) as f64, sample(2) as f64, sample(4) as f64, sample(5) as f64);
            (left as f32, right as f32)
        }
        _ => (sample(0), sample(1)),
    }
}

/// The reader of one flow for one feed: it follows the writer, one block at a time.
pub struct HearReader {
    flow: String,
    /// The place in the ring of the next frame to read. None: not landed yet.
    cursor: Option<usize>,
    /// The blocks in a row for which the flow gave no new sound.
    missed: u32,
}

impl HearReader {
    /// Makes a reader of `flow`. It lands behind the writer at its first block.
    pub fn new(flow: &str) -> Self {
        HearReader { flow: flow.to_string(), cursor: None, missed: 0 }
    }
    /// Gives the flow that it reads.
    pub fn flow(&self) -> &str {
        &self.flow
    }
    /// Tells if the flow stopped: no new sound for STOPPED_BLOCKS blocks, or the flow is gone.
    pub fn stopped(&self) -> bool {
        self.missed >= STOPPED_BLOCKS
    }
    /// Fills `out` with the next stereo frames of the flow. When the writer has not written a whole block yet (it
    /// stopped, or the flow is gone), `out` is silence, and the reader waits where it is.
    ///
    /// Why: the feed calls it one time for each of its blocks, in step with the sound server; the reader lands again
    /// when the two clocks drifted too far apart.
    pub fn block(&mut self, source: &dyn FlowSource, out: &mut [(f32, f32)]) {
        out.fill((0.0, 0.0));
        let (Some((_, length)), Some(head)) = (source.shape(&self.flow), source.head(&self.flow)) else {
            self.cursor = None;
            self.missed = self.missed.saturating_add(1);
            return;
        };
        let landing = (head + length - LAND.min(length - 1)) % length;
        let cursor = *self.cursor.get_or_insert(landing);
        let waiting = (head + length - cursor % length) % length;
        if waiting < out.len() {
            self.missed = self.missed.saturating_add(1);
            return;
        }
        // Too far behind, or a writer that stopped and starts again: land behind it again.
        let start = if waiting > FARTHEST.max(out.len()) || self.stopped() { landing } else { cursor % length };
        let channels = source.read(&self.flow, start, out.len());
        for (index, frame) in out.iter_mut().enumerate() {
            *frame = stereo_frame(&channels, index);
        }
        self.cursor = Some((start + out.len()) % length);
        self.missed = 0;
    }
}

/// The pre-select of one feed: the reader of the flow that it hears, the link of the paths, and the two gains of the
/// change (the input goes down while the flow comes up, in 10 milliseconds).
pub struct HearMix {
    reader: Option<HearReader>,
    /// The link flow → output in the paths, held while the flow is heard (the SDP (Session Description Protocol) contract).
    link: Option<wbs_plugin::path::Link>,
    input_gain: GainGlide,
    hear_gain: GainGlide,
    frames: Vec<(f32, f32)>,
    /// The flow that the paths refused (a loop), so that the log says it one time.
    refused: String,
}

impl HearMix {
    /// Makes the pre-select of a feed that hears its input.
    pub fn new() -> Self {
        HearMix { reader: None, link: None, input_gain: GainGlide::new(1.0), hear_gain: GainGlide::new(0.0), frames: Vec::new(), refused: String::new() }
    }
    /// Tells if the flow that this feed reads stopped: (flow, stopped). None: it reads none.
    pub fn stopped(&self) -> Option<(&str, bool)> {
        self.reader.as_ref().map(|reader| (reader.flow(), reader.stopped()))
    }
    /// Prepares one block of `count` frames. `wanted`: the flow to hear (None: the input). `sink`: the output of the
    /// feed, for the link of the paths.
    ///
    /// A new flow comes in only when the one before is faded out, so two flows never jump.
    pub fn block(&mut self, wanted: Option<&str>, sink: &str, source: &dyn FlowSource, count: usize) {
        self.input_gain.toward(if wanted.is_some() { 0.0 } else { 1.0 });
        let reading = self.reader.as_ref().map(|reader| reader.flow().to_string());
        if wanted.is_some() && reading.as_deref() == wanted {
            self.hear_gain.toward(1.0);
        } else {
            self.hear_gain.toward(0.0);
            if self.hear_gain.present() == 0.0 {
                self.change_to(wanted, sink);
            }
        }
        self.frames.resize(count, (0.0, 0.0));
        match self.reader.as_mut() {
            Some(reader) => reader.block(source, &mut self.frames),
            None => self.frames.fill((0.0, 0.0)),
        }
    }
    /// Takes the reader and the link of `wanted` (None: none). A flow that the paths refuse (it would close a loop)
    /// is not read: the feed is silent, and the log says why.
    fn change_to(&mut self, wanted: Option<&str>, sink: &str) {
        (self.reader, self.link) = (None, None);
        let Some(flow) = wanted else { return };
        match wbs_plugin::path::link(&format!("flow:{flow}"), sink, "M475A HEAR: a pre-select of the monitor") {
            Ok(link) => {
                self.link = Some(link);
                self.reader = Some(HearReader::new(flow));
                self.refused.clear();
            }
            Err(error) => {
                if self.refused != flow {
                    wbs_log::warn("headphones", &format!("{sink} <- HEAR {flow}: not heard, {error}"));
                    self.refused = flow.to_string();
                }
            }
        }
    }
    /// Gives frame `index` of the block: the input and the flow, each by its gain.
    pub fn frame(&mut self, index: usize, input: (f32, f32)) -> (f32, f32) {
        let (input_gain, hear_gain) = (self.input_gain.next_gain(), self.hear_gain.next_gain());
        let heard = self.frames.get(index).copied().unwrap_or((0.0, 0.0));
        (input.0 * input_gain + heard.0 * hear_gain, input.1 * input_gain + heard.1 * hear_gain)
    }
}

/// The same as `HearMix::new`.
impl Default for HearMix {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A made-up flow: a ring of `length` frames whose sample at place p is p (so a gap or a repeat is seen), and a
    /// writer that the test moves.
    struct Ring {
        channels: usize,
        length: usize,
        head: Cell<usize>,
        there: Cell<bool>,
    }

    impl FlowSource for Ring {
        fn shape(&self, _flow: &str) -> Option<(usize, usize)> {
            self.there.get().then_some((self.channels, self.length))
        }
        fn head(&self, _flow: &str) -> Option<usize> {
            self.there.get().then_some(self.head.get())
        }
        fn read(&self, _flow: &str, start: usize, count: usize) -> Vec<Vec<f32>> {
            (0..self.channels).map(|channel| (0..count).map(|index| ((start + index) % self.length) as f32 + channel as f32 * 0.5).collect()).collect()
        }
    }

    fn ring(channels: usize) -> Ring {
        Ring { channels, length: 48000, head: Cell::new(10_000), there: Cell::new(true) }
    }

    #[test]
    fn the_order_is_hear_then_input_and_an_empty_hear_is_refused() {
        let flows = default_flows();
        let mut settings = Settings::default();
        assert_eq!(heard(&settings, &flows), None, "INPUT");
        settings.preselect = 1;
        assert_eq!(heard(&settings, &flows), Some("wbs-faders-master"), "HEAR 1 is the master at the start");
        assert_eq!(refusal(&settings, &flows), None);
        settings.preselect = 2;
        assert_eq!(heard(&settings, &flows), None);
        assert_eq!(refusal(&settings, &flows).as_deref(), Some("HEAR 2 has no source"));
        let off = Settings { preselect: 1, source: String::new(), ..Settings::default() };
        assert!(refusal(&off, &flows).is_some(), "an M475A at OFF runs no feed: HEAR is refused");
        assert_eq!((parse(&json!(3)), parse(&json!("input")), parse(&json!("4"))), (Ok(3), Ok(0), Ok(4)));
        assert!(parse(&json!(5)).is_err() && parse(&json!("five")).is_err() && parse(&json!(-1)).is_err());
        assert_eq!((hear_word(0), hear_word(2)), ("input".to_string(), "2".to_string()));
    }

    #[test]
    fn a_reader_follows_the_writer_with_no_gap_and_no_repeat() {
        let source = ring(2);
        let mut reader = HearReader::new("flow");
        let mut block = vec![(0.0f32, 0.0f32); 256];
        let mut heard: Vec<f32> = Vec::new();
        for _ in 0..40 {
            reader.block(&source, &mut block);
            heard.extend(block.iter().map(|frame| frame.0));
            source.head.set((source.head.get() + 256) % source.length);
        }
        assert_eq!(heard[0], (10_000 - LAND) as f32, "it lands 20 milliseconds behind the writer");
        assert!(heard.windows(2).all(|pair| pair[1] == pair[0] + 1.0), "each frame one time, in order");
        assert_eq!(block[0].1 - block[0].0, 0.5, "channel 2 is the right side");
        assert!(!reader.stopped());
    }

    #[test]
    fn a_flow_that_stops_gives_silence_and_is_reported() {
        let source = ring(2);
        let mut reader = HearReader::new("flow");
        let mut block = vec![(1.0f32, 1.0f32); 256];
        // The writer stands still: the reader drains what is there, then gives silence.
        for _ in 0..STOPPED_BLOCKS + 8 {
            reader.block(&source, &mut block);
        }
        assert!(block.iter().all(|frame| *frame == (0.0, 0.0)), "silence, nothing else");
        assert!(reader.stopped());
        // The writer starts again: sound again, from behind the writer.
        source.head.set(30_000);
        reader.block(&source, &mut block);
        assert_eq!(block[0].0, (30_000 - LAND) as f32);
        assert!(!reader.stopped());
        // The flow is gone.
        source.there.set(false);
        reader.block(&source, &mut block);
        assert!(block.iter().all(|frame| *frame == (0.0, 0.0)));
    }

    #[test]
    fn a_reader_that_fell_behind_lands_again() {
        let source = ring(2);
        let mut reader = HearReader::new("flow");
        let mut block = vec![(0.0f32, 0.0f32); 256];
        reader.block(&source, &mut block);
        source.head.set(10_000 + FARTHEST + 5_000);
        reader.block(&source, &mut block);
        assert_eq!(block[0].0, (10_000 + FARTHEST + 5_000 - LAND) as f32);
    }

    #[test]
    fn mono_goes_to_both_sides_and_six_channels_are_folded() {
        assert_eq!(stereo_frame(&[vec![0.25]], 0), (0.25, 0.25));
        assert_eq!(stereo_frame(&[vec![0.1], vec![0.2], vec![0.9]], 0), (0.1, 0.2), "other flows: channels 1 and 2");
        let folded = stereo_frame(&[vec![0.1], vec![0.2], vec![0.4], vec![0.9], vec![0.0], vec![0.0]], 0);
        let (left, right) = wbs_plugin::buses::fold_51(0.1f32 as f64, 0.2f32 as f64, 0.4f32 as f64, 0.0, 0.0);
        assert_eq!(folded, (left as f32, right as f32), "the centre is in both sides, the low-frequency channel in none");
        assert_eq!(stereo_frame(&[vec![f32::NAN], vec![0.5]], 0), (0.0, 0.5));
    }

    #[test]
    fn a_change_is_a_crossfade_with_no_restart() {
        let source = Ring { channels: 1, length: 48000, head: Cell::new(10_000), there: Cell::new(true) };
        let mut mix = HearMix::new();
        let advance = |source: &Ring| source.head.set((source.head.get() + 256) % source.length);
        // INPUT: the input passes as it is.
        mix.block(None, "wbs_test_hear_out", &source, 256);
        assert_eq!(mix.frame(0, (0.5, -0.5)), (0.5, -0.5));
        // HEAR: the input fades out and the flow fades in; no frame moves the input gain by more than one glide step.
        let mut before = 1.0f32;
        let mut last = (0.0, 0.0);
        for _ in 0..6 {
            advance(&source);
            mix.block(Some("wbs_test_hear_flow"), "wbs_test_hear_out", &source, 256);
            for index in 0..256 {
                // The flow is silence here (its samples are subtracted): what is left is the input by its gain.
                let heard = mix.frames[index].0;
                last = mix.frame(index, (1.0, 1.0));
                let input_gain = last.0 - heard * mix.hear_gain.present();
                assert!((before - input_gain).abs() <= GainGlide::largest_step(1.0) + 1e-3, "the input does not jump");
                before = input_gain;
            }
        }
        assert_eq!(mix.stopped(), Some(("wbs_test_hear_flow", false)));
        assert!(last.0 > 1000.0, "after the fade only the flow is heard (its samples are its ring places)");
        // Back to INPUT: the flow fades out, then its reader and its link go.
        for _ in 0..6 {
            advance(&source);
            mix.block(None, "wbs_test_hear_out", &source, 256);
            for index in 0..256 {
                last = mix.frame(index, (0.5, 0.5));
            }
        }
        assert_eq!(last, (0.5, 0.5));
        assert_eq!(mix.stopped(), None);
        assert!(!wbs_plugin::path::links().iter().any(|link| link.from == "flow:wbs_test_hear_flow"), "the link is given back");
    }

    #[test]
    fn a_flow_that_would_close_a_loop_is_not_heard() {
        let source = ring(2);
        let mut mix = HearMix::new();
        // The flow is its own output: the paths refuse a link into itself.
        let mut last = (1.0, 1.0);
        for _ in 0..4 {
            mix.block(Some("wbs_test_loop"), "flow:wbs_test_loop", &source, 256);
            for index in 0..256 {
                last = mix.frame(index, (1.0, 1.0));
            }
        }
        assert_eq!(mix.stopped(), None, "no reader: silence");
        assert_eq!(last, (0.0, 0.0), "the input is not heard in its place");
    }

    #[test]
    fn an_old_file_gives_the_default_flows() {
        assert_eq!(parse_saved(None), default_flows());
        assert_eq!(parse_saved(Some(&json!({"preselect_flows": ["a", "", "c"]}))), ["a".to_string(), String::new(), "c".to_string(), String::new()]);
    }
}
