//! PDF: shapes as paths, and words as letters of an embedded font, which can be selected, searched and copied.

use std::collections::BTreeMap;
use std::io::Write as _;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pdf_writer::types::{
    ActionType, AnnotationType, CidFontType, FontFlags, LineCapStyle, LineJoinStyle, SystemInfo,
    TextRenderingMode, UnicodeCmap,
};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, GlyphId, MetadataProvider, Tag};
use subsetter::GlyphRemapper;

use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Step};
use crate::scene::{Cap, Clip, Join, Picture, SHARP, Scene, Shape, Stroke};
use crate::text::{Face, Letters};
use crate::transform::Affine;

/// From how many copies on a path is written once and placed many times.
const MANY: usize = 4;

const IDENTITY: SystemInfo = SystemInfo {
    registry: Str(b"Adobe"),
    ordering: Str(b"Identity"),
    supplement: 0,
};

/// A font as far as it is used: which letters, and what each stands for.
#[derive(Default)]
struct Used {
    glyphs: GlyphRemapper,
    words: BTreeMap<u16, String>,
}

impl Used {
    /// A letter that nobody writes, from the end of the font, to mean something that the font lacks.
    fn stand_in(&mut self, words: &str, count: u32) -> u16 {
        let last = count.saturating_sub(1) as u16;
        let ids = (0..=last).rev();
        let mut free = ids.filter(|id| self.words.get(id).is_none_or(|w| w == words));
        free.next().unwrap_or(0)
    }
}

/// A file while it is written. Its pages share what they have in common.
struct Book {
    pdf: Pdf,
    last: i32,
    fonts: BTreeMap<u32, (&'static Face, Ref, Used)>,
    /// The transparencies of fills and strokes.
    fades: BTreeMap<(u8, u8), Ref>,
    /// Pictures, and paths that stand at many places.
    things: Vec<Ref>,
}

/// A thousandth of a point is finer than any printer.
fn n(v: f64) -> f32 {
    ((v * 1000.0).round() / 1000.0) as f32
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut out = ZlibEncoder::new(Vec::new(), Compression::default());
    // Writing into memory can't fail.
    let _ = out.write_all(data);
    out.finish().unwrap_or_default()
}

fn trace(path: &Path, by: Point, out: &mut Content) {
    let mut pen = Point::default();
    let p = |p: Point| (n(p.x + by.x), n(p.y + by.y));
    for step in &path.0 {
        match *step {
            Step::Move(a) => {
                out.move_to(p(a).0, p(a).1);
                pen = a;
            }
            Step::Line(a) => {
                out.line_to(p(a).0, p(a).1);
                pen = a;
            }
            Step::Quad(..) | Step::Cubic(..) => {
                let (a, b, c) = step.as_cubic(pen).unwrap_or((pen, pen, pen));
                let ((ax, ay), (bx, by), (cx, cy)) = (p(a), p(b), p(c));
                out.cubic_to(ax, ay, bx, by, cx, cy);
                pen = c;
            }
            Step::Close => {
                out.close_path();
            }
        }
    }
}

fn font_name(face: &Face) -> String {
    format!("F{}", face.number())
}

fn rgb(c: Color) -> (f32, f32, f32) {
    let part = |v: u8| ((f64::from(v) / 255.0 * 1e4).round() / 1e4) as f32;
    (part(c.r), part(c.g), part(c.b))
}

fn pen(stroke: &Stroke, out: &mut Content) {
    let (r, g, b) = rgb(stroke.color);
    out.set_stroke_rgb(r, g, b);
    out.set_line_width(n(stroke.width));
    // The first of each is what a page begins with.
    match stroke.cap() {
        Cap::Butt => &mut *out,
        Cap::Round => out.set_line_cap(LineCapStyle::RoundCap),
        Cap::Projecting => out.set_line_cap(LineCapStyle::ProjectingSquareCap),
    };
    match stroke.join() {
        Join::Miter if stroke.sharpest() == SHARP => &mut *out,
        Join::Miter => out.set_miter_limit(n(stroke.sharpest())),
        Join::Round => out.set_line_join(LineJoinStyle::RoundJoin),
        Join::Bevel => out.set_line_join(LineJoinStyle::BevelJoin),
    };
    if !stroke.dash.is_empty() {
        out.set_dash_pattern(stroke.dash.iter().map(|d| n(*d)), 0.0);
    }
}

/// Fills and strokes the path that was traced.
fn paint(fill: bool, stroke: bool, out: &mut Content) {
    match (fill, stroke) {
        (true, true) => out.fill_nonzero_and_stroke(),
        (true, false) => out.fill_nonzero(),
        (false, true) => out.stroke(),
        (false, false) => out.end_path(),
    };
}

impl Book {
    fn id(&mut self) -> Ref {
        self.last += 1;
        Ref::new(self.last)
    }

    fn fade(&mut self, fill: u8, stroke: u8, out: &mut Content) {
        if (fill, stroke) == (255, 255) {
            return;
        }
        if !self.fades.contains_key(&(fill, stroke)) {
            let id = self.id();
            let part = |a: u8| ((f64::from(a) / 255.0 * 1e4).round() / 1e4) as f32;
            let mut state = self.pdf.ext_graphics(id);
            state.non_stroking_alpha(part(fill));
            state.stroking_alpha(part(stroke));
            state.finish();
            self.fades.insert((fill, stroke), id);
        }
        out.set_parameters(Name(format!("A{fill}_{stroke}").as_bytes()));
    }

    fn write(&mut self, letters: &Letters, out: &mut Content) {
        let id = match self.fonts.get(&letters.face.number()) {
            Some(font) => font.1,
            None => self.id(),
        };
        let used = &mut self
            .fonts
            .entry(letters.face.number())
            .or_insert_with(|| (letters.face, id, Used::default()))
            .2;
        let font = &letters.face.outlines;
        let metrics = font.glyph_metrics(Size::new(1.0), LocationRef::default());
        let (sin, cos) = letters.turn.to_radians().sin_cos();
        out.begin_text();
        out.set_font(Name(font_name(letters.face).as_bytes()), n(letters.size));
        out.set_text_rendering_mode(if letters.hidden {
            TextRenderingMode::Invisible
        } else {
            TextRenderingMode::Fill
        });
        // Letters at one height are one line. Kerning is what lies between them beyond their own widths.
        let mut lines = letters
            .glyphs
            .chunk_by(|a, b| (a.at.y - b.at.y).abs() < 1e-6);
        for line in &mut lines {
            let start = line[0].at;
            let x = letters.at.x + start.x * cos + start.y * sin;
            let y = letters.at.y - start.x * sin + start.y * cos;
            // The page has `y` down, and letters stand upright on it all the same.
            out.set_text_matrix([
                cos as f32,
                -sin as f32,
                -sin as f32,
                -cos as f32,
                n(x),
                n(y),
            ]);
            let mut show = out.show_positioned();
            let mut items = show.items();
            let mut pen = start.x;
            let mut codes: Vec<u8> = Vec::new();
            for glyph in line {
                let gap = (glyph.at.x - pen) / letters.size * 1000.0;
                if gap.abs() > 0.5 {
                    if !codes.is_empty() {
                        items.show(Str(&codes));
                        codes.clear();
                    }
                    items.adjust(-gap.round() as f32);
                }
                let words = letters.words.get(glyph.of.clone()).unwrap_or_default();
                // What the font lacks has no letter that could mean it. One that is not seen can have any.
                let id = if letters.hidden && glyph.id == 0 {
                    used.stand_in(words, metrics.glyph_count())
                } else {
                    glyph.id
                };
                codes.extend(used.glyphs.remap(id).to_be_bytes());
                if !words.is_empty() {
                    used.words.entry(id).or_insert_with(|| words.to_string());
                }
                let wide = metrics
                    .advance_width(GlyphId::new(glyph.id.into()))
                    .unwrap_or(0.0);
                pen = glyph.at.x + f64::from(wide) * letters.size;
            }
            if !codes.is_empty() {
                items.show(Str(&codes));
            }
        }
        out.end_text();
    }

    fn picture(&mut self, picture: &Picture, out: &mut Content) {
        let image = &picture.image;
        let (width, height) = (image.width as i32, image.height as i32);
        let pixels = image.pixels.as_chunks::<4>().0;
        let clear = pixels.iter().any(|p| p[3] < 255);
        let mask = clear.then(|| {
            let id = self.id();
            let data = deflate(&pixels.iter().map(|p| p[3]).collect::<Vec<u8>>());
            let mut mask = self.pdf.image_xobject(id, &data);
            mask.filter(Filter::FlateDecode);
            mask.width(width).height(height);
            mask.color_space().device_gray();
            mask.bits_per_component(8).interpolate(picture.smooth);
            id
        });
        let id = self.id();
        let data = deflate(
            &pixels
                .iter()
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect::<Vec<u8>>(),
        );
        let mut written = self.pdf.image_xobject(id, &data);
        written.filter(Filter::FlateDecode);
        written.width(width).height(height);
        written.color_space().device_rgb();
        written.bits_per_component(8).interpolate(picture.smooth);
        if let Some(mask) = mask {
            written.s_mask(mask);
        }
        written.finish();
        // An image of a PDF has its first row on top of a square whose `y` goes up.
        let up = Affine([1.0, 0.0, 0.0, -1.0, 0.0, 1.0]);
        out.transform(up.then(picture.place()).0.map(n));
        out.x_object(Name(format!("X{}", self.things.len()).as_bytes()));
        self.things.push(id);
    }

    /// Writes a path once, to be painted in the colours that are set where it is placed.
    fn mark(&mut self, path: &Path, fill: bool, stroke: Option<&Stroke>) -> String {
        let mut inner = Content::new();
        trace(path, Point::default(), &mut inner);
        paint(fill, stroke.is_some(), &mut inner);
        let reach = path.bounds().unwrap_or_default();
        // A sharp corner of a line goes beyond it.
        let edge = stroke.map_or(0.0, |s| 2.0 * s.width) + 0.1;
        let id = self.id();
        let data = deflate(&inner.finish());
        let mut form = self.pdf.form_xobject(id, &data);
        form.filter(Filter::FlateDecode);
        form.bbox(Rect::new(
            n(reach.x - edge),
            n(reach.y - edge),
            n(reach.right() + edge),
            n(reach.bottom() + edge),
        ));
        form.finish();
        self.things.push(id);
        format!("X{}", self.things.len() - 1)
    }

    fn shape(&mut self, shape: &Shape, out: &mut Content) {
        let stroke = shape
            .stroke
            .as_ref()
            .filter(|s| s.width > 0.0 && s.color.a > 0);
        let fill = shape.fill.filter(|c| c.a > 0);
        if shape.picture.is_none()
            && (shape.path.is_empty() || shape.at.is_empty() || (fill, stroke) == (None, None))
        {
            return;
        }
        out.save_state();
        if let Some(clip) = &shape.clip {
            if let Clip::Rect(c) = clip {
                out.rect(n(c.x), n(c.y), n(c.w), n(c.h));
                out.clip_nonzero().end_path();
            } else {
                for path in clip.paths() {
                    trace(&path, Point::default(), out);
                    // Even and odd, so that a ring has its hole.
                    out.clip_nonzero().end_path();
                }
            }
        }
        if let Some(picture) = &shape.picture {
            self.picture(picture, out);
            out.restore_state();
            return;
        }
        self.fade(
            fill.map_or(255, |c| c.a),
            stroke.map_or(255, |s| s.color.a),
            out,
        );
        if let Some(c) = fill {
            let (r, g, b) = rgb(c);
            out.set_fill_rgb(r, g, b);
        }
        if let Some(stroke) = stroke {
            pen(stroke, out);
        }
        if let (false, None, [at]) = (shape.spelled.is_empty(), stroke, &shape.at[..]) {
            if !shape.spelled.rest.is_empty() {
                trace(&shape.spelled.rest, *at, out);
                out.fill_nonzero();
            }
            for letters in &shape.spelled.letters {
                self.write(&letters.moved(1.0, 0.0, *at), out);
            }
        } else if shape.at.len() > MANY {
            let name = self.mark(&shape.path, fill.is_some(), stroke);
            let mut pen = Point::default();
            for at in &shape.at {
                // From one place to the next, so that nothing has to be taken back.
                let (x, y) = (n(at.x), n(at.y));
                out.transform([
                    1.0,
                    0.0,
                    0.0,
                    1.0,
                    n(f64::from(x) - pen.x),
                    n(f64::from(y) - pen.y),
                ]);
                out.x_object(Name(name.as_bytes()));
                pen = Point::new(x.into(), y.into());
            }
        } else {
            for at in &shape.at {
                trace(&shape.path, *at, out);
                paint(fill.is_some(), stroke.is_some(), out);
            }
        }
        out.restore_state();
    }

    fn page(&mut self, scene: &Scene) -> Ref {
        let mut out = Content::new();
        out.save_state();
        // `y` down, as everywhere else.
        out.transform([1.0, 0.0, 0.0, -1.0, 0.0, n(scene.height)]);
        out.set_miter_limit(4.0);
        if let Some(c) = scene.background.filter(|c| c.a > 0) {
            out.save_state();
            self.fade(c.a, 255, &mut out);
            let (r, g, b) = rgb(c);
            out.set_fill_rgb(r, g, b);
            out.rect(0.0, 0.0, n(scene.width), n(scene.height))
                .fill_nonzero();
            out.restore_state();
        }
        for shape in &scene.shapes {
            self.shape(shape, &mut out);
        }
        out.restore_state();
        let id = self.id();
        let data = deflate(&out.finish());
        self.pdf.stream(id, &data).filter(Filter::FlateDecode);
        id
    }

    /// Embeds the letters that were used of a font.
    fn font(&mut self, face: &Face, id: Ref, used: &Used) -> Result<()> {
        let wrong = |what: &str| {
            let name = &face.about.name;
            Error::value(format!("the font {name} can't be embedded: {what}"))
        };
        let font = &face.outlines;
        let small = subsetter::subset(face.data, face.index, &used.glyphs)
            .map_err(|e| wrong(&e.to_string()))?;
        // OpenType has its outlines in a table that stands alone, and TrueType needs the whole file.
        let parts = FontRef::new(&small).map_err(|e| wrong(&e.to_string()))?;
        let outlines = parts.table_data(Tag::new(b"CFF "));
        let (kind, program) = match &outlines {
            Some(table) => (CidFontType::Type0, table.as_bytes()),
            None => (CidFontType::Type2, &small[..]),
        };
        // A subset has six letters before its name, which should tell it from others of the same font.
        let sum = used.glyphs.remapped_gids().fold(7_u32, |sum, g| {
            sum.wrapping_mul(31).wrapping_add(u32::from(g))
        });
        let tag: String = (0..6)
            .map(|i| char::from(b'A' + (sum / 26_u32.pow(i) % 26) as u8))
            .collect();
        let name = format!("{tag}+{}", face.about.name);
        let full = format!("{name}-Identity-H");
        let [cid, descriptor, words, file] = [(); 4].map(|()| self.id());

        self.pdf
            .type0_font(id)
            .base_font(Name(full.as_bytes()))
            .encoding_predefined(Name(b"Identity-H"))
            .descendant_font(cid)
            .to_unicode(words);

        let em = font.glyph_metrics(Size::new(1000.0), LocationRef::default());
        let mut inner = self.pdf.cid_font(cid);
        inner
            .subtype(kind)
            .base_font(Name(name.as_bytes()))
            .system_info(IDENTITY)
            .font_descriptor(descriptor)
            .default_width(0.0);
        if kind == CidFontType::Type2 {
            inner.cid_to_gid_map_predefined(Name(b"Identity"));
        }
        let widths = used
            .glyphs
            .remapped_gids()
            .map(|g| em.advance_width(GlyphId::new(g.into())).unwrap_or(0.0));
        inner.widths().consecutive(0, widths);
        inner.finish();

        let all = font.metrics(Size::new(1000.0), LocationRef::default());
        let reach = all.bounds.unwrap_or_default();
        let mut about = self.pdf.font_descriptor(descriptor);
        about
            .name(Name(name.as_bytes()))
            .flags(FontFlags::SYMBOLIC)
            .bbox(Rect::new(
                reach.x_min,
                reach.y_min,
                reach.x_max,
                reach.y_max,
            ))
            .italic_angle(if face.about.italic { -9.4 } else { 0.0 })
            .ascent(all.ascent)
            .descent(all.descent)
            .cap_height((face.cap * 1000.0) as f32)
            .stem_v(if face.about.weight.is_bold() {
                130.0
            } else {
                90.0
            });
        match kind {
            CidFontType::Type0 => about.font_file3(file),
            CidFontType::Type2 => about.font_file2(file),
        };
        about.finish();

        let mut map = UnicodeCmap::new(Name(b"Custom"), IDENTITY);
        for (glyph, words) in &used.words {
            if let Some(new) = used.glyphs.get(*glyph) {
                map.pair_with_multiple(new, words.chars());
            }
        }
        let data = deflate(&map.finish());
        self.pdf.cmap(words, &data).filter(Filter::FlateDecode);

        let data = deflate(program);
        let mut stream = self.pdf.stream(file, &data);
        stream.filter(Filter::FlateDecode);
        match kind {
            CidFontType::Type0 => stream.pair(Name(b"Subtype"), Name(b"CIDFontType0C")),
            CidFontType::Type2 => stream.pair(Name(b"Length1"), program.len() as i32),
        };
        Ok(())
    }
}

/// A PDF with a page for each scene, and what it says of itself: `Title`, `Author`, `Subject`, `Keywords`, `Creator` and
/// `Producer`. No date is written, so the same figure is always the same file.
pub fn pdf(pages: &[Scene], info: &[(String, String)]) -> Result<Vec<u8>> {
    if pages.is_empty() {
        return Err(Error::value("a PDF needs at least one page"));
    }
    let mut book = Book {
        pdf: Pdf::new(),
        last: 0,
        fonts: BTreeMap::new(),
        fades: BTreeMap::new(),
        things: Vec::new(),
    };
    let [catalog, tree, about] = [(); 3].map(|()| book.id());
    let contents: Vec<Ref> = pages.iter().map(|scene| book.page(scene)).collect();
    let fonts = std::mem::take(&mut book.fonts);
    for (face, id, used) in fonts.values() {
        book.font(face, *id, used)?;
    }
    let ids: Vec<Ref> = pages.iter().map(|_| book.id()).collect();
    book.pdf.catalog(catalog).pages(tree);
    book.pdf
        .pages(tree)
        .kids(ids.iter().copied())
        .count(ids.len() as i32);
    for ((id, contents), scene) in ids.iter().zip(contents).zip(pages) {
        let linked = scene
            .shapes
            .iter()
            .filter_map(|s| Some((s, s.link.as_ref()?)));
        let mut links = Vec::new();
        for (at, link) in linked.filter_map(|(s, l)| Some((s.bounds()?, l))) {
            links.push(book.id());
            let mut note = book.pdf.annotation(links[links.len() - 1]);
            let (low, high) = (scene.height - at.bottom(), scene.height - at.y);
            note.subtype(AnnotationType::Link)
                .rect(Rect::new(n(at.x), n(low), n(at.right()), n(high)))
                .border(0.0, 0.0, 0.0, None);
            note.action()
                .action_type(ActionType::Uri)
                .uri(Str(link.as_bytes()));
        }
        let mut page = book.pdf.page(*id);
        page.parent(tree)
            .media_box(Rect::new(0.0, 0.0, n(scene.width), n(scene.height)))
            .contents(contents);
        page.annotations(links);
        // Colours are mixed as in the pictures, and not as the printer would.
        page.group()
            .transparency()
            .isolated(true)
            .color_space()
            .device_rgb();
        let mut resources = page.resources();
        let mut list = resources.fonts();
        for (face, id, _) in fonts.values() {
            list.pair(Name(font_name(face).as_bytes()), *id);
        }
        list.finish();
        let mut list = resources.ext_g_states();
        for ((fill, stroke), id) in &book.fades {
            list.pair(Name(format!("A{fill}_{stroke}").as_bytes()), *id);
        }
        list.finish();
        let mut list = resources.x_objects();
        for (i, id) in book.things.iter().enumerate() {
            list.pair(Name(format!("X{i}").as_bytes()), *id);
        }
    }
    let mut document = book.pdf.document_info(about);
    document.creator(TextStr("vizers"));
    for (key, words) in info {
        let words = TextStr(words);
        match key.as_str() {
            "Title" => document.title(words),
            "Author" => document.author(words),
            "Subject" => document.subject(words),
            "Keywords" => document.keywords(words),
            "Producer" => document.producer(words),
            "Creator" => document.pair(Name(b"Creator"), words),
            _ => {
                return Err(Error::value(format!(
                    "a PDF has no {key:?}: take Title, Author, Subject, Keywords, Creator or Producer"
                )));
            }
        };
    }
    document.finish();
    Ok(book.pdf.finish())
}
