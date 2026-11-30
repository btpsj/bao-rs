use core::{arch::asm, mem::offset_of, sync::atomic::AtomicUsize};

use riscv_rt::TrapFrame;

use preemp_switch::task::{STACK_SIZE, task_a, task_b, top_of_stack};

pub static CURRENT: AtomicUsize = AtomicUsize::new(0);
pub const N_TASKS: usize = 3;
pub static mut TASKS: [Task; N_TASKS] = [
    Task::new(0, Mode::Machine, task_a),
    Task::new(1, Mode::Machine, task_b),
    Task::new(2, Mode::User, task_user),
];

#[repr(C)]
pub struct Context {
    pub trap_frame: TrapFrame,
    pub sp: usize,
    pub mepc: usize,
    pub mstatus: usize,
    pub s0: usize,
    pub s1: usize,
    pub s2: usize,
    pub s3: usize,
    pub s4: usize,
    pub s5: usize,
    pub s6: usize,
    pub s7: usize,
    pub s8: usize,
    pub s9: usize,
    pub s10: usize,
    pub s11: usize,
}

// trap_frame must be the first member to be compatible with _start_trap_rust
const _: () = assert!(offset_of!(Context, trap_frame) == 0);

impl Context {
    pub const fn new() -> Self {
        Self {
            trap_frame: TrapFrame {
                ra: 0,
                t0: 0,
                t1: 0,
                t2: 0,
                t3: 0,
                t4: 0,
                t5: 0,
                t6: 0,
                a0: 0,
                a1: 0,
                a2: 0,
                a3: 0,
                a4: 0,
                a5: 0,
                a6: 0,
                a7: 0,
            },
            sp: 0,
            mepc: 0,
            mstatus: 0,
            s0: 0,
            s1: 0,
            s2: 0,
            s3: 0,
            s4: 0,
            s5: 0,
            s6: 0,
            s7: 0,
            s8: 0,
            s9: 0,
            s10: 0,
            s11: 0,
        }
    }
}

pub enum Status {
    Running,
    Dead,
}

pub enum Mode {
    Machine,
    User,
}

pub struct Task {
    _id: usize,
    stack: [u8; STACK_SIZE],
    mode: Mode,
    pub status: Status,
    pub entry: fn() -> !,
    pub context: Context,
}

impl Task {
    pub const fn new(_id: usize, mode: Mode, entry: fn() -> !) -> Self {
        Task {
            _id,
            stack: [0u8; _],
            mode,
            status: Status::Running,
            entry,
            context: Context::new(),
        }
    }

    // MPIE (bit 7 of mstatus)
    // Enable interrupts on mret
    const MPIE: usize = 1 << 7;
    // MPP (bit [12:11] of mstatus)
    // Machine Previous Priviledge, target priviledge after mret
    // 0b11 is machine mode
    const MPP_MACHINE: usize = 0b11 << 11;
    const MPP_USER: usize = 0b00 << 11;

    pub fn seed(&mut self) {
        self.context.sp = top_of_stack(&self.stack);
        self.context.mepc = self.entry as *const () as usize;
        match self.mode {
            Mode::Machine => self.context.mstatus = Self::MPIE | Self::MPP_MACHINE,
            Mode::User => self.context.mstatus = Self::MPIE | Self::MPP_USER,
        }
    }
}

pub fn task_imp() -> ! {
    unsafe {
        asm!("unimp", options(noreturn));
    }
}

pub const ECALL_PRINT: usize = 0;
pub const ECALL_SLEEP: usize = 1;

pub fn task_user() -> ! {
    let msg = "U";

    loop {
        print(msg);
        sleep();
    }
}

fn print(msg: &str) -> usize {
    let n: usize;
    unsafe {
        asm!(
            "ecall",
            in("a7") ECALL_PRINT,
            inlateout("a0") 0usize => n,
            in("a1") msg.as_ptr(),
            in("a2") msg.len(),
        );
    }
    n
}

fn sleep() {
    unsafe {
        asm!(
            "ecall",
            in("a7") ECALL_SLEEP,
            lateout("a0") _,
        );
    }
}
