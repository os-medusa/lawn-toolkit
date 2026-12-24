# Thumbnail cache

`ImageView::set_thumbnail(true)` opts a file-backed view into the existing
freedesktop thumbnail cache in `$HOME/.cache/thumbnails`. It stays off by
default. Inject a directory with `set_thumbnail_cache(Some(&cache))`, or call
`ThumbnailCache::request` directly outside the UI. Native GPUI assets perform
the file work and return the thumbnail's pixel size on completion.

The cache preserves the original URI filename convention, 128/256/512/1024 px
flavours, PNG URI/mtime/size metadata, and `fail/cutefish` markers.
Cached files are not recursively thumbnailed. Files are atomically renamed
with owner-only permissions. An unwritable cache doesn't prevent a decodable
thumbnail from being shown. Only formats supported by the image decoder can
produce thumbnails; it does not run external thumbnailer programs.

## Using a generator outside Toolkit

Applications and Files can use the same cache without trying to decode a PDF,
video, font or application bundle as a native image first.

- `lookup(path, width, height)` validates existing PNG metadata and returns
  `CacheLookup::Hit(Thumbnail)`, `Failed` (a valid negative marker), or `Miss`.
  It never runs a decoder on the source or creates cache directories/files.
- `request_with(path, width, height, generator)` calls the provided generator
  only on a miss. The generator receives the absolute source path and the
  selected maximum cache flavor edge. It returns `Generation::Image(image)`,
  `Failed` for a completed negative result, or `Unavailable` for skipped and
  transient failures, where no failure marker should be written. Oversized
  images are reduced proportionally, not stretched.
- A successful result includes the actual cached PNG path when publication
  succeeded, or `None` if caching was disabled/unwritable. The image is still
  available if it could be generated but not cached.
- Regular files and directories recognized by `base::application_bundle`
  are supported by these two APIs. General directories are excluded.
  The original built-in `request` remains regular-file-only.
- Source identity, length, mtime and (on Unix) ctime are checked around
  generation and before the atomic publication. If the source changes
  while the callback runs, neither stale success nor stale failure is
  published. The compatible cache on disk still uses the original
  whole-second mtime and size; it is not a content-hash or a directory-tree
  change detector. An independently valid cached result can supersede a
  previous fail marker. The caller owns external process management and
  selects whether a completed failure should be cached.

```rust,ignore
use lawn_toolkit::ui::thumbnail_cache::{CacheLookup, Generation, ThumbnailCache};
let cache = ThumbnailCache::default();
if let CacheLookup::Hit(cached) = cache.lookup(source, 256, 256) {
    // cached.image and cached.path refer to the validated cached PNG.
}
let result = cache.request_with(source, 256, 256, |path, edge| {
    match render_with_selected_handler(path, edge) {
        Ok(image) => Generation::Image(image),
        Err(HandlerError::Failed) => Generation::Failed,
        Err(HandlerError::Unavailable) => Generation::Unavailable,
    }
});
```

No GPUI dependency or second cache is needed. Toolkit does not automatically
execute installed thumbnailer commands; Files owns the descriptor and process
policy. The public APIs enable its later integration, but do not change
the independently pinned Lawn Framework.
