//! Pure MILESEEY S50 Bluetooth protocol: message reassembly and decoding.
//!
//! The wire format was reverse-engineered by others from one S50 and reported
//! in issue #27; the manufacturer does not publish it. The S50C is assumed,
//! not known, to match. Sketchy only listens: nothing here builds a command.
//!
//! A message is `APP:DIST`, a little-endian u16 payload length, the payload,
//! then CRC-16/XMODEM (little-endian) of everything before the CRC.

/// Generic vendor service; other products use it too, so a reading also needs
/// the message header and a valid CRC.
pub const MILESEEY_SERVICE: &str = "0000fff0-0000-1000-8000-00805f9b34fb";
pub const MILESEEY_DISTANCE: &str = "0000fff1-0000-1000-8000-00805f9b34fb";

const HEADER: &[u8] = b"APP:DIST";
const PREFIX_LEN: usize = HEADER.len() + 2;
const CRC_LEN: usize = 2;
/// Payload of a plain distance: u32 distance, one unidentified byte, mode,
/// u16 flags.
const DISTANCE_PAYLOAD_LEN: usize = 8;
/// Far above any known message. A larger length means a corrupt prefix.
const MAX_PAYLOAD_LEN: usize = 256;
const MODE_DISTANCE: u8 = 0x00;
const FLAGS_FINAL: u16 = 0x0080;
const METERS_PER_COUNT: f64 = 0.0001;

/// Whether an advertised name looks like a supported MILESEEY. The S50 is
/// `S50_` plus a serial number; the S50C and brand names are expected forms.
pub fn is_mileseey_name(name: &str) -> bool {
    let name = name.trim().to_ascii_uppercase();
    name.contains("MILESEEY")
        || ["S50", "S50C"].iter().any(|model| {
            name.strip_prefix(model)
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric()))
        })
}

fn crc16_xmodem(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |crc, &byte| {
        (0..8).fold(crc ^ (u16::from(byte) << 8), |crc, _| {
            if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            }
        })
    })
}

/// Metres from a complete message's payload. Only final plain distances count:
/// area, volume and in-progress readings would be wrong as wall lengths.
fn payload_meters(payload: &[u8]) -> Option<f64> {
    let payload: &[u8; DISTANCE_PAYLOAD_LEN] = payload.try_into().ok()?;
    let [d0, d1, d2, d3, _, mode, f0, f1] = *payload;
    let counts = u32::from_le_bytes([d0, d1, d2, d3]);
    (mode == MODE_DISTANCE && u16::from_le_bytes([f0, f1]) == FLAGS_FINAL && counts > 0)
        .then(|| f64::from(counts) * METERS_PER_COUNT)
}

/// Joins notifications into messages and yields their distances.
#[derive(Debug, Default)]
pub struct MileseeyDecoder {
    pending: Vec<u8>,
}

impl MileseeyDecoder {
    /// Feed one notification; returns the readings it completed, in metres.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<f64> {
        // A new message means the rest of an unfinished one was lost. Waiting
        // for it would hold this reading back until a later button press.
        if chunk.starts_with(HEADER) {
            self.pending.clear();
        }
        self.pending.extend_from_slice(chunk);

        let mut readings = Vec::new();
        loop {
            self.discard_to_header();
            if self.pending.len() < PREFIX_LEN {
                return readings;
            }
            let payload_len = usize::from(u16::from_le_bytes([
                self.pending[HEADER.len()],
                self.pending[HEADER.len() + 1],
            ]));
            if payload_len > MAX_PAYLOAD_LEN {
                self.pending.drain(..1);
                continue;
            }
            let body_len = PREFIX_LEN + payload_len;
            let total = body_len + CRC_LEN;
            if self.pending.len() < total {
                return readings;
            }
            let crc = u16::from_le_bytes([self.pending[body_len], self.pending[body_len + 1]]);
            if crc != crc16_xmodem(&self.pending[..body_len]) {
                self.pending.drain(..1);
                continue;
            }
            readings.extend(payload_meters(&self.pending[PREFIX_LEN..body_len]));
            self.pending.drain(..total);
        }
    }

    /// Drop bytes that cannot begin a message, keeping a header cut off by the
    /// end of a notification.
    fn discard_to_header(&mut self) {
        let start = (0..self.pending.len())
            .find(|&i| {
                let rest = &self.pending[i..];
                rest.starts_with(HEADER) || HEADER.starts_with(rest)
            })
            .unwrap_or(self.pending.len());
        self.pending.drain(..start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames captured from an S50, from issue #27, with their distances.
    const CAPTURED: [([u8; 12], f64); 6] = [
        ([8, 0, 0x14, 0x64, 0, 0, 0, 0, 0x80, 0, 0x8e, 0x07], 2.562),
        ([8, 0, 0x2c, 0x65, 0, 0, 0, 0, 0x80, 0, 0xe9, 0xe7], 2.590),
        ([8, 0, 0x3e, 0x67, 0, 0, 0, 0, 0x80, 0, 0x18, 0x35], 2.643),
        ([8, 0, 0xfc, 0x67, 0, 0, 0, 0, 0x80, 0, 0xef, 0xb1], 2.662),
        ([8, 0, 0x10, 0x72, 0, 0, 0, 0, 0x80, 0, 0xbd, 0x9e], 2.920),
        ([8, 0, 0xa4, 0x88, 0, 0, 0, 0, 0x80, 0, 0x5b, 0xf6], 3.498),
    ];

    fn captured(i: usize) -> Vec<u8> {
        [HEADER, &CAPTURED[i].0].concat()
    }

    fn message(payload: &[u8]) -> Vec<u8> {
        let mut out = HEADER.to_vec();
        out.extend((payload.len() as u16).to_le_bytes());
        out.extend(payload);
        let crc = crc16_xmodem(&out);
        out.extend(crc.to_le_bytes());
        out
    }

    fn assert_readings(actual: &[f64], expected: &[f64]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-9, "{actual:?} vs {expected:?}");
        }
    }

    #[test]
    fn crc_matches_the_published_check_value() {
        assert_eq!(crc16_xmodem(b"123456789"), 0x31c3);
    }

    #[test]
    fn captured_frames_decode() {
        let mut decoder = MileseeyDecoder::default();
        for (i, (_, meters)) in CAPTURED.iter().enumerate() {
            assert_readings(&decoder.push(&captured(i)), &[*meters]);
        }
    }

    #[test]
    fn a_message_split_anywhere_is_joined() {
        let frame = captured(0);
        for cut in 1..frame.len() {
            let mut decoder = MileseeyDecoder::default();
            assert_readings(&decoder.push(&frame[..cut]), &[]);
            assert_readings(&decoder.push(&frame[cut..]), &[2.562]);
        }
        let mut decoder = MileseeyDecoder::default();
        let readings: Vec<f64> = frame.iter().flat_map(|b| decoder.push(&[*b])).collect();
        assert_readings(&readings, &[2.562]);
    }

    #[test]
    fn several_messages_and_noise_in_one_notification() {
        let bytes = [b"noiseAPP:".to_vec(), captured(0), vec![0xff], captured(5)].concat();
        assert_readings(&MileseeyDecoder::default().push(&bytes), &[2.562, 3.498]);
    }

    #[test]
    fn any_corrupt_byte_is_rejected_and_the_next_reading_survives() {
        for i in 0..captured(0).len() {
            let mut bad = captured(0);
            bad[i] ^= 0x01;
            let mut decoder = MileseeyDecoder::default();
            assert_readings(&decoder.push(&bad), &[]);
            assert_readings(&decoder.push(&captured(1)), &[2.590]);
        }
    }

    #[test]
    fn a_truncated_message_does_not_delay_or_replay_readings() {
        let mut decoder = MileseeyDecoder::default();
        let long = message(&[0; 200]);
        assert_readings(&decoder.push(&long[..20]), &[]);
        assert_readings(&decoder.push(&captured(0)), &[2.562]);
        assert_readings(&decoder.push(&captured(1)), &[2.590]);
    }

    #[test]
    fn an_absurd_length_does_not_stall_the_stream() {
        let bytes = [HEADER, &[0xff, 0xff], &captured(0)].concat();
        assert_readings(&MileseeyDecoder::default().push(&bytes), &[2.562]);
    }

    #[test]
    fn only_final_plain_distances_are_readings() {
        let good = [0x14, 0x64, 0, 0, 0, 0, 0x80, 0];
        assert_readings(&MileseeyDecoder::default().push(&message(&good)), &[2.562]);
        for (index, value) in [(5, 0x01), (6, 0x00), (6, 0x81), (7, 0x01)] {
            let mut other = good;
            other[index] = value;
            assert_readings(&MileseeyDecoder::default().push(&message(&other)), &[]);
        }
        for payload in [&[0, 0, 0, 0, 0, 0, 0x80, 0][..], &good[..7], &[0; 40], &[]] {
            assert_readings(&MileseeyDecoder::default().push(&message(payload)), &[]);
        }
    }

    #[test]
    fn names() {
        for name in ["S50_12345", "s50c_1", "S50C", " S50 ", "MILESEEY S50C"] {
            assert!(is_mileseey_name(name), "{name}");
        }
        for name in ["", "S500", "S50CX", "Galaxy S50", "DISTO D510", "TS50_1"] {
            assert!(!is_mileseey_name(name), "{name}");
        }
    }
}
