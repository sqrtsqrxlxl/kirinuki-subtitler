//! The waveform: one loudness byte per 5 ms of sound.

use anyhow::{bail, Result};
use std::{fs::File, io::{BufReader, Read, Seek, SeekFrom}, path::Path};

pub const PER_SECOND: usize = 200;
const SAMPLES: usize = 16_000 / PER_SECOND;

/// Position the reader at the start of the sample data.
pub fn skip_to_samples(r: &mut (impl Read + Seek)) -> Result<()> {
    let mut head = [0u8; 12];
    r.read_exact(&mut head)?;
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        bail!("not a WAV file");
    }
    loop {
        let mut chunk = [0u8; 8];
        r.read_exact(&mut chunk)?;
        if &chunk[..4] == b"data" {
            return Ok(());
        }
        let size = u32::from_le_bytes(chunk[4..].try_into().unwrap()) as i64;
        r.seek(SeekFrom::Current(size + (size & 1)))?;
    }
}

pub fn from_wav(path: &Path) -> Result<Vec<u8>> {
    let mut r = BufReader::with_capacity(1 << 20, File::open(path)?);
    skip_to_samples(&mut r)?;
    let mut out = Vec::new();
    let mut bucket = [0u8; SAMPLES * 2];
    loop {
        let mut filled = 0;
        while filled < bucket.len() {
            match r.read(&mut bucket[filled..])? {
                0 => break,
                n => filled += n,
            }
        }
        if filled < 2 {
            return Ok(out);
        }
        let peak = bucket[..filled]
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs())
            .max()
            .unwrap_or(0);
        out.push((peak >> 7).min(255) as u8);
    }
}
