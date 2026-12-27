//! Tests of the frame layers and the answer checks (capability frame-protocol). Every frame is synthetic. The
//! transcripts come from the independent generator in `conformance/frames/`.

mod support;

use hydra_pack::proto::{self, AnswerChecker, Assembler, Step};
use support::*;

fn step_of(name: &str) -> Step {
    match name {
        "connect" => Step::Connect,
        "enter"
        | "enter_n7"
        | "enter_n_disagrees"
        | "status_error_enter"
        | "status_error_enter_3" => Step::Enter,
        "prepare" => Step::Prepare,
        "leave" | "leave_wrong_byte" => Step::Leave,
        "query_block" => Step::QueryBlock,
        "query_model" => Step::QueryModel,
        "query_string" => Step::QueryString,
        _ => Step::Block,
    }
}

/// The request that belongs to a block, enter and so on, for a checker.
fn pending_request(step: Step) -> Vec<u8> {
    match step {
        Step::Connect => connect_request(),
        Step::QueryBlock => request(0x0205, &[0]),
        Step::QueryModel => request(0x0203, &[0]),
        Step::QueryString => request(0x0201, &[0]),
        Step::Enter => request(0x01C5, &[0; 17]),
        Step::Prepare => request(0x01D3, &[0; 9]),
        Step::Block => block_request(4660, 256),
        Step::Leave => request(0x01C6, &[0]),
    }
}

/// A checker that has sent the request of `step` after a connect.
fn checker_for(step: Step) -> AnswerChecker {
    let mut c = AnswerChecker::new();
    if step != Step::Connect {
        c.expect(Step::Connect, &connect_request());
        c.check(&transcript("good", "connect")).unwrap();
    }
    c.expect(step, &pending_request(step));
    c
}

/// A checker that has sent the string query of `index` after a connect.
fn string_checker(index: u8) -> AnswerChecker {
    let mut c = connected();
    c.expect(Step::QueryString, &request(0x0201, &[index]));
    c
}

fn block_checker(address: u32, length: u16) -> AnswerChecker {
    let mut c = AnswerChecker::new();
    c.expect(Step::Block, &block_request(address, length));
    c
}

// REQ-1
#[test]
fn the_request_transcripts_equal_the_built_requests() {
    assert_eq!(proto::connect_request(), transcript("request", "connect"));
    assert_eq!(proto::connect_request().len(), 12);
    assert_eq!(
        proto::block_request(4660, 256),
        transcript("request", "block_example")
    );
    assert_eq!(proto::block_request(4660, 256).len(), 31);
    assert_eq!(
        proto::data_request(0x0205, &[0]),
        transcript("request", "query_block")
    );
    assert_eq!(
        proto::data_request(0x0203, &[0]),
        transcript("request", "query_model")
    );
    for i in [0u8, 4, 9] {
        assert_eq!(
            proto::data_request(0x0201, &[i]),
            transcript("request", &format!("query_string_{i}"))
        );
    }
    assert_eq!(
        proto::data_request(0x01C5, &[0; 17]),
        transcript("request", "enter")
    );
    assert_eq!(
        proto::data_request(0x01D3, &[0; 9]),
        transcript("request", "prepare")
    );
    assert_eq!(
        proto::data_request(0x01C6, &[0]),
        transcript("request", "leave")
    );
    assert_eq!(
        proto::block_request(0, 1500),
        transcript("request", "block_first")
    );
    assert_eq!(
        proto::block_request(98500, 1500),
        transcript("request", "block_last")
    );
}

// REQ-1, REQ-2, REQ-6
#[test]
fn every_built_request_has_number_zero_and_both_checksums() {
    for line in transcripts().iter().filter(|l| l.kind == "request") {
        let p = &line.bytes;
        assert_eq!(&p[6..8], &[0, 0], "{}", line.name);
        assert_eq!(u16::from_be_bytes([p[8], p[9]]) as usize, p.len());
        assert_eq!(
            u16::from_le_bytes([p[10], p[11]]),
            proto::outer_checksum(p),
            "{}",
            line.name
        );
        if p.len() > 12 {
            let n = u16::from_le_bytes([p[15], p[16]]) as usize;
            assert_eq!(
                p[17 + n],
                proto::inner_checksum(opcode_of(p), &p[17..17 + n])
            );
            assert_eq!(p[18 + n], 0x03);
        }
    }
}

// REQ-1
#[test]
fn the_checksum_of_an_odd_length_packet_follows_the_rule() {
    for len in [13usize, 15, 31, 33, 99] {
        let mut p: Vec<u8> = (0..len).map(|i| (i * 13 + 5) as u8).collect();
        p[10] = 0xAA;
        p[11] = 0x55;
        assert_eq!(proto::outer_checksum(&p), outer_sum(&p), "len {len}");
    }
    assert_eq!(proto::inner_checksum(0x01C6, &[0]), inner_sum(0x01C6, &[0]));
}

// REQ-1, REQ-2, REQ-4
#[test]
fn each_good_answer_is_accepted_and_each_bad_one_names_its_check() {
    for line in transcripts() {
        let step = step_of(&line.name);
        match line.kind.as_str() {
            "good" if !line.name.starts_with("status_error") && line.name != "not_supported" => {
                let mut c = match line.name.as_str() {
                    "block_short" => block_checker(0, 16),
                    "query_string_4" => string_checker(4),
                    "query_string_9" => string_checker(9),
                    _ => checker_for(step),
                };
                c.check(&line.bytes)
                    .unwrap_or_else(|e| panic!("{}: {e}", line.name));
            }
            "bad" => {
                let mut c = if line.name.starts_with("query_string_4") {
                    string_checker(4)
                } else if step == Step::Block {
                    block_checker(4660, 256)
                } else {
                    checker_for(step)
                };
                let err = c.check(&line.bytes).expect_err(&line.name);
                assert_eq!(err.check(), line.check, "{}: {err}", line.name);
            }
            _ => {}
        }
    }
}

// REQ-4
#[test]
fn an_answer_that_fails_two_checks_names_the_first_in_order() {
    let mut c = block_checker(4660, 256);
    let err = c.check(&transcript("bad", "two_failures")).unwrap_err();
    assert_eq!(err.check(), "outer-version");
}

// REQ-4
#[test]
fn the_enter_answer_takes_any_consistent_n() {
    for name in ["enter", "enter_n7"] {
        let mut c = checker_for(Step::Enter);
        c.check(&transcript("good", name)).unwrap();
    }
    let mut c = checker_for(Step::Enter);
    assert_eq!(
        c.check(&transcript("bad", "enter_n_disagrees"))
            .unwrap_err()
            .check(),
        "length"
    );
}

// REQ-4
#[test]
fn a_good_answer_must_have_its_exact_length() {
    for (opcode, len) in [(0x0205u16, 40usize), (0x0203, 72), (0x0201, 72)] {
        let step = match opcode {
            0x0205 => Step::QueryBlock,
            0x0203 => Step::QueryModel,
            _ => Step::QueryString,
        };
        for delta in [-1i32, 1] {
            let n = (len as i32 + delta) as usize;
            let mut c = checker_for(step);
            let err = c.check(&answer(opcode, &vec![0; n], 1)).unwrap_err();
            assert_eq!(err.check(), "length", "{opcode:04X} {n}");
        }
    }
    let mut c = checker_for(Step::Prepare);
    assert!(c.check(&answer(0x01D3, &[0; 9], 1)).is_err());
}

// REQ-5
#[test]
fn an_identity_answer_of_full_size_with_an_error_status_is_refused() {
    for (opcode, step, len) in [
        (0x0205u16, Step::QueryBlock, 40usize),
        (0x0203, Step::QueryModel, 72),
        (0x0201, Step::QueryString, 72),
    ] {
        let mut payload = vec![0; len];
        payload[0] = 5;
        let err = checker_for(step)
            .check(&answer(opcode, &payload, 1))
            .unwrap_err();
        assert_eq!(
            (err.check(), err.status(), err.step()),
            ("status", Some(5), Some(step)),
            "{opcode:04X}"
        );
    }
}

// REQ-4
#[test]
fn a_string_answer_must_repeat_the_index_of_the_request() {
    for (index, name) in [
        (0, "query_string"),
        (4, "query_string_4"),
        (9, "query_string_9"),
    ] {
        string_checker(index)
            .check(&transcript("good", name))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    for name in ["other", "byte5", "byte6", "byte7"] {
        let err = string_checker(4)
            .check(&transcript("bad", &format!("query_string_4_{name}")))
            .unwrap_err();
        assert_eq!(err.check(), "index", "{name}");
        assert_eq!(err.step(), Some(Step::QueryString));
        assert!(!err.may_retry(), "{name}");
    }
    // the answer to index 0 is late: it is refused while 4 is pending, and the answer to 4 is accepted after it
    let mut c = string_checker(0);
    c.expect(Step::QueryString, &request(0x0201, &[4]));
    let err = c.check(&transcript("good", "query_string")).unwrap_err();
    assert_eq!(err.check(), "index");
    let mut payload = vec![0; 72];
    payload[4] = 4;
    c.check(&answer(0x0201, &payload, 2)).unwrap();
}

// REQ-4
#[test]
fn the_identity_block_must_start_with_eight_zero_bytes() {
    // byte 0 is the status, which has its own error
    for i in 1..8 {
        let mut payload = vec![0; 40];
        payload[i] = 1;
        let err = checker_for(Step::QueryBlock)
            .check(&answer(0x0205, &payload, 1))
            .unwrap_err();
        assert_eq!(err.check(), "length", "byte {i}");
    }
    let mut payload = vec![0; 40];
    payload[8] = 1;
    checker_for(Step::QueryBlock)
        .check(&answer(0x0205, &payload, 1))
        .unwrap();
}

// REQ-12
#[test]
fn the_prepare_answer_must_be_within_the_bounds() {
    let payload = |stream: u32, image: u32| {
        let mut p = vec![0, 0];
        p.extend(stream.to_le_bytes());
        p.extend(image.to_le_bytes());
        answer(0x01D3, &p, 1)
    };
    let ok = [(1u32, 1u32), (16 << 20, 64 << 20)];
    let bad = [
        (0u32, 1u32),
        ((16 << 20) + 1, 1),
        (1, 0),
        (1, (64 << 20) + 1),
    ];
    for (s, i) in ok {
        checker_for(Step::Prepare).check(&payload(s, i)).unwrap();
    }
    for (s, i) in bad {
        let err = checker_for(Step::Prepare)
            .check(&payload(s, i))
            .unwrap_err();
        assert_eq!(err.check(), "bounds", "{s} {i}");
    }
}

// REQ-5
#[test]
fn status_errors_name_the_step_and_the_status_and_are_not_retried() {
    for (name, step) in [
        ("status_error_enter", Step::Enter),
        ("status_error_block", Step::Block),
    ] {
        let mut c = if step == Step::Block {
            block_checker(4660, 256)
        } else {
            checker_for(step)
        };
        let err = c.check(&transcript("good", name)).unwrap_err();
        // Status 2 and 3 of the enter step are the password error (next test).
        let expected = if step == Step::Enter {
            "password"
        } else {
            "status"
        };
        assert_eq!(err.check(), expected, "{name}");
        assert_eq!(err.step(), Some(step));
        let text = err.to_string();
        assert!(text.contains(step.name()), "{text}");
        assert!(!err.may_retry(), "a status error is never retried");
    }
}

// REQ-5
#[test]
fn enter_status_2_and_3_mean_a_password_and_the_error_says_so() {
    for name in ["status_error_enter", "status_error_enter_3"] {
        let mut c = checker_for(Step::Enter);
        let err = c.check(&transcript("good", name)).unwrap_err();
        assert_eq!(err.check(), "password", "{name}");
        assert!(err.to_string().contains("password"), "{err}");
        assert!(!err.may_retry());
    }
}

// REQ-5
#[test]
fn the_not_supported_answer_is_its_own_error() {
    let mut c = checker_for(Step::QueryBlock);
    let err = c.check(&transcript("good", "not_supported")).unwrap_err();
    assert_eq!(err.check(), "not-supported");
    assert!(!err.may_retry());
}

// REQ-5
#[test]
fn a_frame_with_no_pending_request_is_refused() {
    let mut c = AnswerChecker::new();
    let err = c.check(&transcript("good", "connect")).unwrap_err();
    assert_eq!(err.check(), "unrequested");
    let mut c = connected();
    c.expect(Step::Leave, &pending_request(Step::Leave));
    c.check(&transcript("good", "leave")).unwrap();
    let err = c.check(&answer(0x01C6, &[0], 2)).unwrap_err();
    assert_eq!(err.check(), "unrequested");
}

// REQ-3
#[test]
fn an_answer_split_over_transfers_or_with_empty_transfers_is_accepted() {
    let good = transcript("good", "block");
    for cut in [1usize, 10, 12, 20, good.len() - 1] {
        let mut a = Assembler::new();
        assert_eq!(a.push(&good[..cut]).unwrap(), None);
        assert_eq!(a.push(&good[cut..]).unwrap(), Some(good.clone()));
    }
    let mut a = Assembler::new();
    assert_eq!(a.push(&[]).unwrap(), None);
    assert_eq!(a.push(&good[..5]).unwrap(), None);
    assert_eq!(a.push(&[]).unwrap(), None);
    assert_eq!(a.push(&good[5..]).unwrap(), Some(good));
}

// REQ-3
#[test]
fn an_outer_length_outside_12_to_1532_is_refused_at_the_header() {
    for line in transcripts()
        .iter()
        .filter(|l| l.name.starts_with("outer_length"))
    {
        let mut a = Assembler::new();
        let err = a.push(&line.bytes[..10]).unwrap_err();
        assert_eq!(err.check(), "outer-length", "{}", line.name);
    }
    let _ = proto::IN_BUFFER_SIZE;
}

// REQ-3
#[test]
fn bytes_after_the_frame_are_the_extra_bytes_error() {
    let good = transcript("good", "block");
    let mut one = good.clone();
    one.push(0);
    let mut two = good.clone();
    two.extend(&good);
    for bytes in [one, two] {
        let err = Assembler::new().push(&bytes).unwrap_err();
        assert_eq!(err.check(), "extra-bytes");
    }
    let mut a = Assembler::new();
    assert_eq!(a.push(&good[..20]).unwrap(), None);
    let mut rest = good[20..].to_vec();
    rest.push(0);
    assert_eq!(a.push(&rest).unwrap_err().check(), "extra-bytes");
}

// REQ-3
#[test]
fn the_declared_in_buffer_size_is_4096() {
    assert_eq!(proto::IN_BUFFER_SIZE, 4096);
    let usb = &hydra_pack::spec().dictionary("protocol.json").unwrap()["usb"];
    assert_eq!(usb["in_buffer_size"], 4096);
}

/// One more enter request is sent, then an answer with number `n` arrives.
fn numbered(c: &mut AnswerChecker, n: u16) -> Result<(), String> {
    c.expect(Step::Enter, &pending_request(Step::Enter));
    c.check(&answer(0x01C5, &[0, 0, 0, 0], n))
        .map(|_| ())
        .map_err(|e| e.check().to_string())
}

fn connected() -> AnswerChecker {
    let mut c = checker_for(Step::Connect);
    c.check(&transcript("good", "connect")).unwrap();
    c
}

// REQ-6
#[test]
fn packet_numbers_follow_the_window() {
    let mut c = connected();
    for n in 1..=3 {
        assert_eq!(numbered(&mut c, n), Ok(()), "{n}");
    }
    // a retry after a lost answer: two requests, one answer with a gap in the numbers
    let mut c = connected();
    c.expect(Step::Enter, &pending_request(Step::Enter));
    assert_eq!(numbered(&mut c, 2), Ok(()));
    // L is 2 now
    assert_eq!(numbered(&mut c, 2).unwrap_err(), "number-repeated");
    assert_eq!(numbered(&mut c, 1).unwrap_err(), "number-repeated");
    assert_eq!(numbered(&mut c, 9).unwrap_err(), "number");
}

// REQ-6
#[test]
fn an_accepted_answer_starts_the_window_again() {
    let mut c = connected();
    assert_eq!(numbered(&mut c, 1), Ok(()));
    // one request since the answer 1, so only 2 is in the window
    assert_eq!(numbered(&mut c, 3).unwrap_err(), "number");
}

// REQ-5, REQ-6
#[test]
fn the_leave_answer_number_is_not_checked_and_its_status_error_names_the_status() {
    let mut c = AnswerChecker::with_last_number(9);
    c.expect(Step::Leave, &pending_request(Step::Leave));
    assert!(c.check(&answer(0x01C6, &[0], 2)).is_ok());
    c.expect(Step::Leave, &pending_request(Step::Leave));
    let e = c.check(&answer(0x01C6, &[1], 2)).unwrap_err();
    assert_eq!(
        (e.check(), e.status(), e.step()),
        ("status", Some(1), Some(Step::Leave))
    );
}

// REQ-6
#[test]
fn a_wrap_past_0xffff_is_refused() {
    let mut c = AnswerChecker::with_last_number(0xFFFF);
    assert_eq!(numbered(&mut c, 0), Err("number-wrap".to_string()));
    assert_eq!(numbered(&mut c, 0xFFFF), Err("number-repeated".to_string()));
}

// REQ-7
#[test]
fn a_length_larger_than_the_bytes_is_a_length_error_and_nothing_panics() {
    let good = transcript("good", "block");
    // every prefix of a good answer, through the assembler and the checker
    for cut in 0..good.len() {
        let mut a = Assembler::new();
        let _ = a.push(&good[..cut]);
        let mut c = block_checker(4660, 256);
        let _ = c.check(&good[..cut]);
    }
    // an inner length above the bytes that arrived
    let mut p = good.clone();
    p[15] = 0xFF;
    p[16] = 0xFF;
    refresh(&mut p);
    let err = block_checker(4660, 256).check(&p).unwrap_err();
    assert_eq!(err.check(), "inner-length");
    // pseudo-random byte strings, also with a good header
    let mut x: u32 = 0x2545_F491;
    for round in 0..2000 {
        let len = (x % 120) as usize;
        let mut bytes: Vec<u8> = (0..len)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (x >> 24) as u8
            })
            .collect();
        if round % 2 == 0 && bytes.len() > 12 {
            bytes[0] = 0x7E;
            bytes[1] = 4;
            bytes[4] = 0x10;
            bytes[5] = 0x20;
            let n = bytes.len() as u16;
            bytes[8..10].copy_from_slice(&n.to_be_bytes());
        }
        let _ = Assembler::new().push(&bytes);
        let _ = block_checker(4660, 256).check(&bytes);
        let _ = checker_for(Step::Enter).check(&bytes);
    }
}

// REQ-9
#[test]
fn errors_name_the_step_and_the_check_and_hold_no_payload() {
    let secret = [0xC3u8, 0x5A, 0x96];
    let mut payload = vec![0];
    payload.extend([0, 0, 0, 1, 0, 0]);
    payload.extend(4660u32.to_le_bytes());
    payload.extend(3u16.to_le_bytes());
    payload.extend(secret);
    let mut cases: Vec<Vec<u8>> = vec![];
    let mut wrong = payload.clone();
    wrong[7] ^= 1; // address echo
    cases.push(answer(0x01C7, &wrong, 1));
    let mut inner_bad = answer(0x01C7, &payload, 1);
    let n = inner_bad.len();
    inner_bad[n - 2] ^= 1;
    refresh(&mut inner_bad);
    cases.push(inner_bad);
    let mut status = payload.clone();
    status[0] = 1;
    cases.push(answer(0x01C7, &status, 1));
    for bytes in cases {
        let err = block_checker(4660, 3).check(&bytes).unwrap_err();
        for text in [err.to_string(), format!("{err:?}")] {
            assert!(text.contains("block"), "{text}");
            assert!(text.contains(err.check()), "{text}");
            assert!(!text.to_lowercase().contains("c35a96"), "{text}");
            assert!(!text.contains("195, 90, 150"), "{text}");
            assert!(!text.contains("0xC3"), "{text}");
        }
    }
}

// REQ-9
#[test]
fn the_debug_text_of_the_assembler_holds_the_length_and_no_byte() {
    let mut a = Assembler::for_step(Step::Enter);
    let mut part = answer(0x01C5, &[0xC3; 40], 1);
    part.truncate(30);
    assert_eq!(a.push(&part).unwrap(), None);
    for text in [format!("{a:?}"), format!("{a:#?}")] {
        assert!(text.contains("30"), "{text}");
        assert!(text.contains("Enter"), "{text}");
        assert!(!text.contains("195"), "{text}");
        assert!(!text.to_lowercase().contains("c3"), "{text}");
    }
}

// REQ-18
#[test]
fn the_fake_radio_answers_the_read_path_and_each_failure_mode_has_a_test() {
    // good run: connect, query, enter, prepare, blocks, leave all pass the checker
    let mut radio = FakeRadio::good();
    let mut c = AnswerChecker::new();
    let steps: Vec<(Step, Vec<u8>)> = vec![
        (Step::Connect, connect_request()),
        (Step::QueryBlock, request(0x0205, &[0])),
        (Step::Enter, request(0x01C5, &[0; 17])),
        (Step::Prepare, request(0x01D3, &[0; 9])),
        (Step::Block, block_request(0, 1500)),
        (Step::Block, block_request(1500, 1500)),
        (Step::Leave, request(0x01C6, &[0])),
    ];
    for (step, req) in steps {
        c.expect(step, &req);
        let mut a = Assembler::new();
        let mut frame = None;
        for t in radio.respond(&req) {
            frame = a.push(&t).unwrap().or(frame);
        }
        c.check(&frame.expect("an answer"))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    assert_eq!(radio.leaves(), 1);
}

/// Run one request through the fake radio with a failure and give the first error check name, or "ok".
fn outcome(opcode: u16, mode: Fail, request_bytes: Vec<u8>, step: Step) -> String {
    let mut radio = FakeRadio::failing(opcode, mode);
    let mut c = AnswerChecker::new();
    c.expect(Step::Connect, &connect_request());
    let mut a = Assembler::new();
    for t in radio.respond(&connect_request()) {
        a.push(&t).unwrap();
    }
    c.check(&transcript("good", "connect")).unwrap();
    c.expect(step, &request_bytes);
    let mut a = Assembler::new();
    let mut frame = None;
    for t in radio.respond(&request_bytes) {
        match a.push(&t) {
            Ok(Some(f)) => frame = Some(f),
            Ok(None) => {}
            Err(e) => return e.check().to_string(),
        }
    }
    match frame {
        None => "no-answer".into(),
        Some(f) => match c.check(&f) {
            Ok(_) => "ok".into(),
            Err(e) => e.check().to_string(),
        },
    }
}

/// The error of the first failed check of one request, with the fake radio failing at `opcode`.
fn first_error(
    opcode: u16,
    mode: Fail,
    request_bytes: Vec<u8>,
    step: Step,
) -> hydra_pack::proto::AnswerError {
    let mut radio = FakeRadio::failing(opcode, mode);
    let mut c = AnswerChecker::new();
    c.expect(Step::Connect, &connect_request());
    c.check(&transcript("good", "connect")).unwrap();
    radio.respond(&connect_request());
    c.expect(step, &request_bytes);
    let mut a = Assembler::new();
    let mut frame = None;
    for t in radio.respond(&request_bytes) {
        frame = a.push(&t).unwrap().or(frame);
    }
    c.check(&frame.expect("an answer")).unwrap_err()
}

// REQ-16
#[test]
fn a_failed_enter_answer_tells_the_user_to_switch_the_radio_off_and_on() {
    // A bad enter answer (checksum, form, status) carries the hint; a password error does not need it.
    for mode in [Fail::OuterChecksum, Fail::InnerChecksum, Fail::Status(1)] {
        let err = first_error(0x01C5, mode, request(0x01C5, &[0; 17]), Step::Enter);
        let text = err.to_string();
        assert!(
            text.contains(hydra_pack::proto::LOST_ENTER_HINT),
            "{mode:?}: {text}"
        );
    }
    // Other steps do not carry it.
    let err = first_error(0x01C7, Fail::Status(1), block_request(0, 16), Step::Block);
    assert!(!err.to_string().contains(hydra_pack::proto::LOST_ENTER_HINT));
}

// REQ-18, REQ-4, REQ-5, REQ-6, REQ-3
#[test]
fn each_failure_mode_of_the_fake_radio_ends_as_stated() {
    let req = block_request(0, 16);
    let op = 0x01C7;
    let run = |mode| outcome(op, mode, req.clone(), Step::Block);
    assert_eq!(run(Fail::None), "ok");
    assert_eq!(run(Fail::Silent), "no-answer");
    assert_eq!(run(Fail::Late), "no-answer");
    assert_eq!(run(Fail::WrongNumber(40)), "number");
    assert_eq!(run(Fail::WrongOpcode), "opcode");
    assert_eq!(run(Fail::OuterChecksum), "outer-checksum");
    assert_eq!(run(Fail::InnerChecksum), "inner-checksum");
    assert_eq!(run(Fail::Cut), "no-answer");
    assert_eq!(run(Fail::TooLong), "outer-length");
    assert_eq!(run(Fail::Status(1)), "status");
    assert_eq!(run(Fail::StatusShort(1)), "status");
    assert_eq!(run(Fail::NotSupported), "not-supported");
    assert_eq!(run(Fail::TwoTransfers), "ok");
    assert_eq!(run(Fail::ZeroTransfer), "ok");
    assert_eq!(run(Fail::ExtraBytes), "extra-bytes");
    assert_eq!(run(Fail::RetryGap), "no-answer");
    assert_eq!(run(Fail::Disconnect), "no-answer");
    // a lost enter answer
    assert_eq!(
        outcome(
            0x01C5,
            Fail::LostEnter,
            request(0x01C5, &[0; 17]),
            Step::Enter
        ),
        "no-answer"
    );
    // a late answer comes with the next request
    let mut radio = FakeRadio::failing(op, Fail::Late);
    radio.respond(&connect_request());
    assert!(radio.respond(&req).is_empty());
    assert_eq!(radio.respond(&request(0x01C6, &[0])).len(), 2);
    // a late block answer before the leave answer
    let mut radio = FakeRadio::failing(0x01C6, Fail::LateBeforeLeave);
    radio.respond(&connect_request());
    assert_eq!(radio.respond(&request(0x01C6, &[0])).len(), 2);
    // the retry after a lost answer arrives with a number gap
    let mut radio = FakeRadio::failing(op, Fail::RetryGap);
    radio.respond(&connect_request());
    assert!(radio.respond(&req).is_empty());
    assert!(radio.respond(&req).is_empty());
    assert_eq!(radio.respond(&req).len(), 1);
    // the leave frame counts
    assert_eq!(radio.leaves(), 0);
}
