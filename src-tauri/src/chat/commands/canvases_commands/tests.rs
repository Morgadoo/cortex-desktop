use super::*;

#[test]
fn a_video_is_converted_once_and_its_copy_stays_in_the_workspace() {
    let base = tempfile::tempdir().unwrap();
    let (data, outside) = (base.path().join("data"), base.path().join("outside"));
    std::fs::create_dir(&outside).unwrap();
    let workspace = crate::chat::sandbox::Workspace::open(&data, "c1").unwrap();
    workspace.save("videos/a.mp4", b"video").unwrap();
    let convert = |video: &[u8]| Ok([video, b" converted"].concat());
    let copy = playable(&workspace, "videos/a.mp4", convert).unwrap();
    assert_eq!(copy, b"video converted");
    let again = playable(&workspace, "videos/a.mp4", |_| panic!("converted already"));
    assert_eq!(again.unwrap(), copy);
    assert!(playable(&workspace, "videos/b.mp4", convert).is_err());

    // Where its folder is a link the video still plays, and nothing is kept.
    let kept = crate::chat::sandbox::workspace(&data, "c1")
        .unwrap()
        .join(".playable");
    std::fs::remove_dir_all(&kept).unwrap();
    std::os::unix::fs::symlink(&outside, &kept).unwrap();
    std::fs::write(outside.join("videos_a.mp4.ogv"), "another").unwrap();
    let copy = playable(&workspace, "videos/a.mp4", convert).unwrap();
    assert_eq!(copy, b"video converted");
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 1);
    assert_eq!(
        std::fs::read_to_string(outside.join("videos_a.mp4.ogv")).unwrap(),
        "another"
    );
}
