use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SentenceSegment {
    pub index: usize,
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WordSegment {
    pub index: usize,
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AlignedPair {
    pub pair_index: usize,
    pub reference_index: usize,
    pub reference_start: f64,
    pub reference_end: f64,
    pub sync_start: f64,
    pub sync_end: f64,
    pub sync_duration: f64,
    /// Actual placement time in the output (>= reference_start when gaps were extended).
    pub output_start: f64,
    /// How many seconds this sentence was pushed later than the reference start.
    pub schedule_delay_secs: f64,
    pub gap_after_secs: f64,
    pub reference_text: String,
    pub sync_text: String,
    pub similarity: f64,
}

#[derive(Debug, Serialize)]
pub struct SyncReport {
    pub reference_file: String,
    pub sync_file: String,
    pub reference_duration_secs: f64,
    pub sync_duration_secs: f64,
    pub output_duration_secs: f64,
    pub reference_sentences: Vec<SentenceSegment>,
    pub sync_sentences: Vec<SentenceSegment>,
    pub aligned_pairs: Vec<AlignedPair>,
    pub warnings: Vec<String>,
}