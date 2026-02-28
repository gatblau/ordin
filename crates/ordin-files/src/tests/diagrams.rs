//! FileService.md FS-DG-1 to FS-DG-6: draw.io diagram files as a diagram preview. One test per
//! Gherkin scenario and Error Table row.

use std::io::Write as _;

use super::support::*;
use crate::types::Preview;
use crate::PlaceKind;

const TWO_PAGES: &str = r#"<mxfile host="app.diagrams.net"><diagram id="a" name="Overview"><mxGraphModel><root><mxCell id="0"/></root></mxGraphModel></diagram><diagram id="b" name="Detail"><mxGraphModel><root><mxCell id="0"/></root></mxGraphModel></diagram></mxfile>"#;

/// A PNG chunk; the parser does not check the CRC, so it is left as zeros.
fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&[0, 0, 0, 0]);
    out
}

/// `encodeURIComponent` of the document, as draw.io writes it.
fn uri_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn png_with(chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    out.extend(chunk(b"IHDR", &[0; 13]));
    for c in chunks {
        out.extend_from_slice(c);
    }
    out.extend(chunk(b"IEND", &[]));
    out
}

fn png_text(xml: &str) -> Vec<u8> {
    let mut data = b"mxfile\0".to_vec();
    data.extend_from_slice(uri_encode(xml).as_bytes());
    png_with(&[chunk(b"tEXt", &data)])
}

fn png_ztxt(xml: &str) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(uri_encode(xml).as_bytes()).unwrap();
    let mut data = b"mxfile\0\0".to_vec();
    data.extend(z.finish().unwrap());
    png_with(&[chunk(b"zTXt", &data)])
}

fn svg_with(xml: &str) -> Vec<u8> {
    let escaped = xml
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" content="{escaped}"><rect/></svg>"#)
        .into_bytes()
}

fn pages(p: &Preview) -> Vec<String> {
    match p {
        Preview::Diagram { pages, .. } => pages.clone(),
        other => panic!("not a diagram: {other:?}"),
    }
}

// Scenario Outline: Happy path — each of the four endings gives the diagram
// spec: ordin-desktop/components/FileService#FS-DG-1
// spec: ordin-desktop/components/FileService#FS-DG-3
#[tokio::test]
async fn happy_path_each_of_the_four_endings_gives_the_diagram() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    fx.put(&place, "flow.drawio", TWO_PAGES.as_bytes());
    fx.put(&place, "flow.drawio.xml", TWO_PAGES.as_bytes());
    fx.put(&place, "flow.drawio.png", &png_text(TWO_PAGES));
    fx.put(&place, "flow.drawio.svg", &svg_with(TWO_PAGES));
    fx.put(&place, "zipped.drawio.png", &png_ztxt(TWO_PAGES));
    fx.put(&place, "UPPER.DRAWIO", TWO_PAGES.as_bytes());
    for file in [
        "flow.drawio",
        "flow.drawio.xml",
        "flow.drawio.png",
        "flow.drawio.svg",
        "zipped.drawio.png",
        "UPPER.DRAWIO",
    ] {
        let p = fx.service.preview(place.id, file).await.unwrap();
        assert_eq!(pages(&p), vec!["Overview", "Detail"], "{file}");
        let Preview::Diagram { xml, .. } = p else {
            unreachable!()
        };
        assert!(xml.starts_with("<mxfile"), "{file}");
    }
}

// Scenario: Edge case — a compressed page is passed on as saved
// spec: ordin-desktop/components/FileService#FS-DG-3
#[tokio::test]
async fn edge_case_a_compressed_page_is_passed_on_as_saved() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    let compressed =
        r#"<mxfile><diagram id="a" name="Only">7VhNb5tAEP0tHHuyAQh2bL1mQn==</diagram></mxfile>"#;
    fx.put(&place, "flow.drawio", compressed.as_bytes());
    let p = fx.service.preview(place.id, "flow.drawio").await.unwrap();
    assert_eq!(
        p,
        Preview::Diagram {
            xml: compressed.to_owned(),
            pages: vec!["Only".to_owned()]
        }
    );
}

// Scenario: Edge case — a page with no name
// spec: ordin-desktop/components/FileService#FS-DG-3
#[tokio::test]
async fn edge_case_a_page_with_no_name() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    let xml = r#"<mxfile><diagram name="Overview"/><diagram id="x"/></mxfile>"#;
    fx.put(&place, "flow.drawio", xml.as_bytes());
    let p = fx.service.preview(place.id, "flow.drawio").await.unwrap();
    assert_eq!(pages(&p), vec!["Overview", "Page-2"]);
}

// spec: ordin-desktop/components/FileService#FS-DG-4
#[tokio::test]
async fn more_than_100_pages_lists_the_first_100() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    let body: String = (1..=101)
        .map(|n| format!(r#"<diagram name="P{n}"/>"#))
        .collect();
    let xml = format!("<mxfile>{body}</mxfile>");
    fx.put(&place, "many.drawio", xml.as_bytes());
    let p = fx.service.preview(place.id, "many.drawio").await.unwrap();
    let names = pages(&p);
    assert_eq!(names.len(), 100);
    assert_eq!(names[99], "P100");
    let Preview::Diagram { xml: kept, .. } = p else {
        unreachable!()
    };
    assert_eq!(kept, xml, "xml is unchanged");
}

// Scenario: Error case — a .drawio.png with no diagram inside
// spec: ordin-desktop/components/FileService#FS-DG-5
#[tokio::test]
async fn error_case_a_drawio_png_with_no_diagram_inside() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    fx.put(&place, "photo.drawio.png", &png_with(&[]));
    fx.put(
        &place,
        "plain.drawio.svg",
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    );
    assert!(matches!(
        fx.service.preview(place.id, "photo.drawio.png").await.unwrap(),
        Preview::Image { media_type, .. } if media_type == "image/png"
    ));
    assert!(matches!(
        fx.service.preview(place.id, "plain.drawio.svg").await.unwrap(),
        Preview::Image { media_type, .. } if media_type == "image/svg+xml"
    ));
}

// Scenario: Error case — an unreadable .drawio file
// spec: ordin-desktop/components/FileService#FS-DG-5
#[tokio::test]
async fn error_case_an_unreadable_drawio_file() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    fx.put(&place, "broken.drawio", b"this is not xml <");
    fx.put(&place, "nopages.drawio.xml", b"<mxfile></mxfile>");
    fx.put(&place, "binary.drawio", b"\xff\xfe\x00");
    assert_eq!(
        fx.service.preview(place.id, "broken.drawio").await.unwrap(),
        Preview::Text {
            text: "this is not xml <".into(),
            markdown: false,
            truncated: false
        }
    );
    assert!(matches!(
        fx.service
            .preview(place.id, "nopages.drawio.xml")
            .await
            .unwrap(),
        Preview::Text { .. }
    ));
    assert_eq!(
        fx.service.preview(place.id, "binary.drawio").await.unwrap(),
        Preview::None
    );
}

// Scenario: Edge case — a plain .xml file is unchanged
// spec: ordin-desktop/components/FileService#FS-DG-1
#[tokio::test]
async fn edge_case_a_plain_xml_file_is_unchanged() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    fx.put(&place, "settings.xml", TWO_PAGES.as_bytes());
    assert!(matches!(
        fx.service.preview(place.id, "settings.xml").await.unwrap(),
        Preview::Text { .. }
    ));
}

// Error Table: a diagram file above 20 MiB keeps the preview it had before.
// spec: ordin-desktop/components/FileService#FS-DG-4
#[tokio::test]
async fn error_path_a_diagram_file_above_20_mib() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    let mut big = TWO_PAGES.as_bytes().to_vec();
    big.resize(20 * 1024 * 1024 + 1, b' ');
    fx.put(&place, "big.drawio", &big);
    fx.put(&place, "big.drawio.xml", &big);
    assert_eq!(
        fx.service.preview(place.id, "big.drawio").await.unwrap(),
        Preview::None
    );
    assert!(matches!(
        fx.service
            .preview(place.id, "big.drawio.xml")
            .await
            .unwrap(),
        Preview::Text {
            truncated: true,
            ..
        }
    ));
}

// Error Table: the file disappears — FILE_NOT_FOUND as every other branch.
#[tokio::test]
async fn error_path_a_missing_diagram_file() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    assert!(fx.service.preview(place.id, "gone.drawio").await.is_err());
}

// FS-DG-2: the wire form.
#[test]
fn the_variant_serialises_with_kind_diagram() {
    let v = serde_json::to_value(Preview::Diagram {
        xml: "<mxfile/>".into(),
        pages: vec!["Page-1".into()],
    })
    .unwrap();
    assert_eq!(
        v,
        serde_json::json!({"kind": "diagram", "xml": "<mxfile/>", "pages": ["Page-1"]})
    );
}
