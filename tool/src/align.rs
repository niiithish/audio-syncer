use crate::segments::{AlignedPair, SentenceSegment, WordSegment};
use strsim::normalized_levenshtein;

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

fn word_similarity(a: &str, b: &str) -> f64 {
    let left = normalize(a);
    let right = normalize(b);
    if left.is_empty() && right.is_empty() {
        1.0
    } else if left.is_empty() || right.is_empty() {
        0.0
    } else if left == right {
        1.0
    } else {
        normalized_levenshtein(&left, &right)
    }
}

fn sentence_similarity(a: &str, b: &str) -> f64 {
    let left = normalize(a);
    let right = normalize(b);
    if left.is_empty() && right.is_empty() {
        1.0
    } else if left.is_empty() || right.is_empty() {
        0.0
    } else {
        normalized_levenshtein(&left, &right)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Diag,
    Up,
    Left,
}

fn align_word_indices(reference: &[WordSegment], sync: &[WordSegment]) -> Vec<(usize, usize)> {
    let n = reference.len();
    let m = sync.len();
    if n == 0 || m == 0 {
        return Vec::new();
    }

    let gap_penalty = -0.2;
    let mut score = vec![vec![0.0f64; m + 1]; n + 1];
    let mut trace = vec![vec![Direction::Diag; m + 1]; n + 1];

    for i in 1..=n {
        score[i][0] = score[i - 1][0] + gap_penalty;
        trace[i][0] = Direction::Up;
    }
    for j in 1..=m {
        score[0][j] = score[0][j - 1] + gap_penalty;
        trace[0][j] = Direction::Left;
    }

    for i in 1..=n {
        for j in 1..=m {
            let sim = word_similarity(&reference[i - 1].text, &sync[j - 1].text);
            let match_score = score[i - 1][j - 1] + sim;
            let delete_score = score[i - 1][j] + gap_penalty;
            let insert_score = score[i][j - 1] + gap_penalty;

            if match_score >= delete_score && match_score >= insert_score {
                score[i][j] = match_score;
                trace[i][j] = Direction::Diag;
            } else if delete_score >= insert_score {
                score[i][j] = delete_score;
                trace[i][j] = Direction::Up;
            } else {
                score[i][j] = insert_score;
                trace[i][j] = Direction::Left;
            }
        }
    }

    let mut pairs = Vec::new();
    let mut i = n;
    let mut j = m;
    while i > 0 || j > 0 {
        match trace[i][j] {
            Direction::Diag if i > 0 && j > 0 => {
                if word_similarity(&reference[i - 1].text, &sync[j - 1].text) >= 0.5 {
                    pairs.push((i - 1, j - 1));
                }
                i -= 1;
                j -= 1;
            }
            Direction::Up if i > 0 => i -= 1,
            Direction::Left if j > 0 => j -= 1,
            _ => break,
        }
    }
    pairs.reverse();
    pairs
}

fn words_for_sentence(
    sentence_index: usize,
    sentences: &[SentenceSegment],
    reference_words: &[WordSegment],
) -> Vec<usize> {
    let sentence = &sentences[sentence_index];
    let upper_bound = sentences
        .get(sentence_index + 1)
        .map(|next| next.start)
        .unwrap_or(sentence.end + 0.001);

    reference_words
        .iter()
        .enumerate()
        .filter_map(|(idx, word)| {
            if word.start + 0.01 >= sentence.start && word.start + 0.01 < upper_bound {
                Some(idx)
            } else {
                None
            }
        })
        .collect()
}

pub fn align_by_words(
    reference_sentences: &[SentenceSegment],
    sync_sentences: &[SentenceSegment],
    reference_words: &[WordSegment],
    sync_words: &[WordSegment],
) -> (Vec<AlignedPair>, Vec<String>) {
    let mut warnings = Vec::new();
    if reference_sentences.is_empty() {
        warnings.push("no reference sentences detected".to_string());
        return (Vec::new(), warnings);
    }

    let word_pairs = align_word_indices(reference_words, sync_words);
    let mut ref_to_sync: Vec<Vec<usize>> = vec![Vec::new(); reference_words.len()];
    for (ref_idx, sync_idx) in word_pairs {
        ref_to_sync[ref_idx].push(sync_idx);
    }

    let mut aligned = Vec::new();
    let mut last_sync_end = 0.0f64;

    for (pair_index, sentence) in reference_sentences.iter().enumerate() {
        let ref_word_indices = words_for_sentence(pair_index, reference_sentences, reference_words);
        let mut mapped_sync = Vec::new();
        for ref_idx in &ref_word_indices {
            mapped_sync.extend(ref_to_sync[*ref_idx].iter().copied());
        }
        mapped_sync.sort_unstable();
        mapped_sync.dedup();

        let (sync_start, sync_end, sync_text, similarity) = if mapped_sync.is_empty() {
            warnings.push(format!(
                "reference sentence #{} has no mapped sync words: {:?}",
                pair_index + 1,
                sentence.text
            ));
            let duration = (sentence.end - sentence.start).max(0.2);
            let start = last_sync_end;
            let end = (start + duration).min(
                sync_words
                    .last()
                    .map(|word| word.end)
                    .unwrap_or(start + duration),
            );
            (start, end, String::new(), 0.0)
        } else {
            let start = sync_words[mapped_sync[0]].start;
            let end = sync_words[mapped_sync[mapped_sync.len() - 1]].end;
            let text = mapped_sync
                .iter()
                .map(|idx| sync_words[*idx].text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let sim = sentence_similarity(&sentence.text, &text);
            (start, end, text, sim)
        };

        if sync_start + 0.01 < last_sync_end {
            warnings.push(format!(
                "reference sentence #{} sync cut overlaps previous sentence by {:.2}s",
                pair_index + 1,
                last_sync_end - sync_start
            ));
        }
        last_sync_end = sync_end;

        let sync_duration = (sync_end - sync_start).max(0.0);
        let next_reference_start = reference_sentences
            .get(pair_index + 1)
            .map(|next| next.start)
            .unwrap_or(sentence.end);
        let gap_after_secs =
            (next_reference_start - (sentence.start + sync_duration)).max(0.0);

        aligned.push(AlignedPair {
            pair_index,
            reference_index: pair_index,
            reference_start: sentence.start,
            reference_end: sentence.end,
            sync_start,
            sync_end,
            sync_duration,
            output_start: sentence.start,
            schedule_delay_secs: 0.0,
            gap_after_secs,
            reference_text: sentence.text.clone(),
            sync_text,
            similarity,
        });
    }

    let _ = sync_sentences;
    (aligned, warnings)
}