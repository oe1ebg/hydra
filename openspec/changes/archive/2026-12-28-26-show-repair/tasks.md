## 1. Pack

- [x] 1.1 Add `header_text`, and let the three header text fields show text and rest length with `hide_unknown_content` on (H11.6).
- [x] 1.2 Add `LayoutId::from_name` and `tables::has_tables`.

## 2. Program

- [x] 2.1 Escape the path in the error line, and word the note for a local run (H13.16).
- [x] 2.2 Open without waiting and check the opened file (H13.8).
- [x] 2.3 Show the header texts up to the first zero byte (H13.10).
- [x] 2.4 Give the reason on the line for no tables (H13.13).

## 3. Tests

- [x] 3.1 Test the escaped path, the open step with a pipe, and no new dependency (H13.8, H13.16).
- [x] 3.2 Test the header texts in the pack and in `show` (H13.10, H11.6).
- [x] 3.3 Test the no-tables lines, the bytes after a name, the findings line and the status in the text (H13.13).
- [x] 3.4 Test the default of the render options (H11.6).
- [x] 3.5 Correct the README and test its words and the one file extension.
- [x] 3.6 `just spec-validate`.
