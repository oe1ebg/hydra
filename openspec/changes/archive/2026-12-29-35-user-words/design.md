## Context

The three commands printed the pack's internal names. The owner wants user words, with no change to the pack.

## Decisions

- One product module (`names`) holds every user name and every user message of an error. Other product files call it.
- `show` maps the pack's render document after the render. The pack still decides whether a layout has tables: the
  text formatter turns the user name of the layout back into the pack's layout and asks the pack.
- An error that has a user message keeps the kit's text as detail. An error without a user message keeps its output.
- The no-device error keeps the JSON code `io`, because that is the kit's code at the pinned commit and codes stay.
- The code `family-not-first` holds the word first. Codes stay, so the word check leaves out the code member.
- The layout names of the older radios are proposals made from words that the repository holds already.

## Rejected

- Renaming in the pack: the pack's names are in its specs and dictionary, and the request keeps them.
- Changing the codes: scripts can depend on them.

## Consequences

- The members family and model_status are gone from the JSON of `radio-info` and `radio-read`.
