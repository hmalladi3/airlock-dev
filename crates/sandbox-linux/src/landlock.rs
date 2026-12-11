//! Landlock rights (LNX-FS-001/002, LNX-SC-016).

pub const EXECUTE: u64 = 1 << 0;
pub const WRITE_FILE: u64 = 1 << 1;
pub const READ_FILE: u64 = 1 << 2;
pub const READ_DIR: u64 = 1 << 3;
pub const REMOVE_DIR: u64 = 1 << 4;
pub const REMOVE_FILE: u64 = 1 << 5;
pub const MAKE_CHAR: u64 = 1 << 6;
pub const MAKE_DIR: u64 = 1 << 7;
pub const MAKE_REG: u64 = 1 << 8;
pub const MAKE_SOCK: u64 = 1 << 9;
pub const MAKE_FIFO: u64 = 1 << 10;
pub const MAKE_BLOCK: u64 = 1 << 11;
pub const MAKE_SYM: u64 = 1 << 12;
/// ABI 2.
pub const REFER: u64 = 1 << 13;
/// ABI 3.
pub const TRUNCATE: u64 = 1 << 14;
/// ABI 5.
pub const IOCTL_DEV: u64 = 1 << 15;

/// ABI 6 scoping.
pub const SCOPE_ABSTRACT_UNIX_SOCKET: u64 = 1 << 0;
pub const SCOPE_SIGNAL: u64 = 1 << 1;

/// Every filesystem right the ABI supports.
// @spec LNX-FS-001
pub fn handled_fs(abi: u32) -> u64 {
    let _ = abi;
    todo!()
}

/// Rights for a `read` grant.
// @spec LNX-FS-002
pub fn read_rights() -> u64 {
    todo!()
}

/// Rights for a `write` grant: everything handled.
// @spec LNX-FS-002
pub fn write_rights(abi: u32) -> u64 {
    let _ = abi;
    todo!()
}

/// Scopes enabled at the ABI (signal and abstract-socket scoping from ABI 6).
// @spec LNX-SC-016
pub fn scoped(abi: u32) -> u64 {
    let _ = abi;
    todo!()
}
