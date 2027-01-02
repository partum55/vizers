//! What files of fonts say of themselves, and the fonts that the computer has. They are looked for once, and only when somebody
//! names a font that is not built in.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use skrifa::raw::tables::cmap::Cmap;
use skrifa::raw::tables::name::Name;
use skrifa::raw::tables::os2::{Os2, SelectionFlags};
use skrifa::raw::types::NameId;
use skrifa::raw::{FontRead, TableProvider};
use skrifa::{FontRef, MetadataProvider};

use super::Weight;

/// What a font is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    /// The name that other files have for it, such as `Inter-SemiBold`.
    pub name: String,
    /// What people call it, such as `Inter`.
    pub family: String,
    /// What it is within its family, such as `Bold Italic`.
    pub style: String,
    pub weight: Weight,
    pub italic: bool,
    /// How wide its letters are, in percent of the usual.
    pub width: f64,
    /// Whether its letters have serifs.
    pub serifs: bool,
}

/// A font of a file that was not read yet, which may be one of several in it.
#[derive(Clone, Debug)]
pub struct Listed {
    pub about: About,
    pub file: PathBuf,
    pub index: u32,
}

/// What a font says of itself, or `None` if it has no name.
pub fn about(font: &FontRef) -> Option<About> {
    told(&font.name().ok()?, font.os2().ok().as_ref()).map(|about| About {
        // Some old files say it nowhere but in their head.
        italic: about.italic || font.attributes().style != skrifa::attribute::Style::Normal,
        ..about
    })
}

fn told(names: &Name, os2: Option<&Os2>) -> Option<About> {
    let say = |id: NameId| -> Option<String> {
        let data = names.string_data();
        let all = names.name_record().iter().filter(|r| r.name_id() == id);
        let mut all: Vec<_> = all
            .filter(|r| r.is_unicode() || r.platform_id() == 1)
            .collect();
        // English if there is one.
        all.sort_by_key(|r| (!r.is_unicode(), !matches!(r.language_id(), 0 | 0x409)));
        let words: String = all.first()?.string(data).ok()?.chars().collect();
        (!words.trim().is_empty()).then(|| words.trim().to_string())
    };
    let family = say(NameId::TYPOGRAPHIC_FAMILY_NAME).or_else(|| say(NameId::FAMILY_NAME))?;
    let style = say(NameId::TYPOGRAPHIC_SUBFAMILY_NAME).or_else(|| say(NameId::SUBFAMILY_NAME));
    let style = style.unwrap_or_else(|| "Regular".into());
    let flags = os2.map_or(SelectionFlags::empty(), Os2::fs_selection);
    let slanted = flags.intersects(SelectionFlags::ITALIC | SelectionFlags::OBLIQUE);
    let words = style.to_lowercase();
    // The numbers of PANOSE: the second is the kind of serifs, from 11 on there are none.
    let serifs = os2.map_or([0; 2], |t| [t.panose_10()[0], t.panose_10()[1]]);
    let class = os2.map_or(0, |t| t.s_family_class() >> 8);
    let weight = os2.map_or(0, Os2::us_weight_class);
    Some(About {
        name: say(NameId::POSTSCRIPT_NAME).unwrap_or_else(|| family.replace(' ', "")),
        weight: match weight {
            100..=1000 => Weight(weight),
            _ if words.contains("bold") => Weight::Bold,
            _ => Weight::Regular,
        },
        italic: slanted || words.contains("italic") || words.contains("oblique"),
        width: os2.map_or(100.0, |t| {
            let steps = [50.0, 62.5, 75.0, 87.5, 100.0, 112.5, 125.0, 150.0, 200.0];
            let step = usize::from(t.us_width_class()).wrapping_sub(1);
            steps.get(step).copied().unwrap_or(100.0)
        }),
        serifs: match serifs {
            [2, kind @ 2..=10] => kind > 1,
            [2, kind] if kind > 10 => false,
            _ => matches!(class, 1..=5 | 7),
        },
        family,
        style,
    })
}

/// The fonts of the computer.
pub fn fonts() -> &'static [Listed] {
    static ALL: OnceLock<Vec<Listed>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut files = Vec::new();
        for folder in folders() {
            collect(&folder, 0, &mut files);
        }
        files.sort();
        files.dedup();
        let mut all: Vec<Listed> = files.iter().flat_map(|file| listed(file)).collect();
        // Of a family that has narrow cuts too, the usual ones go first.
        all.sort_by(|a, b| {
            let off = |f: &Listed| (f.about.width - 100.0).abs();
            off(a).total_cmp(&off(b))
        });
        all
    })
}

/// The fonts of the computer that have a letter: first those that are made for signs, then others without serifs.
pub fn with(c: char) -> Vec<Listed> {
    const SIGNS: [&str; 8] = [
        "Segoe UI Symbol",
        "Apple Symbols",
        "DejaVu Sans",
        "Noto Sans Symbols",
        "Noto Sans Symbols2",
        "Noto Sans Symbols 2",
        "Noto Sans CJK SC",
        "Arial Unicode MS",
    ];
    let mut found: Vec<&Listed> = fonts()
        .iter()
        .filter(|f| !f.about.italic && has(f, c).unwrap_or(false))
        .collect();
    found.sort_by_key(|f| {
        let family = f.about.family.as_str();
        let place = SIGNS.iter().position(|name| *name == family);
        // Fonts of dots, which have a letter for everything, go last.
        let dots = family.starts_with("Unifont") || family.contains("LastResort");
        (dots, place.unwrap_or(SIGNS.len()), f.about.serifs)
    });
    found.into_iter().cloned().collect()
}

/// Whether a font has a letter. Only its table of letters is read.
fn has(font: &Listed, c: char) -> Option<bool> {
    let mut file = File::open(&font.file).ok()?;
    let start = starts(&mut file).get(font.index as usize).copied()?;
    let table = table(&mut file, start, b"cmap")?;
    let letters = Cmap::read(table.as_slice().into()).ok()?;
    Some(letters.map_codepoint(c).is_some())
}

fn folders() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let home = || var("HOME").unwrap_or_default();
    if cfg!(target_os = "windows") {
        let windows = var("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
        let own = var("LOCALAPPDATA").map(|d| d.join("Microsoft\\Windows\\Fonts"));
        [windows.join("Fonts")].into_iter().chain(own).collect()
    } else if cfg!(target_os = "macos") {
        let all = ["/System/Library/Fonts", "/Library/Fonts"].map(PathBuf::from);
        all.into_iter()
            .chain([home().join("Library/Fonts")])
            .collect()
    } else {
        let all = ["/usr/share/fonts", "/usr/local/share/fonts"].map(PathBuf::from);
        let own = var("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"));
        all.into_iter()
            .chain([own.join("fonts"), home().join(".fonts")])
            .collect()
    }
}

/// How deep folders of fonts are looked through: a link may lead back to where it is.
const DEEP: usize = 8;

fn collect(folder: &Path, depth: usize, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            if depth < DEEP {
                collect(&path, depth + 1, files);
            }
        } else if is_font(&path) {
            files.push(path);
        }
    }
}

fn is_font(file: &Path) -> bool {
    let end = file.extension().and_then(|e| e.to_str());
    end.is_some_and(|e| ["ttf", "otf", "ttc", "otc"].contains(&e.to_lowercase().as_str()))
}

/// The fonts in a file. Only the tables with names are read, as there may be hundreds of files.
fn listed(path: &Path) -> Vec<Listed> {
    let Ok(mut file) = File::open(path) else {
        return Vec::new();
    };
    let fonts = starts(&mut file)
        .into_iter()
        .enumerate()
        .filter_map(|(i, start)| {
            let about = named(&mut file, start)?;
            Some(Listed {
                about,
                file: path.into(),
                index: i as u32,
            })
        });
    fonts.collect()
}

/// Where the fonts of a file begin.
fn starts(file: &mut File) -> Vec<u32> {
    match part(file, 0, 12) {
        Some(head) if head.starts_with(b"ttcf") => {
            let count = long(&head, 8).min(64);
            let table = part(file, 12, 4 * count as usize).unwrap_or_default();
            (0..table.len() / 4).map(|i| long(&table, 4 * i)).collect()
        }
        Some(_) => vec![0],
        None => Vec::new(),
    }
}

/// A table of a font that begins there.
fn table(file: &mut File, start: u32, tag: &[u8]) -> Option<Vec<u8>> {
    let head = part(file, start.into(), 12)?;
    let count = usize::from(u16::from_be_bytes([head[4], head[5]]));
    let list = part(file, u64::from(start) + 12, 16 * count)?;
    let (rows, _) = list.as_chunks::<16>();
    let row = rows.iter().find(|row| row.starts_with(tag))?;
    part(file, long(row, 8).into(), long(row, 12) as usize)
}

fn named(file: &mut File, start: u32) -> Option<About> {
    let (names, os2) = (table(file, start, b"name")?, table(file, start, b"OS/2"));
    let os2 = os2.as_deref().and_then(|t| Os2::read(t.into()).ok());
    told(&Name::read(names.as_slice().into()).ok()?, os2.as_ref())
}

fn long(data: &[u8], at: usize) -> u32 {
    let bytes = data.get(at..at + 4).and_then(|b| b.try_into().ok());
    bytes.map_or(0, u32::from_be_bytes)
}

fn part(file: &mut File, start: u64, length: usize) -> Option<Vec<u8>> {
    // A table of names or of letters is never this large, and a broken file may say anything.
    if length > 4 << 20 {
        return None;
    }
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut data = vec![0; length];
    file.read_exact(&mut data).ok()?;
    Some(data)
}
