// SPDX-License-Identifier: GPL-3.0-only
//! The numbers a person feels in use that no box sets and the settings file may (the owner's rule
//! of 01-02: every such number is a parameter, settable at least through the settings file, in
//! the UI or the Lab or not). Each is a flat key of `acui.toml`, its unit in its name, read as
//! `preview_frame_gap_seconds` is: a value of the key's kind in its range is taken; anything else
//! leaves the key's default, the value the console always had, and is a [`Refusal`] the settings
//! file's note says, the line kept. A key given twice takes its last line; a line refused after
//! one taken leaves the default. A few keys are read against another once every line is read
//! ([`Tuning::settle`]); the one they follow may change what they are when the file does not name
//! them.
//!
//! The file is read once at the start: [`set`] keeps what it said for the whole run, as the
//! console names the folder of the Runtime's programs once, and every crate of the console takes
//! the values from [`get`], [`DEFAULT`] until then and in every test. No words here: what a
//! refusal says is chosen in `acui-app`.

use std::sync::OnceLock;
use std::time::Duration;

/// The whole-number reader, in a file of its own that the setup wizard's `acsetup.toml` reads
/// with too.
mod reader;
pub use reader::whole;

/// One key of a whole number: its name as the file spells it, the value it has unless the file
/// says otherwise, and the least and the most it takes. With `floor`, the least is a floor that
/// keeps the console from asking the Runtime too often, and a value under it is said to be so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Whole {
    pub key: &'static str,
    pub default: u64,
    pub least: u64,
    pub most: u64,
    pub floor: bool,
}

/// `At`, the place of each whole-number key, and `WHOLE`, the keys in that order.
macro_rules! whole_keys {
    ($($at:ident = $key:literal, $default:literal, $least:literal ..= $most:literal, $floor:literal;)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[repr(usize)]
        enum At {
            $($at,)+
        }

        /// Every key of a whole number, in the order a `Tuning` holds their values.
        pub const WHOLE: &[Whole] = &[
            $(Whole { key: $key, default: $default, least: $least, most: $most, floor: $floor },)+
        ];
    };
}

whole_keys! {
    // Freshness. `status_fresh_seconds` is twice `status_every_seconds` unless the file names it.
    StatusFresh = "status_fresh_seconds", 6, 2..=60, false;
    PictureStale = "picture_stale_seconds", 30, 5..=600, false;
    ExplainTooOld = "explain_too_old_seconds", 60, 30..=900, false;
    PacksTooOld = "packs_too_old_seconds", 180, 60..=1800, false;
    GoalsTooOld = "goals_too_old_seconds", 180, 60..=1800, false;
    PacksProbeAfter = "packs_probe_after_seconds", 60, 15..=600, false;
    PictureLookupAgain = "picture_lookup_again_seconds", 10, 0..=120, false;
    PauseWatch = "pause_watch_minutes", 10, 3..=60, false;
    PhonesReview = "phones_review_seconds", 60, 20..=600, false;
    // Read pace: the workbench's reading threads.
    StatusEvery = "status_every_seconds", 3, 1..=30, false;
    StatusMinimizedEvery = "status_minimized_every_seconds", 30, 5..=600, false;
    StatusRetry = "status_retry_seconds", 5, 1..=60, false;
    ExplainEvery = "explain_every_seconds", 15, 5..=300, false;
    ExplainRetry = "explain_retry_seconds", 30, 5..=300, false;
    ConfigEvery = "config_every_seconds", 30, 10..=600, false;
    ConfigRetry = "config_retry_seconds", 30, 10..=600, false;
    TasksEvery = "tasks_every_seconds", 15, 5..=300, false;
    TasksRetry = "tasks_retry_seconds", 30, 5..=300, false;
    PacksEvery = "packs_every_seconds", 60, 15..=600, false;
    PacksRetry = "packs_retry_seconds", 60, 15..=600, false;
    GoalsEvery = "goals_every_seconds", 60, 15..=600, false;
    GoalsRetry = "goals_retry_seconds", 60, 15..=600, false;
    PanelEvery = "panel_every_seconds", 30, 10..=600, false;
    PanelRetry = "panel_retry_seconds", 60, 10..=600, false;
    StartReportTries = "start_report_tries", 3, 1..=10, false;
    StartReportRetry = "start_report_retry_seconds", 30, 5..=300, false;
    // Read pace: the picture, the device buttons and the resource panel.
    PicturePollFast = "picture_poll_fast_seconds", 2, 1..=30, false;
    PicturePollIdle = "picture_poll_idle_seconds", 10, 2..=300, false;
    PictureSelectSettle = "picture_select_settle_ms", 300, 0..=2000, false;
    PictureRefreshCooldown = "picture_refresh_cooldown_seconds", 5, 0..=60, false;
    DeviceActionCooldown = "device_action_cooldown_seconds", 5, 0..=60, false;
    // Floors the coordinator set on 01-02 from the two reads timed in production (Runtime
    // 0.12.205, a 140 GiB ledger, nine running applications, three times each): a `PoolView`
    // 78-230 ms and up to 30 KB under the scheduler's locks, one application a tick; a
    // `GoalView` 243-448 ms and up to 137 KB. The defaults stay as ruled on 12-13 and 12-12.
    PanelPoolTick = "panel_pool_tick_seconds", 30, 10..=600, true;
    PanelNamesEvery = "panel_names_every_seconds", 600, 120..=3600, true;
    // The live view and the device window.
    LiveViewMaxFps = "live_view_max_fps", 60, 1..=60, false;
    LiveViewMaxEdge = "live_view_max_edge", 1280, 320..=1280, false;
    LiveViewStale = "live_view_stale_ms", 2000, 1000..=10000, false;
    LiveViewReopenGap = "live_view_reopen_gap_seconds", 5, 1..=60, false;
    LiveViewReopenWindow = "live_view_reopen_window_seconds", 60, 10..=600, false;
    LiveViewReopenMost = "live_view_reopen_most", 3, 1..=10, false;
    LiveViewIo = "live_view_io_seconds", 10, 5..=60, false;
    DeviceWindowFirstFrameWait = "device_window_first_frame_wait_seconds", 10, 3..=120, false;
    DeviceWindowClaimPoll = "device_window_claim_poll_ms", 750, 250..=5000, false;
    DeviceWindowLongTap = "device_window_long_tap_ms", 500, 200..=2000, false;
    DeviceWindowSwipeMin = "device_window_swipe_min_px", 4, 1..=32, false;
    // Under control: the capture after an input, and its renewal while a person is at the window
    // (`crate::window_capture`).
    DeviceWindowAfterInput = "device_window_after_input_ms", 500, 0..=5000, false;
    DeviceWindowRenewBefore = "device_window_renew_before_ms", 500, 0..=2000, false;
    DeviceWindowRenewGap = "device_window_renew_gap_ms", 1000, 250..=10000, false;
    DeviceWindowFreshGuard = "device_window_fresh_guard_ms", 150, 0..=1000, false;
    // Under control on the live video (`crate::video_press`; Runtime 5ebf5782
    // `contracts/live-view.md:296-445`): how often a takeover that waits, or a grant whose video the
    // host withholds, is asked after, how long
    // presses wait for a newer geometry after a turn ("a second or two", `:434-436`), and how many
    // presses in a row, each with no new frame within how long, are a video that may hang
    // (`:438-440`).
    DeviceWindowVideoPoll = "device_window_video_poll_seconds", 5, 2..=60, false;
    DeviceWindowTurnWait = "device_window_turn_wait_ms", 2000, 500..=2000, false;
    DeviceWindowStallWait = "device_window_stall_wait_ms", 2000, 500..=10000, false;
    DeviceWindowStallPresses = "device_window_stall_presses", 3, 2..=10, false;
    // Connection waits. `io_edit_seconds` is `io_slow_seconds` unless the file names it.
    IoLive = "io_live_seconds", 5, 2..=60, false;
    IoSlow = "io_slow_seconds", 20, 5..=60, false;
    IoPanel = "io_panel_seconds", 20, 15..=60, false;
    IoPicture = "io_picture_seconds", 20, 5..=60, false;
    IoEdit = "io_edit_seconds", 20, 5..=60, false;
    IoDevice = "io_device_seconds", 30, 10..=60, false;
    IoPhone = "io_phone_seconds", 10, 5..=60, false;
    PhonesWriteWait = "phones_write_wait_seconds", 600, 60..=3600, false;
    StopWait = "stop_wait_seconds", 5, 1..=30, false;
    ShutdownBusyTries = "shutdown_busy_tries", 5, 1..=20, false;
    ShutdownBusyWait = "shutdown_busy_wait_ms", 1000, 250..=10000, false;
    // The add panel's read: each `help` it asks the installation's Lab.
    AddLabHelp = "add_lab_help_seconds", 120, 15..=600, false;
    // The ledger window.
    LedgerFollow = "ledger_follow_seconds", 5, 1..=60, false;
    LedgerCursorRest = "ledger_cursor_rest_ms", 400, 100..=2000, false;
    LedgerBusyQuiet = "ledger_busy_quiet_ms", 1000, 0..=5000, false;
    LedgerFillBudget = "ledger_fill_budget_ms", 1000, 250..=10000, false;
    LedgerFillWindows = "ledger_fill_windows", 16, 1..=64, false;
    LedgerBurstMin = "ledger_burst_min", 3, 2..=50, false;
    LedgerBurstGap = "ledger_burst_gap_seconds", 120, 1..=3600, false;
    LedgerPageIo = "ledger_page_io_seconds", 20, 5..=60, false;
    LedgerPageRetry = "ledger_page_retry_ms", 1000, 0..=10000, false;
    LedgerOfflineOpen = "ledger_offline_open_seconds", 60, 10..=600, false;
    LedgerOfflineRead = "ledger_offline_read_seconds", 30, 10..=300, false;
    LedgerFactsRead = "ledger_facts_read_seconds", 30, 10..=300, false;
    FrameRead = "frame_read_seconds", 30, 5..=120, false;
    // Handling.
    HoldToConfirm = "hold_to_confirm_ms", 800, 300..=3000, false;
    DropdownRows = "dropdown_rows", 8, 4..=20, false;
    BackdropLoad = "backdrop_load_seconds", 10, 2..=60, false;
    BackdropMaxMb = "backdrop_max_mb", 40, 1..=200, false;
    BackdropMaxSide = "backdrop_max_side_px", 2560, 1280..=3840, false;
    // List limits.
    PanelTileRows = "panel_tile_rows", 3, 1..=20, false;
    TasksAlsoMost = "tasks_also_most", 2, 0..=10, false;
    GoalsKeysShown = "goals_keys_shown", 100, 20..=1000, false;
    GoalsOptionsShown = "goals_options_shown", 100, 20..=1000, false;
    GoalsSearchFrom = "goals_search_from", 9, 0..=1000, false;
}

/// How many keys of a whole number there are.
const COUNT: usize = WHOLE.len();

/// The picture's waits after a round that failed, by how many failed in a row: one line, a TOML
/// array of three whole numbers of seconds, each `RETRY_LEAST` to `RETRY_MOST` and none less than
/// the one before.
pub const PICTURE_RETRY: &str = "picture_retry_seconds";
const RETRY_LEAST: u64 = 1;
const RETRY_MOST: u64 = 600;
/// The times the form of a quiet time to add holds as it opens, hours and minutes.
pub const QUIET_FORM_START: &str = "quiet_form_start";
pub const QUIET_FORM_END: &str = "quiet_form_end";
/// Which reach the ledger window's export row has picked as it opens, in the Lab's words.
pub const REPORT_EXPORT_DEFAULT: &str = "report_export_default";
/// The reaches the export row offers, in its order, as `--since` spells them.
pub const EXPORT_WORDS: &[&str] = &["1h", "24h", "168h"];
/// Whether a device window that may act on its live video does (Runtime 0.12.206, `runtime-client`
/// 57): `on`, or `off`, the default, with which every device window takes control on captures as
/// before.
pub const DEVICE_WINDOW_VIDEO_PRESS: &str = "device_window_video_press";
/// The two words of a switch, off first.
pub const SWITCH_WORDS: &[&str] = &["off", "on"];

/// Why a line of one of these keys was not taken. Its default is used, the line is kept, and the
/// settings file's note says this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Not a whole number from `least` to `most`, in the key's unit.
    Range { least: u64, most: u64 },
    /// Under `floor`: the console would ask the Runtime too often, and some of its reads are
    /// costly on a large ledger. The key's default, `used`, is taken instead.
    Floor { floor: u64, used: u64 },
    /// Not more than the key `of`, which is `other`.
    Above { of: &'static str, other: u64 },
    /// Less than `times` times the key `of`, which is `other`.
    Times { of: &'static str, times: u64, other: u64 },
    /// Not one line of three whole numbers from `least` to `most`, none less than the one before.
    Steps { least: u64, most: u64 },
    /// Not a time of day, hours and minutes.
    Clock,
    /// None of `words`.
    Word { words: &'static [&'static str] },
}

/// What the settings file said of these keys, or their defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tuning {
    values: [u64; COUNT],
    /// Which of them a line of the file set, for the keys that follow another when none does.
    written: [bool; COUNT],
    picture_retry: [u64; 3],
    /// Minutes of the day.
    quiet_start: u16,
    quiet_end: u16,
    /// In `EXPORT_WORDS`.
    report_export: u8,
    /// `DEVICE_WINDOW_VIDEO_PRESS` is `on`.
    video_press: bool,
}

/// Every value as the console always had it.
pub const DEFAULT: Tuning = Tuning {
    values: defaults(),
    written: [false; COUNT],
    picture_retry: [5, 15, 30],
    quiet_start: 23 * 60,
    quiet_end: 7 * 60,
    report_export: 1,
    video_press: false,
};

const fn defaults() -> [u64; COUNT] {
    let mut values = [0; COUNT];
    let mut index = 0;
    while index < COUNT {
        values[index] = WHOLE[index].default;
        index += 1;
    }
    values
}

impl Default for Tuning {
    fn default() -> Self {
        DEFAULT
    }
}

static TUNED: OnceLock<Tuning> = OnceLock::new();
static DEFAULTS: Tuning = DEFAULT;

/// Keeps what the settings file said for the whole run; false when it was kept already, which
/// then stays.
pub fn set(tuning: Tuning) -> bool {
    TUNED.set(tuning).is_ok()
}

/// What this run's settings file said, or the defaults before [`set`].
pub fn get() -> &'static Tuning {
    TUNED.get().unwrap_or(&DEFAULTS)
}

/// A time of day as a person types it, `23:00` or `7:05` (a full-width colon as well), as its
/// minute of the day: one or two digits of hours, two of minutes. `None` for anything else.
pub fn minute_of_day(text: &str) -> Option<u16> {
    let text = text.trim();
    let (hours, minutes) = text.split_once(':').or_else(|| text.split_once('：'))?;
    let digits = |part: &str, least: usize| -> Option<u16> {
        let part = part.trim();
        let width = part.len() >= least && part.len() <= 2;
        (width && part.bytes().all(|byte| byte.is_ascii_digit())).then(|| part.parse().ok()).flatten()
    };
    let (hours, minutes) = (digits(hours, 1)?, digits(minutes, 2)?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

/// A one-line TOML array of three whole numbers, `[5, 15, 30]`, a trailing comma allowed, each
/// from `RETRY_LEAST` to `RETRY_MOST` and none less than the one before; `None` when it is not.
fn retry_steps(value: &str) -> Option<[u64; 3]> {
    let items = value.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    let items = items.strip_suffix(',').unwrap_or(items);
    let numbers: Vec<u64> =
        items.split(',').map(|item| whole(item.trim(), RETRY_LEAST, RETRY_MOST)).collect::<Option<_>>()?;
    let steps: [u64; 3] = numbers.try_into().ok()?;
    (steps[0] <= steps[1] && steps[1] <= steps[2]).then_some(steps)
}

/// A stretch of time as a sentence counts it: whole minutes when it is some, else seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    Minutes(u64),
    Seconds(u64),
}

/// `seconds` as [`Span`] counts it.
pub const fn span(seconds: u64) -> Span {
    if seconds >= 60 && seconds % 60 == 0 {
        Span::Minutes(seconds / 60)
    } else {
        Span::Seconds(seconds)
    }
}

/// About how long a ledger window's read of each kind takes at most, in whole seconds, as its
/// busy line states it: from the page connection's io timeout and its retry's backoff, and the
/// offline face's deadlines. What waits on the main or the material connection alone keeps the
/// client's default of 5 s and is not here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedgerBounds {
    /// One online page: the page connection's io timeout eight times over (a rebuild's connect,
    /// `Health` and `BindChannel`, the query, twice), plus the backoff before its one retry.
    pub online_page: u64,
    /// One offline page: the deadline each later read of the snapshot sets itself.
    pub offline_page: u64,
    /// Opening offline: the ledger's own opening, then the fact replay.
    pub offline_open: u64,
    /// Opening online (and `auto`, which opens no other face): the main and the material
    /// connections' connect, `Health` and `BindChannel` at the client's 5 s each (30 s), the page
    /// connection's at its own io timeout each, then the status read and the fact read the pin is
    /// taken from (25 s).
    pub online_open: u64,
    /// The offline port map's binding read.
    pub bindings: u64,
}

/// The client's io timeout, kept by the ledger window's main and material connections.
const CLIENT_IO_SECONDS: u64 = 5;

impl Tuning {
    const fn value(&self, at: At) -> u64 {
        self.values[at as usize]
    }

    const fn seconds(&self, at: At) -> Duration {
        Duration::from_secs(self.value(at))
    }

    const fn millis(&self, at: At) -> Duration {
        Duration::from_millis(self.value(at))
    }

    /// A value that is at most a few thousand, as the count or size a use of it takes.
    const fn small(&self, at: At) -> u32 {
        let value = self.value(at);
        if value > u32::MAX as u64 {
            u32::MAX
        } else {
            value as u32
        }
    }

    /// Takes one line of the file, `key = value`, its quotes stripped: `None` when the key is
    /// not one of these, else the key as this module spells it and whether the value was taken.
    /// A value not taken leaves the key's default, even after an earlier line that was.
    pub fn take(&mut self, key: &str, value: &str) -> Option<(&'static str, Result<(), Refusal>)> {
        if let Some(index) = WHOLE.iter().position(|entry| entry.key == key) {
            let entry = WHOLE[index];
            let taken = match whole(value, entry.least, entry.most) {
                Some(number) => {
                    self.values[index] = number;
                    self.written[index] = true;
                    Ok(())
                }
                None => {
                    self.values[index] = entry.default;
                    self.written[index] = false;
                    let under = value.parse::<u64>().is_ok_and(|number| number < entry.least);
                    Err(if entry.floor && under {
                        Refusal::Floor { floor: entry.least, used: entry.default }
                    } else {
                        Refusal::Range { least: entry.least, most: entry.most }
                    })
                }
            };
            return Some((entry.key, taken));
        }
        let (key, taken) = match key {
            PICTURE_RETRY => (PICTURE_RETRY, match retry_steps(value) {
                Some(steps) => {
                    self.picture_retry = steps;
                    Ok(())
                }
                None => {
                    self.picture_retry = DEFAULT.picture_retry;
                    Err(Refusal::Steps { least: RETRY_LEAST, most: RETRY_MOST })
                }
            }),
            QUIET_FORM_START | QUIET_FORM_END => {
                let (key, slot, default) = if key == QUIET_FORM_START {
                    (QUIET_FORM_START, &mut self.quiet_start, DEFAULT.quiet_start)
                } else {
                    (QUIET_FORM_END, &mut self.quiet_end, DEFAULT.quiet_end)
                };
                let taken = match minute_of_day(value) {
                    Some(minute) => {
                        *slot = minute;
                        Ok(())
                    }
                    None => {
                        *slot = default;
                        Err(Refusal::Clock)
                    }
                };
                (key, taken)
            }
            REPORT_EXPORT_DEFAULT => (REPORT_EXPORT_DEFAULT, match EXPORT_WORDS.iter().position(|word| *word == value) {
                Some(index) => {
                    self.report_export = u8::try_from(index).unwrap_or(DEFAULT.report_export);
                    Ok(())
                }
                None => {
                    self.report_export = DEFAULT.report_export;
                    Err(Refusal::Word { words: EXPORT_WORDS })
                }
            }),
            // A word not understood leaves the switch off, whatever an earlier line said.
            DEVICE_WINDOW_VIDEO_PRESS => (DEVICE_WINDOW_VIDEO_PRESS, match SWITCH_WORDS.iter().position(|word| *word == value) {
                Some(index) => {
                    self.video_press = index == 1;
                    Ok(())
                }
                None => {
                    self.video_press = DEFAULT.video_press;
                    Err(Refusal::Word { words: SWITCH_WORDS })
                }
            }),
            _ => return None,
        };
        Some((key, taken))
    }

    /// Once every line is read: each key that follows another takes what it follows when no line
    /// set it, and a line that set it out of step with what it follows is refused, the key
    /// following as though the file had not named it. What was refused, by key, in this order.
    ///
    /// - `status_fresh_seconds` is more than `status_every_seconds`; twice it unless named.
    /// - `explain_too_old_seconds` is at least twice `explain_every_seconds`, and
    ///   `packs_too_old_seconds` and `goals_too_old_seconds` three times their reads' own; unless
    ///   named, the default or that, whichever is more.
    /// - `io_edit_seconds` is `io_slow_seconds` unless named.
    pub fn settle(&mut self) -> Vec<(&'static str, Refusal)> {
        let mut refused = Vec::new();
        let every = self.value(At::StatusEvery);
        let fresh = self.value(At::StatusFresh);
        if self.written[At::StatusFresh as usize] && fresh <= every {
            let of = WHOLE[At::StatusEvery as usize].key;
            refused.push((WHOLE[At::StatusFresh as usize].key, Refusal::Above { of, other: every }));
            self.written[At::StatusFresh as usize] = false;
        }
        if !self.written[At::StatusFresh as usize] {
            self.values[At::StatusFresh as usize] = every * 2;
        }
        for (old, read, times) in [
            (At::ExplainTooOld, At::ExplainEvery, 2),
            (At::PacksTooOld, At::PacksEvery, 3),
            (At::GoalsTooOld, At::GoalsEvery, 3),
        ] {
            let least = self.value(read) * times;
            if self.written[old as usize] && self.value(old) < least {
                let of = WHOLE[read as usize].key;
                let other = self.value(read);
                refused.push((WHOLE[old as usize].key, Refusal::Times { of, times, other }));
                self.written[old as usize] = false;
            }
            if !self.written[old as usize] {
                self.values[old as usize] = WHOLE[old as usize].default.max(least);
            }
        }
        if !self.written[At::IoEdit as usize] {
            self.values[At::IoEdit as usize] = self.value(At::IoSlow);
        }
        refused
    }

    // Freshness.

    /// How long a status read counts as current: the phone page's read, and the workbench's
    /// word on who holds a device.
    pub const fn status_fresh(&self) -> Duration {
        self.seconds(At::StatusFresh)
    }

    /// A frame captured longer ago than this is an old picture.
    pub const fn picture_stale(&self) -> Duration {
        self.seconds(At::PictureStale)
    }

    pub const fn explain_too_old(&self) -> Duration {
        self.seconds(At::ExplainTooOld)
    }

    pub const fn packs_too_old(&self) -> Duration {
        self.seconds(At::PacksTooOld)
    }

    pub const fn goals_too_old(&self) -> Duration {
        self.seconds(At::GoalsTooOld)
    }

    pub const fn packs_probe_after(&self) -> Duration {
        self.seconds(At::PacksProbeAfter)
    }

    pub const fn picture_lookup_again(&self) -> Duration {
        self.seconds(At::PictureLookupAgain)
    }

    /// How long a pause not answered is watched for whether it lands.
    pub const fn pause_watch(&self) -> Duration {
        Duration::from_secs(self.value(At::PauseWatch) * 60)
    }

    /// How long after its ticket read a phone binding review stays open for a person to pick a phone
    /// and hold Confirm (#518; the coordinator's ruling on #327). The Lab checks the ticket again as
    /// it writes; accepting the read itself stays `status_fresh`.
    pub const fn phones_review(&self) -> Duration {
        self.seconds(At::PhonesReview)
    }

    // Read pace.

    pub const fn status_every(&self) -> Duration {
        self.seconds(At::StatusEvery)
    }

    pub const fn status_minimized_every(&self) -> Duration {
        self.seconds(At::StatusMinimizedEvery)
    }

    pub const fn status_retry(&self) -> Duration {
        self.seconds(At::StatusRetry)
    }

    pub const fn explain_every(&self) -> Duration {
        self.seconds(At::ExplainEvery)
    }

    pub const fn explain_retry(&self) -> Duration {
        self.seconds(At::ExplainRetry)
    }

    pub const fn config_every(&self) -> Duration {
        self.seconds(At::ConfigEvery)
    }

    pub const fn config_retry(&self) -> Duration {
        self.seconds(At::ConfigRetry)
    }

    pub const fn tasks_every(&self) -> Duration {
        self.seconds(At::TasksEvery)
    }

    pub const fn tasks_retry(&self) -> Duration {
        self.seconds(At::TasksRetry)
    }

    pub const fn packs_every(&self) -> Duration {
        self.seconds(At::PacksEvery)
    }

    pub const fn packs_retry(&self) -> Duration {
        self.seconds(At::PacksRetry)
    }

    pub const fn goals_every(&self) -> Duration {
        self.seconds(At::GoalsEvery)
    }

    pub const fn goals_retry(&self) -> Duration {
        self.seconds(At::GoalsRetry)
    }

    pub const fn panel_every(&self) -> Duration {
        self.seconds(At::PanelEvery)
    }

    pub const fn panel_retry(&self) -> Duration {
        self.seconds(At::PanelRetry)
    }

    /// How many times in one owner epoch the start report is asked for.
    pub const fn start_report_tries(&self) -> u8 {
        let tries = self.value(At::StartReportTries);
        if tries > u8::MAX as u64 {
            u8::MAX
        } else {
            tries as u8
        }
    }

    pub const fn start_report_retry(&self) -> Duration {
        self.seconds(At::StartReportRetry)
    }

    pub const fn picture_poll_fast(&self) -> Duration {
        self.seconds(At::PicturePollFast)
    }

    pub const fn picture_poll_idle(&self) -> Duration {
        self.seconds(At::PicturePollIdle)
    }

    /// The picture's waits after one, two, and three or more rounds that failed in a row.
    pub const fn picture_retry(&self) -> [Duration; 3] {
        let [one, two, three] = self.picture_retry;
        [Duration::from_secs(one), Duration::from_secs(two), Duration::from_secs(three)]
    }

    pub const fn picture_select_settle(&self) -> Duration {
        self.millis(At::PictureSelectSettle)
    }

    pub const fn picture_refresh_cooldown(&self) -> Duration {
        self.seconds(At::PictureRefreshCooldown)
    }

    pub const fn device_action_cooldown(&self) -> Duration {
        self.seconds(At::DeviceActionCooldown)
    }

    pub const fn panel_pool_tick(&self) -> Duration {
        self.seconds(At::PanelPoolTick)
    }

    pub const fn panel_names_every(&self) -> Duration {
        self.seconds(At::PanelNamesEvery)
    }

    // The live view and the device window.

    pub const fn live_view_max_fps(&self) -> u32 {
        self.small(At::LiveViewMaxFps)
    }

    pub const fn live_view_max_edge(&self) -> u32 {
        self.small(At::LiveViewMaxEdge)
    }

    /// How long the surface's heartbeat may stand still before its writer counts as stopped.
    pub const fn live_view_stale(&self) -> Duration {
        self.millis(At::LiveViewStale)
    }

    pub const fn live_view_reopen_gap(&self) -> Duration {
        self.seconds(At::LiveViewReopenGap)
    }

    pub const fn live_view_reopen_window(&self) -> Duration {
        self.seconds(At::LiveViewReopenWindow)
    }

    pub const fn live_view_reopen_most(&self) -> usize {
        self.small(At::LiveViewReopenMost) as usize
    }

    pub const fn live_view_io(&self) -> Duration {
        self.seconds(At::LiveViewIo)
    }

    /// How often the surface's header is read while frames come at the cap: about half a frame's
    /// time at `live_view_max_fps`, and never under 4 ms (8 ms at sixty a second).
    pub const fn live_view_beat(&self) -> Duration {
        let fps = self.value(At::LiveViewMaxFps);
        let half = if fps == 0 { 500 } else { 1000 / (fps * 2) };
        Duration::from_millis(if half < 4 { 4 } else { half })
    }

    pub const fn device_window_first_frame_wait(&self) -> Duration {
        self.seconds(At::DeviceWindowFirstFrameWait)
    }

    pub const fn device_window_claim_poll(&self) -> Duration {
        self.millis(At::DeviceWindowClaimPoll)
    }

    /// A press held this many milliseconds or more on a device window is a long press.
    pub const fn device_window_long_tap_ms(&self) -> u64 {
        self.value(At::DeviceWindowLongTap)
    }

    /// A pointer moved this far or more while held, in pixels of the window, is a swipe.
    pub fn device_window_swipe_min_px(&self) -> f32 {
        f32::from(u16::try_from(self.value(At::DeviceWindowSwipeMin)).unwrap_or(u16::MAX))
    }

    /// After an input's terminal, how many milliseconds a device window waits before it asks for
    /// the capture that shows the input's result.
    pub const fn device_window_after_input_ms(&self) -> u64 {
        self.value(At::DeviceWindowAfterInput)
    }

    /// How many milliseconds before a capture runs out a press on it is no longer sent, and a
    /// device window renews it while a person is at the window.
    pub const fn device_window_renew_before_ms(&self) -> u64 {
        self.value(At::DeviceWindowRenewBefore)
    }

    /// The fewest milliseconds from the end of one refresh to a renewal.
    pub const fn device_window_renew_gap_ms(&self) -> u64 {
        self.value(At::DeviceWindowRenewGap)
    }

    /// How many milliseconds a capture is on screen before a press on it is sent: the person has
    /// not seen one put there sooner (the coordinator's rule of 01-02).
    pub const fn device_window_fresh_guard_ms(&self) -> u64 {
        self.value(At::DeviceWindowFreshGuard)
    }

    /// Whether a device window whose Runtime and video allow it takes control on its live video
    /// (`device_window_video_press = "on"`); off unless the file says so.
    pub const fn device_window_video_press(&self) -> bool {
        self.video_press
    }

    /// How often a takeover on the live video that waits is asked after, and a grant on it whose
    /// video the host withholds (too busy, fenced, lent).
    pub const fn device_window_video_poll(&self) -> Duration {
        self.seconds(At::DeviceWindowVideoPoll)
    }

    /// How many milliseconds presses on the live video wait for a newer geometry after the
    /// Runtime refused one for a turned or resized screen, at most.
    pub const fn device_window_turn_wait_ms(&self) -> u64 {
        self.value(At::DeviceWindowTurnWait)
    }

    /// How many milliseconds after a press on the live video a new frame is waited for before the
    /// press counts towards a video that may hang.
    pub const fn device_window_stall_wait_ms(&self) -> u64 {
        self.value(At::DeviceWindowStallWait)
    }

    /// How many presses in a row, none followed by a new frame, are a video that may hang.
    pub const fn device_window_stall_presses(&self) -> u32 {
        self.small(At::DeviceWindowStallPresses)
    }

    // Connection waits.

    pub const fn io_live(&self) -> Duration {
        self.seconds(At::IoLive)
    }

    pub const fn io_slow(&self) -> Duration {
        self.seconds(At::IoSlow)
    }

    pub const fn io_panel(&self) -> Duration {
        self.seconds(At::IoPanel)
    }

    pub const fn io_picture(&self) -> Duration {
        self.seconds(At::IoPicture)
    }

    pub const fn io_edit(&self) -> Duration {
        self.seconds(At::IoEdit)
    }

    pub const fn io_device(&self) -> Duration {
        self.seconds(At::IoDevice)
    }

    pub const fn io_phone(&self) -> Duration {
        self.seconds(At::IoPhone)
    }

    /// How long the phone page waits for the Lab's answer to a binding write (#518). The Lab is
    /// never ended: past this it is left running and the page says so.
    pub const fn phones_write_wait(&self) -> Duration {
        self.seconds(At::PhonesWriteWait)
    }

    pub const fn stop_wait(&self) -> Duration {
        self.seconds(At::StopWait)
    }

    pub const fn shutdown_busy_tries(&self) -> u32 {
        self.small(At::ShutdownBusyTries)
    }

    pub const fn shutdown_busy_wait(&self) -> Duration {
        self.millis(At::ShutdownBusyWait)
    }

    /// How long each `help` the add panel's read asks the installation's Lab may take before it is
    /// ended: `instance add`, `emulators` and `instance remove`, whose `--hot-only` the add and its
    /// undo need.
    pub const fn add_lab_help(&self) -> Duration {
        self.seconds(At::AddLabHelp)
    }

    // The ledger window.

    pub const fn ledger_follow(&self) -> Duration {
        self.seconds(At::LedgerFollow)
    }

    pub const fn ledger_cursor_rest(&self) -> Duration {
        self.millis(At::LedgerCursorRest)
    }

    pub const fn ledger_busy_quiet(&self) -> Duration {
        self.millis(At::LedgerBusyQuiet)
    }

    pub const fn ledger_fill_budget(&self) -> Duration {
        self.millis(At::LedgerFillBudget)
    }

    pub const fn ledger_fill_windows(&self) -> usize {
        self.small(At::LedgerFillWindows) as usize
    }

    pub const fn ledger_burst_min(&self) -> usize {
        self.small(At::LedgerBurstMin) as usize
    }

    pub const fn ledger_burst_gap_ms(&self) -> u64 {
        self.value(At::LedgerBurstGap) * 1000
    }

    pub const fn ledger_page_io(&self) -> Duration {
        self.seconds(At::LedgerPageIo)
    }

    pub const fn ledger_page_retry(&self) -> Duration {
        self.millis(At::LedgerPageRetry)
    }

    pub const fn ledger_offline_open(&self) -> Duration {
        self.seconds(At::LedgerOfflineOpen)
    }

    pub const fn ledger_offline_read(&self) -> Duration {
        self.seconds(At::LedgerOfflineRead)
    }

    pub const fn ledger_facts_read(&self) -> Duration {
        self.seconds(At::LedgerFactsRead)
    }

    pub const fn frame_read(&self) -> Duration {
        self.seconds(At::FrameRead)
    }

    /// What the ledger window's busy line says a read takes at most, from these values.
    pub const fn ledger_bounds(&self) -> LedgerBounds {
        let page = self.value(At::LedgerPageIo);
        let backoff = self.value(At::LedgerPageRetry);
        let offline_read = self.value(At::LedgerOfflineRead);
        LedgerBounds {
            online_page: (8 * page * 1000 + backoff).div_ceil(1000),
            offline_page: offline_read,
            offline_open: self.value(At::LedgerOfflineOpen) + self.value(At::LedgerFactsRead),
            online_open: 6 * CLIENT_IO_SECONDS + 3 * page + 5 * CLIENT_IO_SECONDS,
            bindings: offline_read,
        }
    }

    // Handling.

    /// How long a button that acts only when held is held, in milliseconds.
    pub const fn hold_to_confirm_ms(&self) -> i64 {
        self.value(At::HoldToConfirm) as i64
    }

    /// How many rows a dropdown's open list shows at once, at most.
    pub const fn dropdown_rows(&self) -> i32 {
        self.value(At::DropdownRows) as i32
    }

    /// The start the form of a quiet time to add holds as it opens, `23:00`.
    pub fn quiet_form_start(&self) -> String {
        clock(self.quiet_start)
    }

    /// Its end, `07:00`.
    pub fn quiet_form_end(&self) -> String {
        clock(self.quiet_end)
    }

    /// Which of `EXPORT_WORDS` the export row has picked as the ledger window opens.
    pub const fn report_export_index(&self) -> i32 {
        self.report_export as i32
    }

    pub const fn backdrop_load(&self) -> Duration {
        self.seconds(At::BackdropLoad)
    }

    /// The largest background picture taken, in MiB and in bytes.
    pub const fn backdrop_max_mb(&self) -> u64 {
        self.value(At::BackdropMaxMb)
    }

    pub const fn backdrop_max_bytes(&self) -> u64 {
        self.value(At::BackdropMaxMb) * 1024 * 1024
    }

    pub const fn backdrop_max_side_px(&self) -> u32 {
        self.small(At::BackdropMaxSide)
    }

    // List limits.

    pub const fn panel_tile_rows(&self) -> usize {
        self.small(At::PanelTileRows) as usize
    }

    pub const fn tasks_also_most(&self) -> usize {
        self.small(At::TasksAlsoMost) as usize
    }

    pub const fn goals_keys_shown(&self) -> usize {
        self.small(At::GoalsKeysShown) as usize
    }

    pub const fn goals_options_shown(&self) -> usize {
        self.small(At::GoalsOptionsShown) as usize
    }

    pub const fn goals_search_from(&self) -> usize {
        self.small(At::GoalsSearchFrom) as usize
    }
}

/// A minute of the day as `HH:MM`.
fn clock(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tuning as the file `lines` makes it, settled, with what was refused in order.
    fn read(lines: &[(&str, &str)]) -> (Tuning, Vec<(&'static str, Refusal)>) {
        let mut tuning = Tuning::default();
        let mut refused = Vec::new();
        for (key, value) in lines {
            if let Some((key, Err(refusal))) = tuning.take(key, value) {
                refused.push((key, refusal));
            }
        }
        refused.extend(tuning.settle());
        (tuning, refused)
    }

    #[test]
    fn every_key_is_named_once_and_its_default_is_in_its_range() {
        for (index, entry) in WHOLE.iter().enumerate() {
            assert!((entry.least..=entry.most).contains(&entry.default), "{}", entry.key);
            assert!(WHOLE[index + 1..].iter().all(|other| other.key != entry.key), "{}", entry.key);
            assert!(![PICTURE_RETRY, QUIET_FORM_START, QUIET_FORM_END, REPORT_EXPORT_DEFAULT, DEVICE_WINDOW_VIDEO_PRESS]
                .contains(&entry.key));
        }
        assert_eq!(COUNT, 87);
    }

    #[test]
    fn the_defaults_are_the_values_the_console_always_had() {
        let (tuning, refused) = read(&[]);
        assert!(refused.is_empty());
        assert_eq!(tuning, DEFAULT);
        let t = &DEFAULT;
        assert_eq!(t.status_every(), Duration::from_secs(3));
        assert_eq!(t.status_fresh(), Duration::from_secs(6));
        assert_eq!(t.status_minimized_every(), Duration::from_secs(30));
        assert_eq!(t.explain_too_old(), Duration::from_secs(60));
        assert_eq!((t.packs_too_old(), t.goals_too_old()), (Duration::from_secs(180), Duration::from_secs(180)));
        assert_eq!(t.pause_watch(), Duration::from_secs(600));
        assert_eq!(t.phones_review(), Duration::from_secs(60));
        assert_eq!(t.phones_write_wait(), Duration::from_secs(600));
        assert_eq!(t.start_report_tries(), 3);
        assert_eq!(t.picture_retry(), [5, 15, 30].map(Duration::from_secs));
        assert_eq!(t.picture_select_settle(), Duration::from_millis(300));
        assert_eq!((t.panel_pool_tick(), t.panel_names_every()), (Duration::from_secs(30), Duration::from_secs(600)));
        assert_eq!((t.live_view_max_fps(), t.live_view_max_edge()), (60, 1280));
        assert_eq!(t.live_view_stale(), Duration::from_secs(2));
        assert_eq!(t.live_view_reopen_most(), 3);
        assert_eq!(t.live_view_beat(), Duration::from_millis(8));
        assert_eq!((t.device_window_long_tap_ms(), t.device_window_swipe_min_px()), (500, 4.0));
        assert_eq!(t.device_window_claim_poll(), Duration::from_millis(750));
        assert_eq!(
            (t.device_window_after_input_ms(), t.device_window_renew_before_ms(), t.device_window_renew_gap_ms()),
            (500, 500, 1000),
        );
        assert_eq!(t.device_window_fresh_guard_ms(), 150);
        assert!(!t.device_window_video_press());
        assert_eq!(t.device_window_video_poll(), Duration::from_secs(5));
        assert_eq!((t.device_window_turn_wait_ms(), t.device_window_stall_wait_ms()), (2000, 2000));
        assert_eq!(t.device_window_stall_presses(), 3);
        assert_eq!((t.io_slow(), t.io_edit()), (Duration::from_secs(20), Duration::from_secs(20)));
        assert_eq!(t.shutdown_busy_tries(), 5);
        assert_eq!(t.shutdown_busy_wait(), Duration::from_secs(1));
        assert_eq!(t.add_lab_help(), Duration::from_secs(120));
        assert_eq!((t.ledger_fill_windows(), t.ledger_burst_min(), t.ledger_burst_gap_ms()), (16, 3, 120_000));
        assert_eq!(t.ledger_offline_open(), Duration::from_secs(60));
        assert_eq!((t.hold_to_confirm_ms(), t.dropdown_rows()), (800, 8));
        assert_eq!((t.quiet_form_start(), t.quiet_form_end()), ("23:00".to_owned(), "07:00".to_owned()));
        assert_eq!(EXPORT_WORDS[t.report_export_index() as usize], "24h");
        assert_eq!((t.backdrop_max_bytes(), t.backdrop_max_side_px()), (40 * 1024 * 1024, 2560));
        assert_eq!((t.panel_tile_rows(), t.tasks_also_most()), (3, 2));
        assert_eq!((t.goals_keys_shown(), t.goals_options_shown(), t.goals_search_from()), (100, 100, 9));
    }

    #[test]
    fn a_key_in_range_is_taken_and_one_out_of_range_or_of_the_wrong_kind_keeps_the_default() {
        let (tuning, refused) = read(&[("status_every_seconds", "10"), ("ledger_page_io_seconds", "45")]);
        assert!(refused.is_empty());
        assert_eq!((tuning.status_every(), tuning.ledger_page_io()), (Duration::from_secs(10), Duration::from_secs(45)));
        for wrong in ["0", "31", "three", "3.5", ""] {
            let (tuning, refused) = read(&[("status_every_seconds", wrong)]);
            assert_eq!(tuning.status_every(), Duration::from_secs(3), "{wrong:?}");
            assert_eq!(refused, vec![("status_every_seconds", Refusal::Range { least: 1, most: 30 })]);
        }
        // A line refused after one taken leaves the default; a key given twice takes its last.
        let (tuning, _) = read(&[("stop_wait_seconds", "9"), ("stop_wait_seconds", "99")]);
        assert_eq!(tuning.stop_wait(), Duration::from_secs(5));
        let (tuning, _) = read(&[("stop_wait_seconds", "9"), ("stop_wait_seconds", "12")]);
        assert_eq!(tuning.stop_wait(), Duration::from_secs(12));
        // Not one of these keys: not taken, and nothing said.
        assert_eq!(Tuning::default().take("install_root", "x"), None);
        // The add panel's help wait, in its range and out of it.
        let (tuning, refused) = read(&[("add_lab_help_seconds", "300")]);
        assert!(refused.is_empty());
        assert_eq!(tuning.add_lab_help(), Duration::from_secs(300));
        let (tuning, refused) = read(&[("add_lab_help_seconds", "5")]);
        assert_eq!(tuning.add_lab_help(), Duration::from_secs(120));
        assert_eq!(refused, vec![("add_lab_help_seconds", Refusal::Range { least: 15, most: 600 })]);
    }

    #[test]
    fn a_phone_binding_review_stays_open_as_long_as_the_file_says_within_its_range() {
        for (value, seconds) in [("20", 20), ("90", 90), ("600", 600)] {
            let (tuning, refused) = read(&[("phones_review_seconds", value)]);
            assert!(refused.is_empty(), "{value}");
            assert_eq!(tuning.phones_review(), Duration::from_secs(seconds));
        }
        for wrong in ["19", "601", "0", "a minute", "-5"] {
            let (tuning, refused) = read(&[("phones_review_seconds", wrong)]);
            assert_eq!(tuning.phones_review(), Duration::from_secs(60), "{wrong:?}");
            assert_eq!(refused, vec![("phones_review_seconds", Refusal::Range { least: 20, most: 600 })]);
        }
        // The read the review is of is accepted by its own key, which this one does not move.
        let (tuning, _) = read(&[("phones_review_seconds", "300")]);
        assert_eq!(tuning.status_fresh(), Duration::from_secs(6));
        assert_eq!(span(tuning.phones_review().as_secs()), Span::Minutes(5));
        assert_eq!(span(DEFAULT.phones_review().as_secs()), Span::Minutes(1));
    }

    #[test]
    fn the_wait_for_a_phone_binding_write_is_set_within_its_range() {
        for (value, seconds) in [("60", 60), ("1200", 1200), ("3600", 3600)] {
            let (tuning, refused) = read(&[("phones_write_wait_seconds", value)]);
            assert!(refused.is_empty(), "{value}");
            assert_eq!(tuning.phones_write_wait(), Duration::from_secs(seconds));
        }
        for wrong in ["59", "3601", "0", "ten minutes"] {
            let (tuning, refused) = read(&[("phones_write_wait_seconds", wrong)]);
            assert_eq!(tuning.phones_write_wait(), Duration::from_secs(600), "{wrong:?}");
            assert_eq!(refused, vec![("phones_write_wait_seconds", Refusal::Range { least: 60, most: 3600 })]);
        }
    }

    #[test]
    fn the_two_timed_reads_have_floors_and_a_value_under_one_says_why() {
        // Under the floors (10 and 120): refused, and the default is used, not the floor.
        let (tuning, refused) = read(&[("panel_pool_tick_seconds", "9"), ("panel_names_every_seconds", "119")]);
        assert_eq!(tuning.panel_pool_tick(), Duration::from_secs(30));
        assert_eq!(tuning.panel_names_every(), Duration::from_secs(600));
        assert_eq!(refused, vec![
            ("panel_pool_tick_seconds", Refusal::Floor { floor: 10, used: 30 }),
            ("panel_names_every_seconds", Refusal::Floor { floor: 120, used: 600 }),
        ]);
        // The floors themselves are taken, so they may now go below the defaults.
        let (tuning, refused) = read(&[("panel_pool_tick_seconds", "10"), ("panel_names_every_seconds", "120")]);
        assert!(refused.is_empty());
        assert_eq!((tuning.panel_pool_tick(), tuning.panel_names_every()), (Duration::from_secs(10), Duration::from_secs(120)));
        let (tuning, refused) = read(&[("panel_pool_tick_seconds", "90"), ("panel_names_every_seconds", "1200")]);
        assert!(refused.is_empty());
        assert_eq!((tuning.panel_pool_tick(), tuning.panel_names_every()), (Duration::from_secs(90), Duration::from_secs(1200)));
        // Over the most, or not a number, is out of range, not under the floor.
        let (_, refused) = read(&[("panel_pool_tick_seconds", "601"), ("panel_names_every_seconds", "soon")]);
        assert_eq!(refused, vec![
            ("panel_pool_tick_seconds", Refusal::Range { least: 10, most: 600 }),
            ("panel_names_every_seconds", Refusal::Range { least: 120, most: 3600 }),
        ]);
        // A key with no floor says a value under its least is out of range.
        let (_, refused) = read(&[("panel_every_seconds", "5")]);
        assert_eq!(refused, vec![("panel_every_seconds", Refusal::Range { least: 10, most: 600 })]);
    }

    #[test]
    fn a_key_that_follows_another_takes_it_unless_named_and_refuses_a_line_out_of_step() {
        let (tuning, refused) = read(&[("status_every_seconds", "10")]);
        assert!(refused.is_empty());
        assert_eq!(tuning.status_fresh(), Duration::from_secs(20));
        let (tuning, refused) = read(&[("status_every_seconds", "10"), ("status_fresh_seconds", "15")]);
        assert!(refused.is_empty());
        assert_eq!(tuning.status_fresh(), Duration::from_secs(15));
        let (tuning, refused) = read(&[("status_fresh_seconds", "3")]);
        assert_eq!(refused, vec![("status_fresh_seconds", Refusal::Above { of: "status_every_seconds", other: 3 })]);
        assert_eq!(tuning.status_fresh(), Duration::from_secs(6));
        // The too-old marks: at least a few of their reads' times, the default when that is more.
        let (tuning, refused) = read(&[("explain_every_seconds", "20"), ("packs_every_seconds", "120")]);
        assert!(refused.is_empty());
        assert_eq!((tuning.explain_too_old(), tuning.packs_too_old()), (Duration::from_secs(60), Duration::from_secs(360)));
        assert_eq!(tuning.goals_too_old(), Duration::from_secs(180));
        let (tuning, refused) = read(&[("goals_every_seconds", "100"), ("goals_too_old_seconds", "200")]);
        assert_eq!(refused, vec![("goals_too_old_seconds", Refusal::Times { of: "goals_every_seconds", times: 3, other: 100 })]);
        assert_eq!(tuning.goals_too_old(), Duration::from_secs(300));
        let (tuning, refused) = read(&[("explain_too_old_seconds", "30")]);
        assert!(refused.is_empty());
        assert_eq!(tuning.explain_too_old(), Duration::from_secs(30));
        // The edit's wait follows the slow lane's unless named.
        let (tuning, _) = read(&[("io_slow_seconds", "40")]);
        assert_eq!((tuning.io_slow(), tuning.io_edit()), (Duration::from_secs(40), Duration::from_secs(40)));
        let (tuning, _) = read(&[("io_slow_seconds", "40"), ("io_edit_seconds", "10")]);
        assert_eq!(tuning.io_edit(), Duration::from_secs(10));
    }

    #[test]
    fn the_picture_retries_are_three_whole_numbers_none_less_than_the_one_before() {
        let (tuning, refused) = read(&[(PICTURE_RETRY, "[2, 2, 60]")]);
        assert!(refused.is_empty());
        assert_eq!(tuning.picture_retry(), [2, 2, 60].map(Duration::from_secs));
        let (tuning, _) = read(&[(PICTURE_RETRY, "[1,10,20,]")]);
        assert_eq!(tuning.picture_retry(), [1, 10, 20].map(Duration::from_secs));
        for wrong in ["[30, 15, 5]", "[5, 15]", "[5, 15, 30, 60]", "[0, 15, 30]", "[5, 15, 601]", "5, 15, 30", "[a, b, c]", "[]"] {
            let (tuning, refused) = read(&[(PICTURE_RETRY, wrong)]);
            assert_eq!(tuning.picture_retry(), [5, 15, 30].map(Duration::from_secs), "{wrong:?}");
            assert_eq!(refused, vec![(PICTURE_RETRY, Refusal::Steps { least: 1, most: 600 })], "{wrong:?}");
        }
    }

    #[test]
    fn the_quiet_form_takes_a_time_of_day_and_the_export_row_one_of_its_reaches() {
        let (tuning, refused) = read(&[(QUIET_FORM_START, "22:30"), (QUIET_FORM_END, "6：05"), (REPORT_EXPORT_DEFAULT, "168h")]);
        assert!(refused.is_empty());
        assert_eq!((tuning.quiet_form_start(), tuning.quiet_form_end()), ("22:30".to_owned(), "06:05".to_owned()));
        assert_eq!(tuning.report_export_index(), 2);
        for wrong in ["24:00", "7:5", "7", "07:60", "seven", "007:00"] {
            let (tuning, refused) = read(&[(QUIET_FORM_START, wrong)]);
            assert_eq!(tuning.quiet_form_start(), "23:00", "{wrong:?}");
            assert_eq!(refused, vec![(QUIET_FORM_START, Refusal::Clock)], "{wrong:?}");
        }
        let (tuning, refused) = read(&[(REPORT_EXPORT_DEFAULT, "2h")]);
        assert_eq!(tuning.report_export_index(), 1);
        assert_eq!(refused, vec![(REPORT_EXPORT_DEFAULT, Refusal::Word { words: EXPORT_WORDS })]);
    }

    #[test]
    fn control_on_the_live_video_is_on_only_when_the_file_says_on() {
        let (tuning, refused) = read(&[(DEVICE_WINDOW_VIDEO_PRESS, "on")]);
        assert!(refused.is_empty());
        assert!(tuning.device_window_video_press());
        let (tuning, refused) = read(&[(DEVICE_WINDOW_VIDEO_PRESS, "on"), (DEVICE_WINDOW_VIDEO_PRESS, "off")]);
        assert!(refused.is_empty());
        assert!(!tuning.device_window_video_press());
        // A word not understood leaves it off, even after a line that turned it on.
        for wrong in ["yes", "true", "1", "On", ""] {
            let (tuning, refused) = read(&[(DEVICE_WINDOW_VIDEO_PRESS, "on"), (DEVICE_WINDOW_VIDEO_PRESS, wrong)]);
            assert!(!tuning.device_window_video_press(), "{wrong:?}");
            assert_eq!(refused, vec![(DEVICE_WINDOW_VIDEO_PRESS, Refusal::Word { words: SWITCH_WORDS })], "{wrong:?}");
        }
        // Its numbers, in their ranges and out of them.
        let (tuning, refused) = read(&[
            ("device_window_video_poll_seconds", "2"),
            ("device_window_turn_wait_ms", "500"),
            ("device_window_stall_wait_ms", "10000"),
            ("device_window_stall_presses", "10"),
        ]);
        assert!(refused.is_empty());
        assert_eq!(tuning.device_window_video_poll(), Duration::from_secs(2));
        assert_eq!((tuning.device_window_turn_wait_ms(), tuning.device_window_stall_wait_ms()), (500, 10_000));
        assert_eq!(tuning.device_window_stall_presses(), 10);
        let (tuning, refused) = read(&[("device_window_video_poll_seconds", "1"), ("device_window_turn_wait_ms", "2001")]);
        assert_eq!(tuning.device_window_video_poll(), Duration::from_secs(5));
        assert_eq!(tuning.device_window_turn_wait_ms(), 2000);
        assert_eq!(refused, vec![
            ("device_window_video_poll_seconds", Refusal::Range { least: 2, most: 60 }),
            ("device_window_turn_wait_ms", Refusal::Range { least: 500, most: 2000 }),
        ]);
    }

    #[test]
    fn the_ledger_windows_busy_line_bounds_follow_the_values_read() {
        let bounds = DEFAULT.ledger_bounds();
        assert_eq!(
            (bounds.online_page, bounds.offline_page, bounds.offline_open, bounds.online_open, bounds.bindings),
            (161, 30, 90, 115, 30),
        );
        let (tuning, _) = read(&[
            ("ledger_page_io_seconds", "10"),
            ("ledger_page_retry_ms", "1500"),
            ("ledger_offline_open_seconds", "120"),
            ("ledger_offline_read_seconds", "45"),
            ("ledger_facts_read_seconds", "20"),
        ]);
        let bounds = tuning.ledger_bounds();
        assert_eq!(
            (bounds.online_page, bounds.offline_page, bounds.offline_open, bounds.online_open, bounds.bindings),
            (82, 45, 140, 85, 45),
        );
        let (tuning, _) = read(&[("ledger_page_retry_ms", "0")]);
        assert_eq!(tuning.ledger_bounds().online_page, 160);
    }

    #[test]
    fn a_span_of_whole_minutes_counts_minutes_and_any_other_seconds() {
        assert_eq!(span(60), Span::Minutes(1));
        assert_eq!(span(120), Span::Minutes(2));
        assert_eq!(span(90), Span::Seconds(90));
        assert_eq!(span(30), Span::Seconds(30));
        assert_eq!(span(10), Span::Seconds(10));
    }

    #[test]
    fn the_live_views_beat_is_half_a_frame_at_its_cap() {
        for (fps, beat) in [("60", 8), ("30", 16), ("25", 20), ("1", 500)] {
            let (tuning, _) = read(&[("live_view_max_fps", fps)]);
            assert_eq!(tuning.live_view_beat(), Duration::from_millis(beat), "{fps}");
        }
    }
}
