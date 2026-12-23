// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    image::Image,
    thumbnail_cache::{ThumbnailCache, cache_name, file_uri, flavor},
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let n = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("lawn-thumb-test-{}-{n}", std::process::id()));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn uri_names_and_flavors_match_upstream_compatibility_vectors() {
    let uri = file_uri(Path::new("/tmp/cutefish-toolkit-thumbnail-test/a b[1].png"));
    assert_eq!(
        uri,
        "file:///tmp/cutefish-toolkit-thumbnail-test/a%20b[1].png"
    );
    assert_eq!(cache_name(&uri), "c32fda64f3ffbd3ab831d5adc027bd5e.png");
    assert_eq!(
        cache_name(&file_uri(Path::new(
            "/tmp/cutefish-toolkit-thumbnail-test/broken.png"
        ))),
        "7727b713e72d1077247ab07020b1c845.png"
    );
    assert_eq!(flavor(0, 10), None);
    assert_eq!(flavor(128, 10), Some((128, "normal")));
    assert_eq!(flavor(256, 10), Some((256, "large")));
    assert_eq!(flavor(12, 257), Some((512, "x-large")));
    assert_eq!(flavor(9999, 10), Some((1024, "xx-large")));
}
#[test]
fn caches_metadata_permissions_replacement_and_failure_without_recursion() {
    let tmp = Temp::new();
    let root = tmp.0.join("cache/thumbnails");
    let cache = ThumbnailCache::new(&root);
    let src = tmp.0.join("a b[1].png");
    assert!(Image::new(300, 150).save_png(&src));
    let n = cache_name(&file_uri(&src));
    let first = cache.request(&src, 200, 100).unwrap();
    assert_eq!((first.width(), first.height()), (256, 128));
    let cached = root.join("large").join(&n);
    assert!(cached.is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            cached.metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(root.metadata().unwrap().permissions().mode() & 0o777, 0o700);
    }
    let im = fs::read(&cached).unwrap();
    let mut r = png::Decoder::new(std::io::Cursor::new(&im))
        .read_info()
        .unwrap();
    r.finish().unwrap();
    assert!(
        r.info()
            .uncompressed_latin1_text
            .iter()
            .any(|c| c.keyword == "Thumb::URI" && c.text == file_uri(&src))
    );
    assert!(
        r.info()
            .uncompressed_latin1_text
            .iter()
            .any(|c| c.keyword == "Thumb::MTime")
    );
    assert_eq!(cache.request(&src, 200, 100), Some(first));
    assert!(!root.join("normal").exists());
    cache.request(&cached, 32, 32).unwrap();
    assert!(!root.join("normal").exists());
    fs::write(&src, b"broken").unwrap();
    assert!(cache.request(&src, 200, 100).is_none());
    let fail = root.join("fail/cutefish").join(&n);
    assert!(fail.is_file());
    assert!(Image::new(16, 32).save_png(&src));
    let fixed = cache.request(&src, 200, 100).unwrap();
    assert_eq!((fixed.width(), fixed.height()), (128, 256));
    fs::remove_file(&src).unwrap();
    assert!(cache.request(&src, 100, 100).is_none());
}
#[test]
fn existing_unwritable_cache_does_not_hide_the_thumbnail() {
    let t = Temp::new();
    let root = t.0.join("not-a-directory");
    fs::write(&root, b"file").unwrap();
    let p = t.0.join("image.png");
    Image::new(20, 10).save_png(&p);
    let thumb = ThumbnailCache::new(root).request(p, 64, 64).unwrap();
    assert_eq!((thumb.width(), thumb.height()), (128, 64));
}
