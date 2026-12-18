// SPDX-License-Identifier: GPL-3.0-only
//! Where an effect intent's input lands on its frame (UI-PT1). The effect intent keeps the input
//! the package asked for in base pixels, while its `frame_extent`, the frame and the recognition's
//! boxes are the device frame's (Runtime 945727d4 `contracts/display-adapter.md:458-464`). The map
//! between the two is the one of the run's `task.geometry_observed` record in effect, looked up as
//! `actingledger task-evidence` looks it up, and the input goes on the device frame through the
//! one function that reading pairs inputs by, `ledger-forensics` `input_as_sent` (Workflow #392
//! DA-2b-R; Runtime e40c7a78 `crates/ledger-forensics/src/input_pairing.rs:121-168`, `lib.rs:49`). It builds the map again from the whole record, under the rule
//! the record declares (its `scale_by`, `scale_area` and `anchor_area`, and the insets its frame
//! carried when the rule measures on the safe area), and converts the input as the host sends it.
//! So a translated frame (a special resolution under the game's or the instance's layout) gets
//! its points too. Nothing here converts a coordinate by itself; the one map built here, for the
//! boxes below, is built as that function builds it.
//!
//! The boxes the input's points were drawn in, its sampling evidence, come with the effect intent
//! on a page asked `with_sampling` (Workflow #392, `runtime-client` 22, Runtime v0.12.137
//! `crates/actingcommand-contract/src/runtime.rs:3778-3785`, `event/payload.rs:14252, 14258`): the
//! console asks for them offline always and online of a Runtime whose manifest declares 22 or later
//! (`acui-source` `SAMPLING_REVISION`), and the input is converted with them, as the host sent it:
//! a point drawn in a box takes the box's zones (DA-2b-B), and, when its pixel rounds outside the
//! box's device box, that box's nearest pixel (DA-NEAREST); a box with no whole device pixel takes
//! the one holding its centre (DA-2b-B fix round 1). An effect intent without them (one of an
//! earlier Runtime's page, or recorded without evidence) is converted without its boxes: each point
//! takes the zone of its own place and is bound by the frame alone. Then the console may draw a
//! point one device pixel from where the host sent it (near a third line, on a box's edge, or in a
//! 1x1 box under a factor that is not whole) and, where a box crosses a third line so that its
//! centre lies in another zone than the point, by the room a translation leaves between those
//! zones: 1 column on a 1334x750 frame by height, but 140 on a 1560x720.
//!
//! Workflow #522 S4c (`ledger` 17; Runtime c2f26434 `contracts/display-adapter.md` section 10,
//! "Found boxes" and "Records", `contracts/component-interfaces.md`, the `ledger` 17 row): a
//! sampling region may carry `display_anchor`, the anchor of the recognition target its input
//! follows. On a translated frame such a box is placed, and the points drawn in it move, in that
//! anchor's zones alone, strictly (a box not wholly inside the scale frame is `outside_frame`, and
//! nothing is sent); without one, by the zones of its centre, as before. `input_as_sent` reads
//! each box with its anchor through the display adapter's `sampled_input_boxes` (Runtime c2f26434
//! `crates/ledger-forensics/src/input_pairing.rs:276-282`), so the points take it with nothing
//! here. The boxes themselves are drawn too (`drawn_boxes`): read by that same function, each with
//! its anchor, and placed by the adapter's own `map_input_box`, the bound the product holds the
//! points drawn in it to, on the map in effect built again from the record as `input_as_sent`
//! builds it (`map_in_effect`).

use std::collections::BTreeMap;

use acui_rows::{
    code, CaptureExtent, DisplayArea, DisplayScaleBy, InputAction, InputSamplingEvidence,
    ProjectedEvent, TaskGeometryObservation, TaskSemanticFact,
};
use actingcommand_display_adapter::{
    sampled_input_boxes, DisplayMap, DisplayObservation, DisplayRule, Rect, Scale,
};
use actingcommand_ledger_forensics::{input_as_sent, SentInput};

use crate::task_fact;

/// What the console draws of an effect intent's input on its device frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawnInput {
    /// The input as asked: no frame size, no map in effect, or a map that is the plain identity,
    /// under which base and device are one space.
    AsAsked,
    /// The input as the product sends it, in device-frame pixels.
    Converted(InputAction),
    /// An input the product refuses under the map in effect, or a map that does not build again
    /// from the record (a frame not of the base's shape within a pixel without a rule, a turned
    /// frame, a frame smaller than the base; a point outside the frame): it pairs with nothing,
    /// and none of its points is drawn.
    NotConverted,
}

/// `action`, an effect intent's input in base pixels, as the console draws it on the effect
/// intent's device frame (`frame_extent`) under `recorded`, the run's geometry record in effect
/// (`RunMaps::in_effect`): the product's `input_as_sent`, with the boxes its points were drawn in
/// (`sampling`) when the page brought them (module documentation).
pub fn drawn_input(
    action: &InputAction,
    sampling: Option<&InputSamplingEvidence>,
    frame_extent: Option<CaptureExtent>,
    recorded: Option<&TaskGeometryObservation>,
) -> DrawnInput {
    match input_as_sent(action, sampling, frame_extent, recorded) {
        SentInput::AsAsked => DrawnInput::AsAsked,
        SentInput::Converted(device) => DrawnInput::Converted(device),
        SentInput::Refused => DrawnInput::NotConverted,
    }
}

/// One box an effect intent's points were drawn in (one of its sampling regions, in base pixels),
/// as the console draws it on the effect intent's device frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawnBox {
    /// The box as recorded: base and device are one space (as `DrawnInput::AsAsked`).
    AsAsked(Rect),
    /// The box in device-frame pixels where the product placed it, rounded inward: by the zones
    /// of the anchor its region carries, else as every input box is placed.
    Placed(Rect),
    /// A box the product does not place under the map in effect (an anchored one not wholly
    /// inside the scale frame, `outside_frame`), or a map that does not build again from the
    /// record: not drawn.
    NotPlaced,
}

impl DrawnBox {
    /// The box drawn, in device-frame pixels, when one is.
    pub fn drawn(self) -> Option<Rect> {
        match self {
            Self::AsAsked(rect) | Self::Placed(rect) => Some(rect),
            Self::NotPlaced => None,
        }
    }
}

/// Workflow #522 S4c: the boxes `sampling` names, in its order, as the console draws them on the
/// effect intent's device frame (`frame_extent`) under `recorded`, the run's geometry record in
/// effect: each read with its anchor by the display adapter's `sampled_input_boxes`, as the host's
/// exit and `input_as_sent` read them, and placed by its `map_input_box` (module documentation).
/// Without sampling, none.
pub fn drawn_boxes(
    sampling: Option<&InputSamplingEvidence>,
    frame_extent: Option<CaptureExtent>,
    recorded: Option<&TaskGeometryObservation>,
) -> Vec<DrawnBox> {
    let (boxes, anchors) = sampled_input_boxes(sampling);
    match map_in_effect(frame_extent, recorded) {
        MapInEffect::Identity => boxes.into_iter().map(DrawnBox::AsAsked).collect(),
        MapInEffect::Unbuilt => vec![DrawnBox::NotPlaced; boxes.len()],
        MapInEffect::Map(map) => boxes
            .into_iter()
            .zip(anchors)
            .map(|(rect, anchor)| {
                map.map_input_box(rect, anchor).map_or(DrawnBox::NotPlaced, DrawnBox::Placed)
            })
            .collect(),
    }
}

/// The map an effect intent's input was sent under, as `input_as_sent` takes it.
enum MapInEffect {
    /// No frame size, no map in effect, or a map that is the plain identity.
    Identity,
    /// The map, not the plain identity.
    Map(DisplayMap),
    /// A record whose map does not build again.
    Unbuilt,
}

/// The map in effect for an effect intent of device frame `frame_extent` under `recorded`, built
/// again exactly as `input_as_sent` builds it (Runtime c2f26434
/// `crates/ledger-forensics/src/input_pairing.rs:229-275`, the same lines unchanged at 981220b8,
/// whose change to that file is a test appended after line 923): the record's base on that frame;
/// under a declared rule (`declared`, the game's or the instance's) with its `scale_by`, `scale_area`
/// (the screen when it names none) and `anchor_area`, and the factor a rule by `factor` gave
/// (`scale_num / scale_den`); for a rule that measures on the safe area, with the insets the
/// record's frame carried, as its producer recorded them.
fn map_in_effect(
    frame_extent: Option<CaptureExtent>,
    recorded: Option<&TaskGeometryObservation>,
) -> MapInEffect {
    let (Some(frame), Some(display_map)) =
        (frame_extent, recorded.and_then(|record| record.display_map.as_ref()))
    else {
        return MapInEffect::Identity;
    };
    let factor = if display_map.scale_by == DisplayScaleBy::Factor {
        Scale::from_fraction(display_map.scale_num, display_map.scale_den)
    } else {
        None
    };
    let rule = display_map.declared.then_some(DisplayRule {
        scale_by: display_map.scale_by,
        scale_area: display_map.scale_area.unwrap_or(DisplayArea::Screen),
        anchor_area: display_map.anchor_area,
        factor,
    });
    let safe_area = display_map.declared
        && (display_map.scale_area == Some(DisplayArea::SafeArea)
            || display_map.anchor_area == DisplayArea::SafeArea);
    let insets = recorded
        .and_then(|record| record.frame.as_ref())
        .and_then(|seen| DisplayObservation::of_frame(frame, &seen.producer).insets);
    let observation = DisplayObservation {
        frame,
        display: frame,
        rotation: None,
        crop: None,
        insets: if safe_area { insets } else { None },
    };
    let built = CaptureExtent::new(display_map.base_width, display_map.base_height)
        .and_then(|base| DisplayMap::build(base, observation, rule).ok());
    match built {
        None => MapInEffect::Unbuilt,
        Some(map) if map.is_plain_identity() => MapInEffect::Identity,
        Some(map) => MapInEffect::Map(map),
    }
}

/// The geometry record in effect for an effect intent, as far as the records read of its run say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InEffect<'a> {
    /// The run's last `task.geometry_observed` record before it, which names a map.
    Map(&'a TaskGeometryObservation),
    /// The plain identity: that record names no map, or the run has no such record before it.
    Identity,
    /// Not known: the run's records are not read up to the effect intent, or not read whole.
    Unknown,
}

/// The `task.geometry_observed` records read of some runs, by run (its id as `code` writes it):
/// each record, whole, at its position (the map it names and the frame whose insets a safe-area
/// rule's map takes), and up to where every record of the run is among them.
#[derive(Debug, Clone, Default)]
pub struct RunMaps {
    runs: BTreeMap<String, RunRecords>,
}

#[derive(Debug, Clone, Default)]
struct RunRecords {
    records: BTreeMap<u64, TaskGeometryObservation>,
    /// Every record of the run at or below this position is in `records`: they were read from
    /// the run's start up to there.
    whole_to: Option<u64>,
}

impl RunMaps {
    /// Takes `event` in when it is a run's `task.geometry_observed` record: whether it is one.
    pub fn take(&mut self, event: &ProjectedEvent) -> bool {
        let Some(TaskSemanticFact::GeometryObserved { observation }) = task_fact(event) else {
            return false;
        };
        let Some(run) = event.links.run_id() else {
            return false;
        };
        self.add(&code(run), event.sequence, observation.as_ref().clone());
        true
    }

    /// One geometry record of `run`, at `sequence`.
    pub fn add(&mut self, run: &str, sequence: u64, record: TaskGeometryObservation) {
        self.runs.entry(run.to_owned()).or_default().records.insert(sequence, record);
    }

    /// Every record of `run` at or below `position` has been taken in: a read of them from the
    /// run's start up to there came back whole.
    pub fn read_to(&mut self, run: &str, position: u64) {
        let records = self.runs.entry(run.to_owned()).or_default();
        records.whole_to = records.whole_to.max(Some(position));
    }

    /// Up to where every record of `run` is known, if it is.
    pub fn whole_to(&self, run: &str) -> Option<u64> {
        self.runs.get(run)?.whole_to
    }

    /// Takes in what `other` read: its records, and how far each of its runs was read whole.
    pub fn absorb(&mut self, other: RunMaps) {
        for (run, theirs) in other.runs {
            let ours = self.runs.entry(run).or_default();
            ours.records.extend(theirs.records);
            ours.whole_to = ours.whole_to.max(theirs.whole_to);
        }
    }

    /// `page`, the records of a page read whole that holds every geometry record after `after`
    /// up to `snapshot`: each run known up to `after` at least takes the page's records of it in
    /// and is known up to `snapshot`. Its records of the other runs are not kept: what came
    /// before them is not known, so no lookup could use them.
    pub fn follow(&mut self, page: &RunMaps, after: u64, snapshot: u64) {
        for (run, ours) in &mut self.runs {
            if !ours.whole_to.is_some_and(|to| to >= after) {
                continue;
            }
            if let Some(theirs) = page.runs.get(run) {
                ours.records
                    .extend(theirs.records.iter().map(|(sequence, record)| (*sequence, record.clone())));
            }
            ours.whole_to = ours.whole_to.max(Some(snapshot));
        }
    }

    /// The record in effect for an effect intent of `run` at `effect`, its position: the run's
    /// last geometry record before it, as `RunDisplayMaps::in_effect` takes it (Runtime e40c7a78
    /// `crates/ledger-forensics/src/input_pairing.rs:78-119`), and the plain identity when that
    /// record names no map, never one further back. Known only once every record of the run before
    /// the effect intent is.
    pub fn in_effect(&self, run: &str, effect: u64) -> InEffect<'_> {
        let Some(records) = self.runs.get(run) else {
            return InEffect::Unknown;
        };
        if !records.whole_to.is_some_and(|to| to.saturating_add(1) >= effect) {
            return InEffect::Unknown;
        }
        match records.records.range(..effect).next_back() {
            Some((_, record)) if record.display_map.is_some() => InEffect::Map(record),
            Some(_) | None => InEffect::Identity,
        }
    }

    /// How many runs this holds anything of.
    pub fn run_count(&self) -> usize {
        self.runs.len()
    }

    /// Keeps only the runs `keep` says, by their ids as `code` writes them.
    pub fn retain(&mut self, mut keep: impl FnMut(&str) -> bool) {
        self.runs.retain(|run, _| keep(run));
    }
}

#[cfg(test)]
mod tests {
    //! The contract's examples at the console's pure level (`contracts/display-adapter.md`
    //! sections 10 and 13; Runtime c2f26434 `crates/ledger-forensics/src/input_pairing.rs:286-925`,
    //! where an input whose regions carry no anchor converts as it did before S4c, so every case
    //! below without one keeps its points). Every expected device point is worked out by hand from
    //! the rounding table (`round_half_up(v · s)`) and, under a translation, the zones and their
    //! offsets, and every box from its edges rounded inward (`⌈left · s⌉` to `⌊right · s⌋`), never
    //! by the code under test.

    use super::*;
    use crate::frame_group::points;
    use acui_rows::{
        DisplayAnchor, DisplayMapKind, InputPathPoint, InputSamplingRegion,
        TaskGeometryConclusion, TaskGeometryDisplayMap, TaskGeometryPhase,
    };

    /// `drawn_input` of an effect intent whose page brought no boxes.
    fn drawn(
        action: &InputAction,
        frame_extent: Option<CaptureExtent>,
        recorded: Option<&TaskGeometryObservation>,
    ) -> DrawnInput {
        drawn_input(action, None, frame_extent, recorded)
    }

    /// An effect intent's sampling evidence: one draw in each of `regions`, as the Runtime's own
    /// tests make it (c2f26434 `crates/ledger-forensics/src/input_pairing.rs:393-406`).
    fn sampling(regions: &[(i32, i32, i32, i32)]) -> InputSamplingEvidence {
        InputSamplingEvidence::new(
            7,
            regions
                .iter()
                .map(|(x, y, width, height)| {
                    InputSamplingRegion::new(*x, *y, *width, *height).expect("a sampling region")
                })
                .collect(),
        )
        .expect("sampling evidence")
    }

    fn extent(width: u32, height: u32) -> CaptureExtent {
        CaptureExtent::new(width, height).expect("a test extent has two positive sides")
    }

    /// A run's geometry record naming `display_map`, with nothing else a map is built from: no
    /// frame, so no insets.
    fn geometry(display_map: Option<TaskGeometryDisplayMap>) -> TaskGeometryObservation {
        TaskGeometryObservation {
            phase: TaskGeometryPhase::Initial,
            frame: None,
            observation: None,
            conclusion: TaskGeometryConclusion::Pass,
            trigger: None,
            original_failure: None,
            unavailable: None,
            display_map,
        }
    }

    /// The `display_map` a geometry record names for an undeclared pure scale `num / den` of a
    /// `base` package.
    fn scale_record(base: (u32, u32), num: u32, den: u32) -> TaskGeometryObservation {
        geometry(Some(TaskGeometryDisplayMap {
            kind: DisplayMapKind::Scale,
            scale_num: num,
            scale_den: den,
            scale_width: base.0,
            scale_height: base.1,
            base_width: base.0,
            base_height: base.1,
            scale_by: DisplayScaleBy::Width,
            scale_area: Some(DisplayArea::Screen),
            anchor_area: DisplayArea::Screen,
            insets_source: None,
            declared: false,
        }))
    }

    /// The record of a 1280x720 package's run on a frame its declared rule, by height on the
    /// screen with the anchors on the screen, maps by `num / den` onto a scale space of `scale`:
    /// a translation when that space is wider than the base.
    fn by_height(num: u32, den: u32, scale: (u32, u32), declared: bool) -> TaskGeometryObservation {
        geometry(Some(TaskGeometryDisplayMap {
            kind: DisplayMapKind::Translate,
            scale_num: num,
            scale_den: den,
            scale_width: scale.0,
            scale_height: scale.1,
            base_width: 1280,
            base_height: 720,
            scale_by: DisplayScaleBy::Height,
            scale_area: Some(DisplayArea::Screen),
            anchor_area: DisplayArea::Screen,
            insets_source: None,
            declared,
        }))
    }

    fn tap(x: i32, y: i32) -> InputAction {
        InputAction::Tap { x, y }
    }

    fn swipe(x1: i32, y1: i32, x2: i32, y2: i32) -> InputAction {
        InputAction::Swipe { x1, y1, x2, y2, duration_ms: 300 }
    }

    /// The kernel's vertical-brake drag from the press to the corner, its brake of 100 straight
    /// above the corner, with the interface's times and slopes.
    fn vertical(x1: i32, y1: i32, x2: i32, y2: i32) -> InputAction {
        InputAction::SingleTouchDragWithVerticalBrakeV1 {
            x1,
            y1,
            x2,
            y2,
            x3: x2,
            y3: y2 - 100,
            horizontal_duration_ms: 200,
            corner_hold_ms: 150,
            brake_distance_px: 100,
            brake_duration_ms: 200,
            slope_in: 2,
            slope_out: 0,
        }
    }

    /// A drag with a pause and a brake through the press, the corner and the brake's end: drag
    /// 200 ms, pause 150 ms, brake 200 ms.
    fn paused((x1, y1): (i32, i32), (x2, y2): (i32, i32), (x3, y3): (i32, i32)) -> InputAction {
        InputAction::SingleTouchDragWithPauseAndBrakeV1 {
            x1,
            y1,
            x2,
            y2,
            drag_duration_ms: 200,
            pause_ms: 150,
            x3,
            y3,
            brake_duration_ms: 200,
        }
    }

    /// The path drag in the box (2, 2, 12, 6) through (3, 3) and (13, 7), its one segment 600 ms
    /// and its corner hold 40 ms, every coordinate `k` times.
    fn path(k: i32) -> InputAction {
        InputAction::SingleTouchPathDragV1 {
            box_x: 2 * k,
            box_y: 2 * k,
            box_width: 12 * k,
            box_height: 6 * k,
            points: vec![
                InputPathPoint { x: 3 * k, y: 3 * k },
                InputPathPoint { x: 13 * k, y: 7 * k },
            ],
            segment_duration_ms: vec![600],
            corner_hold_ms: 40,
        }
    }

    /// At s = 2 (16x9 on 32x18) the tap (5, 3) is drawn at (10, 6), and the swipe (1, 5) →
    /// (11, 5) at (2, 10) → (22, 10), its 300 ms kept; at s = 3/2 (1280x720 on 1920x1080) the
    /// tap (1, 0) at (2, 0), `round_half_up(1.5)` = 2.
    #[test]
    fn a_scaled_input_is_drawn_where_the_product_sends_it() {
        let double = scale_record((16, 9), 2, 1);
        let device = Some(extent(32, 18));
        assert_eq!(
            drawn(&tap(5, 3), device, Some(&double)),
            DrawnInput::Converted(tap(10, 6))
        );
        let swiped = drawn(&swipe(1, 5, 11, 5), device, Some(&double));
        assert_eq!(swiped, DrawnInput::Converted(swipe(2, 10, 22, 10)));
        let DrawnInput::Converted(sent) = swiped else {
            unreachable!("asserted converted above");
        };
        assert_eq!(points(&sent), vec![(2.0, 10.0), (22.0, 10.0)]);
        assert_eq!(
            drawn(&tap(1, 0), Some(extent(1920, 1080)), Some(&scale_record((1280, 720), 3, 2))),
            DrawnInput::Converted(tap(2, 0))
        );
    }

    /// Workflow #392 DA-NEAREST: at s = 5/4 (16x12 on 20x15) the tap (6, 5) is drawn at (8, 6),
    /// `round_half_up(7.5)` = 8 and `round_half_up(6.25)` = 6; the tap (1, 0) at (1, 0),
    /// `round_half_up(1.25)` = 1.
    #[test]
    fn a_scale_whose_double_is_not_whole_is_drawn_where_the_product_sends_it() {
        let quarters = scale_record((16, 12), 5, 4);
        let device = Some(extent(20, 15));
        assert_eq!(
            drawn(&tap(6, 5), device, Some(&quarters)),
            DrawnInput::Converted(tap(8, 6))
        );
        assert_eq!(
            drawn(&tap(1, 0), device, Some(&quarters)),
            DrawnInput::Converted(tap(1, 0))
        );
    }

    /// Workflow #479 F-3b, a record without a declared rule: on a 1280x720 base a 1334x750
    /// display is the base scaled by 667/640 across and 25/24 down. The tap (640, 360) is drawn at
    /// (667, 375), both exact; the base's far corner (1279, 719) at (1333, 749),
    /// 1279 · 667/640 = 1332.96 and 719 · 25/24 = 748.96 up.
    #[test]
    fn a_1334x750_display_on_a_1280x720_base_is_drawn_by_two_factors() {
        let record = scale_record((1280, 720), 667, 640);
        let device = Some(extent(1334, 750));
        assert_eq!(
            drawn(&tap(640, 360), device, Some(&record)),
            DrawnInput::Converted(tap(667, 375))
        );
        assert_eq!(
            drawn(&tap(1279, 719), device, Some(&record)),
            DrawnInput::Converted(tap(1333, 749))
        );
    }

    /// As above, a 1366x768 display on a 1280x720 base, 683/640 across and 16/15 down: the tap
    /// (640, 360) is drawn at (683, 384), both exact; (1279, 719) at (1365, 767),
    /// 1279 · 683/640 = 1364.93 and 719 · 16/15 = 766.93 up.
    #[test]
    fn a_1366x768_display_on_a_1280x720_base_is_drawn_by_two_factors() {
        let record = scale_record((1280, 720), 683, 640);
        let device = Some(extent(1366, 768));
        assert_eq!(
            drawn(&tap(640, 360), device, Some(&record)),
            DrawnInput::Converted(tap(683, 384))
        );
        assert_eq!(
            drawn(&tap(1279, 719), device, Some(&record)),
            DrawnInput::Converted(tap(1365, 767))
        );
    }

    /// Workflow #392 DA-2b-B: a 1334x750 frame under the rule by height on the screen. s = 25/24;
    /// the scale space is `round_half_up(1334 · 24/25)` = 1281 by 720, one column more than the
    /// base, so the start zone keeps its place, the middle moves by `1 div 2` = 0 and the end by 1
    /// (zones by thirds: `3v < 1280` the start, `3v > 2560` the end; Runtime 389fb65c
    /// `crates/display-adapter/src/lib.rs:186-196, 473-478, 1706-1714`). The first three are
    /// what the phone instance recorded on 2026-12-03, each in its own 1x1 or wider box, whose
    /// zone and centre pixel give the same points:
    /// - (22, 234), start: 22 · 25/24 = 22.92 and 234 · 25/24 = 243.75, so (23, 244);
    /// - (466, 283), middle: 485.42 and 294.79, so (485, 295);
    /// - (1229, 24), end, 1230 in the scale space: 1281.25 and 25, so (1281, 25);
    /// - (640, 360), middle: 666.67 and 375, so (667, 375);
    /// - (1270, 700), end, 1271: 1324.46 and 729.17, so (1324, 729).
    #[test]
    fn a_translated_1334x750_frame_is_drawn_zone_by_zone() {
        let record = by_height(25, 24, (1281, 720), true);
        let device = Some(extent(1334, 750));
        for ((x, y), (dx, dy)) in [
            ((22, 234), (23, 244)),
            ((466, 283), (485, 295)),
            ((1229, 24), (1281, 25)),
            ((640, 360), (667, 375)),
            ((1270, 700), (1324, 729)),
        ] {
            assert_eq!(
                drawn(&tap(x, y), device, Some(&record)),
                DrawnInput::Converted(tap(dx, dy)),
                "({x}, {y})"
            );
        }
    }

    /// As above on a 1560x720 frame: s = 1, a scale space of 1560 by 720, 280 columns more than
    /// the base, so the middle moves by 140 and the end by 280: (100, 100) stays, (640, 360) goes
    /// to (780, 360) and (1200, 700) to (1480, 700). The same frame under a record that declares
    /// no rule builds no map (not of the base's shape within a pixel, `layout_undeclared`): no
    /// point.
    #[test]
    fn a_translated_1560x720_frame_is_drawn_zone_by_zone() {
        let device = Some(extent(1560, 720));
        let declared = by_height(1, 1, (1560, 720), true);
        for ((x, y), (dx, dy)) in [((100, 100), (100, 100)), ((640, 360), (780, 360)), ((1200, 700), (1480, 700))] {
            assert_eq!(
                drawn(&tap(x, y), device, Some(&declared)),
                DrawnInput::Converted(tap(dx, dy)),
                "({x}, {y})"
            );
        }
        let undeclared = by_height(1, 1, (1560, 720), false);
        assert_eq!(drawn(&tap(640, 360), device, Some(&undeclared)), DrawnInput::NotConverted);
    }

    /// Workflow #392 (`runtime-client` 22): with its boxes the input is drawn as the host sent it,
    /// the Runtime's own cases on 1560x720 under the rule by height (c2f26434
    /// `crates/ledger-forensics/src/input_pairing.rs:751-818`). (440, 320) drawn in
    /// (420, 300, 40, 40), whose centre 440 is in the middle third, goes to (580, 320). The tap
    /// (500, 320) drawn in (100, 300, 40, 40) lies outside its box: nothing is sent, and no point is
    /// drawn; without the box the same tap takes the zone of its own place, the middle
    /// (3 · 500 = 1500, between 1280 and 2560), and is drawn at (640, 320), moved by 140. The boxes
    /// are drawn where the product placed them, at s = 1 their own size: (420, 300, 40, 40) with its
    /// centre, moved by 140, at (560, 300, 40, 40); (100, 300, 40, 40), in the first third, where it
    /// was, though no point is drawn in it.
    #[test]
    fn an_input_with_its_boxes_is_drawn_as_the_host_sent_it() {
        let device = Some(extent(1560, 720));
        let declared = by_height(1, 1, (1560, 720), true);
        let middle = sampling(&[(420, 300, 40, 40)]);
        let first = sampling(&[(100, 300, 40, 40)]);
        assert_eq!(
            drawn_input(&tap(440, 320), Some(&middle), device, Some(&declared)),
            DrawnInput::Converted(tap(580, 320))
        );
        assert_eq!(
            drawn_input(&tap(500, 320), Some(&first), device, Some(&declared)),
            DrawnInput::NotConverted
        );
        assert_eq!(drawn(&tap(500, 320), device, Some(&declared)), DrawnInput::Converted(tap(640, 320)));
        assert_eq!(
            drawn_boxes(Some(&middle), device, Some(&declared)),
            vec![DrawnBox::Placed(Rect::new(560, 300, 40, 40))]
        );
        assert_eq!(
            drawn_boxes(Some(&first), device, Some(&declared)),
            vec![DrawnBox::Placed(Rect::new(100, 300, 40, 40))]
        );
        assert!(drawn_boxes(None, device, Some(&declared)).is_empty());
    }

    /// Workflow #522 S4c (`ledger` 17), the Runtime's own case (c2f26434
    /// `crates/ledger-forensics/src/input_pairing.rs:870-925`): a record of the factor 1734
    /// (867/500) on 2400x1080 with its anchors on the screen. The scale frame is 2400 / 1.734 =
    /// 1384.08 by 1080 / 1.734 = 622.84, so 1384x623: rooms of 104 across (the middle moved by 52,
    /// the end by 104) and -97 down (the middle by `-97 div 2` = -49). The tap (1254, 310) drawn
    /// in (1244, 300, 20, 20):
    /// - its region carrying `top` (the middle across, the start down): the box moves whole to
    ///   (1296, 300, 20, 20), on the device ⌈1296 · 1.734⌉ = ⌈2247.26⌉ = 2248 to
    ///   ⌊1316 · 1.734⌋ = ⌊2281.94⌋ = 2281 and ⌈300 · 1.734⌉ = ⌈520.2⌉ = 521 to
    ///   ⌊320 · 1.734⌋ = ⌊554.88⌋ = 554, so (2248, 521, 33, 33); the tap at (1306, 310), drawn at
    ///   (2265, 538): 2264.60 and 537.54;
    /// - without the anchor, by its centre, in the last third across (3 · 1254 > 2560) and the
    ///   middle down (3 · 310 between 720 and 1440): the box at (1348, 251, 20, 20), on the device
    ///   ⌈2337.43⌉ = 2338 to ⌊2372.11⌋ = 2372 and ⌈435.23⌉ = 436 to ⌊469.91⌋ = 469, so
    ///   (2338, 436, 34, 33); the tap at (1358, 261), drawn at (2355, 453): 2354.77 and 452.57.
    ///
    /// With no map in effect the anchored box is drawn as recorded.
    #[test]
    fn an_anchored_box_and_its_point_are_drawn_in_the_anchors_zones() {
        let device = Some(extent(2400, 1080));
        let record = geometry(Some(TaskGeometryDisplayMap {
            kind: DisplayMapKind::Translate,
            scale_num: 867,
            scale_den: 500,
            scale_width: 1384,
            scale_height: 623,
            base_width: 1280,
            base_height: 720,
            scale_by: DisplayScaleBy::Factor,
            scale_area: None,
            anchor_area: DisplayArea::Screen,
            insets_source: None,
            declared: true,
        }));
        let asked = tap(1254, 310);
        let plain = sampling(&[(1244, 300, 20, 20)]);
        let anchored = plain.clone().with_display_anchor(Some(DisplayAnchor::Top));
        assert_eq!(
            drawn_input(&asked, Some(&anchored), device, Some(&record)),
            DrawnInput::Converted(tap(2265, 538))
        );
        assert_eq!(
            drawn_boxes(Some(&anchored), device, Some(&record)),
            vec![DrawnBox::Placed(Rect::new(2248, 521, 33, 33))]
        );
        assert_eq!(
            drawn_input(&asked, Some(&plain), device, Some(&record)),
            DrawnInput::Converted(tap(2355, 453))
        );
        assert_eq!(
            drawn_boxes(Some(&plain), device, Some(&record)),
            vec![DrawnBox::Placed(Rect::new(2338, 436, 34, 33))]
        );
        assert_eq!(
            drawn_boxes(Some(&anchored), device, None),
            vec![DrawnBox::AsAsked(Rect::new(1244, 300, 20, 20))]
        );
    }

    /// What the product still refuses is not converted. On a 1280x720 base on 1334x750 without a
    /// rule the tap (1280, 0) lies outside the base and so outside the scale space
    /// (`outside_frame`), where (1279, 0) is drawn at (1333, 0); a 1300x750 frame, not of the
    /// base's shape within a pixel, builds no map without a rule (`layout_undeclared`).
    #[test]
    fn an_input_the_product_refuses_is_not_converted() {
        let record = scale_record((1280, 720), 667, 640);
        let device = Some(extent(1334, 750));
        assert_eq!(drawn(&tap(1280, 0), device, Some(&record)), DrawnInput::NotConverted);
        assert_eq!(
            drawn(&tap(1279, 0), device, Some(&record)),
            DrawnInput::Converted(tap(1333, 0))
        );
        assert_eq!(
            drawn(
                &tap(1, 0),
                Some(extent(1300, 750)),
                Some(&scale_record((1280, 720), 65, 64))
            ),
            DrawnInput::NotConverted
        );
    }

    /// At s = 3 (16x9 on 48x27) the path drag in (2, 2, 12, 6) through (3, 3) and (13, 7) is
    /// drawn as the product sends it, its box and its points three times, so its points are
    /// (9, 9) and (39, 21); as asked, its points are its own.
    #[test]
    fn a_scaled_path_drag_is_drawn_through_its_points() {
        let drawn =
            drawn(&path(1), Some(extent(48, 27)), Some(&scale_record((16, 9), 3, 1)));
        assert_eq!(drawn, DrawnInput::Converted(path(3)));
        let DrawnInput::Converted(sent) = drawn else {
            unreachable!("asserted converted above");
        };
        assert_eq!(points(&sent), vec![(9.0, 9.0), (39.0, 21.0)]);
        assert_eq!(points(&path(1)), vec![(3.0, 3.0), (13.0, 7.0)]);
    }

    /// With no record of the run, a record that names no map, no frame size, or a record whose
    /// base is the frame's own size (a map that builds as the plain identity), the tap (5, 3) is
    /// drawn as asked.
    #[test]
    fn under_the_identity_the_input_is_drawn_as_asked() {
        let double = scale_record((16, 9), 2, 1);
        assert_eq!(drawn(&tap(5, 3), Some(extent(32, 18)), None), DrawnInput::AsAsked);
        assert_eq!(
            drawn(&tap(5, 3), Some(extent(32, 18)), Some(&geometry(None))),
            DrawnInput::AsAsked
        );
        assert_eq!(drawn(&tap(5, 3), None, Some(&double)), DrawnInput::AsAsked);
        assert_eq!(drawn(&tap(5, 3), Some(extent(16, 9)), Some(&double)), DrawnInput::AsAsked);
        let mut runs = RunMaps::default();
        runs.read_to("run_a", 100);
        assert_eq!(runs.in_effect("run_a", 50), InEffect::Identity);
        runs.add("run_a", 10, geometry(None));
        assert_eq!(runs.in_effect("run_a", 50), InEffect::Identity);
        assert_eq!(points(&tap(5, 3)), vec![(5.0, 3.0)]);
    }

    /// A scaled run's vertical-brake step is drawn as the drag with a pause and a brake the
    /// product sends: at s = 2 (320x180 on 640x360) the drag (300, 150) → (20, 150) as
    /// (600, 300) → (40, 300) → (40, 100), its times 200, 150 and 200; at s = 3/2 (1280x720 on
    /// 1920x1080) the drag (201, 601) → (901, 501) as (302, 902) → (1352, 752) → (1352, 602)
    /// (301.5, 901.5, 1351.5 and 751.5 up, its brake 150).
    #[test]
    fn a_scaled_vertical_brake_step_is_drawn_as_the_drag_sent() {
        assert_eq!(
            drawn(
                &vertical(300, 150, 20, 150),
                Some(extent(640, 360)),
                Some(&scale_record((320, 180), 2, 1))
            ),
            DrawnInput::Converted(paused((600, 300), (40, 300), (40, 100)))
        );
        let braked = drawn(
            &vertical(201, 601, 901, 501),
            Some(extent(1920, 1080)),
            Some(&scale_record((1280, 720), 3, 2)),
        );
        assert_eq!(braked, DrawnInput::Converted(paused((302, 902), (1352, 752), (1352, 602))));
        let DrawnInput::Converted(sent) = braked else {
            unreachable!("asserted converted above");
        };
        assert_eq!(points(&sent), vec![(302.0, 902.0), (1352.0, 752.0), (1352.0, 602.0)]);
    }

    /// The record in effect is the run's last before the effect intent: not another run's, not one
    /// after it, and not an earlier one's when the last names no map.
    #[test]
    fn the_map_in_effect_is_the_runs_last_record_before_the_intent() {
        let double = scale_record((16, 9), 2, 1);
        let triple = scale_record((16, 9), 3, 1);
        let mut runs = RunMaps::default();
        runs.add("run_a", 10, double.clone());
        runs.add("run_a", 20, triple.clone());
        runs.add("run_a", 40, double.clone());
        runs.add("run_b", 30, double.clone());
        runs.read_to("run_a", 100);
        runs.read_to("run_b", 100);
        assert_eq!(runs.in_effect("run_a", 35), InEffect::Map(&triple));
        assert_eq!(runs.in_effect("run_a", 15), InEffect::Map(&double));
        assert_eq!(runs.in_effect("run_a", 5), InEffect::Identity);
        runs.add("run_a", 25, geometry(None));
        assert_eq!(runs.in_effect("run_a", 35), InEffect::Identity);
        assert_eq!(runs.in_effect("run_a", 50), InEffect::Map(&double));
        assert_eq!(runs.in_effect("run_c", 50), InEffect::Unknown);
    }

    /// A run whose records are not read up to the effect intent is not known there, nor is one
    /// whose read was not whole; a whole page after what is known carries a run on, and not one
    /// known only up to before it.
    #[test]
    fn a_run_not_read_up_to_the_intent_is_unknown() {
        let double = scale_record((16, 9), 2, 1);
        let mut runs = RunMaps::default();
        runs.add("run_a", 10, double.clone());
        assert_eq!(runs.in_effect("run_a", 20), InEffect::Unknown);
        runs.read_to("run_a", 50);
        assert_eq!(runs.in_effect("run_a", 51), InEffect::Map(&double));
        assert_eq!(runs.in_effect("run_a", 60), InEffect::Unknown);
        runs.read_to("run_b", 30);
        let mut page = RunMaps::default();
        page.add("run_a", 55, geometry(None));
        page.add("run_b", 55, double.clone());
        runs.follow(&page, 50, 80);
        assert_eq!(runs.in_effect("run_a", 60), InEffect::Identity);
        assert_eq!(runs.in_effect("run_b", 60), InEffect::Unknown);
        assert_eq!(runs.whole_to("run_b"), Some(30));
    }
}