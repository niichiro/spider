//! Where the client keeps what it has: next to the application, in `data/`.
//! Not in a profile folder of the system, where it is found again only by
//! those who know where to look: the folder is seen where the program is,
//! and travels with it to whatever runs it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The name of the folder, wherever it ends up.
const DATA_DIR: &str = "data";
/// The folder a build of the project puts the program in.
const BUILD_DIR: &str = "target";
/// The variable that says where the folder is, for a program started
/// without `--data-dir`.
const DATA_DIR_VAR: &str = "SPIDER_DATA_DIR";

/// The folder the client keeps everything in: the cache of each account and
/// the session that opens it.
///
/// 1. `flag`, when the client was started with `--data-dir`.
/// 2. `SPIDER_DATA_DIR`, when it is set.
/// 3. A build of this project, whose program sits somewhere under `target/`:
///    `data/` in the root of the project, so that debug and release see
///    the same.
/// 4. Otherwise `data/` next to the program.
pub fn data_dir(flag: Option<&Path>) -> std::io::Result<PathBuf> {
    Ok(chosen(
        flag,
        std::env::var_os(DATA_DIR_VAR),
        &std::env::current_exe()?,
    ))
}

/// [`data_dir`], with what it reads from the process given to it.
fn chosen(flag: Option<&Path>, variable: Option<OsString>, program: &Path) -> PathBuf {
    flag.map(Path::to_path_buf)
        .or_else(|| variable.map(PathBuf::from))
        .unwrap_or_else(|| beside(program))
}

/// `data/` where the program is: in the root of the project for a build of
/// it, next to the program for a copy that travels.
fn beside(program: &Path) -> PathBuf {
    // The program itself is no folder: the ones around it start with its own.
    let build = program
        .ancestors()
        .skip(1)
        .find(|dir| dir.file_name().is_some_and(is_build_dir));
    let root = build
        .and_then(Path::parent)
        .or_else(|| program.parent().filter(|dir| !dir.as_os_str().is_empty()))
        .unwrap_or_else(|| Path::new(""));
    root.join(DATA_DIR)
}

fn is_build_dir(name: &std::ffi::OsStr) -> bool {
    name.to_str()
        .is_some_and(|name| name.eq_ignore_ascii_case(BUILD_DIR))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use super::{beside, chosen, data_dir};

    /// Where the data ends up for a program at `program`.
    fn beside_of(program: &str) -> PathBuf {
        beside(Path::new(program))
    }

    /// Where the data ends up, given the flag, the variable and the program.
    fn chosen_for(flag: Option<&str>, variable: Option<&str>, program: &str) -> PathBuf {
        chosen(
            flag.map(Path::new),
            variable.map(OsString::from),
            Path::new(program),
        )
    }

    #[test]
    fn a_build_of_the_project_keeps_its_data_in_the_root() {
        let root = Path::new("/repo/data");
        assert_eq!(beside_of("/repo/target/debug/spider.exe"), root);
        assert_eq!(beside_of("/repo/target/release/spider.exe"), root);
        // Built from the root of a workspace, the program sits deeper.
        assert_eq!(beside_of("/repo/target/debug/deep/spider.exe"), root);
        // The nearest build folder is the one that counts.
        assert_eq!(
            beside_of("/repo/sub/target/release/spider.exe"),
            Path::new("/repo/sub/data")
        );
    }

    #[test]
    fn a_build_started_by_a_relative_path_keeps_its_data_where_it_was_started() {
        assert_eq!(beside_of("target/debug/spider.exe"), Path::new("data"));
    }

    #[test]
    fn a_copy_that_travels_keeps_its_data_beside_itself() {
        assert_eq!(
            beside_of("/apps/Spider/spider.exe"),
            Path::new("/apps/Spider/data")
        );
        assert_eq!(
            beside_of("/home/pavel/spider"),
            Path::new("/home/pavel/data")
        );
        // Started from the folder it lies in.
        assert_eq!(beside_of("spider.exe"), Path::new("data"));
    }

    #[test]
    fn only_a_folder_named_target_is_a_build_folder() {
        assert_eq!(
            beside_of("/apps/targets/spider.exe"),
            Path::new("/apps/targets/data")
        );
        assert_eq!(
            beside_of("/apps/Target-x/debug/spider.exe"),
            Path::new("/apps/Target-x/debug/data")
        );
    }

    #[test]
    fn the_flag_and_the_variable_win_over_the_place_of_the_program() {
        let program = "/repo/target/debug/spider.exe";
        assert_eq!(
            chosen_for(Some("/elsewhere"), Some("/variable"), program),
            Path::new("/elsewhere")
        );
        assert_eq!(
            chosen_for(None, Some("/variable"), program),
            Path::new("/variable")
        );
        assert_eq!(chosen_for(None, None, program), Path::new("/repo/data"));
    }

    #[test]
    fn the_flag_needs_nothing_else() {
        let folder = data_dir(Some(Path::new("/flagged"))).expect("nothing is read but the flag");
        assert_eq!(folder, Path::new("/flagged"));
    }
}
