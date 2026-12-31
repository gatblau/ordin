//! Gherkin: the round trip with a Markdown note app's vault (KS-OB-7, KS-OB-8; ADR-152).
//! The committed vault serves as the knowledge folder of the test workspace.

// The committed vault, written by hand.
// spec: ordin-desktop/components/KnowledgeService#KS-OB-7

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ordin_files::PlaceChangeKind;
use ordin_types::KnowledgePageId;

use super::rig::Rig;

const RATES: &str = "knowledge/Supplier rates.md";
const RENAMED: &str = "knowledge/Supplier day rates.md";
const NOTES: &str = "knowledge/Q3 review notes.md";
const CAFE: &str = "knowledge/Café réunions.md";
const APP: &str = "knowledge/.obsidian/app.json";
const IMAGE: &str = "knowledge/diagram.png";

fn vault_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/conformance/knowledge-obsidian-vault")
}

/// Every committed vault file, keyed by its path in the workspace.
fn committed() -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).expect("the vault") {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, base, out);
            } else {
                let rel = p
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(format!("knowledge/{rel}"), std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    let dir = vault_dir();
    walk(&dir, &dir, &mut out);
    out
}

pub(super) struct Vault {
    pub(super) rig: Rig,
    committed: BTreeMap<String, Vec<u8>>,
    /// Each file's bytes once the vault is adopted.
    adopted: BTreeMap<String, Vec<u8>>,
}

impl Vault {
    pub(super) async fn open() -> Vault {
        let rig = Rig::desktop().await;
        let committed = committed();
        for (path, bytes) in &committed {
            match std::str::from_utf8(bytes) {
                Ok(text) if !path.ends_with(".png") => rig.edit_outside(path, text).await,
                _ => {
                    let v = rig.f.files.external_write_bytes(rig.place, path, bytes);
                    rig.report(path, PlaceChangeKind::Created, Some(v.version))
                        .await;
                }
            }
        }
        let adopted = Vault::bytes_of(&rig);
        Vault {
            rig,
            committed,
            adopted,
        }
    }

    fn bytes_of(rig: &Rig) -> BTreeMap<String, Vec<u8>> {
        rig.f
            .files
            .paths(rig.place)
            .into_iter()
            .map(|p| {
                let b = rig.f.files.all_versions(rig.place, &p).pop().unwrap().bytes;
                (p, b)
            })
            .collect()
    }

    pub(super) async fn page(&self, title: &str) -> KnowledgePageId {
        self.rig
            .svc
            .list_pages(self.rig.w, None)
            .await
            .unwrap()
            .this_workspace
            .iter()
            .find(|p| p.title == title)
            .unwrap_or_else(|| panic!("{title} is adopted"))
            .id
    }

    fn committed_text(&self, path: &str) -> String {
        String::from_utf8(self.committed[path].clone()).unwrap()
    }

    fn adopted_text(&self, path: &str) -> String {
        String::from_utf8(self.adopted[path].clone()).unwrap()
    }

    /// The committed header lines from `from` up to the closing `---`, which ordin does not own.
    fn foreign_header(&self, path: &str, from: &str) -> String {
        let text = self.committed_text(path);
        let start = text.find(from).unwrap();
        let end = start + text[start..].find("---\n").unwrap();
        text[start..end].to_owned()
    }

    async fn save_body(&self, id: KnowledgePageId, from: &str, to: &str) {
        let row = self.rig.row(id).await;
        assert!(row.body.contains(from), "{}", row.body);
        self.rig
            .svc
            .save_edit(
                id,
                row.title.clone(),
                row.body.replace(from, to),
                None,
                None,
                None,
                None,
            )
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn happy_path_a_rename_leaves_the_rest_of_the_vault_byte_identical() {
    let v = Vault::open().await;
    let rig = &v.rig;
    // Files ordin never owns stay as committed through adoption.
    for path in [APP, IMAGE] {
        assert_eq!(v.adopted[path], v.committed[path], "{path}");
    }
    let rates = v.page("Supplier rates").await;
    let row = rig.row(rates).await;
    rig.svc
        .save_edit(
            rates,
            "Supplier day rates".into(),
            row.body,
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    assert!(rig
        .f
        .files
        .moves()
        .contains(&(RATES.to_owned(), RENAMED.to_owned())));

    let after = Vault::bytes_of(rig);
    for (path, bytes) in &v.adopted {
        if [RATES, NOTES, CAFE].contains(&path.as_str()) {
            continue;
        }
        assert_eq!(after.get(path), Some(bytes), "{path} is untouched");
    }
    // Each linking file differs only in its rewritten link targets, every form kept.
    for path in [NOTES, CAFE] {
        let expected = v
            .adopted_text(path)
            .replace("[[Supplier rates", "[[Supplier day rates");
        let got = String::from_utf8(after[path].clone()).unwrap();
        assert_eq!(got, expected, "{path}");
    }
    let notes = String::from_utf8(after[NOTES].clone()).unwrap();
    for form in [
        "[[Supplier day rates]]",
        "[[Supplier day rates|the agreed rates]]",
        "[[Supplier day rates#Review cycle]]",
        "![[Supplier day rates]]",
        "![[diagram.png]]",
    ] {
        assert!(notes.contains(form), "{form} in {notes}");
    }
    let cafe = String::from_utf8(after[CAFE].clone()).unwrap();
    assert!(
        cafe.contains("[[Supplier day rates#^rates-rule]]"),
        "{cafe}"
    );
    assert!(
        cafe.contains("![[Supplier day rates#Review cycle]]"),
        "{cafe}"
    );
    // The renamed page keeps the header entries ordin does not own (SA-KLINK-01).
    let renamed = String::from_utf8(after[RENAMED].clone()).unwrap();
    assert!(
        renamed.contains(&v.foreign_header(RATES, "cssclasses:")),
        "{renamed}"
    );
    // Nothing under .obsidian/ is a page or is written.
    assert_eq!(rig.f.files.write_count(rig.place, APP), 1);
    let listing = rig.svc.list_pages(rig.w, None).await.unwrap();
    assert_eq!(listing.this_workspace.len(), 3);
    assert!(listing
        .not_adopted
        .iter()
        .all(|f| !f.relative_path.contains(".obsidian")));
}

#[tokio::test]
async fn happy_path_a_save_keeps_what_ordin_does_not_own() {
    let v = Vault::open().await;
    let rates = v.page("Supplier rates").await;
    v.save_body(rates, "once a year", "once each year").await;
    let file = v.rig.text(RATES);
    assert!(file.contains("once each year"), "{file}");
    assert!(
        file.contains(&v.foreign_header(RATES, "cssclasses:")),
        "{file}"
    );
    assert!(
        file.contains("Rates are reviewed each quarter. ^rates-rule"),
        "{file}"
    );

    let notes = v.page("Q3 review notes").await;
    v.save_body(notes, "before the meeting", "ahead of the meeting")
        .await;
    let file = v.rig.text(NOTES);
    assert!(file.contains("ahead of the meeting"), "{file}");
    assert!(file.contains("publish: false\n"), "{file}");
    assert!(file.contains("\n![[diagram.png]]\n"), "{file}");
    assert_eq!(
        Vault::bytes_of(&v.rig)[IMAGE],
        v.committed[IMAGE],
        "the image is untouched"
    );
}
