## MODIFIED Requirements

### Requirement: H14.9 Overview
Overview SHALL show the file name, the size, the file facts, the layout and the audience. When the document has no tables, it SHALL show the reason line of `show` for that audience. It SHALL show the shared line only in the shared view, and one line for each unknown-bytes entry with its place and length and no content.

Tests: `shows the reason line for a layout that has no tables and for one that is not known, in both views` (page tests)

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

Test: `shows no tables and the reason line for a file whose layout is not known, in both views` (page tests)

### Requirement: H14.39 Audiences
The page SHALL start in the local view and SHALL have exactly one switch, labelled "For another person", that selects the shared view. No parameter, option or control SHALL reveal a hidden value. Secret and private values, the radio ID among them, SHALL stay hidden in both views (capability `secret-data`).

Tests: `starts in the local view with the tables, and the switch gives the shared view without tables`, `no_planted_pattern_shows_in_any_form`

#### Scenario: Switch
- **WHEN** a user chooses a file and then turns the switch on and off
- **THEN** the page shows the local object, then the shared object, then the local object again, for the same bytes

#### Scenario: Render options
- **WHEN** the product renders a file for either audience
- **THEN** `reveal_hidden` is off and `hide_unknown_content` is on

#### Scenario: Planted patterns
- **WHEN** the function gets synthetic images with planted patterns in hidden ranges and unknown bytes, in either audience, and a test writes a known pattern in memory into a hidden range of each image, and the pattern is in the input
- **THEN** no pattern shows in the value or in the page as text, hex or base64, and the control, which renders the image with the hidden marker off, finds the pattern

Test: `shows no planted pattern and no hex digit of a key in either view` (page tests, three images, each with its control)

### Requirement: H14.44 Texts of the product on the page
Every text that the page copies from the product SHALL equal the product's text: the shared line, the three reason lines, the private line and the rule of the hex keys with its form `[hex, N bytes]`. Tests SHALL take the expected value from the product, not from a literal.

Tests: `the_adapter_of_the_page_has_the_texts_of_the_product`, `the_hex_key_rule_of_the_product_gives_the_table_of_probes`

#### Scenario: Text of the product changes
- **WHEN** the product's shared line, a reason line, the local stderr line or the hex-key rule changes and the adapter does not
- **THEN** the test fails

#### Scenario: Hex-key rule
- **WHEN** the rule of the adapter changes and the rule of the product does not, or the reverse
- **THEN** the page-side test or the Rust test fails, because both check the one table of probe keys

Tests: `the_hex_key_rule_of_the_product_gives_the_table_of_probes` (Rust) and `gives the table of probe keys that the product gives, and the form of a hex value` (adapter tests) read the table `web/app/tests/hex-key-probes.json`; the adapter test uses the exported `isHexKey` and `inlineText`
