#[cfg(not(cliply_installer_test))]
pub const CLIPLY_EXE_GZ: &[u8] = include_bytes!("../payload/cliply.exe.gz");

// Test-manifest builds never embed the existing release executable. This gzip
// expands to inert synthetic text; release builds retain the normal payload.
#[cfg(cliply_installer_test)]
pub const CLIPLY_EXE_GZ: &[u8] = &[
    31, 139, 8, 0, 0, 0, 0, 0, 0, 10, 115, 206, 201, 44, 200, 169, 84, 40, 174, 204, 43, 201, 72,
    45, 201, 76, 86, 72, 206, 207, 45, 200, 204, 73, 85, 72, 203, 172, 40, 41, 45, 74, 181, 86,
    200, 203, 47, 81, 72, 204, 83, 72, 173, 72, 77, 46, 45, 73, 76, 202, 73, 213, 3, 0, 130, 130,
    129, 155, 52, 0, 0, 0,
];

pub const CLIPLY_ICON: &[u8] = include_bytes!("../payload/cliply.ico");

#[cfg(all(test, cliply_installer_test))]
mod tests {
    use std::io::Read;

    #[test]
    fn test_manifest_embeds_only_synthetic_payload() {
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(super::CLIPLY_EXE_GZ)
            .read_to_end(&mut bytes)
            .unwrap();
        assert_eq!(
            bytes,
            b"Cliply synthetic compile fixture; not an executable."
        );
    }
}
