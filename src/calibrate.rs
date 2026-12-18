//! Microphone-based delay calibration.
//!
//! A chirp is injected into the *source* on the left channel, and the same chirp exactly `GAP_S`
//! later on the right channel. Because both are injected into the same sample stream they leave
//! the router perfectly aligned; anything that separates them by more or less than `GAP_S` at the
//! microphone is the latency difference between the two speakers' paths (queue + Bluetooth +
//! speaker DSP). The left delay is then adjusted by that difference.

use crate::devices;
use crate::dsp::{chirp, xcorr_abs};
use crate::engine::EngineShared;
use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const GAP_S: f32 = 1.0;
const CHIRP_S: f32 = 0.15;
const F0: f32 = 300.0;
const F1: f32 = 6000.0;
/// Good rounds needed (the median is used), and the most rounds tried to get them.
const ROUNDS: usize = 3;
const MAX_ROUNDS: usize = 5;
const WAKE_S: f32 = 0.6;
const PAUSE_S: f32 = 0.4;
/// Peak must stand this far above the median correlation level.
const MIN_CONFIDENCE: f32 = 100.0;

#[derive(Clone, Debug)]
pub struct CalResult {
    /// How much later the right speaker is heard than the left (ms), before correction.
    pub right_late_ms: f32,
    pub left_delay_ms: f32,
    pub right_delay_ms: f32,
    pub confidence: f32,
    pub spread_ms: f32,
    /// Set by the UI once the delays have been copied into the config.
    pub applied: bool,
}

#[derive(Clone, Debug, Default)]
pub enum CalState {
    #[default]
    Idle,
    Running(String),
    Done(Result<CalResult, String>),
}

/// Runs on a background thread. `left`/`right` are the speaker indices with those roles.
pub fn run(
    engine: Arc<EngineShared>,
    mic_name: Option<String>,
    left: usize,
    right: usize,
    state: Arc<Mutex<CalState>>,
) -> Result<CalResult> {
    let set = |s: String| *state.lock().unwrap() = CalState::Running(s);

    let host = cpal::default_host();
    let mic = match &mic_name {
        Some(n) => devices::find_input(&host, n).ok_or_else(|| anyhow!("Microphone \"{n}\" not found"))?,
        None => host.default_input_device().ok_or_else(|| anyhow!("No microphone found"))?,
    };
    let mic_sc = mic.default_input_config()?;
    let mic_rate = mic_sc.sample_rate().0;
    let recording = Arc::new(Mutex::new(Vec::<f32>::new()));
    let conf = mic_sc.config();
    let stream = match mic_sc.sample_format() {
        SampleFormat::F32 => record::<f32>(&mic, &conf, recording.clone()),
        SampleFormat::I16 => record::<i16>(&mic, &conf, recording.clone()),
        SampleFormat::I32 => record::<i32>(&mic, &conf, recording.clone()),
        SampleFormat::U16 => record::<u16>(&mic, &conf, recording.clone()),
        f => Err(anyhow!("Unsupported microphone format {f:?}")),
    }?;
    stream.play()?;

    let src_rate = engine.src_rate;
    let c_src = chirp(src_rate, CHIRP_S, F0, F1, 0.7);
    let gap = (GAP_S * src_rate as f32) as usize;
    // Wake-up: Bluetooth speakers (and mic noise suppression) swallow the first sound after
    // silence, so play quiet noise on both speakers first, then a short pause, then the chirps.
    let wake = noise((WAKE_S * src_rate as f32) as usize, 0.08);
    let start = wake.len() + (PAUSE_S * src_rate as f32) as usize;
    let len = start + gap + c_src.len();
    let mut left_buf = vec![0.0f32; len];
    let mut right_buf = vec![0.0f32; len];
    left_buf[..wake.len()].copy_from_slice(&wake);
    right_buf[..wake.len()].copy_from_slice(&wake);
    left_buf[start..start + c_src.len()].copy_from_slice(&c_src);
    right_buf[start + gap..].copy_from_slice(&c_src);

    let template = chirp(mic_rate, CHIRP_S, F0, F1, 1.0);
    let max_delay = engine.speakers.iter().map(|s| s.delay_ms.load()).fold(0.0f32, f32::max);
    let listen = Duration::from_secs_f32(
        len as f32 / src_rate as f32 + 1.0 + (max_delay + engine.safety_ms.load()) / 1000.0,
    );

    let mut diffs = Vec::new();
    let mut confidences = Vec::new();
    let mut last_problem = String::new();
    for round in 1..=MAX_ROUNDS {
        if diffs.len() >= ROUNDS {
            break;
        }
        set(format!("Round {round}: playing chirps — keep quiet…"));
        recording.lock().unwrap().clear();
        std::thread::sleep(Duration::from_millis(300));
        engine.inject(left_buf.clone(), right_buf.clone());
        std::thread::sleep(listen);
        let rec = std::mem::take(&mut *recording.lock().unwrap());
        if rec.len() < template.len() * 4 {
            return Err(anyhow!("The microphone delivered no audio"));
        }

        set(format!("Round {round}: analysing…"));
        let x = xcorr_abs(&rec, &template);
        let mut sorted = x.clone();
        sorted.sort_unstable_by(f32::total_cmp);
        let floor = sorted[sorted.len() / 2].max(1e-12);

        // The two chirps must arrive about GAP_S apart; among the strongest peaks, take the
        // pair with that spacing whose weaker member is strongest.
        let peaks = top_peaks(&x, 12, mic_rate as usize * 30 / 1000);
        let gap_mic = GAP_S * mic_rate as f32;
        let mut best: Option<(usize, usize, f32)> = None;
        for &a in &peaks {
            for &b in &peaks {
                if b <= a || ((b - a) as f32 - gap_mic).abs() > 0.4 * gap_mic {
                    continue;
                }
                let score = x[a].min(x[b]);
                if best.map_or(true, |(_, _, s)| score > s) {
                    best = Some((a, b, score));
                }
            }
        }
        let (first, second) = match best {
            Some((a, b, _)) => (a, b),
            None => {
                last_problem = "couldn't find both chirps".into();
                continue;
            }
        };
        let (conf_l, conf_r) = (x[first] / floor, x[second] / floor);
        let late_s = (second - first) as f32 / mic_rate as f32 - GAP_S;

        if let Some(dir) = std::env::var_os("BT_CAL_DEBUG") {
            let ms = |i: usize| i as f32 * 1000.0 / mic_rate as f32;
            eprintln!(
                "round {round}: left chirp at {:.1} ms ({conf_l:.0}x) | right chirp at {:.1} ms ({conf_r:.0}x) | right late {:.1} ms",
                ms(first), ms(second), late_s * 1000.0
            );
            let path = std::path::Path::new(&dir).join(format!("cal_round{round}.f32"));
            let bytes: Vec<u8> = rec.iter().flat_map(|v| v.to_le_bytes()).collect();
            let _ = std::fs::write(path, bytes);
        }

        if conf_l.min(conf_r) < MIN_CONFIDENCE {
            let which = if conf_l < conf_r { "left" } else { "right" };
            last_problem = format!("the {which} speaker was too quiet at the mic");
            continue;
        }
        confidences.push(conf_l.min(conf_r));
        diffs.push(late_s * 1000.0);
    }
    if diffs.len() < 2 {
        return Err(anyhow!(
            "Calibration failed: {last_problem}. Raise the speaker volume, point the speakers at \
             the PC, move the mic closer, or make the room quieter."
        ));
    }
    drop(stream);

    diffs.sort_unstable_by(f32::total_cmp);
    let right_late_ms = diffs[diffs.len() / 2];
    let spread_ms = diffs[diffs.len() - 1] - diffs[0];

    // Right heard later -> delay left more (and vice versa). Keep the smaller delay at 0.
    let mut l = engine.speakers[left].delay_ms.load() + right_late_ms;
    let mut r = engine.speakers[right].delay_ms.load();
    let m = l.min(r);
    l -= m;
    r -= m;

    Ok(CalResult {
        right_late_ms,
        left_delay_ms: l,
        right_delay_ms: r,
        confidence: confidences.iter().copied().fold(f32::INFINITY, f32::min),
        spread_ms,
        applied: false,
    })
}

/// Indices of the `n` largest values in `x`, each at least `min_sep` apart.
fn top_peaks(x: &[f32], n: usize, min_sep: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..x.len()).collect();
    order.sort_unstable_by(|&a, &b| x[b].total_cmp(&x[a]));
    let mut peaks = Vec::new();
    for i in order {
        if peaks.iter().all(|&p: &usize| p.abs_diff(i) > min_sep) {
            peaks.push(i);
            if peaks.len() == n {
                break;
            }
        }
    }
    peaks
}

/// Deterministic white noise (simple LCG) for the wake-up burst.
fn noise(n: usize, amp: f32) -> Vec<f32> {
    let mut state: u32 = 0x1234_5678;
    let fade = (n / 10).max(1);
    (0..n)
        .map(|i| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let v = (state >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
            let env = (i.min(n - 1 - i) as f32 / fade as f32).min(1.0);
            amp * env * v
        })
        .collect()
}

fn record<T>(dev: &cpal::Device, conf: &cpal::StreamConfig, out: Arc<Mutex<Vec<f32>>>) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = conf.channels as usize;
    Ok(dev.build_input_stream(
        conf,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let mut o = out.lock().unwrap();
            o.extend(data.chunks_exact(ch).map(|f| f.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / ch as f32));
        },
        |_| {},
        None,
    )?)
}
