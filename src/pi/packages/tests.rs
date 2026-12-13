use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Fixture {
    root: PathBuf,
    target: Target,
    folder: String,
}
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "pi-gui-package-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let target = Target::new("test".into(), root.to_str().unwrap(), true).unwrap();
        let dir = root.join("local thử");
        fs::create_dir(&dir).unwrap();
        Self {
            root,
            target,
            folder: dir.display().to_string(),
        }
    }
    fn review(&self, remove: bool) -> Change {
        Change::review(self.target.clone(), self.folder.clone(), remove).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn project_add_remove_restore_preserves_other_fields_and_folder() {
    let f = Fixture::new();
    let file = &f.target.file;
    let pending = f.review(false);
    assert!(!file.exists());
    let undo = pending.apply().unwrap().unwrap();
    assert!(Change::review(f.target.clone(), f.folder.clone(), false).is_err());
    undo.apply().unwrap();
    assert!(!file.exists());
    let old = r#"{"other": 12345678901234567890123456789, "packages":[{"source":"npm:sample","skills":[]}]}"#;
    fs::write(file, old).unwrap();
    let undo = f.review(false).apply().unwrap().unwrap();
    let added = fs::read_to_string(file).unwrap();
    assert!(added.contains("12345678901234567890123456789"));
    assert!(added.contains(r#"{"source":"npm:sample","skills":[]}"#));
    f.review(true).apply().unwrap().unwrap().apply().unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), added);
    undo.apply().unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), old);
    assert!(Path::new(&f.folder).is_dir());
}
#[test]
fn changes_outside_gui_block_both_commit_and_undo() {
    let f = Fixture::new();
    let pending = f.review(false);
    fs::create_dir(f.root.join(".pi")).unwrap();
    fs::write(&f.target.file, "{}").unwrap();
    assert_eq!(pending.apply().err(), Some(CONFLICT));
    let undo = f.review(false).apply().unwrap().unwrap();
    fs::write(&f.target.file, "{\"userEdit\":true}").unwrap();
    assert_eq!(undo.apply().err(), Some(CONFLICT));
    assert_eq!(
        fs::read_to_string(&f.target.file).unwrap(),
        "{\"userEdit\":true}"
    );
}
#[test]
fn invalid_settings_filtered_sources_and_failed_stage_are_preserved() {
    for text in [
        "[]",
        "{",
        r#"{"packages":null}"#,
        r#"{"packages":[],"packages":[]}"#,
        r#"{"packages":[7]}"#,
    ] {
        assert!(edit(text, "test", false).is_err());
    }
    assert!(
        edit(
            r#"{"packages":[{"source":"test","extensions":[]}]}"#,
            "test",
            true
        )
        .is_err()
    );
    let f = Fixture::new();
    fs::create_dir(f.root.join(".pi")).unwrap();
    fs::write(&f.target.file, "{}").unwrap();
    let pending = f.review(false);
    let stage = f
        .root
        .join(format!(".pi/.settings.pi-gui-{}.tmp", std::process::id()));
    fs::write(&stage, "existing").unwrap();
    assert!(pending.apply().is_err());
    assert_eq!(fs::read_to_string(stage).unwrap(), "existing");
    assert_eq!(fs::read_to_string(&f.target.file).unwrap(), "{}");
}
