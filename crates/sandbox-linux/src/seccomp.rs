//! The seccomp-bpf filter (LNX-SC). Pure: builds the program for either architecture.

/// One classic-BPF instruction (`struct sock_filter`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SockFilter {
    pub code: u16,
    pub jt: u8,
    pub jf: u8,
    pub k: u32,
}

pub const RET_KILL_PROCESS: u32 = 0x8000_0000;
pub const RET_ERRNO: u32 = 0x0005_0000;
pub const RET_USER_NOTIF: u32 = 0x7fc0_0000;
pub const RET_ALLOW: u32 = 0x7fff_0000;

pub const AUDIT_ARCH_X86_64: u32 = 0xc000_003e;
pub const AUDIT_ARCH_I386: u32 = 0x4000_0003;
pub const AUDIT_ARCH_AARCH64: u32 = 0xc000_00b7;
pub const AUDIT_ARCH_ARM: u32 = 0x4000_0028;
pub const X32_SYSCALL_BIT: u32 = 0x4000_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X86_64,
    Aarch64,
}

impl Arch {
    pub fn native() -> Arch {
        if cfg!(target_arch = "aarch64") { Arch::Aarch64 } else { Arch::X86_64 }
    }
    pub fn audit(self) -> u32 {
        match self {
            Arch::X86_64 => AUDIT_ARCH_X86_64,
            Arch::Aarch64 => AUDIT_ARCH_AARCH64,
        }
    }
}

/// Syscall numbers the filter names. `None`: the syscall doesn't exist on that architecture.
#[derive(Debug, Clone, Copy)]
pub struct Nr {
    pub x86_64: Option<u32>,
    pub aarch64: Option<u32>,
}

impl Nr {
    pub fn on(self, a: Arch) -> Option<u32> {
        match a {
            Arch::X86_64 => self.x86_64,
            Arch::Aarch64 => self.aarch64,
        }
    }
}

const fn both(x: u32, a: u32) -> Nr {
    Nr { x86_64: Some(x), aarch64: Some(a) }
}
const fn x86(x: u32) -> Nr {
    Nr { x86_64: Some(x), aarch64: None }
}

pub mod sys {
    use super::{Nr, both, x86};
    pub const SOCKET: Nr = both(41, 198);
    pub const CONNECT: Nr = both(42, 203);
    pub const BIND: Nr = both(49, 200);
    pub const LISTEN: Nr = both(50, 201);
    pub const SENDTO: Nr = both(44, 206);
    pub const SENDMSG: Nr = both(46, 211);
    pub const SENDMMSG: Nr = both(307, 269);
    pub const IO_URING_SETUP: Nr = both(425, 425);
    pub const IO_URING_ENTER: Nr = both(426, 426);
    pub const IO_URING_REGISTER: Nr = both(427, 427);
    pub const PTRACE: Nr = both(101, 117);
    pub const PROCESS_VM_READV: Nr = both(310, 270);
    pub const PROCESS_VM_WRITEV: Nr = both(311, 271);
    pub const KCMP: Nr = both(312, 272);
    pub const UNSHARE: Nr = both(272, 97);
    pub const SETNS: Nr = both(308, 268);
    pub const KEYCTL: Nr = both(250, 219);
    pub const ADD_KEY: Nr = both(248, 217);
    pub const REQUEST_KEY: Nr = both(249, 218);
    pub const BPF: Nr = both(321, 280);
    pub const PERF_EVENT_OPEN: Nr = both(298, 241);
    pub const USERFAULTFD: Nr = both(323, 282);
    pub const OPEN_BY_HANDLE_AT: Nr = both(304, 265);
    pub const FANOTIFY_INIT: Nr = both(300, 262);
    pub const MOUNT: Nr = both(165, 40);
    pub const UMOUNT2: Nr = both(166, 39);
    pub const PIVOT_ROOT: Nr = both(155, 41);
    pub const CHROOT: Nr = both(161, 51);
    pub const SWAPON: Nr = both(167, 224);
    pub const SWAPOFF: Nr = both(168, 225);
    pub const REBOOT: Nr = both(169, 142);
    pub const KEXEC_LOAD: Nr = both(246, 104);
    pub const KEXEC_FILE_LOAD: Nr = both(320, 294);
    pub const INIT_MODULE: Nr = both(175, 105);
    pub const FINIT_MODULE: Nr = both(313, 273);
    pub const DELETE_MODULE: Nr = both(176, 106);
    pub const CLONE: Nr = both(56, 220);
    pub const CLONE3: Nr = both(435, 435);
    pub const PIDFD_OPEN: Nr = both(434, 434);
    pub const PIDFD_SEND_SIGNAL: Nr = both(424, 424);
    pub const PIDFD_GETFD: Nr = both(438, 438);
    pub const SECCOMP: Nr = both(317, 277);
    pub const TRUNCATE: Nr = both(76, 45);
    pub const OPEN: Nr = x86(2);
    pub const OPENAT: Nr = both(257, 56);
    pub const CREAT: Nr = x86(85);
    pub const OPENAT2: Nr = both(437, 437);
    pub const IOCTL: Nr = both(16, 29);
    pub const FCNTL: Nr = both(72, 25);
    pub const PRLIMIT64: Nr = both(302, 261);
    pub const SETPRIORITY: Nr = both(141, 140);
    pub const SCHED_SETAFFINITY: Nr = both(203, 122);
    pub const SCHED_SETSCHEDULER: Nr = both(144, 119);
    pub const SCHED_SETPARAM: Nr = both(142, 118);
    pub const SCHED_SETATTR: Nr = both(314, 274);
    pub const IOPRIO_SET: Nr = both(251, 30);
    pub const KILL: Nr = both(62, 129);
    pub const TKILL: Nr = both(200, 130);
    pub const TGKILL: Nr = both(234, 131);
    pub const RT_SIGQUEUEINFO: Nr = both(129, 138);
    pub const RT_TGSIGQUEUEINFO: Nr = both(297, 240);
}

/// The syscalls denied outright (LNX-SC-005).
pub const DENIED: &[Nr] = &[
    sys::IO_URING_SETUP,
    sys::IO_URING_ENTER,
    sys::IO_URING_REGISTER,
    sys::PTRACE,
    sys::PROCESS_VM_READV,
    sys::PROCESS_VM_WRITEV,
    sys::KCMP,
    sys::UNSHARE,
    sys::SETNS,
    sys::KEYCTL,
    sys::ADD_KEY,
    sys::REQUEST_KEY,
    sys::BPF,
    sys::PERF_EVENT_OPEN,
    sys::USERFAULTFD,
    sys::OPEN_BY_HANDLE_AT,
    sys::FANOTIFY_INIT,
    sys::MOUNT,
    sys::UMOUNT2,
    sys::PIVOT_ROOT,
    sys::CHROOT,
    sys::SWAPON,
    sys::SWAPOFF,
    sys::REBOOT,
    sys::KEXEC_LOAD,
    sys::KEXEC_FILE_LOAD,
    sys::INIT_MODULE,
    sys::FINIT_MODULE,
    sys::DELETE_MODULE,
];

/// Every `CLONE_NEW*` flag (LNX-SC-006).
pub const CLONE_NEW_MASK: u32 = 0x7e02_0080;
pub const MSG_FASTOPEN: u32 = 0x2000_0000;
pub const SECCOMP_SET_MODE_FILTER: u32 = 1;
pub const SECCOMP_FILTER_FLAG_NEW_LISTENER: u32 = 1 << 3;
pub const SECCOMP_FILTER_FLAG_WAIT_KILLABLE_RECV: u32 = 1 << 5;
pub const O_TRUNC: u32 = 0o1000;
pub const O_ACCMODE: u32 = 3;
pub const TIOCSTI: u32 = 0x5412;
pub const TIOCLINUX: u32 = 0x541c;
pub const FIOSETOWN: u32 = 0x8901;
pub const SIOCSPGRP: u32 = 0x8902;
pub const F_SETOWN: u32 = 8;
pub const F_SETOWN_EX: u32 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilterOptions {
    pub arch: Arch,
    /// Landlock ABI in effect (0 when Landlock is skipped).
    pub landlock_abi: u32,
    /// Trap to the supervisor (false only when user notification is unavailable).
    pub notify: bool,
}

/// Build the filter program.
// @spec LNX-SC-001, LNX-SC-002, LNX-SC-003, LNX-SC-004, LNX-SC-005, LNX-SC-006, LNX-SC-007, LNX-SC-008, LNX-SC-009, LNX-SC-010, LNX-SC-011, LNX-SC-012, LNX-SC-013, LNX-SC-014
pub fn build(opts: &FilterOptions) -> Vec<SockFilter> {
    let _ = opts;
    todo!()
}
