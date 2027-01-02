## ADDED Requirements

### Requirement: H14.45 Example button
The page SHALL have one native `<button type="button">` named `Show an example file`, after the switch. A press SHALL show the example bytes as a chosen file named `generated-example.sample`, by the same update: the same `show` function, flag and views.

Tests: `the example button shows the example through the same function as a chosen file`, `the example shows the tables in the local view and the shared line in the shared view` (page tests)

#### Scenario: Press and switch
- **WHEN** a user presses the button, turns the switch on, and turns it off
- **THEN** the page shows the tables and the private line, then no table and the shared line, then the tables again

### Requirement: H14.46 Example file
The example SHALL be the synthetic conformance sample of the tables directory case. The page SHALL reference it from its place as a build-time asset, with no second copy in the tree, and SHALL NOT inline it as a `data:` URL. The page SHALL load it with one fetch of a relative URL, only after the button is pressed, and SHALL make no other request.

Tests: `the example makes one request to the own origin and none before the button is pressed` (page tests); the built-file check of the CI script

#### Scenario: Request
- **WHEN** the page is rendered, and then a user presses the button
- **THEN** fetch has no call before the press and one call after it, to the origin of the page

### Requirement: H14.47 Example notice
While the example is shown, the page SHALL show `This is a generated example file. It is not from a radio and it is not your file.` in both views, as its own paragraph after the controls. A press SHALL clear the file chooser. When the load fails, the alert paragraph SHALL show `The page could not load the example file.`

Tests: `the example shows the notice that it is generated, and a chosen file removes it`, `a failed load of the example shows a message and no document` (page tests)

#### Scenario: Chosen file
- **WHEN** the example is shown and a user chooses a file
- **THEN** the notice is gone

#### Scenario: Intro
- **WHEN** the example is shown
- **THEN** the intro is still the first paragraph of main

#### Scenario: Failed load
- **WHEN** the fetch of the example fails
- **THEN** the page shows the alert text, no Overview, no tables and no notice

## MODIFIED Requirements

### Requirement: H14.8 File chooser and views
The page SHALL let a user choose one file with a file chooser that has no extension filter. It SHALL show the result with the views Overview and FindingsTable of `rigpack-ui` and the read-only product Tables view. In the shared view, the page SHALL show no table. Its controls SHALL be the file chooser, the switch and the example button.

Tests: `has a file chooser without an extension filter`, `has only the file chooser, the switch and the example button as controls` (page tests)

#### Scenario: Saved image
- **WHEN** a user chooses a synthetic saved image and turns the switch on
- **THEN** the page has no table of `codeplug.tables` and shows the shared line and the line that the tables are left out of shared output
