//! Every file that a picture can be written to, and what is in it.

use std::io::Read;

use vizers::{About, Figure, FileFormat, Matrix, Output, Style, pdf};

fn figure() -> Figure {
    let mut figure = Figure::subplots(1, 2);
    let ax = figure.ax(0);
    ax.title = "Дохід і з’їзд".into();
    ax.scatter([1, 2, 3, 4, 5, 6], [12, 18, 27, 64, 3, 9])
        .unwrap()
        .alpha(0.5);
    let z = Matrix::new(2, 2, vec![0.0, 1.0, f64::NAN, 2.0]).unwrap();
    figure.ax(1).imshow(z).unwrap();
    figure
}

/// The streams of a PDF, unpacked.
fn streams(file: &[u8]) -> Vec<Vec<u8>> {
    let find = |from: usize, what: &[u8]| {
        let at = file[from..].windows(what.len()).position(|w| w == what);
        at.map(|i| from + i)
    };
    let (mut all, mut at) = (Vec::new(), 0);
    while let Some(start) = find(at, b"\nstream\n") {
        let end = find(start, b"\nendstream").unwrap();
        let mut data = Vec::new();
        let mut packed = flate2::read::ZlibDecoder::new(&file[start + 8..end]);
        packed.read_to_end(&mut data).unwrap();
        all.push(data);
        at = end;
    }
    all
}

fn has(data: &[u8], what: &str) -> bool {
    data.windows(what.len()).any(|w| w == what.as_bytes())
}

#[test]
fn a_pdf_keeps_its_words_as_text() {
    let info = [("Title".to_string(), "Звіт".to_string())];
    let file = pdf(&[figure().scene(), figure().scene()], &info).unwrap();
    assert!(file.starts_with(b"%PDF-1.7") && has(&file, "/Count 2"));
    assert!(has(&file, "/CIDFontType0C") && has(&file, "+Inter-SemiBold"));
    // The letters are told by their numbers in Unicode: Д, ї and the apostrophe of the title.
    let maps: Vec<Vec<u8>> = streams(&file)
        .into_iter()
        .filter(|s| has(s, "beginbfchar"))
        .collect();
    assert_eq!(maps.len(), 2, "one for each weight");
    for letter in ["<0414>", "<0457>", "<2019>"] {
        assert!(maps.iter().any(|m| has(m, letter)), "{letter}");
    }
    // The same figure is the same file, and what a PDF can't say is refused.
    assert_eq!(
        file,
        pdf(&[figure().scene(), figure().scene()], &info).unwrap()
    );
    let wrong = [("Colour".to_string(), "red".to_string())];
    assert!(pdf(&[figure().scene()], &wrong).is_err());
    assert!(pdf(&[], &[]).is_err());
}

#[test]
fn a_formula_in_a_pdf_can_be_copied_as_it_was_written() {
    let mut f = figure();
    f.ax(0).set_xlabel(r"час $t^2$, с");
    let file = pdf(&[f.scene()], &[]).unwrap();
    // Unseen letters over its outlines.
    assert!(streams(&file).iter().any(|s| has(s, "3 Tr")));
}

#[test]
fn every_format_begins_as_it_should() {
    let scene = figure().scene();
    let starts: [(&str, &[u8]); 11] = [
        ("png", b"\x89PNG"),
        ("svg", b"<svg"),
        ("svgz", b"\x1f\x8b"),
        ("pdf", b"%PDF"),
        ("eps", b"%!PS-Adobe-3.0 EPSF"),
        ("ps", b"%!PS-Adobe-3.0\n"),
        ("jpg", b"\xff\xd8\xff"),
        ("tif", b"II*\0"),
        ("webp", b"RIFF"),
        ("gif", b"GIF89a"),
        ("raw", b"\0\0\0\0"),
    ];
    for (name, start) in starts {
        let format = FileFormat::named(name).unwrap();
        let file = scene.to_bytes(format, 50.0, &About::default()).unwrap();
        assert!(file.starts_with(start), "{name}");
    }
    for name in FileFormat::NAMES {
        assert!(FileFormat::named(name).is_ok());
    }
    let no = |name| FileFormat::named(name).unwrap_err().to_string();
    assert!(no("pgf").contains("includegraphics") && no("bmp").contains("webp"));
}

#[test]
fn what_can_not_be_transparent_is_on_paper() {
    let dark = Output::new().style(Style::dark()).dpi(10.0);
    // Half of the blue of the points on dark paper.
    let eps = figure().to_bytes(FileFormat::Eps, &dark).unwrap();
    assert!(has(&eps, "0.157 0.314 0.506 rg"));
    let titled = dark.info("Title", "Звіт");
    assert!(figure().to_bytes(FileFormat::Jpeg, &titled).is_err());
    for format in [FileFormat::Svg, FileFormat::Png] {
        assert!(has(&figure().to_bytes(format, &titled).unwrap(), "Звіт"));
    }
}
