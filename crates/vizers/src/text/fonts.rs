//! Fonts: those that are built in, files of your own, and those that the computer has.
//!
//! A chart that names no font looks the same everywhere, since Inter is built in. So are a font with serifs, STIX Two Text, and
//! one whose letters are all as wide, JetBrains Mono, and the names that matplotlib's own fonts have lead to them. Only who asks
//! for another font by its name gets that of the computer.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path as File, PathBuf};
use std::sync::{Mutex, MutexGuard};

use harfrust::Font as Shaping;
use skrifa::instance::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::raw::tables::kern::SubtableKind;
use skrifa::{FontRef, GlyphId, MetadataProvider};

use super::system::{self, About, Listed};
use super::{Weight, draw};
use crate::error::{Error, Result};
use crate::geom::{Path, Point};

/// One cut of a font, such as its bold italic.
pub struct Face {
    number: u32,
    pub about: About,
    /// The height of a capital letter, per size.
    pub cap: f64,
    /// Whether all its letters are as wide.
    pub fixed: bool,
    /// Where it was read, unless it is built in.
    pub file: Option<PathBuf>,
    /// The file itself, and which of several fonts in it this is.
    pub data: &'static [u8],
    pub index: u32,
    pub(crate) shaping: Shaping,
    pub(crate) outlines: FontRef<'static>,
    pub(super) per_em: f64,
}

impl fmt::Debug for Face {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.about.name)
    }
}

// There is one of each, so its number says which it is.
impl PartialEq for Face {
    fn eq(&self, other: &Self) -> bool {
        self.number == other.number
    }
}

impl Eq for Face {}

impl PartialOrd for Face {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Face {
    fn cmp(&self, other: &Self) -> Ordering {
        self.number.cmp(&other.number)
    }
}

impl Face {
    /// Its number among the fonts that were used.
    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn glyph(&self, c: char) -> Option<GlyphId> {
        let glyph = self.outlines.charmap().map(c);
        glyph.filter(|g| *g != GlyphId::NOTDEF)
    }

    pub fn has(&self, c: char) -> bool {
        self.glyph(c).is_some()
    }

    /// A font of the computer for a letter that the fonts of some words lack, or `None` if it has none that draws it.
    pub(super) fn lent(c: char, bold: bool) -> Option<&'static Self> {
        static LENT: Mutex<BTreeMap<(char, bool), Option<&'static Face>>> =
            Mutex::new(BTreeMap::new());
        let mut lent = LENT.lock().unwrap_or_else(|e| e.into_inner());
        *lent.entry((c, bold)).or_insert_with(|| {
            let mut fonts = system::with(c);
            if let Some(first) = fonts.first().map(|f| f.about.family.clone()) {
                // The bold cut of the same font, if there is one.
                fonts.sort_by_key(|f| (f.about.family != first, f.about.weight.is_bold() != bold));
            }
            fonts.iter().find_map(|font| {
                let face = Self::open(&Source::from(font).at).ok()?;
                // Some have pictures of letters alone, which are not for charts.
                let drawn = face.outline(face.glyph(c)?.to_u32());
                (!drawn.is_empty()).then_some(face)
            })
        })
    }

    /// The font at a place. One that was read before is taken again.
    fn open(at: &Place) -> Result<&'static Self> {
        static ALL: Mutex<Vec<(Place, &'static Face)>> = Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, face)) = all.iter().find(|(place, _)| place == at) {
            return Ok(face);
        }
        let (data, index, file) = match at {
            Place::Program(data) => (*data, 0, None),
            Place::File(file, index) => {
                let data = fs::read(file).map_err(|e| {
                    Error::value(format!("no font could be read at {}: {e}", file.display()))
                })?;
                // It is kept until the program ends, as the built-in ones are: there are as many as somebody names.
                (&*data.leak(), *index, Some(file.clone()))
            }
        };
        let wrong = |what: &str| {
            let name = file.as_ref().map(|f| f.display().to_string());
            let name = name.unwrap_or_else(|| "this".into());
            Error::value(format!("{name} is not a font that vizers reads: {what}"))
        };
        let outlines = FontRef::from_index(data, index).map_err(|e| wrong(&e.to_string()))?;
        let shaping =
            Shaping::new(data, index).ok_or_else(|| wrong("its letters can't be found"))?;
        let about = system::about(&outlines).ok_or_else(|| wrong("it has no name"))?;
        let head = outlines.head().map_err(|e| wrong(&e.to_string()))?;
        let metrics = outlines.metrics(Size::new(1.0), LocationRef::default());
        let cap = metrics.cap_height.filter(|h| *h > 0.0);
        let face: &'static Self = Box::leak(Box::new(Self {
            number: all.len() as u32,
            about,
            cap: cap.map_or(0.7, f64::from),
            fixed: metrics.is_monospace,
            per_em: f64::from(head.units_per_em()),
            file,
            data,
            index,
            shaping,
            outlines,
        }));
        all.push((at.clone(), face));
        Ok(face)
    }
}

/// What a font is like as a whole, in its own units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measures {
    /// How many of its units are one size of the letters.
    pub per_em: f64,
    /// How far its letters go over the line and under it, which is less than zero.
    pub ascent: f64,
    pub descent: f64,
    /// From one line to the next.
    pub line: f64,
    /// The widest letter, with the room around it.
    pub widest: f64,
    /// What holds all letters: left, bottom, right and top.
    pub bounds: [f64; 4],
    /// The middle of the line under words, and how thick it is.
    pub underline: [f64; 2],
}

/// What is in a font, for those who look at the font itself.
impl Face {
    /// How many letters and signs it has.
    pub fn count(&self) -> u32 {
        self.outlines.maxp().map_or(0, |m| m.num_glyphs().into())
    }

    /// How many named forms it has, such as its weights, if it is one that changes its form.
    pub fn instances(&self) -> usize {
        self.outlines.named_instances().len()
    }

    /// Which character is which glyph.
    pub fn letters(&self) -> Vec<(u32, u32)> {
        let all = self.outlines.charmap().mappings();
        let mut all: Vec<(u32, u32)> = all.map(|(c, g)| (c, g.to_u32())).collect();
        all.sort_unstable();
        all
    }

    /// The name that the font has for a glyph, or one that it gets by its number.
    pub fn glyph_name(&self, glyph: u32) -> Option<String> {
        let name = self.outlines.glyph_names().get(GlyphId::new(glyph))?;
        Some(name.to_string())
    }

    /// How wide a glyph is, in units of the font.
    pub fn advance(&self, glyph: u32) -> f64 {
        let metrics = (self.outlines).glyph_metrics(Size::unscaled(), LocationRef::default());
        f64::from(metrics.advance_width(GlyphId::new(glyph)).unwrap_or(0.0))
    }

    /// The outline of a glyph in units of the font, with `y` up.
    pub fn outline(&self, glyph: u32) -> Path {
        let mut path = Path::new();
        let origin = Point::default();
        draw(
            &self.outlines,
            GlyphId::new(glyph),
            self.per_em,
            origin,
            &mut path,
        );
        path.map(|p| Point::new(p.x, -p.y))
    }

    /// How much closer two glyphs stand than each has room, in units of the font, by its `kern` table.
    pub fn kerning(&self, left: u32, right: u32) -> Option<i32> {
        let table = self.outlines.kern().ok()?;
        let (left, right) = (GlyphId::new(left), GlyphId::new(right));
        let pairs = table.subtables().flatten();
        let mut pairs = pairs.filter(|t| t.is_horizontal() && !t.is_cross_stream());
        pairs.find_map(|t| match t.kind().ok()? {
            SubtableKind::Format0(t) => t.kerning(left, right),
            SubtableKind::Format2(t) => t.kerning(left, right),
            SubtableKind::Format3(t) => t.kerning(left, right),
            SubtableKind::Format1(_) => None,
        })
    }

    /// Whether it says how much closer some letters stand.
    pub fn is_kerned(&self) -> bool {
        self.outlines.kern().is_ok() || self.outlines.gpos().is_ok()
    }

    pub fn measures(&self) -> Measures {
        let all = (self.outlines).metrics(Size::unscaled(), LocationRef::default());
        let (ascent, descent) = (f64::from(all.ascent), f64::from(all.descent));
        let bounds = all.bounds.unwrap_or_default();
        let under = all.underline.unwrap_or_default();
        Measures {
            per_em: self.per_em,
            ascent,
            descent,
            line: ascent - descent + f64::from(all.leading),
            widest: all.max_width.map_or(0.0, f64::from),
            bounds: [bounds.x_min, bounds.y_min, bounds.x_max, bounds.y_max].map(f64::from),
            underline: [under.offset, under.thickness].map(f64::from),
        }
    }
}

/// Where a font is: in the program, or in a file, where it may be one of several.
#[derive(Clone, PartialEq)]
enum Place {
    Program(&'static [u8]),
    File(PathBuf, u32),
}

/// A cut of a font before it is read.
#[derive(Clone)]
struct Source {
    weight: Weight,
    italic: bool,
    at: Place,
}

/// The fonts of one name.
#[derive(Clone)]
struct Group {
    name: String,
    cuts: Vec<Source>,
}

impl Group {
    /// The cut that is nearest to what is asked for. An upright one in place of an italic is further off than any weight.
    fn nearest(&self, weight: Weight, italic: bool) -> Option<&'static Face> {
        let off = |s: &&Source| {
            let (have, want) = (i32::from(s.weight.0), i32::from(weight.0));
            // Of two that are as far, a bold word takes the heavier, and others the lighter.
            let wrong_way = (have > want) != weight.is_bold();
            (s.italic != italic, (have - want).abs(), wrong_way)
        };
        let mut cuts: Vec<&Source> = self.cuts.iter().collect();
        cuts.sort_by_key(off);
        cuts.into_iter().find_map(|cut| Face::open(&cut.at).ok())
    }

    fn is(&self, other: &Self) -> bool {
        let same = |(a, b): (&Source, &Source)| a.at == b.at;
        self.cuts.len() == other.cuts.len() && self.cuts.iter().zip(&other.cuts).all(same)
    }
}

fn built_in() -> [Group; 3] {
    let group = |name: &str, bold: Weight, files: [&'static [u8]; 4]| {
        let of = |i: usize| Source {
            weight: if i % 2 == 1 { bold } else { Weight::Regular },
            italic: i > 1,
            at: Place::Program(files[i]),
        };
        let cuts = (0..4).map(of).collect();
        let name = name.into();
        Group { name, cuts }
    };
    [
        group(
            "Inter",
            Weight::SemiBold,
            [
                include_bytes!("../../fonts/Inter-Regular.otf"),
                include_bytes!("../../fonts/Inter-SemiBold.otf"),
                include_bytes!("../../fonts/Inter-Italic.otf"),
                include_bytes!("../../fonts/Inter-SemiBoldItalic.otf"),
            ],
        ),
        group(
            "STIX Two Text",
            Weight::Bold,
            [
                include_bytes!("../../fonts/STIXTwoText-Regular.ttf"),
                include_bytes!("../../fonts/STIXTwoText-Bold.ttf"),
                include_bytes!("../../fonts/STIXTwoText-Italic.ttf"),
                include_bytes!("../../fonts/STIXTwoText-BoldItalic.ttf"),
            ],
        ),
        group(
            "JetBrains Mono",
            Weight::Bold,
            [
                include_bytes!("../../fonts/JetBrainsMono-Regular.ttf"),
                include_bytes!("../../fonts/JetBrainsMono-Bold.ttf"),
                include_bytes!("../../fonts/JetBrainsMono-Italic.ttf"),
                include_bytes!("../../fonts/JetBrainsMono-BoldItalic.ttf"),
            ],
        ),
    ]
}

/// The fonts that words are in: each letter is of the first that has it, and what none has is of Inter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Family(u32);

/// A family as the groups that it tries.
type Groups = &'static [Group];

/// Families by their numbers.
static FAMILIES: Mutex<Vec<Groups>> = Mutex::new(Vec::new());

/// The fonts that were read from files that somebody named.
static OWN: Mutex<Vec<Listed>> = Mutex::new(Vec::new());

fn plain(name: &str) -> String {
    name.trim().to_lowercase().split([' ', '-', '_']).collect()
}

/// The number of a built-in font that a name leads to.
fn stands_for(name: &str) -> Option<usize> {
    Some(match plain(name).as_str() {
        "inter" | "sansserif" | "sans" | "dejavusans" | "bitstreamverasans" => 0,
        "stixtwotext" | "serif" | "dejavuserif" | "bitstreamveraserif" | "stixgeneral" => 1,
        "jetbrainsmono" | "monospace" | "mono" | "dejavusansmono" | "bitstreamverasansmono" => 2,
        _ => return None,
    })
}

fn find(name: &str) -> Option<Group> {
    if let Some(i) = stands_for(name) {
        return built_in().into_iter().nth(i);
    }
    // What is written by hand, and what is for posters. They are as different as the computers are.
    let some: &[&str] = match plain(name).as_str() {
        "cursive" => &[
            "Apple Chancery",
            "Comic Neue",
            "Comic Sans MS",
            "Segoe Script",
            "Z003",
        ],
        "fantasy" => &["Chalkduster", "Papyrus", "Impact", "Western", "xkcd script"],
        _ => &[],
    };
    if let Some(group) = some.iter().find_map(|name| find(name)) {
        return Some(group);
    }
    let asked = plain(name);
    let own = OWN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let of_name = |all: &[Listed]| -> Vec<Listed> {
        let found = all.iter().filter(|f| plain(&f.about.family) == asked);
        found.cloned().collect()
    };
    let mut found = of_name(&own);
    if found.is_empty() {
        found = of_name(system::fonts());
    }
    Some(Group {
        name: found.first()?.about.family.clone(),
        cuts: found.iter().map(Source::from).collect(),
    })
}

impl From<&Listed> for Source {
    fn from(font: &Listed) -> Self {
        Self {
            weight: font.about.weight,
            italic: font.about.italic,
            at: Place::File(font.file.clone(), font.index),
        }
    }
}

impl Family {
    /// The font of charts that name none: Inter, unless a style has another one for this. See
    /// [`Fonts::general`](crate::Fonts::general).
    pub const SANS: Self = Self(0);
    /// One with serifs, as in a scientific paper: STIX Two Text, unless a style has another.
    pub const SERIF: Self = Self(1);
    /// One whose letters are all as wide: JetBrains Mono, unless a style has another.
    pub const MONO: Self = Self(2);

    /// A font by its name: `sans-serif`, `serif` and `monospace` are built in, and the names of matplotlib's own fonts lead to
    /// them. Others are those that [`read`](Self::read) was given, or of the computer.
    pub fn named(name: &str) -> Result<Self> {
        Self::of(&[name])
    }

    /// The first of these names that there is a font for, with the others for letters that it lacks.
    pub fn of<S: AsRef<str>>(names: &[S]) -> Result<Self> {
        if let [name] = names {
            match plain(name.as_ref()).as_str() {
                "sansserif" | "sans" => return Ok(Self::SANS),
                "serif" => return Ok(Self::SERIF),
                "monospace" | "mono" => return Ok(Self::MONO),
                _ => {}
            }
        }
        let mut groups: Vec<Group> = Vec::new();
        for group in names.iter().filter_map(|name| find(name.as_ref())) {
            if !groups.iter().any(|other| other.is(&group)) {
                groups.push(group);
            }
        }
        if groups.is_empty() {
            let names: Vec<String> = names.iter().map(|n| format!("{:?}", n.as_ref())).collect();
            return Err(Error::NoFont(format!(
                "there is no font {} on this computer: take 'sans-serif', 'serif' or 'monospace', or read one from a file",
                names.join(" or ")
            )));
        }
        Ok(Self::kept(groups))
    }

    /// The first of these names that there is a font for, and no other.
    pub fn first<S: AsRef<str>>(names: &[S]) -> Result<Self> {
        let group = names.iter().find_map(|name| find(name.as_ref()));
        group.map_or_else(|| Self::of(names), |group| Ok(Self::kept(vec![group])))
    }

    /// Which of the general ones it is, if it is one.
    pub(crate) fn general(self) -> Option<usize> {
        (self.0 < 3).then_some(self.0 as usize)
    }

    /// A font from a file, TrueType or OpenType. From now on its name leads to it too, and to other cuts of it that were read.
    pub fn read(file: impl AsRef<File>) -> Result<Self> {
        let font = Listed {
            file: file.as_ref().into(),
            index: 0,
            about: Face::open(&Place::File(file.as_ref().into(), 0))?
                .about
                .clone(),
        };
        let group = Group {
            name: font.about.family.clone(),
            cuts: vec![Source::from(&font)],
        };
        let mut own = OWN.lock().unwrap_or_else(|e| e.into_inner());
        if !own.iter().any(|f| f.file == font.file) {
            own.push(font);
        }
        Ok(Self::kept(vec![group]))
    }

    /// All fonts that there are: the built-in ones, which have no file, those that were read, and those of the computer.
    pub fn all() -> Vec<(About, Option<PathBuf>)> {
        let built_in = built_in().into_iter().flat_map(|g| g.cuts);
        let built_in =
            built_in.filter_map(|cut| Some((Face::open(&cut.at).ok()?.about.clone(), None)));
        let own = OWN.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let others = own.iter().chain(system::fonts());
        built_in
            .chain(others.map(|f| (f.about.clone(), Some(f.file.clone()))))
            .collect()
    }

    /// The fonts that it tries, by their names.
    pub fn names(self) -> Vec<&'static str> {
        self.groups().iter().map(|g| g.name.as_str()).collect()
    }

    /// The font that words in this weight and slant have.
    pub fn face(self, weight: Weight, italic: bool) -> &'static Face {
        self.faces(weight, italic)[0]
    }

    /// The same, and after it those that have the letters it lacks.
    pub(super) fn faces(self, weight: Weight, italic: bool) -> Vec<&'static Face> {
        let inter = Self::SANS.groups().first();
        let groups = self.groups().iter().chain(inter);
        let mut faces: Vec<&'static Face> = Vec::new();
        for face in groups.filter_map(|g| g.nearest(weight, italic)) {
            if !faces.contains(&face) {
                faces.push(face);
            }
        }
        faces
    }

    fn groups(self) -> Groups {
        let all = known();
        all.get(self.0 as usize).copied().unwrap_or(all[0])
    }

    fn kept(groups: Vec<Group>) -> Self {
        let mut all = known();
        let same = |have: &Groups| {
            have.len() == groups.len() && have.iter().zip(&groups).all(|(a, b)| a.is(b))
        };
        // The general ones are others than those that they stand for, since a style can change them.
        let at = all.iter().skip(3).position(same).unwrap_or_else(|| {
            all.push(groups.leak());
            all.len() - 4
        });
        Self(at as u32 + 3)
    }
}

fn known() -> MutexGuard<'static, Vec<Groups>> {
    let mut all = FAMILIES.lock().unwrap_or_else(|e| e.into_inner());
    if all.is_empty() {
        all.extend(built_in().map(|group| &*vec![group].leak()));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("fonts")
            .join(name)
    }

    #[test]
    fn names_lead_to_the_built_in_fonts() {
        let name = |f: Family| f.face(Weight::Regular, false).about.family.clone();
        assert_eq!(name(Family::SANS), "Inter");
        assert_eq!(
            name(Family::named("DejaVu Serif").unwrap()),
            "STIX Two Text"
        );
        assert_eq!(name(Family::named("monospace").unwrap()), "JetBrains Mono");
        // A style can change what `serif` is, and not what STIX Two Text is.
        assert_eq!(Family::named("serif").unwrap(), Family::SERIF);
        assert_ne!(Family::named("STIX Two Text").unwrap(), Family::SERIF);
        assert!(matches!(
            Family::named("Nobody has this"),
            Err(Error::NoFont(_))
        ));
    }

    #[test]
    fn the_nearest_cut_is_taken() {
        let of = |weight, italic| {
            let about = &Family::SERIF.face(weight, italic).about;
            (about.weight.0, about.italic)
        };
        assert_eq!(of(Weight::SemiBold, false), (700, false));
        assert_eq!(of(Weight::Medium, true), (400, true));
        // The upright bold is no stand-in for an italic.
        let one = Family::read(file("JetBrainsMono-Italic.ttf")).unwrap();
        assert!(one.face(Weight::Bold, false).about.italic);
    }

    #[test]
    fn a_file_is_read_once_and_known_by_its_name() {
        let path = file("JetBrainsMono-Bold.ttf");
        let (a, b) = (Family::read(&path).unwrap(), Family::read(&path).unwrap());
        assert_eq!(a, b);
        assert!(a.face(Weight::Regular, false).fixed);
        assert!(Family::read(file("OFL.txt")).is_err());
        assert!(Family::read(file("none.ttf")).is_err());
    }

    #[test]
    fn a_letter_comes_from_the_first_font_that_has_it() {
        // STIX Two Text has no hryvnia.
        let faces = Family::SERIF.faces(Weight::Regular, false);
        assert!(!faces[0].has('₴') && faces[1].has('₴'));
        let cut = Family::SERIF.cut(Weight::Regular);
        let line = crate::text::line("5 ₴", 10.0, cut);
        let names: Vec<&str> = (line.spelled.letters.iter())
            .map(|l| l.face.about.family.as_str())
            .collect();
        assert_eq!(names, ["STIX Two Text", "Inter"]);
    }
}
