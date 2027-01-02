// SPDX-License-Identifier: GPL-3.0-only
//! The one reader of a whole-number setting, shared by the console's `acui.toml`
//! (`acui_model::tuning`) and the setup wizard's `acsetup.toml` (`acui_wizard::tuning`). The wizard
//! depends on none of the console's four layers, so it takes this file by its path, as its window
//! takes the console's kit; nothing here names either crate.

/// `value`, as the settings file has it, as a whole number from `least` to `most`; `None` when
/// it is not one. The one reader of every such key, `preview_frame_gap_seconds`'s too.
pub fn whole(value: &str, least: u64, most: u64) -> Option<u64> {
    let number: u64 = value.parse().ok()?;
    (least..=most).contains(&number).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reader_takes_a_whole_number_in_range_only() {
        assert_eq!(whole("5", 2, 60), Some(5));
        assert_eq!((whole("2", 2, 60), whole("60", 2, 60)), (Some(2), Some(60)));
        for wrong in ["1", "61", "", "5.0", "-5", "five", "5 s", " 5", "0x5"] {
            assert_eq!(whole(wrong, 2, 60), None, "{wrong:?}");
        }
    }
}
