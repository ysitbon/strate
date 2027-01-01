//! Everything needed to bring back one view, as a text file that a person can read and send.
//!
//! The file holds the state of the world and of the view, then the walk that led there. It names
//! floors and passages by their stable identities, so it works for any layout.

use std::collections::VecDeque;
use std::fmt::Write;
use std::str::FromStr;
use std::time::Duration;

use bevy::prelude::*;
use district_demo::{District, Layout, Stage};
use strate_core::id::{PassageId, SurfaceId, stable_hash};
use strate_core::surface::{Access, Footing};

use crate::azimuth::Azimuth;
use crate::camera::{Orbit, ViewMode};
use crate::clearance::Clearance;
use crate::display::DisplayMode;
use crate::dissolve::Paint;
use crate::occlusion::Masking;
use crate::partitions::Policy;
use crate::trail::Moment;
use crate::tuning::{Dials, PARTITION_HEIGHT, TURNING, ZOOMING};
use crate::verdict::Verdicts;
use crate::zoom::Zoom;

/// First line of the file. The number changes when an older file can no longer be read.
const TITLE: &str = "strate defect report 1";

/// The world and the settings that a view depends on.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub layout: Layout,
    pub stage: Option<Stage>,
    /// Closed passages, sorted.
    pub closed: Vec<PassageId>,
    pub mode: ViewMode,
    /// Side of the player camera, whichever camera is in use.
    pub azimuth: Azimuth,
    /// How close it is. Its framing is among the dials.
    pub zoom: Zoom,
    pub orbit: Orbit,
    pub masking: Masking,
    pub display: DisplayMode,
    pub paint: Paint,
    pub cutaway: bool,
    pub dials: Dials,
    /// Size of the picture in pixels.
    pub size: UVec2,
}

/// What a replay has to find again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Expected {
    /// Digest of the floors and parts.
    pub world: u64,
    /// Digest of what gives way.
    pub masses: u64,
    pub eye: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// Version of the program, graphics card, driver, and presentation. For the reader only.
    pub machine: Vec<(String, String)>,
    pub setting: Setting,
    pub expected: Expected,
    pub start: Moment,
    pub steps: VecDeque<Moment>,
    /// The view itself. It equals the last step, unless the figure rested for long.
    pub end: Moment,
}

/// Passages that are closed, in a stable order.
pub fn closed_passages(district: &District) -> Vec<PassageId> {
    let map = &district.map;
    let closed = |id: &PassageId| map.passage_access(*id) == Some(Access::Closed);
    let mut closed: Vec<PassageId> = map.passages().iter().map(|p| p.id).filter(closed).collect();
    closed.sort_unstable();
    closed
}

/// Digest of everything that can be seen or walked on.
pub fn world_digest(district: &District) -> u64 {
    let mut text = String::new();
    for part in district.structure.parts() {
        let (id, group, look) = (part.id.value(), part.group.value(), (part.role, part.era));
        let _ = write!(text, "{id:x} {group:x} {look:?} {:?};", part.shape);
    }
    for surface in district.map.surfaces() {
        let _ = write!(text, "{:x} {:?};", surface.id.value(), surface.plane());
        surface.boundary.points().iter().for_each(|p| {
            let _ = write!(text, "{p}");
        });
    }
    stable_hash(&text)
}

pub fn masses_digest(verdicts: &Verdicts) -> u64 {
    stable_hash(&format!("{verdicts:?}"))
}

/// Shortest text that reads back as exactly the same numbers.
fn numbers(values: &[f32]) -> String {
    values.iter().map(f32::to_string).collect::<Vec<_>>().join(" ")
}

/// The angle of the camera, then the one from which it was decided what gives way.
fn sides(azimuth: Azimuth) -> String {
    numbers(&[azimuth.degrees(), azimuth.judged()])
}

/// The offset of the camera, then the one from which it was decided what gives way.
fn closeness(zoom: Zoom) -> String {
    numbers(&[zoom.offset(), zoom.judged()])
}

fn moment_line(m: &Moment) -> String {
    format!(
        "{} {} {} {:016x} {} {} {} {} {} {}",
        m.delta.as_nanos(),
        numbers(&m.direction.to_array()),
        u8::from(m.slow),
        m.footing.surface.value(),
        numbers(&m.footing.position.to_array()),
        numbers(&m.heading.to_array()),
        numbers(&m.tracked.to_array()),
        sides(m.azimuth),
        closeness(m.zoom),
        numbers(&m.clearance.state()),
    )
}

const STAGES: [&str; 4] = ["Origins", "Merger", "Demolition", "Rebuilding"];
const MASKINGS: [(&str, Masking); 7] = [
    ("off", Masking::Off),
    ("legacy", Masking::Legacy),
    ("dissolve", Masking::Dissolve),
    ("hybrid", Masking::Hybrid),
    ("removal", Masking::Removal),
    ("sphere", Masking::Sphere),
    ("projection", Masking::Projection),
];

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = &self.setting;
        writeln!(f, "{TITLE}\n\n# Machine. Ignored by a replay.")?;
        for (name, value) in &self.machine {
            writeln!(f, "note {name} = {}", value.replace('\n', " "))?;
        }
        writeln!(f, "\n# View")?;
        writeln!(f, "size = {} {}", s.size.x, s.size.y)?;
        writeln!(f, "layout = {}", s.layout.name())?;
        writeln!(f, "stage = {}", s.stage.map_or("none", |stage| STAGES[stage as usize]))?;
        let closed: Vec<String> =
            s.closed.iter().map(|id| format!("{:016x}", id.value())).collect();
        writeln!(f, "closed = {}", closed.join(" "))?;
        let inspecting = s.mode == ViewMode::Inspect;
        writeln!(f, "camera = {}", if inspecting { "inspection" } else { "player" })?;
        writeln!(f, "azimuth = {}", sides(s.azimuth))?;
        writeln!(f, "zoom = {}", closeness(s.zoom))?;
        let o = s.orbit;
        let orbit = [o.focus.x, o.focus.y, o.focus.z, o.yaw, o.pitch, o.distance];
        writeln!(f, "orbit = {}", numbers(&orbit))?;
        let masking = MASKINGS.iter().find(|(_, m)| *m == s.masking).map_or("?", |(name, _)| name);
        writeln!(f, "occlusion = {masking}")?;
        writeln!(f, "interior walls = {}", s.dials.walls().policy.name())?;
        writeln!(f, "colors = {:?}", s.display)?;
        writeln!(f, "showing = {:?}", s.paint)?;
        writeln!(f, "cutaway = {}", s.cutaway)?;
        for (label, value) in s.dials.labelled() {
            writeln!(f, "dial {label} = {value}")?;
        }
        writeln!(f, "\n# What a replay has to find again")?;
        writeln!(f, "world = {:016x}", self.expected.world)?;
        writeln!(f, "masses = {:016x}", self.expected.masses)?;
        writeln!(f, "eye = {}", numbers(&self.expected.eye.to_array()))?;
        writeln!(
            f,
            "\n# Walk: nanoseconds, direction x z, slow, floor, feet x y z, heading x z, \
             framed point x y z, azimuth of the camera and of the decisions, zoom of both, \
             lowest pitch, its speed, its goal, how long less would do, pitch asked for"
        )?;
        writeln!(f, "start = {}", moment_line(&self.start))?;
        for step in &self.steps {
            writeln!(f, "step = {}", moment_line(step))?;
        }
        writeln!(f, "end = {}", moment_line(&self.end))
    }
}

/// Reads values separated by spaces, one after the other.
struct Words<'a>(std::str::SplitWhitespace<'a>);

impl Words<'_> {
    fn next<T: FromStr>(&mut self) -> Result<T, String> {
        let word = self.0.next().ok_or("a value is missing")?;
        word.parse().map_err(|_| format!("`{word}` is not a valid value"))
    }

    fn number(&mut self) -> Result<f32, String> {
        let value: f32 = self.next()?;
        if value.is_finite() { Ok(value) } else { Err(format!("{value} is not a position")) }
    }

    fn id(&mut self) -> Result<u64, String> {
        let word = self.0.next().ok_or("an identity is missing")?;
        u64::from_str_radix(word, 16).map_err(|_| format!("`{word}` is not an identity"))
    }

    fn vec2(&mut self) -> Result<Vec2, String> {
        Ok(Vec2::new(self.number()?, self.number()?))
    }

    fn vec3(&mut self) -> Result<Vec3, String> {
        Ok(Vec3::new(self.number()?, self.number()?, self.number()?))
    }

    fn azimuth(&mut self) -> Result<Azimuth, String> {
        let [applied, judged] = [self.number()?, self.number()?];
        let azimuth = Azimuth::resuming(applied, judged);
        // Other angles would stand for the same view, but no version ever wrote them.
        let known = azimuth.degrees() == applied && azimuth.judged() == judged;
        if known { Ok(azimuth) } else { Err(format!("{applied} {judged} is not an azimuth")) }
    }

    fn zoom(&mut self) -> Result<Zoom, String> {
        let [applied, judged] = [self.number()?, self.number()?];
        Zoom::resuming(applied, judged).ok_or(format!("{applied} {judged} is not a zoom"))
    }

    fn clearance(&mut self) -> Result<Clearance, String> {
        let mut state = [0.0; 5];
        for value in &mut state {
            *value = self.number()?;
        }
        Ok(Clearance::resuming(state))
    }

    fn end(&mut self) -> Result<(), String> {
        self.0.next().map_or(Ok(()), |word| Err(format!("`{word}` was not expected")))
    }
}

fn words(text: &str) -> Words<'_> {
    Words(text.split_whitespace())
}

/// Reads every value of a line and nothing more.
fn whole<T>(text: &str, read: impl FnOnce(&mut Words) -> Result<T, String>) -> Result<T, String> {
    let mut words = words(text);
    let value = read(&mut words)?;
    words.end().map(|()| value)
}

/// What the player camera could do in the version that wrote a file.
#[derive(Clone, Copy)]
struct Moves {
    turns: bool,
    zooms: bool,
}

/// An identity from a file. Whether something has it is checked against the world.
///
/// `moves` tells what the player camera could do when the file was written.
fn moment_of(w: &mut Words, district: &District, moves: Moves) -> Result<Moment, String> {
    let delta = Duration::from_nanos(w.next()?);
    let direction = w.vec2()?;
    let slow = w.next::<u8>()? != 0;
    let floor = w.id()?;
    let surface = district.map.surfaces().iter().find(|s| s.id.value() == floor);
    let surface: SurfaceId = surface.ok_or(format!("no floor {floor:016x} in this layout"))?.id;
    let footing = Footing { surface, position: w.vec3()? };
    let (heading, tracked) = (w.vec2()?, w.vec3()?);
    let azimuth = if moves.turns { w.azimuth()? } else { Azimuth::default() };
    let (zoom, clearance) =
        if moves.zooms { (w.zoom()?, w.clearance()?) } else { Default::default() };
    Ok(Moment { delta, direction, slow, footing, heading, tracked, azimuth, zoom, clearance })
}

fn one_of<T: Copy>(text: &str, known: impl IntoIterator<Item = (String, T)>) -> Result<T, String> {
    let mut known = known.into_iter();
    known.find(|(name, _)| name == text).map(|(_, v)| v).ok_or(format!("`{text}` is unknown"))
}

fn debug_names<T: Copy + std::fmt::Debug>(all: &[T]) -> Vec<(String, T)> {
    all.iter().map(|v| (format!("{v:?}"), *v)).collect()
}

impl Report {
    /// Reads a file back, together with the world it was made in. Every value must be there and
    /// known, because a partial replay would show another view without saying so.
    pub fn read(text: &str) -> Result<(Self, District), String> {
        let mut lines = text.lines().enumerate();
        if lines.next().map(|(_, first)| first.trim()) != Some(TITLE) {
            return Err(format!("the first line has to be `{TITLE}`"));
        }
        let mut entries: Vec<(usize, &str, &str)> = Vec::new();
        for (i, line) in lines {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line.split_once('=').ok_or(format!("line {}: no `=`", i + 1))?;
            entries.push((i + 1, key.trim(), value.trim()));
        }
        fn field<T>(
            entries: &[(usize, &str, &str)],
            name: &str,
            read: impl FnOnce(&str) -> Result<T, String>,
        ) -> Result<T, String> {
            let (line, _, value) = entries
                .iter()
                .find(|(_, key, _)| *key == name)
                .ok_or(format!("`{name}` is missing"))?;
            read(value).map_err(|problem| format!("line {line}, {name}: {problem}"))
        }
        let layout = field(&entries, "layout", |v| Layout::named(v).ok_or("unknown".into()))?;
        let mut district = District::of(layout);
        let stages = STAGES.into_iter().map(String::from).zip(Stage::ALL.map(Some));
        let stages = stages.chain([("none".to_string(), None)]);
        let stage = field(&entries, "stage", |v| one_of(v, stages))?;
        if stage.is_some() != district.stage().is_some() {
            return Err("this layout has other stages".into());
        }
        if let Some(stage) = stage {
            district.set_stage(stage);
        }
        let closed = field(&entries, "closed", |v| {
            let mut ids = Vec::new();
            for word in v.split_whitespace() {
                let id = words(word).id()?;
                let passage = district.map.passages().iter().find(|p| p.id.value() == id);
                ids.push(passage.ok_or(format!("no passage {id:016x} in this layout"))?.id);
            }
            Ok(ids)
        })?;
        for passage in &closed {
            // The figure is placed afterwards, on a floor that the recorded walk could reach.
            let _ = district.map.set_access(*passage, Access::Closed, &[], 0.0);
        }
        let mut dials = Dials::default();
        // Reports made before the comparison lack both lines. Their walls followed the figure.
        let has = |name: &str| entries.iter().any(|(_, key, _)| *key == name);
        if has("interior walls") {
            let known = Policy::ALL.map(|policy| (policy.name().to_string(), policy));
            dials.set_policy(field(&entries, "interior walls", |v| one_of(v, known))?);
        } else {
            dials.set_policy(Policy::Dynamic);
        }
        // Earlier still, the camera always looked from its original side, and from the distance of
        // its framing until later.
        let moves = Moves { turns: has("azimuth"), zooms: has("zoom") };
        for (label, _) in Dials::default().labelled() {
            let known = (label != PARTITION_HEIGHT || has("interior walls"))
                && (!TURNING.contains(&label) || moves.turns)
                && (!ZOOMING.contains(&label) || moves.zooms);
            if !known {
                continue;
            }
            let value = field(&entries, &format!("dial {label}"), |v| whole(v, |w| w.number()))?;
            dials.set(label, value);
        }
        let setting = Setting {
            layout,
            stage,
            closed,
            mode: field(&entries, "camera", |v| match v {
                "player" => Ok(ViewMode::Player),
                "inspection" => Ok(ViewMode::Inspect),
                other => Err(format!("`{other}` is unknown")),
            })?,
            azimuth: if moves.turns {
                field(&entries, "azimuth", |v| whole(v, |w| w.azimuth()))?
            } else {
                Azimuth::default()
            },
            zoom: if moves.zooms {
                field(&entries, "zoom", |v| whole(v, |w| w.zoom()))?
            } else {
                Zoom::default()
            },
            orbit: field(&entries, "orbit", |v| {
                whole(v, |w| {
                    Ok(Orbit {
                        focus: w.vec3()?,
                        yaw: w.number()?,
                        pitch: w.number()?,
                        distance: w.number()?,
                    })
                })
            })?,
            masking: field(&entries, "occlusion", |v| {
                one_of(v, MASKINGS.map(|(name, m)| (name.to_string(), m)))
            })?,
            display: field(&entries, "colors", |v| one_of(v, debug_names(&DisplayMode::ALL)))?,
            paint: field(&entries, "showing", |v| one_of(v, debug_names(&Paint::ALL)))?,
            cutaway: field(&entries, "cutaway", |v| whole(v, |w| w.next()))?,
            dials,
            size: field(&entries, "size", |v| whole(v, |w| Ok(UVec2::new(w.next()?, w.next()?))))?,
        };
        if !(64..=8192).contains(&setting.size.x) || !(64..=8192).contains(&setting.size.y) {
            return Err(format!("a picture of {} cannot be replayed", setting.size));
        }
        let expected = Expected {
            world: field(&entries, "world", |v| whole(v, |w| w.id()))?,
            masses: field(&entries, "masses", |v| whole(v, |w| w.id()))?,
            eye: field(&entries, "eye", |v| whole(v, |w| w.vec3()))?,
        };
        let moment = |v: &str| whole(v, |w| moment_of(w, &district, moves));
        let start = field(&entries, "start", moment)?;
        let end = field(&entries, "end", moment)?;
        let steps = entries.iter().filter(|(_, key, _)| *key == "step");
        let steps = steps
            .map(|(line, _, value)| moment(value).map_err(|p| format!("line {line}, step: {p}")))
            .collect::<Result<_, _>>()?;
        let notes = entries.iter().filter_map(|(_, key, value)| {
            Some((key.strip_prefix("note ")?.to_string(), (*value).to_string()))
        });
        let machine = notes.collect();
        Ok((Self { machine, setting, expected, start, steps, end }, district))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(layout: Layout) -> (Report, District) {
        let mut district = District::of(layout);
        if layout == Layout::Reference {
            district.set_stage(Stage::Demolition);
        }
        let gate = PassageId::from_name(district.closable().0);
        district.map.set_access(gate, Access::Closed, &[], 0.0).unwrap();
        let footing = district.spawn();
        let moment = |millis: u64, x: f32| Moment {
            delta: Duration::from_micros(millis * 1000 + 667),
            direction: Vec2::new(-0.707_106_77, 0.1 + 0.2),
            slow: x > 0.0,
            footing: Footing { position: footing.position + Vec3::X * x, ..footing },
            heading: Vec2::new(0.1, -1.0 / 3.0),
            tracked: footing.position + Vec3::splat(1e-6),
            azimuth: Azimuth::default().at(359.9 + x),
            zoom: Zoom::default().at(-1.3 - x),
            clearance: Clearance::resuming([18.0 + x, -0.1, 17.0, 1.0 / 3.0, 14.2]),
        };
        let mut dials = Dials::default();
        dials.set("cut height", 1.1);
        dials.set(PARTITION_HEIGHT, 1.5);
        dials.set_policy(Policy::FixedLow);
        let setting = Setting {
            layout,
            stage: district.stage(),
            closed: closed_passages(&district),
            mode: ViewMode::Inspect,
            azimuth: Azimuth::default().at(100.0 / 3.0),
            zoom: Zoom::default().at(-4.0 / 3.0),
            orbit: Orbit {
                focus: Vec3::new(1.5, -2.0, 0.1),
                yaw: 31.7,
                pitch: 12.0,
                distance: 9.0,
            },
            masking: Masking::Dissolve,
            display: DisplayMode::Eras,
            paint: Paint::Reasons,
            cutaway: true,
            dials,
            size: UVec2::new(1601, 899),
        };
        let expected = Expected { world: world_digest(&district), masses: 7, eye: Vec3::ONE / 3.0 };
        let machine = vec![("graphics card".into(), "A = B".into())];
        let steps = [moment(16, 0.01), moment(17, 0.02)].into();
        let (start, end) = (moment(0, 0.0), moment(17, 0.02));
        (Report { machine, setting, expected, start, steps, end }, district)
    }

    #[test]
    fn a_report_reads_back_exactly_in_every_layout() {
        for layout in Layout::ALL {
            let (report, district) = report(layout);
            let (read, world) = Report::read(&report.to_string()).unwrap();
            assert_eq!(read, report);
            assert_eq!(world_digest(&world), report.expected.world);
            assert_eq!(closed_passages(&world), closed_passages(&district));
            assert_eq!(closed_passages(&world).len(), 1);
        }
    }

    /// Reports of earlier versions stay readable, and come back as they looked.
    #[test]
    fn a_report_without_a_policy_reads_as_the_dynamic_one() {
        let (mut report, _) = report(Layout::Scale);
        let text = report.to_string();
        let added =
            |line: &&str| !line.starts_with("interior walls") && !line.contains(PARTITION_HEIGHT);
        let older: Vec<&str> = text.lines().filter(added).collect();
        assert_eq!(older.len() + 2, text.lines().count());
        report.setting.dials.set_policy(Policy::Dynamic);
        report.setting.dials.set(PARTITION_HEIGHT, 1.8);
        assert_eq!(Report::read(&older.join("\n")).unwrap().0, report);
        let missing = text.replace("dial partition height", "dial something");
        assert!(Report::read(&missing).unwrap_err().contains("partition height"));
    }

    /// Takes away what a version added: a line, settings, and the last numbers of each moment.
    fn without(text: &str, line: &str, dials: &[&str], numbers: usize) -> String {
        let kept = text.lines().filter_map(|l| {
            let added = l.starts_with(line) || dials.iter().any(|dial| l.contains(dial));
            let moment = ["start =", "step =", "end ="].iter().any(|key| l.starts_with(key));
            let shorter = || l.rsplitn(numbers + 1, ' ').nth(numbers).unwrap();
            (!added).then(|| if moment { shorter() } else { l })
        });
        kept.collect::<Vec<_>>().join("\n")
    }

    /// The camera stayed at the distance of its framing.
    #[test]
    fn a_report_without_a_zoom_looks_from_the_framing() {
        let (mut report, _) = report(Layout::Reference);
        let text = report.to_string();
        let older = without(&text, "zoom =", &ZOOMING, 7);
        report.setting.zoom = Zoom::default();
        let moments = [&mut report.start, &mut report.end].into_iter().chain(&mut report.steps);
        for moment in moments {
            (moment.zoom, moment.clearance) = Default::default();
        }
        assert_eq!(Report::read(&older).unwrap().0, report);
        let missing = older.replace("orbit =", "zoom = 0 0\norbit =");
        assert!(Report::read(&missing).is_err());
        let wrong = text.replacen("zoom = ", "zoom = 4 ", 1);
        assert!(Report::read(&wrong).unwrap_err().contains("zoom"));
    }

    /// The camera could not turn yet either.
    #[test]
    fn a_report_without_an_azimuth_looks_from_the_original_side() {
        let (mut report, _) = report(Layout::Scale);
        let text = without(&report.to_string(), "zoom =", &ZOOMING, 7);
        let older = without(&text, "azimuth", &TURNING, 2);
        (report.setting.azimuth, report.setting.zoom) = Default::default();
        let moments = [&mut report.start, &mut report.end].into_iter().chain(&mut report.steps);
        for moment in moments {
            (moment.azimuth, moment.zoom, moment.clearance) = Default::default();
        }
        assert_eq!(Report::read(&older).unwrap().0, report);
        // A file that has the line has to have the rest as well.
        let missing = older.replace("orbit =", "azimuth = 45 45\norbit =");
        assert!(Report::read(&missing).is_err());
        let wrong = text.replacen("azimuth = ", "azimuth = 4", 1);
        assert!(Report::read(&wrong).unwrap_err().contains("azimuth"));
    }

    #[test]
    fn a_damaged_report_says_what_is_wrong() {
        let (report, _) = report(Layout::Scale);
        let text = report.to_string();
        let problem = |from: &str, to: &str| {
            assert!(text.contains(from), "{from}");
            Report::read(&text.replacen(from, to, 1)).unwrap_err()
        };
        assert!(problem(TITLE, "strate defect report 9").contains("first line"));
        assert!(problem("layout = scale", "layout = dense").contains("layout"));
        assert!(problem("occlusion = ", "occluded = ").contains("`occlusion` is missing"));
        assert!(problem("dial cut height = 1.1", "dial cut height = NaN").contains("cut height"));
        assert!(problem("cutaway = true", "cutaway = true 3").contains("not expected"));
        assert!(problem("size = 1601", "size = 1").contains("cannot be replayed"));
        assert!(problem("stage = none", "stage = Merger").contains("stages"));
        let floor = format!("{:016x}", report.start.footing.surface.value());
        assert!(problem(&floor, "0000000000000001").contains("no floor"));
    }

    #[test]
    fn a_digest_follows_what_is_built() {
        let mut district = District::of(Layout::Reference);
        let present = world_digest(&district);
        district.set_stage(Stage::Origins);
        assert_ne!(world_digest(&district), present);
        district.set_stage(Stage::PRESENT);
        assert_eq!(world_digest(&district), present);
    }
}
