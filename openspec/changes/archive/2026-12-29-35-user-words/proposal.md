## Why

The output, the help and the errors of the three commands used the pack's internal names (family, first, model_status,
layout names) and the kit's technical error text. A user could not tell what happened or what to do. The owner approved
user words for them.

## What Changes

- A new product module maps the internal names to user names in one place: series, layouts, status texts, the radio
  name and the size in MB (H13.21).
- `radio-info` and `radio-read` show the approved lines. Their JSON renames family to series and model_status to
  status and adds radio (H13.4, H6.17).
- `show` gives the codeplug with user layout names and series in place of family in the layout findings (H13.9,
  H13.13, H13.15).
- The errors a user can meet get a message that says what happened and what to do next. The technical text follows as
  detail, in JSON in the new member detail. Error codes and exit codes do not change (H13.20, H13.24).
- No internal phrase in the output (H13.22). New help texts (H13.23). The README shows the new output (H13.25).
- The owner's change to the approved specification: the texts of unverified and unknown are both `not tested with
  hydra yet`. The JSON values stay.

## Out of scope

The pack, its dictionary and its specs. A frame, the gate, the allowlist. A write path. The error codes and the exit
codes. The no-device JSON code stays `io`, as the kit gives it at the pinned commit.

## Kit layers used

The kit CLI, the driver error and its JSON form, and the fake USB. No kit change.
