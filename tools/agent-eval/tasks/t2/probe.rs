
// Hidden probe tests for task t2 (locator hookups). Appended to the end of
// crates/wts-formats/src/locator.rs by `agent-eval grade`; the runner never sees them.
#[cfg(test)]
mod probe_hidden {
    use super::hookups;

    /// A 0x15 pmg with no parts, the given locators (hookup offsets) and string pool.
    fn pmg(offsets: &[i32], pool: &[u8], pool_size: Option<u32>) -> Vec<u8> {
        let head = 0x100usize;
        let locs = head;
        let pool_at = locs + offsets.len() * 44;
        let mut b = vec![0u8; pool_at + pool.len()];
        b[0..4].copy_from_slice(&[0x15, b'g', b'm', b'P']);
        b[0x14..0x18].copy_from_slice(&(offsets.len() as u32).to_le_bytes());
        b[0x4c..0x50].copy_from_slice(&(head as u32).to_le_bytes());
        b[0x50..0x54].copy_from_slice(&(locs as u32).to_le_bytes());
        b[0x58..0x5c].copy_from_slice(&(pool_at as u32).to_le_bytes());
        b[0x5c..0x60].copy_from_slice(&pool_size.unwrap_or(pool.len() as u32).to_le_bytes());
        for (i, o) in offsets.iter().enumerate() {
            let at = locs + i * 44 + 40;
            b[at..at + 4].copy_from_slice(&o.to_le_bytes());
        }
        b[pool_at..].copy_from_slice(pool);
        b
    }

    #[test]
    fn probe_names_in_file_order() {
        let pool = b"light.front\0flare.rear\0";
        let got = hookups(&pmg(&[12, 0], pool, None)).unwrap();
        assert_eq!(got, vec![Some("flare.rear".to_string()), Some("light.front".to_string())]);
    }

    #[test]
    fn probe_minus_one_is_none() {
        let got = hookups(&pmg(&[-1, 0, -1], b"lamp\0", None)).unwrap();
        assert_eq!(got, vec![None, Some("lamp".to_string()), None]);
    }

    #[test]
    fn probe_empty_name_is_none() {
        let got = hookups(&pmg(&[0, 1], b"\0x\0", None)).unwrap();
        assert_eq!(got, vec![None, Some("x".to_string())]);
    }

    #[test]
    fn probe_offset_past_pool_is_none() {
        let got = hookups(&pmg(&[100], b"lamp\0", None)).unwrap();
        assert_eq!(got, vec![None]);
    }

    #[test]
    fn probe_name_without_nul_runs_to_pool_end() {
        let got = hookups(&pmg(&[0], b"tail", None)).unwrap();
        assert_eq!(got, vec![Some("tail".to_string())]);
    }

    #[test]
    fn probe_offset_inside_a_name() {
        let got = hookups(&pmg(&[6], b"light.front\0", None)).unwrap();
        assert_eq!(got, vec![Some("front".to_string())]);
    }

    #[test]
    fn probe_pool_outside_the_file_is_an_error() {
        assert!(hookups(&pmg(&[0], b"lamp\0", Some(4096))).is_err());
    }

    #[test]
    fn probe_wrong_magic_and_short_file_are_errors() {
        let mut b = pmg(&[0], b"lamp\0", None);
        b[0] = 0x14;
        assert!(hookups(&b).is_err());
        assert!(hookups(&[0x15, b'g', b'm', b'P', 0, 0]).is_err());
    }

    #[test]
    fn probe_no_locators() {
        assert_eq!(hookups(&pmg(&[], b"", None)).unwrap(), Vec::<Option<String>>::new());
    }
}
