use jwalk::WalkDirGeneric;
use std::path::Path;

pub const KNOWN_IGNORED_DIRS: &[&str] = &[
    "$Recycle.Bin",
    "System Volume Information",
    "Windows",
    "Program Files",
    "Program Files (x86)",
    "ProgramData",
    ".git",
    ".svn",
    ".hg",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    ".gradle",
    ".dart_tool",
];

fn main() {
    let target_root = Path::new("D:\\Tugas Kuliah");

    let walker = jwalk::WalkDirGeneric::<((), ())>::new(target_root)
        .skip_hidden(false)
        .follow_links(false)
        .process_read_dir(move |_depth, _path, _read_dir_state, children| {
            children.retain(|dir_entry_result| {
                if let Ok(dir_entry) = dir_entry_result {
                    let name = dir_entry.file_name.to_string_lossy();
                    !KNOWN_IGNORED_DIRS.contains(&name.as_ref())
                } else {
                    false
                }
            });
        });

    for entry in walker {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                println!("Error walking: {:?}", e);
                continue;
            }
        };
        let path = entry.path();

        let has_package_json = path.join("package.json").exists();
        let has_node_modules = path.join("node_modules").exists();
        let has_pyproject = path.join("pyproject.toml").exists();
        let has_reqs = path.join("requirements.txt").exists();
        let has_pipfile = path.join("Pipfile").exists();
        let has_venv =
            path.join(".venv").exists() || path.join("venv").exists() || path.join("env").exists();

        if has_package_json
            || has_node_modules
            || has_pyproject
            || has_reqs
            || has_pipfile
            || has_venv
        {
            println!("DETECTED: {}", path.display());
        }
    }
}
