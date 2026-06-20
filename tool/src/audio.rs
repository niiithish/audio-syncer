use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy)]
pub struct AudioFormat {
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_secs: f64,
}

pub fn probe_format(path: &Path) -> Result<AudioFormat> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=sample_rate,channels,duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            path.to_str().unwrap(),
        ])
        .output()
        .context("failed to run ffprobe")?;

    if !output.status.success() {
        bail!(
            "ffprobe failed for {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let lines: Vec<&str> = std::str::from_utf8(&output.stdout)?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();

    if lines.len() < 3 {
        bail!("unexpected ffprobe output for {}", path.display());
    }

    Ok(AudioFormat {
        sample_rate: lines[0].parse().context("invalid sample rate")?,
        channels: lines[1].parse().context("invalid channels")?,
        duration_secs: lines[2].parse().context("invalid duration")?,
    })
}

pub fn decode_to_f32(path: &Path, format: AudioFormat) -> Result<Vec<f32>> {
    let output = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-i",
            path.to_str().unwrap(),
            "-f",
            "f32le",
            "-acodec",
            "pcm_f32le",
            "-ar",
            &format.sample_rate.to_string(),
            "-ac",
            &format.channels.to_string(),
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .context("failed to run ffmpeg decode")?;

    if !output.status.success() {
        bail!(
            "ffmpeg decode failed for {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let bytes = output.stdout;
    if bytes.len() % 4 != 0 {
        bail!("decoded audio length is not aligned to f32 samples");
    }

    let samples: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect();

    Ok(samples)
}

pub fn to_mono_16k_wav(input: &Path, output: &Path) -> Result<()> {
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-v",
            "error",
            "-i",
            input.to_str().unwrap(),
            "-ar",
            "16000",
            "-ac",
            "1",
            "-c:a",
            "pcm_s16le",
            output.to_str().unwrap(),
        ])
        .status()
        .context("failed to run ffmpeg resample")?;

    if !status.success() {
        bail!("ffmpeg resample failed for {}", input.display());
    }

    Ok(())
}

pub fn load_wav_f32(path: &Path) -> Result<(Vec<f32>, u32, u16)> {
    let reader = hound::WavReader::open(path)
        .with_context(|| format!("failed to open wav {}", path.display()))?;
    let spec = reader.spec();

    let audio: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.into_samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => reader
            .into_samples::<i16>()
            .map(|sample| sample.map(|value| value as f32 / 32768.0))
            .collect::<Result<_, _>>()?,
    };

    Ok((audio, spec.sample_rate, spec.channels))
}

pub fn write_wav_f32(path: &Path, samples: &[f32], format: AudioFormat) -> Result<()> {
    let spec = hound::WavSpec {
        channels: format.channels,
        sample_rate: format.sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };

    let mut writer = hound::WavWriter::create(path, spec)
        .with_context(|| format!("failed to create wav {}", path.display()))?;
    for sample in samples {
        writer.write_sample(*sample)?;
    }
    writer.finalize()?;
    Ok(())
}

pub fn encode_mp3(input_wav: &Path, output_mp3: &Path, bitrate_kbps: u32) -> Result<()> {
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-v",
            "error",
            "-i",
            input_wav.to_str().unwrap(),
            "-c:a",
            "libmp3lame",
            "-b:a",
            &format!("{bitrate_kbps}k"),
            output_mp3.to_str().unwrap(),
        ])
        .status()
        .context("failed to run ffmpeg encode")?;

    if !status.success() {
        bail!("ffmpeg encode failed for {}", output_mp3.display());
    }

    Ok(())
}

pub fn slice_samples(samples: &[f32], start_secs: f64, end_secs: f64, format: AudioFormat) -> Vec<f32> {
    let frame_size = format.channels as usize;
    let start = (start_secs * format.sample_rate as f64).round() as usize * frame_size;
    let end = (end_secs * format.sample_rate as f64).round() as usize * frame_size;
    let start = start.min(samples.len());
    let end = end.max(start).min(samples.len());
    samples[start..end].to_vec()
}

pub fn append_silence(samples: &mut Vec<f32>, duration_secs: f64, format: AudioFormat) {
    let count = (duration_secs * format.sample_rate as f64).round() as usize * format.channels as usize;
    samples.extend(std::iter::repeat_n(0.0f32, count));
}

pub fn append_segment(samples: &mut Vec<f32>, segment: &[f32]) {
    samples.extend_from_slice(segment);
}

pub fn target_sample_count(duration_secs: f64, format: AudioFormat) -> usize {
    (duration_secs * format.sample_rate as f64).round() as usize * format.channels as usize
}