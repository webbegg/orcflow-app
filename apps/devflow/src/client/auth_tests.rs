use super::auth::{base64, basic_header};

#[test]
fn devflow_opencode_client_base64_matches_the_rfc_4648_vectors() {
    for (input, want) in
        [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")]
    {
        assert_eq!(base64(input.as_bytes()), want, "{input:?}");
    }
}

#[test]
fn devflow_opencode_client_base64_handles_every_byte_value() {
    assert_eq!(base64(&[0xff, 0xff, 0xff]), "////");
    assert_eq!(base64(&[0xfb, 0xef, 0xbe]), "++++");
    assert_eq!(base64(&[0x00]), "AA==");
}

#[test]
fn devflow_opencode_client_basic_header_names_the_user_opencode() {
    // base64("opencode:secret")
    assert_eq!(basic_header("secret"), "Basic b3BlbmNvZGU6c2VjcmV0");
}
