use crate::segments::{SentenceSegment, WordSegment};
use anyhow::{Context, Result};
use parakeet_rs::{ParakeetTDT, TimestampMode, Transcriber};
use std::path::Path;

pub struct TranscriberSession {
    model: ParakeetTDT,
}

impl TranscriberSession {
    pub fn new(model_dir: &Path) -> Result<Self> {
        let model = ParakeetTDT::from_pretrained(model_dir, None)
            .with_context(|| format!("failed to load parakeet model from {}", model_dir.display()))?;
        Ok(Self { model })
    }

    pub fn transcribe_file(
        &mut self,
        wav_16k_mono: &Path,
    ) -> Result<(Vec<SentenceSegment>, Vec<WordSegment>)> {
        let (audio, sample_rate, channels) = super::audio::load_wav_f32(wav_16k_mono)
            .with_context(|| format!("failed to load {}", wav_16k_mono.display()))?;

        let sentence_result = self
            .model
            .transcribe_samples(
                audio.clone(),
                sample_rate,
                channels,
                Some(TimestampMode::Sentences),
            )
            .context("parakeet sentence transcription failed")?;

        let word_result = self
            .model
            .transcribe_samples(audio, sample_rate, channels, Some(TimestampMode::Words))
            .context("parakeet word transcription failed")?;

        let sentences = sentence_result
            .tokens
            .into_iter()
            .enumerate()
            .filter_map(|(index, token)| {
                let text = token.text.trim().to_string();
                if text.is_empty() {
                    return None;
                }
                Some(SentenceSegment {
                    index,
                    start: token.start as f64,
                    end: token.end as f64,
                    text,
                })
            })
            .collect();

        let words = word_result
            .tokens
            .into_iter()
            .enumerate()
            .filter_map(|(index, token)| {
                let text = token.text.trim().to_string();
                if text.is_empty() {
                    return None;
                }
                Some(WordSegment {
                    index,
                    start: token.start as f64,
                    end: token.end as f64,
                    text,
                })
            })
            .collect();

        Ok((sentences, words))
    }
}