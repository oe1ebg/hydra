## Decisions

- Only a call with no argument after the program name is a bare call. `hydra --json` alone stays a usage error.
- The bare call runs the kit's `run` with the program name and `--help`. The kit has no help on a bare call, so this is a bridge.
- The kit's text of the ambiguous error starts with the error class (`io: device-ambiguous: ...`). It stays the detail unchanged.
