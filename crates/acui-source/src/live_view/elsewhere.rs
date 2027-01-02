// SPDX-License-Identifier: GPL-3.0-only
//! A platform the surface's crate is empty on (it is Windows only): no view opens, and the
//! console keeps to its stored picture (`NotOpened::Platform`). The types are those of Windows,
//! so the caller is the same everywhere.

use std::convert::Infallible;
use std::path::Path;
use std::sync::Weak;
use std::time::Instant;

use super::{
    Beat, ControlError, ControlFrame, ControlState, Gesture, LiveFrameRead, LiveStatus, NotOpened,
    Opened, Pressed, Present, Watch,
};
use crate::reads_45::Reads45;
use crate::workbench::InstanceKey;
use crate::ClientFailure;

/// No view is ever open here.
pub struct LiveView {
    never: Infallible,
}

/// What one beat of a view found (as on Windows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tick {
    Read { status: LiveStatus, beat: Beat, frame: Option<LiveFrameRead> },
    NotRead,
}

impl LiveView {
    pub fn watch_empty(&mut self, _status: LiveStatus) -> Result<Option<Weak<super::EmptyPreview>>, String> {
        match self.never {}
    }

    pub fn open(
        _root: &Path,
        _alias: &str,
        _now: Instant,
        _reads_45: &mut Reads45,
    ) -> Result<Self, NotOpened> {
        Err(NotOpened::Platform)
    }

    pub fn open_window(
        _root: &Path,
        _alias: &str,
        _key: InstanceKey,
        _epoch: &str,
        _still_open: impl FnOnce() -> bool,
    ) -> Result<Option<Self>, super::WindowFailure> {
        Err(super::WindowFailure::NotSent(NotOpened::Platform))
    }

    pub fn opened(&self) -> &Opened {
        match self.never {}
    }

    pub fn control_supported(&self) -> bool {
        false
    }

    pub fn take_over(&mut self) -> Result<ControlState, ControlError> {
        match self.never {}
    }

    pub fn poll_control(&mut self) -> Result<ControlState, ControlError> {
        match self.never {}
    }

    pub fn refresh_control(&mut self, _still_open: impl FnOnce() -> bool) -> Result<Option<ControlFrame>, ControlError> {
        match self.never {}
    }

    pub fn send_input(
        &mut self,
        _frame_seq: u64,
        _geometry_seq: u64,
        _gesture: Gesture,
    ) -> Result<(), ControlError> {
        match self.never {}
    }

    pub fn release_control(&mut self) -> Result<(), ControlError> {
        match self.never {}
    }

    pub fn video_control(&self) -> bool {
        false
    }

    pub fn take_over_video(&mut self, _watch: Watch<'_>) -> Result<ControlState, ControlError> {
        match self.never {}
    }

    pub fn poll_video(&mut self, _watch: Watch<'_>) -> Result<ControlState, ControlError> {
        match self.never {}
    }

    pub fn press(
        &mut self,
        _frame_seq: u64,
        _geometry_seq: u64,
        _gesture: Gesture,
        _watch: Watch<'_>,
    ) -> Result<Pressed, ControlError> {
        match self.never {}
    }

    pub fn presence(&mut self, _watch: Watch<'_>) -> Result<Present, ControlError> {
        match self.never {}
    }

    pub fn release_video(&mut self, _watch: Watch<'_>) -> Result<(), ControlError> {
        match self.never {}
    }

    pub fn forget_control(&mut self) {
        match self.never {}
    }

    pub fn renew_if_due(&mut self, _now: Instant) -> Result<bool, ClientFailure> {
        match self.never {}
    }

    pub fn tick(&mut self, _now: Instant) -> Result<Tick, NotOpened> {
        match self.never {}
    }

    pub fn close(self) -> Result<(u64, u64), ClientFailure> {
        match self.never {}
    }
}
