// Materialize Slint's locked Fluent style in OUT_DIR. Only color bindings are
// changed, so stock controls retain their event, keyboard and accessibility code.
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use i_slint_compiler::fileaccess::builtin_contents;

pub fn prepare(out: &Path) -> PathBuf {
    let root = out.join("pangyi-style");
    let mut files = HashSet::new();
    for path in ["fluent/std-widgets.slint", "fluent/style-base.slint"] {
        copy_widget(&root, Path::new(path), &mut files);
    }
    // Remove the former copy so all imports share the UI theme global.
    let duplicate = root.join("fluent/pangyi-theme.slint");
    match std::fs::remove_file(duplicate) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("remove generated duplicate theme: {error}"),
    }
    root
}

fn copy_widget(root: &Path, path: &Path, files: &mut HashSet<PathBuf>) {
    if !files.insert(path.to_owned()) {
        return;
    }
    let uri = path.to_str().unwrap().replace('\\', "/");
    let Some(bytes) = builtin_contents(&uri) else {
        return;
    };
    let output = root.join(path);
    std::fs::create_dir_all(output.parent().unwrap()).unwrap();
    if path.extension().is_none_or(|ext| ext != "slint") {
        std::fs::write(output, bytes).unwrap();
        return;
    }
    let source = std::str::from_utf8(bytes).unwrap();
    for value in source.split('"').skip(1).step_by(2) {
        if ["slint", "svg", "png", "ttf"]
            .iter()
            .any(|ext| value.ends_with(&format!(".{ext}")))
        {
            let mut relative = path.parent().unwrap().to_path_buf();
            for part in Path::new(value).components() {
                match part {
                    Component::Normal(name) => relative.push(name),
                    Component::ParentDir => {
                        relative.pop();
                    }
                    _ => {}
                }
            }
            copy_widget(root, &relative, files);
        }
    }
    let patched = match uri.as_str() {
        "fluent/styling.slint" => palette(source),
        "fluent/button.slint" => danger_button(source),
        "fluent/combobox.slint" => source.replace(
            "background.border-color: FluentPalette.border;",
            "background.border-color: FluentPalette.control-strong-stroke;",
        ),
        "fluent/lineedit.slint" | "fluent/textedit.slint" => text_input(source),
        _ => source.into(),
    };
    std::fs::write(output, patched).unwrap();
}

fn palette(source: &str) -> String {
    let roles = [
        ("background", "bg"),
        ("foreground", "text"),
        ("alternate-background", "surface"),
        ("alternate-foreground", "text"),
        ("control-background", "surface"),
        ("control-foreground", "text"),
        ("accent-background", "accent-fill"),
        ("accent-foreground", "on-accent"),
        ("selection-background", "selected"),
        ("selection-foreground", "selected-text"),
        ("border", "border"),
        ("secondary-accent-background", "accent-hover"),
        ("tertiary-accent-background", "accent-pressed"),
        ("accent-control-border", "control-border"),
        ("control-border", "control-border"),
        ("text-accent-foreground-secondary", "on-accent"),
        ("text-accent-foreground-disabled", "secondary"),
        ("text-secondary", "secondary"),
        ("text-tertiary", "secondary"),
        ("text-disabled", "disabled-text"),
        ("text-control-border", "control-border"),
        ("control-secondary", "hover-bg"),
        ("control-tertiary", "hover-bg"),
        ("control-disabled", "surface"),
        ("control-alt-secondary", "hover-bg"),
        ("control-alt-tertiary", "hover-bg"),
        ("control-alt-quaternary", "hover-bg"),
        ("control-strong-stroke", "control-border"),
        ("control-strong-stroke-disabled", "border"),
        ("control-solid", "surface"),
        ("circle-border", "control-border"),
        ("control-input-active", "surface"),
        ("focus-stroke-inner", "bg"),
        ("focus-stroke-outer", "focus"),
        ("control-background-stroke-flyout", "control-border"),
        ("subtle", "hover-bg"),
        ("subtle-secondary", "hover-bg"),
        ("subtle-tertiary", "hover-bg"),
        ("divider", "border"),
        ("state", "text"),
        ("state-secondary", "bg"),
        ("accent-disabled", "surface"),
    ];
    let mut result = String::from("import { PangyiTheme } from \"pangyi-theme.slint\";\n");
    for line in source.lines() {
        if let Some((left, value)) = line.split_once(": ") {
            if let Some((_, token)) = left
                .trim()
                .strip_prefix("out property <brush> ")
                .and_then(|role| roles.iter().find(|(name, _)| *name == role))
            {
                if left.trim() == "out property <brush> text-accent-foreground-secondary" {
                    result.push_str(&format!("{left}: accent-foreground;\n"));
                } else if *token == "accent-pressed" {
                    result.push_str(&format!(
                        "{left}: PangyiTheme.custom ? PangyiTheme.accent-pressed : accent-background.with-alpha(PangyiTheme.legacy-pressed-opacity);\n"
                    ));
                } else if *token == "control-border" {
                    result.push_str(&format!("{left}: PangyiTheme.control-border;\n"));
                } else {
                    result.push_str(&format!(
                        "{left}: PangyiTheme.custom ? PangyiTheme.{token} : ({});\n",
                        value.trim_end_matches(';')
                    ));
                }
                continue;
            }
        }
        result.push_str(line);
        result.push('\n');
    }
    result
}

fn danger_button(source: &str) -> String {
    let source = source.replace(
        "in property <bool> primary;",
        "in property <bool> primary;\n    in property <bool> danger;",
    ).replace(
        "text-color: primary || checked ?",
        "text-color: root.danger && root.enabled ? PangyiTheme.danger : primary || checked ?",
    ).replace(
        "root.text-color: root.primary || root.checked ? FluentPalette.text-accent-foreground-secondary",
        "root.text-color: root.danger ? PangyiTheme.danger : root.primary || root.checked ? FluentPalette.text-accent-foreground-secondary",
    );
    let source = source.replace(
        "border-color: root.primary ? FluentPalette.accent-control-border : FluentPalette.control-border;",
        "border-color: root.danger && root.enabled ? PangyiTheme.danger : root.primary ? FluentPalette.accent-control-border : FluentPalette.control-border;",
    ).replace("i-border.border-color: FluentPalette.border;",
        "i-border.border-color: root.danger ? PangyiTheme.danger : FluentPalette.control-border;");
    format!("import {{ PangyiTheme }} from \"pangyi-theme.slint\";\n{source}")
}

fn text_input(source: &str) -> String {
    let source = source.replace(
        "focus-border.background: FluentPalette.accent-background;",
        "focus-border.background: PangyiTheme.custom ? PangyiTheme.focus : FluentPalette.accent-background;",
    ).replace(
        "selection-foreground-color: FluentPalette.accent-foreground;",
        "selection-foreground-color: PangyiTheme.custom ? PangyiTheme.selected-text : FluentPalette.accent-foreground;",
    );
    format!("import {{ PangyiTheme }} from \"pangyi-theme.slint\";\n{source}")
}
