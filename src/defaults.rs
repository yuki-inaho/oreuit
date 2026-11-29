//! One source for executable filter defaults and generated configuration.

pub(crate) const ALLOWED_EXTENSIONS: &str = ".txt,.md,.py,.js,.java,.cpp,.c,.cs,.rb,.go,.rs,.hpp,.ts,.tsx,.d.ts,.jsx,.toml,.msg,.srv,.action,.launch,.urdf,.xacro,.cfg";
pub(crate) const IGNORED_EXTENSIONS: &str = ".bin,.zip,.tar,.gz,.7z,.rar,.exe,.dll,.so,.dylib,.a,.lib,.obj,.o,.class,.jar,.war,.ear,.ipynb,.jpg,.jpeg,.png,.gif";
pub(crate) const IGNORED_DIRECTORIES: &str = ".git,.vscode,target,node_modules,__pycache__,.idea,build,dist,.ruff_cache,.cache,.tox,.nox,.pytest_cache,htmlcov,instance,.env,.venv,env,venv,ENV,site,.mypy_cache,debug";
pub(crate) const WHITELIST_FILENAMES: &str = "Dockerfile,Makefile,justfile";
pub(crate) const EXTENSIONLESS_FILENAMES: &[&str] = &[
    "Makefile",
    "Dockerfile",
    "LICENSE",
    "README",
    ".gitignore",
    ".gitattributes",
    "justfile",
];
