// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 IT Beratung Hermann GmbH

//! The folder fold has a ceiling, and what it does at the ceiling.
//!
//! A file manager waits for a folder's state on its main thread, so the walk
//! below a folder is bounded. A large, uniform subtree that exhausts the bound
//! gets no folded state at all rather than a guess — while a mixed one still
//! ends early, at the first contrast, however large it is.

mod common;

use wusel_core::provider::{FileState, FolderState};
use wusel_core::runtime::FOLDER_SCAN_BUDGET;

#[test]
fn a_uniform_tree_beyond_the_budget_reports_nothing() {
    let base = std::env::temp_dir().join(format!("wusel-mock-budget-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let fixture = base.join("fixture");
    std::fs::create_dir_all(fixture.join("big/bulk")).unwrap();
    std::fs::write(fixture.join("big/hot.txt"), b"hot").unwrap();
    for i in 0..FOLDER_SCAN_BUDGET + 16 {
        std::fs::write(fixture.join(format!("big/bulk/f{i:05}")), b"").unwrap();
    }

    common::xdg_sandbox(&base);
    let mock = common::Mock::serve(&fixture);
    let addr = mock.addr.clone();
    let mut engine = common::Engine::start(&addr);

    let big = engine.resolve("big").unwrap().expect("big");
    let bulk = engine.resolve("big/bulk").unwrap().expect("big/bulk");
    let hot = engine.resolve("big/hot.txt").unwrap().expect("hot");
    engine.list(bulk.inode);

    // Fully listed, all online-only, larger than the budget: undecided — for
    // the folder holding the rows directly as for the one above it. (That the
    // walk reads no more than the budget is `children_of_limited`'s own test.)
    assert_eq!(engine.folder_state(bulk.inode), None);
    assert_eq!(engine.folder_state(big.inode), None);

    // One file here, met before the bulk: the walk stops at the first contrast
    // and the budget never comes into it.
    engine.read(hot.inode, 0, 3).unwrap();
    for _ in 0..100 {
        if engine.state(hot.inode) == Some(FileState::Cached) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(engine.state(hot.inode), Some(FileState::Cached));
    assert_eq!(engine.folder_state(big.inode), Some(FolderState::Partial));

    std::fs::remove_dir_all(&base).ok();
}
