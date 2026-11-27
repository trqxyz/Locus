//! Unchanged saves must be written back byte-for-byte.
#[test]
fn binary_saves_roundtrip_exactly() {
    let dir = dirs_docs().join("Paradox Interactive/Hearts of Iron IV/save games");
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let mut n = 0;
    for e in rd.flatten().take(6) {
        let data = std::fs::read(e.path()).unwrap();
        if !data.starts_with(b"HOI4bin") { continue; }
        let p = pdx::binary::parse(&data).unwrap();
        assert!(pdx::binary::write(&p.header, &p.root) == data, "{} differs after roundtrip", e.path().display());
        n += 1;
    }
    eprintln!("checked {} saves", n);
}

fn dirs_docs() -> std::path::PathBuf {
    std::env::var("USERPROFILE").map(|h| std::path::PathBuf::from(h).join("Documents")).unwrap_or_default()
}
