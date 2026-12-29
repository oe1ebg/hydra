//! Tests of the USB transport of the program (capability product-cli). No test opens a device or lists a USB device.

use rigpack_cli::RadioIo;

// H13.19
#[test]
fn the_io_has_a_packet_opener() {
    let io = RadioIo::system();
    assert!(io.packet.is_some());
}

// H13.19
#[test]
fn the_manifest_has_usb() {
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let mut section = "";
    let mut found = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = if line == "[dependencies]" {
                "dependencies"
            } else {
                ""
            };
        } else if section == "dependencies"
            && line.starts_with("rigpack-cli.features")
            && line.contains("\"usb\"")
        {
            found = true;
        }
    }
    assert!(
        found,
        "rigpack-cli under [dependencies] needs the feature usb"
    );
}
