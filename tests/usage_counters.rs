#![cfg(feature = "drive")]
use pioneer_optical::drive::{
    usage::{Counters, Time},
    Data, Device, DeviceError as Error, Transport, UsageCounters,
};

const CDB: [u8; 10] = [0x4d, 0, 0x70, 0, 0, 0, 0, 0x02, 0x00, 0];

/// One LOG SENSE exchange: the reply, or a failure with the given sense.
struct Mock {
    reply: Result<Vec<u8>, Option<(u8, u8, u8)>>,
    sense: Option<(u8, u8, u8)>,
    calls: Vec<(Vec<u8>, usize)>,
}
impl Mock {
    fn reply(bytes: Vec<u8>) -> Self {
        Self {
            reply: Ok(bytes),
            sense: None,
            calls: Vec::new(),
        }
    }
    fn fail(sense: Option<(u8, u8, u8)>) -> Self {
        Self {
            reply: Err(sense),
            sense: None,
            calls: Vec::new(),
        }
    }
}
impl Transport for Mock {
    type Error = ();
    fn exec(&mut self, cdb: &[u8], data: Data<'_>) -> Result<usize, ()> {
        let Data::In(b) = data else {
            panic!("usage counters must only read");
        };
        self.calls.push((cdb.to_vec(), b.len()));
        match &self.reply {
            Ok(bytes) => {
                let n = bytes.len().min(b.len());
                b[..n].copy_from_slice(&bytes[..n]);
                Ok(n)
            }
            Err(sense) => {
                self.sense = *sense;
                Err(())
            }
        }
    }
    fn sense(&self) -> Option<(u8, u8, u8)> {
        self.sense
    }
}

/// A complete 40-byte page as returned by the drives examined.
fn page() -> Vec<u8> {
    let mut b = vec![0x30, 0, 0, 0x24, 0, 0, 0x60, 0x20];
    for value in [5_000u32, 1_200, 30, 400, 0, 2_500, 7, 1_234] {
        b.extend_from_slice(&value.to_be_bytes());
    }
    b
}

#[test]
fn reads_once_with_the_documented_command_and_decodes_all_counters() {
    let mut t = Mock::reply(page());
    let c = Device::new(&mut t).get(UsageCounters).unwrap();
    assert_eq!(
        c,
        Counters {
            power_on: Time(5_000),
            dvd_read: Time(1_200),
            dvd_write: Time(30),
            cd_read: Time(400),
            cd_write: Time(0),
            bd_read: Time(2_500),
            bd_write: Time(7),
            tray_loads: 1_234,
        }
    );
    assert_eq!(c.power_on.minutes(), 10_000);
    assert_eq!(t.calls, vec![(CDB.to_vec(), 512)]);
}

#[test]
fn a_transport_reporting_the_whole_allocation_decodes_the_same_page() {
    let exact = Device::new(&mut Mock::reply(page()))
        .get(UsageCounters)
        .unwrap();
    let mut padded = page();
    padded.resize(512, 0);
    let read = Device::new(&mut Mock::reply(padded)).get(UsageCounters);
    assert_eq!(read.unwrap(), exact);
}

#[test]
fn rejected_command_or_page_is_unsupported() {
    for sense in [(5, 0x20, 0), (5, 0x24, 0)] {
        let mut t = Mock::fail(Some(sense));
        assert!(
            matches!(
                Device::new(&mut t).get(UsageCounters),
                Err(Error::Unsupported)
            ),
            "{sense:?}"
        );
    }
}

#[test]
fn other_failures_keep_the_transport_error_and_sense() {
    for sense in [
        None,
        Some((2, 0x3a, 0)),
        Some((5, 0x24, 1)),
        Some((6, 0x29, 0)),
    ] {
        let mut t = Mock::fail(sense);
        match Device::new(&mut t).get(UsageCounters) {
            Err(Error::Transport { sense: got, .. }) => assert_eq!(got, sense),
            other => panic!("{sense:?}: {other:?}"),
        }
    }
}

#[test]
fn unexpected_replies_are_malformed() {
    let mut cases = vec![Vec::new(), page()[..39].to_vec(), vec![0; 512]];
    for (at, value) in [(0, 0x31), (1, 1), (3, 0x28), (5, 1), (6, 0x40), (7, 0x24)] {
        let mut b = page();
        b[at] = value;
        cases.push(b);
    }
    for reply in cases {
        let mut t = Mock::reply(reply.clone());
        assert!(
            matches!(
                Device::new(&mut t).get(UsageCounters),
                Err(Error::Malformed)
            ),
            "{reply:02x?}"
        );
    }
}
