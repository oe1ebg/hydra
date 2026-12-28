## Context

The open of `show` follows a check of the path type. A pipe that takes the place of the file between the two steps
makes the open wait for a writer.

## Decisions

1. **Check, open without waiting, check again.** The type is checked before the open, because H13.18 forbids the
   open of a device. The open then sets the flag that does not wait (`O_NONBLOCK`), and the type and size of the
   opened file are checked again. No dependency is added: the product declares the flag value for each Unix target
   (Linux and Android, except the architectures with another value; macOS, iOS and the BSDs). On a target with no
   declared value, the check before the open and the check of the opened file stay as they were.
2. **Header texts.** The text of a header value ends at its first zero byte. The bytes after it show by count only
   (`rest_length`). The cut is in the product and in the render option; the file module of the pack (H7.9) does not
   change. In the codeplug document the three fields change only when `hide_unknown_content` is on, so the default
   document stays the same (H11.6).
3. **Tables.** The product asks the pack whether a layout has tables (`tables::has_tables`) and for the layout of a
   name (`LayoutId::from_name`). The product holds no list of layouts.

## Rejected alternatives

- A crate for the open flag: a new dependency for one constant.
- No check before the open: `show` would open a device or a pipe before it refuses it.

## Consequences

- A target with no declared flag keeps the old race for a pipe that is swapped in after the check.
