//! Spike C-32 (phase-5-playbook.md §7.8): the IDEs installed on this computer are found, and one
//! starts with a folder.
//!
//! Ignored, and run by hand on macOS and Windows:
//! `cargo test -p ordin-projects --test spike_c32 -- --ignored --nocapture` lists the IDEs found.
//! With `ORDIN_SPIKE_OPEN_IDE=1` it also opens the Go fixture's folder in the first enabled IDE, or
//! in the IDE whose id `ORDIN_SPIKE_IDE` names; the person then checks that the IDE shows it.
//!
//! What it drives: `ProjectService::ides` and `ProjectService::open_in_ide` with the real detection
//! table (Internal Logic 12).

mod support;

use std::path::Path;

use support::fixture;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "spike C-32: run by hand on a computer with IDEs installed"]
async fn installed_ides_are_found_and_one_opens_a_folder() {
    let fx = fixture().await;
    let ides = fx.service.ides().await.expect("list the IDEs");
    eprintln!("{} IDE(s) found:", ides.len());
    for ide in &ides {
        eprintln!("  {} — {} (enabled: {})", ide.id, ide.name, ide.enabled);
    }

    if std::env::var_os("ORDIN_SPIKE_OPEN_IDE").is_none_or(|value| value != "1") {
        return;
    }
    let wanted = std::env::var("ORDIN_SPIKE_IDE").ok();
    let ide = ides
        .iter()
        .find(|ide| match &wanted {
            Some(id) => &ide.id == id,
            None => ide.enabled,
        })
        .expect("an IDE to open");

    // A folder outside the temporary fixture, so it is still there when the IDE reads it.
    let folder = std::env::temp_dir().join(format!("ordin-spike-c32-{}", uuid::Uuid::now_v7()));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/go");
    std::fs::create_dir_all(&folder).unwrap();
    for entry in std::fs::read_dir(&source).unwrap().flatten() {
        std::fs::copy(entry.path(), folder.join(entry.file_name())).unwrap();
    }
    let folder = std::fs::canonicalize(&folder)
        .map(ordin_types::paths::plain_form)
        .unwrap();
    let place = fx.place(&folder).await;
    let project = fx
        .service
        .open_project(place, fx.workspace)
        .await
        .expect("open the folder as a project");
    fx.scanned(place).await;

    fx.service
        .open_in_ide(project.id, &ide.id, None)
        .await
        .expect("start the IDE with the folder");
    eprintln!(
        "asked {} to open {}; check that it shows the folder",
        ide.name,
        folder.display()
    );
}
