//! Phase 11 — TOCTOU regression test
//!
//! Verifies F-P1-4 fix: verify_no_toctou must accept legitimate paths on Windows.
//! The strict == comparison was incorrectly rejecting every path because
//! canonicalize() adds \\?\ prefix that the caller's PathBuf doesn't have.

use codevault_lib::utils::path_security::{verify_no_toctou, TrustedCaller};
use std::path::PathBuf;

#[test]
fn toctou_real_path_legitimate_delete() {
    // Use a real, existing path
    let validated = PathBuf::from(std::env::current_dir().unwrap());
    let boundary = PathBuf::from(std::env::current_dir().unwrap());

    // Before fix: returned Err(ToctouDetected) for ALL paths
    // After fix: returns Ok(...)
    let result = verify_no_toctou(&validated, &boundary, TrustedCaller::Cleanup);

    println!("TOCTOU result for legitimate path: {:?}", result);
    assert!(
        result.is_ok(),
        "F-P1-4: legitimate path must NOT be rejected by TOCTOU check. \
         Got: {:?}",
        result.err()
    );
}

#[test]
fn toctou_unc_path_rejected() {
    // UNC path that doesn't exist must be rejected (canonicalize fails)
    let validated = PathBuf::from("\\\\nonexistent\\share");
    let boundary = PathBuf::from(std::env::current_dir().unwrap());

    let result = verify_no_toctou(&validated, &boundary, TrustedCaller::Cleanup);
    assert!(result.is_err(), "UNC path must be rejected");
}

#[test]
fn toctou_nonexistent_path_rejected() {
    let validated = PathBuf::from("Z:\\this\\path\\does\\not\\exist\\at\\all");
    let boundary = PathBuf::from(std::env::current_dir().unwrap());

    let result = verify_no_toctou(&validated, &boundary, TrustedCaller::Cleanup);
    assert!(result.is_err(), "Non-existent path must be rejected");
}
