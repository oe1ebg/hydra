## Context

The pack lists a second verified model. H6.13 compares the model string in the stream header with the identify answer,
so a full synthetic read of the second model needs a stream whose header holds its text.

## Decisions

1. **One more generated pair.** The generator makes `image_listed_2` with the second model text at 0x3C (28 bytes, no
   zero byte), and the MANIFEST lists it. The alternative, a test that stops at the model compare against the first
   model's stream, shows no full read. The owner approved the pair. The existing pairs do not change.
2. **Purpose texts by hand.** OpenSpec deltas carry only requirements, so the Purpose texts of the two capabilities are
   edited directly in the main spec files.
3. **Archive.** The archive is never edited.

## Safety

The read allowlist, the deny entries, the protocol declaration and the frames stay the same. The write set stays empty.
Every frame goes through the rigpack gate (S1, S2, S4). In the driver of the proto path, only the test module changes.
