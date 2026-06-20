use crate::segments::{AlignedPair, WordSegment};
use anyhow::Result;

#[derive(Debug, serde::Serialize)]
pub struct VerifyIssue {
    pub sentence: usize,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, serde::Serialize)]
pub struct VerifyReport {
    pub sentences_checked: usize,
    pub passed: bool,
    pub cut_boundary_ok: usize,
    pub cut_boundary_bad: usize,
    pub sync_overlaps: usize,
    pub sync_gaps: usize,
    pub low_similarity: usize,
    pub uncovered_sync_secs: f64,
    pub issues: Vec<VerifyIssue>,
}

fn near_word_edge(time: f64, words: &[WordSegment], tolerance: f64) -> bool {
    words.iter().any(|word| {
        (time - word.start).abs() <= tolerance || (time - word.end).abs() <= tolerance
    })
}

pub fn verify_alignment(
    pairs: &[AlignedPair],
    sync_words: &[WordSegment],
    sync_duration: f64,
    similarity_threshold: f64,
) -> Result<VerifyReport> {
    let mut issues = Vec::new();
    let mut cut_boundary_ok = 0usize;
    let mut cut_boundary_bad = 0usize;
    let mut sync_overlaps = 0usize;
    let mut sync_gaps = 0usize;
    let mut low_similarity = 0usize;

    for pair in pairs {
        if pair.similarity < similarity_threshold {
            low_similarity += 1;
            issues.push(VerifyIssue {
                sentence: pair.pair_index + 1,
                kind: "low_similarity".to_string(),
                detail: format!(
                    "similarity {:.2}; ref={:?}; sync={:?}",
                    pair.similarity, pair.reference_text, pair.sync_text
                ),
            });
        }

        let start_ok = near_word_edge(pair.sync_start, sync_words, 0.06);
        let end_ok = near_word_edge(pair.sync_end, sync_words, 0.06);
        if start_ok && end_ok {
            cut_boundary_ok += 1;
        } else {
            cut_boundary_bad += 1;
            issues.push(VerifyIssue {
                sentence: pair.pair_index + 1,
                kind: "cut_not_on_word_edge".to_string(),
                detail: format!(
                    "sync_start_ok={start_ok} sync_end_ok={end_ok}; cuts [{:.2}, {:.2}]",
                    pair.sync_start, pair.sync_end
                ),
            });
        }
    }

    for window in pairs.windows(2) {
        let delta = window[1].sync_start - window[0].sync_end;
        if delta < -0.02 {
            sync_overlaps += 1;
            issues.push(VerifyIssue {
                sentence: window[1].pair_index + 1,
                kind: "sync_overlap".to_string(),
                detail: format!("overlap {:.2}s with previous sentence", -delta),
            });
        } else if delta > 0.2 {
            sync_gaps += 1;
            issues.push(VerifyIssue {
                sentence: window[1].pair_index + 1,
                kind: "sync_gap".to_string(),
                detail: format!("gap {:.2}s may drop inter-sentence audio", delta),
            });
        }
    }

    let mut uncovered = 0.0f64;
    let mut pos = 0.0f64;
    for pair in pairs {
        if pair.sync_start > pos + 0.1 {
            uncovered += pair.sync_start - pos;
        }
        pos = pos.max(pair.sync_end);
    }
    if pos < sync_duration - 0.1 {
        uncovered += sync_duration - pos;
    }
    if uncovered > 1.0 {
        issues.push(VerifyIssue {
            sentence: 0,
            kind: "uncovered_sync_audio".to_string(),
            detail: format!("{uncovered:.2}s of sync audio not assigned to any sentence"),
        });
    }

    let mut output_overlaps = 0usize;
    for window in pairs.windows(2) {
        let prev_end = window[0].output_start + window[0].sync_duration;
        if window[1].output_start + 0.01 < prev_end {
            output_overlaps += 1;
            issues.push(VerifyIssue {
                sentence: window[1].pair_index + 1,
                kind: "output_overlap".to_string(),
                detail: format!(
                    "output placement overlaps previous sentence by {:.2}s",
                    prev_end - window[1].output_start
                ),
            });
        }
    }

    let passed = cut_boundary_bad == 0
        && sync_overlaps == 0
        && output_overlaps == 0
        && low_similarity == 0
        && uncovered <= 1.0;

    Ok(VerifyReport {
        sentences_checked: pairs.len(),
        passed,
        cut_boundary_ok,
        cut_boundary_bad,
        sync_overlaps,
        sync_gaps,
        low_similarity,
        uncovered_sync_secs: uncovered,
        issues,
    })
}