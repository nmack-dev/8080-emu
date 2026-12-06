use crate::bus::{Bus, FlatBus};
use crate::cpu::Cpu;
use crate::disassembler::{Reg, RegPair};
use std::{fs, io, io::Write, path::Path};

const CPUDIAG_LOAD_ADDRESS: u16 = 0x0100;
const CPUDIAG_INSTRUCTION_LIMIT: usize = 100_000;
const CPM_WARM_BOOT_ADDRESS: u16 = 0x0000;
const CPM_BDOS_ADDRESS: u16 = 0x0005;

pub fn run_cpudiag() -> io::Result<()> {
    let cpudiag_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("artifacts")
        .join("cpudiag.bin");
    let cpudiag = fs::read(cpudiag_path)?;
    run_diagnostic(&cpudiag, io::stdout().lock())
}

fn run_diagnostic(cpudiag: &[u8], mut output: impl Write) -> io::Result<()> {
    let mut bus = FlatBus::new();
    bus.load(CPUDIAG_LOAD_ADDRESS, cpudiag);
    // Handle console output on the host, then let the CPU execute RET from BDOS.
    bus.write(CPM_BDOS_ADDRESS, 0xC9);

    let mut cpu = Cpu::new();
    cpu.set_pc(CPUDIAG_LOAD_ADDRESS);
    let mut passed = false;

    for _ in 0..CPUDIAG_INSTRUCTION_LIMIT {
        if cpu.get_pc() == CPM_BDOS_ADDRESS {
            match cpu.get_r(&Reg::C) {
                2 => output.write_all(&[cpu.get_r(&Reg::E)])?, // Console character
                9 => {
                    let address = cpu.get_rp16(&RegPair::DE);
                    let message = read_cpm_string(&mut bus, address)?;
                    output.write_all(&message)?;
                    passed |= message.ends_with(b" CPU IS OPERATIONAL");
                }
                function => {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        format!("unsupported CP/M BDOS function {function}"),
                    ));
                }
            }
        }

        cpu.step(&mut bus);
        if cpu.get_pc() == CPM_WARM_BOOT_ADDRESS {
            writeln!(output)?;
            return if passed {
                Ok(())
            } else {
                Err(io::Error::other("CPUDIAG did not report success"))
            };
        }
        if cpu.is_halted() {
            return Err(io::Error::other("CPUDIAG halted before returning to CP/M"));
        }
    }

    Err(io::Error::other("CPUDIAG exceeded its instruction limit"))
}

fn read_cpm_string(bus: &mut FlatBus, address: u16) -> io::Result<Vec<u8>> {
    let mut message = Vec::new();
    for offset in 0..=u16::MAX {
        let byte = bus.read(address.wrapping_add(offset));
        if byte == b'$' {
            return Ok(message);
        }
        message.push(byte);
    }

    Err(io::Error::other("CP/M BDOS string has no '$' terminator"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_cpudiag_reports_success_and_returns_to_cpm() {
        let mut output = Vec::new();

        run_diagnostic(include_bytes!("artifacts/cpudiag.bin"), &mut output).unwrap();

        assert!(output.ends_with(b" CPU IS OPERATIONAL\n"));
    }
}
