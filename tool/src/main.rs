mod align;
mod audio;
mod schedule;
mod segments;
mod transcribe;
mod verify;

use align::align_by_words;
use schedule::schedule_output_timeline;
use anyhow::{Context, Result, bail};
use audio::{
    append_segment, append_silence, decode_to_f32, encode_mp3, probe_format, slice_samples,
    target_sample_count, to_mono_16k_wav, write_wav_f32, AudioFormat,
};
use clap::Parser;
use segments::SyncReport;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use transcribe::TranscriberSession;

#[derive(Parser, Debug)]
#[command(
    name = "audio-syncer",
    about = "Align a faster sync recording to a reference timeline by padding sentence gaps"
)]
struct Args {
    /// Reference audio (timing master)
    #[arg(short, long)]
    reference: PathBuf,

    /// Sync audio to realign (speech pace is preserved)
    #[arg(short, long)]
    input: PathBuf,

    /// Output aligned audio path
    #[arg(short, long)]
    output: PathBuf,

    /// JSON report with sentence cuts, gaps, and alignment details
    #[arg(long)]
    report: Option<PathBuf>,

    /// Parakeet TDT model directory (defaults to voxtype int8 model)
    #[arg(long)]
    model: Option<PathBuf>,

    /// MP3 output bitrate in kbps
    #[arg(long, default_value_t = 128)]
    bitrate: u32,

    /// Only write the JSON report, do not render audio
    #[arg(long)]
    dry_run: bool,
}

fn default_model_dir() -> Result<PathBuf> {
    let home = std::env::var("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join(".local/share/voxtype/models/parakeet-tdt-0.6b-v3-int8"))
}

fn rebuild_sync_audio(
    sync_samples: &[f32],
    sync_format: AudioFormat,
    aligned: &[segments::AlignedPair],
    output_format: AudioFormat,
    scheduled_duration: f64,
) -> Vec<f32> {
    let mut output = Vec::new();

    for pair in aligned {
        let target_start = pair.output_start;
        let current_secs = output.len() as f64
            / (output_format.sample_rate as f64 * output_format.channels as f64);

        if target_start > current_secs {
            append_silence(&mut output, target_start - current_secs, output_format);
        }

        let segment = slice_samples(sync_samples, pair.sync_start, pair.sync_end, sync_format);
        append_segment(&mut output, &segment);
    }

    let target_len = target_sample_count(scheduled_duration, output_format);
    if output.len() < target_len {
        let missing = (target_len - output.len()) as f64
            / (output_format.sample_rate as f64 * output_format.channels as f64);
        append_silence(&mut output, missing, output_format);
    }

    output
}

fn print_summary(report: &SyncReport) {
    println!("Reference duration: {:.2}s", report.reference_duration_secs);
    println!("Sync duration:      {:.2}s", report.sync_duration_secs);
    println!("Output duration:    {:.2}s", report.output_duration_secs);
    println!(
        "Reference sentences: {} | Sync sentences: {} | Aligned pairs: {}",
        report.reference_sentences.len(),
        report.sync_sentences.len(),
        report.aligned_pairs.len()
    );

    let delayed = report
        .aligned_pairs
        .iter()
        .filter(|pair| pair.schedule_delay_secs > 0.01)
        .count();
    if delayed > 0 {
        println!("Extended gaps for {delayed} sentences to avoid overlap");
    }

    println!("\nFirst aligned pairs:");
    for pair in report.aligned_pairs.iter().take(5) {
        let delay = if pair.schedule_delay_secs > 0.01 {
            format!(" +{:.2}s", pair.schedule_delay_secs)
        } else {
            String::new()
        };
        println!(
            "  [{:>6.2}s -> {:>6.2}s{delay}] gap_after={:.2}s sim={:.2} | {}",
            pair.sync_start,
            pair.output_start,
            pair.gap_after_secs,
            pair.similarity,
            truncate(&pair.reference_text, 72)
        );
    }

    if !report.warnings.is_empty() {
        println!("\nWarnings ({}):", report.warnings.len());
        for warning in report.warnings.iter().take(8) {
            println!("  - {warning}");
        }
        if report.warnings.len() > 8 {
            println!("  - ... {} more", report.warnings.len() - 8);
        }
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}...", text.chars().take(max).collect::<String>())
    }
}

fn run(args: Args) -> Result<()> {
    let started = Instant::now();
    let model_dir = match args.model {
        Some(path) => path,
        None => default_model_dir()?,
    };
    if !model_dir.is_dir() {
        bail!(
            "parakeet model directory not found: {} (pass --model)",
            model_dir.display()
        );
    }

    let reference_format = probe_format(&args.reference)?;
    let sync_format = probe_format(&args.input)?;

    let temp_dir = std::env::temp_dir().join(format!(
        "audio-syncer-{}",
        std::process::id()
    ));
    fs::create_dir_all(&temp_dir).context("failed to create temp directory")?;

    let ref_wav = temp_dir.join("reference_16k.wav");
    let sync_wav = temp_dir.join("sync_16k.wav");

    println!("Preparing 16 kHz mono audio for transcription...");
    to_mono_16k_wav(&args.reference, &ref_wav)?;
    to_mono_16k_wav(&args.input, &sync_wav)?;

    println!("Loading Parakeet model...");
    let mut transcriber = TranscriberSession::new(&model_dir)?;

    println!("Transcribing reference with Parakeet...");
    let (reference_sentences, reference_words) = transcriber.transcribe_file(&ref_wav)?;
    println!(
        "  {} sentences | {} words",
        reference_sentences.len(),
        reference_words.len()
    );

    println!("Transcribing sync input with Parakeet...");
    let (sync_sentences, sync_words) = transcriber.transcribe_file(&sync_wav)?;
    println!(
        "  {} sentences | {} words",
        sync_sentences.len(),
        sync_words.len()
    );

    let (aligned_pairs, align_warnings) = align_by_words(
        &reference_sentences,
        &sync_sentences,
        &reference_words,
        &sync_words,
    );

    if aligned_pairs.is_empty() {
        bail!("no aligned sentence pairs found");
    }

    let mut report = SyncReport {
        reference_file: args.reference.display().to_string(),
        sync_file: args.input.display().to_string(),
        reference_duration_secs: reference_format.duration_secs,
        sync_duration_secs: sync_format.duration_secs,
        output_duration_secs: reference_format.duration_secs,
        reference_sentences,
        sync_sentences,
        aligned_pairs,
        warnings: align_warnings,
    };

    let speech_end = schedule_output_timeline(&mut report.aligned_pairs);
    report.output_duration_secs = speech_end.max(reference_format.duration_secs);
    let delayed_count = report
        .aligned_pairs
        .iter()
        .filter(|pair| pair.schedule_delay_secs > 0.01)
        .count();
    if delayed_count > 0 {
        report.warnings.push(format!(
            "extended gaps for {delayed_count} sentences; output duration {:.2}s (reference {:.2}s)",
            report.output_duration_secs, reference_format.duration_secs
        ));
    }

    let verification = verify::verify_alignment(
        &report.aligned_pairs,
        &sync_words,
        sync_format.duration_secs,
        0.65,
    )?;
    println!(
        "Verification: {} word-edge cuts, {} output overlaps after scheduling",
        verification.cut_boundary_ok,
        verification
            .issues
            .iter()
            .filter(|issue| issue.kind == "output_overlap")
            .count()
    );
    if !verification.passed {
        for issue in verification.issues.iter().take(6) {
            eprintln!(
                "  verify [{}] sentence {}: {}",
                issue.kind, issue.sentence, issue.detail
            );
        }
        if verification.issues.len() > 6 {
            eprintln!("  verify: ... {} more issues", verification.issues.len() - 6);
        }
    }

    if args.dry_run {
        if let Some(path) = &args.report {
            write_report(path, &report)?;
            println!("Wrote report to {}", path.display());
        }
        print_summary(&report);
        println!("\nDry run complete in {:.1}s", started.elapsed().as_secs_f64());
        cleanup_temp(&temp_dir);
        return Ok(());
    }

    println!("Rebuilding sync audio with sentence gap padding...");
    let sync_samples = decode_to_f32(&args.input, reference_format)?;
    let mut rebuilt = rebuild_sync_audio(
        &sync_samples,
        reference_format,
        &report.aligned_pairs,
        reference_format,
        report.output_duration_secs,
    );

    if let Some(parent) = args.output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).with_context(|| {
                format!("failed to create output directory {}", parent.display())
            })?;
        }
    }

    let temp_wav = temp_dir.join("aligned.wav");
    write_wav_f32(&temp_wav, &rebuilt, reference_format)?;
    encode_mp3(&temp_wav, &args.output, args.bitrate)?;

    rebuilt.clear();
    cleanup_temp(&temp_dir);

    if let Some(path) = &args.report {
        write_report(path, &report)?;
        println!("Wrote report to {}", path.display());
    }

    let output_format = probe_format(&args.output)?;
    println!("Wrote aligned audio to {}", args.output.display());
    print_summary(&report);
    println!(
        "\nVerified output duration: {:.2}s (reference {:.2}s, scheduled {:.2}s)",
        output_format.duration_secs,
        reference_format.duration_secs,
        report.output_duration_secs
    );
    println!("Done in {:.1}s", started.elapsed().as_secs_f64());
    Ok(())
}

fn write_report(path: &Path, report: &SyncReport) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let json = serde_json::to_string_pretty(report)?;
    fs::write(path, json).with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

fn cleanup_temp(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

fn main() {
    if let Err(error) = run(Args::parse()) {
        eprintln!("error: {error:#}");
        std::process::exit(1);
    }
}