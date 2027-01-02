## ADDED Requirements

### Requirement: H14.39 Audiences
The page SHALL start in the local view and SHALL have exactly one switch, labelled "For another person", that selects the shared view. No parameter, option or control SHALL reveal a hidden value. Secret and private values, the radio ID among them, SHALL stay hidden in both views (capability `secret-data`).

Tests: `starts in the local view with the tables, and the switch gives the shared view without tables` (page tests), `no_planted_pattern_shows_in_any_form`

#### Scenario: Switch
- **WHEN** a user chooses a file and then turns the switch on and off
- **THEN** the page shows the local object, then the shared object, then the local object again, for the same bytes

#### Scenario: Render options
- **WHEN** the product renders a file for either audience
- **THEN** `reveal_hidden` is off and `hide_unknown_content` is on

#### Scenario: Planted patterns
- **WHEN** the function gets synthetic images with planted patterns in hidden ranges and unknown bytes, in either audience
- **THEN** no pattern shows in the value or in the page as text, hex or base64

### Requirement: H14.40 Tables view
A read-only product view SHALL show each member of `codeplug.tables` as one HTML table, with one row for each entry: its position, each decoded field, each mark, each unresolved reference and the status `unconfirmed`. The view SHALL walk the document and hold no list of table, field or node names. It SHALL have no edit control.

Tests: `shows every table of the local document with position, fields, marks and status`, `shows an extra table and an extra field with no change of the view`

#### Scenario: Tables of a saved image
- **WHEN** a user chooses a synthetic image of the layout with tables, in the local view
- **THEN** the page shows a table for each member of `codeplug.tables`, with a row for each entry

#### Scenario: Table that the pack adds
- **WHEN** the document has a table name and a field that no source file names
- **THEN** the view shows both with no change to the view

### Requirement: H14.41 Text rule
The page SHALL render every value from the document as text, never as raw HTML. A value under the key `hex`, a key that ends in `_hex` or the key `after_terminator` SHALL show as `[hex, N bytes]`, as in the text of `show` (H13.13). The kit's marker of a hidden value SHALL show as `[hidden]`.

Tests: `renders markup and control characters as text, never as an element`, `shows hex as a byte count and the hidden marker as [hidden]`

#### Scenario: Markup
- **WHEN** a value holds `<img src=x onerror=1>`
- **THEN** the page shows that text and has no `img` element

#### Scenario: Hex and marker
- **WHEN** a value under `tail_hex` has 2N hex digits, and another value is `{"redacted": true}`
- **THEN** the first shows as `[hex, N bytes]` with no hex digit in the page, and the second as `[hidden]`

### Requirement: H14.42 Private line
The local view SHALL show one line that the output is private and holds names and contacts (the stderr line of a local `show`, H13.16). The shared view SHALL show the line `shared output: names, numbers and contacts are left out` and not the private line.

Tests: `starts in the local view with the tables, and the switch gives the shared view without tables` (page tests), `gives the private line and no left-out line in the local view` (adapter tests)

#### Scenario: Lines
- **WHEN** a user chooses a file, and then turns the switch on
- **THEN** the local view shows the private line once and not the shared line, and the shared view shows the shared line and not the private line

## MODIFIED Requirements

### Requirement: H14.4 Wasm function
The wasm crate of the product SHALL export exactly one function to the page, `show`. It SHALL take the bytes of one file and one flag `shared`, and return the JSON text with exactly the members `file` and `codeplug`: the value of `hydra show --json` with the flag off, of `hydra show --shared --json` with it on. A native function SHALL return the same value.

Tests: `the_function_gives_the_value_of_show_json_for_every_synthetic_file_in_both_audiences`

#### Scenario: Document module
- **WHEN** the product builds the local object and the shared object
- **THEN** both come from its document module, which the wasm crate includes by path

#### Scenario: Same value as show
- **WHEN** the function gets the bytes of each synthetic file that `show` accepts, with the flag off and with the flag on
- **THEN** its value equals the stdout JSON of `hydra show --json` and of `hydra show --shared --json` on the same file, also under another file name

### Requirement: H14.8 File chooser and views
The page SHALL let a user choose one file with a file chooser that has no extension filter. It SHALL show the result with the views Overview and FindingsTable of `rigpack-ui` and the read-only product Tables view. In the shared view, the page SHALL show no table.

Tests: `has a file chooser without an extension filter`, `has only the file chooser and the switch as inputs, and no other control` (page tests)

#### Scenario: Saved image
- **WHEN** a user chooses a synthetic saved image and turns the switch on
- **THEN** the page has no table of `codeplug.tables` and shows the shared line and the line that the tables are left out of shared output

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

### Requirement: H14.12 No device API in the built page
The built page SHALL contain no access to `navigator.usb`, `navigator.serial`, `navigator.hid` or `navigator.bluetooth`, in the dot form, the optional chaining form or the bracket form. The generated binding of the wasm module SHALL export only the function `show`, which takes the bytes and the flag `shared`.

Tests: `test_each_form_of_a_device_call_fails`, `test_the_words_alone_pass`, `test_another_exported_function_fails`, `test_the_old_signature_without_the_flag_fails`

#### Scenario: Device call planted
- **WHEN** a built file holds `navigator?.usb` or another form
- **THEN** `tools/check_web_build.py built` fails

#### Scenario: Second function
- **WHEN** the binding exports a function besides `show`, or `show` has no flag
- **THEN** `tools/check_web_build.py binding` fails

### Requirement: H14.17 Adapter: views only
The page SHALL mount only the kit views Overview and FindingsTable and the product's read-only Tables view. It SHALL mount no kit shell, ChannelGrid or EntryTable, and SHALL create no kit session. An adapter in the product SHALL build the `SessionState` for both audiences.

Tests: `builds the session state itself: a source file of the chosen bytes, facts, layout and audience` (`web/app/tests/adapter.test.ts`)

#### Scenario: State
- **WHEN** the adapter maps a local object and a shared object
- **THEN** each state has a source file of the chosen bytes, the facts, the layout and the audience, and no edit

### Requirement: H14.24 README
The README SHALL have a section "Web app" that says the page is on the GitHub Pages site of this repository, where a reader finds its link, and the entries of the site: the index, `main/`, `pr/N/` and `release/TAG/`. It SHALL name the tables and the two views, and say that hidden values stay hidden. It SHALL write no Pages address. `docs/RELEASING.md` SHALL describe the release page.

Tests: `the_readme_has_the_web_app_section`, `the_pages_host_is_never_written_with_a_subdomain`

#### Scenario: Section
- **WHEN** the README is read
- **THEN** the section Web app names GitHub Pages, the About box, Deployments and the entries, and has no Pages address

#### Scenario: No subdomain of the Pages host
- **WHEN** the README, the Pages workflow, the Pages scripts and their tests, the web sources, the spec and its archived changes are scanned
- **THEN** none holds the Pages host with a subdomain

#### Scenario: Statements
- **WHEN** the README section is read
- **THEN** it names the four tables, the local view, the shared view and the switch, says that hidden values stay hidden in both views, that the file stays in the browser and that the page does not connect to a radio

## REMOVED Requirements

### Requirement: H14.7 Shared view only
**Reason**: The page has a local view and a shared view. H14.39 replaces this requirement, and the ID H14.7 is never used again.
**Migration**: H14.39 holds the rule that no parameter, option or control reveals a hidden value.
