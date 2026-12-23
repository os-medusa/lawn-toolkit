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
