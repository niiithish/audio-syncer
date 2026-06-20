use crate::segments::AlignedPair;

/// Compute output placement times. When a sync sentence would overlap the next
/// reference start, later sentences are pushed back (gaps extended) so speech
/// pace stays unchanged and nothing is trimmed.
pub fn schedule_output_timeline(pairs: &mut [AlignedPair]) -> f64 {
    let mut last_end = 0.0;

    for (index, pair) in pairs.iter_mut().enumerate() {
        let min_start = if index == 0 {
            pair.reference_start
        } else {
            pair.reference_start.max(last_end)
        };

        pair.schedule_delay_secs = (min_start - pair.reference_start).max(0.0);
        pair.output_start = min_start;
        last_end = min_start + pair.sync_duration;
    }

    for index in 0..pairs.len() {
        let speech_end = pairs[index].output_start + pairs[index].sync_duration;
        pairs[index].gap_after_secs = pairs
            .get(index + 1)
            .map(|next| (next.output_start - speech_end).max(0.0))
            .unwrap_or(0.0);
    }

    last_end
}