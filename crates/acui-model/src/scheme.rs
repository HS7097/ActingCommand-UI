// SPDX-License-Identifier: GPL-3.0-only
//! The colour scheme of the console's flat skin (#524 509l, 509o): what the settings file's
//! `color_scheme` says, what the settings page's box and the top bar's choice card offer, and
//! which of the three looks shows.
//!
//! The owner's ruling of 12-11 (509o): the background and cards are Workflow #509's option B (a
//! geometric gradient behind see-through cards) in light and in dark, and a third look for OLED
//! screens, all black with cards fully opaque and black; light when the file names none. The
//! system's own setting stays one choice of the settings page's box, and follows the system
//! between light and dark only, never into black.

/// What `color_scheme` picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorScheme {
    /// As the system shows apps, light or dark.
    System,
    Light,
    Dark,
    /// For OLED screens: all black, cards fully opaque and black.
    Black,
}

/// Which of the three looks a window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Light,
    Dark,
    Black,
}

/// The settings page's box, in its order: the system's, light, dark, black. Its index is also
/// `Look.scheme`'s.
pub const BOX: [ColorScheme; 4] =
    [ColorScheme::System, ColorScheme::Light, ColorScheme::Dark, ColorScheme::Black];

/// The top bar's choice card, in its order: light, dark, black; the system's is only the box's.
/// Its index is also `Look.shown`'s.
pub const CARD: [Shown; 3] = [Shown::Light, Shown::Dark, Shown::Black];

impl Default for ColorScheme {
    /// Light when the file names none (the owner's ruling of 12-11; before, the system's).
    fn default() -> Self {
        Self::Light
    }
}

impl ColorScheme {
    /// Its spelling in the settings file.
    pub const fn wire(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Black => "black",
        }
    }

    /// The value a spelling names; none for any other, which the settings file's reader keeps as
    /// written and says is an issue.
    pub fn from_wire(text: &str) -> Option<Self> {
        match text {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            "black" => Some(Self::Black),
            _ => None,
        }
    }

    /// Its place in the settings page's box ([`BOX`]).
    pub fn index(self) -> i32 {
        let at = BOX.iter().position(|scheme| *scheme == self).unwrap_or(0);
        i32::try_from(at).unwrap_or(0)
    }

    /// The box's choice at `index`; the default for an index the box does not have.
    pub fn from_index(index: i32) -> Self {
        usize::try_from(index).ok().and_then(|at| BOX.get(at).copied()).unwrap_or_default()
    }

    /// The top bar's choice card's choice at `index` ([`CARD`]), picked as itself; none for an
    /// index the card does not have.
    pub fn from_card(index: i32) -> Option<Self> {
        let shown = usize::try_from(index).ok().and_then(|at| CARD.get(at).copied())?;
        Some(match shown {
            Shown::Light => Self::Light,
            Shown::Dark => Self::Dark,
            Shown::Black => Self::Black,
        })
    }

    /// The look it shows, the system's as `system_dark` says it is: light or dark, never black.
    pub const fn shown(self, system_dark: bool) -> Shown {
        match self {
            Self::System if system_dark => Shown::Dark,
            Self::System | Self::Light => Shown::Light,
            Self::Dark => Shown::Dark,
            Self::Black => Shown::Black,
        }
    }
}

impl Shown {
    /// Its place in the top bar's choice card ([`CARD`]), which marks the look showing.
    pub fn index(self) -> i32 {
        let at = CARD.iter().position(|shown| *shown == self).unwrap_or(0);
        i32::try_from(at).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_spellings_read_back_and_nothing_else_reads() {
        for scheme in BOX {
            assert_eq!(ColorScheme::from_wire(scheme.wire()), Some(scheme));
        }
        for other in ["", "Light", "oled", "auto", " dark"] {
            assert_eq!(ColorScheme::from_wire(other), None, "{other:?}");
        }
    }

    #[test]
    fn a_file_that_names_none_is_light() {
        assert_eq!(ColorScheme::default(), ColorScheme::Light);
    }

    #[test]
    fn the_box_goes_system_light_dark_black_and_an_index_it_lacks_is_the_default() {
        let indices: Vec<i32> = BOX.iter().map(|scheme| scheme.index()).collect();
        assert_eq!(indices, vec![0, 1, 2, 3]);
        for scheme in BOX {
            assert_eq!(ColorScheme::from_index(scheme.index()), scheme);
        }
        assert_eq!(ColorScheme::from_index(-1), ColorScheme::Light);
        assert_eq!(ColorScheme::from_index(4), ColorScheme::Light);
    }

    #[test]
    fn the_card_offers_light_dark_black_and_never_the_system_s() {
        assert_eq!(ColorScheme::from_card(0), Some(ColorScheme::Light));
        assert_eq!(ColorScheme::from_card(1), Some(ColorScheme::Dark));
        assert_eq!(ColorScheme::from_card(2), Some(ColorScheme::Black));
        assert_eq!(ColorScheme::from_card(3), None);
        assert_eq!(ColorScheme::from_card(-1), None);
    }

    #[test]
    fn the_system_s_follows_between_light_and_dark_only() {
        assert_eq!(ColorScheme::System.shown(true), Shown::Dark);
        assert_eq!(ColorScheme::System.shown(false), Shown::Light);
        for system_dark in [false, true] {
            assert_eq!(ColorScheme::Light.shown(system_dark), Shown::Light);
            assert_eq!(ColorScheme::Dark.shown(system_dark), Shown::Dark);
            assert_eq!(ColorScheme::Black.shown(system_dark), Shown::Black);
        }
    }

    #[test]
    fn the_card_marks_the_look_showing() {
        assert_eq!(Shown::Light.index(), 0);
        assert_eq!(Shown::Dark.index(), 1);
        assert_eq!(Shown::Black.index(), 2);
        // What the system shows marks light or dark, as picking either would.
        assert_eq!(ColorScheme::System.shown(true).index(), 1);
    }
}
