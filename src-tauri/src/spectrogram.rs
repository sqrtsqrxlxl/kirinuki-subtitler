//! Pictures of the sound for the timeline, computed for the part being looked at.

use crate::peaks;
use anyhow::Result;
use rustfft::{num_complex::Complex, FftPlanner};
use std::{collections::HashMap, fs::File, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::Mutex, time::SystemTime};

const RATE: f64 = 16_000.0;
/// 40 ms: long enough to tell the overtones of a voice apart, short enough to see where words begin.
const WINDOW: usize = 640;
/// The window is padded with silence to this length, which gives smooth rows down where voices are.
const FFT: usize = 2048;
/// Rows of a spectrogram, 0 to 8000 Hz. Keep in step with ROWS in src/lib/sound.ts.
pub const ROWS: usize = 256;

/// Random access to the samples of our own 16 kHz mono WAV.
struct Samples {
    file: File,
    start: u64,
}

impl Samples {
    fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        peaks::skip_to_samples(&mut file)?;
        let start = file.stream_position()?;
        Ok(Samples { file, start })
    }

    /// `count` samples from `first`; silence before the beginning and after the end.
    fn read(&mut self, first: i64, count: usize) -> Result<Vec<i16>> {
        let skip = (-first).clamp(0, count as i64) as usize;
        self.file.seek(SeekFrom::Start(self.start + first.max(0) as u64 * 2))?;
        let mut bytes = Vec::new();
        (&mut self.file).take((count - skip) as u64 * 2).read_to_end(&mut bytes)?;
        let mut out = vec![0; skip];
        out.extend(bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])));
        out.resize(count, 0);
        Ok(out)
    }
}

/// Raw little-endian samples, for drawing the waveform when zoomed in far.
pub fn samples(wav: &Path, first: u32, count: u32) -> Result<Vec<u8>> {
    let got = Samples::open(wav)?.read(first as i64, count.min(1 << 20) as usize)?;
    Ok(got.into_iter().flat_map(i16::to_le_bytes).collect())
}

/// Row edges in Hz, spaced like the ear hears pitch, so that voices get most of the height.
fn edge(row: usize) -> f64 {
    let top = (1.0 + RATE / 2.0 / 700.0).ln();
    700.0 * ((top * row as f64 / ROWS as f64).exp() - 1.0)
}

/// Turns sound into columns of decibels, low sounds first.
struct Analyser {
    samples: Samples,
    fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    hann: Vec<f32>,
    /// For each row: its first bin and the one after its last, both possibly between two bins, and
    /// how much it is raised. Speech gets weaker with pitch, and its consonants should show too.
    rows: Vec<(f32, f32, f32)>,
}

impl Analyser {
    fn open(wav: &Path) -> Result<Self> {
        let bin = |hz: f64| (hz * FFT as f64 / RATE) as f32;
        let rows = (0..ROWS).map(|r| {
            let middle = (edge(r) + edge(r + 1)) / 2.0;
            (bin(edge(r)), bin(edge(r + 1)), 3.0 * (middle.max(300.0) / 300.0).log2() as f32)
        });
        Ok(Analyser {
            samples: Samples::open(wav)?,
            fft: FftPlanner::<f32>::new().plan_fft_forward(FFT),
            hann: (0..WINDOW).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos()).collect(),
            rows: rows.collect(),
        })
    }

    /// The average of a few places in the sound, given by their middle samples. A full-scale tone reaches 0 dB.
    fn column(&mut self, middles: impl ExactSizeIterator<Item = i64>) -> Result<[f32; ROWS]> {
        let looks = middles.len() as f32;
        let mut power = [0f32; FFT / 2 + 1];
        for middle in middles {
            let part = self.samples.read(middle - WINDOW as i64 / 2, WINDOW)?;
            let mut buffer: Vec<Complex<f32>> = part.iter().zip(&self.hann).map(|(&s, w)| Complex::new(s as f32 / 32768.0 * w, 0.0)).collect();
            buffer.resize(FFT, Complex::default());
            self.fft.process(&mut buffer);
            for (sum, bin) in power.iter_mut().zip(&buffer) {
                *sum += bin.norm_sqr() / looks;
            }
        }
        let mut out = [0f32; ROWS];
        for (value, &(from, to, raise)) in out.iter_mut().zip(&self.rows) {
            let p = if to - from < 1.5 {
                let (at, share) = (((from + to) / 2.0) as usize, ((from + to) / 2.0).fract());
                power[at] * (1.0 - share) + power[(at + 1).min(FFT / 2)] * share
            } else {
                power[from as usize..=(to.ceil() as usize - 1).min(FFT / 2)].iter().copied().fold(0.0, f32::max)
            };
            *value = 10.0 * (p / (WINDOW as f32 / 4.0).powi(2) + 1e-12).log10() + raise;
        }
        Ok(out)
    }

    /// The decibels to show as silent and as loudest, from samples all over the recording: quiet
    /// recordings show as clearly as loud ones, and steady background noise stays dark.
    fn range(&mut self) -> Result<(f32, f32)> {
        const PLACES: u64 = 300;
        let length = (self.samples.file.metadata()?.len() - self.samples.start) / 2;
        let mut all = Vec::new();
        for i in 0..PLACES {
            let column = self.column(std::iter::once(((2 * i + 1) * length / (2 * PLACES)) as i64))?;
            // Digital silence says nothing about the noise in the rest.
            all.extend(column.iter().step_by(4).filter(|&&db| db > -95.0));
        }
        if all.is_empty() {
            return Ok((-80.0, -20.0));
        }
        all.sort_by(f32::total_cmp);
        let at = |share: f32| all[((all.len() - 1) as f32 * share) as usize];
        let loudest = at(0.995);
        Ok((at(0.3).clamp(loudest - 65.0, loudest - 40.0), loudest))
    }
}

/// `columns` columns of ROWS loudness bytes each, low sounds first. Column `i` is the sound
/// around `(first + i + 0.5) / per_second` seconds.
pub fn columns(wav: &Path, first: u32, columns: u32, per_second: f64) -> Result<Vec<u8>> {
    let mut analyser = Analyser::open(wav)?;
    // The same for every part of a recording, so it is worked out once.
    static KNOWN: Mutex<Option<HashMap<(PathBuf, SystemTime), (f32, f32)>>> = Mutex::new(None);
    let key = (wav.to_path_buf(), analyser.samples.file.metadata()?.modified()?);
    let known = KNOWN.lock().unwrap().as_ref().and_then(|k| k.get(&key).copied());
    let (silent, loudest) = match known {
        Some(range) => range,
        None => {
            let range = analyser.range()?;
            KNOWN.lock().unwrap().get_or_insert_default().insert(key, range);
            range
        }
    };
    let step = RATE / per_second;
    // A column that stands for a long stretch looks at a few places in it.
    let looks = ((step / WINDOW as f64).ceil() as usize).clamp(1, 4);
    let mut out = Vec::with_capacity(columns as usize * ROWS);
    for c in 0..columns.min(4096) {
        let column = analyser.column((0..looks).map(|look| ((first as f64 + c as f64 + (look as f64 + 0.5) / looks as f64) * step) as i64))?;
        out.extend(column.iter().map(|db| ((db - silent) / (loudest - silent) * 255.0).clamp(0.0, 255.0) as u8));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_shows_up_at_its_pitch_and_time() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.wav");
        // One second of silence, then one second of 2000 Hz.
        let sound = (0..32_000).map(|i| if i < 16_000 { 0.0 } else { (i as f64 / RATE * 2000.0 * std::f64::consts::TAU).sin() * 16_000.0 });
        let mut wav = b"RIFF\0\0\0\0WAVEdata\0\0\0\0".to_vec();
        wav.extend(sound.flat_map(|s| (s as i16).to_le_bytes()));
        std::fs::write(&path, wav).unwrap();
        for per_second in [2.0, 100.0] {
            let got = columns(&path, 0, 2 * per_second as u32, per_second).unwrap();
            let column = |t: f64| &got[(t * per_second) as usize * ROWS..][..ROWS];
            assert!(column(0.25).iter().all(|&v| v == 0));
            let loudest = (0..ROWS).max_by_key(|&r| column(1.5)[r]).unwrap();
            assert!(edge(loudest - 1) < 2000.0 && edge(loudest + 2) > 2000.0, "{loudest}");
        }
        // The same sound, much quieter, looks the same.
        let mut bytes = std::fs::read(&path).unwrap();
        let start = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
        for b in bytes[start..].chunks_exact_mut(2) {
            let quiet = i16::from_le_bytes([b[0], b[1]]) / 20;
            b.copy_from_slice(&quiet.to_le_bytes());
        }
        let quiet = tmp.path().join("b.wav");
        std::fs::write(&quiet, bytes).unwrap();
        let brightest = |p| columns(p, 0, 200, 100.0).unwrap().into_iter().max();
        assert_eq!(brightest(&quiet), brightest(&path));
        assert_eq!(samples(&path, 31_999, 3).unwrap().len(), 6);
        assert_eq!(columns(&path, 1000, 1, 1.0).unwrap(), vec![0; ROWS]);
    }
}
