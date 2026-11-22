use super::parse_zip_manifest;

#[test]
fn parse_zip_manifest_supports_bundle_fallback_and_continuations() {
    let manifest = parse_zip_manifest(concat!(
        "Bundle-Name: Filesquirrel Runtime\n",
        "Bundle-Version: 2.0.0\n",
        "Main-Class: io.filesquirrel.Main\n",
        "Automatic-Module-Name: io.filesquirrel.\n",
        " core\n",
    ));

    assert_eq!(manifest.title.as_deref(), Some("Filesquirrel Runtime"));
    assert_eq!(manifest.version.as_deref(), Some("2.0.0"));
    assert_eq!(manifest.main_class.as_deref(), Some("io.filesquirrel.Main"));
    assert_eq!(
        manifest.automatic_module.as_deref(),
        Some("io.filesquirrel.core")
    );
    assert!(manifest.created_by.is_none());
}
