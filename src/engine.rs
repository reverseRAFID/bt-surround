//! The audio router.
//!
//! One capture stream reads the system mix (from a virtual audio device). Each frame is split
//! into per-speaker mono queues according to the speaker's role. Every Bluetooth speaker has its
//! own output stream that pulls from its queue through a variable-rate resampler:
//!
//! * the queue is held at `delay + safety` milliseconds deep, which is how per-speaker delay is
//!   implemented (and why calibration only needs to change one number);
//! * each speaker runs on its own clock, so the queue slowly fills or drains. A small
//!   proportional controller nudges the resampling ratio (max ±0.5 %) to keep the depth on
//!   target, which keeps the speakers in sync for hours instead of drifting apart.

use crate::config::{Config, Role};
use crate::devices;
use crate::dsp::hermite;
use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub fn new(v: f32) -> Self {
        AtomicF32(AtomicU32::new(v.to_bits()))
    }
    pub fn load(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
    pub fn store(&self, v: f32) {
        self.0.store(v.to_bits(), Relaxed)
    }
}

/// State shared between the capture thread, one speaker's output thread and the UI.
pub struct SpeakerShared {
    pub queue: Mutex<VecDeque<f32>>,
    pub active: AtomicBool,
    pub role: AtomicU8,
    pub delay_ms: AtomicF32,
    pub volume: AtomicF32,
    // live stats for the UI
    pub fill_ms: AtomicF32,
    pub drift_ppm: AtomicF32,
    pub underruns: AtomicU64,
    pub out_rate: AtomicU32,
    /// Highest output level since the UI last read it (0..1).
    pub peak: AtomicF32,
}

/// A test signal replacing the source audio for a short while (identify / calibration).
pub struct Injection {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub pos: usize,
}

pub struct EngineShared {
    pub speakers: Vec<Arc<SpeakerShared>>,
    pub inject: Mutex<Option<Injection>>,
    pub src_rate: u32,
    pub safety_ms: AtomicF32,
    pub error: Mutex<Option<String>>,
    pub frames_captured: AtomicU64,
}

impl EngineShared {
    fn set_error(&self, msg: String) {
        *self.error.lock().unwrap() = Some(msg);
    }
}

pub struct Engine {
    pub shared: Arc<EngineShared>,
    pub info: String,
    _streams: Vec<cpal::Stream>,
}

impl Engine {
    pub fn start(cfg: &Config) -> Result<Engine> {
        let host = cpal::default_host();
        let src = cfg.source.as_ref().ok_or_else(|| anyhow!("Choose an audio source first"))?;
        let src_dev = if src.loopback {
            devices::find_output(&host, &src.device)
        } else {
            devices::find_input(&host, &src.device)
        }
        .ok_or_else(|| anyhow!("Source device \"{}\" not found", src.device))?;
        let src_sc = if src.loopback {
            src_dev.default_output_config()?
        } else {
            src_dev.default_input_config()?
        };
        let src_rate = src_sc.sample_rate().0;

        if cfg.speakers.iter().all(|s| s.device.is_none()) {
            return Err(anyhow!("Assign at least one speaker"));
        }

        let speakers: Vec<Arc<SpeakerShared>> = cfg
            .speakers
            .iter()
            .map(|s| {
                Arc::new(SpeakerShared {
                    queue: Mutex::new(VecDeque::with_capacity(src_rate as usize * 2)),
                    active: AtomicBool::new(s.device.is_some()),
                    role: AtomicU8::new(s.role.to_u8()),
                    delay_ms: AtomicF32::new(s.delay_ms),
                    volume: AtomicF32::new(s.volume),
                    fill_ms: AtomicF32::new(0.0),
                    drift_ppm: AtomicF32::new(0.0),
                    underruns: AtomicU64::new(0),
                    out_rate: AtomicU32::new(0),
                    peak: AtomicF32::new(0.0),
                })
            })
            .collect();

        let shared = Arc::new(EngineShared {
            speakers,
            inject: Mutex::new(None),
            src_rate,
            safety_ms: AtomicF32::new(cfg.safety_ms),
            error: Mutex::new(None),
            frames_captured: AtomicU64::new(0),
        });

        let mut streams = Vec::new();
        let mut info = format!(
            "Source: {} Hz, {} ch, {:?}",
            src_rate,
            src_sc.channels(),
            src_sc.sample_format()
        );

        for (i, sp) in cfg.speakers.iter().enumerate() {
            let Some(name) = &sp.device else { continue };
            let dev = devices::find_output(&host, name)
                .ok_or_else(|| anyhow!("Speaker \"{name}\" not found — is it connected?"))?;
            let sc = dev.default_output_config()?;
            let conf = sc.config();
            let s = shared.speakers[i].clone();
            s.out_rate.store(conf.sample_rate.0, Relaxed);
            let stream = match sc.sample_format() {
                SampleFormat::F32 => build_output::<f32>(&dev, &conf, s, shared.clone()),
                SampleFormat::I16 => build_output::<i16>(&dev, &conf, s, shared.clone()),
                SampleFormat::I32 => build_output::<i32>(&dev, &conf, s, shared.clone()),
                SampleFormat::U16 => build_output::<u16>(&dev, &conf, s, shared.clone()),
                f => Err(anyhow!("Unsupported sample format {f:?}")),
            }
            .with_context(|| format!("Opening speaker \"{name}\""))?;
            info += &format!("\n{name}: {} Hz, {} ch", conf.sample_rate.0, conf.channels);
            streams.push(stream);
        }

        // WASAPI loopback delivers no data while nothing is playing; playing silence into the
        // virtual device keeps the capture clock (and calibration) running.
        if src.loopback {
            let conf = src_sc.config();
            let stream = match src_sc.sample_format() {
                SampleFormat::F32 => build_silence::<f32>(&src_dev, &conf),
                SampleFormat::I16 => build_silence::<i16>(&src_dev, &conf),
                SampleFormat::I32 => build_silence::<i32>(&src_dev, &conf),
                SampleFormat::U16 => build_silence::<u16>(&src_dev, &conf),
                f => Err(anyhow!("Unsupported sample format {f:?}")),
            }
            .context("Opening loopback keep-alive")?;
            streams.push(stream);
        }

        let conf = src_sc.config();
        let capture = match src_sc.sample_format() {
            SampleFormat::F32 => build_capture::<f32>(&src_dev, &conf, shared.clone()),
            SampleFormat::I16 => build_capture::<i16>(&src_dev, &conf, shared.clone()),
            SampleFormat::I32 => build_capture::<i32>(&src_dev, &conf, shared.clone()),
            SampleFormat::U16 => build_capture::<u16>(&src_dev, &conf, shared.clone()),
            f => Err(anyhow!("Unsupported sample format {f:?}")),
        }
        .context("Opening audio source")?;
        streams.push(capture);

        for s in &streams {
            s.play()?;
        }

        Ok(Engine { shared, info, _streams: streams })
    }

    /// Push role / delay / volume / safety changes into the running engine (no restart needed).
    pub fn apply_live(&self, cfg: &Config) {
        self.shared.safety_ms.store(cfg.safety_ms);
        for (s, c) in self.shared.speakers.iter().zip(&cfg.speakers) {
            s.role.store(c.role.to_u8(), Relaxed);
            s.delay_ms.store(c.delay_ms);
            s.volume.store(c.volume);
        }
    }

    pub fn inject(&self, left: Vec<f32>, right: Vec<f32>) {
        self.shared.inject(left, right)
    }

    pub fn error(&self) -> Option<String> {
        self.shared.error.lock().unwrap().clone()
    }
}

impl EngineShared {
    pub fn inject(&self, left: Vec<f32>, right: Vec<f32>) {
        *self.inject.lock().unwrap() = Some(Injection { left, right, pos: 0 });
    }
}

fn build_capture<T>(dev: &cpal::Device, conf: &StreamConfig, shared: Arc<EngineShared>) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = conf.channels as usize;
    let src_rate = shared.src_rate as f32;
    let err_shared = shared.clone();
    let mut left: Vec<f32> = Vec::new();
    let mut right: Vec<f32> = Vec::new();

    let stream = dev.build_input_stream(
        conf,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let frames = data.len() / ch;
            left.clear();
            right.clear();
            for f in data.chunks_exact(ch) {
                let l: f32 = f[0].to_sample();
                let r: f32 = if ch > 1 { f[1].to_sample() } else { l };
                left.push(l);
                right.push(r);
            }

            if let Ok(mut inj) = shared.inject.try_lock() {
                if let Some(j) = inj.as_mut() {
                    let total = j.left.len().max(j.right.len());
                    for i in 0..frames {
                        let p = j.pos + i;
                        left[i] = j.left.get(p).copied().unwrap_or(0.0);
                        right[i] = j.right.get(p).copied().unwrap_or(0.0);
                    }
                    j.pos += frames;
                    if j.pos >= total {
                        *inj = None;
                    }
                }
            }

            for sp in &shared.speakers {
                if !sp.active.load(Relaxed) {
                    continue;
                }
                let role = Role::from_u8(sp.role.load(Relaxed));
                let cap = ((sp.delay_ms.load() + shared.safety_ms.load() + 500.0) / 1000.0 * src_rate) as usize;
                let mut q = sp.queue.lock().unwrap();
                match role {
                    Role::Left => q.extend(left.iter().copied()),
                    Role::Right => q.extend(right.iter().copied()),
                    Role::Mono => q.extend(left.iter().zip(&right).map(|(l, r)| 0.5 * (l + r))),
                }
                if q.len() > cap {
                    let excess = q.len() - cap;
                    q.drain(..excess);
                }
            }
            shared.frames_captured.fetch_add(frames as u64, Relaxed);
        },
        move |e| err_shared.set_error(format!("Source error: {e}")),
        None,
    )?;
    Ok(stream)
}

fn build_output<T>(
    dev: &cpal::Device,
    conf: &StreamConfig,
    sp: Arc<SpeakerShared>,
    shared: Arc<EngineShared>,
) -> Result<cpal::Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let ch = conf.channels as usize;
    let out_rate = conf.sample_rate.0 as f64;
    let src_rate = shared.src_rate as f64;
    let base_step = src_rate / out_rate;

    // resampler + controller state, owned by the callback
    let mut prev = 0.0f32;
    let mut frac = 0.0f64;
    let mut ema = -1.0f64;
    let mut last_target = -1.0f64;
    let mut played = 0.0f64; // output frames since the source started

    const GAIN: f64 = 0.2; // 10 ms of excess buffer -> +0.2 % speed
    const MAX_CORR: f64 = 0.005;
    const SMOOTH_S: f64 = 0.5;

    let err_shared = shared.clone();
    let stream = dev.build_output_stream(
        conf,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            let frames = data.len() / ch;
            let target = (sp.delay_ms.load() + shared.safety_ms.load()) as f64 / 1000.0 * src_rate;
            let vol = sp.volume.load();
            let mut q = sp.queue.lock().unwrap();
            let fill = q.len() as f64;

            // Nothing captured yet: play silence and leave the queue alone, otherwise we'd eat
            // our own padding before the source starts and begin out of alignment.
            if shared.frames_captured.load(Relaxed) == 0 {
                drop(q);
                data.fill(T::EQUILIBRIUM);
                return;
            }

            // Warm-up (first second): fast smoothing + tight jump threshold so every speaker
            // locks onto its target quickly. Afterwards: slow and gentle.
            let warm = played < out_rate;
            played += frames as f64;
            let (smooth_s, jump_ms) = if warm { (0.05, 0.003) } else { (SMOOTH_S, 0.030) };
            let alpha = 1.0 - (-(frames as f64) / (out_rate * smooth_s)).exp();
            ema = if ema < 0.0 { fill } else { ema + alpha * (fill - ema) };

            // Delay changed, or we are far off target (startup, glitch): jump straight there.
            // Correct by the *smoothed* error: the instantaneous fill swings by a whole callback
            // period depending on whether capture or playback ran last.
            if (target - last_target).abs() > 1.0 || (ema - target).abs() > jump_ms * src_rate {
                let n = (target - ema).round();
                if n < 0.0 {
                    let n = (-n as usize).min(q.len());
                    q.drain(..n);
                    ema -= n as f64;
                } else {
                    for _ in 0..n as usize {
                        q.push_front(0.0);
                    }
                    ema += n;
                }
                last_target = target;
            }

            let corr = (GAIN * (ema - target) / src_rate).clamp(-MAX_CORR, MAX_CORR);
            let step = base_step * (1.0 + corr);

            let mut underrun = false;
            let mut peak = 0.0f32;
            for f in 0..frames {
                let y = if q.len() >= 3 {
                    let y = hermite(prev, q[0], q[1], q[2], frac as f32);
                    frac += step;
                    while frac >= 1.0 {
                        match q.pop_front() {
                            Some(v) => prev = v,
                            None => break,
                        }
                        frac -= 1.0;
                    }
                    y
                } else {
                    underrun = true;
                    0.0
                };
                let out = (y * vol).clamp(-1.0, 1.0);
                peak = peak.max(out.abs());
                let v = T::from_sample(out);
                for c in &mut data[f * ch..(f + 1) * ch] {
                    *c = v;
                }
            }
            drop(q);

            if underrun {
                sp.underruns.fetch_add(1, Relaxed);
            }
            sp.fill_ms.store((ema / src_rate * 1000.0) as f32);
            sp.drift_ppm.store((corr * 1e6) as f32);
            if peak > sp.peak.load() {
                sp.peak.store(peak);
            }
        },
        move |e| err_shared.set_error(format!("Speaker error: {e}")),
        None,
    )?;
    Ok(stream)
}

fn build_silence<T: SizedSample>(dev: &cpal::Device, conf: &StreamConfig) -> Result<cpal::Stream> {
    Ok(dev.build_output_stream(
        conf,
        |data: &mut [T], _: &cpal::OutputCallbackInfo| data.fill(T::EQUILIBRIUM),
        |_| {},
        None,
    )?)
}
