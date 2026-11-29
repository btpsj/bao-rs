#![no_std]
#![no_main]

use core::sync::atomic::Ordering::Relaxed;

use firmware::{
    peripherals::Peripherals,
    timer0::{Periodic, Timer0},
    uart::{Config, Uart},
    vexriscv,
};
use panic_halt as _;
use riscv::register::{
    mcause,
    medeleg::{self, Medeleg},
    mepc,
    mideleg::{self, Mideleg},
    mie, mscratch, mtval,
};
use riscv_rt::core_interrupt;

use preemp_switch::{CPU_HZ, print, print::UART, println};

use user_mode::{
    task::{CURRENT, Context, N_TASKS, TASKS},
    trap::restore_context,
};

#[allow(non_snake_case)]
#[unsafe(no_mangle)]
// The exception handler provided by riscv-rt
// https://docs.rs/riscv-rt/latest/riscv_rt/#exceptionhandler
fn ExceptionHandler(_trap_frame: &mut riscv_rt::TrapFrame) {
    let context = mscratch::read() as *const Context;
    println!(
        "\n{:?} mepc={:#010x} mtval={:#010x} mstatus={:#010x}",
        mcause::read(),
        mepc::read(),
        mtval::read(),
        unsafe { (*context).mstatus },
    );
    loop {}
}

#[core_interrupt(riscv::interrupt::Interrupt::MachineExternal)]
unsafe fn timer0_irq() {
    let mut p = unsafe { Peripherals::steal() };
    p.TIMER0.clear_ev_pending();

    let curr = CURRENT.load(Relaxed);
    let next = (curr + 1) % N_TASKS;
    CURRENT.store(next, Relaxed);
    unsafe {
        // print the priviledge of the current task
        // 0b00 [0] = User
        // 0b11 = [3] = Machine
        print!("[{}]", ({ TASKS[curr].context.mstatus } >> 11) & 3);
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

    unsafe {
        mideleg::write(Mideleg::from_bits(0));
        medeleg::write(Medeleg::from_bits(0));
    }

    println!("Hello world!");
    unsafe {
        for i in 0..N_TASKS {
            TASKS[i].seed();
        }
        // mscratch must hold &Context before restore_context()
        mscratch::write(&raw const TASKS[0].context as usize);
        restore_context();
    }
}
