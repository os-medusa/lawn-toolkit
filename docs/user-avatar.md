# User avatar

`ui::user_avatar::UserAvatar` is a passive account image for profile
and login-related UI. It composes gpui-base Avatar, AvatarImage and
AvatarFallback with a named native accessibility image role, Lawn
colors, a circular clip, and an application-provided fallback string.

```rust
use lawn_toolkit::ui::user_avatar::UserAvatar;
let avatar = UserAvatar::new("account-avatar", "Demo user", "DU")
    .diameter(48.0);
let avatar_with_photo = avatar.image(decoded_raster);
```

Supply the full accessible account name and localized fallback initials.
The default logical diameter is 40 px; accepted finite sizes have a
12 px minimum. Invalid sizes use the default. The optional photo is a
ready Lawn `RasterImage`, with its retained native renderer handle:
the component performs no loading, network request or file decoding.
A null/invalid raster selects the same fallback slot as no photo.
A ready photo uses a centered cover crop within the circle, with no
stretching. The rendered avatar is not interactive; place it inside an
application-owned action if needed.

This wrapper does not promise fallback after an arbitrary async Base
image source fails. It deliberately accepts a decoded image only, so
the image/fallback selection has one clear owner. Static images and
initials require no animation frames.
