use std::path::Path;

#[derive(Debug, Clone)]
pub struct ManifestHit {
    pub project_type: &'static str,
    pub manifest_file: &'static str,
    pub env_folders: Vec<EnvFolderDef>,
}

#[derive(Debug, Clone)]
pub struct EnvFolderDef {
    pub name: &'static str,
    pub kind: &'static str,
    pub is_regenerable: bool,
}

pub fn check_manifests(dir: &Path) -> Vec<ManifestHit> {
    let mut hits = Vec::new();

    // JavaScript / TypeScript (Node, Bun, Deno)
    let has_package_json = dir.join("package.json").exists();
    let has_node_modules = dir.join("node_modules").exists();
    if has_package_json || has_node_modules {
        let manifest = if has_package_json {
            "package.json"
        } else {
            "node_modules (inferred)"
        };
        hits.push(ManifestHit {
            project_type: "node",
            manifest_file: manifest,
            env_folders: vec![
                EnvFolderDef {
                    name: "node_modules",
                    kind: "node_modules",
                    is_regenerable: true,
                },
                EnvFolderDef {
                    name: "dist",
                    kind: "build",
                    is_regenerable: true,
                },
                EnvFolderDef {
                    name: ".next",
                    kind: "build",
                    is_regenerable: true,
                },
                EnvFolderDef {
                    name: ".turbo",
                    kind: "cache",
                    is_regenerable: true,
                },
            ],
        });
    }

    // Python
    let has_pyproject = dir.join("pyproject.toml").exists();
    let has_reqs = dir.join("requirements.txt").exists();
    let has_pipfile = dir.join("Pipfile").exists();
    let has_venv =
        dir.join(".venv").exists() || dir.join("venv").exists() || dir.join("env").exists();

    if has_pyproject || has_reqs || has_pipfile || has_venv {
        let manifest = if has_pyproject {
            "pyproject.toml"
        } else if has_reqs {
            "requirements.txt"
        } else if has_pipfile {
            "Pipfile"
        } else {
            "venv (inferred)"
        };
        hits.push(ManifestHit {
            project_type: "python",
            manifest_file: manifest,
            env_folders: vec![
                EnvFolderDef {
                    name: ".venv",
                    kind: ".venv",
                    is_regenerable: true,
                },
                EnvFolderDef {
                    name: "venv",
                    kind: "venv",
                    is_regenerable: true,
                },
                EnvFolderDef {
                    name: "env",
                    kind: "env",
                    is_regenerable: true,
                },
                EnvFolderDef {
                    name: "__pycache__",
                    kind: "__pycache__",
                    is_regenerable: true,
                },
                EnvFolderDef {
                    name: ".pytest_cache",
                    kind: "cache",
                    is_regenerable: true,
                },
            ],
        });
    }

    // Rust
    let has_cargo = dir.join("Cargo.toml").exists();
    // (We don't infer rust from 'target' alone because 'target' is too generic)
    if has_cargo {
        hits.push(ManifestHit {
            project_type: "rust",
            manifest_file: "Cargo.toml",
            env_folders: vec![EnvFolderDef {
                name: "target",
                kind: "target",
                is_regenerable: true,
            }],
        });
    }

    // Java / Kotlin (Maven / Gradle)
    if dir.join("pom.xml").exists() {
        hits.push(ManifestHit {
            project_type: "java",
            manifest_file: "pom.xml",
            env_folders: vec![EnvFolderDef {
                name: "target",
                kind: "target",
                is_regenerable: true,
            }],
        });
    }
    let has_gradle = dir.join("build.gradle").exists() || dir.join("build.gradle.kts").exists();
    let has_dot_gradle = dir.join(".gradle").exists();
    if has_gradle || has_dot_gradle {
        let manifest = if has_gradle {
            "build.gradle"
        } else {
            ".gradle (inferred)"
        };
        hits.push(ManifestHit {
            project_type: "java",
            manifest_file: manifest,
            env_folders: vec![
                EnvFolderDef {
                    name: ".gradle",
                    kind: ".gradle",
                    is_regenerable: true,
                },
                EnvFolderDef {
                    name: "build",
                    kind: "build",
                    is_regenerable: true,
                },
            ],
        });
    }

    // Flutter / Dart
    let has_pubspec = dir.join("pubspec.yaml").exists();
    let has_dart_tool = dir.join(".dart_tool").exists();
    if has_pubspec || has_dart_tool {
        let manifest = if has_pubspec {
            "pubspec.yaml"
        } else {
            ".dart_tool (inferred)"
        };
        hits.push(ManifestHit {
            project_type: "flutter",
            manifest_file: manifest,
            env_folders: vec![
                EnvFolderDef {
                    name: ".dart_tool",
                    kind: "cache",
                    is_regenerable: true,
                },
                EnvFolderDef {
                    name: "build",
                    kind: "build",
                    is_regenerable: true,
                },
            ],
        });
    }

    // Go
    let has_go_mod = dir.join("go.mod").exists();
    let has_vendor = dir.join("vendor").exists();
    if has_go_mod {
        hits.push(ManifestHit {
            project_type: "go",
            manifest_file: "go.mod",
            env_folders: vec![EnvFolderDef {
                name: "vendor",
                kind: "vendor",
                is_regenerable: true,
            }],
        });
    }

    hits
}

pub const KNOWN_IGNORED_DIRS: &[&str] = &[
    // OS / system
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
