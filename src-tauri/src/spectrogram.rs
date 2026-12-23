//! Pictures of the sound for the timeline, computed for the part being looked at.

use crate::peaks;
use anyhow::Result;
use rustfft::{num_complex::Complex, FftPlanner};
use std::{fs::File, io::{Read, Seek, SeekFrom}, path::Path};

const RATE: f64 = 16_000.0;
const WINDOW: usize = 512;
/// Rows of a spectrogram, 0 to 8000 Hz.
pub const ROWS: usize = 128;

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

/// `columns` columns of ROWS loudness bytes each, low sounds first. Column `i` is the sound
/// around `(first + i + 0.5) / per_second` seconds.
pub fn columns(wav: &Path, first: u32, columns: u32, per_second: f64) -> Result<Vec<u8>> {
    let mut samples = Samples::open(wav)?;
    let fft = FftPlanner::<f32>::new().plan_fft_forward(WINDOW);
    let hann: Vec<f32> = (0..WINDOW).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos()).collect();
    let step = RATE / per_second;
    // A column that stands for a long stretch looks at a few places in it.
    let looks = ((step / WINDOW as f64).ceil() as usize).clamp(1, 4);
    let mut out = Vec::with_capacity(columns as usize * ROWS);
    for c in 0..columns.min(4096) {
        let mut power = [0f32; ROWS];
        for look in 0..looks {
            let middle = (first as f64 + c as f64 + (look as f64 + 0.5) / looks as f64) * step;
            let part = samples.read(middle as i64 - WINDOW as i64 / 2, WINDOW)?;
            let mut buffer: Vec<Complex<f32>> = part.iter().zip(&hann).map(|(&s, w)| Complex::new(s as f32 / 32768.0 * w, 0.0)).collect();
            fft.process(&mut buffer);
            for (row, bins) in power.iter_mut().zip(buffer[..WINDOW / 2].chunks_exact(WINDOW / 2 / ROWS)) {
                *row += bins.iter().map(|b| b.norm_sqr()).fold(0.0, f32::max) / looks as f32;
            }
        }
        // A full-scale tone reaches (WINDOW / 4) squared. Show 75 dB below that, minus the unused top.
        out.extend(power.iter().map(|&p| {
            let db = 10.0 * (p / (WINDOW as f32 / 4.0).powi(2) + 1e-12).log10();
            ((db + 85.0) / 70.0 * 255.0).clamp(0.0, 255.0) as u8
        }));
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
            assert!((31..=33).contains(&loudest), "{loudest}");
        }
        assert_eq!(samples(&path, 31_999, 3).unwrap().len(), 6);
        assert_eq!(columns(&path, 1000, 1, 1.0).unwrap(), vec![0; ROWS]);
    }
}
