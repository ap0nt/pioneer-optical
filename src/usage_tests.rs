use super::*;

fn response() -> [u8; RESPONSE_LEN] {
    let mut b = [0; RESPONSE_LEN];
    b[..8].copy_from_slice(&[0x30, 0, 0, 0x24, 0, 0, 0x60, 0x20]);
    for (i, at) in (0x08..RESPONSE_LEN).step_by(4).enumerate() {
        // Distinct bytes per value so a shifted offset cannot pass.
        b[at..at + 4].copy_from_slice(&[0x10 + i as u8, 0x20, 0x30, 0x40 + i as u8]);
    }
    b
}

#[test]
fn command_is_read_only_cumulative_page_30() {
    assert_eq!(log_sense(), [0x4d, 0, 0x70, 0, 0, 0, 0, 0x02, 0x00, 0]);
}

#[test]
fn values_decode_big_endian_at_their_offsets() {
    let c = Counters::parse(&response()).unwrap();
    assert_eq!(c.power_on, Time(0x1020_3040));
    assert_eq!(c.dvd_read, Time(0x1120_3041));
    assert_eq!(c.dvd_write, Time(0x1220_3042));
    assert_eq!(c.cd_read, Time(0x1320_3043));
    assert_eq!(c.cd_write, Time(0x1420_3044));
    assert_eq!(c.bd_read, Time(0x1520_3045));
    assert_eq!(c.bd_write, Time(0x1620_3046));
    assert_eq!(c.tray_loads, 0x1720_3047);
}

#[test]
fn time_keeps_raw_units_and_converts_without_overflow() {
    assert_eq!(Time(0).minutes(), 0);
    assert_eq!(Time(90).units(), 90);
    assert_eq!(Time(90).minutes(), 180);
    assert_eq!(Time(u32::MAX).minutes(), u64::from(u32::MAX) * 2);
}

#[test]
fn every_header_byte_is_required() {
    for at in 0..8 {
        for flip in [0x01, 0x80] {
            let mut b = response();
            b[at] ^= flip;
            assert_eq!(Counters::parse(&b), None, "header byte {at} ^ {flip:#x}");
        }
    }
}

#[test]
fn every_short_reply_is_rejected() {
    let b = response();
    for n in 0..RESPONSE_LEN {
        assert_eq!(Counters::parse(&b[..n]), None, "{n} bytes");
    }
}

#[test]
fn bytes_after_the_declared_page_are_ignored() {
    let expected = Counters::parse(&response());
    assert!(expected.is_some());
    // Linux libata reports the whole allocation as transferred.
    for (len, fill) in [(RESPONSE_LEN + 1, 0), (ALLOCATION_LEN, 0), (ALLOCATION_LEN, 0xff)] {
        let mut b = [fill; ALLOCATION_LEN];
        b[..RESPONSE_LEN].copy_from_slice(&response());
        assert_eq!(Counters::parse(&b[..len]), expected, "{len} bytes of {fill:#x}");
    }
}

#[test]
fn an_empty_allocation_is_not_a_page_of_zero_counters() {
    assert_eq!(Counters::parse(&[0; ALLOCATION_LEN]), None);
}
