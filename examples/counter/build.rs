fn main() {
    ilek::build(ilek::Config {
        entry_glob: "src/index.ts".into(),
        ..Default::default()
    });
}
