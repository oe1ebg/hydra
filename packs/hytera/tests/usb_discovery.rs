//! Tests of the USB declaration (capability usb-discovery). Every device is synthetic and sits on the kit's fake
//! USB: no test opens a real device, and none ends with a transfer.

use hydra_pack::{spec, usb_settings};
use rigpack_io::usb::fake::FakeUsb;
use rigpack_io::usb::{EndpointLayout, InterfaceLayout, TransferKind};
use rigpack_io::{IoError, PacketOpener, SystemClock};

const VENDOR: u16 = 0x238B;
const FIRST: u16 = 0x0A11;
const SECOND: u16 = 0x0A12;
const UNLISTED: u16 = 0x0A21;

fn clock() -> Box<dyn rigpack_io::Clock> {
    Box::new(SystemClock)
}

fn bulk(address: u8) -> EndpointLayout {
    EndpointLayout {
        address,
        kind: TransferKind::Bulk,
    }
}

fn iface(number: u8, endpoints: &[u8]) -> InterfaceLayout {
    InterfaceLayout {
        number,
        endpoints: endpoints.iter().map(|a| bulk(*a)).collect(),
    }
}

/// The six interfaces of the composite device; only interface 5 has the declared endpoints. Interface 2 has bulk
/// endpoints of its own, as the network interface of the real device has.
fn composite(programming: &[u8]) -> Vec<InterfaceLayout> {
    vec![
        iface(0, &[]),
        iface(1, &[]),
        iface(2, &[0x03, 0x83]),
        iface(3, &[]),
        iface(4, &[]),
        iface(5, programming),
    ]
}

/// The fake holds no transfer and no claim.
fn nothing_happened(fake: &FakeUsb) {
    assert!(fake.claimed().is_empty(), "a claim was recorded");
    assert!(fake.configured().is_empty());
    assert!(fake.outs().is_empty(), "an OUT transfer was recorded");
    assert!(
        fake.in_transfers().is_empty(),
        "an IN transfer was recorded"
    );
    assert_eq!(fake.resets(), 0);
    assert!(fake.controls().is_empty());
}

fn open(fake: &FakeUsb) -> Result<(), IoError> {
    fake.opener(usb_settings().clone(), clock())
        .open()
        .map(|_| ())
}

fn mismatch(err: IoError) -> String {
    match err {
        IoError::UsbLayoutMismatch { detail, .. } => detail,
        other => panic!("not a layout mismatch: {other}"),
    }
}

// REQ-1
#[test]
fn the_spec_loads_and_declares_the_vendor() {
    let _ = spec();
    assert_eq!(usb_settings().device.vendor_id, VENDOR);
}

// REQ-1
#[test]
fn the_table_holds_exactly_two_rows() {
    let table = usb_settings().table();
    assert_eq!(table.len(), 2);
    let first = table.iter().find(|r| r.product_id == FIRST).unwrap();
    assert_eq!(
        (first.interface, first.endpoint_out, first.endpoint_in),
        (2, 0x01, 0x81)
    );
    let second = table.iter().find(|r| r.product_id == SECOND).unwrap();
    assert_eq!(
        (second.interface, second.endpoint_out, second.endpoint_in),
        (5, 0x02, 0x82)
    );
}

// REQ-1
#[test]
fn the_rows_carry_their_confirmation_mark() {
    let usb = &spec().dictionary("protocol.json").unwrap()["usb"];
    assert_eq!(usb["match"]["product_id"], u64::from(FIRST));
    assert_eq!(usb["evidence"], "C", "the first family row is confirmed");
    let layouts = usb["layouts"].as_array().unwrap();
    assert_eq!(layouts.len(), 1);
    assert_eq!(layouts[0]["product_id"], u64::from(SECOND));
    assert_ne!(layouts[0]["evidence"], "C", "the second row is unconfirmed");
    for row in [usb, &layouts[0]] {
        assert!(!row["source"].as_array().unwrap().is_empty());
    }
}

// REQ-1
#[test]
fn no_endpoint_0x82_for_the_first_family_and_no_row_for_the_unlisted_id() {
    let usb = usb_settings();
    assert_eq!(usb.observed_endpoint_in, None);
    assert!(usb.layouts.iter().all(|r| r.observed_endpoint_in.is_none()));
    assert!(usb.table().iter().all(|r| r.product_id != UNLISTED));
    let first = usb
        .table()
        .into_iter()
        .find(|r| r.product_id == FIRST)
        .unwrap();
    assert_ne!(first.endpoint_in, 0x82);
    assert_ne!(first.endpoint_out, 0x82);
}

// REQ-2, REQ-7
#[test]
fn the_first_family_opens_on_its_interface_and_sends_nothing() {
    let fake = FakeUsb::new();
    fake.plug_with_layout(
        VENDOR,
        FIRST,
        512,
        vec![iface(0, &[]), iface(1, &[]), iface(2, &[0x01, 0x81])],
    );
    open(&fake).expect("the declared layout opens");
    let claimed: Vec<u8> = fake.claimed().iter().map(|c| c.1).collect();
    assert_eq!(claimed, vec![2]);
    assert!(fake.outs().is_empty());
    assert!(fake.in_transfers().is_empty());
}

// REQ-2, REQ-5, REQ-7
#[test]
fn the_composite_device_claims_interface_5_only() {
    let fake = FakeUsb::new();
    fake.plug_with_layout(VENDOR, SECOND, 512, composite(&[0x02, 0x82]));
    open(&fake).expect("the declared layout opens");
    let claimed: Vec<u8> = fake.claimed().iter().map(|c| c.1).collect();
    assert_eq!(claimed, vec![5], "interface 2 is never claimed");
    assert!(fake.outs().is_empty());
    assert!(fake.in_transfers().is_empty());
    assert!(fake.controls().is_empty());
}

// REQ-3
#[test]
fn an_unlisted_product_id_is_refused_with_its_reason() {
    for product in [UNLISTED, 0x0A99] {
        let fake = FakeUsb::new();
        fake.plug_with_layout(VENDOR, product, 512, vec![iface(2, &[0x01, 0x81])]);
        let detail = mismatch(open(&fake).unwrap_err());
        assert!(detail.contains("no row"), "{detail}");
        nothing_happened(&fake);
        assert!(fake.opened().is_empty(), "the device was opened");
    }
}

// REQ-4
#[test]
fn a_loader_mode_device_is_refused_as_not_of_the_vendor() {
    let fake = FakeUsb::new();
    fake.plug_with_layout(0x8765, 0x1234, 512, vec![iface(0, &[0x01, 0x81])]);
    let err = open(&fake).unwrap_err();
    assert!(matches!(err, IoError::DeviceNotFound { .. }), "{err}");
    nothing_happened(&fake);
    assert!(fake.opened().is_empty());
}

// REQ-5
#[test]
fn the_composite_device_without_the_programming_endpoints_is_refused() {
    for programming in [&[][..], &[0x02][..], &[0x82][..]] {
        let fake = FakeUsb::new();
        // interface 2 has bulk endpoints, as the network interface has
        fake.plug_with_layout(VENDOR, SECOND, 512, composite(programming));
        let detail = mismatch(open(&fake).unwrap_err());
        assert!(detail.contains("endpoint"), "{detail}");
        nothing_happened(&fake);
    }
}

// REQ-6
#[test]
fn wrong_endpoints_are_a_layout_mismatch() {
    let fake = FakeUsb::new();
    fake.plug_with_layout(VENDOR, FIRST, 512, vec![iface(2, &[0x04, 0x84])]);
    let detail = mismatch(open(&fake).unwrap_err());
    assert!(detail.contains("endpoint_out"), "{detail}");
    nothing_happened(&fake);
}

// REQ-6
#[test]
fn a_missing_interface_is_a_layout_mismatch() {
    let fake = FakeUsb::new();
    fake.plug_with_layout(
        VENDOR,
        FIRST,
        512,
        vec![iface(0, &[0x01, 0x81]), iface(1, &[])],
    );
    let detail = mismatch(open(&fake).unwrap_err());
    assert!(detail.contains("interface 2"), "{detail}");
    nothing_happened(&fake);
}

// REQ-6
#[test]
fn an_endpoint_that_is_not_bulk_or_has_the_wrong_direction_is_refused() {
    let fake = FakeUsb::new();
    fake.plug_with_layout(
        VENDOR,
        FIRST,
        512,
        vec![InterfaceLayout {
            number: 2,
            endpoints: vec![
                EndpointLayout {
                    address: 0x01,
                    kind: TransferKind::Interrupt,
                },
                bulk(0x81),
            ],
        }],
    );
    assert_eq!(
        mismatch(open(&fake).unwrap_err()),
        "endpoint_out 0x01 on interface 2 is a interrupt endpoint, expected bulk"
    );
    nothing_happened(&fake);

    // the IN endpoint is not bulk
    let fake = FakeUsb::new();
    fake.plug_with_layout(
        VENDOR,
        FIRST,
        512,
        vec![InterfaceLayout {
            number: 2,
            endpoints: vec![
                bulk(0x01),
                EndpointLayout {
                    address: 0x81,
                    kind: TransferKind::Interrupt,
                },
            ],
        }],
    );
    assert_eq!(
        mismatch(open(&fake).unwrap_err()),
        "endpoint_in 0x81 on interface 2 is a interrupt endpoint, expected bulk"
    );
    nothing_happened(&fake);

    // the OUT address on the IN side
    let fake = FakeUsb::new();
    fake.plug_with_layout(VENDOR, FIRST, 512, vec![iface(2, &[0x01])]);
    assert_eq!(
        mismatch(open(&fake).unwrap_err()),
        "endpoint_in 0x81 on interface 2 has the wrong direction: found OUT, expected IN"
    );
    nothing_happened(&fake);
}

// REQ-7
#[test]
fn the_pack_source_makes_no_transfer_of_its_own() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![dir.clone()];
    let mut text = String::new();
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else if path.extension().is_some_and(|e| e == "rs") {
            text.push_str(&std::fs::read_to_string(&path).unwrap());
        }
    }
    for banned in [
        "nusb",
        "bulk_out",
        "bulk_in",
        "control_out",
        "control_in",
        "interrupt_",
        "claim_interface",
        ".send(",
    ] {
        assert!(!text.contains(banned), "the pack source uses {banned}");
    }
}

// REQ-7
#[test]
fn the_write_set_is_empty_and_the_allowlist_holds_the_approved_entries() {
    let protocol = rigpack_proto::Protocol::from_spec(spec()).unwrap();
    let value = spec().dictionary("protocol.json").unwrap();
    match value.get("write_set") {
        None => {}
        Some(w) => assert!(w.is_null() || w.as_array().is_some_and(|a| a.is_empty())),
    }
    // ten entries for the first family, six for the second platform, none for any other id
    assert_eq!(hydra_pack::proto::allowlist_entry_count(FIRST), 10);
    assert_eq!(hydra_pack::proto::allowlist_entry_count(SECOND), 6);
    assert_eq!(hydra_pack::proto::allowlist_entry_count(UNLISTED), 0);
    assert_eq!(hydra_pack::proto::allowlist_entry_count(0x1234), 0);
    let _ = protocol;
}
