//! `install` 的测试：判断应用是否位于「应用程序」文件夹，以及应用所在的卷。

use super::*;

#[test]
fn applications_folders_include_the_user_one_and_subfolders() {
    let home = Path::new("/Users/me");
    for inside in [
        "/Applications/cangie.app",
        "/Applications/Utilities/cangie.app",
        "/Users/me/Applications/cangie.app",
    ] {
        assert!(
            inside_applications(Path::new(inside), Some(home)),
            "{inside}"
        );
    }
    for outside in [
        "/Users/me/Downloads/cangie.app",
        "/Volumes/cangie/cangie.app",
        "/ApplicationsOld/cangie.app",
        "/Users/other/Applications/cangie.app",
    ] {
        assert!(
            !inside_applications(Path::new(outside), Some(home)),
            "{outside}"
        );
    }
}

#[test]
fn the_volume_is_the_first_folder_under_volumes() {
    assert_eq!(
        volume_of(Path::new("/Volumes/cangie 1/cangie.app")),
        Some(PathBuf::from("/Volumes/cangie 1"))
    );
    assert_eq!(volume_of(Path::new("/Users/me/Downloads/cangie.app")), None);
}
