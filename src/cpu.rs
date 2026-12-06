use crate::bus::Bus;
use crate::disassembler::{
    Opcode, Reg, RegPair, disassemble_ddd, disassemble_op, disassemble_rp, disassemble_sss,
};

struct Flags {
    pub s: bool,
    pub z: bool,
    pub ac: bool,
    pub p: bool,
    pub cy: bool,
}

#[derive(Debug, PartialEq)]
enum FlagID {
    S,
    Z,
    AC,
    P,
    CY,
}

pub struct Cpu {
    sp: u16,
    pc: u16,

    a: u8,
    b: u8,
    c: u8,
    d: u8,
    e: u8,
    h: u8,
    l: u8,

    flags: u8,
}

impl From<Flags> for u8 {
    fn from(f: Flags) -> u8 {
        (f.s as u8) << 7
            | (f.z  as u8) << 6
            | (f.ac as u8) << 4
            | (f.p  as u8) << 2
            | 0x02 // bit 1 is always 1
            | (f.cy as u8)
    }
}

impl From<u8> for Flags {
    fn from(b: u8) -> Self {
        Flags {
            s: b & 0x80 != 0,
            z: b & 0x40 != 0,
            ac: b & 0x10 != 0,
            p: b & 0x04 != 0,
            cy: b & 0x01 != 0,
        }
    }
}

impl Cpu {
    pub fn new() -> Self {
        Cpu {
            sp: 0x0000,
            pc: 0x0000,

            a: 0x00,
            b: 0x00,
            c: 0x00,
            d: 0x00,
            e: 0x00,
            h: 0x00,
            l: 0x00,

            flags: 0x00,
        }
    }

    pub fn set_pc(&mut self, pc: u16) {
        self.pc = pc;
    }

    fn set_f(&mut self, f: FlagID, val: bool) {
        let mut loc_flags = Flags::from(self.flags);

        match f {
            FlagID::S => loc_flags.s = val,
            FlagID::Z => loc_flags.z = val,
            FlagID::AC => loc_flags.ac = val,
            FlagID::P => loc_flags.p = val,
            FlagID::CY => loc_flags.cy = val,
        }

        self.flags = u8::from(loc_flags);
    }

    pub fn set_s(&mut self, val: bool) {
        self.set_f(FlagID::S, val)
    }
    pub fn set_z(&mut self, val: bool) {
        self.set_f(FlagID::Z, val)
    }
    pub fn set_ac(&mut self, val: bool) {
        self.set_f(FlagID::AC, val)
    }
    pub fn set_p(&mut self, val: bool) {
        self.set_f(FlagID::P, val)
    }
    pub fn set_cy(&mut self, val: bool) {
        self.set_f(FlagID::CY, val)
    }

    fn get_f(&mut self, f: FlagID) -> bool {
        let mut loc_flags = Flags::from(self.flags);

        match f {
            FlagID::S => loc_flags.s,
            FlagID::Z => loc_flags.z,
            FlagID::AC => loc_flags.ac,
            FlagID::P => loc_flags.p,
            FlagID::CY => loc_flags.cy,
        }
    }

    pub fn get_s(&mut self) -> bool {
        self.get_f(FlagID::S)
    }
    pub fn get_z(&mut self) -> bool {
        self.get_f(FlagID::Z)
    }
    pub fn get_ac(&mut self) -> bool {
        self.get_f(FlagID::AC)
    }
    pub fn get_p(&mut self) -> bool {
        self.get_f(FlagID::P)
    }
    pub fn get_cy(&mut self) -> bool {
        self.get_f(FlagID::CY)
    }

    pub fn set_r(&mut self, reg: &Reg, val: u8) {
        match reg {
            Reg::A => self.a = val,
            Reg::B => self.b = val,
            Reg::C => self.c = val,
            Reg::D => self.d = val,
            Reg::E => self.e = val,
            Reg::H => self.h = val,
            Reg::L => self.l = val,
            _ => assert!(false, "invalid register"),
        }
    }

    pub fn get_r(&self, reg: &Reg) -> u8 {
        match reg {
            Reg::A => self.a,
            Reg::B => self.b,
            Reg::C => self.c,
            Reg::D => self.d,
            Reg::E => self.e,
            Reg::H => self.h,
            Reg::L => self.l,
            _ => {
                assert!(false, "invalid register");
                self.a
            }
        }
    }

    pub fn set_rp8(&mut self, pair: &RegPair, lo: u8, hi: u8) {
        match pair {
            RegPair::BC => {
                self.b = hi;
                self.c = lo;
            }
            RegPair::DE => {
                self.d = hi;
                self.e = lo;
            }
            RegPair::HL => {
                self.h = hi;
                self.l = lo;
            }
            RegPair::SP => self.sp = ((hi as u16) << 8) | lo as u16,
        }
    }

    pub fn set_rp16(&mut self, pair: &RegPair, rp: u16) {
        self.set_rp8(pair, (rp & 0x00FF) as u8, (rp >> 8) as u8);
    }

    pub fn get_rp8(&mut self, pair: &RegPair) -> (u8, u8) {
        match pair {
            RegPair::BC => (self.c, self.b),
            RegPair::DE => (self.e, self.d),
            RegPair::HL => (self.l, self.h),
            RegPair::SP => {
                let lo = (self.sp & 0x00FF) as u8;
                let hi = (self.sp >> 8) as u8;
                (lo, hi)
            }
        }
    }

    pub fn get_rp16(&mut self, pair: &RegPair) -> u16 {
        let (lo, hi) = self.get_rp8(pair);
        u16::from_le_bytes([lo, hi])
    }

    pub fn fetch8<B: Bus>(&mut self, bus: &mut B) -> u8 {
        let v = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    pub fn fetch2x8<B: Bus>(&mut self, bus: &mut B) -> (u8, u8) {
        let lo = self.fetch8(bus);
        let hi = self.fetch8(bus);

        (lo, hi)
    }

    pub fn fetch16<B: Bus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.fetch8(bus) as u16;
        let hi = self.fetch8(bus) as u16;

        (hi << 8) | lo
    }

    pub fn step<B: Bus>(&mut self, bus: &mut B) -> u32 {
        let op = self.fetch8(bus);
        let (opcode, _) = disassemble_op(op);
        match opcode {
            Opcode::NOP => 4, // CYCLES
            Opcode::LXI => {
                let lo = self.fetch8(bus);
                let hi = self.fetch8(bus);
                self.set_rp8(&disassemble_rp(op), lo, hi);
                10 // CYCLES
            }
            Opcode::STAX => {
                let rp = disassemble_rp(op);

                match rp {
                    RegPair::BC | RegPair::DE => {
                        let (lo, hi) = self.get_rp8(&rp);
                        let addr = ((hi as u16) << 8) | lo as u16;
                        bus.write(addr, self.a);
                    }
                    _ => {
                        assert!(false, "invalid reg pair for STAX");
                    }
                }

                7 // CYCLES
            }
            Opcode::INX => {
                let rp = disassemble_rp(op);
                let (mut lo, mut hi) = self.get_rp8(&rp);
                let mut merge: u16 = ((hi as u16) << 8) | lo as u16;
                merge = merge.wrapping_add(1);
                lo = (merge & 0xFF) as u8;
                hi = (merge >> 8) as u8;
                self.set_rp8(&rp, lo, hi);
                5 // CYCLES
            }
            Opcode::INR => {
                let reg = disassemble_ddd(op);
                self.set_r(&reg, self.get_r(&reg).wrapping_add(1));
                // 10 CLOCK CYCLES IF MEMORY, 5 FOR REGISTER
                if reg == Reg::M { 10 } else { 5 } // CYCLES
            }
            Opcode::DCR => {
                let reg = disassemble_ddd(op);
                self.set_r(&reg, self.get_r(&reg).wrapping_sub(1));
                // 10 CLOCK CYCLES IF MEMORY, 5 FOR REGISTER
                if reg == Reg::M { 10 } else { 5 } // CYCLES
            }
            Opcode::MVI => {
                let reg = disassemble_ddd(op);
                let data = self.fetch8(bus);
                self.set_r(&reg, data);
                if reg == Reg::M { 10 } else { 7 } // CYCLES
            }
            Opcode::DAD => {
                let rp = disassemble_rp(op);
                let rp_val = self.get_rp16(&rp);
                let hl = self.get_rp16(&RegPair::HL);
                self.set_rp16(&RegPair::HL, hl.wrapping_add(rp_val));
                10 // CYCLES
            }
            Opcode::LDAX => {
                // sets reg A to the byte in memory at the 16 bit address
                let rp = disassemble_rp(op);
                let rp_val = self.get_rp16(&rp);
                self.set_r(&Reg::A, bus.read(rp_val));
                7 // CYLES
            }
            Opcode::DCX => {
                let rp = disassemble_rp(op);
                let rp_val = self.get_rp16(&rp);
                self.set_rp16(&rp, rp_val.wrapping_sub(1));
                5 // CYCLES
            }
            Opcode::RLC => {
                let a_val = self.get_r(&Reg::A);
                let a7 = a_val & 0x80 != 0;

                self.set_r(&Reg::A, a_val.rotate_left(1));
                self.set_cy(a7);

                4 // CYCLES
            }
            Opcode::RRC => {
                let a_val = self.get_r(&Reg::A);
                let a0 = a_val & 0x01 != 0;

                self.set_r(&Reg::A, a_val.rotate_right(1));
                self.set_cy(a0);

                4 // CYCLES
            }
            Opcode::RAL => {
                let a_val = self.get_r(&Reg::A).rotate_left(1);
                let a7 = a_val & 0x80 != 0;
                let old_cy = self.get_cy() as u8;

                self.set_r(&Reg::A, (a_val << 1) | old_cy);
                self.set_cy(a7);

                4 // CYCLES
            }
            Opcode::RAR => {
                let a_val = self.get_r(&Reg::A);
                let a0 = a_val & 0x01 != 0;
                let old_cy = self.get_cy() as u8;

                self.set_r(&Reg::A, (a_val >> 1) | (old_cy << 7));
                self.set_cy(a0);

                4 // CYCLES
            }
            Opcode::SHLD => {
                let rp = disassemble_op(op);
                let addr = self.fetch16(bus);
                let (lo, hi) = self.get_rp8(&RegPair::HL);

                bus.write(addr, lo);
                bus.write(addr.wrapping_add(1), hi);

                16 // CYCLES
            }
            Opcode::DAA => {
                let a = self.get_r(&Reg::A);

                if ((a & 0x07) > 9) | (self.get_ac() == true) {
                    self.set_r(&Reg::A, a.wrapping_add(6));
                }

                if (((a >> 3) & 0x0F) > 9) | (self.get_cy() == true) {
                    self.set_r(&Reg::A, a.wrapping_add(0x60));
                }

                4 // CYCLES
            }
            Opcode::LHLD => {
                let addr = self.fetch16(bus);
                let lo = bus.read(addr);
                let hi = bus.read(addr.wrapping_add(1));
                self.set_rp8(&RegPair::HL, lo, hi);

                16 // CYCLES
            }
            Opcode::STA => {
                let addr = self.fetch16(bus);
                bus.write(addr, self.a);

                13 // CYCLES
            }
            Opcode::LDA => {
                let addr = self.fetch16(bus);
                self.a = bus.read(addr);

                13 // CYCLES
            }
            Opcode::CMA => {
                self.a = !self.a;

                4 // CYCLES
            }
            Opcode::STC => {
                self.set_cy(true);

                4 // CYCLES
            }
            Opcode::CMC => {
                let carry = self.get_cy();
                self.set_cy(!carry);

                4 // CYCLES
            }
            Opcode::MOV => {
                let dst = disassemble_ddd(op);
                let src = disassemble_sss(op);
                let value = if src == Reg::M {
                    let addr = self.get_rp16(&RegPair::HL);
                    bus.read(addr)
                } else {
                    self.get_r(&src)
                };

                if dst == Reg::M {
                    let addr = self.get_rp16(&RegPair::HL);
                    bus.write(addr, value);
                } else {
                    self.set_r(&dst, value);
                }

                if dst == Reg::M || src == Reg::M {
                    7 // CYCLES
                } else {
                    5 // CYCLES
                }
            }
            _ => {
                assert!(false, "unimplemented instruction!");
                0 // CYCLES
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::FlatBus;

    #[test]
    fn nop_advances_pc_and_costs_4_cycles() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x00]);

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 4);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.a, 0x00);
    }

    #[test]
    fn lxi_b_loads_high_and_low_bytes_into_b_and_c() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x01, 0x34, 0x12]); // LXI B, 0x1234

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 10);
        assert_eq!(cpu.pc, 0x0003);
        assert_eq!(cpu.b, 0x12);
        assert_eq!(cpu.c, 0x34);
    }

    #[test]
    fn lxi_h_loads_high_and_low_bytes_into_h_and_l() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x21, 0x78, 0x56]); // LXI H, 0x5678

        cpu.step(&mut bus);

        assert_eq!(cpu.h, 0x56);
        assert_eq!(cpu.l, 0x78);
    }

    #[test]
    fn lxi_sp_sets_stack_pointer_directly() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x31, 0xCD, 0xAB]); // LXI SP, 0xABCD

        cpu.step(&mut bus);

        assert_eq!(cpu.sp, 0xABCD);
    }

    #[test]
    fn stax_b_writes_a_to_memory_at_bc() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x02]); // STAX B
        cpu.a = 0x42;
        cpu.set_rp8(&RegPair::BC, 0x34, 0x12); // BC = 0x1234

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 7);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(bus.read(0x1234), 0x42);
        assert_eq!(cpu.get_rp8(&RegPair::BC), (0x34, 0x12)); // BC unchanged
    }

    #[test]
    fn stax_d_writes_a_to_memory_at_de() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x12]); // STAX D
        cpu.a = 0x99;
        cpu.set_rp8(&RegPair::DE, 0x00, 0x20); // DE = 0x2000

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 7);
        assert_eq!(bus.read(0x2000), 0x99);
    }

    #[test]
    fn lhld_loads_l_and_h_from_consecutive_memory_addresses() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x2A, 0x34, 0x12]); // LHLD 0x1234
        bus.load(0x1234, &[0x5A, 0xA5]);
        cpu.set_rp16(&RegPair::HL, 0xFFFF);
        cpu.flags = 0xD7;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 16);
        assert_eq!(cpu.pc, 0x0003);
        assert_eq!(cpu.get_rp16(&RegPair::HL), 0xA55A);
        assert_eq!(cpu.flags, 0xD7); // LHLD does not affect flags
    }

    #[test]
    fn lhld_wraps_the_second_memory_read_at_the_end_of_address_space() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x1000, &[0x2A, 0xFF, 0xFF]); // LHLD 0xFFFF
        bus.load(0xFFFF, &[0x34]);
        bus.load(0x0000, &[0x12]);
        cpu.pc = 0x1000;

        cpu.step(&mut bus);

        assert_eq!(cpu.get_rp16(&RegPair::HL), 0x1234);
        assert_eq!(cpu.pc, 0x1003);
    }

    #[test]
    fn sta_writes_a_to_the_immediate_address() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x32, 0x34, 0x12]); // STA 0x1234
        cpu.a = 0xA5;
        cpu.flags = 0xD7;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 13);
        assert_eq!(cpu.pc, 0x0003);
        assert_eq!(bus.read(0x1234), 0xA5);
        assert_eq!(cpu.a, 0xA5);
        assert_eq!(cpu.flags, 0xD7); // STA does not affect flags
    }

    #[test]
    fn lda_loads_a_from_the_immediate_address_without_changing_flags() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x3A, 0x34, 0x12]); // LDA 0x1234
        bus.load(0x1234, &[0xA5]);
        cpu.a = 0x11;
        cpu.flags = 0xD7;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 13);
        assert_eq!(cpu.pc, 0x0003);
        assert_eq!(cpu.a, 0xA5);
        assert_eq!(cpu.flags, 0xD7); // LDA does not affect flags
    }

    #[test]
    fn cma_complements_accumulator_without_changing_flags() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x2F]); // CMA
        cpu.a = 0x5A;
        cpu.flags = 0xD7;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 4);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.a, 0xA5);
        assert_eq!(cpu.flags, 0xD7); // CMA does not affect flags
    }

    #[test]
    fn stc_sets_carry_without_changing_other_flags() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x37]); // STC
        cpu.flags = 0xD6;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 4);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.flags, 0xD7);
    }

    #[test]
    fn cmc_complements_only_the_carry_flag() {
        for (initial_flags, expected_flags) in [(0xD6, 0xD7), (0xD7, 0xD6)] {
            let mut cpu = Cpu::new();
            let mut bus = FlatBus::new();
            bus.load(0x0000, &[0x3F]); // CMC
            cpu.flags = initial_flags;

            let cycles = cpu.step(&mut bus);

            assert_eq!(cycles, 4);
            assert_eq!(cpu.pc, 0x0001);
            assert_eq!(cpu.flags, expected_flags);
        }
    }

    #[test]
    fn mov_register_to_register_copies_value_without_changing_flags() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x41]); // MOV B, C
        cpu.b = 0x12;
        cpu.c = 0xA5;
        cpu.flags = 0xD7;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 5);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.b, 0xA5);
        assert_eq!(cpu.c, 0xA5);
        assert_eq!(cpu.flags, 0xD7);
    }

    #[test]
    fn mov_from_memory_reads_the_byte_at_hl() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x7E]); // MOV A, M
        bus.load(0x1234, &[0x5A]);
        cpu.set_rp16(&RegPair::HL, 0x1234);
        cpu.flags = 0xD7;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 7);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.a, 0x5A);
        assert_eq!(cpu.get_rp16(&RegPair::HL), 0x1234);
        assert_eq!(cpu.flags, 0xD7);
    }

    #[test]
    fn mov_to_memory_writes_the_register_value_at_hl() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x77]); // MOV M, A
        bus.load(0x1234, &[0x00]);
        cpu.a = 0xC3;
        cpu.set_rp16(&RegPair::HL, 0x1234);
        cpu.flags = 0xD7;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 7);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(bus.read(0x1234), 0xC3);
        assert_eq!(cpu.a, 0xC3);
        assert_eq!(cpu.get_rp16(&RegPair::HL), 0x1234);
        assert_eq!(cpu.flags, 0xD7);
    }

    #[test]
    fn inx_b_increments_bc() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x03]); // INX B
        cpu.set_rp8(&RegPair::BC, 0xFF, 0x12); // BC = 0x12FF

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 5);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.get_rp8(&RegPair::BC), (0x00, 0x13)); // BC = 0x1300
    }

    #[test]
    fn inx_h_wraps_around_at_0xffff() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x23]); // INX H
        cpu.set_rp8(&RegPair::HL, 0xFF, 0xFF); // HL = 0xFFFF

        cpu.step(&mut bus);

        assert_eq!(cpu.get_rp8(&RegPair::HL), (0x00, 0x00));
    }

    #[test]
    fn register_pairs_round_trip_16_bit_values() {
        let mut cpu = Cpu::new();

        for (pair, value) in [
            (RegPair::BC, 0x1234),
            (RegPair::DE, 0x5678),
            (RegPair::HL, 0x9ABC),
            (RegPair::SP, 0xDEF0),
        ] {
            cpu.set_rp16(&pair, value);

            assert_eq!(cpu.get_rp16(&pair), value);
        }
    }

    #[test]
    fn mvi_c_loads_immediate_byte_and_advances_past_operand() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x0E, 0xA5, 0x00]); // MVI C, 0xA5; NOP

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 7);
        assert_eq!(cpu.pc, 0x0002);
        assert_eq!(cpu.c, 0xA5);
    }

    #[test]
    fn inr_b_wraps_to_zero_and_preserves_carry() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x04]); // INR B
        cpu.b = 0xFF;
        cpu.set_cy(true);

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 5);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.b, 0x00);
        assert!(cpu.get_cy());
    }

    #[test]
    fn dcr_c_wraps_to_ff_and_preserves_carry() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x0D]); // DCR C
        cpu.c = 0x00;
        cpu.set_cy(false);

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 5);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.c, 0xFF);
        assert!(!cpu.get_cy());
    }

    #[test]
    fn rlc_circularly_rotates_and_ignores_incoming_carry() {
        for (a, initial_flags, expected_a, expected_flags) in [
            (0x81, 0x92, 0x03, 0x93), // bit 7 wraps to bit 0; carry was clear
            (0x02, 0x47, 0x04, 0x46), // incoming carry is not rotated into bit 0
        ] {
            let mut cpu = Cpu::new();
            let mut bus = FlatBus::new();
            bus.load(0x0000, &[0x07]); // RLC
            cpu.a = a;
            cpu.flags = initial_flags;

            let cycles = cpu.step(&mut bus);

            assert_eq!(cycles, 4);
            assert_eq!(cpu.pc, 0x0001);
            assert_eq!(cpu.a, expected_a);
            assert_eq!(cpu.flags, expected_flags);
        }
    }

    #[test]
    fn rrc_circularly_rotates_and_ignores_incoming_carry() {
        for (a, initial_flags, expected_a, expected_flags) in [
            (0x81, 0x92, 0xC0, 0x93), // bit 0 wraps to bit 7; carry was clear
            (0x02, 0x47, 0x01, 0x46), // incoming carry is not rotated into bit 7
        ] {
            let mut cpu = Cpu::new();
            let mut bus = FlatBus::new();
            bus.load(0x0000, &[0x0F]); // RRC
            cpu.a = a;
            cpu.flags = initial_flags;

            let cycles = cpu.step(&mut bus);

            assert_eq!(cycles, 4);
            assert_eq!(cpu.pc, 0x0001);
            assert_eq!(cpu.a, expected_a);
            assert_eq!(cpu.flags, expected_flags);
        }
    }

    #[test]
    fn ldax_b_loads_a_from_address_in_bc() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x0A]); // LDAX B
        bus.load(0x1234, &[0xA5]);
        cpu.set_rp16(&RegPair::BC, 0x1234);

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 7);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.a, 0xA5);
        assert_eq!(cpu.get_rp16(&RegPair::BC), 0x1234);
    }

    #[test]
    fn ldax_d_loads_a_from_address_in_de() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x1A]); // LDAX D
        bus.load(0x5678, &[0x3C]);
        cpu.set_rp16(&RegPair::DE, 0x5678);

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 7);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.a, 0x3C);
    }

    #[test]
    fn dad_b_carries_from_low_byte_into_high_byte() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x09]); // DAD B
        cpu.set_rp16(&RegPair::HL, 0x12FF);
        cpu.set_rp16(&RegPair::BC, 0x0001);

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 10);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.get_rp16(&RegPair::HL), 0x1300);
    }

    #[test]
    fn dad_b_wraps_at_16_bits() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x09]); // DAD B
        cpu.set_rp16(&RegPair::HL, 0xFFFF);
        cpu.set_rp16(&RegPair::BC, 0x0001);

        cpu.step(&mut bus);

        assert_eq!(cpu.get_rp16(&RegPair::HL), 0x0000);
    }

    #[test]
    fn dcx_d_borrows_from_high_byte() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x1B]); // DCX D
        cpu.set_rp16(&RegPair::DE, 0x1200);

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 5);
        assert_eq!(cpu.pc, 0x0001);
        assert_eq!(cpu.get_rp16(&RegPair::DE), 0x11FF);
    }

    #[test]
    fn dcx_h_wraps_around_at_zero() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x2B]); // DCX H

        cpu.step(&mut bus);

        assert_eq!(cpu.get_rp16(&RegPair::HL), 0xFFFF);
    }

    #[test]
    fn lxi_fetches_little_endian_operand_across_address_wrap() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0xFFFE, &[0x21]); // LXI H, 0x1234
        bus.load(0xFFFF, &[0x34]);
        bus.load(0x0000, &[0x12]);
        cpu.pc = 0xFFFE;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 10);
        assert_eq!(cpu.get_rp16(&RegPair::HL), 0x1234);
        assert_eq!(cpu.pc, 0x0001);
    }
}
