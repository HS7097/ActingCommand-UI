<p align="right">🌐 <b>English</b> · <a href="./REFERENCE.zh-CN.md">简体中文</a></p>

# ActingCommand Console reference

> This file holds the detail that was moved out of the README on 2026-11-25: how the versions fit together, the data source, what changed, frame material, running, interface language, text size and theme (the settings file), the launcher, application configuration, the setup wizard acsetup, MCP for agents, the four layers and four crates, the icon, and what the read face blocks. It is written up to UI v0.12.33, many of its paragraphs date from earlier versions, and it is not updated with every release. For the current state read the [README](./README.md); where this file disagrees with the README, the README is right.

**⚠️ Pre-release, debug phase: interfaces, configuration and file formats still change, and only the newest version is supported. See "Development status".**

This is ActingCommand's **human console**, a native program. On one Runtime state root it opens
the ledger's **official read face**, and renders the view pages the ledger itself hands out into a
an interface of a timeline and a detail pane, with the application card in a left pane shown on a press (#509);
it reads the ledger and never writes it.
Through the Runtime's `ui` channel it also pauses and resumes scheduling, sets goals on its goals tab, and
starts the Runtime or asks it to close. In this document an **instance** is one emulator or one phone, and an **application** is one game on it: what the Runtime's configuration lists as an instance (`instances[]`).

It is not part of the Runtime; it is the Runtime's **external, detachable client**.

> `acsetup.exe` is the 0.12 setup wizard (UI-W2): it installs the Runtime, its tools and the console from
> an install set into one new folder; see "Setup wizard acsetup". The releases carry it from UI v0.12.17
> on; with an earlier one, install with `actingctl install`.

This repository also holds the **setup wizard** `acsetup` (see "Setup wizard acsetup"). Like the
Runtime, these programs know no game: they hold no game logic and no game data. A game is supported
through the resource packs (one standard pack per game) the Runtime loads; the wizard reads what a
pack declares and guesses nothing.

## Current release

- **Today**: the newest release is UI v0.12.33 (released 2026-11-23), built against Runtime v0.12.81; it fits
  Runtime v0.12.73 to v0.12.83.
- **The 0.12 series (UI v0.12.0 and later)**, pre-releases like every release so far:
  `acui-windows-<sha>.zip` with `SHA256SUMS` on this repository's
  [Releases](https://github.com/HS7097/ActingCommand-UI/releases). Every release is a pre-release, so
  GitHub marks none as "Latest": take the newest tag. The zip holds `acui.exe` (the console),
  `acsetup.exe` (the setup wizard, from UI v0.12.17 on), `LICENSE`, `README.md` and the
  `BUILD-MANIFEST.json` that binds them to their commit. The wizard installs from an
  install set, which is put together apart from this zip (see "Setup wizard acsetup"). Each release is built
  against the crates of the Runtime rev its commit pins (see "Data source"): UI v0.12.15 against those
  of Runtime v0.12.47; the pin is now Runtime v0.12.81 (`8923a701`), a release.
- **Works with the 0.12 Runtime from v0.12.73 on**: it declares `actingd-config` [5, 32], `ledger` [3, 9],
  `runtime-client` [12, 14] and `runtime-outcomes` [1, 1]. It fits Runtime v0.12.73 to v0.12.83: each
  declares a `ledger` maximum within [3, 9] and an `actingd-config` and a `runtime-client` range that meet
  the console's (`runtime-client` [3, 12] for v0.12.73 and v0.12.74, [12, 13] for v0.12.75 and [12, 14]
  from v0.12.76; `actingd-config` [5, 33] for v0.12.73, [5, 34] for v0.12.74 and v0.12.75 and [5, 35]
  from v0.12.76; see "Data source"). Its
  `runtime-client` starts at 12 because every pause it sends carries the request member `pause_mode` of
  revision 12, and ends at 14 because the contract crate it is built on reads revision 14: the status
  member `unavailable`, which Runtime v0.12.76 to v0.12.83 answer for no application. Revision 13 before it is the
  capture backend `acib_screen_capture` of an iOS handset's read-only observation, and the frame reduced
  to the base of a display within a pixel of the base's shape. It does
  not fit v0.12.72 or earlier, which declare `runtime-client` at most 11: such a Runtime cannot decode a
  pause that carries `pause_mode`, so it ends the connection without an answer and sets no pause (see "Data
  source"). So move the Runtime to v0.12.73 or later first, then switch to this console. Runtime v0.12.75
  answers `pause_mode` for every application's pause, so a console whose `runtime-client` ends below 12 (11 or
  lower: pinned to v0.12.71 or earlier) fails to read any status that carries an application's pause and latches its connection: move such a
  console to one that reads 12 before the Runtime goes to v0.12.75. A console pinned to v0.12.73 or v0.12.74 (UI
  v0.12.25, v0.12.26) keeps working with v0.12.75, all but an iOS handset's observation and the
  projection of a display of such a size; before an iOS handset is configured, every console must be one
  of revision 13 or later, as this one is. A console pinned to v0.12.75 needs no new pin for v0.12.76,
  nor one pinned to v0.12.76 for v0.12.77 to v0.12.83, which move no range of the console's.
  The release whose Runtime first answers `unavailable` raises the `min` of `runtime-client` to 14:
  before it, every console must speak 14, as this one does. From v0.12.68 a game root carries
  `pack-catalog.json` in place of `ui.json` (see "Data source"): the setup wizard lays `pack-catalog.json` and
  refuses an older bundle that carries `ui.json`. The exception is a game root laid before, by an earlier
  setup wizard or a Runtime before v0.12.68, that still holds `ui.json`: the Lab's `packs` warns on it, so the
  Daily Tasks fall back to package and task ids, without the Irreversible and Risky markers, and the Goals tab
  puts every package's variables under "Other settings". The ledger of v0.12.55 and later
  (revision 8) is one way: once such a Runtime has run on a state root, no Runtime before v0.12.55 opens it, and a console whose `ledger` range ends at 7 may fail to
  read it, so switch the console first, then the Runtime. v0.12.63 stays at ledger revision 8, but its
  decision-memory records may carry a `break_in` that a console built on v0.12.62 or earlier cannot read
  offline (see "Data source"), so there too switch the console first. Ledger revision 9, which Runtime
  releases declare from v0.12.71 on, is one way too: once v0.12.71 or a later Runtime has run on a state
  root, going back to one that declares at most 8 (v0.12.70 or earlier) is refused, and a console whose
  `ledger` range ends at 8 or below (UI v0.12.21 and earlier) cannot read offline a ledger that holds a
  revision-9 record, while its online reads are not touched (see "Data source"); so switch the console
  before moving to v0.12.71 too. Apart from such notes, whether another Runtime fits is judged from
  the interfaces each side declares, not from version numbers (see "Data source" for each pin's, and
  "Setup wizard acsetup" for the install set's check of them).
- **The 0.11 series**: UI v0.11.4 and earlier speak the 0.11 protocols only and cannot connect to a
  0.12 Runtime. The 0.11 series is not maintained.
- **What changed**: each release's notes on its Releases page say what changed in it.
- **Umbrella repository**: its newest release, v0.11.4, still carries the 0.11 series (Runtime v0.11.4,
  UI v0.11.3) and its installers; no umbrella release carries the 0.12 series yet.

## Development status

- **Debug phase**: the main loop is find a problem → fix it → check against what was expected → change
  again. Deployment and availability come second.
- **Every release is a pre-release**: interfaces, configuration and file formats still change. **Only the
  newest version is supported**; older series get no fixes (the 0.11 series is not maintained).
- **Runtime 0.12**: the Runtime's 0.12 series brought a new ledger (a 0.11 state root is not carried
  over), new command-line output and exit codes and a new pack format. The console follows it from UI
  v0.12.0 on (see "Current release").
- **On real devices**: since early October, routine batches run every day on real MuMu instances,
  scheduled by catalog with the available standard packs. The standard packs' coverage is still
  incomplete, and multi-day unattended runs are still being validated.
- **Version numbers**: X for major or incompatible changes, Y for new features or new coverage, Z for
  fixes (including features that serve a fix). The Runtime, the UI and each standard pack are released on
  their own, only when they change; whether they fit together is decided by their declared interfaces,
  not by matching version numbers.

## Data source: the read face, not files

The program accepts only one argument: the state root. **All file IO for reading ledger data belongs to
the read face**; the console never assembles paths inside the state root itself, never opens `ledger/`,
`artifacts/` or `runtime-state.sqlite`, and never launches a CLI to read data. It starts two
kinds of process, both named in "Launcher": actingd itself (**Start**) and the twice-confirmed
`actingd unlock-owner` (the unlock).

There are two read faces, with the same query, page and cursor semantics; they differ only in where the
answers come from:

**Offline** (the original path):

- `GlobalLedger::open_metadata` opens the state root; the ledger itself determines the medium
  (segment / sqlite), opens a bounded snapshot at one pinned point (on sqlite: the writer open's checks,
  the newest records and the eviction proofs; each page authenticates the rows it reads, at most 256
  records or 768 KiB a page, with a cursor to the rest), and gives `latest_sequence` and the completeness
  observation. The whole session reads fixed at this one snapshot position.
- `actingcommand_ledger_forensics::query_view_page` produces the official page `RuntimeEventQueryPage`:
  events, the view membership each event carries, the read range, the page cursor, run recovery
  grouping, and artifact eviction facts.
- `actingcommand_ledger_forensics::read_material_complete` reads material as one whole object: the read
  face resolves the reference, takes the shared read protection, re-checks the reference and the
  retention state, and hands over the bytes only after the whole-file sha256 check passes; no prefix is
  ever handed over.

**Online** (via `actingcommand-runtime-client`, the client's only typed IPC path):

- `RuntimeClient::connect(RuntimeClientConfig::new(state_root, Ui, Ui))`: `runtime-info.json` is read by
  the client itself, the loopback address is taken by it, and the owner epoch is checked by it at connect
  time. The read face is only a client: it does not kill or wait for the Runtime, does not touch
  `owner.lock`, and writes nothing into the state root; launching and requesting shutdown belong to the
  workbench's launcher (see the "Launcher" section), and shutdown too goes only through this same typed
  client.
- The position this session reads at — the pin — is the ledger head the Runtime states in memory: the
  `ledger_committed_head` of its status read, or, when that read fails or states no source, the
  `ledger_position` of its fact snapshot (both read at open, below). No page is asked to learn it, and
  neither read appends a ledger record. A person's jump to the latest moves it by reading both again the
  same way; turning following on, and each poll while following, move it to the position the Runtime's
  fact snapshot states (below). Offline it never moves. Every page is
  `RuntimeClient::query_event_page(query, ProjectionProfile::Ui, page.at_snapshot(pos))`,
  the same `EventQuery` bounded to one window, the same page limit, the same `next_cursor`. Online the
  console sends no page that does not carry both `from_sequence` and `to_sequence` within 1 to the pin,
  that spans more than 4096 positions (a frame's lookup: 65,536 either side of its event; a run's display
  map spans 1 to the pin, as the run's own link index drives the Runtime's statement then and it reads only
  that run's records — only a page of exactly that lookup's shape: the run id, the one type
  `task.geometry_observed` by `event_types` and no `event_type`, no other per-run link and no time
  condition; any other page with a run id, such as a timeline window under a `run_` filter, is held to
  4096 like every other), or that
  carries a time condition — with one, the Runtime may read through its time index, where the position
  bounds do not hold the scan. A read asking for such a page would be a defect of the console: it fails as
  `console_online_page_unbounded`, and nothing is sent.
- Material goes through `RuntimeClient::read_material_complete` on a connection of its own, made at
  the pin with the page connection, to the same owner epoch, and rebuilt after a read latched it; so a
  material read (up to 30 s) never holds a follow poll or a status read behind it. The client
  reads the ranges itself (192 KiB each, 64 KiB against a Runtime that refuses larger ones), the Runtime
  verifies each against the whole file, and the client checks the assembled length and sha256 — the same
  result shape as the offline whole-object read. The console no longer assembles ranges itself.
- Medium, corrupt tail, writer-process record and the repair count are the offline read face's
  observations of files; the Runtime does not state these on the page. Online, the application card's
  "storage format" says "determined by the Runtime", the repair count says the Runtime does not state it,
  the event count is the pinned position (the contract states sequences are gap-free from 1, so the count
  at a position is that position), and "writer process" states the connected Runtime itself
  (PID, owner epoch, start time, all out of its own `runtime-info.json`). "Ledger integrity" says "not
  read yet" until a page at the current pin has come back — again each time the pin moves — and then
  whether every page read back at the current pin was whole; offline it is the opening's own observation.
- At open, one `status()` and then one `runtime_fact_snapshot()` on the same connection give the pin
  (above) and the application card its "Runtime applications" lines. Status is read again only on a person's
  jump to the latest and, on a connection of its own and without moving the pin, after a resume a person
  sent ("Conditional resume", below); while following, every poll reads the task facts again, whether or
  not the pin moved. The first two lines state the sequence each read was taken at; the fact snapshot may be past the
  pin taken from the status, and while following the status stays where it was read as the pin moves on,
  so this is state as last read, not state at the pin. By contract the status read takes the Runtime's memory only and
  appends no ledger record (AO-4q); its position is the ledger's committed head when it was sampled. Then,
  per application the status registers (a Runtime instance): its alias (the application id in grey), port, lease (leased / takeover
  cooldown / idle, plus the queued request count when there is one), and the application facts
  `task.game`, `task.server` and `task.page` (the page label the last recognition matched) verbatim, or
  "not recorded". A fact whose id the status does not register gets a row that says so. If either read
  fails, the lines state the Runtime's refusal, the client error and any host failure, one per line;
  the session still opens as long as the other read states a head, and does not open when neither does
  (below). Offline, the read face's `runtime_facts_at` replays the fact store at the
  pinned position itself, the same position every page reads at: the lines state that position, that
  there is no lease offline, and each application's id (short; the full id in grey) with its three facts. A
  ledger with no event yet says so; a replay the read face declines states its reason, and a failed one
  its code, operation, io kind (for an io error) and detail, one per line. The replay runs once as the
  session opens (after the window shows, on the window's reader thread), bounded by a 30-second deadline.

`--source <auto|offline|online>`, default `auto`: if the client can connect to the Runtime the state root
points at, online; otherwise **no ledger is opened**: `auto` never opens the offline face by itself, which
would open the local ledger (on a production machine, the big one under the state root) without anyone
asking. The window then reads nothing of the ledger — no page, no material, no port map, no fact
replay. The application card's first line, "read face", says why (`runtime-info.json` absent, or the client
error code and operation of the failed connection); the list says no events were read, in red when the
connection failed, and the controls that would query the ledger are off, as for an unopened face (below);
the top bar offers "Reopen", which tries online again, and a button, "Open Offline (Read-Only, for a Copy
or a Test Root)", with the state root whose ledger it would open written beside it. Only that press opens
the offline face, in the same window, as a new session of `offline`; the card's "read face" line then says
it was opened by that press. `--source offline` stays the explicit choice and opens the offline face
directly. With
`online`, a failed connection **is an error carrying the client's error code**; it does not quietly
switch to offline. Across both read faces, a Runtime that connects but states no ledger head — neither its
status read nor its fact snapshot — is an error in any mode, with both reads' reasons and no fallback. Neither error ends the console: the window stays, the list and the
application card state in red why the read face did not open, and "Reopen" is offered.

When the offline read face cannot be opened — with `offline`, or after the press of "Open Offline" — the
console does not exit: the window shows the face **unopened**, which is what a fresh state root looks like
to the offline face, since the Runtime creates the ledger on its first start. The application card then has only its first line, "read
face", which says the ledger could not be opened and states the read face's own `code`, `operation` and
`detail` verbatim, and for an io error its io kind (`LedgerIoKind`: `not_found`, `permission_denied`,
…). The kind, never the localized `detail`, tells "no ledger yet" from "a ledger that cannot be read":
only for `ledger_io` with io kind `not_found` does the line add that the state root has no ledger yet,
most likely because the Runtime has never been started here, and point at the launcher's Start. No ledger
fact is shown, not even a zero: the list says the ledger is not opened instead of standing empty; the
tabs, the filter boxes, the id box and the time slider are off; the module and port boxes and the frame
pane say "ledger not opened". Nothing is asked of the ledger and no material is read. The launcher works
as usual; once the Runtime has started and made the ledger, "Reopen" opens the read face again. A window
of the default source (`auto`) that reads nothing because no Runtime was there, or that reads offline (or
whose offline face is unopened) after the press of "Open Offline", offers "Reopen" as soon as the
launcher's probe finds one running, with a line saying it can read online now, and that reopen reads
online; while no Runtime is found, "Reopen" opens the same face again (after the press, the offline one).
A window `--source offline` asked for keeps reading offline. Neither switches read face mid-session on its
own.

**The reader thread**: the window comes up first, and the read face is opened afterwards on the window's
own reader thread (`acui-ledger-<window id>`). Opening, page reads, reading earlier, following, the jump
to the latest, the time cursor's point reads and the frame's own events are all read there, one request after
another; the window's event loop never waits on a read, and the read face never leaves that thread. While
it opens, the list says the ledger is being opened and the controls are off. While a read is in flight,
the top bar has one more line, "… waiting N s (a read of this kind takes at most about M s)", or "at most
about M s per page" for a read that follows a cursor. It shows once a request has read for more than a
second, so a quick read never makes the rows below jump; then its clock moves once a second, and only
while a read is in flight. A tab or filter change, the time slider at rest, the jump to the latest, following turned
on or off, and a reopen supersede the reads in flight: what they read is not left in the window, and a read
that follows a cursor stops before its next page; a follow poll is only sent once the last one has
finished. The window's state is locked only for the few milliseconds it takes to leave a result there or to
paint, never while reading. A reader thread that panics, or that the system refuses, is stated in red in
the window and in the technical log, and "Reopen" is offered too. "Reopen" starts a new session: the old
reader stops after the page in hand, and the new session opens the read face again with the tab and the
filters the boxes show now, without the time cursor. When a read reaches a Runtime that is another process now
(`console_runtime_owner_changed`), the top bar says so beside "Reopen", which reads the Runtime that runs
now.

The committed time span — the time of the ledger's first event and of the event at the pin, which the
time slider runs over — is read after the first fill, not before it, and once per pin. The first event's
time is one point read of position 1, kept for the session; the pin's is taken from a window just read
when it holds the event at the pin, otherwise from one point read of the pin. Each is a page of limit 1
bounded to that one position, without run recovery. Only when position 1 holds no event is one more page
asked, of positions 1 to 4096 (or to the pin, if lower), still of limit 1. A span read follows no cursor
and reads no wider: a page that comes back without the event it must hold — cut short by the Runtime's
read budget, or with none in its range — stops it, as `console_time_span_page_limit`; the span stays as
it was, and following does not ask it again by itself. A ledger whose pin is 0 has no span, and no page
is asked for one. The span's two ends are also where locating the time cursor starts: position 1 with
the first event's time, and the position the span was last read at with its event's time (see "Time
cursor" below); while no span has been read, the slider stays at "all".

**A page the Runtime refuses** — its read budget ran out (`ledger_read_budget_exceeded`; right after it
starts, while it still builds its Lab relations, many pages are refused so, most often on the Lab tab) or
its writer did not answer in time (`writer_response_timeout`) — is stated with its code and why, and the
window never sends it again by itself. What else stops depends on the page: a timeline page that fails —
a window the fill reads, or one following reads onto the top — ends the fill there, stops following, and
no span page is asked after it; a point read locating the time cursor ends it the same way, before any
window is read; a span page or a frame's lookup that fails stops nothing else, and
following, if on, goes on without asking that page again. The line says how a person reads again, which
depends on where it failed:
on the timeline or the span, Read Earlier, a tab or filter change, Jump to Latest, or closing and
reopening the window; while following, ticking Follow Latest again, Jump to Latest, a tab or filter
change, or closing and reopening; for a frame's lookup, Jump to Latest, a tab or filter change, or closing
and reopening, then selecting the row again; for a point read locating the time cursor, where no window
was read and Read Earlier is not offered, moving "Show up to" again or a tab or filter change, which
locate it again, or its handle back at the far right ("all"), Jump to Latest (online) or closing and
reopening, which read without it.

Dependencies are pinned to one exact Runtime source (`Cargo.toml`): Runtime v0.12.81 (`8923a701`), a
release, published as a pre-release. Against v0.12.77 (`3285143f`), the pin before, v0.12.78 to v0.12.81
move one range, the Runtime's `package`, from [3, 21] to [3, 25] (a version 2 `pack-catalog.json`, a
tap step with a press count), which is the packs' and the installer's; `runtime-client` [12, 14],
`actingd-config` [5, 35], `ledger` [3, 9], `install-control` [0, 0] and `runtime-outcomes` [1, 1] stay,
and so do the console's ranges. The Runtime's own manifests lost only the A/B entry program, which the
console does not link, so both locks change only in the rev. Of the Runtime crates the console links,
the contract crate drops the A/B selection v2 and slot document (the v1 selection the console reads
stays), adds the version 2 catalog reader and a resource effect type, and reworks the variable and goal
readers; the `GoalView` shape changes only in a comment; runtime-config and the rest have the same
source. The policy crate, which runtime-client depends on and the console does not call, lets a rule of
`schedule.json` carry variable values (Workflow #500 SV-2). Those touch nothing the console builds,
matches or implements but one reading: from v0.12.81 a variable the rules of the bound tasks carry
values for, while no value set on the application applies, is named on the goal page without
`effective_json`, `source` and `display`, as the rule of the task that runs decides; the goal page says
"Each rule decides" for it (see "Goals"). In the outcome-code catalog it embeds, v0.12.78 to v0.12.81
add two codes, both reasons a candidate is not dispatched, which an application card and the daily task list
now say in words of their own: `goal_value_excludes_rule` (the value set on the goal page is not the one
this task's rule carries, so it is held back) and `goal_value_rule_refused` (the package no longer takes
the value its rule carries, in amber); they retire five A/B install codes the console never named, and no
new name is `console_` or `setup_`. A card's words for `instance_asleep_wake_due` now name the application,
not its emulator. The pin before, v0.12.77 (`3285143f`), against v0.12.76 (`f6e2cd26`): v0.12.77 moves no
range: `runtime-client` [12, 14], `actingd-config` [5, 35], `package` [3, 21], `ledger` [3, 9],
`install-control` [0, 0] and `runtime-outcomes` [1, 1] stay, and so do the console's ranges. No Cargo.toml
or Cargo.lock of the Runtime changed, so both locks change only in the rev. Of the Runtime crates the
console links, only two changed: the contract crate adds two outcome keys, `entry_recovery_end` (a
vocabulary, kept in the public projection) and `trigger_rule` (a name, which it drops), and rewords two
comments of the goal check's walk; runtime-config adds `LadderConfig::classify_unexcluded`. The policy
crate, which runtime-client depends on and the console does not call, now judges an asleep application's
candidates and no longer marks a task that can do something irreversible. Those touch nothing the
console builds, matches or implements. In the outcome-code catalog it embeds, v0.12.77 adds
nine codes, two locations (`instance_entry_block`, `take_up_entry_recoveries`) and the vocabulary
`entry_recovery_end` (3 words), and retires one code, `resource_target_package_irreversible`, which the
console never named; no new name is `console_` or `setup_`. Of the nine, four are reasons a candidate is
not dispatched, which an application card and the daily task list now say in words of their own:
`instance_entry_blocked` (the application cannot get tasks in, and waits for its recovery; from Runtime
v0.12.144 one task's failure alone no longer blocks it: two tasks failing at their entry within the
reminder time with no run let in between do, or a failure whose own recovery did not recover),
`instance_entry_task_waiting` (this task failed at its entry and is tried again later, its
earliest time shown), `instance_entry_task_set_aside` (it keeps failing at its entry while other tasks
get in, so it is set aside until its activity window ends, in amber) and `instance_asleep_wake_due` (the
emulator its idle action stopped is being woken for the task). Three are `runtime.failed` warnings of an
entry-blocked application, which the ledger window now names (see "Launcher", "An entry-blocked
application"). The other two keep the words every code of their category has: `instance_idle_stop_withheld`
(a `device_state_observed` warning: a wake started the emulator and no run was admitted since, so the
idle check does not stop it again) and `recovery_rung_skipped_emulator_restarted_in_stretch` (the
outcome of a recovery rung skipped because the emulator was restarted already in the stretch). The pin
before, v0.12.76 (`f6e2cd26`), against v0.12.75 (`945727d4`): v0.12.76 moves three
ranges and no lower end: `runtime-client` from [12, 13] to [12, 14], `actingd-config` from [5, 34] to
[5, 35] and `package` from [3, 20] to [3, 21]; `ledger` [3, 9], `install-control` [0, 0] and
`runtime-outcomes` [1, 1] stay. The console's `runtime-client` moves to [12, 14]: the contract crate it is
built on decodes revision 14, the status member `unavailable` (`InstanceUnavailable`), which the console
does not show yet and which v0.12.76 answers for no application, since a reader below 14 refuses a status
that carries it; the release whose Runtime first answers it raises the lower end to 14. The console's
`actingd-config` stays [5, 32]: revision 35 adds the four keys `scheduling.unavailable_probe.*`, which
the Runtime's console tiers leave hidden (they have no row there), so neither the console nor the setup
wizard shows or writes them, and the condition of that revision binds only the consoles and installers
that edit them. `package` 21 (the `lines` of a `shared_ocr`) is the packs' and the installer's. Both locks
change only in the rev. Of the Runtime crates the console links, runtime-client, ledger,
ledger-forensics and display-adapter have the same source, and the defaults file runtime-config and
ledger-forensics embed only gained the four `scheduling.unavailable_probe.*` defaults, which
ledger-forensics does not read; runtime-config adds four key-table rows, `UnavailableProbeConfig` and the
field `SchedulingConfig.unavailable_probe`; the contract crate adds `InstanceUnavailable` with the
status's member and its accessors, makes `MAX_FACT_RECORDS` public and adds `NAME_BOX_LINES_MAX`,
`NAME_BOX_LINE_HEIGHT_MIN` and `CandidateRect::holds_centre_of`. Those and the execution kernel's changes
(`SelectionDryRun.name_reads`, its vision provider passing a shared read's name boxes and lines) touch
nothing the console builds, matches or implements. In the outcome-code
catalog it embeds, v0.12.76 adds four codes and two locations, none retired and no `console_` or `setup_`
name (`instance_unavailable_probe_failed`, `instance_unavailable_probe_passed`,
`instance_unavailable_awaiting_person` and `fact_store_capacity_share_reached`; `queue_unavailable_probes`
and `run_unavailable_probe`), and `text_read_blocks_truncated` gains the optional value `requested`. Each
new record is a `runtime.failed` one. What the console does differently is the ledger window's words for
these four records (see "Launcher", "An unavailable application's probes and its facts"). The pin before,
v0.12.75 (`945727d4`), against v0.12.74 (`1067dfaf`): v0.12.75 moves one
range, the Runtime's `runtime-client`, from [3, 12] to [12, 13]; `ledger` [3, 9], `package` [3, 20],
`actingd-config` [5, 34], `install-control` [0, 0] and `runtime-outcomes` [1, 1] stay. The console's
`runtime-client` moves to [12, 13]; its other ranges stay. The lower end is the last part of revision 12
(#480 PG-2e): the Runtime now answers the status members `pause_mode`, for every application's pause, and
`in_the_way`, before stage `released`, so a reader below 12 refuses every status that carries an application's
pause, and the Runtime cannot tell such a reader apart on a connection. Revision 13 (#479 F-3b, with F-3a
in the same row) adds no request and no member, only two things a reader below 13 refuses: the frame
reduced to the base of a display within a pixel of the base's shape (1334×750 and 1366×768 to 1280×720),
which such a library judges invalid in a page observation's or a Lab operation's receipt
(`runtime_receipt_invalid`, latching the connection), and the capture backend `acib_screen_capture` of an
iOS handset's read-only observation, which it cannot decode (`runtime_receipt_decode_failed`). Every
console and every Lab pinned beside it must speak 13 before an iOS handset is configured or a display of
such a size is observed. This console sends no page observation and no Lab operation; it reads an iOS
handset's frame in a picture's refresh (`ObserveReadonly`), and it is built on the contract crate of
revision 13, so its range ends at 13. No crate the locks list changed its dependencies (the Runtime's own
lock did not change), so both locks change only in the rev. Of the Runtime crates the console links,
runtime-client, runtime-config and ledger-forensics have the same source, and the ledger crate adds one
read-only query, `run_starts_between`. The contract crate adds `CaptureExtent::has_shape_of` (which a page
observation's `reduced_to` now calls), the value `AcibScreenCapture` of `CaptureBackendName` and of
`RuntimeCaptureBackend`, and `acib_path`, and a run's geometry record now refuses `acib_screen_capture` on
write and on read; PG-2e changes only comments there. Those and the execution kernel's changes (a frame
refused, an iOS capture's failure) touch nothing the console builds, matches or implements. In the
outcome-code catalog it embeds, v0.12.75 adds three codes and no location, none retired and no `console_`
or `setup_` name (`capture_ios_failed`, `capture_frame_all_black`, `device_acib_missing`), and four keys
with their vocabularies, `ios_capture_problem` (19 words), `acib_problem` (25), `acib_stage` (5) and
`idle_wake_cause` (4); `instance_idle_action` gains the optional values `idle_wake_cause` and `task_id`.
What the console does differently is what it says of an application's pause (both in "Launcher"): a card says,
of anyone's pause still on its way, what the status says its latest check read in its way, and the ledger
window offers the resume of another party's pause still on its way by the mode the status answers.
v0.12.75 is also the slice that gives an iOS handset a capture backend, read-only, through
`<root>\tools\acib.exe`; the Runtime's release still ships no `acib`, and nothing presses, runs or
schedules on such a handset. The pin before that, v0.12.74 (`1067dfaf`), against v0.12.73 (`a8d0aa43`), the
pin before it: v0.12.74 raises `package` to 20 and the Runtime's `actingd-config` to [5, 34]; `ledger` [3, 9], `runtime-client` [3, 12],
`install-control` [0, 0] and `runtime-outcomes` [1, 1] stay, and so do the console's ranges. Revision 34
of `actingd-config` (#479 F-2) adds one optional member of an `instances[]` entry's `device`, `system`: `android`
(also what an absent member means) or `ios`, a handset's only, which the Runtime reports as the manifest
row `instance.<instance id>.device_system` only for an entry that names it, hidden in `ui_tier`, read at
assembly and not settable. The console's `actingd-config` stays at [5, 32], as it did for revision 33
(v0.12.63 below): the console changes no entry's `device` and does not show that row, and the setup
wizard writes no `system`, so its phone entries stay Android's, while the revision's own condition is
that a console or an installer that edits a `device` reach 34 before it writes `system`. It moves to
[5, 34] in the slice whose setup wizard first writes `system: "ios"`. That is not this slice: the
wizard's iOS box stays greyed, an iOS instance of v0.12.74 does nothing before the slice that gives it
a capture backend (v0.12.75, above), and the Runtime's release ships no `acib`. `package` 20 (#463 SEL-2L), a
`repeated_anchor` layout's `shared_ocr`, is the packs' and the installer's. No crate the locks list
changed its dependencies (the Runtime's own lock adds only `sha2`, to `acib`, which neither lock lists),
so both locks change only in the rev. Of the Runtime crates the console links, ledger-forensics has the
same source and the ledger crate changed only in its tests; runtime-client gives what the console now
reads of a resume: `resume_scheduling_expected_as`, which hands back the receipt's outcome beside the
`SchedulingResumed` result (`SchedulingResumeAnswer`, the shape of `SchedulingPauseAnswer`), with the same
request, the same wait and the same reading after a dropped connection as `resume_scheduling_expected`,
which lets that outcome go. The contract crate's changes (`DeviceBinding::serial` giving an `Option`, the
problems `device_key_invalid` and `system_mismatch` of `DeviceBindingProblem`, `DeviceSystem` and the
bindings file's schema v2), runtime-config's row `device_system` and the execution kernel's
`HandsetEndpoint::Ios` touch nothing the console builds, matches or implements. In the outcome-code catalog it embeds, v0.12.74 adds nineteen codes and one
location, none retired and no `console_` or `setup_` name, among them `scheduling_pause_settled`,
`scheduling_pause_lifted_not_quiet` and `scheduling_resume_without_backend`. What the console does
differently is the resume of an application and the ledger window (both in "Launcher"): a resume says, by its receipt's cause, when nothing connected, a person's pause lifted
before it finished up (`scheduling_resume_without_reconnect`, which a v0.12.73 Runtime already answers)
or an iOS handset this Runtime has no backend for, whose resume connects nothing and leaves a fence as it
is (`scheduling_resume_without_backend`); and the ledger window gives the six records of a pause's life
(#480 PG-2d) words of its own. The pin before that, v0.12.73, against v0.12.71 (`f0c64ae8`), the pin
before it: v0.12.72 and v0.12.73 raise `runtime-client` to 12 and `package` to 19; `ledger` [3, 9] and the Runtime's `actingd-config`
[5, 33], `install-control` [0, 0] and `runtime-outcomes` [1, 1] stay. The console's `runtime-client` range
moves to [12, 12], its lower end with it. Revision 12 (#480 PG-2c) adds the request member
`PauseScheduling.pause_mode` (`stand` or `quiet_or_lift`, `stand` when absent), and the pinned client writes
it on every pause, the global one too; a Runtime of revision 11 or lower (v0.12.72 and earlier) cannot
decode such a request and ends the connection without a receipt, so none of this console's pauses can reach
it: the console sees no answer, watches the status, and says the pause did not take hold. The range says
so, and the setup wizard refuses an install set that pairs this console with such a Runtime; the console's
own handshake carries no revision, so a console pointed at an older Runtime still connects and reads, and
only its pauses fail. Revision 12 also declares the status members `InstancePauseState.pause_mode` and
`in_the_way`, which no 0.12.73 or 0.12.74 Runtime answers (the release that first answers them raises the Runtime's
own minimum to 12: that release is v0.12.75, #480 PG-2e). `package` 19 (#463 INT-1), an interrupt entry with `then: end_run` and no handlers and
the `result` word `environment_reset`, is the packs' and the installer's. No crate the locks list changed its
dependencies, so both locks change only in the rev. Of the Runtime crates the console links, ledger,
ledger-forensics and runtime-config have the same source; the contract and runtime-client give what the
console now reads of a pause: `pause_scheduling_as` with `SchedulingPauseMode`, which hands back the
receipt's outcome beside its result (`SchedulingPauseAnswer`), and the vocabularies `instance_pause_stage`
and `pause_obstacle` as the values `pause_stage` and `in_the_way` of that outcome's cause. Their other
changes (the new members of `PauseScheduling` and `InstancePauseState`, the interrupt result
`environment_reset`, the word `interrupt_limit_cause_invalid` of `standard_pack_problem`) and the execution
kernel's new answer of `ContainedTaskRuntime::shared_interrupt_shown` touch nothing the console builds,
matches or implements. In the outcome-code catalog it embeds, v0.12.72 and v0.12.73 add twelve codes (among
them the pause's informing causes `scheduling_pause_standing`, `scheduling_pause_lifted_by_resume` and
`scheduling_pause_kept_at_shutdown`, the resume's `scheduling_resume_without_reconnect`, and
`contained_task_environment_reset`, which a run's end in the ledger may carry), one location, four keys and
four vocabularies, and the tokens `global_paused` of `emulator_autostart_skip_reason` and
`interrupt_limit_cause_invalid` of `standard_pack_problem`, with no code retired or removed and no `console_`
or `setup_` name; no code changed its category between the two pins (`scheduling_pause_kept_at_shutdown` was
an error in v0.12.72 and is informing since v0.12.73), and a Runtime code still gets its category's general
sentence. What the console does differently is the pause and the resume of an application (#480 PG-2c; see
"Launcher"): a person's pause stands until a person lifts it, answers within the drain timeout and the 30 s
checkpoint grace, perhaps still on its way and with what is in its way, is not lifted by a failure of the
Runtime's own, and is resumed in every stage, without a reconnect while its instance is not handed back yet
(a fenced application, or one whose hand-back has begun closing its instance session, still reconnects).
v0.12.72 (#480 PG-1) also keeps the Runtime from starting an emulator by itself under a global pause. #398
DB-3: actinglab makes its own standard handles not inheritable as it starts, so an adb server it starts no
longer holds the setup wizard's pipes; the wizard still reads the Lab's answer without the pipes' end, for a
Lab before it. The pin before that, v0.12.71, merges Runtime PR #1800, whose head (`7b4705ff`, three commits on
top of v0.12.69) the console was pinned to before that, and it is the first release that declares `ledger`
revision 9 (v0.12.70, `240cdb1a`, still declares [3, 8]). Against that head, v0.12.70 raises `package` to
18; `ledger` [3, 9], `runtime-client` [3, 11] and the Runtime's `actingd-config` [5, 33], `install-control`
[0, 0] and `runtime-outcomes` [1, 1] stay, so the console's ranges do not move (its `actingd-config` stays
at [5, 32] for the reason given under v0.12.63 below). `package` 18 (#463 K-c), a
select step's `scan` that declares `early_stop` and leaves out `end`, is the packs' and the installer's: the
setup wizard holds a bundle's range to the one the Runtime zip declares. The Runtime's `Cargo.lock` only
gives actingd one more dependency, `actingcommand-lab-ops`, for its tests; actingd is in neither of this
repository's two locks, so both change only in the rev. Of the Runtime crates the console links, only the contract
crate's source changed: it makes `NAME_MAX_BYTES` public beside a new `key_text_fits`, gives
`standard_pack_problem` the word `catalog_group_title_differs`, and lets the writer of `pack-catalog.json`
bring a named entry up to date and replace entries' displays from a file (#477 PC-2,
`standard-pack catalog --refresh` and `--displays`), none of which the console uses; ledger,
ledger-forensics, runtime-client, runtime-config and the other Runtime crates the console's lock lists have
the same source. In the outcome-code catalog
it embeds, v0.12.70 and v0.12.71 add twelve codes (`selection_scan_early_stop_unreached`,
`standard_pack_catalog_refresh_refused`, `standard_pack_catalog_display_refused`, `adopt_cases_left` and
eight `record_…` codes of the Lab's recording), four keys, five vocabularies, new tokens of
`select_problem`, `ready_missing`, `ready_check`, `standard_pack_problem`, `adopt_problem` and
`drop_problem`, and `no_effect` in place of `optional_after_problem`'s `no_click`, with no location, no code
retired or removed and no `console_` or `setup_` name. #398 DB-1 lets `devices bind` bind a handset against
a candidate configuration before it is put in place (`--config`) and record the channel `ui`
(`--bound-via ui`), for an installer; the setup wizard binds each phone's application with it while it
installs, by the device key a v0.12.72 Lab lists a phone by before an installation (#398 DB-2; see "Setup
wizard acsetup", step 7). The next start records `ui`
as `runtime.instance_bound`'s `device.bound_via`, a word the contract crate already had, so the console
reads such a record as before. The other slices (`recognize` answering a located text's box,
`standard-pack adopt` taking a recording's regression cases, the case reader's notes) are the Lab's and the
authoring tools'. The head of PR #1800 against v0.12.67: v0.12.68 raises `runtime-client` to 11 and
`package` to 16, v0.12.69 raises `package` to 17 and the PR raises `ledger` to 9; the console's ranges
followed to `ledger` [3, 9] and `runtime-client` [3, 11]; the Runtime's `actingd-config` [5, 33],
`install-control` [0, 0] and `runtime-outcomes` [1, 1] stay. No crate the locks list changed its
dependencies, so `Cargo.lock` changes only in the rev. Ledger revision 9 (#463 CH-1)
gives a run's admission record `task.requested` two optional members: `content_hash`, the content hash the
admission of the run's package by its path measured (64 lowercase hexadecimal digits), and `variables`, the
values handed to the run from outside, 1 to 16 entries sorted by name, each with the value's JSON text when
that is at most 1024 bytes and otherwise with that text's SHA-256 and length. Every run admitted by its path writes
such a record (`variables` only when it was handed values), and a record without the two keeps its
revision-8 bytes. The public projection carries neither, so a page the console reads online (the `Ui`
profile) is byte for byte what it was, and the console's detail pane, which shows that projection, shows
neither. A reader of revision 8 refuses the record wherever it reads it in full (`corrupt_ledger_record`):
a console whose `ledger` range ends at 8 or below, UI v0.12.21 and earlier among them, cannot read offline a ledger
that holds one (its opening fails while one is among the newest records, and a page that holds one fails
whole), while its online reads are not touched; this console reads it offline too. Revision 9 is one way:
once v0.12.71 or a later Runtime has run on a state root, going back to one that declares at most 8
(v0.12.70 or earlier) is refused, so switch the console first, then the Runtime. Revision 11 (#463 S3-8) adds the optional
`variables` of a contained run's request, values for variables its package declares; a request without
values serializes byte for byte as under revision 10, and the console sends no run request. `package` 16
(#477 PC-1) lets a game root carry `pack-catalog.json` in place of `ui.json`: from v0.12.68 `packs`
builds a game's `ui` from it in the same shape, reads `ui.json` no more and warns `standard_pack_ui_retired`
for a root that still holds it. The console takes its task names and the Daily Tasks' package table from
that answer and, with any warning, uses neither: package rows show their package ids, without the
Irreversible and Risky markers, and every task is listed by its task id under "This application: some plans do
not match a task pack". A root that still holds `ui.json` is enough for that. The setup wizard lays a bundle
as the Runtime's own `place` does since `package` 16: it lays `pack-catalog.json` and refuses a bundle that
carries `ui.json`, saying that the bundle is of the format before Runtime 0.12.68. It installs only into a new
folder, so it never meets an installed `ui.json`: only a game root laid by an earlier setup wizard or by a
Runtime before v0.12.68 still holds one, until the Runtime's `place` lays a bundle there again and sets the
file aside. `package` 17 (#463 KP-1), a `linear_steps` step that presses the back key, is
the packs' and the installer's. The ledger crate and
runtime-client changed only where they build a `PackageAdmitted` (two new `None` members) and in tests, and
ledger-forensics, runtime-config and the other Runtime crates the console links have the same source. The
contract crate otherwise replaces its `ui.json` reader (`standard_pack_ui`) with a `pack-catalog.json`
reader (`standard_pack_catalog`), neither of which the console uses. In the outcome-code catalog, v0.12.68
and v0.12.69 add twenty-seven codes (among them `invalid_contained_task_variable_count` and
`invalid_contained_task_variable_name`, the host's four `run_variable_…` codes, seven
`standard_pack_catalog_…` codes and `standard_pack_ui_retired`), one location (`check_run_variables`), four
keys, sixteen vocabularies, new tokens of `install_caveat`, `ready_missing` and `select_problem`, five
`catalog_…` tokens of `standard_pack_problem` in place of its four `ui_…` ones, and the domain `enabling_`,
and retire `trial_variables_not_carried`, with no code removed and no `console_` or `setup_` name; the PR
changes no outcome code. v0.12.67 against v0.12.63 (v0.12.64, v0.12.65 and v0.12.66 moved no interface)
raises `runtime-client` to 10, and the console's `runtime-client` range followed to [3, 10];
`actingd-config` [5, 33], `install-control` [0, 0],
`ledger` [3, 8], `package` [3, 15] and `runtime-outcomes` [1, 1] stay, and no crate the locks list changed
its dependencies, so `Cargo.lock` changes only in the rev. Revision 10 (#437 G1) gives an application's row of
the status the optional `device_held` (`device_group_wait` `close_unconfirmed` and the `alias` of the member
the instance is held for), sent only for a member of a device group of several while the instance is held for
another member's unconfirmed close; the row refuses members it does not know, so a console built on
v0.12.66 or earlier fails a whole status that carries it (`runtime_receipt_decode_failed`). No installation sends
it today, as the Runtime refuses at load a configuration with several applications on one instance
(`several_members_unsupported`); the slice that lets one load raises the Runtime's `runtime-client` minimum
to 10, which this console already reads. It reads the status and does not show `device_held`. Revision 10
is also the one at which an observation on a display that maps to its package's base size (#392 DA-5ab)
projects the device frame reduced to the base, which a console built on v0.12.66 or earlier judges invalid
in the receipts of `ObserveContainedPage` and `RunContainedLabOperation`; this console sends neither. At ledger revision 8
still, the ledger crate changed only inside its writer (#463 S1-10), and ledger-forensics, runtime-client
and runtime-config have the same source. The contract crate otherwise gains the fact key
`display.frame_extent`, the standard packs' base size `STANDARD_PACK_BASE_SIZE` (1280×720) and the keys
`trial_state_place`, `trial_record_problem` and `trial_collect_problem`, none of which the console reads,
and in the outcome-code catalog it embeds eighteen codes (the fourteen `trial_…` codes of the standard-pack
trial, `device_held_for_member_close`, `lab_scene_size_unsupported`, `record_display_not_base` and
`record_size_not_base`), eight locations, the vocabularies `ready_check`, `ready_missing`, `ready_source`,
`ready_warning`, `trial_collect_problem`, `trial_record_problem` and `trial_state_place`, new tokens of
`device_group_wait` (`close_unconfirmed`) and `install_refusal`, and the domain `trial_`, with no code
retired or removed and no `console_` or `setup_` name. v0.12.63 against v0.12.62 raises `actingd-config`
to 33 and takes `install-control` to [0, 0]; `ledger` [3, 8],
`runtime-client` [3, 9], `package` [3, 15] and `runtime-outcomes` [1, 1] stay, and no crate the locks list
changed its dependencies, so `Cargo.lock` changes only in the rev. Revision 33 adds
`scheduling.suspension.break_in_runs` and `scheduling.suspension.break_in_ms` (#463 U1b, the break-in of a
scheduled `linear_steps` package), both `hidden` in `ui_tier`, so the settings page shows no new row, and the
console edits neither, so its `actingd-config` [5, 32] stays. #434 LAB-6S4a deletes `install-control`
revision 1 (the installer transition, `actingctl install-transition` and actingd's `--install-held` start)
with the request kinds `DeclareGovernanceIdentity`, `RecordApprovalDecision`, `InstallTransition`,
`UpgradeState` and `UpgradeStateStatus`, their results and the client methods of the three that had one, without moving
`runtime-client`; this console sends none of them and starts actingd with `--config` only, and acsetup
closes the Runtime with the Lab's `shutdown --wait` (UI v0.12.74 on; `actingctl request-shutdown --wait`
before). At ledger revision 8 still, the
decision-memory record `policy.control_state_recorded` gains the optional `break_in` (`content_hash`,
`runs`, `first_settled_at_unix_ms`), written once a scheduled `linear_steps` run whose content was measured
settles as a success or a failure; a console built on v0.12.62 or earlier cannot read it offline (the ledger page that
holds one fails whole), while online reads are not touched, an online page's public projection carrying none
of the record's content; a console built on v0.12.63 or later, as this one is, reads it offline too, so
switch the console before the Runtime. A run's terminal in the contract crate's run
summary gains the optional `outcome_key`, the business end the run finished on (#463 S3-3), which this
console does not read; the outcome-code catalog the contract crate embeds gains three codes (among them
`policy_break_in_unread`) and retires sixty of LAB-6S4a's, none removed and no `console_` or `setup_`
name. v0.12.62 against v0.12.61 moves no interface and no crate's dependencies, so `Cargo.lock` changes only in the rev; a
run's terminal in the contract crate's run summary gains the optional `failure_values`, the values codes mode
keeps of its outcome (#469 F1), which this console does not read yet, and the outcome catalog registers the
reason words of Workflow #469 V0. v0.12.61 against v0.12.60 raises `runtime-client` to 9 and `package` to 15; `actingd-config` [5, 32] and `ledger` [3, 8]
stay, and the console's `runtime-client` range follows to [3, 9]. Revision 9 adds the request kinds
`GoalView` (one application's goal page) and `EditGoal` (one value of it set or cleared by name, refused
`goal_value_invalid` with a `goal_problem` word), both on the `ui` channel's list (#463 V3); this console reads
the goal page with `GoalView` on its Goals tab and sets or clears one value of it per press with `EditGoal`. `package` 13 to 15 bring a `linear_steps` task's select step (#463 K1), a pack's
`variables` with version 2 of `goals.json` (#463 V1) and a `linear_steps` task's ending pages (#463 K2); the
setup wizard holds a bundle's range to the one the Runtime zip declares, and the root files a bundle may
carry did not change. No crate the locks list changed its dependencies, so `Cargo.lock` changes only in the
rev. Each note below says from which release (v0.12.60: `actingd-config` 32 and `package` 12; revision 30 adds
`scheduling.device_group.switch_failure_cooldown_ms` (#437 MAPP-2b), revision 31 an `instances[]` entry's
optional `start_paused` (#453 S2: the first start that sees such an entry pauses its application with
`instance.added`, the reason the Lab's `instance add` already used; read at assembly, not settable) and
revision 32 `scheduling.device_group.max_queue_wait_ms` (#437 ORD-1c); all three are `hidden` in `ui_tier`,
so the settings page shows no new row, and nothing in this repository rewrites an existing configuration
file in a way that drops an entry's member it does not know. `package` 12 brings a game root's
`goals.json` (#455 G-R1), which the setup wizard lays like the Runtime's own placement. The default
`ledger_observer.tag.workbench_patterns` grows from 14 to 16 patterns (`host.state_root_installation`,
#453 S11; `host.start_pause_applied`, #453 S2) without a ledger revision; the console reads neither fact.
`ApplyResourceTargets` joins the kinds the `ui` channel takes (#455 T1-R), which this console does not send;
v0.12.59: `package` 11, and ledger-forensics depends on one more crate,
`actingcommand-display-adapter`, which depends on the contract only; #434 LAB-6S1a, v0.12.58: `runtime-client` revision 8 adds an optional `initiator` to `BindChannel`, to
its answer `ChannelBound` and to every receipt of a connection that declared one, taken only on the `lab`
channel and never written on `ui`, so this console, which binds `ui` and declares none, sends and reads
every message byte for byte as under revision 7 and pairs with a Runtime of [3, 7] as before; #434
LAB-6S3, v0.12.58: on a connection bound to `ui` the Runtime takes only the request kinds of its UI list,
and a `ConfigureSettings` only of keys whose console tier is `daily` or `advanced` and that are settable,
refusing anything else `channel_request_refused`; every kind this console sends is on that list and every
key it sets is of those two tiers; #434 LAB-6S1b, v0.12.58: the contract crate no longer judges a request
by its envelope's origin beyond the set of client origins, and the ten `invalid_…_origin` codes of the
gates it dropped are retired; v0.12.56's configuration
revision 29 adds `scheduling.task_held` (`enabled`, `after_ms`), also per application (#438 HELD-1), and an
`instances[]` entry's `device_group` (#437 MAPP-1, read at assembly, not settable), every new key `hidden`
in `ui_tier`, so the settings page shows no new row; ledger revision 8 does not move (no record carries the
initiator), and the ledger crate's run recovery no longer counts a record whose outcome code is of the
ladder class `planned_stop` (a stop on request, a pause) as a failure of its group for its severity alone
(#429 RG-STOP, v0.12.58); in the outcome-code catalog
it embeds twelve codes (among them `task_held`, `task_held_ended` and four `device_group_…` codes), seven
keys, one location, the vocabularies `device_group_problem`, `device_group_wait`, `held_end` and
`held_state` and new tokens of `argument_problem`, `install_caveat`, `install_refusal` and
`standard_pack_problem`, with those ten origin codes retired, none removed and no `console_` or `setup_`
name; `package` revision 10 (#444 NOTICES-2, a bundle's `notices/`) is acsetup's; policy, which
runtime-client links, gained the grouping of applications on one instance (`device_group`, MAPP-1); ledger-forensics, artifact-store, runtime-database
and selection-policy have the same source, and the defaults file runtime-config and ledger-forensics embed
only gained the `task_held` defaults and the ladder profile `without_emulator_restart`, which
ledger-forensics does not read; the Runtime's `Cargo.lock` only gained its own two new programs
`actinglab-mcp` and `mcp-entry-g2`, and no external crate moved;
v0.12.55's #428 S168-LB1a: a `fact.published` record's `record_list` may hold up to 1024 rows
(`MAX_FACT_RECORD_LIST_ROWS`, 256 before), which ledger revision 8 adds, one way (once a Runtime that
declares it has run on a state root, no earlier Runtime opens it), and `runtime-client` revision 7 lets an
`InstanceFactSnapshot` answer carry such a list, its request an optional `key_prefix` and its answer an
optional `records_total`; the console sends no `InstanceFactSnapshot`, and an online ledger page's public
projection of a `fact.published` carries no rows, so a long list never reaches it online, and offline the
pinned crates read one; #429 R-6b (R-6b1, R-6b2) joins those two revisions, raising nothing:
`policy.execution_recorded` gains a third result kind, `stopped` (`outcome`, `runtime_ms`), the
settlement of a scheduled run a `StopInstanceRun` stopped, beside its `task.failed` terminal with
`contained_task_cancelled`, which a console built on v0.12.53 cannot decode (offline the page that holds
it fails whole, online `runtime_receipt_decode_failed`) and this one decodes; from v0.12.55 the Runtime
stops a scheduled run too, asked by actinglab `task stop` or the Lab's tool, while MCP `ac_stop_run` and
actinglab `run stop` still refuse every scheduled run, and this console's button for a scheduled run is
Close This Task, which closes the task and then stops this run (#429 UI-3e3, UI-3e2b, see the rescue bar
under "Launcher"); v0.12.54's configuration revision 28 adds the value `auto` of `idle.action` and the keys
`idle.return_home_min_gap_ms` and `idle.stop_emulator_min_gap_ms`, each also per application (#386 IDLE-2),
and `instance.<instance id>.scheduling.pool_lines` (#428 SCHED-C1e), every new key `hidden` in `ui_tier`,
so the settings page shows no new row; the settings page shows `auto` as "choose by the idle time", and
an application's rules panel says "It is now “choose by the idle time”, which is not offered here" and does
not offer it; the requests `PackScheduleView` and `EditPackSchedule` gained the success codes
`request_pack_schedule_view_completed` and `request_edit_pack_schedule_completed` (#429 R-8), and the
console reads an application's `PackScheduleView` and writes `EditPackSchedule` of the application's own scope
(the Daily Tasks switches, below, and the rescue bar's Close This Task, which writes the same row); `contained_task_state_invalid` says what was invalid with the optional values
`state_problem` (vocabulary `state_problem`: `held_state_unusable`, `no_move_from_page`,
`runtime_invariant`, `transition_refused`), `phase_id`, `package_id`, `page_id` and `pack_operation_id`
(#428 DIAG-SI), `runtime-outcomes` still 1; in the outcome-code catalog it embeds five codes (those two
success codes, `consumption_fact_unusable`, `policy_fact_rows_exceeded` and
`selection_decided_on_lower_bound`), nine keys, the vocabularies `consumption_source`, `lines_source`,
`list_max_bound` and `state_problem` and the token `list_bytes_exceeded` of `reading_problem`, with no
code retired, removed or re-categorised and no `console_` or `setup_` name; the ledger crate pairs a
stopped run's record with its `task.failed` terminal and recovers such a run as `stopped` (R-6b); policy
and selection-policy, which runtime-client links, gained the lines of a pool per application (SCHED-C1e), a
run's consumption read from a fact (#428 SCHED-C1f1), a no-progress guard held only for its own cause
(#428 SS-4b) and the lower bound of a list maximum (#428 S168-LB1b); runtime-client gained the read by
key prefix and reads a stopped run's summary;
ledger-forensics, artifact-store and runtime-database have the same source, and the defaults file
runtime-config and ledger-forensics embed only gained the two idle defaults (600000 and 7200000 ms),
which ledger-forensics does not read; the Runtime's `Cargo.lock` is unchanged and no external crate moved;
v0.12.53's #429 R-6: the contract crate gives the request `StopInstanceRun` its success code
`request_stop_instance_run_completed`, so a console built on it checks the receipt of a stop a v0.12.53 Runtime
completes, which one built on v0.12.47, where the kind had no success code, would mis-check; a stop refused for a
run the scheduler or the Runtime itself started, `scheduled_contained_task_not_client_cancellable`, names who
started it with the key `run_origin` (vocabulary `run_origin`: `policy`, `host`); from this version the
console's Stop This Run on the rescue bar stops a run another tool started (see after Pause This
Application's Scheduling); since v0.12.47 the interfaces the console meets have not moved (`actingd-config` [5, 27],
`ledger` [3, 7], `runtime-client` [3, 6], `StopInstanceRun` being a revision-3 kind; `package` [3, 8],
since v0.12.50, is acsetup's), the contract crate otherwise only gained the runtime fact
`config.catalog_provenance` (#428 SCHED-C1b), the list readings under `inventory.list.` (#428 S168-4), a
`schedule.json` rule's fixed value (#428 SCHED-C1a) and the names a replacement in place leaves in `tables/`
(#428 TB-R1), none of which the console reads, and in the outcome-code catalog it embeds ten codes (among them
`request_stop_instance_run_completed` and ISO-START-1's `policy_settlement_facts_skipped`), seven keys, nine
locations, the vocabulary `run_origin` and new tokens of `install_caveat`, `install_operation_kind`,
`install_refusal`, `install_step_kind` and `reading_problem`, with no code retired or removed and no `console_` or
`setup_` name; the ledger crate no longer lets a time bound drive a page's statement (#422 QP-1: the same rows in
the same order), settles a run without a terminal whose one release is its own as interrupted also when it wrote
effect or input records (#428 UNSET-2), and adds `host.capped_episodes` to the default
`ledger_observer.tag.workbench_patterns` (#428 SCHED-C1d), at ledger revision 7 still; runtime-config's source
changed only in a test and the defaults file it embeds only by that same pattern, so the key table's keys and
`ui_tier` are v0.12.47's and the settings page shows no new row; policy and
selection-policy, which runtime-client links, gained the capped spending order's trigger line and its episodes
kept across a start (SCHED-C1c, SCHED-C1d), fixed values (SCHED-C1a) and a table maximum over a list
(#428 S168-5a); runtime-client, artifact-store and runtime-database have the same source, and so has
ledger-forensics, whose embedded defaults file differs only by that same pattern, which it does not read;
v0.12.44's #407 GPU-1: configuration revision 27 lets the `vision` section name DirectML
(`vision.execution_provider` `directml`, `vision.directml_device`, `vision.gpu_fallback`); the section takes
effect at the next Runtime start, is no key of the key table, and the console neither writes nor interprets it,
so the settings page shows no new row and a file that names them is within the console's `actingd-config`
[5, 27]; since v0.12.43 the contract crate otherwise only gained value keys, the runtime fact
`config.catalog_warnings` (#428 CW-1) and the OCR node placement report v2, none of which the console reads, and
in the outcome-code catalog it embeds the warning `vision_gpu_unavailable`, the scheduling codes `pool_line_held`,
`pool_lines_invalid`, `pool_lines_unvalued` and `capped_spend` (SS-2h), the Lab codes `lab_operation_check_failed`
and `lab_operation_completed`, the vocabularies `gpu_unavailable_reason`, `gpu_fallback` and `pool_line_hold` and
the provider `directml`, with `watchdog_launcher_spawn_failed` and `resource_check_release_retired` retired;
`runtime-client` reads official OCR evidence on DirectML and keeps the Runtime's answer to a Lab operation whose
check failed, neither a request the console makes; policy gained the business tier's turn across applications
(SS-2f) and pool lines with the capped spending order (SS-2h); ledger, ledger-forensics, runtime-config and the
other Runtime crates the console links are unchanged;
v0.12.43's #404 FS-3: ledger revision 7 adds the confirmations `tracked` and `track_lost` of a `task.selection_evaluated`
record, which only a select step of a package declaring `confirm: "track"` writes and which a console built on
revision 6 cannot read, so the ledger page that holds one fails whole; since v0.12.40 the contract crate
otherwise only gained the performance status's optional members `memory` and `vision`, #407 PERF-READ,
`runtime-client` revision 6, a status the console never asks for, and in the outcome-code catalog it embeds the
warning `perf_memory_unavailable`, the value keys `confirm` and `shift_px` and the new vocabulary `selection_confirm`; artifact-store's frame stores
count what they hold for that status, and the other Runtime crates the console links are unchanged;
v0.12.40's #402 HS-5: a switch to MuMu native touch no longer needs the game running, and a fence that the
instance's own backend open caused no longer refuses a switch, so "Use File Value" on the settings page can lift
it once the file's backends pass their self-check; v0.12.39's ledger revision 6,
#402 HS-2b, lets the console read the lifecycle record
`device.backend_switched` the Runtime writes when it switches an instance's touch and capture backends while it
runs, which a console built on revision 5 cannot read; the settings page switches each instance's two
backends (in its row of the table of the applications since #524 509m) while the Runtime runs, #402 HS-1 to HS-4, and waits for a switch's answer as
long as the contract's `BACKEND_SWITCH_WAIT_MS` and the client's IO margin say;
with v0.12.38's frame reads off the ledger writer, #422 RA-1, and Workflow #432 AGT-1b's optional status member
`agent_wake`, which the console reads and does not show, on top of #429 R-0b, R-4, R-11, R-7a and 114-A; it keeps
v0.12.32's bounded offline opening), which speaks the 0.12 protocols (`runtime-client` revision 14, ledger revision 9):

```
rev = "8923a70191337bb656df6dc707a138ff3c0b0009"
```

The six crates (contract / display-adapter / ledger / ledger-forensics / runtime-client / runtime-config) share this one rev.
The embedded typed client reads optional `resource_dispositions` groups in online lifecycle-failure
pages; the offline ledger reader accepts them in full failure and `ResourceQuiescence` records.
Historical records without the field keep their meaning. Strict validation and explicit read errors
remain. The UI still uses `ProjectionProfile::Ui`: supplied failure groups remain visible under its privacy rules;
observed-phase groups are available through full events/Forensic, not the UI projection.
The embedded ledger reader also uses the shared recovery lifecycle contract: preparation triggers
link their preparation event, and task triggers retain their task/run links. `environment_ready`
and package `recovered` remain distinct outcomes. These details belong to full lifecycle records;
the public UI projection and the page's `run_recovery` groups keep their existing shapes.
Producer, Tools and UI releases must use this contract together.
`Cargo.lock` is checked in; CI runs `cargo build --locked --release --workspace` on windows-latest and
ubuntu-latest. The closure contains `rusqlite` (bundled), so both need a C compiler. CI builds pull
requests and pushes to branches other than `main`; a push to `main` builds nothing. A release is on
demand only: Actions → release → Run workflow (or `gh workflow run release.yml -f bump=patch|minor|major
[-f version=X.Y.Z] [-f source_sha=<sha>] [-f prerelease=true] [-f dry_run=true]`) builds the chosen `main` commit and publishes
`acui-windows-<sha>.zip` with `SHA256SUMS` as this repository's Release `vX.Y.Z`, its tag on that exact
commit; with `prerelease` (always for an `-rc.N` version) it is a pre-release, never marked Latest; the
version exists only in the tag.

## What changed

- **The contract decides the classification**: the six tabs are the contract's six `LedgerView`s. Which
  tab a row belongs to is read from the `views` that event on the page carries. The number on a tab
  **appears only on the current tab** and is that view's **number of loaded rows**; the read face does not
  give a total per view, so no numbers are placed on the other views' tabs.
- **Filtering is a ledger query**: view, severity lower and upper bounds, source module,
  `correlation_`/`request_`/`run_`/`task_`/`instance_` id are assembled into one
  `EventQuery` — never a time condition, on either read face: the time cursor is where reading starts,
  not a filter (below) —
  and the ledger is queried again at the **same snapshot position**; it does not filter the
  rows already held locally and then call itself a ledger query (the one stated exception is the
  performance monitor, below). An id must be a complete canonical id,
  otherwise it states that a complete identifier is required. The "source module" options are **rebuilt
  from the loaded rows on every load**, and the selected item is resolved by **module name** — the list
  changes, and an index is not a statement that keeps.
- **Application filtering by port (offline read face only)**: an ADB port is the identity of an emulator
  instance. At startup, at the same snapshot position, the `runtime.instance_bound` facts are read
  **once** via `actingcommand_ledger_forensics::instance_bindings`, yielding **every** `instance_id`
  **ever bound** under each port (in first-binding order). Selecting a port in the "port" dropdown queries
  the ledger again at the same snapshot with that whole group of ids as `EventQuery.instance_ids` — the
  whole group together, never split, never only part of it; "all applications" clears it. The dropdown items
  are in ascending port order and state the port number and the abbreviated application id of the most recent
  binding, with ` +n` appended when one port has more than one id. Port and `instance_` id are mutually
  exclusive: if both are given, the filter error line states it outright, with no default precedence.
  When the ledger holds no binding facts, the box has only the item "no binding records" and is disabled;
  when there are binding facts but not one of them gives a port (serial-port configurations and the like),
  the box has only "all applications" and is disabled — in both cases the id box can still take an
  `instance_` id directly. When reading the bindings fails, the box holds only the read face's error code,
  and the application card states that code too; under the online read face the same box picks an application
  instead (next item). With a port selected, the application card additionally states the application alias,
  the port, the source (`physical_device` / `fixture_simulation` verbatim on the lower layer), the number
  of bound ids and the sequence number of the most recent binding; the severity counts and the row count
  still come from the re-queried rows. Rows gain a "port" column: an event with no application
  association says "host"; one with an association whose id's most recent binding gave HOST:PORT says the
  port number; one with an association but absent from the port table (fixtures, serial-port
  configurations, no binding seen) says the abbreviated application id — no port is invented.
- **Application filtering online**: online there is no binding read, so the same box lists the applications
  the Runtime's status read reports now: "all applications" first, the default, then one item per application
  in the status's order (by alias) — its alias, and " · port N" when the status states that application's
  ADB port; a serial-configured application, or one without an ADB target, gets its alias alone, and no port
  is invented. Only the ids that status reports are listed; the ids a port was bound to earlier belong to
  the offline read face. Picking one queries the ledger again with that one id as
  `EventQuery.instance_ids`, every page bounded as every online page is (`from_sequence` and
  `to_sequence`, limit 256, at the pin), for the timeline, "read earlier" and following alike; "all
  applications" clears it. The list is made again at every status read: at open, on a jump to the latest,
  and after a resume a person sent; following reads no status and leaves it as it is. When that read no
  longer reports the picked application, or it or the fact snapshot read with it fails and so cannot confirm
  it, the pick goes back to "all applications", the filter error line names the application, and the rows read
  under the pick go: the view is read again from the pin (after a jump to the latest that could not move
  the pin it stays empty, beside the jump's error, until a person reads again). A pick carried into a
  reopened window is checked the same way. A status read that reports no application leaves the box saying
  so; a failed status or fact snapshot read leaves it saying the applications were not fully read (status or
  fact snapshot), see the application card; either way the box is disabled, and the id box still takes an
  `instance_` id. A picked application and an `instance_` id are mutually exclusive, as offline.
- **Task filtering online** (Workflow #512): the task box stands beside the application box on the filters'
  second row (#509: level, module and the performance switch on the first; application, task and id on the
  second, each box named). Until an application is picked online it is greyed out and says to pick one
  first. With one picked, it lists that application's tasks as the Daily Tasks tab reads them (the one application's
  `ScheduleExplanation`, with its candidate rows): "all tasks" first, the default, then the task selected
  for the application and its candidate rows in the Runtime's order, each once, by the name the Daily Tasks
  tab gives it, with the task id beside it where two share a name. A task the application no longer
  schedules is not listed, though its runs stay in the ledger. Picking one queries the ledger again with
  its task id as `EventQuery.policy_task_prefix` beside the application: the Runtime keeps the records of the
  scheduled runs whose policy task id starts with it, AND with every other filter, for the timeline,
  "read earlier" and following alike, so the view shows every run of that task one after another; a run
  started by hand and a record of no run are not kept. "All tasks" clears it, and so does any change of
  the application pick, a status read that takes the pick away included. The list is read on a thread and a
  connection of its own, each time the application is picked; while it is read, and when it cannot be, the
  box holds one item that says so and is disabled: the read's code (picking the application again reads it
  again), an application with no task now, or a Runtime that cannot take a task. A Runtime whose build
  manifest declares `runtime-client` below 20 (before v0.12.130) cannot decode the query member and ends
  the connection, so before the list is read the console reads `interfaces.speaks.runtime-client` from
  the `BUILD-MANIFEST.json` beside the Runtime's programs, in the folder of the `actingd.exe` this run
  resolved (a single-location root's `runtime\`, or the folder acui.toml's `actingd_exe` names; never
  under the state root, which a configuration may put elsewhere): below 20 the box names the revision, and
  a manifest that cannot be read, or a run that resolved no `actingd.exe`, is said in the box and written
  to the technical log. The pages' sampling evidence below goes by the same manifest. Offline the box is
  greyed out and says the offline face takes no task.
- **Problem report** (Workflow #467 UI-RPT-1): on the Errors tab a row under the filters offers "Export
  Problem Report…" and a "With Screenshots" box, ticked when the window opens. A press takes the
  application the application box picks (online its alias, offline the ADB port it picks; every
  application while it picks none) and the box as they stand, asks for a folder in the system's folder
  dialog, and runs the installation folder's own Lab on a thread of its own, as `Lab-救急`:
  `report export --view errors --since 24h [--instance <x>] --out <folder> [--no-frames]` (Runtime
  `contracts/problem-report.md`). It is not run when the folder lies inside the installation folder or the
  state root (each path as written and as the system resolves it), in root mode while the Runtime at the
  state root is not the root's, while an installer operation is under way at the root, or when the console's
  paths lead to no installation folder (it was opened from none and its settings name no installation's
  Runtime); the line says which. Meanwhile it says what it exports and how long it
  has waited; then where the archive is, with "Open Folder", which shows it selected in Explorer, or the
  Lab's refusal in its own words. Nothing is sent anywhere: the Lab writes one archive into the folder
  picked. The press, the folder, the Lab's command line and whole answer, and what it came to are in the
  technical log.
- **Reading from the latest end**: the ledger query has no descending order, so the timeline reads
  backward windows down from the pinned position, starting at 256 positions. A window that size holds no
  more events than one page's event limit, so one query reads it, every filter applied by the ledger. A
  window that comes back with fewer than 64 events doubles the next one's span, up to 4096 positions; one
  with 128 or more puts it back to 256. A wider window, and any the reply's byte limit or the Runtime's
  read budget cuts short, is read by following the cursor, whole — so one fill can add more rows than it
  aims for — in at most 64 pages; a window still going on past that stops, as `console_window_page_limit`,
  and is not shown as read. Online, every page query — the window's `from_sequence` and `to_sequence`,
  a limit of 256, at the pin — is answered by the Runtime's ledger reader pool, off its writer (#422 QR-1; a frame's artifact lookups
  too since v0.12.38, RA-1), and still costs the Runtime a read and a verification per page, so one fill
  reads at least one window
  and starts no further window once it has 256 more rows, has read position 1, has read 16 windows or has
  run for one second. Rows are listed
  **newest first**; "read earlier" at the bottom continues below what is loaded. The top bar permanently
  states the positions the loaded windows cover ("read positions A–B"), with "source incomplete" appended
  when a window's page said its read was incomplete — except a page that only the Runtime's read budget
  stopped (#411 A51): its cursor goes on, and the window follows it. At a pin of 0 the ledger holds no
  record: no page is asked, and the top bar says the ledger is empty. Two lines of the application card count,
  over the loaded windows: "Pages Read", the windows and pages read, then ("locate N") the point reads,
  one page each, that located the time cursor this view starts from (0 to 8; 0 when it was located before
  at this pin, or no cursor is set); "Pages Cut", the pages the read budget
  cut short (`read_budget`; their cursor read the rest) and the pages stating a run whose recovery context
  the budget cut (`context_limit`): counted, never dropped. The span's own point reads are not counted on
  the card.
- **Jump to latest, follow latest (online only)**: "jump to latest" reads status and facts again —
  neither read appends a ledger record, and no page is asked — moves the pin to the head they state
  (above), clears the time cursor and starts the view over from the new pin; when neither states a head,
  the pin stays and the view's error says both reasons. "Follow latest"
  first catches up with one fact-snapshot poll, without the status read, then every 5 seconds reads the Runtime's fact
  snapshot — its in-memory fact store, stated at the ledger's latest position, which costs no ledger read
  and writes nothing. Only when that position has moved does the pin move to it and are the windows
  between the old and new pin read onto the top of the view, with page queries; the loaded rows, the
  selection and a frame being read stay, and the task facts come from that same snapshot. The span's end
  follows the pin: taken from the newer windows when they hold the event at the pin, otherwise one more
  point read of the pin; a span read that failed is not asked again by a tick. A failed tick shows as
  "following latest: …" beside the view's own error; a failed poll stays until a later tick gets past it,
  and a failed page read also stops the following — a Runtime refusing the query is not asked again every
  five seconds — until it is turned on again; so does a page that failed a fill.
  Offline there is no running Runtime writing newer events, and both controls are off.
- **The performance monitor's routine events are hidden by default**: they would bury everything else.
  Unless "show performance monitor" is ticked, the performance monitor is picked as the module, or the
  Health tab (made of these events) is open, the query asks the ledger to leave out the two types that are
  `Info` from every writer — `perf.pressure_ended` and `perf.monitor_recovered` (`exclude_event_types`)
  — and the console drops the performance monitor's other events **below Warning**, `perf.summary`
  among them, from each window it reads. `perf.summary` stays with the console because the capacity
  monitor writes it as a warning or an error under disk pressure. The top bar says how many were dropped;
  the two types the ledger leaves out are not counted. The performance monitor stays on the module list
  while any are dropped, so it can still be picked. Its warnings and errors (disk pressure, high
  pressure, stutter, degraded monitoring, a summary under pressure) always show. The row and level
  counts on the card cover the loaded rows only. A Runtime before `51ba5565` does not know `exclude_event_types` and refuses the query while
  events are hidden; ticking "show performance monitor" reads it.
- **Recovery grouping comes from the ledger**: the `run_recovery` carried on the pages inserts a group row
  above each run's newest row, showing the state the ledger gives (recovered / unresolved / unknown),
  the grounds (row N failed, row M recovered) and the gaps; failure rows the ledger judges recovered are
  collapsed under the group row with a "recovered" mark. This is read-time grouping, not a rewrite of
  failure events. Across pages it **merges by run id**: a later page only adds evidence into it, positions
  given by earlier pages are all kept, and "recovered" rows already collapsed are not re-expanded by a
  later page.
- **Short bursts of alike rows fold into one line**: among the rows outside a recovery group, 3 or more
  alike rows in a row, each at most 120 s from the one before, show as one line: the newest row's
  columns, then a capsule "#oldest–#newest · ×count Folded · Click to Expand". Alike means the same
  linked application (or none), event type, level, top outcome code and "stopped" mark, by the ledger's
  values alone. A click opens the line in place, each row on its own line as usual (milliseconds and
  link id included), and the capsule says "Click to Collapse"; a second click closes it. An open burst
  stays open as newer or earlier rows join it; a new filter, tab or time cursor reads the view anew with
  every burst closed. While the selected row is inside a closed burst, the highlight is on its line. This
  is display only: every record stays in the ledger.
- **Time cursor (both read faces)**: "Show up to" picks a ledger **position** to read down from, never a
  time condition; no page of the window, online or offline, carries one. The slider's starting position
  is the state it represents — the far right is "all", the view reads down from the pin — and the first
  drag narrows. The handle picks a time between the committed span's two ends (above); the label follows
  it at once as "≈ that time", and following stops. Once the handle has rested for 0.4 s (a tab switch or
  "read earlier" meanwhile goes first), the view locates that time as a position: at most 8 point reads,
  each one page of limit 1 bounded to one position (`from_sequence` = `to_sequence`) between position 1
  and the position the span was last read at, at the pin, without run recovery, every one within the
  online bounds above. Each read goes where the time would fall if the events between the two nearest
  times known on either side were even in time, or halfway when those two times are equal or out of
  order; the position whose event's time is nearest the time picked wins, and an exact match ends the
  reads early. The view then reads down from that position in the usual windows, and the label shows
  that event's own time, "≤ time". The same time at the same pin is not located again: a tab or filter
  change reads from the same position with no point read. While locating, the busy line says which page
  of 8 it is ("Locating Show Up To: Page n of 8"), and the card's "Pages Read" line counts them
  ("locate N"); the busy line and the error name the control by its caption, "Show Up To".
  **The position is approximate**: a
  record's time does not always follow its position (#411 A24 — a run's diagnostic artifact records are
  appended when the run ends but carry its start time), so a point read can land on such a record and
  pull the search aside; the label's time is what was actually read there. Offline this differs from the
  earlier time upper bound, a time condition on each query: events below the position with a time after
  the one picked are no longer hidden. A point read that comes back without the event its position must
  hold — cut short by the Runtime's read budget, or with none there — stops the locate, loudly, as
  `console_time_locate_failed`: the view reads no window from a guessed position and stays empty with
  that code until a person reads again; a point read the Runtime refuses (above) stops it the same way.
  Read Earlier is not offered then, as no window was read: the line says to move the handle again or
  change the tab or a filter, which locates it again, or to drag it back to the far right, Jump to Latest
  (online) or reopen, which read without it. The handle back at the far right, a jump to the latest, following
  turned on and a reopen all clear the cursor.
- **Row types are no longer mirrored**: `acui-rows` re-exports the contract types directly, and only adds
  display functions such as local time, id abbreviation, wire codes and the display-name dictionary.

## Frame material: read, but only what is verified

The console **does** load frame bytes, but only through the material read face, and only within this
rule:

- Only the `capture.frame` artifact of **the frame the selected event was taken on or acted on** is read
  (see "Every row on its frame" below), on demand, one at a time.
- Offline, one `read_material_complete` call reads the whole object and verifies its length and sha256
  before any byte is handed over, within a 30-second deadline. Online,
  `RuntimeClient::read_material_complete` does the same over the Runtime's verified ranges, with the same
  deadline (checked between ranges); if any range is not `verified` it stops, and the unfinished assembly
  is dropped.
- The whole-file limit is 8 MiB on both faces, the read's own `max_material_bytes` (the bound the console
  kept while it still assembled 64 KiB ranges itself, 128 of them); an artifact beyond that is refused
  outright, with a statement.
- An iOS handset's frame (Runtime v0.12.75 on, #479 F-3a): with `<root>\tools\acib.exe` in place, a
  picture's refresh (`ObserveReadonly`) gets one, whose answer names the capture backend
  `acib_screen_capture`, which this console's library reads (revision 13 and later), and its frame is
  read as any other, the 8 MiB limit included. The Runtime gives it as an 8-bit sRGB frame, in the orientation the
  phone gives it, not turned; an all-black picture is no frame (`capture_frame_all_black`), and any other
  failure is `capture_backend_operation_failed` with the cause `capture_ios_failed`. The Runtime's
  release does not ship `acib`.
- When an artifact has been evicted, only the eviction facts are shown (disposition, intent/outcome
  position, the position observed up to); the file is not touched.
- On a read failure, the state and safe error code the read face gives are shown.
- Reading is done on a background thread, and every request carries a token; if a slow read returns after
  the selection has changed, it is discarded. **A stale or unverified image is never displayed, at any
  time.**
- Reading is done by one background worker thread, **only one at a time**. Offline the whole-object
  read cannot be stopped midway: a displaced one runs to its end, bounded by the 8 MiB limit and the
  30-second deadline, and its result is discarded. Online the client asks between ranges whether the
  read is still wanted, so a displaced one stops at the next range. A request displaced while it still
  waits for the worker never starts.
- Decoding uses only `image` (with only the `png` feature enabled, version pinned in the workspace's
  `[workspace.dependencies]`). The program decodes only two kinds of image: frames read back this way,
  and its own application icon.

The geometry overlay shares one coordinate system with the frame, sized in this order: the frame extent
the ledger formally states (`frame_extent` of `task.effect_intent`, the frame extent of
`task.geometry_observed`), else `frame_width`/`frame_height` in the payload, else the size the frame's
recognition or effect intent states (see below), else the pixel size the
verified frame decoded to, else the overlays' own extent. The decoded size belongs to the frame request
it came from: reselecting the event or reading earlier keeps it; switching events, clearing, or a
failed read drops it.

### Every row on its frame

A step's events name their frame in `links.frame_id`: the capture, the frame's `artifact.created` /
`artifact.verified`, the recognition, the effect intent. The frame pane shows that frame for any of
them, and for the step's other events through the effect intent that shares their `action_id`. A
physical input (`input.*`) does not carry its frame under the `Ui` profile — its `before_frame_id` is
projected away — so its frame is the one of the last effect intent of its run before it; the sentence
under the frame says which event the frame was taken from. The frame is found among the loaded rows
first; only when they hold no capture of it are the frame's own events read, by the reader thread, with
one query by frame id (the note under the frame says so while it runs), kept while the pane stays on that
frame. Online that query also carries the application the event naming the frame links, when it links one,
and reads only the positions within 65,536 either side of that event, within the pin — a capture's
diagnostic records are appended when its run ends, so they may lie well after it; when that window holds
no capture, the note says in which positions it looked ("no capture of this frame between positions A
and B"), not that the ledger holds none. Offline it is the frame id alone, as before. A failed or
incomplete read is stated in the frame note under the frame and is never asked again by itself: the next
reload (not "read earlier") clears it, and selecting the row again reads it again. The material reader is the one the reader thread hands the frame pane; when a frame read latches
the material connection, the reader thread makes a new one at once, and the next frame read uses it.

On the frame, beside the event's own geometry:

- **The page label** above the frame, beside its title: the page the recognition on this frame matched,
  or that it matched none. On the frame it would cover the page's own header targets.
- **The tap mark**: a white-ringed dot centred on each point of the step's effect intent (`action.x, y`; a
  swipe or drag has one per point). It replaces the event's own `action` geometry, which would draw the
  same input twice; an effect intent's `action` is never drawn as it is (with no frame in the pane, only
  that effect intent's own converted points are), and the payload's JSON keeps it, in base pixels, as
  recorded. The effect intent keeps its points in the package's base pixels, while the frame, its
  `frame_extent` and the target boxes are the device's (Runtime `contracts/display-adapter.md`, section 10,
  "Records"), so the points are put on the device frame by the run's geometry record in effect: the run's
  last `task.geometry_observed` record before the effect intent, read as `actingledger task-evidence`
  reads it, and converted by the one function that reading pairs inputs by (`ledger-forensics`
  `input_as_sent`); the console has no conversion of its own. That function builds the map again from the
  record, under the layout rule the record declares (the game's or the application's: its `scale_by`,
  `scale_area` and `anchor_area`, and the insets its frame carried when the rule measures on the safe
  area), so from UI v0.12.45 on a translated frame, a special resolution such as an iPhone's 1334×750
  under a rule by height, has its points drawn too, where before it said "this step's input was not
  converted". When that record names no `display_map` (the plain identity; no earlier one counts), when
  the run has no such record before it, or when the effect intent states no `frame_extent`, the points
  are drawn as asked: base and device are one. An input the product refuses (a point outside the base, a
  frame of another shape without a rule) has no point drawn, and says "this step's input was not
  converted". From UI v0.12.49 the pages the console reads ask for each effect intent's sampling
  evidence (`with_sampling`, `runtime-client` 22): offline always, online of a Runtime whose build
  manifest declares 22 or later (v0.12.137 on; a manifest that cannot be read asks nothing, and the
  technical log says why). With it each point is converted with its box, as the Runtime sends it: by the
  box's zones, one whose pixel rounds outside the box's device box moved to that box's nearest pixel, and
  for a box with no whole device pixel the one holding its centre (section 10, "Points"); an input drawn
  outside its box is sent nothing and has no point drawn. Without it (an earlier Runtime, or a record
  that keeps none) each point is converted without its box: it takes the zone of its own place and is
  bound by the frame alone, so the console may draw a point one device pixel from where it was sent, on a
  box's edge; and where a box crosses a third line so that its centre lies in another zone than the
  point, by the room the translation leaves between those zones: 1 column on 1334×750 by height, 140 on
  1560×720. A vertical-brake drag
  under a scale is drawn as the drag with a pause and a brake the product sends, three points; a path
  drag through each point it passes, as the product sends them (as asked under the identity). The target
  boxes are the device frame's pixels already (section 8, "Evidence"), and are not converted.
- **One sentence** under the frame, per input meant on it, with the device pixels its points are drawn at:
  "Step 0 notice_close: recognized `<game>/news`, tap (1142, 102)". One not converted says "tap, this
  step's input was not converted", and one whose run's map is not known the reading line below, after its
  name the same way.
- **The recognition target boxes**: the targets the frame's latest recognition evaluated
  (`task.recognition_completed.targets`, those of the matched page or, with no match, of the first
  candidate), each in its `region`: solid green when it passed, dashed amber when it did not, labelled
  with its `target_id` and role. A keyword-only target has no region and is not drawn; the sentence
  counts all of them ("… (3 of 4 targets passed)").

What the tap marks' conversion reads: one query more per run, `task.geometry_observed` filtered by its
run id, back to the run's start and no further. In the ledger window, when the selected event's frame
has an effect intent (or the selected event is one) whose run's display map is not known yet, the reader
thread reads it once, without run recovery, through its cursor: online by the application the effect intent
links, the run id, that one type and the positions 1 to the pin; offline by the run id and the type alone
(offline a frame's lookup reads by frame id alone too). A run is read once per window session, and again
only when the pin has moved and an effect intent of it lies past where the last read reached. While it
reads, the note under the frame says "reading this run's display map…" after the input's name (the busy
line "Reading This Run's Display Map…"); a read not whole says "this run's display map was not read whole;
this step's points are not drawn", a read that failed "this run's display map could not be read, so this
step's points are not drawn: …", the read's own words last, and neither is read again by itself: the
next reload (not "read earlier") clears it. On the live picture a run is read the first time an input of
it is to be drawn, up to where the polls go on from, in pages of 64 rows, at most 4; from then on the
polls bring the run's later records with them (they ask for that one type more, and no page more), and
only after a poll that was not whole are the runs behind, each read again when an input needs it. A read
that came back not whole leaves the line "This run's display map was not read whole (see the technical
log); this step's points are not drawn" under the frame, and an entry in the technical log naming the run,
which makes the windows show where the log is; one not converted says "This step's input was not
converted"; nothing is written on the frame. A read that failed writes no line under the frame: like a
poll that failed, it stops the round, the picture says "Following paused, retrying", and the run is read
again in a later round. The end-of-run read count calls it `run maps`.

## Running

```
acui [--root <install_folder>] [--state-root <state_root>] [--source <auto|offline|online>] [--tab <events|observation|changes|errors|health|lab>] [--page <main|settings>] [--account <application_name>] [--lang <zh|en>]
acui --help
```

The main window is the **workbench**. Its top bar has a lamp with the Runtime in plain words, Start, a
"Troubleshooting and Ledger" button and, at its far end, Settings; before them (#524 509l) the text
size's three choices and "Background and Cards" (#524 509o), which opens a choice card of the three
looks, light, dark and black; these write what the settings page's boxes
write, and those boxes follow them. When one row cannot hold them all (#524 509u; English and the
larger text sizes are likelier to), the text size's choices through Settings move together to a second
row, at its right, the lamp, the status, Start, the two held buttons and the performance button staying
on the first: so every button, Settings among them, and the Runtime's status show at any window width
and in either language, none pushed out of the window; the status's words give way first, but never
all of them. Under it is the plain-words result of
the last press. Then one of two pages. The main page has two columns: the left one is for the instances and their applications,
with an "Add Application" button that opens a panel which only shows, in the page's place (see "Application
configuration"); the right one has the
settings file's problems, what falls short of the theme and, only when it cannot be written, the
technical log. Settings switches
to the settings page, where the same button reads "Back to Workbench": first those same lines, with
where the technical log is, then the
Runtime's settings, then "Runtime" (Request Shutdown, "Start the Runtime again automatically") and
"Appearance" (the text size, the language, the theme, and the look). The Runtime's settings come from the running Runtime (read again on going to the page), in two
groups, "Everyday" and "Advanced": which keys show and in which group is the Runtime's own tiering, and the
four settings of the performance preset are only on the top bar. Each says its value, where it comes
from, how it is changed (shown only for now, changed under that application's Auto Rules on the main page,
changed in the configuration file with a Runtime restart, or set by the installer) and when a change
takes effect; one the file does not name and that has no default says "not set" rather than being left
out.

The table of the applications (#524 509m) heads the Runtime's settings: one row for each application the newest
`Status` lists, in its order, the applications of one instance under a line of the instance's own, as the
left rail has them; which applications there are is the Runtime's answer, and none is named in the console.
Its columns are the application, its own quiet times, whether the Runtime starts and watches its emulator,
what it does when idle, its touch and capture backends (one column, each on a line of its own after
its short name, so that the longest name shows whole), and Connection: whether the instance's
emulator ran when the Runtime last read it, with when (on an instance's line, the newest of its
applications' readings, in the same column as the applications' own would be), which is never said
as how it is now. Each heading says what its column holds
while the pointer rests on it, and each of the three settings' cells where its value comes from, how it
is changed and when a change takes effect; a dash is a setting the Runtime reported none of. The Runtime
reports no port of an application, so there is no port column. The three settings are changed where they
were, under the application's Auto Rules on the main page, and the two backends in the row, as below. Those
three of an application the `Status` does not list stay rows of their groups.

What an application does when idle (`idle.action`, under its Auto Rules) is picked among "Do Nothing",
"Close the Game" and, since Workflow #526, "Rest at Home" (`return_home`): with no task near, it goes to the
game's home page, and never closes the game or the emulator. An application that shares its device with others
(a `device_group` of several) is offered only "Do Nothing" and "Rest at Home", and its device rests or not by
the setting of the application in front. An application on a phone of its own is offered the same two:
"Rest at Home" neither wakes nor unlocks the phone, and when the phone cannot be used at that moment the
application does not rest, nor tries again until it has had work. "Close the Game", which is the Runtime's
default, and "choose by the idle time" do nothing on a phone: where one is set, the panel and the settings page
say so beside its name. When the kind of device cannot be read, "Close the Game" is not offered, and the panel
says why. "Rest at Home" is offered only when the Runtime's
`BUILD-MANIFEST.json`, beside its programs, declares `actingd-config` 57 or later (58 for an application that
shares its device); else the panel says that the Runtime does not take it yet, or that the manifest cannot be
read. "Stop the emulator" and "choose by the idle time" are only shown, never offered. The console declares
`actingd-config` [5, 58] since then.

While the idle action in effect rests ("Rest at Home", or "choose by the idle time" on an emulator), the panel has
under it "Rest at home when free for at least" (`instance.<instance id>.idle.return_home_min_gap_ms`): the least
time to the next task at which the application goes to its home page. Type whole minutes and press Save, or press
Back to File Setting (an empty field saved does the same); each press sends once, with no question. A value that is
no whole number of minutes is shown as it is, such as "1 min 30 s", never rounded, and the field is then empty. The
least and the most are those of the pinned Runtime's own key table. Under "choose by the idle time" it cannot be longer than
the time after which the game is closed (`idle.min_gap_ms`), which the panel says beforehand with how long that is:
one that is longer, or outside the range, is not sent, and one the Runtime refuses all the same is said in words. It
can be changed only when the Runtime declares `actingd-config` 57 or later; else the panel shows it and says why not.
The settings page has it, under Everyday, as a row of each application whose idle action uses it. The section's own
key (`idle.return_home_min_gap_ms`) is never shown nor sent.

Under them, when the Runtime's `BUILD-MANIFEST.json` declares `actingd-config` 70 or later (Runtime 0.12.193,
Workflow #526 standby), the panel has "Standby Package to Rest By" (`instance.<instance id>.idle.standby_package`):
the package the application runs and is left on whenever it would rest at home. It is read and changed through the
installation's own `actinglab.exe` (`standby`, `standby set`, `standby clear`, run as `Lab-救急`), on a thread of its
own, when the panel first shows it for an application, on Read Again, and after every change; never on a clock. It
says the package in use, or "None set: it rests at home"; whether the application ever rests under its idle action;
and the packages its game registers that it may name, each by its title in the console's language (another's when
it has none in it) with its id and how long one run may take. "This game's packages register no standby package
yet" when there are none. "Also show those that may not be used" lists the registered ones it may not name, in
grey, each with the rule it breaks (`--all`). Pick one and press Use This Standby Package, or press Stop Using It,
Rest at Home; each sends once, with no question and no hold, and with the settings' version the read answered. When
the idle action is "Do Nothing", "Close the Game" or "Stop the Emulator", the panel says beforehand that using a
standby package changes it to "Rest at Home" as well. What a change did is said key by key, and the section is read
again; settings changed since the read change nothing, and are read again and said so; a package the Runtime
refuses is said by the rule it breaks. On the settings page the row "Standby package to rest by" of each application
then says it is changed under that application's Auto Rules. With a Runtime that declares less, or a manifest that
cannot be read, none of this shows.

Everyday starts with the quiet times of all applications (`scheduling.blackout.host`): one line per
time, each with Delete, then Add a Time…, Delete All (asked once) and Back to File Setting, the same
form as an application's own under its Auto Rules on the main page; each change sends the whole list online
once; a start equal to its end is not sent, and Whole Day makes 0:00 to 0:00 the next day. Of the other
rows, only "Days to keep unconfirmed evidence frames" is changed here: type a whole number and press
Save, or empty the field and save to go
back to the configuration file's value (or the default). Only the Runtime judges the range, and a refusal
says what it said; the result has a line of its own under the top bar, naming the setting. A save is
sent once: when its result is unknown, what holds is read again before anything is said, and nothing is
ever sent again by itself. In its row of the table, each instance the Runtime drives (an emulator or a
handset entry, not a fixture) has its touch backend and its capture backend, each
in a drop-down of the backends that kind of instance has (ADB input, MaaTouch, minitouch and, on an
emulator, MuMu native (Nemu IPC) for touch; ADB screenshot and, on an emulator, DroidCast and MuMu native,
or on a handset scrcpy, for capture), with where the value comes from (the configuration file, or set
online, when and through which way, both on one grey line under the row) and the instance's latest
self-check. An iOS handset entry (Runtime
v0.12.74 on, `device.system: "ios"`) names no backend, so its backends' cell is a dash; from v0.12.75 its frames
come from `<root>\tools\acib.exe`, which is no setting either. Apply switches that instance at
once if it is free (waiting at most 3 seconds, the contract's `CONNECTION_PREPARATION_CLAIM_WAIT_MS`): it
reconnects and self-checks on the new backends, and the console waits for the answer up to about 138 seconds
(the contract's `BACKEND_SWITCH_WAIT_MS`, 133 s at the pinned v0.12.81, plus the client's 5 s IO margin; the page takes
both numbers from the pinned crates), and the row says "Switching…" meanwhile. MuMu native touch goes only with
MuMu native capture: picking it brings that capture along, and picking another capture under it first asks
which touch goes with it, then sends both at once. A value set online offers "Use File Value", which is a
switch too (both rows together when clearing one alone could break that pair), unless the file's value is
the one in effect: then the instance is left as it is, and the line says only that the file's value is back.
The result has a line of its own under the top bar, naming the instance, and a refusal says why in words:
the instance is busy (with what), played, fenced, not running, or the new backend did not open (and why: for
MuMu native touch, say, the game package configured for the application is not installed; since v0.12.40 a game
that is not running is no reason, and only a Runtime rolled back to v0.12.39 or earlier still gives it) and the
previous one is back or did not come back either; after a refusal the row's boxes go back to what is in
effect (#524 509m). Nothing is sent again by itself: when a switch's result is unknown the
console waits out that whole wait and until the Runtime shows the instance no longer switching, then says what holds now, with the
instance's self-check. A Runtime before 0.12.39 has no such settings, and then the backends' cell is a dash. After every start of the Runtime its start report is read once: when an update
or a rollback reset settings changed online, the line under the top bar and the settings page say which;
"Got It" hides that line for this start. Online settings kept over a default that changed are said in
small print on the settings page only. A report that cannot be read is tried at most 3 times for a start,
then the settings page says so in red. While the Runtime does not answer, no older value is shown.
"Start the Runtime again automatically" is only shown: each time the settings page is opened,
the root's Lab runs `alive` once in the background (read-only; the watchdog's `install` and
`uninstall` are never run), and the page says "On", "Off", "May not work" or "Cannot be read" of the
watchdog's scheduled task as it reports it, the last two with the reason in the technical log. After
the Runtime started again it is read again the next time the page is opened. The setup wizard's "Run
ActingCommand automatically after sign-in" (page 9) installs this very watchdog (see "Setup wizard acsetup"). Both pages are always there and only one shows at a
time, so what the boxes hold stays when you switch away and back.
The ledger window,
"Advanced Troubleshooting and Ledger History", opens only when asked: from that button, or at the start
when `--tab` or `--source` is given. There is at most one per source (the default `auto`, `online`,
`offline`); asking again restores the one open (Slint 1.17 has no call that brings a window to the
front). `--state-root` alone opens none. A closed ledger
window's reader stops after the page in hand; opening it again is a new window and a new session. Closing
the workbench ends the program, except while an unlock runs (see "Launcher").

The main page's right column has three tabs, **Live View**, **Daily Tasks** and **Goals** (below), before
the alias of the application picked on the left; the tab picked stays for the run, across applications and pages,
Live View being the first. Daily Tasks is that application's task packages, those the Runtime's switch view lists with a
switch at the front of their row (see the next paragraph): one row per package, with its name (its
package id when the game's `pack-catalog.json` gives none; `ui.json` before Runtime 0.12.68, see "Data
source"), "Irreversible" when the Runtime derives it so and "Risky" when its entry there names a risk word
(the word itself is not shown), why it runs or does not run now in a short phrase at the right of the row (#524; on hover a small box says its whole sentence and its code), and its summary there in
grey (nothing at all without one, #524). The
sentence is "Running" (for a direct run, "not scheduled") while the status says the application runs that
package; where the dispatch stands while the task selected for the application is one of the package's;
else the words of the package's first candidate row in the Runtime's own order, chosen by its reason
code (a `benefit_unknown` by its `benefit_gap`, a `pool_line_held` by its `pool_line_hold`), with
"(earliest hh:mm)" when that row has a wake, and under it the other sentences of its tasks once each; on
the list a reason shows as its short phrase (a class with none, as its sentence), the sentence and its code
on hover. The application cards say a reason in its whole sentence, and when the reason is the task's own, not one of the
application or the Runtime that holds every task of it alike (its pause, its instance, quiet hours, the host
short of resources, an entry block, the game's maintenance), the task's name before it, "Mail: This task is closed", by the
package the task runs as named here, else the task's id. No reason code, count or scheduler number shows on a row or a card (only a list row's hover box names the code): a code
the console has no words for says "Not scheduled right now", and the technical log hears of it once.
An application card's main line says the state of the whole application (#524). While it runs:
"Scheduler · <task>" or "Manual · <task>" (a client's direct run, such as the Lab's), and
"Running" at its right, or "Finishing Up" for a run that ends under a global pause. While a pause is in
full effect: "Scheduling Paused" ("Scheduling Paused for All Applications" for the global one), and whose
pause it is and what lifts it first in the small print. With nothing running and the first candidate row
saying only that nothing is due now (no task due at all, or its task cooling down, not its time yet, done
enough, its trigger not met, its window shut, not worth a run, not there or turned off for this application
and the like): "Nothing to Run Now", and "Next hh:mm" at its right, that row's wake. A task lined up for its turn, a reason a
person must act on, one of the whole application, a missing read and a code the console has no words for keep
their sentence on the card; every task's own reason is on the Daily Tasks tab.
With that file the rows go by its groups and its order, the rest under "Other"; without one, by name.
Which package a task runs comes from the `task_ids` of the same run of the Lab's `packs` the names come from:
a task no row of it lists, and every task when that run failed or had warnings, is listed by its task id
under "This application: some plans do not match a task pack", which opens. That run is made when the console
starts, when another Runtime comes up, and when the applications a status read lists change without one: from
Runtime v0.12.132 the Lab adds an application (a Runtime instance) to a running Runtime, and a game's second application renames the
task ids of every copy (`id@alias`); the names read before stand until it answers. Above the rows: the application's
pause or fence in its card's words (another tool's pause without the reason it wrote), which round of the
evaluation the rows are of ("As evaluated in the round of hh:mm"), and whether the names cannot be read or
not every task is listed. The list reads one
`ScheduleExplanation` of that one application with its candidate rows, answered from memory without the
ledger, only while its tab shows on the main page of a window that is not minimized and the Runtime is
online: every 15 seconds, 30 after a failure, and at once when the tab, the application or the owner epoch
changes; the live view reads nothing meanwhile. While the Runtime does not answer, a read fails, nothing
new came for 60 seconds, the application is not in the evaluation or none was made yet, no row shows, only
why.

The switches (#429 R-8, from Runtime 0.12.55) are drawn from that application's `PackScheduleView` alone:
ticked means the Runtime schedules the package now. Under the name, in grey, where that comes from: "Set
for this application: turned off (since hh:mm)", "Set for this application: on", "Inherited from the server: off",
"Inherited from the game: on", "The standard pack's default: …" (not before R-9), with ", until hh:mm"
when its row ends; a package no row decides now says nothing (the note above the rows says that tasks
never set go by their standard pack's rules), or "Changes at hh:mm" when a row of it begins later. The
console writes the application's own layer only: off is one row from now on, without an end, that the package
is not scheduled; on goes back to normal, withdrawing the application's own rows of it when they decide it and
the layer below schedules it, and else one row from now on that it is. Either replaces every row of that
package for the application, rows that begin later included, and no other package's; a run of it already
going finishes as usual. Each write names the version of the application's own scope the view gave; when
something else (another tool, the Lab, an agent) changed it since, the Runtime refuses it as a conflict
and changes nothing, the row says in amber "This application's task switches were changed elsewhere and are
refreshed: check them, then press again", and nothing is sent again; `fact_observation_not_newer`
(another list landed in the same millisecond) is sent once more at once on the same connection. One write
of an application is out at a time: while it is out, and after an answer that may have changed the switches
or says something else did (it took, a conflict, the same millisecond twice, not confirmed) until a read
of the view begun after it has come, every switch of the application is greyed out, still showing what was
read before; after any other refusal, or a write not sent, they come back at once. The rescue bar's Close
This Task (see "Launcher") writes the same row as off and is one write of the application too: while it is
out every switch of the application is greyed out, and after one that may have written (it took, or is not
confirmed) they wait for a read of the view begun after it; while a switch's write is out, that button,
and Stop This Run of a run another tool started too, is greyed out and says "This application's task
switches are being changed; a moment". What each press came
to shows under its row, with when it landed (but for "Changing…", a conflict, a thread that could not
start and a restart), until that row is pressed again, the list shows another application, or the Runtime
restarts; the list hidden and shown again (another tab or page, the window minimized, the Runtime not
answering a while) keeps it, and one that took says nothing more. A package the view names that this
round's evaluation does not match still has a row ("This round's evaluation does not match it"); one the
list has that the view does not name has no switch and says "This task pack cannot be switched on or off
on its own here", and the technical log hears of it once. The view is read on the list's terms (the main
page of a window that is not minimized, this tab, the Runtime online, that application only), every 60
seconds, 60 after a failure, and at once when the tab, the application or the owner epoch changes, a write
lands, or after a conflict; nothing new for 180 seconds counts as unreadable, the note above the rows
says in amber that the task switches cannot be read right now, and no switch shows while the list's rows
still do. A Runtime before 0.12.55
(the view answers `not_implemented`, or before 0.12.30 is not known) has the note say that this version of
the Runtime cannot switch single tasks, and the view is not read on its clock again in that owner epoch;
but since what said so may have been a connection that ended just before its answer and was made again in
the same owner epoch, the list shown anew 60 seconds or more after it (the tab opened, another application
picked, the window restored from minimized, the main page shown again, the Runtime answering again after
a while) reads the view once more: an answer that says so again keeps it, one that shows the switches
lets it go and the view is read as usual; a list hidden again before that read lands drops it, and what
was said before holds until the list is shown anew again. Each read has
the Runtime bring its fact store up to the ledger under the fact write gate, so it is read seldom; the
technical log's read counts at the end of a run call it `pack schedule`. The Runtime's own reading of
application data (`_fact_refresh`) is not held by a row that turns a package off; a package only a row still
names, which no task of the application uses any more, is not in the view, so it is neither shown nor
withdrawn here. Once a package turned off reaches the deferral step, the card and the list say "This task
is turned off".

**Goals** (#455, the goal page) is that application's goal page, drawn from its `GoalView` alone (#463 V3,
Runtime 0.12.61), the very read the Lab's `goals` answers, and some of it can be changed there (below). On
a page with something to set (an entry, a value no longer offered or an other resource goal), a line at its
top says what can be changed there (resource goal amounts and the variables' choices, switches, numbers
and orders, each put back to its default or cleared, and values no longer offered and other resource
goals cleared); any other page leaves that line out. Its
lines go in the Runtime's order: first the entries of the game's `goals.json`, then each package variable
no entry places, in groups under the display name of its first package (the `pack-catalog.json` title the
task names come from, `ui.json`'s before Runtime 0.12.68; every variable whose package has none goes in one
last group, "Other settings"). No entry's name, no declared resource's pool id and no package id is shown;
an entry with no text says "(no title)". Texts in several languages are taken as the task names are: Chinese tries `zh-Hans`, `zh`, `zh-CN`,
then `en`; English tries `en`; either then takes the first written.

Five kinds of entry. A **heading** is a group title in bold; a **note** is grey words, with its help. A
**resource** shows its goal, "No goal set", "Goal: at least 5000, 3800 short", "Goal: at least 5000, met"
(in the accent: the gap is 0) or "Goal: at least 5000. No reading yet, so how far it is is not known yet",
and in grey its current amount ("Now 1200 (read hh:mm)", or why there is no usable reading: "No reading
yet", "The reading has expired", "The reading is not reliable enough", "The reading is not a valid
amount"), "The pack gives this resource no step, so no goal can be set on it here" for a pool a goal names
only with a step or an importance of its own (`scale_required` or `importance_required`, what the Runtime
refuses as `pool_unvalued`), and who set it; it is greyed, with why, while its pool takes no goal now.
While its goal waits for a reading, "No reading yet" is said once, in the goal's words, not again under
it. Under its words a resource has a bar (#524). Where the Runtime's last evaluation of what the characters
being raised need has a row of its pool stacked on a goal, the whole line is that row's: "Held 50 ·
characters need 30 · stock 200 | 180 short" (or "… | met"), and the bar in three parts: green what is
held, orange what the characters still need past the part of the holding that goes to them, blue what
the stock still lacks past that; the pool's reading is not shown beside it, being of another moment.
While that evaluation did not know the holding, "Characters need 30, stock 200; what is held was not
read (The reading has expired)", with the reading's reason or "This goal's step or importance did not
resolve", and no bar. Numbers that would put an orange or blue part below 0 draw no bar either: the
four are said as they are, "Characters need 30 · stock 200 · held 50 · short 180", nothing cut to 0. A
row with no goal adds in grey what the characters need of the pool, by how it was reached: "The
characters need 30", "… (a made item; what is in hand covers part of it)", "… (a made item; how many are
in hand was not read, so it is not split into materials yet)" or "… (to be made; no task of this
application makes it)", with no bar. Any other resource whose goal counts and has a reading is drawn from
its goal alone: "Held 1200 · goal 5000 | 3800 short", green and blue, and in grey only when it was
read. Above the lines, in grey, "What the characters need is as evaluated at yyyy-mm-dd hh:mm"; in amber
"The goals changed just now: the numbers below are of the evaluation before that" while the goals or the
tables changed after it. Before the Runtime has evaluated since it started, the page says "Not evaluated
yet: …"; when the read of these parts fails, it says so in amber with the codes, and the bars show the
goals alone. A resource whose pool is its line
has a badge under the bar: "On the line" (green), "Below the line, holding back N tasks that would spend
it" (amber), "Below the line, no task would spend it now", "Below the line, not evaluated at this amount
yet" or "No reading: whether it is on the line is not known", as the Runtime says it, never worked out
here. At the page's end, a group "Other Materials the Characters Need" lists, read only, the pools the
characters need that no resource entry of the page shows, in the order the Runtime gives them, each by
its item's name, with "What the characters need is as evaluated at …" under its title. Each is drawn as a
resource entry is from its row: with a goal, the bar and its words; without, what the characters need, by
how that was reached. A pool whose item has no name here is not listed (never by its id): the group ends
with "N more materials have no name yet", and the technical log names them. The group does not show
while the Runtime has not evaluated, or while the items cannot be read. A **tier** shows its default option's title, with "This version of the Runtime does not use tiers
yet", and a value stored under its name, "Value stored: … (not used in this version)", with who set it. A
**variable** (`choice`, `integer`, `switch` or `ordered`) shows its title and the value the next run reads
in the declaration's own words: an option's title, a number with its unit's text, On or Off, the chosen
items' titles in order ("None chosen"); a time unit's milliseconds are shown in the largest unit at most
the declared one in which they are a whole number, down to seconds, else in milliseconds, never as a
fraction (90 minutes declared in hours is "90 min"). From Runtime v0.12.81 a rule of the game's
`schedule.json` may carry values for a variable (Workflow #500 SV-2): while no value set on the
application applies, the rule of the task that runs decides, and the page names no value for it, nor
where it comes from. Such a variable says "Each rule decides (set a value here and the rules carrying
another value are held back)" in place of its value, with no default under it; its switch is not drawn
off but as two segments, On and Off, neither picked, and either sets the value. A value set here that
applies decides again, and the line is as before. In grey under it: the pack's default while a value
set is in effect, and who set it, "Set by this console", "the command line", "MCP", "the Lab", or the
Lab's entry ("the Lab's command line", "the Lab's MCP", "the Lab's pack
authoring", "a Lab rescue", "the Lab's watchdog"), with the date and time. A value set that the next run
does not take says in amber "The value set, …, is not used: …; the default is used instead", the value
stored in the declaration's own words, with one sentence
per `variable_problem` word (a word this console does not know by its code, which the technical log hears
of once); a variable that does not apply in the game says "This does not apply in this game: …", and one
no root check judges now (`root_unchecked`) "Whether this applies in this game is not known now: …"; a
placement no pack of the application offers is greyed with "No pack of this application offers this"; an
`ordered` value applied in part lists in grey the items skipped, and one stored and not used lists in grey,
just under why it is not used, its items no longer offered, by their ids, which have no title any more
("Of the value stored, these are no longer offered: …"; the console finds them by the declaration's
options, as the Runtime names them only of a value in effect). The packages' remedy parameters, which
`remedy set` writes, are not on this page: it does not read them from the `GoalView`.

Three groups close the page. **No longer offered**: each value stored under a name nothing offers any more,
in amber, with who set it. **Other resource goals**: each stored target on no declared resource's pool, by
its pool's id, with its amount and how far it is as the stored record holds them; one that does not read
(no `at_least` target with a resource and a whole amount) is named by its target id and says so in amber,
and the technical log hears of it once. **Resources no goal can be set on**: greyed, with why, "no task produces it" (`unmapped_task`),
"nothing reads its amount" (`resource_not_observable`), any other reason by its code; a pool a line above
names says why on that line instead (there also "it is outside this application's scope",
`resource_out_of_scope`). A pool outside the application's scope is never listed in this group: the Runtime
judges every pool of the active task catalog for the application, other games' pools included, and no goal of
this application can name one of those. Another game's pool that nothing reads is `resource_not_observable`
for the Runtime, which does not say which game a pool is of, so it stays listed. The group is left out
whole on a page with nothing else to set, the game's own pools included.

Above the lines: in amber "The standard pack's goal declaration is not applied" when the game's
`goals.json` is refused or cannot be read (its packs' variables are still listed), in grey that this
Runtime does not read the game's goal declaration (no composed standard pack). A page the Runtime lists
nothing on says only why: in grey "The Runtime has not checked this game's standard pack yet" (it is read
again by itself), or, while the Runtime has no active task catalog (which does not pass by itself), that it
has none; in amber that the game's standard pack cannot be read and must be repaired first (with the file
at fault); in grey that it has no schedule file, so nothing is there to set. A page with no entry, no value no
longer offered and no other target says "This application has nothing to set now"; when, besides, the game has
no `goals.json` and no resource takes a goal of the application, it says instead, in body text rather than the
small grey print, "This game's standard pack offers no goals to set here yet". Under the lines: for a v2
record, "These resource goals are valid until yyyy-mm-dd hh:mm" (local time; the Runtime's document holds
for at most a year), or in amber "These resource goals expired at … and no longer count" once it has
passed; a v3 record, what goals set by name are stored in, has no validity of its own: a goal's own
lifetime is on its line ("This goal is valid until …", in amber once it lapsed), and the line under the
lines speaks only once every goal of it lapsed; with no record, "No resource goals are set for this
application" while the page has a resource. A goal that lapsed is never in the accent. A record an agent wrote
in the old form (`actingcommand.resource-targets.v1`) adds "These resource goals were written by an agent
in the old form; shown read-only here", and every control of the page is off then (against such a record
the Runtime refuses every write `record_unreadable`); one of a form newer than `v3` says in amber that it needs a newer
console, its other targets' amounts are not shown, and the technical log hears of it once.

The page is read on the switches' terms (the main page of a window that is not minimized, this tab, the
Runtime online, that application only): every 60 seconds, 60 after a failure, and at once when the tab, the
application or the owner epoch changes or a write lands; the live view and the task list read nothing
meanwhile. A read that fails shows no lines of an earlier one: it says in red "The goals cannot be read
right now" with its codes (the host's, the Runtime's, the client's), so also for an application the Runtime
does not know (`instance_unknown`), one no policy input configures
(`resource_target_view_instance_unconfigured`) or a stored record it cannot read
(`resource_target_view_policy_unreadable`, `resource_target_view_policy_inconsistent`); when the client
cannot decode the answer (`runtime_receipt_decode_failed`: the page is decoded with strict types inside the
receipt, so a shape newer than this console's client fails there), it says in red instead "The Runtime's
answer cannot be read: most likely this goal record or the Runtime is newer than this console, which needs
a newer console", with the codes too; nothing new for 180 seconds says in amber that nothing new of the
goals came for a while. A Runtime that does not have the page (one before 0.12.61 does not know the
request; or it answers `not_implemented`) says so with its code, and the page is not read again until the
tab is shown anew or the owner epoch changes. Each read takes the policy's locks and the fact write gate a
moment, so it is read seldom; the technical log's read counts at the end of a run call it `goal view`.

What can be changed on it (#455 G2), one `EditGoal` of one name a press, naming the version of the page
it was pressed on (`GoalView.version`) as its `expected_version`. A **resource** whose pool takes a goal
here (not one without a step, nor one no goal can name) has a field, "Keep at least", and **Set**, which
writes `{"at_least": n}`: here only a whole number of at least 1 is checked ("Type a whole number", "At
least 1"), the pool's capacity being the Runtime's to judge, and its `out_of_range` names the bound, which
the line's result then says (under the line, with when it landed, not beside the field). A resource with a
goal has **Clear**. A **choice** variable shows its options side by side, four or fewer, else in a
drop-down, and a **switch** variable a box; changing either writes the option's value (a JSON string) or
`true` or `false` at once. The drop-down opens on a click, or on Return or Space while it has the focus,
and the wheel never changes it; in its open list the Up and Down keys only move the highlight, only
Return or a click picks, and a pick of another option writes it once; Esc closes the list. After a
click picks, the clicks and the wheel of the next half second or so do nothing, so the second click
of a double-click reaches nothing under the list. After a pick the keyboard focus waits just beside
the box, where Return and Space do nothing. A variable with
a value stored has **Back to Default**, which clears it (but for a name another line has, below); an
`integer` and an `ordered` variable have their controls too (#455 G3, below). A variable whose declaration
this console does not read as the Runtime reads it (a type it does not know, or an `integer` or `ordered`
declaration the Runtime would refuse) shows its title and value only, and says in grey "This version of
the console cannot change this here": it has neither a control nor **Back to Default**, as the contract's
fallback rule has it (shown, never written); a block this console does not know shows its type's base
control. A placement no bound pack offers that holds a value, and
each value **No longer offered**, has **Clear**. An **other resource goal** whose id has an entry name's
form (`[a-z0-9][a-z0-9_]*`, at most 64 bytes, the only names `EditGoal` takes) has **Clear**; any other
says "Change it with the Lab". A write names a name only, and the Runtime takes what is stored under it in
its own order (a clear: a resource entry's goal on its pool first, then a stored value of the name, then a
target of that id), so a value **No longer offered**, an **other resource goal** or a variable's value
whose name another line of the page has too (an entry of any kind, another value no longer offered,
another other resource goal; when the game's goal declaration has a resource entry and a package variable
of one name, the Runtime's `goal_name_conflict`, both lines are listed, each told apart by its kind) has
no **Clear** or **Back to Default**, and says in grey "Another line on this page has the same name, so it
cannot be cleared reliably here; change it with the Lab"; a resource entry's own **Clear** stays (the
Runtime takes its pool's goal first). Tiers are only shown; remedy parameters are not on this page. Every control is off
while the page lists nothing (`not_checked_yet`, `root_failing`, `no_schedule`), while the record stored
is of the old form (v1), while a write of the application is out, and after an answer until the page read
again has come.

**Numbers and orders** (#455 G3). An `integer` variable has a field, "New value", with the unit it is
typed in beside it, and **Set**; under it in grey what can be set, "From 30 s to 3630 s, in steps of 30 s"
(no step said where it is one of that unit). A number of a time unit (`second`, `minute`, `hour` or `day`,
whose values are milliseconds) is typed in one unit: the largest at most the declared one that is a whole
number of steps, of which the minimum is a whole number, and one of which past the minimum is not above
the maximum, so that every whole number typed lands on a step and more than the minimum can be typed (one
declared in hours without a step is typed in hours, where its range holds an hour); failing every unit (a
step of 7 milliseconds, say, or minutes declared on a range of 200 milliseconds), the largest of which both
the minimum and the step are whole numbers (milliseconds always are). A value in use that is no whole
number of that unit (set elsewhere or the default, 90 minutes declared in hours say) is still shown on the
line, and the grey words add that it can only be changed here to a whole number of the unit, and that
another value is set with the Lab. What is typed is checked here as the Runtime checks it: "Type a whole
number" (ASCII digits after one sign at most: full-width digits, a point, a space inside or digit groups
are not), "Must be from … to …" (up to the last value on a step, which the maximum need not be), "Must
start at … and go up in steps of …", "This is the value in use already" (of a value stored and not used,
that is the default, which writes nothing: the value stored is replaced by another number, or put back to
the default). Only **Set** sends it, never Return in the field, and there are no − and + buttons; a time
is written in milliseconds.

An `ordered` variable has an editor under its value: the items chosen, numbered, in their order ("None
chosen" above an empty list); **Move Up**, **Move Down** and **Remove**, which act on the marked item; a
search field when it has more than eight options, which finds options by their titles in any language and
in any case, never by an option's id, which is not shown; the options it finds in the declaration's order,
at most 100 of them, then "N more not listed: type more to narrow the list", or "No option matches". A
click on an option, or Return on it, adds it at the end; an option chosen stays in its place, marked
"Chosen", and a click on it does nothing (so the second click of a double-click adds nothing); one that
would not fit is greyed, "Does not fit". Under them in grey how many are chosen of how many ("3 chosen, 1
to 32 allowed", "2 chosen, 2 needed": never more than there are options, as the Runtime does not refuse a
`max_count` above them), then "Full: remove an item to add another", or, while it is not full, "No more
items fit: a value holds at most 1024 bytes" once no option left fits: a value's text, the compact JSON
list of the ids, holds at most 1024 bytes, so fifteen ids of 64 bytes fit and a sixteenth does not. Every
edit changes a draft only, which writes nothing: it starts from the ids the next run reads (of a value not
used, the default; of one applied in part, the value stored without the items no longer offered), and
**Save Order** sends it whole, checked first, in this order: an item twice, items no longer offered
("Items no longer offered: N. Remove them first"), too few, too many, too long ("Together these are too
long to store: N bytes, at most 1024"). **Discard Changes** goes back to the ids in use. A draft whose
value was changed elsewhere since it was begun says "This value was changed elsewhere after you began:
discard your changes and start again" and is not saved, only discarded. The drafts and what the search
fields hold stay through the page's reads, and go once a save took, as the tab shows another application, or
as the Runtime starts again. A list saved as it is in use writes nothing.

The keyboard: each list is one Tab stop; the Up and Down keys move its mark; Return in the list of options
adds the option marked (held down, once); Space does nothing; the Down key in the search field moves to the
list of options. After **Set**, **Clear**, **Back to Default**, **Confirm**, **Cancel**, **Save Order** or
**Discard Changes**, the keyboard focus waits at the foot of its line, where Return and Space do nothing,
and Tab goes on to the line's first control rather than round the window to the top bar's buttons. While a
write is out every control of the page is off, so Tab then passes over the line; and where a clear takes
its line off the page (a value no longer offered, an other resource goal), the focus may go with the line
once the page is read again, and Tab then starts again from the top of the window (known gaps).

The Runtime's refusal of a number or a list by its rule (out of range, off its step, not an option, a
count out of range, an item twice, a value of the wrong type), which the checks here leave only to a rule
newer than the page's, adds "The package's rule may have just changed; the page is read again", and the
page is read again at once; a number's range is said in its unit, as a value is shown, and the item a
list's refusal points at by its title ("The item is "…""). The packages' remedy parameters are still not
on this page.

A press asks to be confirmed first only where what it loses cannot be set back from here, and the question
says what: clearing a value no run reads (no longer offered, or of a placement not offered), "the value
stored (…) cannot be set back"; for a variable whose value stored the next run does not take (an option no
longer offered, a value of another type, a number off its range or step, a reason word this console does
not know, or the game root's own judgement that it does not apply, such as a pack that counts as able to
do something irreversible, after which no value can be set on it here), **Back to Default**, another option,
the switch turned, a number set or a list saved, likewise with the value stored, which no control here
sets again; saving another list, or **Back to Default**, of an `ordered` value in effect whose stored items
no longer offered the run leaves out, with those items, which no list set here holds again ("Saving drops
the items of the value stored that are no longer offered (…), which cannot be set back from here. Save?",
"Going back to the default clears the value stored, with the items no longer offered (…), which cannot be
set back from here. Go back?"); clearing an other
resource goal, with its pool and amount; setting an amount on a resource whose name an other resource goal,
or another resource's goal, has as its id, which the Runtime then removes too: of an other resource goal
with its pool and amount, of another resource entry's goal with that entry's title (never its pool's id),
its amount, and the tasks, step, importance and validity it carries, read as for a goal set elsewhere
(below); clearing a goal on a pool that takes no goal here now (one without a step, one no goal can name,
one not listed), whoever set it, as no amount is set on that pool here again, with its amount (and what it
carries, when set elsewhere); and clearing or replacing a declared resource's goal set
elsewhere (no setter, or another channel than this console's) that carries what a goal set by name does
not, its own tasks, step, importance or validity: setting a pool's amount replaces its goal whole,
whatever its id, and those are lost. Which of them it carries is read from the stored record's target of
the same id, only those it carries, all four when that does not read; such a goal's line also says in
amber "This goal was set elsewhere: changing it here replaces how it was set", whether or not its pool
takes a goal here. A goal set elsewhere that carries none of the four (as one set by name elsewhere), on a
pool that takes a goal here, loses nothing a goal set here does not hold again, so replacing or clearing it
asks nothing: only that amber line says it was set elsewhere. Back to the default of a variable whose value
is in effect, a choice, switch, number or list changed while the value in effect is the one set (any of
them but for a list with items left out, above), editing a list's draft, and a goal this console set on a
pool that takes one ask nothing.
Only **Confirm** sends it, and it reckons the press again on the newest page read, of the same line: when
that no longer writes or asks what was asked about (the page was read again meanwhile, or cannot be read
now), or a list's value was changed elsewhere after its draft was begun, the question goes, nothing is
sent, and the line says in amber "By the confirmation the page was no
longer the one asked about (read again, or not readable now): nothing was sent. Look again, then press
again"; else it goes
naming that page's version. While the question waits, its line's amount box and **Set** are greyed, as is
a list's editor, so what is confirmed is the amount or list asked about. **Cancel**, a press anywhere else, another application or a
restart lets the question go.

The write goes on a fresh person's connection (the `ui` channel, the full receipt) at the slow reads' io
timeout of 20 seconds, on a thread of its own, once. Its answer: taken, nothing said, and the page read
again at once; another tool changed the page since it was read (`fact_observation_version_conflict`), in
amber "This page was just changed elsewhere and is read again: press again", read again, not sent again;
another write in the same millisecond (`fact_observation_not_newer`), sent once more at once on the same
connection; the value refused (`goal_value_invalid`), on its line one sentence per `goal_problem` word with
the values it comes with (a range "1 to 9999", but not for a number off its step, where it would read as
the step's; a bound with its unit, "1024 bytes" a value holds or the
items a record holds, why a variable does not apply; a word
this console does not know by its code, which the technical log hears of once), nothing read again, but
for a variable's value refused by its rule, which only a rule newer than the page's comes to (above); not
known what became of it, read again first, and pressed again only once that read came (the version it
named makes a second write after a first that took meet a version conflict, never write twice); a Runtime
without the write (`runtime_operation_unsupported`, `not_implemented`), the page only shown in that owner
epoch, said once above the lines; any other refusal (`instance_unknown`, `channel_binding_missing`, …) in
red on its line with its codes. What a press came to is said on its line with when it landed, until that
line is pressed again, the tab shows another application, or the Runtime starts again; every answer goes in
the technical log under `acui-act-goal`.

`--state-root` applies to this run only and overrides `state_root` in the settings file; if neither is
present the workbench still opens, with a red bar at its top that says in plain words that there is no
state root to use and what to do (the usage and the key names go to the technical log only), and Start,
Request Shutdown and "Troubleshooting and Ledger" are off; no default is guessed. A/B installations are
retired, and the console reads no installation selection: started from an old A/B installation, it goes by
`--state-root` and the settings file, as a console outside any installation folder does.

**Installation folder (root mode)**: started directly as `<install folder>\ui\acui.exe` of a
single-location installation folder (one with `runtime\BUILD-MANIFEST.json` and no `install\active.json`,
the rule the Runtime itself finds a root by; `ui` in any case), the console takes all three paths from
that folder, as the Runtime's own tools find them: the configuration `<install folder>\actingd.config.json`
(read up to 1 MiB), the state root as its `state_root` names it, an absolute path used as written (not
assumed to be `<install folder>\state`; a folder not there yet is no error, only a line in the technical
log), and the Runtime program `<install folder>\runtime\actingcommand-actingd.exe`. The settings file's
three path keys are not used then, and a `--state-root` that differs from the configuration's is refused. A
console outside any installation folder may name one with `--root <install folder>` (absolute, with
`runtime\BUILD-MANIFEST.json` too, and with no `install\active.json` in it or in the folder above: one that
has is an old A/B installation or one of its slots); a console inside one may only repeat that folder with
`--root`, or the red bar says so. A folder that lacks
something — the Runtime program, the configuration, a configuration that cannot be read or is not JSON,
no `state_root` or one that is not absolute, or a half-made folder with `actingd.config.json` or `runtime\`
but no manifest — is said in the red bar part by part, with the advice to run the installer again to
repair it, and is **never** stood in for by the settings file of somewhere else, so the console does not
quietly reach another installation; the technical log has each part with its path and the system's own
error text. The three tiers in order: `--root` → the installation folder the program is in →
`--state-root` and the settings file. A console outside any installation folder (such as one installed
under `%LOCALAPPDATA%\Programs`) takes the last tier as ever, and reads and writes as it did. No
installation selection is read, from `install\active.json` or from `ACTINGCOMMAND_INSTALL_ROOT` /
`ACTINGCOMMAND_INSTALL_SELECTION`: whether `install\active.json` is there is only looked at, so that an old
A/B installation's root, or a slot of one (with `install\active.json` in the folder above), is no
installation folder and keeps the global settings file. On the workbench's settings page, a line under
"Appearance" names the installation folder this console uses and the file its settings are saved in.

Only `<install folder>\ui\acui.exe` counts: a console put anywhere else in an installation folder (right
in the root, say, or in `tools\`) does not take that folder and goes the last tier as ever. The program's
own path decides, as the system resolves it: when `ui` is a junction or a link, the folder is found by
where it leads, so the folder it leads to must itself be named `ui`, and the one above that is the
installation folder.

**Whether the Runtime at the state root is this installation folder's**: in root mode the state root is the
one the configuration names, as written, so a configuration copied from another installation leads the
console to that installation's Runtime (on this machine, perhaps the one in daily use). So in root mode the
console checks the Runtime its state root names before it connects to it at all, for its reads (the
workbench's status, schedule, settings and picture, the ledger windows, the launcher's probes) as for a
person's requests (Request Shutdown, recording a Start, Pause All and Put All on Duty, an application's pause and
resume, a resume in the ledger window, a change of settings, an instance's operation, a refresh of the picture,
switching or closing a task, stopping a run). It takes the process id from the state root's
`runtime-info.json`, reading the file alone, and asks the system for that process's program file, which, as
the system resolves it (links followed, `\\?\` dropped), must lie in `<install folder>\runtime\`, or in a
kept build's `<install folder>\install\builds\<commit>\runtime\`. When it does not, or this cannot be told
(the program file cannot be had or resolved), the console connects to nothing at that state root: no
handshake, no read, no request. The workbench's lamp turns red with "The Running Runtime Is Not This
Installation Folder's", the red words at the top name the process, its program file (or why it cannot be
told) and the installation folder, the ledger windows show the same as the Runtime's status, and nothing
read online is shown; Start launches nothing and records nothing, and the settings page's
the Lab's `alive`, which asks a Runtime it finds for its health, is not run either (the page says
whether the Runtime is started again automatically cannot be read, and the technical log says why). A
button pressed meanwhile says under it that nothing was sent because the running Runtime is not this
installation folder's; the code
`console_runtime_not_this_root` is not shown there, only in the technical log's line of that press. What
the check found is kept for that process and its owner epoch and asked again once the Runtime changes; each
new finding goes into the technical log once. A `runtime-info.json` whose process no longer exists (a
Runtime that ended without removing it) names no running Runtime: nothing is connected to it either, the
lamp says the Runtime is not running, and Start is offered. Outside root mode (the settings file's paths)
there is no such check.

Two cases the check cannot cover. `unlock-owner` runs this installation folder's own actingd with the
folder's own configuration and connects to no Runtime, so there is nothing to check. And when the
configuration names a state root copied from another installation and that installation's Runtime is not
running at the time, Start launches this folder's actingd, as its configuration says, on that state root:
with no running Runtime to check, this cannot be told.

Logs are not kept per installation folder yet: the technical log and actingd's start logs both stay in the
global `%LOCALAPPDATA%\ActingCommand\logs\` (see "When the start fails" and "Launcher"), the consoles of
every installation folder writing into the one directory, told apart only by the start time in each file's
name; the technical log's `place` line of each start names the installation folder that run used.

`--source` selects the ledger window's read face (see above).
`--tab` specifies the ledger window's startup tab (for screenshots and review), and its values are the
views' own wire names. `--page` is of the same kind: it only picks the workbench page the window opens on,
`main` (the default) or `settings` (for screenshots). `--account` is of the same kind too: the application card
selected when the window opens, by the application's name (the first card otherwise, and when no application of that name is listed, which
the technical log says). `--lang` applies to **this run only**, overrides the language in the settings
file, and is not written back to the settings file.

Started directly — `acui.exe`, or a shortcut that points at it — the console opens no black console
window; started from a command line, `--help` and the reason for a failed start still go to that
console.

The windows are resizable: the workbench 1200×780 by default, 1000×640 minimum; the ledger window 1400×900
by default, 1100×700 minimum, its middle column stretching with the window and the two side columns
keeping a fixed width. The windows follow the system DPI; the program sets no scaling of its own.

Offline acceptance material: `tools/fixture-state-root` is a small generator, its own package outside the
workspace and its build, that starts the pinned Runtime host on two fake instances and leaves a small v0.12
state root (application bindings with ports, two capture frames with material, a few hundred events, more
than one offline page). The manual workflow `fixture` (`.github/workflows/fixture.yml`, Windows) builds and
runs it and uploads the zipped root as the artifact `fixture-state-root-<commit>`; unzip it to a writable
directory and open it with `acui --state-root <root> --source offline`. It is material, not a test.

### When the start fails

A start that cannot go on — a command line the console does not understand, a workbench window that
cannot be made — is shown in a
window of its own with the reason, written to the console the program was started from (if there is one),
and appended to the technical log. The exit code is 2 for a command line the console does not understand
and 1 otherwise. When not even that window can be made, a system message box says it. `--help` prints the
usage on that console, or shows it in the same window when there is none, and exits 0. An installation
selection it cannot read, a `--state-root` that differs from it or from the installation folder's
configuration, a `state_root` that is not absolute, an incomplete installation folder, a `--root` that is
no installation folder or not the one the console is in, or no state root at all is no failed start: the workbench opens with a red bar, plain words first and then the
original, and the technical log has it too; for no state root at all the red bar has the plain words
only, and the usage with its key names goes to the technical log.

The technical log is `%LOCALAPPDATA%\ActingCommand\logs\acui-<start unix ms>.log` (elsewhere under
`$XDG_STATE_HOME`, else `$HOME/.local/state`), beside actingd's start logs. It is created by its first
entry and holds failures: a failed start or no state root to use, a problem of the settings file, a
result a background thread could not hand back to the window, a ledger window that could not be made or
shown, a ledger reader thread that could not start or that panicked. Besides, every start writes one
`place` line: the tier the paths came from (`selection`, `root mode (exe|--root)`, `legacy`), what they
are and which settings file is used, and in root mode one more line when the global settings file is there
but not used, or used because it names this installation folder; these are no failures, and on their own
they put no word of the log on the windows. A
read face that does not open is no failed start: the ledger window stays and says why in its ledger area
(see above). Once it exists, the settings page and the top of every ledger window say where it is,
and the workbench's main page does not, which keeps that line out of the work area; when it cannot be
written, every window says that instead, the main page too.

## Interface language, text size and theme

Four dropdowns under "Appearance" on the workbench's settings page and at the right of every ledger window's top bar; a choice made in
any window applies at once to every open window and is written into the settings file as soon as it is
made, and a ledger window opened later comes up with the current language, text size, theme, and light or
dark:

- **Text size**: standard / large / extra-large = 1.0 / 1.25 / 1.5. **Takes effect on the spot**. Every
  font size and line height in the interface is one base size meant for a person at normal DPI (list row
  14px, detail pane 13px, subheading 16px, line height 26px) multiplied by this one factor; the interface
  has only this one knob, `Scale.factor` (in `crates/acui-app/ui/kit/tokens.slint`). The minimum widths
  of the controls that hold text (the boxes, the id box, the time slider, the notice lines) and the
  minimum heights of text areas are multiplied by it too; a window's minimum size and the three columns'
  floor widths are not.
- **Language**: 中文 / English. **Takes effect on the spot**: the choice fills every window's `Strings`
  global again and paints every line of every window again — the launcher's plain and technical lines,
  the frame pane's note, the port box and the words after a read error included. A background thread never holds a language table; it
  hands back phrases that are put into words when painted, so a start or a frame read still in flight
  reports in the new language. The two language tables are in `crates/acui-app/src/strings.rs` (`ZH` and
  `EN`); there is no gettext. A read face's own error text is shown verbatim, untranslated.
- **Theme**: Modern Flat / Win7 Aero (`flat` / `aero` in the settings file). **Takes effect on the spot**,
  nothing is restarted: the choice sets the skin of every window's own `Look` global, which every page,
  card, text and control of the interface is drawn from (`crates/acui-app/ui/kit/`). Modern Flat is
  drawn in the look picked (below); inside a Win7 Aero window the page stays light whatever the system
  says. The startup failure window is always Modern Flat, as it comes before the theme does. On a system other than Windows the second option is named
  Win7 Aero (Solid).
- **Look** (#524 509l, 509o): As the System / Light / Dark / Black (OLED) (`system` / `light` / `dark` /
  `black` in the settings file). **Light when the file names none**: before v0.12.63 that was As the
  System, so a console whose file never named one shows light after the update (the owner's ruling of
  12-11). **Takes effect on the spot** in the workbench and every ledger window, as the theme does, and
  only in Modern Flat: in Win7 Aero the box is off, and the page stays light. Light and dark are
  Workflow #509's option B: the page is a gradient of blue, violet and green with two faint shapes,
  dimmed toward white in light and toward black in dark, behind cards that let it through; the lists,
  pickers and pop-ups inside or over a card stay opaque. Black is for OLED screens: a black page, and
  cards fully opaque and black, edged in a dark grey so that a card can be told from the page. The
  system's title bar of the workbench and of every ledger window follows the look showing (#524
  509p): light, dark (`DWMWA_USE_IMMERSIVE_DARK_MODE`), or black (`DWMWA_CAPTION_COLOR`, which only
  Windows 11 takes: on Windows 10 a black look's bar is dark); in Win7 Aero it is light. An attribute
  the system refuses is said in the technical log, by its name and what the system returned. The
  setup wizard keeps its plain page. The workbench's top bar has "Background and Cards" for it as well,
  which opens a choice card of light, dark and black under itself, the one showing marked; a press on
  one picks it and closes the card. Under them, past a rule, are the background picture's two rows
  (#524 509s):
  - **Choose a Background Picture…** opens the system's file dialog for a PNG, JPEG, WebP, BMP or GIF.
    While it is open the console goes on drawing and reading (the dialog runs on a thread of its own)
    but takes no clicks, and only one such dialog opens at a time. Once picked, light and dark draw it in the gradient's place, filling the page and cut at its
    edges, dimmed by the look as the gradient is; the cards stay see-through. Black and Win7 Aero draw
    no background, so no picture either; in black both rows are off, with "Black takes no background
    picture" under them.
  - **Use the Default Gradient** puts the gradient back, and is on only while a picture is set.
  - The picture's path is kept only in the settings file's `backdrop_image`. It is read only as it is
    picked and as the console starts, on a thread of its own: a file over 40 MB is not read; once
    decoded, a picture whose longest side is over 2560 px is scaled down to that, its proportions
    kept; one not read within 10 seconds is let go. One that cannot be read, is too large, is not a
    picture, is too slow, or whose dialog or thread could not start leaves the gradient, and the top
    of the windows says so in amber, "The background picture is not shown, so the default gradient
    is:" and why, as the technical log does. For a file that is not a picture the English line ends
    with the decoder's own words; the Chinese line keeps to its own words, and the decoder's are
    only in the technical log (#524 509u). A file that cannot be read gives the system's words, in
    the system's language, in both.
  As the System is only this box's, and follows the system between
  light and dark, never into black; in Win7 Aero the button is off and reads "Aero Is Light".
  What As the System shows is what Windows keeps as the person's choice for apps (`AppsUseLightTheme`),
  read again with each read of the Runtime's status, so that the dimming and the card's mark follow the
  system; off Windows it is taken for light. On Windows a value that does not read (not there, not a
  DWORD) is taken for light as well: then with As the System the dimming may be white while the
  widgets show dark; the widgets themselves still follow the system, as they are left to it.

  On Windows, Win7 Aero draws the window's own frame: a caption band and an 8px edge of see-through glass,
  Win7's caption buttons, and a window that fades in over 250 ms and out over 180 ms. Moving, snapping,
  resizing from all eight sides, double-click to maximize and the system menu stay the system's. The glass is
  a second window with no input, kept right under the first, on which Windows.UI.Composition draws what lies
  behind through a Gaussian blur of strength `AeroConst.sigma`; that is 0 today, so what lies behind shows
  plainly, and changing the blur means changing that one value. What cannot be drawn falls one step, says so
  in red in that window and in the technical log, and is tried again when a theme is picked: without the
  glass the frame stays over solid glass, and without the frame the Aero page sits in the system's frame. A
  window never moves to Modern Flat by itself. The technical log (kind `acui-glass`) has a line for each glass
  built and each gone, `垫底窗已建立` and `垫底窗已销毁`, with the main window's and the glass window's
  rectangles and the running count of both; a run that ends with the two counts equal left none behind.

Two-layer labels: the upper layer is the name for a person to read, and the grey lower layer is the
verbatim form used in the program — the raw `event_type`, module names, ids of every kind,
`payload_schema` and sha256 are never translated. The dictionary is in `crates/acui-rows/src/display.rs`
and covers all 121 `event_type`s and 20 `origin.module`s in the contract; **anything not in the table is
displayed verbatim, not guessed**.

### Settings file

Language, text size and theme are stored in a settings file, `acui.toml`. Which one is decided once at
startup, and the whole run reads and writes that one only:

- **A console outside any installation folder**, an old A/B installation's among them: the one under the per-user
  configuration directory (the global settings file below), as ever:

  ```
  Windows:  %APPDATA%\ActingCommand\acui.toml
  Linux:    $XDG_CONFIG_HOME/ActingCommand/acui.toml (falls back to $HOME/.config/…)
  ```

- **Root mode** (see "Running"): the installation folder's own `<install folder>\acui.toml`, beside its
  `actingd.config.json` (not in `ui\`, the program folder, which an update replaces whole). In order:
  1. When `<install folder>\acui.toml` is there, it is used (one that cannot be looked at counts as
     there, so that what is wrong with it is said).
  2. When it is not, but the global settings file is, and its `actingd_config` names this installation
     folder's `actingd.config.json` (the same file), the global settings file is still used: an
     installation set up through the global settings file before the console was put in its `ui\` keeps
     its settings, `resume_elsewhere_reasons` among them. The technical log says so.
  3. Otherwise `<install folder>\acui.toml`: the defaults while it is not there, and it is made by the
     first change in a dropdown. In root mode the global settings file is used in no other case (when it is
     there and not used, the technical log says so).

  An installation folder's own settings file takes none of the three path keys: in root mode every path
  comes from the installation folder, so such a line has no effect, is said in amber, line by line, and is
  kept as it is; it never quietly takes effect. An installer that presets the language writes this file line
  by line (a single line `lang = "en"`, say), and never the global settings file.

On the workbench's settings page, a line under "Appearance" names the installation folder in use, if any,
and the file the settings are saved in.

Under "Appearance" too is the developer declaration, a switch in the owner's words, "I'm a developer / I
know what I'm doing", off by default. It is a gate and nothing more: declared, the console shows the
switches only a developer should see; not declared, they stay hidden and keep their defaults (no such
switch is there yet). Turned on it writes `developer = "yes"`; turned off it removes every line of the key
(a file with none is not written). The setup wizard writes the same line when its options page's box is
ticked. The Lab does not read it.

Beside it is the agent harness, "An agent harness is installed (to make resources and goals with it)", off by
default, written as `agent_harness = "yes"` the same way. With either of the two on, the console shows a
person the Lab's command lines it would have them run and never runs itself (the external runners' restart
command and an interrupted change's next steps, the add panel's next steps the Lab gives, how a phone's
application is added, how an application stopped for a person is released); with neither, those places say
that the Lab's command shows once one of the two is ticked. It changes only what the console shows. Under
"Runtime", a line read only says whether this installation holds the Lab's entries for agents (MCP, the
programs `actinglab-mcp.exe` and `actingcommand-mcp-entry-g2.exe`): "Installed", "Not installed (not
ticked at the install)", from the Lab's `op status` (its `without`), or "Not read". It is read with the
automatic start's line as the page is gone to.

```toml
# zh | en
lang = "zh"
# standard | large | extra-large
text_size = "standard"
# flat | aero; set from the theme dropdown, the workbench and the ledger windows are drawn by it
theme = "flat"
# system | light | dark | black; the look in Modern Flat, from its box or the workbench's
# "Background and Cards"; light when the file names none
color_scheme = "light"
# optional, an absolute path; the picture behind light and dark, written by "Choose a Background
# Picture…" under "Background and Cards", and emptied to '' by "Use the Default Gradient"
backdrop_image = '<path of the picture>'
# optional, absolute paths; the global settings file's only, not used in root mode
state_root = '<install root>\state'
actingd_config = '<install root>\actingd.config.json'
actingd_exe = '<install root>\runtime\actingcommand-actingd.exe'
# optional, whole seconds 2–60 (missing, out of range or not a number: 5): the live picture
# reads a task frame at most this often. A frame read is answered by the Runtime's reader pool,
# off the ledger writer (v0.12.38); default 5; do not set it faster before the C7 joint test.
preview_frame_gap_seconds = 5
# optional, one line, default none, e.g. ["a-reason", "b.reason"]: the pause reasons the console
# offers no resume for, since only whoever set such a pause lifts it
resume_elsewhere_reasons = []
# optional, "yes" only: the developer declaration; no line, not declared; any other value is said
# in amber and is not declared
developer = "yes"
# optional, "yes" only: an agent harness installed, read as `developer` is
agent_harness = "yes"
```

It is read once at startup, and a dropdown change writes its one key: the file is read again, the last
line of that key is replaced (or a line appended), and every other line — comments, the path keys, keys
the console does not know such as `install_root`, lines it cannot parse — is kept byte for byte; the
result goes to `acui.toml.tmp` beside it, which then replaces the file. **The file so chosen is the only
file the console itself reads and writes**, besides the actingd start logs the launcher creates and, after an
early exit, reads back, and its own technical log (see those sections): it is not inside any state root,
and the state root still belongs entirely to the read face. A missing file is a first run: the defaults
(Chinese, standard, flat) are used and nothing is said. Anything else is said at the top of every window,
with the file and the line: a value the console does not recognize, or a line that is not `key = value`,
in amber, the default used and the line kept; a file that is there but cannot be read (permissions, not
UTF-8), in red, the defaults used and **no save at all this run**, so the file is never written over; no
config directory, or a save that failed, in red, the latter until a save succeeds. Each also goes to the
technical log. The parser is hand-written: one `key = value` per line, a line starting with `#` is a
comment, one matching pair of quotes is stripped, there is no escape handling and no comment after a
value — write Windows paths in single quotes (TOML literal strings), not in double quotes with doubled
backslashes.

`resume_elsewhere_reasons` names the pauses the console leaves to whoever set them. The Runtime keeps
no actor with a pause, only its reason, so the pauses that must not be lifted from here are named by
their reasons: a pause with one of them gets neither Put All on Duty, Resume This Application's Scheduling nor "Resume
Scheduling…", only the words "this pause is to be lifted by whoever set it", on the top bar, on the
application cards and in the ledger window. No box writes the key, and a save of another key keeps its line byte for byte, like any
line; the 0.12 setup wizard never writes this global file (it writes only `<root>\acui.toml` in the root
it installs, with the line `lang` and, when declared, `developer`; see "Setup wizard acsetup"), so it never drops the line. It is one line, its key bare or in quotes, a TOML array of
strings in double or single quotes, a trailing comma allowed; `[]`, or no line at all, is the default:
none. Each item must be a reason the Runtime itself takes for a pause (checked by the Runtime's own
`SchedulingPauseReason`: 1–64 characters of `a-z`, `0-9`, `_`, `.` and `-`), so there is nothing to
escape. A line of this key the console cannot use — not such an array (an array in quotes is a string),
an item not quoted or not such a reason, a comment after the value, a line of the key without `=`, the
key in quotes that do not pair — is said in red at the top of every window, with the file and the
line, and **fails closed**: until it is fixed, whatever another line of the key says, no pause except
the console's own two offers a resume anywhere in the console: Pause All, the global pause with reason
`console_pause_all`, and Pause This Application's Scheduling, an application's pause with reason `console_pause_account`
(see "Launcher"); either reason on the other scope gets none. A settings file that is there but
cannot be read, or no configuration directory, fails closed the same way. A deployment's pause stays
the installer's in any case, and a pause the Lab's rescue module set stays its operation's (see
"Conditional resume" under "Launcher"). The reasons are the operator's own data: the console never
rewrites one, and the ledger window still shows each pause's reason verbatim on its line under the
technical lines.

### Tuning keys

The owner's rule of 01-02: every number that changes how the console feels in use can be changed, at
least in the settings file. No box writes the keys below, and the settings page has no row for them;
they are read once at startup, so a change takes effect when the console is started again. They are
written as `preview_frame_gap_seconds` is: one `key = value` a line, flat keys with the unit in the
name (`_seconds`, `_ms`, `_minutes`, `_px`, `_mb`), no `[group]` headers. A key not written is its
default, the number the console has always used, so nothing looks or acts otherwise. A value that is
not a whole number in range (or not the key's form), or that is out of step with the key it follows,
leaves the default and keeps its line, and the amber note at the top of every window names the file,
the line, the key, the value and why; of a key given more than once the last line counts, and a last
line not taken leaves the default.

The keys that follow another: `status_fresh_seconds` must be more than `status_every_seconds`, and is
twice it when not written; `explain_too_old_seconds` is at least twice `explain_every_seconds`, and
`packs_too_old_seconds` and `goals_too_old_seconds` at least three times their own reads', and when
not written each is its default or that multiple, whichever is more; `io_edit_seconds` is
`io_slow_seconds` when not written; the ledger window's task box always reads at `io_slow_seconds`.
`panel_pool_tick_seconds` and `panel_names_every_seconds` have floors the coordinator set from the
two reads timed in production (10 and 120 seconds): a value under the floor is refused, the amber
note says that a console that asks too often weighs on the Runtime's requests (some reads are
expensive on a large ledger), and the default is used.

The words that follow these values: the ledger window's hint on an offline opening out of time says
`ledger_offline_open_seconds` ("60 s" by default); the live view's line that gave up reopening says
`live_view_reopen_most` and `live_view_reopen_window_seconds` ("opened three times in a minute" by
default); the ledger window's busy line's "at most about N s" is worked out from
`ledger_page_io_seconds`, `ledger_page_retry_ms`, `ledger_offline_open_seconds`,
`ledger_offline_read_seconds` and `ledger_facts_read_seconds` (by default: 161 for an online page, 30
for an offline page, 90 for opening offline, 115 for opening online and 30 for the port map);
Request Shutdown's "Busy, Retry n/5" and "Attempt n/5" say `shutdown_busy_tries`; and the background picture's lines
on a file too large or too slow say `backdrop_max_mb` and `backdrop_load_seconds`; the phone page's review says how long it stays open and that it closed in `phones_review_seconds` ("a minute" by default).

Freshness:

| Key | Default | Takes | What it changes |
|---|---|---|---|
| `status_fresh_seconds` | 6 (twice `status_every_seconds`) | 2–60, and more than `status_every_seconds` | How long a read of the phone page, and the list it read, count; how long the workbench's word on who holds a device stands without a newer status; also how far the monotonic and the wall clock may part |
| `picture_stale_seconds` | 30 | 5–600 | When the small picture's corner says it is an old picture |
| `explain_too_old_seconds` | 60 | 30–900, and at least twice `explain_every_seconds` | How long a schedule explanation not read again still counts as what the schedule says now |
| `packs_too_old_seconds` | 180 | 60–1800, and at least three times `packs_every_seconds` | How long the task switches not read again still show as read |
| `goals_too_old_seconds` | 180 | 60–1800, and at least three times `goals_every_seconds` | How long the goals not read again still show as read |
| `packs_probe_after_seconds` | 60 | 15–600 | How long after the Runtime said it has no switches the list shown anew asks once more |
| `picture_lookup_again_seconds` | 10 | 0–120 | An application picked again within this long reads on from where it was, without looking for its frame anew |
| `pause_watch_minutes` | 10 | 3–60 | How long a card says it is still watching whether a pause with no answer lands |
| `phones_review_seconds` | 60 | 20–600 | How long after a ticketed USB read (Change Phone… or Move Group…) the review stays open for a phone to be picked and Confirm held. A change of status, a new read, a cancel or leaving the page closes it sooner, and the Lab checks the ticket again as it writes. Whether the read itself is accepted stays `status_fresh_seconds` |

Read pace:

| Key | Default | Takes | What it changes |
|---|---|---|---|
| `status_every_seconds` | 3 | 1–30 | How often the cards' state and the top bar are read |
| `status_minimized_every_seconds` | 30 | 5–600 | How often the state is read while the window is minimized |
| `status_retry_seconds` | 5 | 1–60 | How soon after a failed status read it is tried again |
| `explain_every_seconds` | 15 | 5–300 | How often the cards' "why it waits" is read |
| `explain_retry_seconds` | 30 | 5–300 | The same, after a failure |
| `config_every_seconds` | 30 | 10–600 | How soon a configuration changed elsewhere shows on the cards and the settings page |
| `config_retry_seconds` | 30 | 10–600 | The same, after a failure |
| `tasks_every_seconds` | 15 | 5–300 | How often an application's task list for today is read, while it shows |
| `tasks_retry_seconds` | 30 | 5–300 | The same, after a failure |
| `packs_every_seconds` | 60 | 15–600 | How often the switches beside the task list are read |
| `packs_retry_seconds` | 60 | 15–600 | The same, after a failure |
| `goals_every_seconds` | 60 | 15–600 | How often the Goals page is read |
| `goals_retry_seconds` | 60 | 15–600 | The same, after a failure |
| `panel_every_seconds` | 30 | 10–600 | How often the resource readings beside the live view are read (bounded by `panel_pool_tick_seconds` too) |
| `panel_retry_seconds` | 60 | 10–600 | The same, after a failure |
| `start_report_tries` | 3 | 1–10 | How many times in one Runtime epoch the start report is asked for before it is no longer shown |
| `start_report_retry_seconds` | 30 | 5–300 | How soon after a failed start report it is asked again |
| `picture_poll_fast_seconds` | 2 | 1–30 | How often the small picture asks for a new frame while the application runs a task |
| `picture_poll_idle_seconds` | 10 | 2–300 | How often it asks while the application is idle |
| `picture_retry_seconds` | `[5, 15, 30]` | One line of three whole numbers, each 1–600, none less than the one before | How long the small picture waits after one, two, and three or more failures in a row |
| `picture_select_settle_ms` | 300 | 0–2000 | How long the keyboard has to rest on a card before its picture is read |
| `picture_refresh_cooldown_seconds` | 5 | 0–60 | How soon after Refresh Picture it can be pressed again |
| `device_action_cooldown_seconds` | 5 | 0–60 | How long the device buttons (check, restart the emulator, close the task) stay off after one lands |
| `panel_pool_tick_seconds` | 30 | 10–600, not under 10 | The least time between two resource readings; one application a time, in turn |
| `panel_names_every_seconds` | 600 | 120–3600, not under 120 | How often the resource panel's names, goals and facts are read again |

Live view and device window:

| Key | Default | Takes | What it changes |
|---|---|---|---|
| `live_view_max_fps` | 60 | 1–60 | The most frames a second in the live view and the device window; lower saves CPU. The beat the picture's header is read at follows it (about half a frame, 8 ms at sixty) |
| `live_view_max_edge` | 1280 | 320–1280 | The picture's longest edge in pixels: sharpness against bandwidth |
| `live_view_stale_ms` | 2000 | 1000–10000 | How long the heartbeat may stand still before the writer counts as stopped: the picture closes or shows as old |
| `live_view_reopen_gap_seconds` | 5 | 1–60 | The least time before a view that was cut off is opened again |
| `live_view_reopen_window_seconds` | 60 | 10–600 | The stretch the reopens are counted in; a picture that holds this long clears the count |
| `live_view_reopen_most` | 3 | 1–10 | How many reopens in that stretch before the view gives up and shows the stored frame |
| `live_view_io_seconds` | 10 | 5–60 | How long opening the view, and each of its requests, waits for its receipt |
| `device_window_first_frame_wait_seconds` | 10 | 3–120 | How long a device window waits for its first frame before it says it is waiting for the picture |
| `device_window_claim_poll_ms` | 750 | 250–5000 | How often a device window asks whether control was granted |
| `device_window_long_tap_ms` | 500 | 200–2000 | How long a press in a device window is held to be a long press |
| `device_window_swipe_min_px` | 4 | 1–32 | How far a held press moves to be a swipe, not a tap |
| `device_window_after_input_ms` | 500 | 0–5000 | Under control: how long after an action is confirmed the device window waits before it takes the picture that shows the action's result |
| `device_window_renew_before_ms` | 500 | 0–2000 | Under control: how long before a picture runs out (by the deadline the Runtime gives it) a click on it is no longer sent, and the window takes the next while you are at it (the window in front, the pointer on it) |
| `device_window_renew_gap_ms` | 1000 | 250–10000 | Under control: the least time from one picture the window took to the next it takes by itself. Longer spares the phone, which takes no input while it captures |
| `device_window_fresh_guard_ms` | 150 | 0–1000 | Under control: a click within this long after a new picture is put on screen is not sent, since you have not seen it yet; the window asks you to look first and takes no other picture for it |
| `device_window_video_press` | `"off"` | `"off"` or `"on"` | `"on"`: a device window whose Runtime allows it takes control on its live video (see below); `"off"`: every device window takes control on input captures as before. Any other value is said in amber and leaves it off |
| `device_window_video_poll_seconds` | 5 | 2–60 | On the live video: how often a takeover that waits asks whether the device is free, and how often a window whose video the computer withholds (too busy, fenced, lent) asks whether it still has the device |
| `device_window_turn_wait_ms` | 2000 | 500–2000 | On the live video: after a click refused for a rotated or resized screen, how long clicks wait for the new picture at most |
| `device_window_stall_wait_ms` | 2000 | 500–10000 | On the live video: how long after a click a new picture is waited for before the click counts towards a video that may have stopped |
| `device_window_stall_presses` | 3 | 2–10 | On the live video: how many clicks in a row, none followed by a new picture, make the window say that the video may have stopped and offer Close and Reopen |

Under control the device window has no button that takes a picture. It takes one once control is
granted, one after each confirmed action (`device_window_after_input_ms` later, whether or not you
are at the window; at once after an action the Runtime refused), and, while you are at the window,
the next as the picture on screen nears its end; one at a time. Away from the window it takes none,
and the picture shows as out of date. A click is sent on the picture that was on screen as the
button went down, never on a newer one. A click not sent takes a new picture only when none on
screen takes a click and none is coming, and asks you to click again; a click before the last
action's result shows is dropped and the window keeps saying the action was recorded. If the Runtime
cannot prove that the device's capture and touch input pair, the window says so and takes no more
pictures: release and close. After each picture or action the window asks the Runtime how long
control still lasts, and at once when the Runtime takes it back by itself; when control ends
(nothing done for a while, the control lost, the device group unavailable), the window says that
control ended.

**Control on the live video** (`device_window_video_press = "on"`; [Runtime 5ebf5782](https://github.com/HS7097/ActingCommand-Runtime/blob/5ebf5782a3ec5cf89ed1055147036898f5333d31/contracts/live-view.md#L296-L445)).
Off by default. It is used only when the connected Runtime's own build manifest declares client
revision 57 and the window's video is a stream (an iPhone's window never is); otherwise, and with the
switch off, the window works as described above. Take Control then asks for the device on the video
itself: no capture is taken, the video keeps playing, and while the takeover waits the window asks every
`device_window_video_poll_seconds` and shows how long it waits at most. Once granted, press with the left
mouse button on the video: one action is sent when the button comes up, a click, a hold or a drag
(`device_window_long_tap_ms` and `device_window_swipe_min_px` decide which), on the frame that was on screen
as the button went down, the end of a drag that left the picture taken to its edge. There is no Back
button. A click while the last one still waits for its answer is not sent and is never sent later; the
window says so. The Runtime replays the gesture from its start after it arrives, so a long hold is answered
that much later. When the Runtime refuses a click, nothing was done and nothing is sent again: the window
says why (the picture changed, fell behind by about so many seconds, the screen turned, the hold was too
long for the device) and, after a rotated or resized screen, takes clicks again once the new picture shows,
`device_window_turn_wait_ms` at most. Moving the pointer in the window while less than half of the time
last granted is left tells the Runtime that somebody is there; a still pointer does not, and nothing does
so on a timer. If the application is on another display, or the device's touch cannot work on the video,
the window hands this control back and takes the device over on input captures instead; if that is refused
too, the device can only be viewed. When control ends (time up, taken back by more urgent work, the computer
too busy), the window keeps showing the video and you can take control again. After
`device_window_stall_presses` clicks with no new picture, the window says that the video may have stopped
and offers **Close and Reopen**. With the switch on, the window's connection asks for full receipts, so that
a refusal can say its seconds.

Connection waits:

| Key | Default | Takes | What it changes |
|---|---|---|---|
| `io_live_seconds` | 5 | 2–60 | How long a status read waits for its receipt before the cards say it was not read |
| `io_slow_seconds` | 20 | 5–60 | The wait of the explanation, configuration, task, switch and goal reads; the ledger window's task box too |
| `io_panel_seconds` | 20 | 15–60 | The wait of the resource readings |
| `io_picture_seconds` | 20 | 5–60 | The wait of the small picture's frame and page reads |
| `io_edit_seconds` | 20 (`io_slow_seconds`) | 5–60 | How long a change of a goal or a record waits for its receipt |
| `io_device_seconds` | 30 | 10–60 | The connection's margin for a check and for starting or stopping an emulator |
| `io_phone_seconds` | 10 | 5–60 | The connection the phone page reads the configuration on |
| `phones_write_wait_seconds` | 600 | 60–3600 | How long the phone page waits for the Lab's answer to a binding change (Change Phone…, Move Group…). The Lab is never ended: past this it is left running, the page says so and that the outcome is unknown, and nothing is sent again |
| `stop_wait_seconds` | 5 | 1–30 | How long Close This Task asks the Runtime to wait for the run's end before it answers |
| `shutdown_busy_tries` | 5 | 1–20 | How many times Request Shutdown is sent while the Runtime says it is busy |
| `shutdown_busy_wait_ms` | 1000 | 250–10000 | How long between two of those requests |
| `add_lab_help_seconds` | 120 | 15–600 | How long each `help` the Add an Application panel's read asks the installation's Lab may take (`instance add`, `emulators`, and `instance remove`, whose `--hot-only` the add and its undo need) |

Ledger window:

| Key | Default | Takes | What it changes |
|---|---|---|---|
| `ledger_follow_seconds` | 5 | 1–60 | How often Follow Latest looks whether the ledger moved |
| `ledger_cursor_rest_ms` | 400 | 100–2000 | How long the time cursor rests after it is let go before the view reloads |
| `ledger_busy_quiet_ms` | 1000 | 0–5000 | How long a request runs before the "reading" line shows |
| `ledger_fill_budget_ms` | 1000 | 250–10000 | How long one fill may go on reading after its first window |
| `ledger_fill_windows` | 16 | 1–64 | The most windows one fill reads |
| `ledger_burst_min` | 3 | 2–50 | How many alike rows in a row fold into one group |
| `ledger_burst_gap_seconds` | 120 | 1–3600 | How far apart two neighbouring rows of a group may be |
| `ledger_page_io_seconds` | 20 | 5–60 | How long an online page waits; the page runs on the window's event loop, so the longer this is, the longer the window may hang |
| `ledger_page_retry_ms` | 1000 | 0–10000 | How long after a page timed out it is tried again |
| `ledger_offline_open_seconds` | 60 | 10–600 | How long opening the ledger offline may take |
| `ledger_offline_read_seconds` | 30 | 10–300 | How long an offline page, or the port map, may take |
| `ledger_facts_read_seconds` | 30 | 10–300 | How long replaying the facts offline may take |
| `frame_read_seconds` | 30 | 5–120 | How long reading one frame may take (the ledger window and the small picture alike) |

Handling:

| Key | Default | Takes | What it changes |
|---|---|---|---|
| `hold_to_confirm_ms` | 800 | 300–3000 | How long the buttons that act only when held (Pause All, Put All on Duty, Request Shutdown and the rest) are held |
| `dropdown_rows` | 8 | 4–20 | The most rows a dropdown's open list shows at once |
| `quiet_form_start` | `"23:00"` | Hours and minutes (`7:05` too, a full-width colon too) | The start the form of a quiet time to add holds as it opens |
| `quiet_form_end` | `"07:00"` | The same | Its end |
| `report_export_default` | `"24h"` | `"1h"`, `"24h"` or `"168h"` | Which reach the ledger window's problem report export has picked as it opens |
| `backdrop_load_seconds` | 10 | 2–60 | How long a background picture may take to read before the gradient stays |
| `backdrop_max_mb` | 40 | 1–200 | The largest picture file taken |
| `backdrop_max_side_px` | 2560 | 1280–3840 | The longest side a background picture is kept at: sharpness on a large screen against memory |

List limits:

| Key | Default | Takes | What it changes |
|---|---|---|---|
| `panel_tile_rows` | 3 | 1–20 | How many rows a resource tile shows before it is opened |
| `tasks_also_most` | 2 | 0–10 | The most further sentences under a task row; more are said to be more |
| `goals_keys_shown` | 100 | 20–1000 | The most items the Goals page's picker lists |
| `goals_options_shown` | 100 | 20–1000 | The most options an ordered variable's list shows |
| `goals_search_from` | 9 | 0–1000 | How many options an ordered variable has before its search field shows (0: always) |

## Launcher

On the workbench the top bar has a lamp and the Runtime state from the newest status read, in plain words,
then the Start button, on only while the Runtime is not running and no start is out; it is off while the
lamp says the Runtime is stopping or not answering, or that connecting to it went wrong, since one may still
be there. It is also on when the status reads themselves fail, since a start probes first. Request Shutdown
is under "Runtime" on the settings page, and since #524 509m it is sent only when its button ("Hold to
Request Shutdown") is held, as Pause All is. The line under the top bar is the result of the last press, in plain words only (no key,
code, PID or path; an outcome code shows only as its short words; a failure only the technical text states
adds "details in Troubleshooting and Ledger"). A start that launched a daemon and got no Runtime from it
also shows that daemon's log path there, selectable to copy. Every ledger window's top bar has the technical
lines: the state from the last probe with its PID and owner epoch, or the client's code, and below it the
technical text of the last press; the unlock entry is there too (below). A line turns red on a failure and
wraps instead of being cut; only the lamp's words elide when the top bar is short of room. The probe, the whole start (probe, launch,
readiness, record) and the shutdown request each run on a background thread of their own, and the window
never waits on them; one request of each kind runs at a time, and a second press while one has not
finished only says so. Of probes in flight, only the newest one's answer is shown.

- **Runtime state**: probed once at startup, and probed again after every Start or Request shutdown
  press. A probe is one `RuntimeClient::connect`: on a connection it says "running · PID · owner epoch"
  (taken from its own `runtime-info.json`, checked against the client's owner epoch); on no connection
  it says "not running" plus the client's error code and operation name, guessing no cause.
- **Start**: probe first; if it is already running it launches nothing, says "already running, not
  launched" and records the press (see below). Otherwise it launches
  `actingcommand-actingd --config <actingd_config>` detached, from `actingd_exe` —
  that is the whole command line. If either of the two keys is missing or is not an absolute path, it
  states which key it is and launches nothing. stdout / stderr both go into a log under the console's
  **own** directory: `%LOCALAPPDATA%\ActingCommand\logs\actingd-<unix_ms>.log` (Linux: the same path under
  `$XDG_STATE_HOME` or `$HOME/.local/state`); the directory is created by the console and is **never
  inside the state root**. On Windows it is launched with `DETACHED_PROCESS`: the daemon does not inherit
  the console program's console, and does not receive its Ctrl+C. Both this launch and `unlock-owner`
  (below) first clear the two environment variables `ACTINGCOMMAND_INSTALL_ROOT` and
  `ACTINGCOMMAND_INSTALL_SELECTION`, as the Runtime contract install-cli's start rules have it: the console
  reads no installation selection and hands none on.
- **Readiness decision**: at most 60 attempts, 500 ms each. Each attempt does `try_wait()` first: if the
  child process has exited it stops and states the exit code, actingd's terminal outcome in that log —
  its last `OUTCOME actingd:` line holding an `actingcommand.outcome.v1` envelope with a code
  (runtime-outcomes 1), shown as the developer line written just before it **verbatim**, else as that
  outcome line — or that the log could not be read, with the error, or holds no such line — and the log
  path; if it has not exited it
  does one more `connect`, and a connection means ready, stating the PID and owner epoch, and then the
  press is recorded (see below). A ledger window of the default source that reads nothing for want of a
  Runtime, or reads offline after the press of "Open Offline" (its offline face unopened included), then
  offers "Reopen", saying it can read online now — it **never quietly
  switches read face mid-session**. If all 60 attempts fail to connect, it says "still not ready" and the last
  client error code. Readiness is **never read from the daemon's output**: the log is read back only
  after an early exit, for that one outcome, and nothing in it is interpreted but whether its code is
  `owner_resource_unconfirmed` (below).
- **Recording the start press**: the press can only be recorded once a Runtime exists, so the order is
  probe → (if needed) launch → readiness decision → record. A press is a person's act, so recording
  opens a new connection as actor `user`, source `ui` (the console's own reads use `ui` / `ui`), opens an
  interaction with `begin_interaction()` and records one `client_action` with
  `record_client_action_receipt` (surface `acui.launcher`, kind `button` with no value, control
  `launcher.start` when this press launched a process, `launcher.start.skipped_running` when it found the
  Runtime already running), whose receipt must bear a terminal; it runs on a worker thread, never on the
  window's event loop. Whether a process was launched is an outcome the ledger records on its own
  (`runtime.started`), not a value of the press. The line appends the sequence number at which it landed, or, if recording
  failed, the Runtime's refusal code (if any) **verbatim** plus the client error code and operation name,
  and the host code and operation when the refusal names one
  — the Runtime is still reported ready / running. If readiness fails there is no connection and **nothing is
  recorded**; the failure is shown only on the line — one of the two launcher actions that can take
  effect without being recorded; the other is an unlock that fails at stage `unlock_owner_ledger` or is
  killed (on timeout, or when reading its status fails; below).
- **Unlock owner**: offered only when the terminal outcome of the last start has the code
  `owner_resource_unconfirmed`
  — actingd refused the state root because its last Runtime owner exited with instance resources in use or
  unconfirmed. The workbench then says an unlock is needed and points at "Troubleshooting and Ledger", and
  every ledger window shows an "Unlock Owner…" button below its technical lines. The first press runs
  nothing: it only shows the statement "the instance resources of the last Runtime are released" and a
  "Confirm and Unlock" button. The second press runs, from `actingd_exe` (absolute, as for Start), exactly
  `unlock-owner --config <actingd_config> --actor acui --confirm-resources-released`, on a worker thread,
  with no console window (`CREATE_NO_WINDOW` on Windows: its output is captured, not detached), stdout
  and stderr captured, for at most 180 s — well above the Runtime's own 120 s budget for the ledger stage,
  so a run that would finish is never cut off; past that it is killed and reaped and the line says the
  outcome is unknown. The actor `acui` names the console, never a person: no OS user name reaches the ledger.
  The whole trimmed stdout must be one JSON object with `schema_version`
  `actingcommand.actingd.unlock-owner.v2`, judged by its `outcome.code`. `unlock_owner_completed` with
  exit code 0 states the unlocked owner epoch, the disposition before (`in_use` / `unconfirmed`) and the
  `owner.lock` revision, withdraws the entry and presses Start once more, through the same path. Any
  other code is a failure: it states the code, the outcome's `stage` value and `journal_appended`
  **verbatim** (`true` only at stage `unlock_owner_ledger`: the unlock is durable and the next start
  takes the epoch over, but its ledger fact is missing), with a dash for either one a failure refused
  before the unlock itself (usage, options, the installation check) does not carry. With no JSON, the
  last developer line (`<LEVEL> actingd: <code> <text>`) on stderr, else its last non-blank line, is
  shown **verbatim**. A spawn failure, a timeout, output that does not parse or does not match the
  contract, and an `unlock_owner_completed` with a non-zero exit code each have their own line, and none
  retries the start. After any outcome but an
  unlock the entry is back at its first step; a new start withdraws it. Start is refused while the
  unlock runs, and so is closing the workbench, which says to close it once the unlock has ended;
  pressing Start again while the previous start has not finished is
  refused outright — "The Previous Start Has Not Finished" — launching nothing. The console records no client action for it: there is no running Runtime to record
  through, and `unlock-owner` appends its own `cli.command` fact (action `owner.unlock`). It never
  deletes `owner.lock` (Runtime `contracts/actingd-unlock-owner.md`).
- **Request shutdown**: only through the typed client, never killing a process. It opens a new connection
  as actor `user`, source `ui` (the Runtime admits a shutdown request only from a person at the console
  or an operator's CLI — from Runtime `75ed4b3f` on; before, only from the CLI, so the button could never
  succeed), opens an interaction with `begin_interaction()`, first records this button press as a
  `client_action` with `record_client_action_receipt` (surface `acui.launcher`, control
  `request_shutdown`), and only
  after obtaining a receipt bearing terminal does it send `request_shutdown()` — the action lands in the
  ledger first, then the request. If it is refused as `runtime_busy` — the Runtime holds its lifecycle
  admission briefly after another request, such as a status read; it is also refused as busy while a
  lease is active or requests are queued, which these retries will not outlast — it sends `request_shutdown()` again
  on the same interaction a second later, at most 5 attempts in all, the line saying "busy, retry n/5"
  meanwhile; the press is still recorded only once. If accepted, it states the receipt state, the
  request id and the sequence number at which the action landed in the ledger; if refused otherwise
  (owner / governance and the like), or still busy after the 5th attempt, it states the Runtime's
  refusal code **verbatim**, plus the client error code and operation name (and the host code and
  operation when the refusal names one); any other refusal or error
  stops at once. The final line also states how many attempts were sent. Afterwards it probes the state
  once more — the Runtime stops at its own pace, so this glance may still say running.
- **Who stopped it** (#524 510a): when the status read finds no Runtime running, having found one up,
  waiting for an answer, or nothing yet, the console runs the root's Lab's `alive` once for that stop
  (as the settings page runs it; not while one is out, and owed while the workbench is minimized). From
  Runtime v0.12.166 its report carries `last_shutdown` when the watchdog judges the stop a formal close
  the daemon's log names: the line under the top bar then adds "The Runtime was asked to shut down by
  <source> (<actor>) at <time>", with "and was closed at <time>" when the report read it (a person at
  this console reads "the UI (a person)"; a source or actor word without a name shows as it is), and so
  does the settings page's watchdog row. It goes as soon as the link changes, so a report of one stop
  never speaks for a later one; a crash, a killed process or an earlier Runtime says nothing. The
  technical log's watchdog line names the request's time, source, actor and id.
- **Not while the installer works** (#524 510c): before it runs any program under the root's
  `tools\` (the Lab's `packs` for the task names, its `alive` on the settings page and when the
  Runtime stops), the console looks at two markers, which runs nothing: `install\current.json`
  (there, empty, cut short or unreadable: an operation under way) and `install\writer.lock`, tried
  shared without waiting and let go at once (held: the installer is at work). While either says
  so it runs nothing, looks again every 5 s, and runs once two looks half a second apart find
  none. It gives the round up after 3 minutes of the installer at work, or after three looks in a
  row of an operation left unfinished, and the settings page's watchdog row then says, in amber,
  that the installer is at work or that an install operation was left unfinished; a lock that
  cannot be tried is a read that failed (red, the log has why). A program
  running there while a deploy plans would make the deploy refuse itself, and while a rollback
  passes its gate would end the rollback. The technical log says when the wait began and ended.
- **A client action's row** in the ledger window says which control it was after its name: the
  console's own presses as "Request Shutdown", "Start the Runtime" and "Start (the Runtime Was
  Running)", any other client's control by its id as recorded. The shutdown request's own record follows
  it under the same `correlation_id`; its detail's origin says "UI · Runtime · user".
- **A lifecycle record's phase** (#524 510b): when the Runtime's manifest declares `runtime-client`
  26 or later (judged as the ledger session opens), every page asks for its lifecycle records'
  phases (`with_lifecycle_phase`), and an offline page always does. A `runtime.lifecycle_observed`
  row then says its phase after its name — "Shutdown Request", "Shutting Down", "Recovery
  Started" and the like, a word without a name as it is — and a shutdown request its decision
  ("Accepted", "Busy, Not Accepted", "Not This Runtime", "Already Stopping"); a drill's record
  adds "(Drill)". With an earlier Runtime the row stays "Runtime Lifecycle Observed".
- **The Runtime's facts by key prefix** (#524 510b): when its manifest declares `runtime-client` 27
  or later (judged once per owner epoch for the workbench, as the session opens for the ledger
  window), the console asks only for the facts it shows — the workbench's configuration
  (`config.parameters.*`, `host.config_overrides`, each instance's `backend.selfcheck.*`) and the
  ledger window's task facts (`task.game`, `task.server`, `task.page`) — so a store whose whole
  image is over one frame (`runtime_fact_snapshot_too_large_for_frame`) still answers them. An
  earlier Runtime is read whole, as before, and what is not needed is dropped here. The technical
  log's watchdog line also names a shutdown request's channel and via.
- **Never kill**: the `Child` handle is used only for `try_wait()`, to see whether it exited early — no
  `kill`, no blocking `wait`, no job object attached; the handle is dropped once the readiness decision
  ends, and the daemon outlives the console.

The workbench's top bar is one row (#524, Workflow #509 section 3.1): the Runtime's lamp and Start, the
two buttons below, a button over the performance preset, then the ledger window and the settings. The
performance button says the preset in effect ("Custom" when none is, "Not Read" when it does not read)
and how many tasks run at once, then Show or Hide; a press opens the presets, what is in effect and the stepper under it,
and a second press closes them; it starts closed, and a preset that does not read says so closed too.
Under the stepper, while the Runtime's status names it (Runtime v0.12.165 on), **Emulators run in the
Foreground / Background** (#524 509z) sets `emulator_host.next_start`, where the emulator host program's
next start belongs, as any of the panel's settings: the one in effect cannot be picked again, and neither
segment while a write is out, so a quick back and forth sends one write at a time and queues nothing.
Under it: "Takes effect once every emulator is fully closed", where the host program runs now (no
emulator open, foreground, background, another desktop by name, or why it cannot be read), and, while
that is not where the setting says, that it stays there until every emulator is fully closed once, or
that an emulator's window is on the other side. While the host program runs on the other side, the note
goes on with what the move waits for, when the Runtime declares `runtime-client` 25 or later in the
manifest beside its programs (judged once per Runtime start): "waiting for these to close", each
application whose emulator still runs with what holds it (paused; held by a tool; claimed, until let go;
not started by the Runtime, so close it yourself; running, which ends by itself; or free), and how many
emulator windows are no application's. That the Runtime then stops giving the emulators new tasks,
waits for theirs to finish and closes them to make the switch itself is a Runtime change still to come;
until then the setting waits for the next full close.
Pause All and Put All on Duty act only when **held**: the buttons read **Hold to Pause All** and **Hold
to Put All on Duty**, a bar along a button's foot fills while it is held, and it acts after 0.8 s; let
go sooner and nothing is sent. Return or Space held on a focused one does the same; a screen reader's
default action acts at once. What each then does is as below, the confirmation of another's pause
included.

The workbench's top bar has **Pause All** and **Put All on Duty**. Pause All asks the Runtime for a
global pause of scheduling: no new task is scheduled, and a task already running finishes on its own; since
Runtime v0.12.72 (#480 PG-1) the Runtime also starts no emulator by itself meanwhile (neither the configured
start at its own start, nor the emulator watch's restart, nor an idle wake's). Only a resume lifts it, as it
always has; a global pause has no stages and is answered at once, so the pause mode of #480 PG-2c (v0.12.73)
changes nothing for it. Put All on Duty lifts that global pause, and its line then names the applications
still under a pause of their own, which it leaves; a global pause another tool set is lifted only
after the person confirms it, and a pause whose reason the settings file lists in `resume_elsewhere_reasons` (see
"Settings file") is to be lifted by whoever set it, so it cannot be lifted there. The ledger window can
resume, conditionally, a pause another tool set (below). The global pause the setup wizard sets after a
new installation's first start (reason `first-start`) has words of its own: Put All on Duty's
confirmation, the application cards and the line under the task list say it is the pause after setup, to be
lifted once all looks right; who lifts it, and how, is as for any other tool's global pause. Those words go
by the reason string alone: a global pause another tool sets with the same reason `first-start` is shown
the same way. Start at boot is an option of the setup wizard; see "Setup wizard acsetup".

**Several applications on one instance** (#524 509d): the applications on one instance name one device
group in the Runtime's configuration (an `instances[]` entry's `device_group`, Runtime v0.12.56 on; the
snapshot's row `instance.<instance id>.device_group`, not settable online). When two or more name one,
the left column shows them as a tree: first a row of the instance, with the group's name, how many
applications and which one uses the instance now (from what the status says that one does; nothing when it
says none), then an indented card of each application, whose button is **Pause This Application's
Scheduling** or **Resume This Application's Scheduling**. A name one application gives alone is as no name,
and its card shows as usual; which applications share an instance is the configuration's, never the console's.
The instance row says how far its pauses stand: "All Scheduled", "Paused: …; still scheduled: …",
"Pausing, Waiting for the Run in Flight to End" (a member's pause still drains, and the run in flight ends
first, from Runtime v0.12.146 a startup package run before a scheduled one too), or "The Whole Instance's
Scheduling Is Paused". Its own button:
- **Pause the Whole Instance's Scheduling**, while any member is still scheduled. The Runtime pauses one
  application or all, never a whole instance (Runtime `contracts/device-group.md` 1334-1337), so the console presses
  each scheduled member's own Pause This Application's Scheduling, one request each, each answered on its
  own card. One that is refused or not sent stays scheduled and the others stay paused, nothing rolled
  back; the row says "… did not pause; its card says why", and the button stays to be pressed again.
- **Resume the Whole Instance's Scheduling**, while every member is paused and some by the console itself.
  It lifts the console's own pauses only: a member under another's pause (another tool's, a placement's)
  stays paused, and the row says "… is under another's pause (…), which Resume the Whole Instance leaves".
  The members are resumed one after another, each once the one before has answered, never at once: each
  lift reconnects its application, and that reconnect waits for the instance in its one queue for 3 seconds
  at most (Runtime `CONNECTION_PREPARATION_CLAIM_WAIT_MS`), so members sent together waited for each
  other's and the last could be refused (`lease_queue_expired`). One refused stays paused and the others stay
  resumed, nothing rolled back; the row names each that was not resumed, and why, in red ("… was not
  resumed: …"; a turn that did not come within the 3 seconds says the instance is taken, the pause was not
  lifted, and to press again once it is free, since a run holding it would have it refused again),
  until its card's next press or a read that shows it resumed.

This reference is written in the terms settled on 2026-12-12: one device (an emulator or a phone) is an
**instance**, and each game on it an **application**, one entry of the Runtime configuration's
`instances[]`. The whole reference uses these terms since the interface was renamed in a slice of its own
(#524 509t); `instance` in a Runtime name, code or command (`instance_id`, `actinglab instance add`) still means an application.

A click on the instance row (#524 509r2) shows **the instance's page** on the right, the row edged as picked:
- The live view alone, with no Daily Tasks or Goals tab.
- Titled "<name> · This Instance's Screen": its applications share that screen, so it is named as no
  application's. The application whose frames it shows is fixed as the row is clicked: the one using the
  instance now (as the row says), else the first, and it is not switched after. While that one cannot have
  the instance, the refresh says why, as it does anywhere.
- Over the rescue bar, "The buttons below act on the application <name>". While no application uses the
  instance, "No application uses this instance now: to launch or restart a game, open that application's
  page" follows, and the bar offers no game row, so a press there starts no application that only happens
  to come first. Reconnect and check stays.
- Under the refresh, with no heading, a square tile for each application, all of one size, as many to a
  line as the width takes, from the left. A tile shows the application's name, "In use" when it uses the
  instance now, its first three resources that were read (then the others, in the order of its Goals page),
  and "Click for all" when it has more.
- A click opens the tile: under the tiles, all of its readings, a line each, with **Go to This
  Application's Page**; another click closes it.
- A click on an application's card, or on another tab, leaves the instance's page.

The live view's refresh button is **Refresh This Instance's Latest Picture**. Under the live view of one
application, under the refresh, its **Resource readings**, a line each, from the left: the resource's name,
how much, its goal ("Goal …", when it has one), and when it was read ("read 12:03").
- Only what the Runtime read, never a number of the console's own. The resources are the entries of the
  application's Goals page whose pool the Runtime can read, named and ordered as there; the amounts are the
  application facts those pools are published as.
- The names and goals come from its `GoalView`, read once as the view shows, as another application is
  picked, and at most every ten minutes after.
- The amounts come from `InstanceFactSnapshot`, every 30 seconds (60 after a failure) while the view shows
  and the window is not minimized, and at once as it is shown or another application is picked, on a
  connection of its own: both reads wait on the Runtime's fact gate, so neither goes on the lamp's. Each key is read by its prefix up to its last dot (`inventory.arknights.` for
  `inventory.arknights.lmd`), one read a prefix.
- A pool read from rows of a list (Runtime `crates/policy/src/resource_targets.rs` 970-974) is published
  under its list's key, which holds no number: its amount is the Goals page's own reading, at its own time,
  and once a light read finds such a key it is not read lightly again until the next `GoalView`.
- A reading that has expired says "(expired)" after its amount, in grey. A resource the Goals page has no
  usable reading of says why, as that page does, in grey: "No reading yet", "The reading has expired",
  "The reading is not reliable enough", "The reading is not a valid amount", or "No usable reading".
- Amber is kept for a read that failed: when the newest read fails, no amount shows as now. Each line
  says "Not read (last 12:03)" in amber, with when it was last read, and under them "Not read this
  time:" and the client's codes, in red.
- Without a goals page (a Runtime before #455) the panel says so; with no resource the Runtime reads, it
  says that.
- **Stamina and its like come first** (#524 509v, the Runtime's `PoolView`, `runtime-client` 23): in the
  same read, the application's pools are asked for too.
  - Only the pools that regenerate, or whose capacity is read from the game, show (a row's
    `regenerating`, or a `capacity.source` of `fact`), in the order the Runtime answers them, which is the
    catalog's; no game's pools are written into the console. With today's catalogs that is the stamina of
    each of the four games and one game's base resource.
  - Each says "amount / capacity", or the amount alone while the capacity does not read, with when the
    game was read ("read 02:57"). A regenerating pool's amount is the one the Runtime projected by its
    rule from that reading at the moment it answered, and says so: "Projected 120 / 240"; one that does
    not regenerate has no mark. The console reckons nothing on, and the next read brings the next amount.
  - Its name is the one in the language shown, else in another, else the valuation's name, else the
    pool's id; a pool shown by its id is told to the technical log by its id alone, never with a reading.
  - A pool that is also on the Goals page shows only up there, its material left out (by the pool's id).
    On an instance's page each tile shows these rows first too.
  - One without a reading says why as the materials do; while this part of the read fails, these rows say
    "Not read (last …)" in amber.
  - A Runtime of v0.12.157 or earlier (`runtime-client` 22 or below) does not know the request and ends the
    connection on it: the panel then shows no pools and says no error, the technical log has a line, and
    the request is not asked again in that owner epoch.
  - It is asked sparingly: each request projects every application under the scheduler's locks, which
    the scheduler's tick and the readings' publication wait on. All applications share one tick: on any
    page, at most one request every 30 seconds, of one application, chosen among those on screen (the
    one on an application's page, those of the instance on its page) in turn, the one in view first, then
    the one asked longest ago. So an application's page is read every 30 seconds, and each of a phone's
    three applications every 90. One exception: an application not asked yet in this run is asked at
    once as it is shown, without waiting for the tick, so its rows do not stand empty; each at most once
    in a run.
  - While the capacity does not read, the amount shows alone; a regenerating pool then has no amount,
    and says why as one not read does. An amount over its capacity (the game holds more) shows as read,
    "300 / 240".
  - The readings are only shown: never written to the technical log or any file.
  - The grey line "Stamina, sanity and the like are not read yet" the panel ended with is gone.

Each application's card has a button of its own. While the application has no pause of its own it is **Pause
This Application's Scheduling**: one `PauseScheduling` of that application alone, with the console's own reason
`console_pause_account` and the same drain timeout as Pause All (the lowest the Runtime takes, 1 s), sent
once on a worker thread over a fresh person's connection (actor `user`) and never again by itself. No new
task of that application is scheduled. It is a person's pause (`stand`, Runtime v0.12.73 on, #480 PG-2c):
nothing but a person's resume lifts it, not something in its way, not a shutdown of the Runtime, not a
failure of the Runtime's own. Unlike the global pause an application's pause drains: a task still running on the
application once that second has passed is asked to stop at its next checkpoint, and then the instance is handed
back once nothing uses it. The Runtime answers once that is done or, at the latest, at the end of the drain
timeout and its 30 s checkpoint grace, 31 s after the press, which the card says while it is out. An answer
before the hand-back is done is no failure, and the Runtime carries the rest on by itself. From a Runtime
that answers an application pause's mode and what is in its way in its status (v0.12.75 on, #480 PG-2e), the
line under the button then says only that the application's scheduling is paused, from the first status read
that shows the pause, and the card's main line says the rest (below); the technical log keeps what the
answer said. From an older Runtime that line says what was still in its way at the answer (a task still
running, a scheduled task not settled yet, another party holding the instance, the Runtime's own emulator
start or stuck recovery, another request queued for the application, a client's reset owed, a close of the
instance session refused for now or a check that failed, each tried again), or, with nothing in its way at
that moment, that it was still waiting for the running tasks or still handing the instance back, until a
read shows the instance handed back.

The card's main line says where any application's pause still on its way stands, the console's own or another
party's: **Finishing up: <task>** while its runs drain, **Handing the instance back** while its instance is
handed back. From v0.12.75 the status also says what the pause's latest check read in its way, and the line
adds it as that check's words: "Finishing up: <task>; still in the way at the last check: …" and "Handing
the instance back; in the way at the last check: …". The status runs no check of its own, so the words are as
old as the pause's latest check: up to ten seconds after a check that failed, and older while a check waits
(for a run it drains again, or for the application's admission guard another party holds). While the runs
drain, the one thing the drain reads, a task still running, is not said again: "Finishing up" with its task
says it already, and that the task was asked to stop at its next checkpoint holds only past the pause's
drain timeout, which another party's pause may set to a minute (the old `actingctl pause`) or five (the Lab's
`pause` row). A task the hand-back finds running is said as "a task is still running" alone, for the
same reason: the hand-back drains it again under that same drain timeout before it asks it to stop. With no word the line says the stage alone, never that nothing is in the way: the status
answers none before the hand-back's first check, which may wait for the admission guard as long as the
caller's time, up to 330 s under the Lab's default drain. A pause is quiet once its instance is handed back,
which only the stage says; the card then says who lifts it. The mode is not kept across a restart of the
Runtime: every pause restored at a start answers `stand`, a tool's hold among them, and who set a pause is
still told by its reason. A close of the instance session that could not be confirmed fences the application
and is not tried again: on the console's own pause the card says so, and that Resume This Application's
Scheduling connects it again; on another party's it says only that the application is fenced and the close is
not tried again, since the card has no button for that pause (the ledger window may offer its resume,
below).

Of a pause pressed on the card, the line under the button says as well when a resume lifted the pause
before it finished up (no pause holds then),
and when the Runtime closed before it finished up (the pause is kept, and the next start restores it). A
pause the Runtime answers as failed is said in red with the code and its words, and with no claim either
way about the pause: a failure in a stage (a fatal error, or one that fenced the application) leaves a
person's pause in effect, while a fatal error before the pause was recorded leaves none, and the answer
does not tell the two apart, so the card's state says whether a pause holds. A refusal, a pause the
Runtime denied or whose record it could not write, set nothing. Under the pause the console set there, in whatever
stage, the button is **Resume This Application's Scheduling**: one conditional `ResumeScheduling` of that
application, its condition the owner epoch and the revision of the status read the card was painted from, so
the Runtime refuses it and lifts nothing once that pause has changed. It goes at one press, without the
confirmation Put All on Duty asks of another tool's pause, since the console set this pause itself; the
Runtime resumes a person's pause in every stage. A pause whose instance is handed back is resumed by
connecting the instance again, which can take about half a minute; a reconnect that fails is said in red with
its code, and the resume stands. One still draining or handing its instance back is lifted at once and
connects nothing (what still used the instance goes on); but a fenced
application (a close of its instance session that could not be confirmed) and one whose hand-back has already
begun closing its instance session are resumed by the reconnect, as a handed-back one is. Whether a
reconnect ran is said by the cause the Runtime's answer carries, which the console reads since its pin to
v0.12.74 (`resume_scheduling_expected_as`), not by the shape of the self-check, both of whose
sides are then `ok: false` with no code: with `scheduling_resume_without_reconnect` (which a v0.12.73
Runtime already answers) the card says that the application's scheduling is resumed and that, the pause not
having finished up, the instance was not connected again. An iOS handset (Runtime v0.12.74 on), whose device
system has no input backend in this Runtime (v0.12.75 gives it a read-only capture backend, nothing more),
is the exception to every reconnect: its resume lifts the pause in any stage and connects nothing, a fenced
one's too, whose fence stays (nothing can certify it again until the Runtime can operate it), and with
`scheduling_resume_without_backend` the card says that the application's scheduling is resumed and that, an
iOS phone this Runtime version cannot operate yet, no instance was connected; from Runtime v0.12.164, with
`scheduling_resume_reconnect_deferred` it says that another application on the same instance holds it, so it
connects once the instance is free. None is red. Two codes of the
resume's self-check name no failed reconnect, and the card says what they mean, in red only when the code's
category is not informing: `dispatch_paused_instance`, an application added while the Runtime was stopped whose
first-start pause was not applied yet, so the Runtime holds it again with that pause (`instance.added`) and
the card says it is resumed but held again by it; and `player_hold_active`, a player holding the instance, so
nothing reconnected. A third, `instance_not_running`, says the emulator was off when the resume checked the
instance: the card says the application's scheduling is resumed and that, its emulator not running, no instance
was connected this time, which is no failure and never red. That line goes by itself once the status shows
the application doing anything (its emulator's start or its startup flow among them); a line of a reconnect
that failed goes once the status shows a run of the application, which needed the instance connected. What a
press came to is said on the card: done (a resume done while a global pause holds adds that no task is scheduled for the
application until that one is lifted too); a pause that already holds, which keeps its reason; a refusal,
in red, its code verbatim and the code's words (a fixture application, for one, is refused with
`fixture_execution_scope_forbidden`); or not confirmed, which is not sent again. While
`resume_elsewhere_reasons` cannot be used the card still lifts this pause, as the top bar still lifts its
own Pause All; a settings file that lists `console_pause_account` leaves it to "whoever set it", like
any reason listed. The card resumes only the console's own application pause: any other pause of the
application, another tool's or one set with the Lab's `pause` of an instance, is said on the card by who lifts it
as before, and the ledger window resumes those it may (below). A newly added application's pause (reason
`instance.added`: the Runtime holds an `instances[]` entry that declares `start_paused` with it at the first
start that sees it, or, when another pause already held the entry then, at that pause's release; and the
Lab's `instance add` sets it on the application it has just added) has words of its
own while the ledger window resumes it: the card says "Newly added application: its scheduling is held until
you resume it in Troubleshooting and Ledger", and the line above the Daily Tasks list says it too, in
place of "Paused by another tool" and the raw reason; when only whoever set it lifts it (the settings file
lists that reason, or `resume_elsewhere_reasons` cannot be used), the card says so, as for any reason
listed. From the command line, the Lab's `pause` and `resume` of an instance
(`<root>\tools\actinglab.exe`), or the MCP tools `ac_pause` / `ac_resume` (see "MCP for agents"), still
pause and resume one application (the Runtime's instance).

Over the live view, the rescue bar has one more row while the application does something: **Stop This Run**
for a run another tool started (#429 UI-3e2, R-6's first slice, Runtime v0.12.53 or later), and **Close
This Task** for a run the scheduler dispatched (UI-3e2b, R-8 and R-6b, Runtime v0.12.55 or later); a
scheduled run has no button that only stops it. It can be pressed while the application's activity in the
last status read names its `request_id`: a run another tool started (`direct_run`: a run of the Lab's
`run start` or the MCP tool `ac_run_start`, say), and a scheduled run that names its
`package_id` too (`policy_run`, one finishing under the global pause included). The Runtime's own steps
(starting, recovering or winding down when idle) send nothing: the button stays off and says why. One
press sends it, with no second question, and no pause, quiet time or fence holds it back. Stop This Run
sends one `StopInstanceRun` on a worker thread over a fresh person's connection, `wait_ms` 5 s; the
Runtime stops the run at its next checkpoint, resets the instance itself with the run's own lease, and
answers. What it came to is said under the row, with when; never a code or a request id on screen, and
the stopped run's request id only in the technical log. After an answer that the run still stops
(`settled: false`), or one not confirmed, the stop is sent once more, and only once, when a status read
of the same owner epoch, begun after that answer, shows the run gone, to read the reset's result;
nothing sends it on a timer, and a refusal or one not sent is not sent again. That the run stopped or
had ended, as the follow-up reads it, is said with the time the console learned it ("Stopped (learned
at hh:mm:ss)"), not the time the Runtime ended the run, which was earlier; an answer within the first
request's wait is said with its time alone. A Runtime that restarted,
an application no longer listed or a reading thread gone leaves the result unknown, and nothing more is
sent; a run that does not end is waited for as long as it runs, with no limit of the console's own. A
Runtime before v0.12.53 answers `not_implemented` (which records nothing), and both buttons then stay
off for that Runtime's owner epoch. Whether another console or tool already asked the run to stop is not
seen here: another press costs only three more ledger records (`ui.action`, `command.received`, then
`command.validated` or `command.rejected`), and still reads the result.

Close This Task closes the task first and then stops this run, on one fresh person's connection: it reads
the application's `PackScheduleView`; when the run's package is in it, it writes one row of the application's own
scope from now on, without an end, that the package is not scheduled (the very row the Daily Tasks
switch writes when turned off, naming no version, so that another package changed a moment ago does not
make it a conflict; `fact_observation_not_newer` is sent once more at once), and only once that is
Completed sends the stop above. A close row not written (refused, not sent, not confirmed) stops nothing,
and the line says "Not closed: …. This run was not stopped either" or that whether the close was written
is not known. A package the view does not name (the application's daily tasks do not run it: a reading's
maintenance, or the catalog changed since the dispatch) gets no row, which the list could neither show
nor withdraw, and its run is only stopped: once it stopped, "This task pack is not one of this application's
daily tasks, so only this run was stopped"; otherwise (not confirmed, still stopping, refused, a restart
and the like) "This task pack is not one of this application's daily tasks, so nothing was closed here",
followed by what the stop came to. A view that is not read does nothing ("Not closed: …"); a view whose
connection ended before its answer (the client's `runtime_operation_unsupported`) is a view not read too
("Not closed: the connection ended before this application's task switches were read …. This run was not
stopped either"), not a Runtime without task switches. A view or a close row answered `not_implemented`
(before 0.12.55) does nothing either, and Close This Task then stays off for that Runtime's owner epoch
("This Runtime cannot close a task from here yet"), as the Daily Tasks switches are not read then (and,
as when the view itself said so, Daily Tasks shown anew 60 seconds or more after reads the view once
more, and switches it finds bring the button back). A program error (its thread panicked) says that
whether the task was closed and whether this run stopped are both unknown, the card and Daily Tasks
saying what holds, and nothing is sent again. Once closed, the line begins "Closed this task
(hh:mm:ss); it is no longer scheduled", followed by what the stop came to, and once the run stopped, "To
bring the task back, turn it on under Daily Tasks": that is the way back, where its row then says "Set
for this application: turned off (since hh:mm)". The follow-up only stops; it writes no close row again.
While the close is out every switch of the application is greyed out; while a switch's write is out the button
is, and Stop This Run too ("This application's task switches are being changed; a moment"). In the ledger, the close is one
`fact.published`, the stop three records, a follow-up three more. Of a package that has daily tasks and
also reads application data, the close row closes its daily tasks, and the Runtime's reading of application data
(`_fact_refresh`) is dispatched as before. A scheduled run still queued or being prepared is not in the
status read and cannot be pressed; Pause This Application's Scheduling keeps such runs from going. A stop is no failure:
nothing retries, backs off, pauses the task or starts a ladder. A direct run's lines are as before, and
it writes no close row. In the ledger window, a stopped scheduled run's `task.failed` (`contained_task_cancelled`),
its `policy.execution_recorded` (result `stopped`) and the scheduler driver's `runtime.failed` say
Stopped beside them, not in a failure's red, their type and level as the Runtime recorded them; the
run's recovery header is the ledger's, and may still count them as failures with no recovery seen. On
the Daily Tasks tab a dispatch that is over this round says "Ended this round", whether its run ran
through or was stopped.

- **Conditional resume (ledger window)**: below the technical lines the window lists the global pause and
  each application's pause of its last status read (reason, revision, since), each by its own scope. One
  another tool or the console itself set (the console's own line says "Paused by This Console", not
  "Paused by Another Tool") — the global one, an application's whose instance is handed back, or, by the mode
  the status answers (Runtime v0.12.75 on), a person's application pause still on its way, the console's own
  or another party's — carries
  "Resume Scheduling…": the first press only shows the statement "resume this one pause" and "Confirm
  and Resume"; the confirm sends one conditional `ResumeScheduling` on a worker thread, over a fresh
  person's connection (actor `user`), its condition the owner epoch of that status read and the scope's revision,
  so the Runtime refuses it and lifts nothing once that pause has changed or another Runtime runs; only the
  pause of that line is resumed. Lifted, refused (shown by its code, "code not in this console's table" for
  one the table lacks) or not confirmed (a receipt timeout, a dropped connection,
  `runtime_scheduling_resume_unconfirmed`), nothing is sent again: the status is read again on a new
  connection and painted. The line says what that read found: one that failed, or one the window could not
  make (it reads offline, or no longer reads), says in red, with its code, that whether scheduling is
  paused is unknown, and a failed status read shows one red line in place of the pause lines; only a read
  that was made says the pause lines are current. Three kinds of pause get no button, only why: one whose
  reason `resume_elsewhere_reasons` lists ("this pause is to be lifted by whoever set it"); a
  deployment's — any reason starting with `deploy-` — which the
  installer lifts (the console runs `release-hold` only for a hold an add left, from the panel "Add an
  Application"); and one the Lab's rescue module set (Runtime
  0.12.48 on), its reason exactly `lab-<operation>-<unix ms>` with the operation one of `config`,
  `deploy`, `down`, `instance` (its `instance add`, which adds an application, 0.12.52 on), `place`, `restore` and `rollback`, which
  that operation lifts as it finishes, except
  `down`, the stop, whose pause stays until it is lifted from the Lab ("a Lab rescue operation set this
  pause, and the operation lifts it when it finishes; one a stop set (reason starting lab-down-) is not
  lifted by itself: like one an operation that has stopped left behind, lift it from the Lab"), on the
  top bar and the application cards too. While
  that settings line cannot be used, every pause but a deployment's, a Lab rescue's and the console's
  own two (Pause All, the global pause with reason `console_pause_all`, and Pause This Application's Scheduling, an
  application's with reason `console_pause_account`) is of the first kind. Two pauses set for a person to
  lift after looking are neither a deployment's nor a Lab rescue's, so they carry "Resume Scheduling…"
  like another tool's pause unless `resume_elsewhere_reasons` lists their reason or, as just said, cannot
  be used, when they are of the first kind: `instance.added`, which the Lab's rescue
  module's `instance add` (Runtime INST-5) sets on the application it has just added and which, unlike that
  module's `lab-…` pauses, no operation lifts; and `policy_settlement_facts_skipped`, the hold the
  Runtime's start sets on an application whose settlement facts it could not record (Runtime ISO-START-1).
  No Runtime release up to 0.12.51 sets either; both come with 0.12.52, and the pinned 0.12.81
  has both; from 0.12.60 the Runtime's start also sets `instance.added` on an entry that declares
  `start_paused` (#453 S2). The pinned Runtime also sets it on such an entry that start found held by a
  pause of another reason, when that pause is released while the Runtime runs (a person's resume from
  this window included), so it is not always the application's first pause. An application's `instance.added`
  line says "Pause of a Newly Added Application" in place of "Paused by Another Tool", with the same reason,
  revision and since; whether it is offered, and who lifts it, are as above. A Lab recording's hold
  (Runtime 0.12.64 on) is a kind of its own: an
  application's pause whose reason is exactly `lab-record-<unix ms>`, digits only after the prefix (the
  Lab's `record start` pauses only the application it records; the same reason on another scope, and any
  other `lab-` reason, is as before). Its line says "Held by a Lab Recording", that the Lab is
  recording on this application and that ending the recording lifts it, and how long ago the hold began,
  by the milliseconds in its reason ("Hold Began 3 days ago"), so a fresh one and a forgotten one can
  be told apart at a glance; the application card and the Daily Tasks tab say the same. Ending the
  recording (`record stop`, `record archive`) resumes only the pause that shows that reason; a pause
  has no expiry, so a recording left unended, or one whose end could not release its pause (the Lab
  then keeps the hold), keeps its application out of scheduling, and the window still offers a resume,
  "Resume Scheduling Anyway…". Its first press adds to the line what that does: once resumed,
  scheduling comes back to the application, and if the recording has not ended every press it makes
  after that carries the warning `instance_not_held` in its answer, and what it records may mix in a
  scheduled task's screens; and that the Runtime refuses the resume if the pause has changed, as when
  the recording has just ended and lifted it. Beside it come the statement "resume this one pause;
  the recording no longer holds the application" and "Confirm and Resume Anyway". The confirm sends one
  conditional `ResumeScheduling`, as for any other pause. After such a resume the recording's end
  finds no pause of its own and answers `already_gone`, which is no failure. One whose reason
  `resume_elsewhere_reasons` lists, or any while that line cannot be used, is of the first kind: only
  why, no button. Any other application pause still draining or handing its instance back says what it is
  still doing and what its latest check read in its way, as the application card says it (above), and gets the
  button by the mode the status answers, the one the Runtime judges a resume by: a person's pause
  (`stand`: the console's own, MCP's, the Lab's `pause` row's) in every stage, since
  it stands until a person lifts it and may stay on its way with no bound (a close that could not be
  confirmed keeps it handing its instance back until a person's resume); a tool's hold (`quiet_or_lift`, a
  Lab recording's) only once its instance is handed back, since the Runtime refuses it before. The mode decides only whether the Runtime takes a resume now. Who lifts a pause is
  still its reason's to say, so a pause only whoever set it lifts, a deployment's and a Lab rescue's get no
  button in any stage; and the mode does not say whose a pause is, since it is not kept across a restart:
  every pause restored at a start answers `stand`, a recording's hold too, which its reason still tells and
  whose words and warning stay. From a Runtime before v0.12.75, whose status answers no mode, only the
  console's own application pause gets the button while still on its way, as before. The ledger's records of
  a pause's life (below) move none of this: they say what happened, not what holds. The
  console's own application pause is a person's, which the Runtime resumes in every stage (v0.12.73 on); one
  still draining or handing its instance back is lifted without a reconnect, unless the application is fenced or
  its hand-back has begun closing its instance session, when the resume reconnects it. An iOS handset's
  resume (Runtime v0.12.74 on) never reconnects: it lifts the pause and connects nothing, and a fenced
  one stays fenced. The result line says either by the cause the Runtime's answer carries: "the pause
  had not finished up, so the instance was not connected again" (`scheduling_resume_without_reconnect`),
  or "it is on an iOS phone, which this Runtime version cannot operate yet, so no instance was connected"
  (`scheduling_resume_without_backend`), or, from Runtime v0.12.164, "another application on the same
  instance holds it; it connects once the instance is free" (`scheduling_resume_reconnect_deferred`: the
  pause is lifted and the reconnect follows before the application's startup run), none in red. A resume
  whose self-check names
  `dispatch_paused_instance` says that the application, added while the Runtime was stopped, is held again by its
  first-start pause, and one naming `player_hold_active` that a player holds the instance, so it was not
  connected again; each with the code and its words, in red only when the code's category is not
  informing. One naming `instance_not_running` says that the emulator is not running, so no instance was
  connected this time, which is no failure, never in red. Each line shows its pause's reason verbatim,
  whatever the operator wrote.
- **A pause's life (ledger window)**: from Runtime v0.12.74 (#480 PG-2d) each moment of an application
  pause's life that its answer and its stage do not tell is one `runtime.lifecycle_observed` record of
  phase `device_state_observed`, under the application and the links of the pause's own request (an iOS
  phone's pause no request set has fresh links of its own), so typing that request id (the detail's
  Request ID) into the id box gathers one pause's records; its level is its code's category. The window
  reads them as it reads every row, online and offline, in the public projection, which keeps their codes
  and the values `pause_stage` and `in_the_way` but not `pause_reason`. Six codes get the console's own
  words: a few after the event name on the row, and lines of the detail (Outcome, Stage, In the Way, Cause
  Code): `scheduling_pause_standing`, "Pause Still Finishing Up", with where it stood, what was
  in its way (a close that could not be confirmed said without the card's button, since the record does
  not say whose pause it was) and, for a check that failed, the code under it; `scheduling_pause_settled`, "Pause Finished
  Up": the tasks stopped and the instance was handed back, and the pause still holds;
  `scheduling_resume_without_reconnect`, resumed before it finished up and not reconnected, a record filed
  under the pause's request, not the resume's; `scheduling_pause_kept_at_shutdown`, with its stage: the
  Runtime closed before the pause finished up, and the pause stays until the next start;
  `scheduling_pause_lifted_not_quiet`, a warning and so in the Errors tab too: a tool's pause lifted before
  the application was quiet, so it paused nothing, with what was in its way and the code of the failure that
  ended it, but not which tool's it was, which the projection leaves out; and
  `scheduling_resume_without_backend`, an iOS phone's pause lifted with nothing connected; and, from
  Runtime v0.12.164, `scheduling_resume_reconnect_deferred`, a pause lifted while another application of
  the same instance held it, which connects once the instance is free. Any other
  `device_state_observed` record (the emulator watch's, the idle check's) shows as before. From v0.12.75
  the idle check's wake record (`instance_idle_action`, operation `queue_idle_wake`) also carries why it
  woke, `idle_wake_cause` (`task_due`, `action_changed`, `owed_at_start` or `planned_time_reached`), which
  the public projection keeps, online and offline, and the console shows as a plain value of the payload,
  with no words of its own; the `task_id` beside a `task_due`, a name, the projection leaves out. These
  records say what happened, and neither the application cards nor the pause lines read them: what a pause is
  doing now is the status's stage, and from v0.12.75 the status also says its mode and what its latest
  check read in its way. A settled record comes only after the stage is `released`, and from v0.12.75 the
  Runtime writes it, as a kept-at-shutdown record after the caller's time, only while the pause still
  holds, under the gate every lift takes: none comes after the lift or the resume's own record, and a pause
  resumed first, quiet within its caller's time or restored at a start writes no settled record at all.
- **An unavailable application's probes and its facts (ledger window)**: from Runtime v0.12.76 four
  kinds of `runtime.failed` record, mostly under an application, get the console's own words: a few after the event name on
  the row, which stays "Runtime Failed", and lines of the detail, their outcome in a sentence (Outcome)
  and, when the record names one (the last never does), the code its `failure_code` names with its words
  (Cause Code). The first three are of an application its instance's self-check made unavailable to the
  scheduler, which the Runtime then checks again by itself: `instance_unavailable_probe_failed`, "Automatic
  Check Failed", one such check that did not pass, with why when the record says;
  `instance_unavailable_probe_passed`, "Automatic Check Passed, Application Available Again", an info, with
  why it had been unavailable when the record says; `instance_unavailable_awaiting_person`, "Unavailable
  Too Long, Needs a Person", the application unavailable for the configured reminder time while the checks go
  on, with why it is unavailable when the record says, and, when its cause code is `panic_caught`,
  "Automatic Checks Stopped by an Error, Needs a Person": the automatic check itself failed, so the
  application gets no more of them in this unavailability until the Runtime restarts, and a person's check or
  resume that passes makes it available again. The fourth, `fact_store_capacity_share_reached`, "Application
  Facts Nearly Full", says that the application's own facts reached four fifths of their limit; facts bringing
  new keys the limit has no room for are refused, while those only updating keys it already holds are
  still taken. The public projection keeps of these records only the code, `operation` and
  `failure_code`, so a row cannot say which check it was, how long the application has been unavailable or
  when the next check is due. The three warnings are in
  the Errors tab too. The status member `unavailable` (revision 14) the console decodes but does not show
  yet: that is a later slice (#489).
- **An entry-blocked application (ledger window)**: from Runtime v0.12.77 three more kinds of
  `runtime.failed` record under an application, all warnings, get the console's own words the same way. They
  come of runs that fail at their entry, the game left on a screen no package knows: the application is
  blocked, its candidates wait, and the Runtime recovers it by itself.
  `instance_entry_blocked_awaiting_person`, "Tasks Keep Failing to Get In, Needs a Person": tasks of the
  application have kept failing to get in, with none getting in between, for the configured reminder time;
  bring the game to a known screen, then run a task of the application, or pause and resume it.
  `instance_entry_blocked_recovery_failed`, "Could Not Get In, Automatic Recovery Did Not Help", whose
  detail says how the recovery ended by the record's `entry_recovery_end`: it ran out (`exhausted`) and
  is tried again by itself on a growing interval; the game asked for an update (`update_dialog`), so no
  more recovery is tried until a task gets in again, and the game must be updated first; or the worker
  doing it failed with an internal error (`worker_panicked`), so no more is tried this time.
  `instance_entry_task_set_aside_reported`, "A Task Keeps Failing to Get In, Set Aside for Now": one task
  keeps failing to get in while other tasks get in, and reached its failure threshold, so it is not
  scheduled again before its activity window ends; placing its mended package schedules it again at once.
  From Runtime v0.12.144, a fourth: `instance_entry_task_failing_awaiting_person`, "A Task Keeps Failing
  to Get In, Needs a Look": one task keeps failing at its entry and no run of the application has got in
  since its first failure, for the configured reminder time. Unlike the first, the application is not
  blocked by it: the other tasks are scheduled as before, and the Runtime goes on trying this task at its
  intervals. Look at the task's package and its entry (placing a mended package starts its count again),
  or bring the game to a known screen and run a task of the application. Which task, how many times and for
  how long are in the Runtime's own log, not in the row. It is told once per such series; a run let in
  for the application ends the series.
  Each names the failure at the entry as its cause code when the record does. The public projection
  keeps `operation`, `failure_code` and `entry_recovery_end` and drops the rest, so a row cannot say
  which task, for how long, or when the next try is.
- **An application that keeps failing to come to the front (ledger window)**: from Runtime v0.12.147,
  `instance_switch_failing_awaiting_person`, a `runtime.failed` warning under the application, "The App Keeps
  Failing to Come to the Front, Needs a Look": the switch that brings the application to the
  front before a run has failed at least twice in a row, for the configured reminder time. It is a
  reminder of that moment, not a state: the series ends when a switch or a run succeeds, scheduling is
  resumed or the Runtime restarts, and no record says so, so nothing on the console stays lit for it. Each
  failed run still counts as failed, and no recovery starts by itself; look at its instance's screen, and
  restart the application or the emulator with the Runtime's own tools when it does not start. The detail
  names the step that failed (`application_switch_step`: reading which app is in front, stopping another
  app on the instance, the startup package, or renewing the instance's lease after the startup) and the cause
  code; how many times and for how long the public projection drops, and the application's run records have
  the rest.
- **An internal fault in one run (ledger window)**: from Runtime v0.12.149,
  `contained_task_breach_contained`, a `runtime.failed` warning, "An Internal Fault in This Run; Only It
  Failed": only that run ended; everything else goes on and nothing is to be undone. Its detail goes by the
  cause code. Mostly a check of what one run sent the Runtime (the order, pairing, identity, count or size
  of its records), or of what the Runtime keeps of that run, failed: the package or the program has
  something to check, most likely a fault of the Runtime or its kernel worth reporting. From v0.12.150 it
  is also told, with `lease_missing` or `lease_mismatch`, for a run that outlived its time limit and whose
  lease was already taken back, so that it wrote no end record (the application may be set apart for a while
  and come back by itself; most likely a step did not return in time), and, with a `policy_run_*` code or
  `policy_task_request_invalid`, for a scheduled run whose scheduling context did not match it, which
  never started (the next one is dispatched as usual). The public projection drops the run's alias, and
  the application's run records have the details.
- **The emulator host not moved to its desktop (ledger window)**: from Runtime v0.12.155,
  `emulator_host_placement_held`, a `runtime.failed` warning under the application, "The Emulator Host Was
  Not Moved to Its Desktop" (#524 509q): before the application's emulator started, the emulator host
  program was to be put on the desktop `emulator_host.next_start` names, and something held it, so it
  was not moved and nothing was started or ended for it; the start went on. A line under it says what
  held it, the record's `placement_hold`: an emulator still running (`emulator_running`), the vendor's
  command line running past the wait (`busy_process`), the emulator's service running twice
  (`service_twice`), more than one host program (`host_ambiguous`), or what was read changing before
  anything was done (`changed_meanwhile`). Only what is and why, as the Runtime says it. One reason is
  told once within `emulator_host.placement_spacing_ms`. The public projection drops the desktops and
  the programs that ran.
- **A task held paused (ledger window and card)**: from Runtime v0.12.163, `policy_task_pause_held`, a
  `runtime.failed` warning under the application, "A Task Is Held; It Runs Again Once Its Package Is
  Changed" (#524 509y): a task of the application failed and its settlement holds it paused, so it waits
  for a person; placing its mended package lifts it at its next turn. A line under it says why, the
  record's `pause_cause` (a severe failure, a screen the package never recorded, a run past its runtime
  budget, its settlement interrupted twice in a row, a sensitive task held at its first failure, the same
  failure repeated up to its threshold, its retries used up), and the cause line the failure's code. One
  hold is told once, across restarts too. Which task, the public projection drops: the application card
  says it, from the schedule, as "This task is held (why); it runs again once its package is changed"
  when the not-running reason is `policy_task_paused` with its `pause_cause`, and "This task is not
  being scheduled for now" without one.
- **A reading not read (ledger window)**: from Runtime v0.12.161,
  `contained_task_resource_reading_unresolved` (warning), "A Run Succeeded, a Reading Not Read": a task
  ran to success, and a reading it declares was not read; what was read is published, and the run is no
  failure. `contained_task_resource_reading_recovered` (info), "A Reading Not Read Before Is Read
  Again": a later successful run read it. A line under either says the first such reading's problem
  (`reading_problem`: an empty or unformatted text, a number out of range, a region not found, the text
  recognition failing, unsure or late, frames that disagree; any other word as it is). Which reading and
  which package, the public projection drops.

## Application configuration

The console no longer has an application-configuration window. From Runtime 0.12.52 an application on an emulator is
added with the Lab's rescue module's `instance add` (Runtime `contracts/install-cli.md`, "Instances, the
first slice"), which writes the entry and commits the configuration in one call and pauses the application it
adds (`instance.added`) until a person resumes it; any other change to the `instances` (the applications) of the actingd
configuration (`actingd_config`) is made by hand as the Runtime's installation notes describe, then the
Runtime is restarted. The workbench's "Add Application" button opens the panel "Add an Application" in the
main page's place (Workflow #492, slice C2), when the console finds its installation folder: opened from
one, or with settings whose Runtime program and configuration lead to one as the workbench's tools find it
(the program under `<root>\runtime\`, the configuration `<root>\actingd.config.json`). With none the button
is off and the note under it says which check failed: the settings cannot be read, no program is set, no
configuration is set, the program is not in a runtime folder, or the configuration is not that installation's;
the button, and that note while it is off, are pinned at the left column's foot and do not
scroll with the applications; a note under the list says what the panel does, and the path of that
configuration file is below it, selectable to copy. The panel reads, once as it opens and once more at each "Read
Again", on a thread of its own and never on a clock, what `acui_source::add_instance::read_panel` reads
of the installation folder and its Lab, told what the console last read of the Runtime (its pid, owner epoch and
pauses from `Status`, the idle action in effect from the fact snapshot's `config.parameters.idle`). It
shows the first prerequisite of an add that is not met, red when a read failed and the answer is not
known, and under one that names an installer operation not wrapped up, the operation's kind and id
and where to look (its journal, copied into the technical log, and its file under
`install\operations\`); the MuMu emulators the Lab lists, those this installation binds or another
installation uses greyed with why; the games of the standard-pack root and their servers, each
picked beforehand when it is the only one; a name, offered from the game and the emulator and checked
as it is typed; under "Show Advanced Settings" the touch and capture backends, checked as they are
picked; in amber what could not be read but stops nothing; and an earlier add left unfinished.

Its "Add" button (slice D2) sends at one press, with no confirmation, and beside it says what that
press does. The panel never asks for a restart. With the Runtime running, the add is sent only as
`instance add … --hot-only` (Runtime 70ec0553, `contracts/install-cli.md`, "Requiring a hot addition
or removal"): it takes effect without a restart, the other applications running on, or it is refused
with nothing changed, and the panel says why in the contract's terms with the code beside them (one
ungrouped emulator only, a change of more than this one application, one the Runtime takes only at a
start, several applications reached, another owner or selection, …), naming no way that restarts.
That needs the installation's Lab to list `--hot-only` on `instance add` and the Runtime's manifest
to declare `runtime-client` 21 or later; without either, or while that cannot be read, the Lab's
prerequisite says so and nothing is added while the Runtime runs. With none running, the file alone,
the new application written to start paused, as before; that add is sent without `--hot-only`,
which refuses a stopped Runtime. In the rare case that the Runtime comes up between the press and
the Lab's own look at it, the Lab takes that add its running way, and where the Runtime cannot take
the new application without a restart, it holds the other applications and restarts the Runtime; the
result then says the Runtime restarted once. It can be pressed only on a read made since
the last press, with every prerequisite met, the idle action passing for the game and server picked,
and the name and the backends right, and it is sent only while the installation folder and the
Runtime (stopped, or the same owner by its pid and owner epoch) are the ones that read found.
The console then holds the installation's add mutex, so that no other console adds meanwhile, and
runs the root's Lab's `instance add` (with `--like` an application of the same game and server that has
a startup, recognition or resource package or an emulator start setting to take, when there is
one; the panel names what it takes) as `Lab-救急` on a thread of its own, waiting up to an hour and never ending it. While it
runs the panel shows its steps and how long they may take, and reads nothing; afterwards one sentence
says what came of it (an add says the new application is paused until it is resumed only when the
Lab's answer says `added.start_paused: true`, or on the restart's way its pause step passed; an
answer that says `false`, or nothing, is said as it is, in amber), with the Lab's own outcome,
message and next steps under every end but an add
(for an add whose checks after it did not pass, in amber, those words alone, or under a sentence when
the new application is not paused yet), and under an
interrupted add its operation id and the Lab's `op resume` words, with the note that nothing sent is
sent again, and a "Read Again" whose read runs `op status` and names the operation and its journal;
then the panel reads again by itself.
The press, the Lab's command line and whole answer, and what came of it are in the technical log. An
application on a phone is still added with `actinglab instance add`. Finding instances comes back
with the console's own page for adding applications in a later version.

What an add leaves is dealt with on the panel too (slice E2), by one button at a time under the lines on
the add left unfinished, again at one press with no confirmation and with what it does beside it.
"Finish the Operation" shows for an add that the read finds interrupted; for an add, or a release of
an add's hold, that the read finds stopped half-way or ended and not wrapped up, whoever pressed it and
whether the console was opened again since; and for an operation that an add, a release or a finish
pressed in this run of the console answered interrupted, until a read shows it unfinished no more;
never for one that runs or may still run. It runs the Lab's `op resume` of that
operation. "Release the Other Applications" shows for a hold that the read finds, or that the add just
over says stays, while there is no operation to finish. It runs `release-hold`, after `pause
<application> --reason instance.added` when the newest `Status` lists the new application and shows no
pause of it. Either can be pressed only on a read made since the last press, with no read and nothing
else out; the release only while the Runtime answers, and with it stopped the panel says to start it
from the top bar first. Each runs as the add does, under the same mutex and never ended; meanwhile the
panel says what runs and since when, and reads nothing. Afterwards the panel says what came of it, with
the Lab's own words under it, and waits for another "Read Again". The Lab's next steps are shown and
never run; the panel does not undo an operation, replace or restore a configuration or start the
Runtime, and it removes no application but the one below.

An add of this run of the console that ends with its application in the configuration (added, or
added with its checks after it not passed) offers "Hold to Undo This Add" for that application
alone (slice E4), under what the add came to, until the panel closes or another add starts. It acts
only when held, since it writes, and sends at that hold with no confirmation: the Lab's `instance
remove <application> --hot-only` as `Lab-救急`, under the same mutex and never ended, which takes the
application out of the configuration and out of the running Runtime, in effect without a restart, and
names no restart and no `config replace`. It can be held only on a read made since the last press,
with nothing else out, the Runtime answering now as the same owner that read found, that read's
configuration still holding the application, no installer operation unfinished, and the Lab listing
`--hot-only` on `instance remove` (without it, the button is off and says why); and it is sent only to
the installation folder that read was made of. Beside the button the panel says beforehand that an
application with an external runner attached cannot be undone until that runner is removed (the
Lab refuses it, `instance_invalid`). Under the button the panel says what runs and since
when, then what came of it: every refusal in the contract's words with its code beside them, nothing
changed (`runtime_not_running`; `interface_edge`; `instance_invalid`, no ungrouped emulator of this
configuration, or one with an external runner attached; `not_single_instance`, `subsystems_changed`, `unsupported_change` or a Runtime that does
not know the request, which only a restart would take and which `--hot-only` allows none of;
`other_instances_affected`; `config_base_changed`; `hold_not_owned`; `instance_not_quiet`; …); what
became of the pause it set (handed back, and whether the self-check after that passed); an apply with
no answer, interrupted, its operation id and `op resume` words shown and nothing sent again; and the
Lab's own words. One hold sends one run: the panel takes none of the ways the Lab names (`op resume`,
`release-hold`, `undo`), retries nothing, and reads again by itself.

## Setup wizard acsetup

`acsetup.exe` (`crates/acui-wizard`) is the 0.12 setup wizard: it installs ActingCommand's Runtime, its
tools and the console into **one new folder** (what the Runtime calls a single-location root) and
connects the signed-in games in the MuMu emulator, or on Android phones on USB (a phone connects and shows
its screen; running tasks on it comes in a later version). Opened from Explorer it is a window with the console's
look and icon. It opens in the language Windows shows its own interface in (Chinese on a Chinese Windows,
English otherwise) and switches between 中文 and English at the top right at any time; with a command it
is a command line (see below). It goes on no network, downloads nothing, and does not change any
ActingCommand already on the computer.

**The install set.** The wizard installs from an "install set" only: a folder holding `install-set.json`
(`actingcommand.install-set.v1`) and every file it lists — the Runtime zip, the Tools zip, the console
zip, one standard pack zip per game (with the licence and notice files that go beside it) and the
text-recognition (vision) files — each with its size and SHA-256. The wizard looks for `install-set.json`
next to itself first and asks for the folder when there is none. It checks every file's size and SHA-256,
each of the three program zips file by file against its own `BUILD-MANIFEST.json` (with the commit the set
names), the `interfaces` of the console's and the Runtime's manifests as the Runtime's
`contracts/component-interfaces.md` checks them (`runtime-client` and `actingd-config` must overlap, the
Runtime's highest `ledger` and `runtime-outcomes` revisions must lie in the console's range; this console
declares `runtime-client` [12, 14], so a set whose Runtime declares at most 11, v0.12.72 or earlier, is
refused, and v0.12.73 to v0.12.77 pass), and each
standard pack's `bundle.json`, `applications.json`, `schedule.json` and `interfaces.json` (its `package`
revision must lie within the range this Runtime declares). The vision files must carry ONNX Runtime's
two files exactly as the Runtime pins them (`ort/onnxruntime.dll`, 17,328,152 bytes, SHA-256
`e7eedec6…bff40`; `ort/onnxruntime_providers_shared.dll`, 22,040 bytes, `265c8daf…ec3b6`): with
DirectML the Runtime refuses any other; with the CPU it does not check them, but a set holds this one pinned
build either way. They must also carry its `ort/licenses/onnxruntime/LICENSE` and
`ThirdPartyNotices.txt`. They may carry DirectML, `ort/DirectML.dll`,
only the file the Runtime pins (DirectML 1.15.4: 18,527,776 bytes, SHA-256
`9c9e6d822561c6c41b90e6994b3e8857cf1d66dbfb1e0c4c799c7c89b4e92da1`, Runtime
`crates/vision-ffi/src/runtime_pin.rs`), and then must carry its licence files too, the three the Runtime's
tool registry (`scripts/windows-tools/windows-tool-sources.v1.json`, `directml-1.15.4`) has copied beside it:
`ort/licenses/directml/LICENSE.txt`, `LICENSE-CODE.txt` and `ThirdPartyNotices.txt`. The configuration still
names the CPU provider (`vision.execution_provider` `cpu`): a run on the CPU loads only
`onnxruntime_providers_shared.dll` and `onnxruntime.dll` whether or not `DirectML.dll` lies beside them, and
neither `check-config` nor a start looks at it for `cpu` (Runtime `contracts/vision-model-folders.md`,
"Loading"); selecting DirectML and the graphics card comes later. The licences of the text-recognition models
(the Apache-2.0 licence of PP-OCR, for one) are `vision.licenses`, at least one when the set carries a
model, laid at `<root>\licenses\vision\<path>` by the rules of a pack's own files below. Anything wrong stops it before anything is
written: a damaged file, a pack or console that does not match this version and a set it cannot read each
get a plain sentence, with the technical detail in small print below. Whoever gives you the package puts
the set together.

The files that go beside a standard pack are its game's `files`, laid at `<root>\licenses\<game>\<path>`;
`path` is a plain relative path, each once per game. `required_files` names the `path`s the pack must not
go without (the licence and attribution of what it carries from elsewhere, an AGPL-3.0 project's for one);
a set that lacks one of them is refused:

```json
"bundles": [
  {
    "game": "arknights", "file": "bundles/arknights-resources.zip", "size": 123, "sha256": "…",
    "files": [
      {"path": "pack-files/NOTICE.md", "file": "bundles/arknights/NOTICE.md", "size": 1, "sha256": "…"},
      {"path": "LICENSES/MaaAssistantArknights/LICENSE", "file": "bundles/arknights/LICENSE", "size": 1, "sha256": "…"}
    ],
    "required_files": ["pack-files/NOTICE.md", "LICENSES/MaaAssistantArknights/LICENSE"]
  }
]
```

The vision files and the models' licences:

```json
"vision": {
  "provider": "cpu",
  "files": [
    {"path": "ort/onnxruntime.dll", "file": "vision/onnxruntime.dll", "size": 17328152, "sha256": "…"},
    {"path": "ort/onnxruntime_providers_shared.dll", "file": "vision/onnxruntime_providers_shared.dll", "size": 22040, "sha256": "…"},
    {"path": "ort/licenses/onnxruntime/LICENSE", "file": "vision/onnxruntime/LICENSE", "size": 1094, "sha256": "…"},
    {"path": "ort/licenses/onnxruntime/ThirdPartyNotices.txt", "file": "vision/onnxruntime/ThirdPartyNotices.txt", "size": 331175, "sha256": "…"},
    {"path": "ort/DirectML.dll", "file": "vision/DirectML.dll", "size": 18527776, "sha256": "9c9e6d822561c6c41b90e6994b3e8857cf1d66dbfb1e0c4c799c7c89b4e92da1"},
    {"path": "ort/licenses/directml/LICENSE.txt", "file": "vision/directml/LICENSE.txt", "size": 1, "sha256": "…"},
    {"path": "ort/licenses/directml/LICENSE-CODE.txt", "file": "vision/directml/LICENSE-CODE.txt", "size": 1, "sha256": "…"},
    {"path": "ort/licenses/directml/ThirdPartyNotices.txt", "file": "vision/directml/ThirdPartyNotices.txt", "size": 1, "sha256": "…"},
    {"path": "models/PP-OCRv6_medium/det.onnx", "file": "vision/det.onnx", "size": 62032837, "sha256": "…"},
    {"path": "models/PP-OCRv6_medium/rec.onnx", "file": "vision/rec.onnx", "size": 76554979, "sha256": "…"},
    {"path": "models/PP-OCRv6_medium/keys.txt", "file": "vision/keys.txt", "size": 74947, "sha256": "…"}
  ],
  "licenses": [
    {"path": "PaddleOCR/LICENSE", "file": "vision/PaddleOCR/LICENSE", "size": 1, "sha256": "…"}
  ]
}
```

**Twelve pages.** Pages 1 to 10 only gather choices and run read-only checks; nothing is written but the
device bridge page 7 lays into the install folder to find the phones with (with Android phone ticked), which
the page says. Cancel or closing the window on those pages asks first, and quitting leaves nothing behind
but that bridge, which the question then names (closing is held off while it is being laid).

1. **Welcome**: what will be installed and what to have ready (64-bit Windows 10 or 11, about how much disk
   space). The games are named as their packs name them: before the
   set is checked, the wizard reads only the small `applications.json` of each standard pack zip for its
   name, and shows the folder name when that cannot be read. What `acsetup.toml` held that could not be
   taken is said here in amber, one sentence each (see "Settings file acsetup.toml").
2. **Usage**: what ActingCommand is set up for. **MuMu emulator** is ticked by default, as the wizard was
   before this page, and says what it needs (MuMu installed, at least the version the Runtime takes, with
   the game installed and signed in). **Android phone** can be ticked too, and says what it does today:
   it connects and shows its screen; running tasks comes in a later version (its policy row is written
   `available` false, so the Runtime prepares and self-checks the phone but never sends it a task, and its
   picture is the console's refresh, a read-only capture). **iOS device** (not supported
   yet) is greyed and cannot be ticked; a screen reader hears its reason with its name. Runtime v0.12.74
   knows an iOS instance (`device.system: "ios"`), and v0.12.75 takes a read-only frame of it through
   `<root>\tools\acib.exe` (#479 F-3a), but nothing presses on it, runs or schedules there, its release
   ships no `acib` (so `check-config` warns `device_acib_missing` for such an entry), and that capture has
   never yet been run against a phone, so the box stays greyed. Nothing ticked is
   allowed too: the page then says the wizard installs only the core and sets up no instance, and how to add
   instances and applications later. Without MuMu, page 6 is passed by and MuMu is not looked for; without Android phone,
   page 7; with neither, page 8 too (Next on Games goes to Options, Back on Options to Games, the step bar
   shows each page passed by as skipped). Unticking MuMu drops the emulators chosen and their applications, as
   skipping page 6 does, and ticked again, page 6 looks for MuMu afresh; unticking Android phone drops the
   phones and their applications and what page 7 found, and ticked again, page 7 lists afresh (the device
   bridge it laid stays where it is, and the install takes it). The usage is the window's alone: the plan
   file has no field for it.
3. **Files**: the install set is checked with a progress bar and a line in plain words under it (how many
   files are checked, which program or game was just checked); repositories and commits go to the setup
   log only. Then its versions and games are listed.
4. **Location**: by default `X:\ActingCommand` on the first local fixed drive other than the system's, else
   `%USERPROFILE%\ActingCommand`; when that one exists and is not empty, `-2`, `-3`, … are tried. Type a
   folder or pick one with Browse… (the folder picker belongs to the wizard's window, which takes no input
   while it is open); once typing pauses, each rule gets a ✓ or ✗: the folder does not exist
   or is empty (or holds only the `tools` page 7 laid into it), its last name is not `A` or `B`, the path holds no `'` or `%`, it is not inside another
   ActingCommand, it is none of ActingCommand's per-user folders `%APPDATA%\ActingCommand` (the global
   console settings `acui.toml` live there) and `%LOCALAPPDATA%\ActingCommand` (the console's and the
   Runtime's logs, which every watchdog reads), lies in none and holds none, and the disk has room. Any ✗
   keeps Next off. The window writes sizes in GB and MB (counted in 1024s, as Explorer does); the setup log
   and the command line write GiB and MiB.
5. **Games**: tick the games to install; every game of the set is listed, all ticked by default.
6. **Emulator** (with MuMu ticked on page 2): MuMu is found read-only (as the Runtime finds it: a running MuMu, the registry's uninstall
   entries, the MuMu folders in Program Files) and `MuMuManager.exe info -v all` lists its emulators (no
   window, within 10 seconds by default, `wizard_mumu_query_seconds`); no emulator is opened or closed. No emulator is ticked to begin with: the
   person ticks the ones to hand over, and Next with none ticked asks first (with Android phone ticked it
   goes on to page 7 instead, where the phones may bring instances). The page says what the
   wizard calls an instance from here on: each emulator ticked becomes one instance in ActingCommand; an
   instance is one emulator or one phone, and each game signed in on it is an application. An emulator another ActingCommand on this computer already uses is
   greyed, and ticking it asks first. The other installations are found two ways: a running
   `actingcommand-actingd.exe`, and a registered watchdog task (which finds a stopped one too); its
   configuration uses an emulator when it binds it by index, name, `serial` or adb port. Without MuMu the
   page can be skipped (on to page 7 with Android phone ticked): the set is installed without emulators'
   instances, to be added later.
7. **Phones** (with Android phone ticked on page 2): the phones are found by the install folder's own
   device bridge, the root's adb and Lab, the very ones the Runtime will use. So on entering, the page
   first lays the Tools into `<root>\tools` (each file read back against its manifest's size and SHA-256,
   as step 2 lays them), saying so and that this is the one write before the install: page 4 then takes a
   folder that holds that `tools` alone, and the install checks it file by file and takes it as its own.
   Then it asks the Lab, with `actinglab --json help devices` and `help devices bind`, whether `devices`
   takes `root` and `key_salt_env` and `devices bind` takes `config`, `device_key`, `root`, `key_salt_env`
   and `bound_via` (no version is read); a Lab that lacks one gets "the Runtime in this setup package
   cannot bind a phone before the install yet", and Next stays off. Then it lists the devices with
   `actinglab --json devices --root <root> --key-salt-env ACSETUP_DEVICE_KEY_SALT`: the key salt is
   minted once for this run of the wizard and given only in that variable of the Lab's environment, on no
   command line and in no log (the adb the Lab runs inherits that environment, and so does an adb server
   that adb starts, which keeps running after the wizard). Each row is the device's model (else "unknown model"), its connection and
   its state; no serial is shown (the answer carries none). Only a row on USB in the state `device` with
   its device key can be ticked; every other row is listed as it is, with what to do: allow USB debugging
   on the phone (`unauthorized`); the computer lacks the phone's USB driver, which comes from the phone's
   maker and is not included, or it is not connected well (`no`, `offline`); an emulator or a wireless
   connection, which is no phone (`tcp`). "Refresh" lists again; with none found the page says so and how
   to add one later, and going on with no phone ticked is allowed. A lay that fails says why and what it
   wrote where, keeps Next off and deletes nothing; "Refresh", or coming back to the page, lays again (a
   folder that still holds what that lay left is refused as any folder that is not new or empty is), and
   so does a page whose asking or listing failed.
8. **Applications** (with an emulator or a phone ticked): per ticked emulator, its name on a line of its own
   and below it the application's name (by default "game-index"), game and server, the game's box taking the
   rest of the line so a game's name in both languages shows whole; under Advanced, the touch and capture
   methods (both `nemu_ipc` by default) and "Open this emulator when ActingCommand starts" (off by
   default). Per ticked phone, a phone's application the same way, named "game-phoneN" by default, with a
   phone's methods under Advanced (`adb_shell_input` and `adb` by default; capture may be `scrcpy`) and no
   emulator to open; the page says which applications are on the emulators and which on the phones. Names must
   differ, hold no space, not begin with `-` (the Lab's command line, which binds a phone by its name,
   would read such a word as an option) and not be too long: with two or more applications on one game, the
   Runtime's schedule names each task copy `<id>@<name>`, at most 128 bytes, so a name's limit follows from
   the longest id in that game's `schedule.json`, and a phone's name is at most 248 bytes too.
9. **Options**: desktop and Start menu shortcuts (on by default); run automatically after sign-in (the
   Runtime's watchdog scheduled task, **off by default**; leave it off when another ActingCommand on this
   computer already runs automatically); start when setup finishes (on); on the first start, keep every
   application paused (on: ActingCommand starts playing only after you check each application in the console and
   press "Put All on Duty"). Only a Runtime the wizard started takes the pause, so the pause goes with the
   start: without "start when setup finishes" it is greyed out and unticked, and the page says that the
   applications then go on duty at the first start (a plan file with applications that asks for the pause without
   the start is refused). The watchdog needs no rule: it never starts a root that never started, so without
   "start when setup finishes" the installation stays down until you start it. Last, the developer
   declaration in the owner's words, "I'm a developer / I know what I'm doing" (off): ticked, the console's
   settings file gets `developer = "yes"` after `lang`, and the console shows the switches only a developer
   should see; unticked, the file names no such key. The console's settings page turns it on and off later.
   Then "An agent harness is installed (to make resources and goals with it)" (off): ticked, the settings
   file gets `agent_harness = "yes"`. Either of these two ticked installs the Lab's entries for agents and
   for people to use it directly, as before. With neither, the install leaves the Tools' two MCP programs
   (`actinglab-mcp.exe`, `actingcommand-mcp-entry-g2.exe`) out and hands the folder to the Runtime's
   installer with `adopt --mcp false`, which records it so that no update adds them back; the Lab itself
   (`tools\actinglab.exe`) is always installed. "Next" then first asks the setup package's own Lab (`help
   adopt`, laying the Tools into the folder as the phone page does when they are not there yet) whether it
   can leave them out; a Lab before Runtime 0.12.195 cannot, and the page says so and goes no further:
   tick one of the two, or use a newer package. Neither ticked, the wizard and the console show no command
   line of the Lab.
10. **Confirm**: the location, versions, games, the usage ("MuMu emulator", "Android phone", both, or
    with nothing ticked "only the core, no instance"), with Android phone ticked the phones (how many and
    their applications' names, or none chosen, to be added later), applications, options, the folders created
    and the files written, all listed (with `licenses` when a chosen game or the text-recognition models
    bring licence files, `install-wizard.config.json` with applications, the start and the pause, and
    `state\private\device-bindings.json` with a phone, the one file that keeps the phones' serials); with
    applications and no first pause, a note that they go on duty as soon as ActingCommand starts. Page 4 says
    the same of the folders. Once Install is pressed there is no going back to the earlier pages.
11. **Install**: step by step, each done, skipped or failed, the step under way with a line of detail and a
    progress bar. Before writing, the install files, the emulators and the folder are checked once more. A
    failed step stops the install; what was written stays as it is, and the wizard deletes nothing. Closing
    the window while it installs is held off.
12. **Finish**: where it was installed, where the setup log is and which shortcuts were created. "Open
    console" (the new root's `ui\acui.exe`, started apart from the wizard and without any `ACTINGCOMMAND_…`
    or `ACTINGLAB_…` variable the wizard inherited) and "Open folder" are for the person to press; the wizard
    opens nothing by itself. Only with applications does the page speak of them (all paused for now, and
    checking each in the console); with phones' instances it says they are bound, and that they connect
    and show their screen while running tasks comes in a later version. The page also says how to add
    instances and applications later, since the console cannot add
    them yet: run the wizard again into another folder (a second, separate ActingCommand), or wait for a
    later version. A device bridge page 7 laid into another folder than the one installed stays there, and
    the page says where. After a failure the page says which step and why, offers to copy the error and
    to open the setup log (which holds the paths of the install folder and others, the profile folder
    written as `%USERPROFILE%`), and lists how to undo what the install actually did, item by item. A
    Runtime it started that may be running without a pause the install confirmed (no pause asked for, the
    pause not set yet, or not confirmed by the start that brought the applications or by the last read) is
    closed formally before the failure is shown, and the list says it is stopped; a Runtime that may still
    run is listed with whether it is under the first pause, or that the pause is not confirmed and it may be
    playing, and how to stop it (open `<root>\ui\acui.exe` and hold "Request Shutdown", or run
    `"<root>\tools\actinglab.exe" shutdown --wait 60s`, the seconds of `wizard_shutdown_wait_seconds`); when step 14 failed
    after its close, the Runtime is already stopped and keeps the first pause for its next start. Then a
    watchdog it installed (`"<root>\tools\actinglab.exe" watchdog uninstall`), the
    shortcuts it created (their paths), the Tools page 7 laid (an adb they hold may still run in the
    background and keep a file in use until the computer restarts), and what the phones' binds left in
    `<root>\state\private`: every file found there after each bind, whatever it answered (the binding
    file, or the `.tmp` a write that failed leaves), which may hold the phones' serials and is not to be
    sent to anyone, and a bind that did not finish in time and was left running, which may still write
    there; it all goes with the folder. Deleting the folder comes last. Without the Lab's entries (neither
    the developer declaration nor the agent harness ticked) no command line of the Lab is listed: the
    Runtime is stopped with the console's "Request Shutdown" alone, and the watchdog's task is deleted in
    Windows' Task Scheduler (at the top of its library, the task whose name begins with "ActingCommand
    Runtime watchdog" and whose description names the folder).

**What it lays down:**

```text
<root>\
  runtime\              the Runtime
  tools\                the tools (with Android phone ticked, laid by page 7 already)
  ui\                   the console (acui.exe)
  packages\<game>\      standard packs, in the installed layout the Runtime reads
  licenses\<game>\      the licence and notice files beside a standard pack (when the set has them)
  licenses\vision\      the text-recognition models' licences (when the set has them)
  vision\               text recognition: ort\ (with ONNX Runtime's licence files, and DirectML.dll with
                        its own in ort\licenses\directml\ when the set carries it) and models\<model>\
  state\                the records (the state root)
  state\private\device-bindings.json  the phone bindings (with a phone's application only): each phone's
                        serial for its application, kept in this file alone
  actingd.config.json   the Runtime's configuration
  install-wizard.config.json  the full configuration with the applications (with applications and the first
                        pause only; once in place, the same as the line above)
  actingd.config.json.prev-<ms>  the configuration without the applications, kept by `config replace`
                        when step 14 puts the full one in place
  acui.toml             this installation's console settings (the language, and the developer
                        declaration and the agent harness when ticked)
  install-wizard.log    the setup log
```

The sixteen steps of page 11, in order: create the folders and the setup log; lay out the Runtime, the Tools
and the console, each file checked against its `BUILD-MANIFEST.json` (the Tools page 7 laid are checked
file by file once more and laid no more); place the vision files, each against
its hash, and the models' licences in `licenses\vision\`; lay out the standard packs (each zip's SHA-256 computed once more right before, against the set)
and place the files beside each, each against its hash, in `licenses\<game>\`; check each game with
`actinglab standard-pack check`; write the configuration (as `actingd.config.json.part` first); bind the
phones, each phone's application with `actinglab --json devices bind <name> --device-key <key> --key-salt-env
ACSETUP_DEVICE_KEY_SALT --config <root>\actingd.config.json.part --bound-via ui --root <root>`, by the
device key page 7 listed it with under the same run's key salt (again given only in that variable of the Lab's
environment), against the candidate before its check: the Lab finds the phone again by its key and
writes its serial for the name into `state\private\device-bindings.json` and nothing else of the state
root; only `device_binding_changed` passes, and a refusal stops the install with its code and what to do
(`device_key_unknown`: the phone is not in adb's list now, unplugged or not connected again yet; `device_row_unbindable`: its
state, debugging not allowed or no driver, for one), the step skipped without a phone's application; put the
configuration in place only once `actingd check-config` passes (it refuses a phone's application without a
binding, `device_binding_missing`); hand the root to the Runtime's own installer with `actinglab
adopt`; write the console settings; create the shortcuts (named after the root folder, such as
"ActingCommand Console (AC2)", with a number when that name is taken: someone else's is never touched);
start (`actinglab up`: exit 0, and none of the post-start checks its answer lists under
`post_check.checks` with `fail_class` true may be `fail`, else the step fails naming each failed check with
its values, since a start reports a failed check without refusing; one outside that class that fails, a
slow ledger open for one, is noted only); pause for the first start (`actinglab pause --reason
first-start`); connect the applications: stop the Runtime, put the configuration with the applications in place,
start it again (below); confirm the Runtime is online with `actinglab status`; install the watchdog
(`actinglab watchdog install`). Steps not chosen show "Skipped". Every child program runs without a window;
the window shows each answer's reading, and the setup log has it too, with the answer's whole output on a
line of its own. The Lab's answers to the phone list (page 7) and to the binds (step 7) may come while the
adb server it started still holds the Lab's output open, with a Lab before Runtime 0.12.73: the Lab runs
adb, an adb that finds no adb server of its own version running starts one, and that server inherited the
Lab's output and kept it for as long as it ran (from 0.12.73 the Lab makes its own standard handles not
inheritable as it starts, #398 DB-3, so its answer ends as any other). So once
the Lab has exited and its answer ends with its whole result line, the wizard takes that answer as any
other (its exit code and outcome judged as ever) and the setup log says the output was still held; an
answer that is not whole fails as before, saying why.

Why the applications come last: a global pause stops no run already under way, so a Runtime started with its
applications could dispatch between the start and the pause. With applications and the first pause, step 8
checks the full configuration, keeps it as `install-wizard.config.json` and puts in place the same
configuration without the applications (the same salt, state root and MuMu folder, through `check-config`
too); once the Runtime runs it and the pause is set, step 14 connects the applications in three parts, each
answer checked:

1. the formal close, `actinglab --json shutdown --wait 60s` (the root's own Lab, the seconds
   `wizard_shutdown_wait_seconds`'s; UI v0.12.73 and earlier ran `actingctl request-shutdown`),
   which must answer `runtime_shutdown_completed` (not `actinglab down`: its stop keeps a hold of its own
   that the console does not lift);
2. `actinglab config replace install-wizard.config.json --sha <its SHA-256>` with no Runtime running: it
   checks the file with this build's `check-config` and swaps it, the replaced one kept as
   `actingd.config.json.prev-<ms>`; its answer must say `runtime_running` false, and the file in place is
   read back against the full configuration's SHA-256;
3. `actinglab up` again, judged as step 12's.

The global pause is a persisted runtime fact that every start that is not installer-held restores before
any application is prepared (Runtime `contracts/scheduling-pause.md`, "Persistence, no expiry"), so the start
of part 3 comes up paused. The wizard does not run `config replace` on the running Runtime: on a test
machine (0.12.58) it was refused that way twice, `install_command_refused` with `post_check_failed`
(`count` 1), although the file had been swapped and the Runtime restarted with its pause restored. The row
that failed is `no_seeding`: a new root's state is still tagged `seed` on its first restarts, which `up`'s
own check passes (with `earlier_runtime` false) and the restart inside `config replace` does not; it fails
the same with no application and an unchanged configuration, and the note `guard_failed` `foreign_pauses` (the
first pause) comes either way and fails nothing. In the order above the same machine passed every part: the
close completed, `config replace` answered `install_command_done` with `runtime_running` false, `up` exited
0 with all ten post-start checks passed, and `status` showed the first pause, the applications, and the first
task waiting on the global pause. The last read is the status once: online, the global pause still the
first-start one, no application running a task (a run is a failure, never a success), and every configured
application present. Until it passes, the pause counts as not confirmed, and a failure there closes the
Runtime.

Phones' applications come the same way. Step 7 binds them against the full configuration's candidate, so
step 8's check of it finds each bound; the configuration without the applications names no phone, and a
configuration without a phone has the binding file read neither by its check nor by its start (Runtime
`apps/actingd/src/config.rs`: the private binding file is read only when a handset is configured), so the
first start sees no binding at all, takes a state root that holds only `private\device-bindings.json` as a
new one (Runtime `contracts/device-binding.md`, "Against a candidate configuration") and has no application
for its `bindings` check to look for. Part 3's start registers each phone's application whether its phone is
plugged in or not, so its `bindings` check and the last read find it either way; a phone unplugged by then
is shown unavailable in the console until it is plugged in again. The first-start pause holds a phone's
application as it holds an emulator's: the pause gates every application's dispatch, whatever its instance.

The watchdog comes last, after the last read: it never starts a root that never started, one closed
formally or one the installer is working on, and starts only one whose last start ended in an error
(Runtime `contracts/runtime-watchdog.md`, "Decision", rows 3, 5, 6 and 7a). Last, it cannot start again a
start the wizard just reported failed, and a failure before it leaves no task.

**Other ActingCommand installations are left alone:** the wizard writes only the folder it creates, plus the
shortcuts and the watchdog task you tick; it never writes the global
`%APPDATA%\ActingCommand\acui.toml`, touches no other installation or state root, and starts or stops no
emulator. Every child program it runs (and "Open console") gets none of the `ACTINGCOMMAND_…` and
`ACTINGLAB_…` variables the wizard inherited, only the initiator it sets itself for the Lab's, so a wizard started where
another state root is named still acts on its own root only. It reads another ActingCommand for one thing
only: it finds each installation's root from the running `actingcommand-actingd.exe` and from the
registered watchdog tasks (`Get-ScheduledTask` in a hidden Windows PowerShell, read only, as the Runtime
reads its tasks), reads that root's `actingd.config.json` and nothing else, and marks on page 6 the
emulators it binds.

**Uninstalling:** there is no uninstaller. Stop the Runtime by holding "Request Shutdown" in this installation's
console; if automatic start is on, then run `"<root>\tools\actinglab.exe" watchdog uninstall` (the console's settings page only shows the watchdog); then delete the whole `<root>` folder and
the shortcuts the wizard made (the finish page lists them). An installation without the Lab's entries is told
to delete the watchdog's task in the Task Scheduler instead, as above.

**Command line:** with a command no window opens, and the output goes to the calling console (the release
build is a window program; its command line attaches to the parent's console).

```text
acsetup check-set --set <install set folder>
    checks the install set only and prints what it holds
acsetup discover [--mumu-root <MuMu folder>]
    lists MuMu's emulators and those another ActingCommand uses (read only)
acsetup install --set <install set folder> --root <new install folder> --plan <plan.json>
    installs as the plan says, with the steps of page 11
```

`acsetup --help` lists these and the keys of `acsetup.toml`, each with its default and range, from the
table the wizard reads by; every command writes first to stderr, in both languages, what that file held
that could not be taken (see "Settings file acsetup.toml").

Exit codes: 0 done, 1 failed (stderr says which step and why, and lists how to undo what the install did,
as the failure page does), 2 usage. The plan file holds what the
window gathers on pages 1 to 10, the usage and the phones aside (`actingcommand.install-wizard-plan.v1`): `language` (`zh` or `en`), `games`
(game folder names), an optional `mumu_root`, `instances` (the applications, each with `index`, `alias`, `game`, `server`, and
optionally `touch_backend`, `capture_backend`, `start_emulator`, `confirmed_in_use`) and `options`
(`desktop_shortcut`, `start_menu_shortcut`, `watchdog`, `start_after_install`, `pause_first_start`,
`developer`, `agent_harness`, with the window's defaults; a plan without `developer` is not declared, one
without `agent_harness` has none). Its rules are the window's; a plan that breaks one stops before anything is written. With neither
`developer` nor `agent_harness`, the last of the checks lays the Tools into the new folder and asks their Lab
`help adopt`, and a Lab whose `adopt` does not take `--mcp` stops the install there, saying so. A
plan file names no phone: one with `handsets` or an `instances` entry whose `device` is a phone's is refused, since a
phone is named by a key made under the window's own run's salt, which no file holds; phones are installed
from the window, which lists them and binds them in one run. So the command line skips step 7.

**Putting an install set together:** `tools/make_install_set.py` (Python 3, standard library only) writes
the set the wizard reads, in the same format; the two change together. It only copies files, hashes them
and zips the console's folder; it runs nothing it copies, and it deletes and overwrites nothing: **the
output folder must not exist yet**. It checks each input as it copies: the Runtime and Tools zips against
their `SHA256SUMS`, the console's folder against its `BUILD-MANIFEST.json`, each pack zip against the
`SHA256SUMS` beside it (a zip without one beside it, or not listed in it, stops the script) and its
`bundle.json`'s game, and each vision file against the
size and SHA-256 pinned in the script.

```text
python tools/make_install_set.py --out <new folder> --label <the set's name>
    --runtime-dir <folder with the Runtime release's two zips and SHA256SUMS> --runtime-tag <tag>
    --console-dir <this repository's release zip, unpacked> --console-tag <tag>
    --wizard <acsetup.exe from the same folder>
    --bundle <game>=<pack zip>                      one per game
    --bundle-file <game>=<path below licenses\<game>\>=<file>   each listed in required_files too
    --vision <path below vision\>=<file>            the seven pinned files, DirectML's four all or none
    --vision-license <path below licenses\vision\>=<file>        required when a model is given
```

**Dependencies:** `crates/acui-wizard` uses Slint (the window, the same workspace dependency as the
console), `serde`, `serde_json`, `sha2` (verification), `zip` (`default-features = false`, only `deflate`,
the version line the Runtime locks), `getrandom` (the configuration's `secret_fingerprint_salt` and each
`instance_id`) and, on Windows only, `windows` 0.62 (`Win32_Foundation`, `Win32_System_Com`,
`Win32_System_RestartManager`, `Win32_UI_Shell`: the Start menu and desktop folders through
`SHGetKnownFolderPath`, shortcuts through `IShellLinkW` + `IPersistFile`, the folder picker through
`IFileOpenDialog`; the version Slint already locks, so the lock gains no crate). The exe carries the
console's icon, compiled in by `winresource`.

The console's Win7 Aero frame adds this repository's `acui-glass` crate and no other crate to the lock. It
turns on Slint's `raw-window-handle-06` feature to reach the native window, and `acui-glass` uses
`raw-window-handle` 0.6 (the window as its face takes it, on every platform) and, on Windows only,
`windows` 0.62 (on top of the features above: `Foundation`, `Graphics_Effects`, `System`, `UI_Composition`,
`UI_Composition_Desktop`, `Win32_Graphics_Dwm`, `Win32_Graphics_Gdi`, `Win32_System_WinRT`,
`Win32_System_WinRT_Composition`, `Win32_System_WinRT_Graphics_Direct2D`, `Win32_UI_HiDpi` and
`Win32_UI_WindowsAndMessaging`: the subclass and hit test, the DWM attributes, the glass's window, Composition
and its Direct2D interop), `windows-core` (which the `#[implement]` macro names) and `windows-numerics`
(Composition's vectors), all at the versions Slint already locks.

### Settings file acsetup.toml

The owner's rule of 01-02 holds for the wizard too: how long it waits for each program it runs can be
changed in a file. The file is `acsetup.toml` beside `acsetup.exe`; it is optional, the wizard only reads
it, once as it starts (the window and every command alike), and never writes it; a change takes effect
when the wizard is started again. Without it every wait is the one the wizard has always used, so nothing
acts otherwise. It is written as the console's tuning keys are (see "Tuning keys"): one `key = value` a
line, flat keys with the unit in the name (`_seconds`, `_minutes`, `_ms`), no `[group]` headers, a `#`
comment on a line of its own (a comment after a value is part of the value), one pair of quotes round a
value stripped; a whole number in range is taken, read by the console's own reader (`acui-model`
`src/tuning/reader.rs`, which the wizard takes by its path, not as a dependency); of a key given more than
once the last line counts, and a last line not taken leaves the default.

What the file holds that cannot be taken keeps the default (or, for `wizard_shutdown_minutes`, what it
follows) and is said, in both languages, with the file, the line, the key, the value, why, and what the
run uses: in amber on the window's first page, on stderr before any command's output, and in the install
log `install-wizard.log`. That is a value not a whole number in range, a key the wizard has none of, a line
that is no `key = value` (a `[group]` header too), and a file there that cannot be read (every wait then
keeps its default). Nothing is moved into range. The install log also says which file was read and the
waits it changed, or that there is none.

`wizard_shutdown_minutes`, the close's whole time, leaves a minute beyond `wizard_shutdown_wait_seconds`
to connect and answer in, in whole minutes rounded up: not written, it is its default or that, whichever
is more; written shorter, it is refused and follows the wait. The failure page's and the command line's
`shutdown --wait` command says `wizard_shutdown_wait_seconds`.

Each is a whole number in the unit its name ends with. A program that only reads is ended at its time;
one that changes the root is never ended: past its time the install stops and says the program may still
run and was not ended. The Runtime's own programs:

| Key | Default | Takes | What it changes |
|---|---|---|---|
| `wizard_shutdown_wait_seconds` | 60 | 10–600 | How long the Lab's `shutdown --wait` waits for the Runtime to close (the close before the applications are connected, the close after a failure, and the command the failure page names); the Lab sets no most |
| `wizard_check_config_minutes` | 15 | 5–120 | How long each `check-config` of a candidate configuration may take |
| `wizard_pack_check_minutes` | 5 | 1–60 | How long `standard-pack check` of a game may take |
| `wizard_adopt_minutes` | 15 | 5–120 | How long `adopt` is waited for |
| `wizard_up_minutes` | 25 | 20–120 | How long each `up` is waited for; the Runtime's own start waits up to 120 s for memory and 900 s for readiness |
| `wizard_pause_minutes` | 10 | 2–60 | How long the first start's pause is waited for |
| `wizard_config_replace_minutes` | 20 | 15–120 | How long `config replace` is waited for |
| `wizard_shutdown_minutes` | 3 (at least `wizard_shutdown_wait_seconds` and a minute) | 2–30, and a minute beyond `wizard_shutdown_wait_seconds` | How long the close is waited for in all |
| `wizard_status_minutes` | 3 | 1–30 | How long the last `status` may take |
| `wizard_watchdog_minutes` | 5 | 1–60 | How long `watchdog install` is waited for |

The Lab's other rows, MuMu and the window:

| Key | Default | Takes | What it changes |
|---|---|---|---|
| `wizard_lab_help_seconds` | 60 | 15–600 | How long each `help` the pages and the checks ask the set's Lab may take (the phones, the Lab's entries, the external programs, the standby list) |
| `wizard_phones_list_seconds` | 180 | 60–900 | How long listing the phones may take (it may start the adb server first) |
| `wizard_phones_bind_seconds` | 180 | 60–900 | How long a phone's bind is waited for (never ended) |
| `wizard_runner_place_minutes` | 10 | 2–120 | How long placing an external program's host is waited for (never ended) |
| `wizard_runner_inspect_seconds` | 120 | 30–1800 | How long a look at an external program's folder may take (page 8 and the install) |
| `wizard_runner_plan_minutes` | 5 | 1–60 | How long the plan of attaching it may take |
| `wizard_runner_add_minutes` | 5 | 1–60 | How long attaching it is waited for (never ended) |
| `wizard_standby_check_seconds` | 180 | 60–900 | How long reading a game's standby packages may take (page 8) |
| `wizard_mumu_query_seconds` | 10 | 3–120 | How long each of the two `MuMuManager.exe` queries may take (page 6, the checks and `acsetup discover`; by default the Runtime's own bound) |
| `wizard_folder_check_pause_ms` | 300 | 100–2000 | How long typing in the install folder's box must pause before the folder is checked (page 4) |

## MCP for agents

The console has no MCP server of its own. The Runtime's Lab serves one: `actinglab-mcp.exe`, in
`<install root>\tools\`, a local MCP server over stdio, tools only, for agents such as Claude Code and
Codex, one tool per operation of the Lab's operation table (`ac_<the operation's words>`, `ac_status`
first). A client starts it through the MCP entry's second generation, which follows the installed build
and starts the server of the build in place:
`<install root>\mcp-entry\g2\actingcommand-mcp-entry-g2.exe --root <install root> [--client <name>] --`
(Runtime `contracts/install-cli.md`, "The MCP entry"). The Lab prints the registration for a client and
writes no client file:

```powershell
& '<install root>\tools\actinglab.exe' mcp config --client claude
& '<install root>\tools\actinglab.exe' mcp config --client codex
```

- `actinglab mcp entries` lists the MCP entries installed and their status.
- The server has no tiers: what a tool may do is what its Lab operation may do, and what changes the
  Runtime goes through the Runtime as the Lab's does, under the initiator `Lab-MCP`.
- Approvals, edits of the actingd configuration and Runtime restarts stay with the person.

The Runtime's old command line `actingctl`, its `mcp-serve` and the first entry generation (`g1`) are
retired (#434); this console and its setup wizard run none of them from UI v0.12.74 on. What each
operation takes and answers: `actinglab help <words>`, and the operation table
(`contracts/lab-operations.json` in the Runtime repository). The manual for agents is
`skills/actingcommand/` in the
[umbrella repository](https://github.com/HS7097/ActingCommand/tree/main/skills/actingcommand).

## Four layers, four crates

One Cargo workspace, dependency direction app → model → rows ← source, and source → model for the
one frame-grouping function the live picture shares with the ledger window:

- `acui-rows`: the only place that names contract types for the view model; it re-exports the contract
  types, and adds display functions, the display-name dictionary, and two flattened structures filled by
  `acui-source` and read by `acui-model`.
- `acui-source`: the read face, the only place that touches the state root. The offline face is
  `EvidenceSource::open` / `query` / `open_report` / `read_material`;
  `Session::open(root, mode)` picks one of it and the online `OnlineSource` according to `--source`, or
  gives back `Session::Unopened` with the ledger's own error (`LedgerOpenFailure`: code, operation,
  detail, io kind) when the ledger refuses the offline face, or, for `auto` that cannot connect,
  `Session::OfflineOffered` with why, opening no face at all; `material_reader()` hands material
  reading to the background thread. It also reads the applications' task facts once per session
  (`instance_facts()`): offline replayed at the pinned position, online with their status, the two
  reads the pin is taken from; for the fact snapshot's scope and value types it names the contract crate directly.
- `acui-model`: a pure Rust view model (tabs, filtering, paging, recovery collapsing, selection), with no
  dependency on slint and **no plain language either** — it gives structured facts only, and all wording
  is chosen by `acui-app` from the language tables. It puts an effect intent's points on the device frame
  through the Runtime's display adapter (`actingcommand-display-adapter`, which depends on the contract
  alone); it does not depend on the contract crate itself, whose types it takes through `acui-rows`.
- `acui-app`: the only crate that depends on slint; the `.slint` files are in `crates/acui-app/ui/`, the
  two language tables in `strings.rs`, and settings-file reading and writing in `settings.rs`. What the
  windows share — the language, the text size, the theme, the launcher's view, and the registry of the
  workbench and the ledger windows — is in `ui.rs`, on the event loop only; each window's skin by the
  theme is set in `skin.rs`. The
  ledger window is painted from its own state alone (`ledger/state.rs`, `ledger/paint.rs`), never from
  the read face; the read face is opened and held by the window's own reader thread
  (`ledger/worker.rs`), the reads leave their results in the state first, a frame is read and
  decoded on the window's own worker (`ledger/frame.rs`), and the conditional resume is in
  `ledger/resume.rs`.

`slint` 1.17.x, `default-features = false`; the ledger is read-only to the console (what the Runtime
records of the console's own requests — the start press, shutdown and resume requests — it records itself; the
status read appends nothing), the only control entry points are the launcher's two buttons (start /
request shutdown, see above), its owner-unlock entry (a confirmed `actingd unlock-owner`) and the ledger
window's confirmed conditional resume (end of "Launcher"), and there
is no approval entry point; of the console crates only two carry tests: `acui-model`, four unit tests of
`stopped`, the pure decision inside `stop_marked` (UI-3e3), and `acui-source`, six unit tests of
`pack::switch`, the pure decision of what a press of a task switch writes (UI-3f2). CI builds the workspace
and then runs just the crates that hold unit tests of pure functions, now
`cargo test --locked -p acui-model -p acui-source -p acui-wizard` (`acui-wizard` is the setup wizard, with
tests of the pure functions that only compute: the install set, the folder rules, the layout mapping, the
configuration, the name rules, the console's interface edges, the variables a child does not inherit,
what the Runtime's answers say, which emulators another installation binds, what a failure left to
undo and how its settings file `acsetup.toml` is read); the UI and the workspace as a whole are not tested. The
launcher is in
`crates/acui-app/src/launcher.rs`, where the paths come from in `install.rs`, the technical log and the
startup-failure window in `report.rs`, and the client operations — probe, request shutdown, recording
the start press, the online open's status and fact reads, and the conditional resume — are in `acui-source` (`probe_runtime` /
`request_shutdown` / `record_start` / `instance_facts` / `resume_paused`).

Every background worker — the probe at startup, the whole start (probe, launch, readiness poll and its
record), request shutdown, unlock-owner, a conditional resume, a frame read, and every worker of the setup
wizard (checking the install set, checking the folder, the emulator search, the folder picker, the install) — is started through
`std::thread::Builder`. A thread the system refuses is stated, with the OS error, where that action
reports, and what the worker would have cleared (the probe, start, shutdown, unlock or resume in flight, the save
in progress, the frame request) is reset: never a panic on the event loop. A start whose thread cannot
start launches nothing, and the line says so. A child that was killed but could not be reaped is
said as that, not as a kill that failed.

Three more crates sit outside these four layers. `acui-glass` is the native half of the Win7 Aero frame,
used by `acui-app` through a safe face that knows nothing of Slint: all the console's Win32 and WinRT window
code and its unsafe code for them are there, and off Windows it only says it cannot. `acui-wizard` (binary
`acsetup`) is the 0.12 setup wizard: a back-end library with the window and the command line that share
it; it depends on none of the four layers (its dependencies are under "Setup wizard acsetup"), and takes
`acui-model`'s whole-number reader (`src/tuning/reader.rs`) by that file's path for its `acsetup.toml`.
`acui-host` holds what the wizard and the console share about this machine.

## Icon

The application icon is the black single-figure "commander" mark; the assets are in
`crates/acui-app/assets/`: `acui-256.png` (256×256 transparent PNG) and `acui.ico` (multi-size, 16..256).

- **Window and taskbar icon**: `Window.icon: @image-url("../assets/acui-256.png")` in `app.slint`.
- **Executable icon**: in `build.rs`, `#[cfg(windows)]` calls `winresource` to compile `acui.ico` into the
  exe's resource section; this dependency hangs under `[target.'cfg(windows)'.build-dependencies]` and is
  not compiled on Linux.
- **acsetup**: the same assets, not copied: `crates/acui-wizard/build.rs` and `ui/wizard.slint` point at
  those two files in `crates/acui-app/assets/` with relative paths; `ui/wizard.slint` imports the
  console's kit `crates/acui-app/ui/kit/` the same way.

## What the read face blocks

These are not worked around; they are displayed as they are, and recorded here. File references are
to the Runtime source at the pinned rev.

- **Event and repair counts: resolved offline; online, the event count only**. `GlobalLedgerMetadata`
  (`crates/ledger/src/global/evidence.rs`) now states `event_count()` and `repair_count()` from the
  authenticated metadata, without verifying any material, so the console no longer needs
  `GlobalLedger::open_evidence` (same file) for them. The application card shows both, and the
  number of rows **loaded in this view** separately; the two are never mixed. Over an incomplete read the
  event count covers only the verified prefix, and the card says so. The SQLite medium has no repair log
  (`None`), and the card says so instead of showing 0; the repair log does not share the event snapshot's
  sequence boundary. Online, the event count is the pinned position, as
  `contracts/runtime-state-observation.md` states (sequences are gap-free from 1); neither the page
  (`LedgerReadScope`) nor `runtime-info.json` states the repair count, so that line says the Runtime does
  not state it.
- **Whole-material read: resolved on both faces**. `read_material_complete`
  (`crates/ledger-forensics/src/material.rs`) reads one whole object: fresh ledger metadata twice, one
  reader, one whole-file hash, bounded by `max_material_bytes` and a deadline. The offline face calls it
  with the 8 MiB frame limit and a 30-second deadline (no Runtime caller of it sets one yet; the
  contract's 4-second `RUNTIME_MATERIAL_READ_BUDGET_MS` bounds a single range read, not a whole
  object). Online, the typed client's `RuntimeClient::read_material_complete`
  (`crates/runtime-client/src/client.rs`) gives the same result shape over verified ranges, and the
  console calls it with the same limit and deadline; the Runtime still verifies the whole material for
  every range (a 3.6 MB frame is 19 ranges of 192 KiB).
- **Application facts (the Runtime's instance facts): resolved on both faces, at different positions**. Online, the fact store is read
  through `RuntimeClient::runtime_fact_snapshot()` (`crates/runtime-client/src/client.rs`), which
  answers at the Runtime's latest position, at the pin or past it. Offline, `runtime_facts_at`
  (`crates/ledger-forensics/src/runtime_facts.rs`) replays the store at the pinned position itself,
  under the Runtime's own replay rules; the console never folds `runtime.fact_*` events itself. Lease
  state comes only from the online status read, so offline has none.
- **Geometry and frames cannot be brought together on two early state roots**. In two early real-device
  state roots the console was first checked against, the only events carrying a `capture.frame`
  artifact are `artifact.created` / `artifact.verified`, and their payloads hold no geometry; the only
  events carrying geometry are a handful of `task.effect_intent`, whose payload is a single tap
  coordinate and whose `links` hold **no** `frame_id`. The ledger gives no relation joining the two, so
  the console does not join them — the real frame is drawn as it is, and the overlay is empty. At the
  pin, `task.effect_intent` can state the frame extent its coordinates are in (`frame_extent`,
  `crates/actingcommand-contract/src/event/payload.rs`) and `task.geometry_observed` its frame's extent
  (`TaskGeometryFrame::extent`, same file); the overlay canvas uses that extent when an event states
  one. The effect intents on those two roots state none, so their size stays "not recorded".
- **Neither of those roots holds artifact eviction facts**, so the eviction placeholder does not appear
  on them; the code path is written to the contract.

## License

`GPL-3.0-only`. The repository includes the full LICENSE text; the workspace `license` field and the SPDX
header of every `.rs` / `.slint` file agree with it. The interface is rendered by
[Slint](https://slint.dev), used under its GPLv3 licensing option. The Runtime crates depended on
(contract / display-adapter / ledger / ledger-forensics / runtime-client / runtime-config) are `AGPL-3.0-only`, and the
two combine under GPLv3 section 13.

No source code of another automation project is in this repository. The upstream license matrix of the
whole family is in the umbrella repository's
[LICENSE_POLICY.md](https://github.com/HS7097/ActingCommand/blob/main/LICENSE_POLICY.md).
