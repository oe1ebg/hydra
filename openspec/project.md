# hydra: project

The purpose, the standing safety rules, the stages and the list of capabilities. The requirements are in
`openspec/specs/<capability>/spec.md`. The rules of `AGENTS.md` override this file.

## Purpose

hydra reads the full codeplug of the radio models that are verified, from the radio and from codeplug files
saved by the vendor software. It also reads variants that are not verified, without a hard failure, and it
reports what it could not identify, so that the pack can be improved.

## Safety rules

Every change on a safety path cites these IDs.

- **S1** Every frame goes through the rigpack gate. The read path admits only the read allowlist of the pack.
- **S2** No write path exists before the owner decides it. Dry run is the default.
- **S3** A live session with a real radio needs the owner's go in that session. No check talks to a radio.
- **S4** A codeplug read from a radio whose model is not verified needs an explicit opt-in of the user. The
  identity queries need none.
- **S5** A device with a USB product id that is not listed, or in its firmware-loader mode, gets no frame.

## Requirement IDs

Each requirement title starts with an ID `H<capability number>.<n>`, for example
`### Requirement: H1.2 No radio data`. An ID is never used again for a different rule.

## Stages

| Stage | Content |
|---|---|
| Bootstrap | Tooling only. No behaviour. |
| 1 | The first radio family: identity and codeplug read from the radio, vendor files, decode, findings. |
| 2 | The second, older radio family: its read sequence and its layouts. Facts from one radio are marked unconfirmed. |

A write path, an editor and live reads on Windows are not in these stages.

## Capabilities

| No. | Capability | Content | Stage |
|---|---|---|---|
| 1 | `repository-tooling` | Checks, deny list, data guard, kit pin | Bootstrap |
| 2 | `usb-discovery` | Find devices, select the interface and endpoints by product id, refuse the rest. Sends nothing. | 1 |
| 3 | `frame-protocol` | The frame layers, checksums, packet numbers, reply matching, timeouts | 1 |
| 4 | `read-gate` | The read allowlist, the frame classes that are never sent, leaving the read mode after a failure | 1 |
| 5 | `radio-identity` | Identity queries, family detection before a read, model status, family patterns, private identity values | 1 |
| 6 | `codeplug-read` | The read sequence of each family, the opt-in rule, the saved image | 1, 2 |
| 7 | `vendor-file` | Open codeplug files of the vendor software, and raw images | 1 |
| 8 | `image-directory` | The directory inside an image, record sizes from the image, live and stale records, references | 1 |
| 9 | `layout-resolution` | Layout from the image structure, shorter records, unknown bytes kept without loss | 1, 2 |
| 10 | `codeplug-tables` | Channels, contacts, zones, lists, settings pages | 1, 2 |
| 11 | `secret-data` | Secret and private regions, redaction by default | 1 |
| 12 | `findings` | What hydra reports about a model, bytes, values or answers it does not know, and what a report hides | 1 |
| 13 | `product-cli` | The product built from the kit: commands, options, exit codes | 1 |
| 14 | `product-web` | A page on GitHub Pages that shows a vendor file or a saved image with its tables, in the local view or the shared view, in the browser | 1 |
