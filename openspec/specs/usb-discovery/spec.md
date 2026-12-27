# usb-discovery Specification

## Purpose

The USB devices that hydra accepts, and what happens at session start. The pack declares the vendor id and the
table of known product ids with their interface and endpoints. The kit's opener applies the table, and it refuses
every other device with a stated reason before any claim and before any frame (safety rules S1 and S5). This
capability sends nothing. Linux and macOS are the supported hosts; Windows is out of scope. The listing command
comes later with `product-cli`.

## Requirements

### Requirement: H2.1 Declared radios
The pack SHALL declare vendor id 0x238B and a table of known product ids in the `usb` object of its protocol
declaration, with a confirmation mark and a generic source kind (radio) for each row. The table SHALL hold the
rows of the first scenario and no other. The pack SHALL NOT copy the kit's USB settings type, device search or opener.

Tests: `the_spec_*`, `the_table_*`, `the_rows_*` and `no_endpoint_0x82_*` in `tests/usb_discovery.rs`

#### Scenario: The rows
- **WHEN** the table is read
- **THEN** it holds 0x0A11 (first family, interface 2, OUT 0x01, IN 0x81, confirmed) and 0x0A12 (second platform with the same framing, interface 5, OUT 0x02, IN 0x82, unconfirmed because one radio showed it)
- **AND** it holds no row for 0x0A21 and declares no interrupt IN endpoint 0x82 for 0x0A11

#### Scenario: The spec loads
- **WHEN** the pack's spec is loaded through the kit loader
- **THEN** it loads without error and the USB settings hold vendor id 0x238B and exactly two rows

#### Scenario: Confirmation marks
- **WHEN** the rows are read
- **THEN** the 0x0A11 row is confirmed and the 0x0A12 row is unconfirmed

### Requirement: H2.2 Open by declaration
When a session starts, the kit's opener SHALL use the pack's declaration. For a listed product id it SHALL select
the declared interface and the declared bulk endpoints, and it SHALL claim only that interface. Opening SHALL send
no frame. This capability SHALL add no listing command and no product command; the listing command comes later
with `product-cli`.

Tests: `the_first_family_opens_on_its_interface_and_sends_nothing`,
`the_composite_device_claims_interface_5_only`

#### Scenario: The first family opens
- **WHEN** a device 0x238B:0x0A11 with interface 2 and bulk endpoints 0x01 and 0x81 is opened
- **THEN** the open succeeds, interface 2 only is claimed, and no OUT or IN transfer is made

#### Scenario: The second platform opens
- **WHEN** a device 0x238B:0x0A12 with interface 5 and bulk endpoints 0x02 and 0x82 is opened
- **THEN** the open succeeds, interface 5 only is claimed, and no transfer is made

### Requirement: H2.3 Unlisted product id
A device with the vendor id and a product id that is not listed, 0x0A21 included, SHALL be refused at session
start with a reason that says that the product id has no row. It SHALL NOT be opened, claimed or sent a frame
(safety rule S5).

Tests: `an_unlisted_product_id_is_refused_with_its_reason`

#### Scenario: Product id 0x0A21
- **WHEN** a device 0x238B:0x0A21 is present and a session starts
- **THEN** the open fails with a layout mismatch whose reason says that the product id has no row, and no claim or transfer is made

### Requirement: H2.4 Firmware-loader mode
A device in firmware-loader mode (vendor id 0x8765, product id 0x1234; unconfirmed, because no real radio
showed these ids; source kind: analysis of the vendor protocol) SHALL be refused at session start as not of the
vendor. It SHALL NOT be claimed or sent a frame (safety rule S5). A separate firmware-loader reason waits until
the kit can declare refused ids.

Tests: `a_loader_mode_device_is_refused_as_not_of_the_vendor`

#### Scenario: Loader device
- **WHEN** a device 0x8765:0x1234 is present and a session starts
- **THEN** the open fails with the kit's reason for a device that is not found, and no claim or transfer is made

### Requirement: H2.5 Composite device
On the composite device (product id 0x0A12, six interfaces numbered 0 to 5), the session SHALL claim the
programming interface 5 only. It SHALL NOT claim any other interface. It SHALL NOT claim interface 2, the network
interface, or select its alternate setting 1.

Tests: `the_composite_device_claims_interface_5_only`,
`the_composite_device_without_the_programming_endpoints_is_refused`

#### Scenario: Interface 5 only
- **WHEN** a session opens on a six-interface 0x0A12 device with the declared layout
- **THEN** only interface 5 is claimed

#### Scenario: No endpoints on interface 5
- **WHEN** interface 5 has no bulk OUT 0x02 or no bulk IN 0x82, also when interface 2 has bulk endpoints
- **THEN** the device is refused before any claim

### Requirement: H2.6 Layout mismatch
A device with a listed product id whose descriptor does not match its row SHALL be refused at session start with
a reason that names the mismatch: a missing interface, a missing endpoint, an endpoint that is not bulk, or a
wrong direction. It SHALL NOT be claimed.

Tests: `wrong_endpoints_are_a_layout_mismatch`, `a_missing_interface_is_a_layout_mismatch`,
`an_endpoint_that_is_not_bulk_or_has_the_wrong_direction_is_refused`

#### Scenario: Wrong endpoints
- **WHEN** a 0x0A11 device has endpoints 0x04 and 0x84 on interface 2
- **THEN** the open fails with a layout mismatch and no claim or transfer is made

#### Scenario: Missing interface
- **WHEN** a 0x0A11 device has no interface 2
- **THEN** the open fails with a layout mismatch and no claim or transfer is made

### Requirement: H2.7 No frame
This capability SHALL NOT add a way to send a frame (safety rule S1), SHALL make no USB transfer of its own and SHALL add no allowlist entry of its own. The write set stays empty and the read allowlist holds exactly the approved entries of `read-gate`. Every later frame SHALL go through the rigpack gate.

Tests: `the_pack_source_makes_no_transfer_of_its_own`, `the_write_set_is_empty_and_the_allowlist_holds_the_approved_entries`

#### Scenario: No transfer
- **WHEN** any session of this capability opens or is refused
- **THEN** the fake USB records no OUT transfer

#### Scenario: Pinned allowlist
- **WHEN** an allowlist entry is added or removed, or the write set gains an entry
- **THEN** the replacing test fails

### Requirement: H2.8 Hosts and checks
Linux and macOS SHALL be the supported hosts. Windows is out of scope. The tests of this capability SHALL use the
kit's fake USB with synthetic ids and layouts and SHALL NOT open a USB device.

Tests: no test (`tools/ci.sh` runs on a host without USB devices)

#### Scenario: Check on a host without a device
- **WHEN** `tools/ci.sh` runs on a host with no USB device and no device permission
- **THEN** every check passes
