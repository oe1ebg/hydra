## 1. Pack

- [x] 1.1 Add the render option `hide_unknown_content` (off by default) and apply it to the unknown entries of the local output (H11.6).
- [x] 1.2 Make the synthetic images of the file command in the generator and the MANIFEST (H8.10).

## 2. Program

- [x] 2.1 Add the module `show` with the extension, the file read with its checks, the file facts and the exit codes (H13.7, H13.8, H13.10, H13.12, H13.17, H13.18).
- [x] 2.2 Add the text formatter that walks the document, and the JSON output (H13.9, H13.13, H13.14, H13.15).
- [x] 2.3 Add the audience, the hidden marks and the error report (H13.11, H13.16).

## 3. Tests

- [x] 3.1 Test the arguments, the usage errors and that show is not offered over MCP (H13.7).
- [x] 3.2 Test the file types, the link, the pipe, the limit and the kind by content (H13.8).
- [x] 3.3 Test that the JSON is the render document, for a bare image and for both containers (H13.9, H13.15).
- [x] 3.4 Test the file facts, the display name and the opaque bytes (H13.10).
- [x] 3.5 Test the audiences and that shared output does not change with the records (H13.11).
- [x] 3.6 Test that no hidden or unknown content shows in text or JSON, and that no reveal option exists (H13.12, H11.6).
- [x] 3.7 Test the text: every table, field, mark and reference, a table that is added, no tables, the node counts (H13.13).
- [x] 3.8 Test the escape of text from the file (H13.14).
- [x] 3.9 Test the notice, the error objects and the codes (H13.16).
- [x] 3.10 Test the exit codes with a failing writer (H13.17).
- [x] 3.11 Test that the input and its folder do not change (H13.18).
- [x] 3.12 Test cut files and files with a flipped byte (H13.8).
- [x] 3.13 Test the render option in the pack: place and length only, the marker, the same document when off (H11.6).
- [x] 3.14 Run the tests of H13.1 to H13.6 again with the help that lists show (H13.1).

## 4. Records

- [x] 4.1 Add the README usage of `show`.
- [x] 4.2 Run `just spec-validate`.
- [x] 4.3 Run `just ci`.
