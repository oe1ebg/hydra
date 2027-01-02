## MODIFIED Requirements

### Requirement: H14.8 File chooser and views
The page SHALL let a user choose one file with a file chooser that has no extension filter. It SHALL show the result with the views Overview and FindingsTable of `rigpack-ui` and the read-only product Tables view. In the shared view, the page SHALL show no table. Its controls SHALL be the file chooser, the switch and the example button and nothing else.

Tests: `has a file chooser without an extension filter`, `has only the file chooser, the switch and the example button as controls` (page tests)

#### Scenario: Saved image
- **WHEN** a user chooses a synthetic saved image and turns the switch on
- **THEN** the page has no table of `codeplug.tables` and shows the shared line and the line that the tables are left out of shared output

### Requirement: H14.47 Example notice
While the example bytes are shown, the page SHALL show `This is a generated example file. It is not from a radio and it is not your file.` after the controls, in both views. A press SHALL clear the file chooser. The later action SHALL win: an older result SHALL change no state. The example state SHALL be set only after the update has succeeded; a failed update SHALL show the failure text and no notice. A failed load SHALL show `The page could not load the example file.`


#### Scenario: Chosen file
- **WHEN** the example is shown and a user chooses a file
- **THEN** the notice is gone

#### Scenario: Intro
- **WHEN** the example is shown
- **THEN** the intro is still the first paragraph of main

#### Scenario: Failed load
- **WHEN** the fetch of the example fails
- **THEN** the page shows the alert text, no Overview, no tables and no notice

#### Scenario: Later action
- **WHEN** a user chooses a file while the example loads, or presses the button while a file is read
- **THEN** the later action is shown, and the earlier result is dropped

#### Scenario: Failed show
- **WHEN** the example loads but the update fails
- **THEN** the page shows the failure text and no notice

Tests: `the example shows the notice that it is generated, and a chosen file removes it`, `a failed load of the example shows a message and no document`, `a file chosen while the example loads stays on the page`, `the notice is never shown over a chosen file`, `a failed show of the example shows the failure and no notice`, `pressing the example button clears the file chooser` (page tests)
