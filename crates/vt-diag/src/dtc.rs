//! DTC text forms. The top two bits of the first byte give the system letter (P, C, B, U).

/// A 2-byte OBD code, such as `P0420`.
pub fn obd_code(a: u8, b: u8) -> String {
    let system = ['P', 'C', 'B', 'U'][usize::from(a >> 6)];
    format!("{system}{}{:X}{b:02X}", (a >> 4) & 0x03, a & 0x0F)
}

/// A 3-byte UDS code: the OBD form, a dash and the failure type byte, such as `U0100-00`.
pub fn uds_code(bytes: [u8; 3]) -> String {
    format!("{}-{:02X}", obd_code(bytes[0], bytes[1]), bytes[2])
}

/// ISO 14229-1 status bits the reports use.
pub const FAILING_NOW: u8 = 0x01;
pub const PENDING: u8 = 0x04;
pub const CONFIRMED: u8 = 0x08;

/// Mask FF returns every code a module supports; only a pending or confirmed one is a fault.
pub fn stored(status: u8) -> bool {
    status & (PENDING | CONFIRMED) != 0
}

/// ISO 15031-6 / SAE J2012-DA failure type names, for the bytes seen on these vehicles and their
/// common neighbours. None for one not listed here.
pub fn failure_type(ftb: u8) -> Option<&'static str> {
    Some(match ftb {
        0x01 => "general electrical failure",
        0x02 => "general signal failure",
        0x04 => "system internal failure",
        0x07 => "mechanical failure",
        0x09 => "component failure",
        0x11 => "circuit short to ground",
        0x12 => "circuit short to battery",
        0x13 => "circuit open",
        0x14 => "circuit short to ground or open",
        0x15 => "circuit short to battery or open",
        0x16 => "circuit voltage below threshold",
        0x17 => "circuit voltage above threshold",
        0x1A => "circuit resistance below threshold",
        0x1B => "circuit resistance above threshold",
        0x1C => "circuit voltage out of range",
        0x21 => "signal amplitude below minimum",
        0x22 => "signal amplitude above maximum",
        0x23 => "signal stuck low",
        0x24 => "signal stuck high",
        0x29 => "signal invalid",
        0x2A => "signal stuck in range",
        0x2F => "signal erratic",
        0x49 => "internal electronic failure",
        0x54 => "missing calibration",
        0x55 => "not configured",
        0x87 => "missing message",
        0x92 => "performance or incorrect operation",
        _ => return None,
    })
}

/// What a code common to every maker (SAE J2012) means. A maker's own codes are not listed,
/// since the same number means different things on different vehicles.
pub fn describe(base: &str) -> Option<&'static str> {
    Some(match base {
        "P0128" => "Coolant stays below the thermostat's opening temperature",
        "P0562" => "System voltage low",
        "P2418" => "Evaporative emissions switching valve control circuit open",
        "U0100" => "Lost communication with the engine computer",
        "U0101" => "Lost communication with the transmission",
        "U0121" => "Lost communication with the brakes (ABS)",
        "U0140" => "Lost communication with the body computer",
        "U0151" => "Lost communication with the airbag module",
        "U0155" => "Lost communication with the instrument cluster",
        "U0401" => "Invalid data received from the engine computer",
        "U0415" => "Invalid data received from the brakes (ABS)",
        "U0422" => "Invalid data received from the body computer",
        "U3000" => "Control module fault",
        "U3003" => "Battery voltage",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_format() {
        assert_eq!(obd_code(0x04, 0x20), "P0420");
        assert_eq!(obd_code(0x41, 0x23), "C0123");
        assert_eq!(obd_code(0x9A, 0x01), "B1A01");
        assert_eq!(obd_code(0xC1, 0x00), "U0100");
        assert_eq!(obd_code(0xF0, 0x00), "U3000");
        assert_eq!(uds_code([0xC1, 0x55, 0x13]), "U0155-13");
    }

    #[test]
    fn a_supported_code_is_not_a_stored_one() {
        for (status, is) in [
            (0x50, false),
            (0x2F, true),
            (0x28, true),
            (0x04, true),
            (0x01, false),
        ] {
            assert_eq!(stored(status), is, "{status:02X}");
        }
        assert_eq!(failure_type(0x13), Some("circuit open"));
        assert_eq!(failure_type(0x00), None);
    }
}
