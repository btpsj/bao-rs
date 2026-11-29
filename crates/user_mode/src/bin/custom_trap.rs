#![no_std]
#![no_main]

use core::{arch::global_asm, mem::offset_of, sync::atomic::Ordering::Relaxed};

use firmware::{
    peripherals::Peripherals,
    timer0::{Periodic, Timer0},
    uart::{Config, Uart},
    vexriscv,
};
use panic_halt as _;
use riscv::register::{mie, mscratch};
use riscv_rt::core_interrupt;

use preemp_switch::{CPU_HZ, print::UART, println};

use user_mode::task::{CURRENT, Context, N_TASKS, TASKS};

global_asm!(
    ".section .trap.start, \"ax\"",
    ".balign 4",
    ".global _start_trap",
    "_start_trap:",
    // Swap context into a0, task a0 into mscratch
    // a0 = &Context, mscratch = task's a0
    "csrrw a0, mscratch, a0", 
    // 2. Save everything.
    "sw sp, {sp}(a0)",
    "sw ra, {ra}(a0)",
    "sw s0, {s0}(a0)",
    "sw s1, {s1}(a0)",
    "sw s2, {s2}(a0)",
    "sw s3, {s3}(a0)",
    "sw s4, {s4}(a0)",
    "sw s5, {s5}(a0)",
    "sw s6, {s6}(a0)",
    "sw s7, {s7}(a0)",
    "sw s8, {s8}(a0)",
    "sw s9, {s9}(a0)",
    "sw s10, {s10}(a0)",
    "sw s11, {s11}(a0)",
    // temp registers
    "sw t0, {t0}(a0)",
    "sw t1, {t1}(a0)",
    "sw t2, {t2}(a0)",
    "sw t3, {t3}(a0)",
    "sw t4, {t4}(a0)",
    "sw t5, {t5}(a0)",
    "sw t6, {t6}(a0)",
    // arg registers
    "sw a1, {a1}(a0)",
    "sw a2, {a2}(a0)",
    "sw a3, {a3}(a0)",
    "sw a4, {a4}(a0)",
    "sw a5, {a5}(a0)",
    "sw a6, {a6}(a0)",
    "sw a7, {a7}(a0)",

    // CSRs
    "csrr t0, mepc",
    "sw t0, {mepc}(a0)",
    "csrr t0, mstatus",
    "sw t0, {mstatus}(a0)",

    // the task's a0
    "csrr t0, mscratch",
    "sw t0, {a0}(a0)",
    // mscratch = a0, the address of the context
    // Needs to be saved because a0 is a caller saved
    // register and need to save it somwhere else
    "csrw mscratch, a0",
    // from riscv-rt to reuse handler code
    "call _start_trap_rust",

    // 4. Restore whichever context mscratch points at now.
    ".global restore_context",
    "restore_context:",
    "csrr a0, mscratch",
    "lw t0, {mepc}(a0)",
    "csrw mepc, t0",
    "lw t0, {mstatus}(a0)",
    "csrw mstatus, t0",
    // registers
    "lw sp, {sp}(a0)",
    "lw ra, {ra}(a0)",
    "lw s0, {s0}(a0)",
    "lw s1, {s1}(a0)",
    "lw s2, {s2}(a0)",
    "lw s3, {s3}(a0)",
    "lw s4, {s4}(a0)",
    "lw s5, {s5}(a0)",
    "lw s6, {s6}(a0)",
    "lw s7, {s7}(a0)",
    "lw s8, {s8}(a0)",
    "lw s9, {s9}(a0)",
    "lw s10, {s10}(a0)",
    "lw s11, {s11}(a0)",
    // temp registers
    "lw t0, {t0}(a0)",
    "lw t1, {t1}(a0)",
    "lw t2, {t2}(a0)",
    "lw t3, {t3}(a0)",
    "lw t4, {t4}(a0)",
    "lw t5, {t5}(a0)",
    "lw t6, {t6}(a0)",
    // arg registers
    "lw a1, {a1}(a0)",
    "lw a2, {a2}(a0)",
    "lw a3, {a3}(a0)",
    "lw a4, {a4}(a0)",
    "lw a5, {a5}(a0)",
    "lw a6, {a6}(a0)",
    "lw a7, {a7}(a0)",
    "lw a0, {a0}(a0)",
    "mret",
    sp = const offset_of!(Context, sp),
    ra = const offset_of!(Context, trap_frame.ra),
    s0 = const offset_of!(Context, s0),
    s1 = const offset_of!(Context, s1),
    s2 = const offset_of!(Context, s2),
    s3 = const offset_of!(Context, s3),
    s4 = const offset_of!(Context, s4),
    s5 = const offset_of!(Context, s5),
    s6 = const offset_of!(Context, s6),
    s7 = const offset_of!(Context, s7),
    s8 = const offset_of!(Context, s8),
    s9 = const offset_of!(Context, s9),
    s10 = const offset_of!(Context, s10),
    s11 = const offset_of!(Context, s11),
    t0 = const offset_of!(Context, trap_frame.t0),
    t1 = const offset_of!(Context, trap_frame.t1),
    t2 = const offset_of!(Context, trap_frame.t2),
    t3 = const offset_of!(Context, trap_frame.t3),
    t4 = const offset_of!(Context, trap_frame.t4),
    t5 = const offset_of!(Context, trap_frame.t5),
    t6 = const offset_of!(Context, trap_frame.t6),
    a0 = const offset_of!(Context, trap_frame.a0),
    a1 = const offset_of!(Context, trap_frame.a1),
    a2 = const offset_of!(Context, trap_frame.a2),
    a3 = const offset_of!(Context, trap_frame.a3),
    a4 = const offset_of!(Context, trap_frame.a4),
    a5 = const offset_of!(Context, trap_frame.a5),
    a6 = const offset_of!(Context, trap_frame.a6),
    a7 = const offset_of!(Context, trap_frame.a7),
    mepc = const offset_of!(Context, mepc),
    mstatus = const offset_of!(Context, mstatus),
);

// from the global_asm!
unsafe extern "C" {
    unsafe fn restore_context() -> !;
}

#[core_interrupt(riscv::interrupt::Interrupt::MachineExternal)]
unsafe fn timer0_irq() {
    let mut p = unsafe { Peripherals::steal() };
    p.TIMER0.clear_ev_pending();

    let curr = CURRENT.load(Relaxed);
    let next = (curr + 1) % N_TASKS;
    CURRENT.store(next, Relaxed);
    unsafe {
        mscratch::write(&raw const TASKS[next].context as usize);
    }
}

/// Setup interrupts for TIMER0
///
/// 0. Enable TIMER0 interrupt registers
/// 1. Enable the TIMER0 interrupt line on VexRiscv
/// 2. Enable machine external interrupts with RISC-V mie register
/// ~~~3. Enable global registers for RISC-V~~~
/// DONT enable global interrupts just yet
fn timer_irq_setup(timer: &mut Timer0<Periodic>) {
    // boot1 leaves event pending so if we don't clear it
    // An interrupt fires immediately after enabling global interrupts
    timer.clear_ev_pending();

    // Enable TIMER0 interrupts
    timer.set_ev_enable(true);
    unsafe {
        // Machine interrupt mask is specific to the VexRiscv / bao1x-chip
        // this is used instead of the CLINT / PLIC which this core doesn't have
        let mut mim = vexriscv::mim::read();
        mim.set_timer0(true);
        vexriscv::mim::write(mim);

        // Machine Interrupts Enable
        mie::set_mext();
    }
}

#[riscv_rt::entry]
fn main() -> ! {
    let mut p = Peripherals::take().unwrap();
    let uart = Uart::new(
        p.UART2,
        &mut p.UDMA_CTRL,
        p.PB13,
        p.PB14,
        p.IFRAM0,
        &p.CGU,
        Config {
            baud: 1_000_000,
            ..Default::default()
        },
    );
    UART.init(uart);
    let mut timer = p.TIMER0.periodic(CPU_HZ);
    timer_irq_setup(&mut timer);

    println!("Hello world!");
    unsafe {
        for i in 0..N_TASKS {
            TASKS[i].seed();
        }
        mscratch::write(&raw const TASKS[0].context as usize);
        restore_context();
    }
}
