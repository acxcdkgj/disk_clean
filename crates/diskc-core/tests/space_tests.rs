mod common;

use common::{Sandbox, junction, never_cancel, remove_link, write};
use diskc_core::space::{self, SpaceError};

#[test]
fn scan_lists_folders_and_files_by_size() {
    let s = Sandbox::new();
    let root = s.root.join("space");
    write(&root.join("big.bin"), &vec![1u8; 1000]);
    write(&root.join("small.bin"), &[1u8; 10]);
    write(&root.join("subA").join("a.bin"), &vec![2u8; 500]);
    write(&root.join("subB").join("b.bin"), &vec![3u8; 300]);

    let listing = space::scan(&root, 30, &never_cancel).unwrap();
    assert_eq!(listing.folders.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["subA", "subB"]);
    assert_eq!(listing.folders[0].size, 500);
    assert_eq!(listing.folders[1].size, 300);
    assert!(listing.folders[0].is_dir);
    assert_eq!(listing.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["big.bin", "small.bin"]);
    assert_eq!(listing.files[0].size, 1000);
    assert_eq!(listing.total_size, 1810);
    assert_eq!(listing.direct_files_size, 1010);
    assert!(listing.free_bytes.is_some() && listing.capacity_bytes.is_some(), "the drive reports its free space");

    let limited = space::scan(&root, 1, &never_cancel).unwrap();
    assert_eq!(limited.files.len(), 1);
}

#[test]
fn scan_does_not_follow_junctions_or_count_them() {
    let s = Sandbox::new();
    let root = s.root.join("space");
    let real = root.join("real");
    write(&real.join("old.bin"), &vec![1u8; 100]);
    let link = root.join("link");
    if !junction(&link, &real) {
        return;
    }

    let listing = space::scan(&root, 30, &never_cancel).unwrap();
    assert_eq!(listing.total_size, 100, "the junction is not counted twice");
    let linked = listing.folders.iter().find(|f| f.name == "link").unwrap();
    assert_eq!(linked.size, 0);
    assert_eq!(linked.note.as_deref(), Some("链接，已跳过"));
    let real_node = listing.folders.iter().find(|f| f.name == "real").unwrap();
    assert_eq!(real_node.size, 100);
    assert_eq!(real_node.note, None);
    remove_link(&link);
}

#[test]
fn missing_folder_is_reported() {
    let s = Sandbox::new();
    let err = space::scan(&s.root.join("does-not-exist"), 30, &never_cancel).unwrap_err();
    assert!(matches!(err, SpaceError::NotFound(_)));
    assert!(space::drives().iter().all(|d| d.len() == 3 && d.ends_with(":\\")));
}
