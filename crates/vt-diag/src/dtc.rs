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
}
