//! The Silhouette cutters' driver (fork: `docs/cutting/ARCHITECTURE.md` › 6), written from
//! [`docs/cutting/protocol-silhouette.md`](../../../docs/cutting/protocol-silhouette.md), never
//! from another implementation's code. No I/O: it turns a cut job into the machine's commands and
//! reads its answers; `vectorcraft-cutter`'s sender does the sending.
//!
//! A job is: initialise; the mat; for each operation its tool settings (holder, force, speed,
//! blade offset), then each of its paths as a move to the start with the blade up and cuts along
//! it with the blade down, once per pass (a closed path round and on by the overcut); then the
//! head moved past the work and the end of the job. Commands are ASCII ending in ETX; positions
//! are whole machine units, 20 per millimetre, the vertical value first. Facts not yet checked on
//! a machine are marked "to confirm" in the protocol notes.

#![forbid(unsafe_code)]
#![doc(test(attr(forbid(unsafe_code))))]

// Fork (C4.11): every job checked before it is sent.
pub mod check;
// Fork (C4.10): reading back what is sent.
pub mod decode;
// Fork (C18.14): materials from the maker's software's export.
pub mod studio;

use vectorcraft_cutjob::Piece;
use vectorcraft_cutjob::{CutJob, ToolSettings};
/// What a holder has in it (C10.3), for those that read [`tool_warnings`]' holders.
pub use vectorcraft_cutter::tools::Fitted;
use vectorcraft_cutter::{Check, DeviceInfo, DeviceStatus, Driver, Encoded, Native, ORIGIN_ADJUST_MM};

/// Graphtec's USB vendor id, which Silhouette's machines use.
pub const VENDOR_ID: u16 = 0x0B4D;
/// Machine units per millimetre.
pub const UNITS_PER_MM: f64 = 20.0;
/// Most bytes in one chunk.
pub const CHUNK_BYTES: usize = 4_096;
/// The answer to a registration mark search that found them: four spaces, `0`, ETX.
pub const MARKS_FOUND: &[u8] = b"    0\x03";
/// How long the machine may take to find the marks, ms.
pub const MARK_SEARCH_MS: u32 = 40_000;
/// The search starts this far (mm) before where the top-left mark should be, on each axis.
const SEARCH_LEAD_MM: f64 = 10.0;

const ESC: u8 = 0x1B;
const EOT: u8 = 0x04;
const ENQ: u8 = 0x05;
const ETX: u8 = 0x03;
const NAK: u8 = 0x15;
/// The most holders read from an answer to the tools query.
const MAX_HOLDERS: usize = 4;

/// What a holder's code in the answer to the tools query stands for (protocol notes › Status):
/// an empty holder, a tool, or a code this version doesn't know; the Kraft blade's one code is
/// the 2 mm blade in holder 1 and the 3 mm one in holder 2.
/// The tools answer in `answer`: the last part ended by ETX with a comma in it (one code per
/// holder, and the Cameo 3 and later have two), so a late status answer read before it (`0`+ETX)
/// isn't taken for it.
fn tools_segment(answer: &[u8]) -> Option<&[u8]> {
    let mut parts: Vec<&[u8]> = answer.split(|b| *b == ETX).collect();
    // What follows the last ETX isn't a whole answer yet.
    parts.pop();
    parts.into_iter().rev().find(|p| p.contains(&b','))
}

fn fitted(code: &str, holder: usize) -> vectorcraft_cutter::tools::Fitted {
    use vectorcraft_cutter::tools::Fitted;
    let id = match code.trim().parse::<u32>() {
        Ok(0) => return Fitted::Empty,
        Ok(255) => return Fitted::Error,
        Ok(1) => "ratchet",
        Ok(2) => "autoblade",
        Ok(3) => "deepcut",
        Ok(4) if holder == 1 => "kraft2",
        Ok(4) => "kraft3",
        Ok(5) => "rotary",
        Ok(7) => "pen",
        _ => return Fitted::Unknown(code.trim().chars().take(8).collect()),
    };
    Fitted::Tool(id.to_string())
}

/// The machines this driver knows: USB product id, name, cut width (mm).
pub const MODELS: [(u16, &str, f64); 8] = [
    (0x112F, "Cameo 3", 304.8),
    // 8 in: the reference has 203 mm, which would refuse the maker's 8 in Portrait mat by 0.2 mm.
    (PORTRAIT_3, "Portrait 3", 203.2),
    (PORTRAIT_4, "Portrait 4", 216.0),
    (0x1137, "Cameo 4", 304.8),
    (0x1138, "Cameo 4 Plus", 372.0),
    (0x1139, "Cameo 4 Pro", 600.0),
    (0x1140, "Cameo 5", 330.2),
    (0x1141, "Cameo 5 Plus", 372.0),
];

/// The usual blade's offset from its axis, mm: the machine turns the blade round corners for
/// it, so the job's paths are where the tip cuts.
pub const BLADE_OFFSET_MM: f64 = 0.9;

/// A tool the machine cuts or draws with (C10.2, protocol notes › Tools and holders).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tool {
    /// The id a job's tool settings name it by.
    pub id: &'static str,
    /// Its name, short enough for the tool table.
    pub label: &'static str,
    /// The holder it goes in: 1 (left) or 2 (right, the Cameo 4 family's specialty tools).
    pub holder: u8,
    /// An automatic blade: one that takes a depth (`TF`).
    pub autoblade: bool,
    /// A pen: it doesn't swivel, so no blade offset.
    pub pen: bool,
}

const fn tool_kind(id: &'static str, label: &'static str, holder: u8, autoblade: bool, pen: bool) -> Tool {
    Tool { id, label, holder, autoblade, pen }
}

/// The usual tool, the one an operation naming none is cut with.
pub const AUTOBLADE: Tool = tool_kind("autoblade", "AutoBlade", 1, true, false);

/// The tools this driver knows, the usual one first: holder 1's (the AutoBlade, older blades in
/// their adapters, the pen), then holder 2's.
pub const TOOLS: [Tool; 8] = [
    AUTOBLADE,
    tool_kind("ratchet", "Ratchet blade", 1, false, false),
    tool_kind("deepcut", "Deep-cut blade", 1, false, false),
    tool_kind("kraft2", "Kraft 2 mm", 1, false, false),
    tool_kind("pen", "Pen", 1, false, true),
    tool_kind("kraft3", "Kraft 3 mm", 2, false, false),
    tool_kind("rotary", "Rotary blade", 2, false, false),
    tool_kind("punch", "Punch tool", 2, false, false),
];

/// The tool `id` names (`None`: the usual one, the AutoBlade); `None` for an id this driver
/// doesn't know.
pub fn tool(id: Option<&str>) -> Option<&'static Tool> {
    match id {
        None => Some(&AUTOBLADE),
        Some(id) => TOOLS.iter().find(|t| t.id == id),
    }
}

/// Where `job` needs a tool that `holders` (holder 1 first) doesn't have: a message for each
/// operation whose holder has another tool or none. Holders the machine couldn't tell say nothing.
pub fn tool_warnings(job: &vectorcraft_cutjob::CutJob, holders: &[vectorcraft_cutter::tools::Fitted]) -> Vec<String> {
    let mut out = vec![];
    for op in &job.operations {
        let Some(want) = tool(op.tool.tool.as_deref()) else { continue };
        let what = if op.kind == vectorcraft_cutjob::OpKind::Score { "The score" } else { "The cut" };
        let h = want.holder;
        let message = match holders.get(usize::from(h).saturating_sub(1)) {
            Some(vectorcraft_cutter::tools::Fitted::Empty) => format!("{what} uses the {} in holder {h}, but holder {h} is empty", want.label),
            Some(vectorcraft_cutter::tools::Fitted::Tool(id)) if id != want.id => {
                let has = tool(Some(id)).map_or(id.as_str(), |t| t.label);
                format!("{what} uses the {} in holder {h}, but holder {h} has the {has}", want.label)
            }
            _ => continue,
        };
        if !out.contains(&message) {
            out.push(message);
        }
    }
    out
}

/// The product id of the one model here whose holder 2 doesn't take the specialty tools.
const CAMEO_3: u16 = 0x112F;
const CAMEO_4: u16 = 0x1137;

/// `@`'s answer when nothing was outside the cut area (protocol notes › More of GP-GL).
const IN_AREA: &[u8] = b"    0\x03";

/// How long the answer to `@` after a job is waited for, ms: it comes once the machine has cut
/// all it holds; the sender's ten minutes of patience.
const AREA_CHECK_MS: u32 = 600_000;

/// Fork (C4.16): the full cut area of `device`, units (down, across), where it takes one: a
/// job's own area is set inside it and this put back after, since the machine keeps an area set
/// until it is switched off ([HW] 2026-11-04). From the machine's width and the longest job, not
/// from what the machine reports (`U`), which isn't dependable (it read 295 mm across after
/// switching on, narrower than the 12 × 12 in mat it cuts), with room for the origin adjustment
/// both ways. Tried on the Cameo 4 only; other models are sent no area.
fn full_area(device: &DeviceInfo) -> Option<(i64, i64)> {
    let m = model(device).filter(|m| m.0 == CAMEO_4)?;
    Some((units(MAX_LENGTH_MM + ORIGIN_ADJUST_MM), units(m.2 + ORIGIN_ADJUST_MM)))
}
/// The Portrait 3 and 4: the Cameo 4's commands, one tool holder (protocol notes › Machines).
const PORTRAIT_3: u16 = 0x113A;
const PORTRAIT_4: u16 = 0x113F;
/// The machines with one tool holder: no tool is chosen (`J`), and holder 2's tools are refused.
const ONE_HOLDER: [u16; 2] = [PORTRAIT_3, PORTRAIT_4];
/// `FC`'s second value: a fixed 1 unit (0.05 mm), blade or pen (protocol notes › A job).
const FC_SECOND: u32 = 1;

/// A blade offset (mm, `None`: the usual blade's) as the machine's units for `FC`.
fn blade_offset_units(mm: Option<f64>) -> u32 {
    let mm = mm.filter(|m| m.is_finite()).unwrap_or(BLADE_OFFSET_MM).clamp(0.0, 2.0);
    // At most 40 after the clamp, so the conversion is exact.
    (mm * 20.0).round() as u32
}
/// Force steps.
pub const FORCE: (u32, u32) = (1, 33);
/// Speed steps, and the mm/s one step is taken for until it is measured on a machine.
pub const SPEED: (u32, u32) = (1, 30);
pub const MM_S_PER_SPEED_STEP: f64 = 10.0;

/// The machine's force step for force `f` (0–1 of its range).
pub fn force_step(f: f64) -> u32 {
    let span = f64::from(FORCE.1 - FORCE.0);
    let step = f64::from(FORCE.0) + (if f.is_finite() { f.clamp(0.0, 1.0) } else { 0.0 } * span).round();
    (step as u32).clamp(FORCE.0, FORCE.1)
}

/// Force (0–1) for the machine's force `step`: what [`force_step`] reads back as `step`.
pub fn force_from_step(step: u32) -> f64 {
    f64::from(step.clamp(FORCE.0, FORCE.1) - FORCE.0) / f64::from(FORCE.1 - FORCE.0)
}

/// The machine's speed step for `mm_s` (approximate until measured: [`MM_S_PER_SPEED_STEP`]).
pub fn speed_step(mm_s: f64) -> u32 {
    let step = (mm_s / MM_S_PER_SPEED_STEP).round();
    if step.is_finite() { step.clamp(f64::from(SPEED.0), f64::from(SPEED.1)) as u32 } else { SPEED.0 }
}

/// Speed, mm/s, for the machine's speed `step`: what [`speed_step`] reads back as `step`.
pub fn speed_from_step(step: u32) -> f64 {
    f64::from(step.clamp(SPEED.0, SPEED.1)) * MM_S_PER_SPEED_STEP
}

/// The longest a job may be, mm: every model the protocol notes list (Sizes) cuts up to 3,000 mm
/// from the roll (C17.1).
const MAX_LENGTH_MM: f64 = 3_000.0;

/// The machine's code for a mat (0: none, the art taped down or on a carrier the machine doesn't know).
fn mat_code(id: &str) -> Option<u32> {
    match id {
        "silhouette.12x12" => Some(1),
        "silhouette.12x24" => Some(2),
        // C17.5: the other mats the protocol notes give a code for.
        "silhouette.8x12" => Some(3),
        "silhouette.15x15" => Some(8),
        "silhouette.24x24" => Some(9),
        "silhouette.8.5x12" => Some(11),
        // C17.1: fed from the roll, no mat.
        vectorcraft_cutjob::ROLL => Some(0),
        _ => None,
    }
}

/// The model `device` is, if this driver knows it.
fn model(device: &DeviceInfo) -> Option<&'static (u16, &'static str, f64)> {
    (device.vendor_id == VENDOR_ID).then(|| MODELS.iter().find(|m| m.0 == device.product_id)).flatten()
}

/// `mm` as machine units.
fn units(mm: f64) -> i64 {
    (mm * UNITS_PER_MM).round() as i64
}

/// Commands packed: the chunks, the pauses before them and the checks after them.
type Packed = (Vec<Vec<u8>>, Vec<(usize, String)>, Vec<Check>);

/// The commands a job is made of, before they are packed into chunks.
#[derive(Default)]
struct Commands {
    list: Vec<Vec<u8>>,
    /// Before the command at each index the sender pauses, for the group named (C5.3).
    pauses: Vec<(usize, String)>,
    /// After the command before each index the machine must answer (C6.2).
    checks: Vec<(usize, Check)>,
    /// Positions are sent from here, mat mm: the machine's origin on the mat (the grid's corner
    /// less the origin adjustment), or the top-left registration mark once the machine has found
    /// the marks.
    origin: [f64; 2],
}

impl Commands {
    /// The sender pauses here, before group `name`.
    fn pause(&mut self, name: &str) {
        self.pauses.push((self.list.len(), name.to_string()));
    }

    /// The machine must answer `check` after the commands so far (its `after_chunk` is set when
    /// the commands are packed).
    fn check(&mut self, check: Check) {
        self.checks.push((self.list.len(), check));
    }

    fn raw(&mut self, bytes: &[u8]) {
        self.list.push(bytes.to_vec());
    }

    /// `text` and ETX.
    fn cmd(&mut self, text: &str) {
        let mut b = text.as_bytes().to_vec();
        b.push(ETX);
        self.list.push(b);
    }

    /// A move (blade up) or a cut (blade down) to mat point `p`, mm: vertical first.
    fn to(&mut self, down: bool, p: [f64; 2]) {
        let (a, b) = self.at(p);
        self.cmd(&format!("{}{a},{b}", if down { 'D' } else { 'M' }));
    }

    /// Mat point `p`, mm, as the machine's pair: down, then across, in units from the origin.
    fn at(&self, p: [f64; 2]) -> (i64, i64) {
        (units(p[1] - self.origin[1]), units(p[0] - self.origin[0]))
    }

    /// `q` as a `BZ1` from the current point `from` (protocol notes › Curves, [HW] 2026-11-04):
    /// the four points, then a trailing 0.
    fn bezier(&mut self, from: [f64; 2], a: [f64; 2], b: [f64; 2], q: [f64; 2]) {
        let pts: Vec<String> = [from, a, b, q]
            .iter()
            .map(|&p| {
                let (x, y) = self.at(p);
                format!("{x},{y}")
            })
            .collect();
        self.cmd(&format!("BZ1,{},0", pts.join(",")));
    }

    /// `pieces` cut on from `from`: a line as `D`, a cubic as `BZ1`. Where it ends.
    fn pieces(&mut self, from: [f64; 2], pieces: &[Piece]) -> [f64; 2] {
        let mut at = from;
        for piece in pieces {
            match *piece {
                Piece::Line(q) => self.to(true, q),
                Piece::Cubic(a, b, q) => self.bezier(at, a, b, q),
            }
            at = piece.end();
        }
        at
    }

    /// C4.9, C4.14: `native` as the machine's own curves, from a blade-up move to its start, once;
    /// a closed one cut on past its start by `overcut_mm`. A design's path as lines (`D`) and
    /// Bézier pieces (`BZ1`), its overcut the first stretch of it again; a circle as `W` round its
    /// centre from angle 0 (down the mat), its end angle past 360° by the overcut (in tenths of a
    /// degree; honoured, [HW] 2026-11-04), the division left to the machine.
    fn native(&mut self, native: &Native, closed: bool, overcut_mm: f64) {
        let overcut = if closed && overcut_mm.is_finite() { overcut_mm.max(0.0) } else { 0.0 };
        match native {
            Native::Bezier(pieces) => {
                let Some(first) = pieces.first() else { return };
                self.to(false, first[0]);
                for [p0, a, b, q] in pieces {
                    self.bezier(*p0, *a, *b, *q);
                }
            }
            Native::Circle { centre, radius_mm } => {
                self.to(false, [centre[0], centre[1] + radius_mm]);
                let (a, b) = self.at(*centre);
                let r = units(*radius_mm);
                let extra = if *radius_mm > 0.0 { (overcut / radius_mm).to_degrees() * 10.0 } else { 0.0 };
                let end = 3600 + extra.round().clamp(0.0, 3600.0) as i64;
                self.cmd(&format!("W{a},{b},{r},{r},0,{end}"));
            }
            Native::Path { start, pieces } => {
                self.to(false, *start);
                let end = self.pieces(*start, pieces);
                if overcut > 0.0
                    && let Some(again) = native.overcut(overcut)
                {
                    self.pieces(end, &again);
                }
            }
        }
    }

    /// C4.16: the machine's cut area set to `area` (mat mm), so nothing is cut outside it whatever
    /// is sent (the blade lifts at its edge, [HW] 2026-11-04); whether it was. Not where `area`
    /// reaches past `full` (units, down and across), which the machine would clip it to.
    fn set_area(&mut self, area: &vectorcraft_cutjob::RectMm, full: (i64, i64)) -> bool {
        let (d0, a0) = self.at([area.x0, area.y0]);
        let (d1, a1) = self.at([area.x1, area.y1]);
        let (d0, a0) = (d0.max(0), a0.max(0));
        let fits = d1 <= full.0 && a1 <= full.1 && d1 > d0 && a1 > a0;
        if fits {
            self.cmd(&format!("\\{d0},{a0}"));
            self.cmd(&format!("Z{d1},{a1}"));
        }
        fits
    }

    /// C4.16: after the last cut, whether anything lay outside the area (`@`, off-scale, answered
    /// once the machine has cut all it holds: a different answer is a warning), then the `full`
    /// area put back, before the head goes home (the origin may lie outside the job's area).
    fn end_area(&mut self, (down, across): (i64, i64)) {
        self.cmd("@");
        self.check(Check {
            after_chunk: 0,
            expect: IN_AREA.to_vec(),
            timeout_ms: AREA_CHECK_MS,
            failure: "the cutter says part of the job lay outside the mat's cut area: that part wasn't cut".into(),
            warning: true,
        });
        self.cmd("\\0,0");
        self.cmd(&format!("Z{down},{across}"));
    }

    /// `tool`'s settings, on a machine with `holders` holders, what can't be sent as it is said
    /// once in `warnings`.
    fn tool_settings(&mut self, settings: &ToolSettings, holders: u8, warnings: &mut Vec<String>) {
        let (force, speed) = steps(settings);
        // C10.2: the holder is the tool's; one this driver doesn't know is cut as the usual
        // blade, said once.
        let kind = match tool(settings.tool.as_deref()) {
            Some(t) => t,
            None => {
                let id = settings.tool.as_deref().unwrap_or_default();
                let note = format!("the tool {id:?} isn't one this version knows: it is cut as the AutoBlade in holder 1");
                if !warnings.contains(&note) {
                    warnings.push(note);
                }
                &AUTOBLADE
            }
        };
        // C10.1: on a two-holder machine each tool setting names its holder (protocol notes ›
        // A job); the AutoBlade's depth is holder 1's only.
        let h = kind.holder;
        if holders > 1 {
            self.cmd(&format!("J{h}"));
        }
        self.cmd(&format!("FX{force},{h}"));
        self.cmd(&format!("!{speed},{h}"));
        let offset = if kind.pen { 0 } else { blade_offset_units(settings.blade_offset_mm) };
        self.cmd(&format!("FC{offset},{FC_SECOND},{h}"));
        if let Some(depth) = settings.depth {
            if kind.autoblade && h == 1 {
                self.cmd(&format!("TF{depth},{h}"));
            } else {
                let note = format!("blade depth is the AutoBlade's: not sent for the {}", kind.label);
                if !warnings.contains(&note) {
                    warnings.push(note);
                }
            }
        }
        if let Some(accel) = settings.accel {
            self.cmd(&format!("TJ{accel}"));
        }
    }

    /// Path `p` cut as `tool` says, each pass: as `native` when it has one (C4.9, C4.14), a closed
    /// one's overcut too.
    fn path(&mut self, p: &vectorcraft_cutjob::Toolpath, native: Option<&Native>, tool: &ToolSettings) {
        if let Some(n) = native {
            for _ in 0..tool.passes.max(1) {
                self.native(n, p.closed, tool.overcut_mm);
            }
            return;
        }
        let Some(&first) = p.points.first() else { return };
        for _ in 0..tool.passes.max(1) {
            self.to(false, first);
            for &q in p.points.iter().skip(1) {
                self.to(true, q);
            }
            if p.closed {
                self.to(true, first);
                for q in overcut(&p.points, tool.overcut_mm) {
                    self.to(true, q);
                }
            }
        }
    }

    /// C4.15: dashed line `d` cut whole under the machine's line type `code`, from a blade-up move
    /// to its start (as its curve when it has one), then solid lines again: the machine cuts the
    /// dashes, the pitch given in units.
    fn dashed(&mut self, d: &vectorcraft_cutjob::MachineDash, code: u8) {
        self.cmd(&format!("L{code}"));
        self.cmd(&format!("B{}", units(d.pitch_mm)));
        match (&d.curve, d.points.split_first()) {
            (Some(n), _) => self.native(n, d.closed, 0.0),
            (None, Some((&first, rest))) => {
                self.to(false, first);
                for &q in rest {
                    self.to(true, q);
                }
                if d.closed {
                    self.to(true, first);
                }
            }
            (None, None) => {}
        }
        self.cmd("L0");
    }

    /// Packed into chunks of at most [`CHUNK_BYTES`], split only between commands, at each
    /// pause, which becomes "before chunk n", and at each check, "after chunk n".
    fn chunks(self) -> Packed {
        let mut out: Vec<Vec<u8>> = vec![];
        let mut pauses = vec![];
        let mut checks = vec![];
        let mut cur: Vec<u8> = vec![];
        let mut next_pause = self.pauses.into_iter().peekable();
        let mut next_check = self.checks.into_iter().peekable();
        for (i, c) in self.list.into_iter().enumerate() {
            while let Some((_, mut check)) = next_check.next_if(|(at, _)| *at == i) {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                check.after_chunk = out.len().saturating_sub(1);
                checks.push(check);
            }
            while let Some((_, name)) = next_pause.next_if(|(at, _)| *at == i) {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                pauses.push((out.len(), name));
            }
            if !cur.is_empty() && cur.len() + c.len() > CHUNK_BYTES {
                out.push(std::mem::take(&mut cur));
            }
            cur.extend(c);
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        (out, pauses, checks)
    }
}

/// The machine's force and speed steps for `tool`.
fn steps(tool: &ToolSettings) -> (u32, u32) {
    (force_step(tool.force), speed_step(tool.speed_mm_s))
}

/// The points along closed `points` from its start for `mm` past it (the overcut).
fn overcut(points: &[[f64; 2]], mm: f64) -> Vec<[f64; 2]> {
    let mut out = vec![];
    let ring: Vec<[f64; 2]> = points.iter().chain(points.first()).copied().collect();
    let mut left = mm;
    for w in ring.windows(2) {
        if left <= 0.0 {
            break;
        }
        let (a, b) = (w[0], w[1]);
        let seg = (b[0] - a[0]).hypot(b[1] - a[1]);
        if seg <= 0.0 {
            continue;
        }
        if left < seg {
            let t = left / seg;
            out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
            break;
        }
        out.push(b);
        left -= seg;
    }
    out
}

/// The most Bézier pieces one native path may have (C4.9).
const MAX_NATIVE_PIECES: usize = 10_000;

/// `native` fits `job`: no more than one per path, every point finite and on the job's cut area
/// (the points it stands for already are), a circle's radius above zero.
fn check_native(job: &CutJob, native: &[Option<Native>]) -> Result<(), String> {
    if native.len() > job.paths.len() {
        return Err(format!("{} native curves for {} paths", native.len(), job.paths.len()));
    }
    for (i, n) in native.iter().enumerate() {
        if !n.as_ref().is_none_or(|n| native_fits(n, job.mat.cut_area_mm)) {
            return Err(format!("path {i}'s curve is empty, too long or off the cut area"));
        }
    }
    Ok(())
}

/// Whether mat point `q` is finite and on `area`.
fn on_area(q: &[f64; 2], area: vectorcraft_cutjob::RectMm) -> bool {
    q.iter().all(|v| v.is_finite()) && q[0] >= area.x0 - 1e-6 && q[0] <= area.x1 + 1e-6 && q[1] >= area.y0 - 1e-6 && q[1] <= area.y1 + 1e-6
}

/// `n` isn't empty or too long, and lies on `area`.
fn native_fits(n: &Native, area: vectorcraft_cutjob::RectMm) -> bool {
    let on = |q: &[f64; 2]| on_area(q, area);
    match n {
        Native::Bezier(pieces) => !pieces.is_empty() && pieces.len() <= MAX_NATIVE_PIECES && pieces.iter().flatten().all(on),
        Native::Path { pieces, .. } => !pieces.is_empty() && pieces.len() <= MAX_NATIVE_PIECES && n.points().iter().all(on),
        Native::Circle { centre, radius_mm } => {
            radius_mm.is_finite()
                && *radius_mm > 0.0
                && on(&[centre[0] - radius_mm, centre[1] - radius_mm])
                && on(&[centre[0] + radius_mm, centre[1] + radius_mm])
        }
    }
}

/// C4.15: the machine's line type that cuts `share` of each pitch (protocol notes › More of
/// GP-GL, [HW] 2026-11-04).
fn line_type(share: f64) -> Option<u8> {
    [(0.5, 3), (25.0 / 32.0, 4), (0.125, 2)].into_iter().find(|(s, _)| (share - s).abs() < 1e-6).map(|(_, t)| t)
}

/// C4.15: the pitches the machine is given, mm.
const DASH_PITCH_MM: (f64, f64) = (0.5, 100.0);

/// What a path is to a dashed line the machine cuts by itself (C4.15).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Dashed {
    /// Not one.
    No,
    /// The first dash: the line is sent here, with this line type.
    Start(usize, u8),
    /// A later dash: sent with the first.
    Later,
}

/// C4.15: each of `job`'s paths as part of a dashed line or not; an error where a dashed line
/// doesn't fit the job (out of its paths, over another or a group's start, its dashes cut with
/// different settings, a share the machine has no line type for, its line off the cut area).
fn dashed(job: &CutJob) -> Result<Vec<Dashed>, String> {
    let mut role = vec![Dashed::No; if job.dashes.is_empty() { 0 } else { job.paths.len() }];
    let area = job.mat.cut_area_mm;
    for (i, d) in job.dashes.iter().enumerate() {
        let end = d.start.checked_add(d.count).filter(|&e| d.count > 0 && e <= job.paths.len()).unwrap_or(d.start);
        let paths = job.paths.get(d.start..end).unwrap_or_default();
        let op = paths.first().map(|p| p.op);
        let fits = !paths.is_empty()
            && paths.iter().all(|p| Some(p.op) == op)
            && !job.groups.iter().any(|g| g.start > d.start && g.start < end)
            && role.get(d.start..end).is_some_and(|r| r.iter().all(|r| *r == Dashed::No))
            && !d.points.is_empty()
            && d.points.len() <= vectorcraft_cutjob::MAX_POINTS
            && d.points.iter().all(|q| on_area(q, area))
            && d.curve.as_ref().is_none_or(|n| native_fits(n, area))
            && d.pitch_mm.is_finite()
            && (DASH_PITCH_MM.0..=DASH_PITCH_MM.1).contains(&d.pitch_mm);
        let code = line_type(d.share).filter(|_| fits).ok_or_else(|| format!("dashed line {i} doesn't fit the job"))?;
        for (k, r) in role.get_mut(d.start..end).unwrap_or_default().iter_mut().enumerate() {
            *r = if k == 0 { Dashed::Start(i, code) } else { Dashed::Later };
        }
    }
    Ok(role)
}

/// The Silhouette driver.
#[derive(Debug, Default)]
pub struct Silhouette;

impl Silhouette {
    /// `job` as commands for a machine of `width_mm` cut width, every position moved `adjust_mm`
    /// (across, down) on the mat: the user's origin adjustment (C4.6).
    pub fn encode_for(&self, job: &CutJob, width_mm: f64, adjust_mm: [f64; 2]) -> Result<Encoded, String> {
        self.encode_holders(job, width_mm, adjust_mm, 2, &[], None)
    }

    /// As [`Silhouette::encode_for`], `native[i]`, where there is one, sent in place of path
    /// `i`'s points (C4.9).
    pub fn encode_native_for(&self, job: &CutJob, native: &[Option<Native>], width_mm: f64, adjust_mm: [f64; 2]) -> Result<Encoded, String> {
        self.encode_holders(job, width_mm, adjust_mm, 2, native, None)
    }

    /// As [`Silhouette::encode_for`], for a machine with `holders` tool holders: with one, no
    /// tool is chosen (the reference sends `J` to two-holder machines only); with a `full` cut
    /// area (units, down and across), the job's own set inside it and `full` put back after.
    #[allow(clippy::too_many_arguments)]
    fn encode_holders(
        &self,
        job: &CutJob,
        width_mm: f64,
        adjust_mm: [f64; 2],
        holders: u8,
        native: &[Option<Native>],
        full: Option<(i64, i64)>,
    ) -> Result<Encoded, String> {
        job.validate().map_err(|e| e.to_string())?;
        // The curves given, else the job's own (C4.14).
        let native = if native.is_empty() { job.curves.as_slice() } else { native };
        check_native(job, native)?;
        let dashes = dashed(job)?;
        let area = job.mat.cut_area_mm;
        if area.x1 > width_mm + 1e-6 {
            return Err(format!("the job is {:.1} mm wide; this cutter cuts {width_mm:.1} mm", area.x1));
        }
        if area.y1 > MAX_LENGTH_MM + 1e-6 {
            return Err(format!("the job is {:.1} mm long; this cutter cuts at most {MAX_LENGTH_MM:.0} mm", area.y1));
        }
        if !adjust_mm.iter().all(|a| a.is_finite() && a.abs() <= ORIGIN_ADJUST_MM) {
            return Err(format!("the origin adjustment is at most {ORIGIN_ADJUST_MM} mm each way"));
        }
        // Moved left or up past the machine's origin, a position can't be sent.
        if job.registration.is_none() && job.paths.iter().flat_map(|p| &p.points).any(|q| q[0] + adjust_mm[0] < 0.0 || q[1] + adjust_mm[1] < 0.0) {
            return Err("the origin adjustment moves the cut past the mat's top or left edge: move the art in, or adjust less".into());
        }
        let mut warnings = vec![];
        // Positions are sent from the machine's origin, which the adjustment puts at −adjust.
        let mut c = Commands { origin: [-adjust_mm[0], -adjust_mm[1]], ..Commands::default() };
        c.raw(&[ESC, EOT]);
        match mat_code(&job.mat.id) {
            Some(code) => c.cmd(&format!("TG{code}")),
            None => {
                c.cmd("TG0");
                warnings.push(format!("the {} mat isn't one the cutter knows: it is told there is no mat", job.mat.id));
            }
        }
        // Portrait is set by `TB50,0` below. `FN0` isn't sent: it sets the orientation too, but takes
        // where the head is as the new origin when the head is elsewhere, so a job after a cancelled
        // one, or after the head was moved, would be cut shifted ([HW] 2026-11-04, C4.17).
        c.cmd("TB50,0");
        if job.track_enhancing {
            // FY0 turns it on; off, the Cameo 3 and later are sent nothing (protocol notes; to
            // confirm on the machine).
            c.cmd("FY0");
        }
        // C4.16: the machine's cut area set to the mat's (not with Print & Cut).
        let windowed = match full {
            Some(full) if job.registration.is_none() => c.set_area(&area, full),
            _ => false,
        };
        if let Some(r) = job.registration {
            // Print & Cut (protocol notes): the portrait marks, then the search, which the machine
            // answers once it has looked; positions are from the top-left mark after it.
            // The marks' arm length and line width (C12.1), in steps of 1/20 mm; the defaults are
            // the 400 and 10 the protocol notes give.
            let steps = |mm: f64, (lo, hi): (f64, f64)| units(if mm.is_finite() { mm.clamp(lo, hi) } else { lo });
            let (length, line) = (steps(r.length_mm, vectorcraft_cutjob::marks::LENGTH_MM), steps(r.line_mm, vectorcraft_cutjob::marks::LINE_MM));
            for cmd in ["TB99".to_string(), "TB52,2".into(), format!("TB51,{length}"), format!("TB53,{line}"), "TB55,1".into()] {
                c.cmd(&cmd);
            }
            // Where to look is from the machine's origin; the positions after, from the mark.
            let [x, y] = [r.origin_mm[0] - c.origin[0], r.origin_mm[1] - c.origin[1]];
            let (top, left) = ((y - SEARCH_LEAD_MM).max(0.0), (x - SEARCH_LEAD_MM).max(0.0));
            c.cmd(&format!("TB123,{},{},{},{}", units(r.size_mm[1]), units(r.size_mm[0]), units(top), units(left)));
            c.check(Check {
                after_chunk: 0,
                expect: MARKS_FOUND.to_vec(),
                timeout_ms: MARK_SEARCH_MS,
                failure: "the cutter didn't find the registration marks: check the sheet is the right way round, the marks are printed dark and the sheet is flat, and that no other cutting program is open (it can take the cutter's answer)".into(),
                warning: false,
            });
            c.origin = r.origin_mm;
            warnings.push("Print & Cut is to confirm on the machine: cut a test sheet first".into());
        }
        // Group by group (one without grouping), a pause before those after the first that ask
        // for one.
        let starts: Vec<(usize, &str, bool)> =
            if job.groups.is_empty() { vec![(0, "", false)] } else { job.groups.iter().map(|g| (g.start, g.name.as_str(), g.pause)).collect() };
        for (gi, &(start, name, pause)) in starts.iter().enumerate() {
            let end = starts.get(gi + 1).map_or(job.paths.len(), |n| n.0);
            let in_group = job.paths.get(start..end).unwrap_or_default();
            // C14.3: only before the groups that pause.
            if gi > 0 && pause {
                c.pause(name);
            }
            // The paths in the job's order, each operation's settings sent again where it
            // changes and at each group's start (the tool may have been changed at a pause): the
            // order the job, its preview and its time estimate have (C4.10 found the encoder
            // sending each operation's paths together, a small detail's after the rest).
            let mut current = None;
            for (k, p) in in_group.iter().enumerate() {
                let Some(op) = job.operations.get(p.op) else { continue };
                if current != Some(p.op) {
                    c.tool_settings(&op.tool, holders, &mut warnings);
                    current = Some(p.op);
                }
                // C4.15: a dashed line cut once is sent whole, its dashes cut by the machine;
                // cut more than once, as its dashes (whether the machine's dashes start again
                // at each pass isn't known).
                match dashes.get(start + k) {
                    Some(&Dashed::Start(d, code)) if op.tool.passes <= 1 => {
                        if let Some(d) = job.dashes.get(d) {
                            c.dashed(d, code);
                        }
                        continue;
                    }
                    Some(Dashed::Later) if op.tool.passes <= 1 => continue,
                    _ => {}
                }
                c.path(p, native.get(start + k).and_then(Option::as_ref), &op.tool);
            }
        }
        if !job.operations.is_empty() {
            warnings.push(format!("speeds are approximate until measured on the machine: one step is taken as {MM_S_PER_SPEED_STEP} mm/s"));
        }
        if let (true, Some(full)) = (windowed, full) {
            c.end_area(full);
        }
        // Home, the mat left loaded; then the end of the job. With Print & Cut the origin is the
        // top-left mark, so a move to it parks the head on the sheet (the machine's eject then
        // only takes it home, a second press unloading: the owner's Cameo 4, 2026-11-05): `H`
        // takes it to the machine's own home instead, the origin left as it is ([HW] 2026-11-04,
        // C12.6).
        if job.registration.is_some() {
            c.cmd("H");
        } else {
            c.to(false, c.origin);
        }
        c.cmd("SO0");
        let (chunks, pauses, checks) = c.chunks();
        // C4.11: read back and checked against the protocol notes; a fault refuses the send.
        check::check(&chunks.concat(), width_mm)?;
        Ok(Encoded { chunks, warnings, pauses, checks })
    }
}

impl Driver for Silhouette {
    fn name(&self) -> &'static str {
        "Silhouette"
    }

    fn drives(&self, device: &DeviceInfo) -> bool {
        model(device).is_some()
    }

    fn model(&self, device: &DeviceInfo) -> String {
        model(device).map_or_else(|| format!("Silhouette {:04x}", device.product_id), |m| m.1.to_string())
    }

    fn encode_adjusted(&self, job: &CutJob, device: &DeviceInfo, adjust_mm: [f64; 2]) -> Result<Encoded, String> {
        let width = model(device).map_or(304.8, |m| m.2);
        // Holder 2's specialty tools are the Cameo 4 family's (protocol notes › Tools and holders).
        if device.product_id == CAMEO_3
            && let Some(t) = job.operations.iter().filter_map(|o| tool(o.tool.tool.as_deref())).find(|t| t.holder == 2)
        {
            return Err(format!("the {} fits the Cameo 4 and later only: choose a holder 1 tool for the Cameo 3", t.label));
        }
        let holders = if ONE_HOLDER.contains(&device.product_id) { 1 } else { 2 };
        if holders == 1
            && let Some(t) = job.operations.iter().filter_map(|o| tool(o.tool.tool.as_deref())).find(|t| t.holder == 2)
        {
            return Err(format!("the {} goes in holder 2, and the {} has one holder: choose a holder 1 tool", t.label, self.model(device)));
        }
        self.encode_holders(job, width, adjust_mm, holders, &[], full_area(device))
    }

    fn encode_native(&self, job: &CutJob, native: &[Option<Native>], device: &DeviceInfo, adjust_mm: [f64; 2]) -> Result<Encoded, String> {
        // The same machine checks as a job of points, then the curves sent as curves.
        self.encode_adjusted(job, device, adjust_mm)?;
        let width = model(device).map_or(304.8, |m| m.2);
        let holders = if ONE_HOLDER.contains(&device.product_id) { 1 } else { 2 };
        self.encode_holders(job, width, adjust_mm, holders, native, full_area(device))
    }

    fn status_query(&self) -> &[u8] {
        &[ESC, ENQ]
    }

    fn tools_query(&self) -> Option<&[u8]> {
        Some(&[ESC, NAK])
    }

    fn tools_answer_done(&self, answer: &[u8]) -> bool {
        tools_segment(answer).is_some()
    }

    /// A code per holder, comma-separated, up to ETX (protocol notes › Status; to confirm).
    fn parse_tools(&self, answer: &[u8]) -> Vec<vectorcraft_cutter::tools::Fitted> {
        let Some(segment) = tools_segment(answer) else { return vec![] };
        let text = String::from_utf8_lossy(segment).to_string();
        if text.trim().is_empty() {
            return vec![];
        }
        text.split(',').take(MAX_HOLDERS).enumerate().map(|(i, code)| fitted(code, i + 1)).collect()
    }

    /// The last status answer in `reply`, a single `0`, `1` or `2`. A late answer to another
    /// question read with it is passed over: the tools answer of an AutoBlade in holder 1 is
    /// `2,0`, which must not read as "no mat" (C4.6, seen on the Cameo 4).
    fn parse_status(&self, reply: &[u8]) -> DeviceStatus {
        let status = reply.split(|b| *b == ETX).rev().find_map(|seg| match seg.trim_ascii() {
            b"0" => Some(DeviceStatus::Ready),
            b"1" => Some(DeviceStatus::Moving),
            b"2" => Some(DeviceStatus::Unloaded),
            _ => None,
        });
        status.unwrap_or(DeviceStatus::Unknown)
    }
}

/// A Cameo 4 that isn't there (C4.8), for trying the app's sending without a machine: it answers
/// ready, or moving for a while after each part of the job (two seconds and a millisecond a byte,
/// slower than nothing and quicker than a real cut), always with a mat loaded.
#[cfg(not(target_arch = "wasm32"))]
pub fn simulated_cameo4() -> vectorcraft_cutter::simulated::SimulatedMachine {
    use std::time::Duration;
    use vectorcraft_cutter::simulated::{Behaviour, SIMULATED_ID_PREFIX, Sent, SimulatedMachine};
    SimulatedMachine {
        info: DeviceInfo { id: format!("{SIMULATED_ID_PREFIX}cameo4"), vendor_id: VENDOR_ID, product_id: 0x1137, name: "Simulated cutter".into() },
        behaviour: Behaviour {
            query: vec![ESC, ENQ],
            ready: vec![b'0', ETX],
            moving: vec![b'1', ETX],
            busy_per_write: Duration::from_secs(2),
            busy_per_byte: Duration::from_millis(1),
            // It always finds the registration marks, and nothing is outside the cut area.
            answers: vec![(b"TB123,".to_vec(), MARKS_FOUND.to_vec()), (b"@\x03".to_vec(), IN_AREA.to_vec())],
            // The AutoBlade in holder 1, holder 2 empty.
            replies: vec![(vec![ESC, NAK], b"2,0\x03".to_vec())],
        },
        sent: Sent::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn force_and_speed_steps() {
        let tool = |force, speed_mm_s| ToolSettings { force, speed_mm_s, passes: 1, overcut_mm: 0.0, ..ToolSettings::default() };
        assert_eq!(steps(&tool(0.0, 1.0)), (1, 1));
        assert_eq!(steps(&tool(1.0, 2000.0)), (33, 30));
        assert_eq!(steps(&tool(0.5, 100.0)), (17, 10));
        assert_eq!(steps(&tool(f64::NAN, f64::NAN)), (1, 1));
    }

    #[test]
    fn status_answers() {
        let s = Silhouette;
        assert_eq!(s.parse_status(b"0\x03"), DeviceStatus::Ready);
        assert_eq!(s.parse_status(b"1\x03"), DeviceStatus::Moving);
        assert_eq!(s.parse_status(b"2\x03"), DeviceStatus::Unloaded);
        assert_eq!(s.parse_status(b""), DeviceStatus::Unknown);
        assert_eq!(s.parse_status(b"x"), DeviceStatus::Unknown);
        assert_eq!(s.status_query(), &[0x1B, 0x05]);
    }

    /// A tools answer that came late (the machine was busy when it was asked) is read with the
    /// next status answer: it isn't "no mat", and the status after it counts (C4.6).
    #[test]
    fn late_tools_answer_is_not_a_status() {
        let s = Silhouette;
        assert_eq!(s.parse_status(b"2,0\x03"), DeviceStatus::Unknown);
        assert_eq!(s.parse_status(b"2,0\x030\x03"), DeviceStatus::Ready);
        assert_eq!(s.parse_status(b"2,0\x031\x03"), DeviceStatus::Moving);
        assert_eq!(s.parse_status(b"0\x032\x03"), DeviceStatus::Unloaded);
    }

    /// A late status answer read before the tools answer isn't taken for it.
    #[test]
    fn late_status_answer_is_not_the_tools() {
        use vectorcraft_cutter::tools::Fitted;
        let s = Silhouette;
        assert!(!s.tools_answer_done(b"0\x03"));
        assert!(s.tools_answer_done(b"0\x032,0\x03"));
        assert_eq!(s.parse_tools(b"0\x032,0\x03"), [Fitted::Tool("autoblade".into()), Fitted::Empty]);
        assert_eq!(s.parse_tools(b"0\x03"), []);
        assert_eq!(s.parse_tools(b"2,0\x03"), [Fitted::Tool("autoblade".into()), Fitted::Empty]);
    }

    #[test]
    fn known_machines() {
        let dev = |vendor_id, product_id| DeviceInfo { id: "x".into(), vendor_id, product_id, name: String::new() };
        let s = Silhouette;
        assert!(s.drives(&dev(0x0B4D, 0x1137)));
        assert_eq!(s.model(&dev(0x0B4D, 0x1137)), "Cameo 4");
        assert!(!s.drives(&dev(0x0B4D, 0x9999)));
        assert!(!s.drives(&dev(0x1234, 0x1137)));
    }

    #[test]
    fn the_overcut_runs_round_the_start() {
        let sq = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert_eq!(overcut(&sq, 2.5), [[2.5, 0.0]]);
        assert_eq!(overcut(&sq, 12.0), [[10.0, 0.0], [10.0, 2.0]]);
        assert!(overcut(&sq, 0.0).is_empty());
    }
}
