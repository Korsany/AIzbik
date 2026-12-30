use crate::model::{EQ_FREQS, EqSettings};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use crossbeam_channel::{Receiver, Sender, unbounded};
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphError;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

pub enum AudioCmd {
    Load { path: PathBuf, auto_play: bool },
    Play,
    Pause,
    Stop,
    Seek(f64),
    SetVolume(f32),
    SetSpeed(f32),
    SetEq(EqSettings),
}

#[derive(Debug, Clone)]
pub enum AudioEvent {
    Loaded {
        path: PathBuf,
        duration_sec: f64,
        sample_rate: u32,
    },
    Ended(PathBuf),
    Error(String),
}

/// RBJ peaking biquad filter (stereo state).
#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: [f32; 2],
    z2: [f32; 2],
}

impl Biquad {
    fn unity() -> Self {
        Self {
            b0: 1.0,
            ..Default::default()
        }
    }

    fn peaking(sample_rate: f32, freq: f32, q: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            return Self::unity();
        }
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w0) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: [0.0; 2],
            z2: [0.0; 2],
        }
    }

    #[inline]
    fn process(&mut self, ch: usize, x: f32) -> f32 {
        let y = self.b0 * x + self.z1[ch];
        self.z1[ch] = self.b1 * x - self.a1 * y + self.z2[ch];
        self.z2[ch] = self.b2 * x - self.a2 * y;
        y
    }

    fn update_coeffs(&mut self, sample_rate: f32, freq: f32, q: f32, gain_db: f32) {
        let next = Self::peaking(sample_rate, freq, q, gain_db);
        self.b0 = next.b0;
        self.b1 = next.b1;
        self.b2 = next.b2;
        self.a1 = next.a1;
        self.a2 = next.a2;
    }

    fn reset(&mut self) {
        self.z1 = [0.0; 2];
        self.z2 = [0.0; 2];
    }
}

struct SharedBuffer {
    /// Interleaved stereo samples (L, R, L, R, ...)
    samples: VecDeque<f32>,
    /// Source sample rate of current track
    src_rate: u32,
    /// Current playback frame position in source track (fractional)
    frame_pos: f64,
    /// True when decoder reached EOF
    eof: bool,
    /// Fractional read phase inside current stereo pair `[0.0, 1.0)`
    phase: f64,
    /// Previous stereo frame for linear interpolation
    prev: [f32; 2],
    /// Currently queued stereo frame
    cur: [f32; 2],
    has_cur: bool,
    /// Generation counter to discard stale samples on seek/load
    generation: u64,
}

impl SharedBuffer {
    fn new() -> Self {
        Self {
            samples: VecDeque::with_capacity(48_000 * 2),
            src_rate: 44_100,
            frame_pos: 0.0,
            eof: false,
            phase: 0.0,
            prev: [0.0; 2],
            cur: [0.0; 2],
            has_cur: false,
            generation: 0,
        }
    }

    fn clear(&mut self, new_frame_pos: f64) {
        self.samples.clear();
        self.frame_pos = new_frame_pos;
        self.eof = false;
        self.phase = 0.0;
        self.prev = [0.0; 2];
        self.cur = [0.0; 2];
        self.has_cur = false;
        self.generation = self.generation.wrapping_add(1);
    }

    fn queued_frames(&self) -> usize {
        self.samples.len() / 2
    }

    fn pop_frame(&mut self) -> Option<[f32; 2]> {
        if self.samples.len() >= 2 {
            let l = self.samples.pop_front()?;
            let r = self.samples.pop_front()?;
            Some([l, r])
        } else {
            None
        }
    }
}

struct SharedState {
    buffer: Mutex<SharedBuffer>,
    eq: Mutex<EqSettings>,
    eq_dirty: AtomicBool,
    playing: AtomicBool,
    has_track: AtomicBool,
    volume_bits: AtomicU32,
    speed_bits: AtomicU32,
    position_bits: AtomicU64,
    duration_bits: AtomicU64,
    level_bits: AtomicU32,
    finished_gen: AtomicU64,
    stream_error: AtomicBool,
}

impl SharedState {
    fn new(volume: f32, speed: f32, eq: EqSettings) -> Self {
        Self {
            buffer: Mutex::new(SharedBuffer::new()),
            eq: Mutex::new(eq),
            eq_dirty: AtomicBool::new(true),
            playing: AtomicBool::new(false),
            has_track: AtomicBool::new(false),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            speed_bits: AtomicU32::new(speed.clamp(0.5, 2.0).to_bits()),
            position_bits: AtomicU64::new(0.0f64.to_bits()),
            duration_bits: AtomicU64::new(0.0f64.to_bits()),
            level_bits: AtomicU32::new(0.0f32.to_bits()),
            finished_gen: AtomicU64::new(u64::MAX),
            stream_error: AtomicBool::new(false),
        }
    }

    fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Relaxed))
    }

    fn speed(&self) -> f32 {
        f32::from_bits(self.speed_bits.load(Ordering::Relaxed))
    }

    fn position(&self) -> f64 {
        f64::from_bits(self.position_bits.load(Ordering::Relaxed))
    }

    fn level(&self) -> f32 {
        f32::from_bits(self.level_bits.load(Ordering::Relaxed))
    }
}

pub struct AudioEngine {
    cmd_tx: Sender<AudioCmd>,
    pub event_rx: Receiver<AudioEvent>,
    shared: Arc<SharedState>,
    _stream: Option<Stream>,
    last_recover: std::time::Instant,
}

impl AudioEngine {
    pub fn new(volume: f32, speed: f32, eq: EqSettings) -> Self {
        let (cmd_tx, cmd_rx) = unbounded();
        let (event_tx, event_rx) = unbounded();
        let shared = Arc::new(SharedState::new(volume, speed, eq));

        let stream = build_output_stream(Arc::clone(&shared), event_tx.clone());
        let decoder_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("aizbik-decoder".into())
            .spawn(move || decoder_loop(cmd_rx, event_tx, decoder_shared))
            .ok();

        Self {
            cmd_tx,
            event_rx,
            shared,
            _stream: stream,
            last_recover: std::time::Instant::now(),
        }
    }

    /// Rebuilds the OS audio output stream if it errored or disconnected (common on Android after calls/background/BT).
    pub fn check_and_recover_stream(&mut self) {
        let need = self.shared.stream_error.load(Ordering::Acquire)
            || (self._stream.is_none() && self.shared.playing.load(Ordering::Relaxed));
        if !need || self.last_recover.elapsed() < Duration::from_millis(2500) {
            return;
        }
        self.last_recover = std::time::Instant::now();
        self.shared.stream_error.store(false, Ordering::Release);
        self._stream = None;
        let (dummy_tx, _) = unbounded();
        self._stream = build_output_stream(Arc::clone(&self.shared), dummy_tx);
    }

    pub fn send(&self, cmd: AudioCmd) {
        if matches!(cmd, AudioCmd::Play | AudioCmd::Load { .. }) && self._stream.is_none() {
            self.shared.stream_error.store(true, Ordering::Release);
        }
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn position_sec(&self) -> f64 {
        self.shared.position()
    }

    pub fn is_playing(&self) -> bool {
        self.shared.playing.load(Ordering::Relaxed)
    }

    pub fn level(&self) -> f32 {
        self.shared.level()
    }

    pub fn has_output(&self) -> bool {
        self._stream.is_some()
    }
}

fn build_output_stream(shared: Arc<SharedState>, _event_tx: Sender<AudioEvent>) -> Option<Stream> {
    let host = cpal::default_host();
    let device = host.default_output_device()?;
    let supported = device.default_output_config().ok()?;
    let config: StreamConfig = supported.clone().into();
    let out_channels = config.channels as usize;
    let out_rate = config.sample_rate.0 as f32;

    let mut eq_filters = [Biquad::unity(); 10];
    let mut eq_enabled = false;
    let mut preamp = 1.0f32;
    let mut smooth_vol = shared.volume();
    let mut last_gen = 0u64;

    let err_shared = Arc::clone(&shared);
    let mut render = move |out: &mut [f32]| {
        if shared.eq_dirty.swap(false, Ordering::AcqRel)
            && let Ok(settings) = shared.eq.lock()
        {
            eq_enabled = settings.enabled;
            preamp = 10.0f32.powf(settings.preamp_db / 20.0);
            for (i, freq) in EQ_FREQS.iter().enumerate() {
                eq_filters[i].update_coeffs(out_rate, *freq, 1.414, settings.bands_db[i]);
            }
        }

        let target_vol = shared.volume();
        let speed = shared.speed() as f64;
        let playing = shared.playing.load(Ordering::Relaxed);
        let frames = out.len() / out_channels.max(1);

        if !playing {
            let decay = 0.992f32;
            let mut lv = shared.level() * 0.85;
            if lv < 0.001 {
                lv = 0.0;
            }
            shared.level_bits.store(lv.to_bits(), Ordering::Relaxed);
            for sample in out.iter_mut() {
                smooth_vol *= decay;
                *sample = 0.0;
            }
            smooth_vol = target_vol;
            return;
        }

        let mut peak = 0.0f32;
        if let Ok(mut buf) = shared.buffer.lock() {
            if buf.generation != last_gen {
                last_gen = buf.generation;
                for f in &mut eq_filters {
                    f.reset();
                }
            }
            let ratio = (buf.src_rate as f64 / out_rate as f64) * speed;

            for frame_idx in 0..frames {
                if !buf.has_cur {
                    if let Some(next) = buf.pop_frame() {
                        buf.cur = next;
                        buf.prev = next;
                        buf.has_cur = true;
                    } else {
                        if buf.eof {
                            shared.finished_gen.store(buf.generation, Ordering::Release);
                        }
                        let base = frame_idx * out_channels;
                        out[base..].fill(0.0);
                        break;
                    }
                }

                let t = buf.phase as f32;
                let mut l = buf.prev[0] + (buf.cur[0] - buf.prev[0]) * t;
                let mut r = buf.prev[1] + (buf.cur[1] - buf.prev[1]) * t;

                buf.phase += ratio;
                while buf.phase >= 1.0 {
                    buf.phase -= 1.0;
                    buf.prev = buf.cur;
                    if let Some(next) = buf.pop_frame() {
                        buf.cur = next;
                        buf.frame_pos += 1.0;
                    } else {
                        buf.has_cur = false;
                        if buf.eof {
                            shared.finished_gen.store(buf.generation, Ordering::Release);
                        }
                        break;
                    }
                }

                if eq_enabled {
                    l *= preamp;
                    r *= preamp;
                    for f in &mut eq_filters {
                        l = f.process(0, l);
                        r = f.process(1, r);
                    }
                    // Gentle soft-clip when EQ boosts push past 1.0
                    l = soft_limit(l);
                    r = soft_limit(r);
                }

                smooth_vol += (target_vol - smooth_vol) * 0.004;
                l *= smooth_vol;
                r *= smooth_vol;

                let p = l.abs().max(r.abs());
                if p > peak {
                    peak = p;
                }

                let base = frame_idx * out_channels;
                if out_channels == 1 {
                    out[base] = (l + r) * 0.5;
                } else {
                    out[base] = l;
                    out[base + 1] = r;
                    for c in 2..out_channels {
                        out[base + c] = 0.0;
                    }
                }
            }

            let pos_sec = (buf.frame_pos + buf.phase) / buf.src_rate.max(1) as f64;
            shared
                .position_bits
                .store(pos_sec.to_bits(), Ordering::Relaxed);
        } else {
            out.fill(0.0);
        }

        let prev_lv = shared.level();
        let next_lv = if peak > prev_lv {
            peak
        } else {
            prev_lv * 0.88 + peak * 0.12
        };
        shared
            .level_bits
            .store(next_lv.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    };

    let err_fn = move |err| {
        eprintln!("AIzbik audio output error: {err}");
        err_shared.stream_error.store(true, Ordering::Release);
    };

    let stream = match supported.sample_format() {
        SampleFormat::F32 => device
            .build_output_stream(&config, move |data: &mut [f32], _| render(data), err_fn, None)
            .ok()?,
        SampleFormat::I16 => {
            let mut scratch = Vec::new();
            device
                .build_output_stream(
                    &config,
                    move |data: &mut [i16], _| {
                        scratch.resize(data.len(), 0.0);
                        render(&mut scratch);
                        for (dst, src) in data.iter_mut().zip(scratch.iter()) {
                            *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                        }
                    },
                    err_fn,
                    None,
                )
                .ok()?
        }
        SampleFormat::U16 => {
            let mut scratch = Vec::new();
            device
                .build_output_stream(
                    &config,
                    move |data: &mut [u16], _| {
                        scratch.resize(data.len(), 0.0);
                        render(&mut scratch);
                        for (dst, src) in data.iter_mut().zip(scratch.iter()) {
                            *dst = ((src.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16;
                        }
                    },
                    err_fn,
                    None,
                )
                .ok()?
        }
        _ => return None,
    };

    let _ = stream.play();
    Some(stream)
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    if x.abs() <= 0.9 {
        x
    } else {
        x.signum() * (0.9 + 0.1 * ((x.abs() - 0.9) * 5.0).tanh())
    }
}

struct ActiveTrack {
    path: PathBuf,
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    sample_rate: u32,
    duration_sec: f64,
    sample_buf: Option<SampleBuffer<f32>>,
    eof_sent: bool,
    generation: u64,
}

fn open_track(path: &Path) -> Result<ActiveTrack, String> {
    let file = File::open(path).map_err(|e| format!("Не удалось открыть файл: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Формат не поддерживается: {e}"))?;

    let format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "В файле нет аудиодорожки".to_string())?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44_100);
    let duration_sec = match (track.codec_params.n_frames, track.codec_params.time_base) {
        (Some(frames), Some(tb)) => {
            let t = tb.calc_time(frames);
            t.seconds as f64 + t.frac
        }
        (Some(frames), None) => frames as f64 / sample_rate.max(1) as f64,
        _ => 0.0,
    };

    let decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Ошибка декодера: {e}"))?;

    Ok(ActiveTrack {
        path: path.to_path_buf(),
        format,
        decoder,
        track_id,
        sample_rate,
        duration_sec,
        sample_buf: None,
        eof_sent: false,
        generation: 0,
    })
}

fn decoder_loop(cmd_rx: Receiver<AudioCmd>, event_tx: Sender<AudioEvent>, shared: Arc<SharedState>) {
    let mut active: Option<ActiveTrack> = None;
    let mut pending_ended: Option<(PathBuf, u64)> = None;
    let mut err_streak: u32 = 0;

    loop {
        // Drain commands first
        let mut got_cmd = false;
        while let Ok(cmd) = cmd_rx.try_recv() {
            got_cmd = true;
            if matches!(cmd, AudioCmd::Load { .. } | AudioCmd::Seek(_) | AudioCmd::Stop) {
                err_streak = 0;
            }
            handle_cmd(cmd, &mut active, &mut pending_ended, &event_tx, &shared);
        }

        // Check if playback buffer actually drained EOF
        if let Some((path, generation)) = pending_ended.as_ref()
            && shared.finished_gen.load(Ordering::Acquire) == *generation
        {
            let finished_path = path.clone();
            pending_ended = None;
            shared.playing.store(false, Ordering::Relaxed);
            let _ = event_tx.send(AudioEvent::Ended(finished_path));
        }

        // Decode ahead up to ~0.35s
        let mut decoded_work = false;
        if let Some(track) = active.as_mut()
            && !track.eof_sent
        {
            let target_frames = (track.sample_rate as usize / 3).max(8_192);
            let need_more = shared
                .buffer
                .lock()
                .map(|b| b.queued_frames() < target_frames)
                .unwrap_or(false);

            if need_more {
                match track.format.next_packet() {
                    Ok(packet) => {
                        if packet.track_id() != track.track_id {
                            continue;
                        }
                        match track.decoder.decode(&packet) {
                            Ok(audio_buf) => {
                                err_streak = 0;
                                let spec = *audio_buf.spec();
                                let channels = spec.channels.count().max(1);
                                let frames = audio_buf.frames();
                                let sb = track.sample_buf.get_or_insert_with(|| {
                                    SampleBuffer::<f32>::new(frames as u64, spec)
                                });
                                if sb.capacity() < frames * channels {
                                    *sb = SampleBuffer::<f32>::new(frames as u64, spec);
                                }
                                sb.copy_interleaved_ref(audio_buf);
                                let interleaved = sb.samples();

                                if let Ok(mut buf) = shared.buffer.lock() {
                                    if channels == 1 {
                                        for &s in interleaved {
                                            buf.samples.push_back(s);
                                            buf.samples.push_back(s);
                                        }
                                    } else {
                                        for chunk in interleaved.chunks_exact(channels) {
                                            buf.samples.push_back(chunk[0]);
                                            buf.samples.push_back(chunk[1]);
                                        }
                                    }
                                }
                                decoded_work = true;
                            }
                            Err(SymphError::DecodeError(_)) => {
                                err_streak = err_streak.saturating_add(1);
                                decoded_work = err_streak < 32;
                            }
                            Err(_) => {
                                err_streak = err_streak.saturating_add(1);
                                if err_streak >= 12 {
                                    track.eof_sent = true;
                                } else {
                                    decoded_work = true;
                                }
                            }
                        }
                    }
                    Err(SymphError::ResetRequired) => {
                        track.decoder.reset();
                        decoded_work = true;
                    }
                    Err(SymphError::DecodeError(_)) => {
                        err_streak = err_streak.saturating_add(1);
                        decoded_work = err_streak < 32;
                    }
                    Err(SymphError::IoError(err))
                        if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                    {
                        track.eof_sent = true;
                        if let Ok(mut buf) = shared.buffer.lock() {
                            buf.eof = true;
                        }
                        pending_ended = Some((track.path.clone(), track.generation));
                    }
                    Err(_) => {
                        err_streak = err_streak.saturating_add(1);
                        if err_streak >= 10 {
                            track.eof_sent = true;
                            if let Ok(mut buf) = shared.buffer.lock() {
                                buf.eof = true;
                            }
                            pending_ended = Some((track.path.clone(), track.generation));
                        } else {
                            thread::sleep(Duration::from_millis(5));
                            decoded_work = true;
                        }
                    }
                }
            }
        }

        if !got_cmd && !decoded_work {
            match cmd_rx.recv_timeout(Duration::from_millis(20)) {
                Ok(cmd) => {
                    handle_cmd(cmd, &mut active, &mut pending_ended, &event_tx, &shared);
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
            }
        }
    }
}

fn handle_cmd(
    cmd: AudioCmd,
    active: &mut Option<ActiveTrack>,
    pending_ended: &mut Option<(PathBuf, u64)>,
    event_tx: &Sender<AudioEvent>,
    shared: &Arc<SharedState>,
) {
    match cmd {
        AudioCmd::Load { path, auto_play } => {
            *pending_ended = None;
            shared.playing.store(false, Ordering::Relaxed);
            match open_track(&path) {
                Ok(mut track) => {
                    let duration_sec = track.duration_sec;
                    let sample_rate = track.sample_rate;
                    if let Ok(mut buf) = shared.buffer.lock() {
                        buf.src_rate = sample_rate;
                        buf.clear(0.0);
                        track.generation = buf.generation;
                    }
                    shared
                        .position_bits
                        .store(0.0f64.to_bits(), Ordering::Relaxed);
                    shared
                        .duration_bits
                        .store(duration_sec.to_bits(), Ordering::Relaxed);
                    shared.has_track.store(true, Ordering::Relaxed);
                    shared.finished_gen.store(u64::MAX, Ordering::Release);
                    *active = Some(track);
                    if auto_play {
                        shared.playing.store(true, Ordering::Relaxed);
                    }
                    let _ = event_tx.send(AudioEvent::Loaded {
                        path,
                        duration_sec,
                        sample_rate,
                    });
                }
                Err(err) => {
                    shared.has_track.store(false, Ordering::Relaxed);
                    *active = None;
                    let _ = event_tx.send(AudioEvent::Error(err));
                }
            }
        }
        AudioCmd::Play => {
            if active.is_some() {
                shared.playing.store(true, Ordering::Relaxed);
            }
        }
        AudioCmd::Pause => {
            shared.playing.store(false, Ordering::Relaxed);
        }
        AudioCmd::Stop => {
            shared.playing.store(false, Ordering::Relaxed);
            shared.has_track.store(false, Ordering::Relaxed);
            *active = None;
            *pending_ended = None;
            if let Ok(mut buf) = shared.buffer.lock() {
                buf.clear(0.0);
            }
            shared
                .position_bits
                .store(0.0f64.to_bits(), Ordering::Relaxed);
        }
        AudioCmd::Seek(target_sec) => {
            if let Some(track) = active.as_mut() {
                let clamped = if track.duration_sec > 0.0 {
                    target_sec.clamp(0.0, track.duration_sec)
                } else {
                    target_sec.max(0.0)
                };
                let secs = clamped.floor() as u64;
                let frac = clamped - secs as f64;
                let seek_res = track.format.seek(
                    SeekMode::Coarse,
                    SeekTo::Time {
                        time: Time::new(secs, frac),
                        track_id: Some(track.track_id),
                    },
                );
                if seek_res.is_ok() {
                    track.decoder.reset();
                    track.eof_sent = false;
                    *pending_ended = None;
                    let frame_pos = clamped * track.sample_rate as f64;
                    if let Ok(mut buf) = shared.buffer.lock() {
                        buf.clear(frame_pos);
                        track.generation = buf.generation;
                    }
                    shared.finished_gen.store(u64::MAX, Ordering::Release);
                    shared
                        .position_bits
                        .store(clamped.to_bits(), Ordering::Relaxed);
                }
            }
        }
        AudioCmd::SetVolume(vol) => {
            shared
                .volume_bits
                .store(vol.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
        AudioCmd::SetSpeed(speed) => {
            shared
                .speed_bits
                .store(speed.clamp(0.5, 2.0).to_bits(), Ordering::Relaxed);
        }
        AudioCmd::SetEq(settings) => {
            if let Ok(mut eq) = shared.eq.lock() {
                *eq = settings;
            }
            shared.eq_dirty.store(true, Ordering::Release);
        }
    }
}

/// Computes normalized RMS waveform peaks (`bins` values in `[0.08, 1.0]`).
pub fn compute_waveform(path: &Path, bins: usize) -> Option<Vec<f32>> {
    let file = File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)?;
    let track_id = track.id;
    let total_frames = track.codec_params.n_frames.unwrap_or(0);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .ok()?;

    let mut energies = vec![0.0f64; bins];
    let mut counts = vec![0u64; bins];
    let mut all_frames_energy: Vec<f32> = Vec::new();
    let mut frame_idx = 0u64;
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut packet_count = 0usize;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        packet_count += 1;
        // Skip packets evenly for very long tracks (> 10 min) to keep scan snappy
        let stride = if total_frames > 44_100 * 60 * 10 { 3 } else { 1 };
        if stride > 1 && packet_count % stride != 0 {
            continue;
        }
        let Ok(audio_buf) = decoder.decode(&packet) else {
            continue;
        };
        let spec = *audio_buf.spec();
        let channels = spec.channels.count().max(1);
        let frames = audio_buf.frames();
        if frames == 0 {
            continue;
        }
        let sb = sample_buf.get_or_insert_with(|| SampleBuffer::<f32>::new(frames as u64, spec));
        if sb.capacity() < frames * channels {
            *sb = SampleBuffer::<f32>::new(frames as u64, spec);
        }
        sb.copy_interleaved_ref(audio_buf);
        let samples = sb.samples();

        // Compute packet RMS
        let mut sum_sq = 0.0f64;
        let step = 4usize.max(channels);
        let mut n = 0u64;
        let mut idx = 0;
        while idx < samples.len() {
            let s = samples[idx] as f64;
            sum_sq += s * s;
            n += 1;
            idx += step;
        }
        let rms = if n > 0 {
            (sum_sq / n as f64).sqrt() as f32
        } else {
            0.0
        };

        if total_frames > 0 {
            let bin = (((frame_idx as f64) / (total_frames as f64)) * bins as f64)
                .floor()
                .clamp(0.0, (bins - 1) as f64) as usize;
            energies[bin] += rms as f64;
            counts[bin] += 1;
        } else {
            all_frames_energy.push(rms);
        }
        frame_idx = frame_idx.saturating_add(frames as u64 * stride as u64);
    }

    let mut out = if total_frames > 0 {
        (0..bins)
            .map(|i| {
                if counts[i] > 0 {
                    (energies[i] / counts[i] as f64) as f32
                } else {
                    0.0
                }
            })
            .collect::<Vec<_>>()
    } else if !all_frames_energy.is_empty() {
        let len = all_frames_energy.len();
        (0..bins)
            .map(|i| {
                let start = (i * len) / bins;
                let end = (((i + 1) * len) / bins).max(start + 1).min(len);
                let slice = &all_frames_energy[start..end];
                slice.iter().sum::<f32>() / slice.len().max(1) as f32
            })
            .collect::<Vec<_>>()
    } else {
        return None;
    };

    let peak = out.iter().copied().fold(0.0001f32, f32::max);
    for v in &mut out {
        *v = ((*v / peak).powf(0.85)).clamp(0.08, 1.0);
    }
    Some(out)
}
