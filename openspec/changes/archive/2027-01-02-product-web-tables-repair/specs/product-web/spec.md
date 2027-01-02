## MODIFIED Requirements

### Requirement: H14.9 Overview
Overview SHALL show the file name, size, file facts, layout and audience. With no tables in the document it SHALL show the reason line of `show`. It SHALL show the shared line only in the shared view, and a line with place and length, no content, for each unknown-bytes entry.

Tests: `shows the reason line for a layout that has no tables and for one that is not known, in both views`, `shows no tables and the reason line for a file whose layout is not known, in both views` (page tests)

#### Scenario: Vendor file
- **WHEN** a user chooses the synthetic vendor file with the second extension
- **THEN** both views show the file facts, the layout and `tables: none (the layout is not known)`

#### Scenario: Tables left out
- **WHEN** a user chooses a synthetic image of the layout with tables and turns the switch on
- **THEN** Overview shows `tables: left out of shared output`, and in the local view it shows no reason line

#### Scenario: Layout without tables
- **WHEN** a user chooses a synthetic image of a known layout without tables
- **THEN** both views show `tables: none (the layout has no tables)`

#### Scenario: Saved image of an unknown layout
- **WHEN** a user chooses the synthetic saved image whose deciding node is absent
- **THEN** neither view has a tables section, both show `tables: none (the layout is not known)`, the local view shows the private line, and the shared view shows the shared line

### Requirement: H14.39 Audiences
The page SHALL start in the local view with one switch, "For another person", for the shared view. No parameter, option or control SHALL reveal a hidden value: secret and private values stay hidden in both views (`secret-data`).

Tests: `starts in the local view with the tables, and the switch gives the shared view without tables`, `shows no planted pattern and no hex digit of a key in either view` (page tests), `no_planted_pattern_shows_in_any_form`

#### Scenario: Switch
- **WHEN** a user chooses a file and then turns the switch on and off
- **THEN** the page shows the local object, then the shared object, then the local object again, for the same bytes

#### Scenario: Render options
- **WHEN** the product renders a file for either audience
- **THEN** `reveal_hidden` is off and `hide_unknown_content` is on

#### Scenario: Planted patterns
- **WHEN** a test writes a known pattern in memory into a hidden range of a synthetic image, and the pattern is in the input
- **THEN** the control, which renders the image with the hidden marker off, finds the pattern, and no pattern shows in the value of either view or in the page as text, hex or base64

### Requirement: H14.42 Private line
The local view SHALL show the line `note: this output is private: it holds names and contacts; the switch "For another person" makes output for another person`. The shared view SHALL show the shared line and not the private line.

Tests: `the intro and the private line fit the chosen view and name the switch, not a command flag` (page tests), `gives the private line and no left-out line in the local view` (adapter tests)

#### Scenario: Lines
- **WHEN** a user chooses a file, and then turns the switch on
- **THEN** the local view shows the private line once and not the shared line, and the shared view shows the shared line and not the private line

#### Scenario: Words of the line
- **WHEN** the local stderr line of `show` (H13.16) is compared with the private line
- **THEN** they differ only in `--shared`, which the page line replaces with `the switch "For another person"`

## ADDED Requirements

### Requirement: H14.43 Intro of the view
The intro paragraph of the page SHALL fit the chosen view and name the switch "For another person", not a command flag. Both texts say that the file stays in the browser and that the page does not connect to a radio.

Tests: `the intro and the private line fit the chosen view and name the switch, not a command flag` (page tests)

#### Scenario: Local view
- **WHEN** the page starts, or a user turns the switch off
- **THEN** the intro says `The view is local`, that it holds names and contacts, and that the switch gives the shared view, which leaves names, numbers and contacts out

#### Scenario: Shared view
- **WHEN** a user turns the switch on
- **THEN** the intro says `The view is shared`, that names, numbers and contacts are left out, and that turning off the switch gives the local view; no text of the page holds `--shared`

### Requirement: H14.44 Texts of the product on the page
Every text that the page copies from the product SHALL equal the product's text: the shared line, the three reason lines, the private line and the rule of the hex keys with its form `[hex, N bytes]`. Tests SHALL take the expected value from the product, not from a literal.

Tests: `the_adapter_of_the_page_has_the_texts_of_the_product`, `the_hex_key_rule_of_the_adapter_is_the_rule_of_the_product`

#### Scenario: Text of the product changes
- **WHEN** the product's shared line, a reason line, the local stderr line or the hex-key rule changes and the adapter does not
- **THEN** the test fails
