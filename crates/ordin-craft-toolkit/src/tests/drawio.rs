//! Draw.io diagrams open in the person's own draw.io (CraftToolkit.md CT-DIO-1 to CT-DIO-4).

use std::ffi::OsString;
use std::path::PathBuf;

use super::support::*;
use crate::opening::{drawio_places, is_drawio};
use crate::{CraftError, CraftPlatform, OpenOutcome};

/// Two places to look in, under one folder; `installed` says which hold a program.
fn places(dir: &TempDir, installed: [bool; 2]) -> Vec<PathBuf> {
    ["first/draw.io", "second/draw.io"]
        .iter()
        .zip(installed)
        .map(|(rest, there)| {
            let path = dir.0.join(rest);
            if there {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, b"program").unwrap();
            }
            path
        })
        .collect()
}

async fn rig(places: Vec<PathBuf>) -> Rig {
    Rig::new(Setup {
        drawio_places: places,
        ..Setup::default()
    })
    .await
}

// spec: ordin-desktop/components/CraftToolkit#CT-DIO-3
#[tokio::test]
async fn happy_path_a_drawio_png_opens_in_drawio() {
    let dir = TempDir::new();
    let places = places(&dir, [true, true]);
    let rig = rig(places.clone()).await;
    let file = rig.file_in_place("flow.drawio.png", b"png");

    let outcome = rig
        .toolkit
        .open_in_app(rig.place.id, "flow.drawio.png")
        .await
        .unwrap();

    assert!(matches!(outcome, OpenOutcome::OpenedInApp { app } if app == "draw.io"));
    assert_eq!(
        rig.opened(),
        [[places[0].clone().into_os_string(), OsString::from(file)]]
    );
    assert_eq!(rig.entries("file_opened_in_app").await[0]["app"], "draw.io");
}

// spec: ordin-desktop/components/CraftToolkit#CT-DIO-1
// spec: ordin-desktop/components/CraftToolkit#CT-DIO-2
#[tokio::test]
async fn happy_path_every_drawio_ending_in_any_case_opens_in_drawio() {
    let dir = TempDir::new();
    let places = places(&dir, [false, true]);
    let rig = rig(places.clone()).await;
    let names = ["a.drawio", "b.DRAWIO.SVG", "c.drawio.xml", "d.drawio.png"];
    let mut expected = Vec::new();
    for name in names {
        let file = rig.file_in_place(name, b"diagram");
        expected.push(vec![
            places[1].clone().into_os_string(),
            OsString::from(file),
        ]);
        let outcome = rig.toolkit.open_in_app(rig.place.id, name).await.unwrap();
        assert!(matches!(outcome, OpenOutcome::OpenedInApp { .. }), "{name}");
    }
    assert_eq!(rig.opened(), expected);
}

// spec: ordin-desktop/components/CraftToolkit#CT-DIO-4
#[tokio::test]
async fn edge_case_drawio_is_not_installed() {
    let dir = TempDir::new();
    let rig = rig(places(&dir, [false, false])).await;
    rig.file_in_place("flow.drawio.png", b"png");

    let outcome = rig
        .toolkit
        .open_in_app(rig.place.id, "flow.drawio.png")
        .await
        .unwrap();

    assert!(matches!(outcome, OpenOutcome::NoEditor));
    assert!(rig.opened().is_empty());
}

#[tokio::test]
async fn edge_case_a_plain_png_is_unchanged() {
    let dir = TempDir::new();
    let rig = rig(places(&dir, [true, true])).await;
    rig.file_in_place("photo.png", b"png");

    let outcome = rig
        .toolkit
        .open_in_app(rig.place.id, "photo.png")
        .await
        .unwrap();

    // No map entry for png in this setup: the file-type map decides, as before.
    assert!(matches!(outcome, OpenOutcome::NoEditor));
    assert!(rig.opened().is_empty());
}

#[tokio::test]
async fn error_path_the_operating_system_refuses_drawio() {
    let dir = TempDir::new();
    let rig = rig(places(&dir, [true, false])).await;
    rig.file_in_place("flow.drawio.svg", b"svg");
    *rig.launcher.refuse.lock().unwrap() = Some(std::io::ErrorKind::PermissionDenied);

    let error = rig
        .toolkit
        .open_in_app(rig.place.id, "flow.drawio.svg")
        .await
        .unwrap_err();

    assert!(matches!(error, CraftError::StartBlocked { ref program, .. } if program == "draw.io"));
}

#[tokio::test]
async fn error_path_another_start_failure_is_open_failed() {
    let dir = TempDir::new();
    let rig = rig(places(&dir, [true, false])).await;
    rig.file_in_place("flow.drawio", b"xml");
    *rig.launcher.refuse.lock().unwrap() = Some(std::io::ErrorKind::NotFound);

    let error = rig
        .toolkit
        .open_in_app(rig.place.id, "flow.drawio")
        .await
        .unwrap_err();

    assert!(matches!(error, CraftError::OpenFailed));
}

#[test]
fn only_the_drawio_endings_are_diagrams() {
    for name in ["x.drawio", "x.Drawio.Png", "x.drawio.svg", "x.drawio.xml"] {
        assert!(is_drawio(std::path::Path::new(name)), "{name}");
    }
    for name in [
        "x.png",
        "x.svg",
        "x.xml",
        "drawio",
        "x.drawio.pdf",
        "x.drawio.png.bak",
    ] {
        assert!(!is_drawio(std::path::Path::new(name)), "{name}");
    }
}

#[test]
fn the_places_looked_in_follow_the_platform() {
    assert_eq!(
        drawio_places(CraftPlatform::MacosArm64),
        [PathBuf::from(
            "/Applications/draw.io.app/Contents/MacOS/draw.io"
        )]
    );
    assert!(drawio_places(CraftPlatform::LinuxX86_64).is_empty());
}
