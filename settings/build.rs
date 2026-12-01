mod learned_index;
mod theme_style;

fn main() {
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    build_busy_readings(&manifest);
    learned_index::build(&manifest);
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let style = theme_style::prepare(&out);
    let config = slint_build::CompilerConfiguration::new()
        .with_include_paths(vec![style.join("fluent"), style, manifest.join("ui")])
        .with_style("fluent".into());
    slint_build::compile_with_config(manifest.join("ui/slint-project.json"), config)
        .expect("编译设置界面失败");
}

fn build_busy_readings(manifest: &std::path::Path) {
    use std::collections::{BTreeMap, HashSet};
    use std::io::BufRead;

    let path = manifest.join("../ime/src/dict.tsv");
    println!("cargo:rerun-if-changed={}", path.display());
    let reader = std::io::BufReader::new(std::fs::File::open(path).expect("open base lexicon"));
    let mut readings: BTreeMap<String, HashSet<String>> = BTreeMap::new();
    for line in reader.lines().skip(1) {
        let line = line.expect("read base lexicon");
        let mut fields = line.split('\t');
        let Some(head) = fields.next() else { continue };
        let Some(key) = fields.nth(1) else { continue };
        // 输入法接受字母 v 作为 ü 的键盘拼写。
        let words = readings.entry(key.replace('ü', "v")).or_default();
        if words.len() < 8 {
            words.insert(head.to_owned());
        }
    }
    let output = readings
        .into_iter()
        .filter(|(_, words)| words.len() >= 8)
        .map(|(key, _)| key)
        .collect::<Vec<_>>()
        .join("\n");
    let dest = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(dest.join("busy-readings.txt"), output).expect("write reading summary");
}
