use crate::bus::FlatBus;
use crate::cpu::Cpu;
use std::{fs, io, path::Path};

const CPUDIAG_LOAD_ADDRESS: u16 = 0x0100;

pub fn run_cpudiag() -> io::Result<()> {
    let cpudiag_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("artifacts")
        .join("cpudiag.bin");
    let cpudiag = fs::read(cpudiag_path)?;

    let mut bus = FlatBus::new();
    bus.load(CPUDIAG_LOAD_ADDRESS, &cpudiag);

    let mut cpu = Cpu::new();
    cpu.set_pc(CPUDIAG_LOAD_ADDRESS);

    loop {
        cpu.step(&mut bus);
    }
}
