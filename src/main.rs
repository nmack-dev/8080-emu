mod bus;
mod cpu;
mod cpu_test;
mod disassembler;

fn main() -> std::io::Result<()> {
    cpu_test::run_cpudiag()
}
