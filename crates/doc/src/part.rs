//! What makes a group or component a woodworking part: which way the grain runs and how the
//! board was sawn, and its size measured the way a woodworker does (length along the grain,
//! then width, then thickness).
//!
//! Stored on the definition, so every copy of a component shares it.

use glam::{DMat3, DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::{Definition, Scene};

/// One of a part's own axes (its group or component's red, green or blue).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartAxis {
    X,
    Y,
    Z,
}

impl PartAxis {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    pub fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    pub fn dir(self) -> DVec3 {
        DVec3::AXES[self.index()]
    }
}

/// One side of a part: along one of its own axes, at that axis's far (`positive`) or near end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Side {
    pub axis: PartAxis,
    pub positive: bool,
}

/// The woodworker's face mark, drawn on the reference face: a loop of radius `r` with its tail
/// running to the reference edge, `tail` from the face's middle across the width (its sign says
/// which edge). Points are (along the length, across the width) from the middle.
pub fn face_mark(r: f64, tail: f64) -> Vec<DVec2> {
    let d = if tail < 0.0 { -1.0 } else { 1.0 };
    let center = DVec2::new(0.0, -d * r * 0.5);
    // Round from the side nearest the edge, then down to it.
    let mut points: Vec<DVec2> = (0..=24)
        .map(|i| {
            let a = std::f64::consts::FRAC_PI_2 * d + std::f64::consts::TAU * f64::from(i) / 24.0;
            center + DVec2::new(a.cos(), a.sin()) * r
        })
        .collect();
    points.push(DVec2::new(0.0, tail));
    points
}

/// The edge mark, drawn on the reference edge: a caret `r` across whose point is toward the
/// reference face (`toward`: +1 or -1 across the thickness). Points are (along the length, across
/// the thickness) from the edge's middle.
pub fn edge_mark(r: f64, toward: f64) -> Vec<DVec2> {
    let d = if toward < 0.0 { -1.0 } else { 1.0 };
    vec![DVec2::new(-r, -d * r), DVec2::new(0.0, d * r), DVec2::new(r, -d * r)]
}

impl Side {
    /// The side whose outward direction is closest to `normal` (in the part's own axes).
    pub fn facing(normal: DVec3) -> Self {
        let a = normal.abs();
        let index = if a.x >= a.y && a.x >= a.z {
            0
        } else if a.y >= a.z {
            1
        } else {
            2
        };
        Self { axis: PartAxis::ALL[index], positive: normal[index] > 0.0 }
    }

    /// Its outward direction, in the part's own axes.
    pub fn normal(self) -> DVec3 {
        self.axis.dir() * if self.positive { 1.0 } else { -1.0 }
    }
}

/// How a board was sawn from the log: it sets how much it moves across its width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cut {
    /// Not known (most store-bought lumber). Movement checks assume flat-sawn, the worst case.
    #[default]
    Unknown,
    /// Plain-sawn: the most common, and moves most (tangential shrinkage).
    FlatSawn,
    /// Quartersawn (or rift): about half the movement (radial shrinkage).
    QuarterSawn,
}

impl Cut {
    pub const ALL: [Self; 3] = [Self::Unknown, Self::FlatSawn, Self::QuarterSawn];

    /// What a movement check should assume: flat-sawn when not known.
    pub fn assumed(self) -> Self {
        if self == Self::Unknown { Self::FlatSawn } else { self }
    }

    /// What the cut is called where it is read as data rather than as words; `said` is it in the
    /// language the app is set to.
    pub fn name(self) -> &'static str {
        match self {
            Self::Unknown => "Not sure",
            Self::FlatSawn => "Flat-sawn",
            Self::QuarterSawn => "Quartersawn",
        }
    }

    pub fn said(self) -> String {
        match self {
            Self::Unknown => woodsketch_i18n::t!("cut-not-sure"),
            Self::FlatSawn => woodsketch_i18n::t!("cut-flat-sawn"),
            Self::QuarterSawn => woodsketch_i18n::t!("cut-quartersawn"),
        }
    }

    /// The same, to stand inside a sentence: `Along the length, flat-sawn`.
    pub fn said_lower(self) -> String {
        match self {
            Self::Unknown => woodsketch_i18n::t!("cut-not-sure-lower"),
            Self::FlatSawn => woodsketch_i18n::t!("cut-flat-sawn-lower"),
            Self::QuarterSawn => woodsketch_i18n::t!("cut-quartersawn-lower"),
        }
    }
}

/// Whether a solid-wood part is glued up from narrower boards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GlueUp {
    /// Only when it's wider than any board the material comes in.
    #[default]
    Auto,
    /// From this many boards (1: one board, never glued up).
    Boards(u8),
}

/// What reinforces the seams of a glue-up, besides glue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EdgeJoint {
    #[default]
    Glue,
    Dowels,
    Biscuits,
    LooseTenons,
    Splines,
}

impl EdgeJoint {
    pub const ALL: [Self; 5] = [Self::Glue, Self::Dowels, Self::Biscuits, Self::LooseTenons, Self::Splines];

    pub fn name(self) -> &'static str {
        match self {
            Self::Glue => "Glue only",
            Self::Dowels => "Dowels",
            Self::Biscuits => "Biscuits",
            Self::LooseTenons => "Loose tenons",
            Self::Splines => "Splines",
        }
    }

    /// The piece that goes in each seam for stock `thick` thick (`None` for glue only), and how
    /// far apart they go along a seam.
    pub fn piece(self, thick: f64) -> Option<(String, f64)> {
        use crate::units::format_length;
        match self {
            Self::Glue => None,
            Self::Dowels => {
                let (d, l) = if thick >= 0.6 { (0.375, 2.0) } else { (0.25, 1.5) };
                Some((format!("{} x {} dowel", format_length(d), format_length(l)), 6.0))
            }
            Self::Biscuits => {
                let size = crate::joinery::Slots::suggested_biscuit(thick, 6.0);
                Some((format!("{} biscuit", crate::joinery::BISCUITS[size].0), 8.0))
            }
            Self::LooseTenons => {
                let size = crate::joinery::Slots::suggested_loose_tenon(thick);
                Some((crate::joinery::Slots::loose_tenons(size, 1.0).piece, 8.0))
            }
            // One along the whole seam.
            Self::Splines => Some((crate::joinery::Spline::for_stock(thick).piece, f64::INFINITY)),
        }
    }

    /// How many go in one seam `length` long: one every few inches, at least two.
    pub fn per_seam(spacing: f64, length: f64) -> u32 {
        ((length / spacing).floor() as u32).max(2)
    }

    /// What goes in each seam of a glue-up `length` long in stock `thick` thick, and how many:
    /// `None` for glue only. A spline runs the seam's length.
    pub fn seam(self, thick: f64, length: f64) -> Option<(String, u32)> {
        let (piece, spacing) = self.piece(thick)?;
        Some(match self {
            Self::Splines => (format!("{piece}, {} long", crate::units::format_length(length)), 1),
            _ => (piece, Self::per_seam(spacing, length)),
        })
    }
}

/// A part's woodworking properties.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PartInfo {
    /// The part's own axis the grain runs along; `None` follows its longest side (as
    /// OpenCutList assumes).
    #[serde(default)]
    pub grain: Option<PartAxis>,
    #[serde(default)]
    pub cut: Cut,
    #[serde(default)]
    pub glue_up: GlueUp,
    /// A glue-up's seams: glue only, or reinforced.
    #[serde(default)]
    pub edge_joint: EdgeJoint,
    /// The face everything is measured from (a woodworker's face mark): one of its two wide
    /// faces. Picked on the model; `None` until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_face: Option<Side>,
    /// The edge measured from (the edge mark): one of its two long edges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_edge: Option<Side>,
    /// The end lengths are measured from: one of its two ends. `None`: the left end as the build
    /// sheet draws it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_end: Option<Side>,
    /// Fastened so it can move across its grain (tabletop buttons, figure-8s, screws in slotted
    /// holes) rather than glued or screwed solid: the movement check lets it move.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub free_to_move: bool,
}

/// A part's size: `[length, width, thickness]`, length along the grain.
pub type PartSize = [f64; 3];

/// The extents of `definition`'s own geometry along its axes, stretched by `linear` (the
/// enclosing groups' and its own rotation and scale). `None` without faces: an assembly of other
/// parts, or loose lines.
pub fn extents(definition: &Definition, linear: DMat3) -> Option<DVec3> {
    // By its faces, not by everything in it: a part is the wood it is cut from, and a
    // setting-out line or an imported wireframe reaching past it is neither wood nor a size
    // anybody would buy (`Model::face_bounds`).
    let (lo, hi) = definition.container.model.face_bounds()?;
    // Rotation doesn't change sizes; scale along each axis does. Rounded to a billionth of an
    // inch, so a turned board is still exactly 96" rather than 95.99999999999999".
    let size = |i: usize| (hi - lo)[i] * (linear * DVec3::AXES[i]).length();
    Some(DVec3::from_array([0, 1, 2].map(|i| (size(i) * 1e9).round() / 1e9)))
}

/// `[length, width, thickness]` from a part's extents: length along the grain (the longest side
/// unless set), then the wider of the other two.
pub fn size(extents: DVec3, info: &PartInfo) -> PartSize {
    axes(extents, info).map(|i| extents[i])
}

/// Which of a part's own axes is its length (along the grain), width and thickness.
pub fn axes(extents: DVec3, info: &PartInfo) -> [usize; 3] {
    let grain = info.grain.map_or_else(|| (0..3).max_by(|&a, &b| extents[a].total_cmp(&extents[b])).unwrap_or(0), PartAxis::index);
    let others: Vec<usize> = (0..3).filter(|&i| i != grain).collect();
    let (a, b) = (others[0], others[1]);
    if extents[a] >= extents[b] { [grain, a, b] } else { [grain, b, a] }
}

impl Scene {
    /// The size of the part an instance of `definition` is, at the top level of its transform
    /// `linear`. `None` for assemblies.
    pub fn part_size(&self, definition: crate::DefinitionId, linear: DMat3) -> Option<PartSize> {
        let def = self.definition(definition)?;
        Some(size(extents(def, linear)?, &def.part))
    }
}

/// Why a part's size couldn't be changed ([`crate::Document::set_part_size`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeError {
    /// Not a single part (an assembly of others), or nothing selected.
    NotAPart,
    /// The part is locked (Edit > Lock).
    Locked,
    /// No size at all, or less.
    TooSmall,
    /// The far half would pass through the near half: the part has shapes (a tenon, a notch)
    /// too close to the start to shrink it this far by stretching.
    TooShort,
    /// Moving the far half would bend or collapse a face.
    WouldBreak,
}

impl crate::Document {
    /// Set one of a part's sizes (`which`: 0 length, 1 width, 2 thickness, as
    /// [`crate::Document::part_size`] lists them) to `size`, as one undo step.
    ///
    /// The part keeps its start side -- the low end of its own axis, where a board was begun --
    /// and everything in its far half moves, as Push/Pull on the far face would: a board's end
    /// moves out, and a tenon or notch at that end goes with it, whole. Anything spanning the
    /// middle (a long groove) stretches. A component changes every copy, as editing it would.
    ///
    /// The grain is pinned to the axis it runs along now, so making a board wider than it is long
    /// doesn't quietly turn its length into its width.
    pub fn set_part_size(&mut self, id: crate::InstanceId, which: usize, size: f64) -> Result<(), ResizeError> {
        if which > 2 {
            return Err(ResizeError::TooSmall);
        }
        let (Some(extents), Some(info)) = (self.part_extents(id), self.part_info(id)) else {
            return Err(ResizeError::NotAPart);
        };
        self.resize_part(id, &[(axes(extents, &info)[which], size)])
    }

    /// Cut a part from other stock: the thickness of a sheet or a board, the thickness and width
    /// of a lumber section (a 2x4 made a 2x6). The length stays, the start side stays, and it is
    /// one undo step.
    pub fn set_part_stock(&mut self, id: crate::InstanceId, stock: crate::board::Stock) -> Result<(), ResizeError> {
        let (Some(extents), Some(info)) = (self.part_extents(id), self.part_info(id)) else {
            return Err(ResizeError::NotAPart);
        };
        let [_, width, thickness] = axes(extents, &info);
        match stock {
            crate::board::Stock::Thickness(t) => self.resize_part(id, &[(thickness, t)]),
            crate::board::Stock::Section { thickness: t, width: w } => self.resize_part(id, &[(thickness, t), (width, w)]),
        }
    }

    /// Set each `(axis, size)` of a part's own axes, as one undo step (see [`Self::set_part_size`]).
    fn resize_part(&mut self, id: crate::InstanceId, sizes: &[(usize, f64)]) -> Result<(), ResizeError> {
        let (Some(instance), Some(extents), Some(mut info)) = (self.container().instance(id).copied(), self.part_extents(id), self.part_info(id)) else {
            return Err(ResizeError::NotAPart);
        };
        if instance.locked {
            return Err(ResizeError::Locked);
        }
        if sizes.iter().any(|&(_, size)| size.is_nan() || size <= crate::EPS) {
            return Err(ResizeError::TooSmall);
        }
        let definition = self.scene().definition(instance.definition).ok_or(ResizeError::NotAPart)?;
        let mut model = definition.container.model.clone();
        let mut changed = false;
        for &(axis, size) in sizes {
            if (size - extents[axis]).abs() <= crate::EPS {
                continue;
            }
            let (lo, hi) = model.bounds().ok_or(ResizeError::NotAPart)?;
            // `extents` is stretched by the groups around it; the geometry inside isn't.
            let scale = extents[axis] / (hi - lo)[axis];
            let delta = (size - extents[axis]) / scale;
            let middle = (lo[axis] + hi[axis]) * 0.5;
            let (far, near): (Vec<_>, Vec<_>) = model.vertices().partition(|(_, p)| p[axis] > middle);
            let near_end = near.iter().map(|(_, p)| p[axis]).fold(f64::NEG_INFINITY, f64::max);
            let far_start = far.iter().map(|(_, p)| p[axis]).fold(f64::INFINITY, f64::min);
            if far_start + delta <= near_end + crate::EPS {
                return Err(ResizeError::TooShort);
            }
            let moved = far.into_iter().map(|(v, _)| v).collect();
            model.move_vertices(&moved, DVec3::AXES[axis] * delta).map_err(|_| ResizeError::WouldBreak)?;
            changed = true;
        }
        if !changed {
            return Ok(());
        }
        if info.grain.is_none() {
            info.grain = Some(PartAxis::ALL[axes(extents, &info)[0]]);
        }
        self.edit_scene(|scene, _| {
            if let Some(def) = scene.definition_mut(instance.definition) {
                def.container.model = model;
                def.part = info;
            }
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_face_mark_runs_to_the_edge_and_the_edge_mark_points_to_the_face() {
        let loop_ = face_mark(1.0, -5.0);
        assert_eq!(*loop_.last().unwrap(), DVec2::new(0.0, -5.0), "its tail reaches the edge");
        assert!(loop_.first().unwrap().distance(loop_[loop_.len() - 2]) < 1e-9, "a closed loop first");
        let caret = edge_mark(1.0, 1.0);
        assert!(caret[1].y > caret[0].y && caret[1].y > caret[2].y, "point toward the face");
    }

    use super::*;

    fn board(length: f64, width: f64, thickness: f64) -> (crate::Document, crate::InstanceId) {
        let mut doc = crate::Document::default();
        let board = crate::board::Board { origin: DVec3::new(10.0, 20.0, 0.0), length_dir: DVec3::X, width_dir: DVec3::Y, length, width, thickness };
        let id = doc.add_board(&board, None).unwrap();
        (doc, id)
    }

    fn start_corner(doc: &crate::Document, id: crate::InstanceId) -> DVec3 {
        let instance = doc.container().instance(id).unwrap();
        let (lo, _) = doc.scene().definition(instance.definition).unwrap().container.model.bounds().unwrap();
        instance.transform.transform_point3(lo)
    }

    #[test]
    fn a_board_is_resized_from_its_start() {
        let (mut doc, id) = board(96.0, 3.5, 1.5);
        let start = start_corner(&doc, id);
        doc.set_part_size(id, 0, 120.0).unwrap();
        assert_eq!(doc.part_size(id).unwrap(), [120.0, 3.5, 1.5]);
        doc.set_part_size(id, 2, 0.75).unwrap();
        doc.set_part_size(id, 1, 5.5).unwrap();
        assert_eq!(doc.part_size(id).unwrap(), [120.0, 5.5, 0.75]);
        assert!(start_corner(&doc, id).distance(start) < 1e-9, "the start corner stays put");
    }

    #[test]
    fn a_resize_is_one_undo_step() {
        let (mut doc, id) = board(30.0, 11.25, 0.75);
        doc.set_part_size(id, 0, 24.0).unwrap();
        doc.undo();
        assert_eq!(doc.part_size(id).unwrap(), [30.0, 11.25, 0.75]);
    }

    #[test]
    fn widening_past_the_length_keeps_the_length_along_the_grain() {
        let (mut doc, id) = board(30.0, 11.25, 0.75);
        doc.set_part_size(id, 1, 40.0).unwrap();
        assert_eq!(doc.part_size(id).unwrap(), [30.0, 40.0, 0.75]);
    }

    #[test]
    fn a_2x4_cut_from_a_2x6_instead_is_one_undo_step() {
        use crate::board::Stock;
        let (mut doc, id) = board(96.0, 3.5, 1.5);
        doc.set_part_stock(id, Stock::Section { thickness: 1.5, width: 5.5 }).unwrap();
        assert_eq!(doc.part_size(id).unwrap(), [96.0, 5.5, 1.5]);
        doc.set_part_stock(id, Stock::Section { thickness: 3.5, width: 3.5 }).unwrap();
        assert_eq!(doc.part_size(id).unwrap(), [96.0, 3.5, 3.5], "a 4x4");
        doc.undo();
        assert_eq!(doc.part_size(id).unwrap(), [96.0, 5.5, 1.5], "both sizes in one step");
        let (mut doc, shelf) = board(30.0, 11.25, 0.75);
        doc.set_part_stock(shelf, Stock::Thickness(0.5)).unwrap();
        assert_eq!(doc.part_size(shelf).unwrap(), [30.0, 11.25, 0.5]);
    }

    #[test]
    fn no_size_is_refused() {
        let (mut doc, id) = board(30.0, 11.25, 0.75);
        assert_eq!(doc.set_part_size(id, 2, 0.0), Err(ResizeError::TooSmall));
        assert_eq!(doc.set_part_size(id, 0, f64::NAN), Err(ResizeError::TooSmall));
    }

    #[test]
    fn an_unknown_cut_is_checked_as_flat_sawn() {
        assert_eq!(PartInfo::default().cut, Cut::Unknown);
        assert_eq!(Cut::Unknown.assumed(), Cut::FlatSawn);
        assert_eq!(Cut::QuarterSawn.assumed(), Cut::QuarterSawn);
    }

    #[test]
    fn length_follows_the_grain() {
        // A cabinet door 12" tall, 30" wide, 3/4" thick, grain running up it (its Z).
        let extents = DVec3::new(30.0, 0.75, 12.0);
        assert_eq!(size(extents, &PartInfo::default()), [30.0, 12.0, 0.75], "longest side by default");
        let up = PartInfo { grain: Some(PartAxis::Z), ..PartInfo::default() };
        assert_eq!(size(extents, &up), [12.0, 30.0, 0.75], "along the grain when set");
    }
}

#[cfg(test)]
mod in_drawing {
    use glam::DVec3;

    use super::*;
    use crate::{Document, MaterialKind};

    #[test]
    fn a_door_with_grain_running_up_lists_its_length_along_the_grain() {
        let mut doc = Document::default();
        // A 30" wide, 12" tall, 3/4" door standing up (grain should run up its 12").
        let face = doc.edit(|m| m.add_rectangle(DVec3::ZERO, DVec3::X * 30.0, DVec3::Y * 0.75, DVec3::Z)).unwrap();
        let door = doc.push_pull(face, 12.0, true).unwrap().unwrap();
        let oak = doc.add_material(MaterialKind::SolidWood);
        doc.paint(&[crate::Entity::Instance(door)], Some(oak));
        assert_eq!(doc.part_size(door), Some([30.0, 12.0, 0.75]));

        doc.edit_part(door, |p| {
            p.grain = Some(PartAxis::Z);
            p.cut = Cut::QuarterSawn;
        });
        assert_eq!(doc.part_size(door), Some([12.0, 30.0, 0.75]));
        let list = crate::cutlist::cut_list(doc.scene());
        let part = &list.materials[0].parts[0];
        assert_eq!((part.length, part.width, part.thickness), (12.0, 30.0, 0.75), "the cut list follows the grain");
        // Saved with the drawing, and one undo step.
        let reloaded = crate::file::from_str(&crate::file::to_string(doc.scene())).unwrap();
        assert!(reloaded.definitions().any(|(_, d)| d.part.grain == Some(PartAxis::Z) && d.part.cut == Cut::QuarterSawn));
        doc.undo();
        assert_eq!(doc.part_info(door), Some(PartInfo::default()));
    }

    /// A line through a board is not the board. An imported deck's `Componente#9`, a two-light
    /// window, has two of its 26 vertices on no face, standing 35 mm proud either side of its
    /// 80 mm faces, and every reckoning of its size read 150 mm -- which would have somebody
    /// buy stock at twice the thickness of the wood.
    #[test]
    fn a_setting_out_line_through_a_board_is_not_its_thickness() {
        let mut doc = Document::default();
        let face = doc.edit(|m| m.add_rectangle(DVec3::ZERO, DVec3::X * 30.0, DVec3::Y * 12.0, DVec3::Z)).unwrap();
        let board = doc.push_pull(face, 0.75, true).unwrap().unwrap();
        let oak = doc.add_material(MaterialKind::SolidWood);
        doc.paint(&[crate::Entity::Instance(board)], Some(oak));
        assert_eq!(doc.part_size(board), Some([30.0, 12.0, 0.75]), "the board as drawn");

        // A line standing 2" proud of each face, on no face of its own.
        let definition = doc.scene().root.instance(board).expect("placed").definition;
        doc.edit_scene(|scene, _| {
            let model = &mut scene.definition_mut(definition).expect("live").container.model;
            let (a, b) = (model.add_vertex(DVec3::new(15.0, 6.0, -2.0)), model.add_vertex(DVec3::new(15.0, 6.0, 2.75)));
            model.add_edge(a, b);
        });

        assert_eq!(doc.part_size(board), Some([30.0, 12.0, 0.75]), "still the wood, not the line");
        let part = &crate::cutlist::cut_list(doc.scene()).materials[0].parts[0];
        assert_eq!((part.length, part.width, part.thickness), (30.0, 12.0, 0.75), "and the cut list buys the wood");
        // The whole drawing is still as big as the line reaches: it is there, it is just not the
        // board's thickness.
        let (lo, hi) = doc.bounds().expect("something to measure");
        assert_eq!((hi - lo).z, 4.75, "the drawing still reaches the line");
        // And the recipe says the board's own size, so a rebuild's cut list agrees with this one.
        let (read, _notes) = crate::recipe_of::from_document(&doc);
        assert_eq!(read.parts[0].size, [30.0, 12.0, 0.75].map(crate::recipe::Length::Number));
    }
}
