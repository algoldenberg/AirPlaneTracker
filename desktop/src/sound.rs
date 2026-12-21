//! Звуки синтезируются на лету, без файлов: щелчки табло и 8-битные сигналы. Моно, 16 бит.

use crate::canvas::hash;

pub const RATE: u32 = 22_050;

/// Щелчок: когда (мс от начала) и тяжесть (0 - маленькая ячейка, 1 - большая, 3 - удар панели).
#[derive(Clone, Copy)]
pub struct Tick { pub at: u64, pub weight: f32 }

struct Mix(Vec<f32>);

fn noise(n: usize) -> f32 { (hash(n as u32) & 0xFFFF) as f32 / 32_768.0 - 1.0 }

impl Mix {
    fn new() -> Self { Mix(vec![]) }

    /// Подмешать len мс звука с момента at; f получает секунды от начала звука и номер отсчёта.
    fn add(&mut self, at: u64, len: f32, mut f: impl FnMut(f32, usize) -> f32) {
        let start = (at * RATE as u64 / 1000) as usize;
        let n = (len * RATE as f32 / 1000.0) as usize;
        if self.0.len() < start + n { self.0.resize(start + n, 0.0); }
        for i in 0..n { self.0[start + i] += f(i as f32 / RATE as f32, i); }
    }

    /// Нота приставки: меандр с заполнением duty.
    fn square(&mut self, at: u64, len: f32, hz: f32, to: f32, duty: f32, gain: f32) {
        let (mut phase, total) = (0.0f32, len / 1000.0);
        self.add(at, len, |s, _| {
            let k = s / total;
            phase = (phase + (hz + (to - hz) * k) / RATE as f32).fract();
            let env = (s * 700.0).min(1.0) * (1.0 - k).powf(0.8);
            // Четыре бита громкости, как на старых чипах
            (if phase < duty { 1.0 } else { -1.0 }) * (env * 15.0).round() / 15.0 * gain
        });
    }

    /// Мягкое ограничение вместо треска, когда щёлкает много ячеек сразу.
    fn done(self, volume: f32) -> Vec<i16> {
        self.0.into_iter().map(|v| (v.tanh() * volume * 30_000.0) as i16).collect()
    }
}

/// Частота для щелчков: им нужен чёткий верх.
pub const FLAP_RATE: u32 = 44_100;

/// Характер табло: шелест пролетающих пластинок и щелчки поверх него.
struct Clack {
    /// Щелчки не чаще, чем раз в столько мс, и их громкость.
    gap: f32,
    click: f32,
    /// Призвуки щелчка: частота, время затухания в мс, громкость.
    tones: [(f32, f32, f32); 3],
    /// Шелест: шорохов на каждый переворот, громкость, длина шороха в мс.
    rustle: (u32, f32, f32),
    /// Период трепета, мс.
    flutter: f32,
    /// Полоса шелеста: снизу и сверху, Гц.
    band: (f32, f32),
}

/// Почти один шелест, щелчки только угадываются.
const CLACK: Clack = Clack {
    gap: 40.0, click: 0.16, tones: [(2_600.0, 2.5, 0.5), (4_300.0, 1.5, 0.3), (1_200.0, 3.5, 0.3)],
    rustle: (3, 0.62, 7.0), flutter: 34.0, band: (500.0, 5_000.0),
};

/// Перекидное табло: пластинки шелестят, пока летят, и щёлкают, когда ложатся.
pub fn flaps(ticks: &[Tick], volume: f32) -> Vec<i16> {
    let c = &CLACK;
    let mut t = ticks.to_vec();
    t.sort_by_key(|t| t.at);
    let per_ms = FLAP_RATE as f32 / 1000.0;
    let end = t.last().map_or(0, |t| t.at) as f32 + 260.0;
    let mut out = vec![0.0f32; (end * per_ms) as usize];
    let rnd = |seed: u32, k: u32| (hash(seed.wrapping_mul(31) + k) & 0xFFFF) as f32 / 65_535.0;

    // Шелест: много мягких шорохов, рассыпанных по времени полёта. Чем больше ячеек крутится, тем он гуще
    let mut air = vec![0.0f32; out.len()];
    for (n, t) in t.iter().enumerate() {
        let small = t.weight < 1.0;
        for g in 0..if small { 1 } else { c.rustle.0 } {
            let seed = n as u32 * 16 + g + 7_001;
            let at = (t.at as f32 - rnd(seed, 0) * 62.0).max(0.0);
            let (attack, decay) = (1.0 + 2.0 * rnd(seed, 1), c.rustle.2 * (0.6 + 0.8 * rnd(seed, 2)));
            // Большинство шорохов еле слышны, отдельные выделяются: так слышна фактура, а не ровный шум
            let gain = (0.12 + rnd(seed, 3).powi(4) * 1.6) * if small { 0.9 } else { 1.0 };
            let (start, len) = ((at * per_ms) as usize, (decay * 5.0 * per_ms) as usize);
            for i in 0..len.min(air.len().saturating_sub(start)) {
                let ms = i as f32 / per_ms;
                air[start + i] += noise(seed as usize * 613 + i) * (ms / attack).min(1.0) * (-ms / decay).exp() * gain;
            }
        }
    }
    // Трепет: пластинки идут волнами, «фррр», а не «шшш»
    let (mut wave, mut next, mut since) = (0u32, 0.0f32, 0.0f32);
    for (i, v) in air.iter_mut().enumerate() {
        let ms = i as f32 / per_ms;
        if ms >= next {
            since = ms;
            next = ms + c.flutter * (0.75 + 0.5 * rnd(wave, 90));
            wave += 1;
        }
        let x = ms - since;
        *v *= 0.16 + (0.7 + 0.3 * rnd(wave, 91)) * (x / 3.0).min(1.0) * (-x / (c.flutter * 0.42)).exp();
    }
    // Несколько раз через полосу: убирает и гул, и резкое шипение
    let pole = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / FLAP_RATE as f32).exp();
    let (kl, kh) = (pole(c.band.0), pole(c.band.1));
    for pass in 0..4 {
        let (mut lo, mut hi) = (0.0f32, 0.0f32);
        for v in &mut air {
            hi += kh * (*v - hi);
            lo += kl * (hi - lo);
            *v = if pass == 0 { hi - lo } else { hi };
        }
    }
    let peak = air.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    for (o, v) in out.iter_mut().zip(&air) { *o += v / peak * c.rustle.1; }

    let mut last = -1e9f32;
    for (n, t) in t.iter().enumerate() {
        let seed = n as u32 + 1;
        let panel = t.weight >= 3.0;
        let at = t.at as f32 + rnd(seed, 0) * 6.0;
        if at - last < c.gap && !panel { continue; }
        if !panel { last = at; }
        let (pitch, long, gain) = if panel { (0.42, 2.6, 0.7) } else if t.weight >= 1.0 { (1.0, 1.0, c.click) } else { (1.2, 0.8, c.click * 0.7) };
        let (pitch, gain) = (pitch * (0.88 + 0.24 * rnd(seed, 1)), gain * (0.55 + 0.45 * rnd(seed, 2)));
        let start = (at * per_ms) as usize;
        for i in 0..((45.0 * long * per_ms) as usize).min(out.len().saturating_sub(start)) {
            let ms = i as f32 / per_ms;
            let mut v = noise(seed as usize * 911 + i) * (-ms / (0.7 * long)).exp() * 0.6;
            for (hz, decay, amp) in c.tones {
                v += (std::f32::consts::TAU * hz * pitch * ms / 1000.0).sin() * (-ms / (decay * long)).exp() * amp;
            }
            out[start + i] += v * gain * (ms / 0.3).min(1.0);
        }
    }
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(0.7);
    out.into_iter().map(|v| (v / peak * volume * 30_000.0) as i16).collect()
}

/// Пиксельный самолёт: взлётающее арпеджио, перестук букв, точка в конце.
pub fn pixel_flight(letters: usize, volume: f32) -> Vec<i16> {
    let mut m = Mix::new();
    typing(&mut m, 150, letters, 38);
    for (i, hz) in [440.0, 554.4, 659.3, 880.0, 1108.7].into_iter().enumerate() {
        m.square(150 + i as u64 * 85, 110.0, hz, hz, 0.25, 0.20);
    }
    m.square(150, 700.0, 110.0, 220.0, 0.5, 0.07); // мотор
    m.square(880, 90.0, 987.8, 987.8, 0.25, 0.18);
    m.square(970, 260.0, 1318.5, 1318.5, 0.25, 0.18);
    m.done(volume)
}

/// Пиксельное ожидание: сигнал радара с эхом.
pub fn pixel_radar(volume: f32) -> Vec<i16> {
    let mut m = Mix::new();
    for (i, g) in [0.34f32, 0.12, 0.05].into_iter().enumerate() {
        m.add(200 + i as u64 * 330, 420.0, |s, _| {
            let v = (std::f32::consts::TAU * 1_174.7 * s).sin() * (-s * 9.0).exp() * (s * 400.0).min(1.0) * g;
            (v * 24.0).round() / 24.0 // грубая ступенька вместо чистого синуса
        });
    }
    m.done(volume)
}

pub fn pixel_open(volume: f32) -> Vec<i16> {
    let mut m = Mix::new();
    for (i, hz) in [329.6, 440.0, 587.3, 784.0].into_iter().enumerate() { m.square(i as u64 * 55, 70.0, hz, hz * 1.03, 0.125, 0.20); }
    typing(&mut m, 180, 22, 42);
    m.done(volume)
}

pub fn pixel_close(volume: f32) -> Vec<i16> {
    let mut m = Mix::new();
    for (i, hz) in [784.0, 587.3, 440.0, 329.6].into_iter().enumerate() { m.square(i as u64 * 55, 70.0, hz, hz * 0.97, 0.125, 0.20); }
    m.done(volume)
}

fn typing(m: &mut Mix, at: u64, n: usize, step: u64) {
    for i in 0..n as u64 {
        let hz = 1_500.0 + (hash(i as u32) % 5) as f32 * 170.0;
        m.square(at + i * step, 14.0, hz, hz, 0.5, 0.055);
    }
}

pub fn wav(pcm: &[i16], rate: u32) -> Vec<u8> {
    let n = pcm.len() as u32 * 2;
    let mut v = Vec::with_capacity(44 + n as usize);
    v.extend(b"RIFF");
    v.extend((36 + n).to_le_bytes());
    v.extend(b"WAVEfmt ");
    for x in [16u32, 1 | 1 << 16, rate, rate * 2, 2 | 16 << 16] { v.extend(x.to_le_bytes()); }
    v.extend(b"data");
    v.extend(n.to_le_bytes());
    for s in pcm { v.extend(s.to_le_bytes()); }
    v
}
