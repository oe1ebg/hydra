## Context

Issue 54 asks for a page at the Pages address of the repository. The owner decided on 2027-01-01 that the page shows the
document with the views of `rigpack-ui`, not with a product view, and that a gap of the kit is closed by the smallest
adapter in the product. The owner also accepted that the product has its own wasm crate. No change of the kit is needed,
so the run does not stop.

## Kit gaps

The kit at the pin has seven gaps for this page. The adapter (`web/app/src/adapter.ts`) and the page close each one.

1. **Every kit shell offers Read and edit controls.** The shells `App`, `AdvancedShell` and `SimplifiedShell` of
   `rigpack-ui` show the radio entry `RadioPanel` (Read) and the edit controls. The page mounts only the views `Overview`
   and `FindingsTable`, in a small product frame with a file chooser.
2. **The kit session opens a file with a lossless export and has no shared audience.** The type `SessionState` is filled
   by `createSession(api).open(...)`. The adapter builds a `SessionState` itself and the page creates no session.
3. **The runtime of `rigpack-js` holds device calls, and the kit's wasm binding exports identify, read and write.** The
   page imports `rigpack-js` for types only (`import type`). The product has its own wasm crate on `wasm-bindgen` and does
   not use `rigpack-wasm`. This departs from `docs/DEVELOPMENT.md` of the kit ("Using the JS packages from a product")
   and from the issue, which says "on `rigpack-wasm`".
4. **The kit `Finding` does not fit the findings of hydra.** The type `Finding` needs `severity`, `rule`, `region`,
   `offset` and `message`, and its `code` matches `^[a-z][a-z-]*[a-z]$`. The findings of hydra are names with
   underscores (file) or `{kind, module, node}` (codeplug). The adapter sets `severity` to `warning`, `rule` to `file` or
   `codeplug`, `region` from the module and node (or `file` or `codeplug`), `offset` to `null`, `message` to the name and
   `code` to the name with hyphens.
5. **No read-only kit view shows byte ranges without their content.** `BytesView` shows hex. Each entry of unknown bytes
   becomes one note in `inputReport.notes`, which `Overview` shows: the place, the offset and the length, with no content.
6. **No kit view shows a refusal without a session.** The adapter sets `infoError` of the state to the message and the
   code. `Overview` shows it as `The file facts are missing: <message> (<code>)`.
7. **`Overview` takes the size from the source bytes** (`st.source.bytes.length`). The adapter passes the chosen bytes.
   They stay in memory on the page.

## Decisions

- **Views.** The page mounts `Overview` and `FindingsTable`. `Overview` shows the name, the size and the facts, the layout
  and the audience (as rows of `info`) and the notes. `FindingsTable` shows the findings of the file and of the codeplug.
- **Wasm result.** The function returns both members of `show --shared --json`, `file` and `codeplug`, as one JSON text.
  The owner's first text said "only the codeplug member". Overview needs the file facts, and FindingsTable needs the
  file findings, so the function returns both. The error of a refusal has the members `code` and `message`.
- **One module for show and the wasm crate.** `product/src/document.rs` holds the file facts, the refusal texts, the limit and
  the build of the object. It has no file system access. The wasm crate includes it and `names.rs` by path (`#[path]`), so
  the user names of H13.21 stay in one place and no new crate exists.
- **Severity.** The severity `warning` is the choice of the adapter. `show` has no severity. Its findings are names.
- **The reason line of the tables.** The shared document has no tables, and the show object has no member for the reason.
  The adapter derives the line from the layout name, with the three lines that `hydra show --shared` writes. A test of the
  wasm crate compares the words of the adapter with the product (`the_adapter_of_the_page_has_the_reason_lines_and_the_layout_name_that_show_has`).
- **Unsafe code.** The workspace forbids unsafe code, and the macros of `wasm-bindgen` expand to it. Only the wasm crate
  has its own `[lints]`: `unsafe_code = "deny"`, with one `allow` for the module `glue`.
- **No new crate in Cargo.lock.** The function returns the JSON as a string, so `serde-wasm-bindgen` is not needed.
  `wasm-bindgen` is a direct dependency at the version that the lock file already holds.
- **Security.** The built index page sets a Content-Security-Policy with `connect-src 'self'`. The checks scan the
  built files for `navigator.usb`, `navigator.serial`, `navigator.hid` and `navigator.bluetooth` in the dot form, the
  optional chaining form and the bracket form.
- **pnpm.** pnpm 12 runs the build of a git dependency only when `pnpm-workspace.yaml` allows it under its full
  specifier. The file allows `rigpack-js` only. The lock file is committed and the install uses `--frozen-lockfile`.
- **Workflow.** The build job has `contents: read`. The deploy job has `pages: write` and `id-token: write`, the
  environment `github-pages`, and runs only on a push to main. `configure-pages` runs in the deploy job, which has the
  Pages permission.
- **Second extension.** The generator writes a copy of the plain valid container as `plain_second_extension.rcdx`. The
  kind comes from the content, so the file opens as a plain container.

## Rejected

- A product view that walks the document (the owner decided against it).
- The kit's shell with hidden controls: every shell keeps the Read entry.
- The kit's wasm binding: it always exports identify, read and write.
- A second copy of the names module in the wasm crate.
- Deploying with a REST API call in a run step.

## Consequences

- Only the first deployment can prove these points: the Pages source of the repository is set to GitHub Actions, the
  deploy job gets its token and the environment, the page loads at the Pages address, and the Content-Security-Policy
  works with the live wasm load.
- The built page is about 60 kB of script and 340 kB of wasm.
