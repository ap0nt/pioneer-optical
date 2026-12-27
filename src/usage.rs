//! Read-only Pioneer usage counters from vendor LOG SENSE page 30h.
//!
//! The layout was observed on drives, not taken from a published specification.
//! A reply that differs from it is rejected, never guessed at.

/// Length of a complete page: both headers and eight 32-bit values.
pub const RESPONSE_LEN: usize = 40;
/// Allocation length sent in [`log_sense`].
pub const ALLOCATION_LEN: usize = 512;

/// Page header (page 30h, 36 bytes follow), then the header of its only
/// parameter (code 0, control byte 60h, 32 bytes follow).
const HEADER: [u8; 8] = [0x30, 0, 0, 36, 0, 0, 0x60, 32];

/// `4D 00 70 00 00 00 00 02 00 00` — LOG SENSE for the cumulative values of
/// page 30h. Read-only: it neither saves nor resets a counter.
pub const fn log_sense() -> [u8; 10] {
    let [hi, lo] = (ALLOCATION_LEN as u16).to_be_bytes();
    [0x4d, 0, 0x70, 0, 0, 0, 0, hi, lo, 0]
}

/// A drive-reported time, kept in its native two-minute units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(pub u32);
impl Time {
    /// The raw count of two-minute units.
    pub const fn units(self) -> u32 {
        self.0
    }
    /// Whole minutes, widened so the largest count cannot overflow.
    pub const fn minutes(self) -> u64 {
        self.0 as u64 * 2
    }
}

/// The counters in response order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Counters {
    /// Powered-on time.
    pub power_on: Time,
    /// DVD read time.
    pub dvd_read: Time,
    /// DVD write time.
    pub dvd_write: Time,
    /// CD read time.
    pub cd_read: Time,
    /// CD write time.
    pub cd_write: Time,
    /// BD read time.
    pub bd_read: Time,
    /// BD write time.
    pub bd_write: Time,
    /// Tray closings (loads): a plain count, not a time.
    pub tray_loads: u32,
}
impl Counters {
    /// Decode a reply whose page and parameter headers match exactly. A short
    /// reply is rejected. Bytes after the declared page are ignored: some
    /// transports report the whole allocation as transferred.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let values = bytes.get(..RESPONSE_LEN)?.strip_prefix(&HEADER)?;
        let word = |i: usize| {
            let b = &values[i * 4..][..4];
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        };
        Some(Self {
            power_on: Time(word(0)),
            dvd_read: Time(word(1)),
            dvd_write: Time(word(2)),
            cd_read: Time(word(3)),
            cd_write: Time(word(4)),
            bd_read: Time(word(5)),
            bd_write: Time(word(6)),
            tray_loads: word(7),
        })
    }
}

#[cfg(test)]
#[path = "usage_tests.rs"]
mod tests;
