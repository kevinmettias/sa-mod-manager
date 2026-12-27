//! Generated-input tests that a mix keeps untouched lines and is idempotent.

use super::*;

#[test]
fn mixing_random_updates_preserves_untouched_lines_and_is_idempotent()
{
    for seed in 1..=SAMPLE_SEEDS
    {
        let mut state = seed;
        let key_count =
            MIN_GENERATED_KEYS + (next_seed(&mut state) % GENERATED_KEY_SPREAD) as usize;
        let mut base = String::from("; header\n");
        for section in ["A", "B"]
        {
            base.push_str(&format!("[{section}]\n"));
            for index in 0..key_count
            {
                base.push_str(&format!(
                    "{section}Key{index}={}\n",
                    next_seed(&mut state) % PERCENT
                ));
            }
        }
        let parsed = parse_preset(&base);
        let mut overlay = Vec::new();
        for entry in &parsed
        {
            if next_seed(&mut state).is_multiple_of(EVERY_THIRD_KEY)
            {
                overlay.push(PresetEntry {
                    section: entry.section.clone(),
                    key: entry.key.clone(),
                    value: format!("new{}", next_seed(&mut state) % PERCENT),
                    line: 0,
                });
            }
        }
        let mixed = mix_presets(&base, &overlay, &[]);
        let base_lines: Vec<&str> = base.lines().collect();
        let mixed_lines: Vec<&str> = mixed.text.lines().collect();
        assert_eq!(
            mixed_lines.len(),
            base_lines.len(),
            "seed {seed}: no line added or removed"
        );
        for (before, after) in base_lines.iter().zip(&mixed_lines)
        {
            let updated = before
                .split_once('=')
                .is_some_and(|(key, _)| overlay.iter().any(|entry| entry.key == key));
            if !updated
            {
                assert_eq!(before, after, "seed {seed}: untouched line changed");
            }
        }
        for entry in &overlay
        {
            let expected = format!("{}={}", entry.key, entry.value);
            assert!(
                mixed_lines.contains(&expected.as_str()),
                "seed {seed}: {expected} missing"
            );
        }
        let again = mix_presets(&mixed.text, &overlay, &[]);
        assert_eq!(again.text, mixed.text, "seed {seed}: mixing is idempotent");
        assert_eq!(again.applied, 0, "seed {seed}: second mix changes nothing");
    }
}

pub(super) fn next_seed(seed: &mut u64) -> u64
{
    *seed = seed
        .wrapping_mul(LCG_MULTIPLIER)
        .wrapping_add(LCG_INCREMENT);
    return *seed >> LCG_SHIFT;
}
