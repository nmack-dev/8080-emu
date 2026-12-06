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
    halted: bool,
    interrupts_enabled: bool,
    ei_delay: u8,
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

            flags: 0x02,
            halted: false,
            interrupts_enabled: false,
            ei_delay: 0,
        }
    }

    pub fn set_pc(&mut self, pc: u16) {
        self.pc = pc;
    }

    pub fn get_pc(&self) -> u16 {
        self.pc
    }

    pub fn is_halted(&self) -> bool {
        self.halted
    }

    #[allow(dead_code)] // Kept for a future interrupt controller / external CPU API.
    pub fn interrupts_enabled(&self) -> bool {
        self.interrupts_enabled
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

    fn get_f(&self, f: FlagID) -> bool {
        let loc_flags = Flags::from(self.flags);

        match f {
            FlagID::S => loc_flags.s,
            FlagID::Z => loc_flags.z,
            FlagID::AC => loc_flags.ac,
            FlagID::P => loc_flags.p,
            FlagID::CY => loc_flags.cy,
        }
    }

    pub fn get_s(&self) -> bool {
        self.get_f(FlagID::S)
    }
    pub fn get_z(&self) -> bool {
        self.get_f(FlagID::Z)
    }
    pub fn get_ac(&self) -> bool {
        self.get_f(FlagID::AC)
    }
    pub fn get_p(&self) -> bool {
        self.get_f(FlagID::P)
    }
    pub fn get_cy(&self) -> bool {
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
            Reg::M => unreachable!("memory register requires a bus"),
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
            Reg::M => unreachable!("memory register requires a bus"),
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
        let (lo, hi) = self.fetch2x8(bus);
        u16::from_le_bytes([lo, hi])
    }

    fn update_szp(&mut self, value: u8) {
        self.set_s(value & 0x80 != 0);
        self.set_z(value == 0);
        self.set_p(value.count_ones() & 1 == 0);
    }

    fn add_to_a(&mut self, value: u8, carry_in: bool) {
        let accumulator = self.a;
        let carry = carry_in as u16;
        let sum = accumulator as u16 + value as u16 + carry;
        let result = sum as u8;

        self.a = result;
        self.set_ac((accumulator & 0x0F) as u16 + (value & 0x0F) as u16 + carry > 0x0F);
        self.set_cy(sum > 0xFF);
        self.update_szp(result);
    }

    fn subtract_from_a(&mut self, value: u8, borrow_in: bool, store_result: bool) {
        let accumulator = self.a;
        let borrow = borrow_in as u16;
        let subtrahend = value as u16 + borrow;
        let result = accumulator
            .wrapping_sub(value)
            .wrapping_sub(borrow_in as u8);

        if store_result {
            self.a = result;
        }
        // On the 8080, subtraction sets AC when the low nibble needs no borrow.
        let low_subtrahend = (value & 0x0F) as u16 + borrow;
        self.set_ac((accumulator & 0x0F) as u16 >= low_subtrahend);
        self.set_cy((accumulator as u16) < subtrahend);
        self.update_szp(result);
    }

    fn set_logic_result(&mut self, result: u8, auxiliary_carry: bool) {
        self.a = result;
        self.set_ac(auxiliary_carry);
        self.set_cy(false);
        self.update_szp(result);
    }

    fn condition_met(&self, condition: u8) -> bool {
        match condition & 0x07 {
            0 => !self.get_z(),
            1 => self.get_z(),
            2 => !self.get_cy(),
            3 => self.get_cy(),
            4 => !self.get_p(),
            5 => self.get_p(),
            6 => !self.get_s(),
            7 => self.get_s(),
            _ => unreachable!(),
        }
    }

    fn read_r<B: Bus>(&mut self, bus: &mut B, reg: &Reg) -> u8 {
        if *reg == Reg::M {
            let address = self.get_rp16(&RegPair::HL);
            bus.read(address)
        } else {
            self.get_r(reg)
        }
    }

    fn write_r<B: Bus>(&mut self, bus: &mut B, reg: &Reg, value: u8) {
        if *reg == Reg::M {
            let address = self.get_rp16(&RegPair::HL);
            bus.write(address, value);
        } else {
            self.set_r(reg, value);
        }
    }

    fn push_word<B: Bus>(&mut self, bus: &mut B, value: u16) {
        let [lo, hi] = value.to_le_bytes();
        self.sp = self.sp.wrapping_sub(1);
        bus.write(self.sp, hi);
        self.sp = self.sp.wrapping_sub(1);
        bus.write(self.sp, lo);
    }

    fn pop_word<B: Bus>(&mut self, bus: &mut B) -> u16 {
        let lo = bus.read(self.sp);
        let hi = bus.read(self.sp.wrapping_add(1));
        self.sp = self.sp.wrapping_add(2);
        u16::from_le_bytes([lo, hi])
    }

    fn finish_instruction(&mut self) {
        if self.ei_delay > 0 {
            self.ei_delay -= 1;
            if self.ei_delay == 0 {
                self.interrupts_enabled = true;
            }
        }
    }

    pub fn step<B: Bus>(&mut self, bus: &mut B) -> u32 {
        if self.halted {
            return 0;
        }

        let op = self.fetch8(bus);
        let (opcode, operand_bytes) = disassemble_op(op);
        let cycles = match opcode {
            Opcode::NOP => 4,
            Opcode::LXI => {
                let (lo, hi) = self.fetch2x8(bus);
                self.set_rp8(&disassemble_rp(op), lo, hi);
                10
            }
            Opcode::STAX => {
                let pair = disassemble_rp(op);
                let address = match pair {
                    RegPair::BC | RegPair::DE => self.get_rp16(&pair),
                    _ => unreachable!("STAX only addresses through BC or DE"),
                };
                bus.write(address, self.a);
                7
            }
            Opcode::INX => {
                let pair = disassemble_rp(op);
                let value = self.get_rp16(&pair).wrapping_add(1);
                self.set_rp16(&pair, value);
                5
            }
            Opcode::INR => {
                let reg = disassemble_ddd(op);
                let old_value = self.read_r(bus, &reg);
                let value = old_value.wrapping_add(1);
                self.set_ac(old_value & 0x0F == 0x0F);
                self.update_szp(value);
                self.write_r(bus, &reg, value);
                if reg == Reg::M { 10 } else { 5 }
            }
            Opcode::DCR => {
                let reg = disassemble_ddd(op);
                let old_value = self.read_r(bus, &reg);
                let value = old_value.wrapping_sub(1);
                self.set_ac(old_value & 0x0F != 0);
                self.update_szp(value);
                self.write_r(bus, &reg, value);
                if reg == Reg::M { 10 } else { 5 }
            }
            Opcode::MVI => {
                let reg = disassemble_ddd(op);
                let value = self.fetch8(bus);
                self.write_r(bus, &reg, value);
                if reg == Reg::M { 10 } else { 7 }
            }
            Opcode::DAD => {
                let pair = disassemble_rp(op);
                let hl = self.get_rp16(&RegPair::HL);
                let value = self.get_rp16(&pair);
                let (result, carry) = hl.overflowing_add(value);
                self.set_rp16(&RegPair::HL, result);
                self.set_cy(carry);
                10
            }
            Opcode::LDAX => {
                let pair = disassemble_rp(op);
                let address = match pair {
                    RegPair::BC | RegPair::DE => self.get_rp16(&pair),
                    _ => unreachable!("LDAX only addresses through BC or DE"),
                };
                self.a = bus.read(address);
                7
            }
            Opcode::DCX => {
                let pair = disassemble_rp(op);
                let value = self.get_rp16(&pair).wrapping_sub(1);
                self.set_rp16(&pair, value);
                5
            }
            Opcode::RLC => {
                let accumulator = self.a;
                self.a = accumulator.rotate_left(1);
                self.set_cy(accumulator & 0x80 != 0);
                4
            }
            Opcode::RRC => {
                let accumulator = self.a;
                self.a = accumulator.rotate_right(1);
                self.set_cy(accumulator & 0x01 != 0);
                4
            }
            Opcode::RAL => {
                let accumulator = self.a;
                let carry_in = self.get_cy() as u8;
                self.a = (accumulator << 1) | carry_in;
                self.set_cy(accumulator & 0x80 != 0);
                4
            }
            Opcode::RAR => {
                let accumulator = self.a;
                let carry_in = self.get_cy() as u8;
                self.a = (accumulator >> 1) | (carry_in << 7);
                self.set_cy(accumulator & 0x01 != 0);
                4
            }
            Opcode::SHLD => {
                let address = self.fetch16(bus);
                let (lo, hi) = self.get_rp8(&RegPair::HL);
                bus.write(address, lo);
                bus.write(address.wrapping_add(1), hi);
                16
            }
            Opcode::DAA => {
                let accumulator = self.a;
                let old_carry = self.get_cy();
                let low_adjust = accumulator & 0x0F > 9 || self.get_ac();
                let high_adjust = accumulator > 0x99 || old_carry;
                let adjustment =
                    (if low_adjust { 0x06 } else { 0 }) | (if high_adjust { 0x60 } else { 0 });
                let (result, overflow) = accumulator.overflowing_add(adjustment);

                self.a = result;
                self.set_ac((accumulator & 0x0F) + (adjustment & 0x0F) > 0x0F);
                self.set_cy(high_adjust || overflow);
                self.update_szp(result);
                4
            }
            Opcode::LHLD => {
                let address = self.fetch16(bus);
                let lo = bus.read(address);
                let hi = bus.read(address.wrapping_add(1));
                self.set_rp8(&RegPair::HL, lo, hi);
                16
            }
            Opcode::STA => {
                let address = self.fetch16(bus);
                bus.write(address, self.a);
                13
            }
            Opcode::LDA => {
                let address = self.fetch16(bus);
                self.a = bus.read(address);
                13
            }
            Opcode::CMA => {
                self.a = !self.a;
                4
            }
            Opcode::STC => {
                self.set_cy(true);
                4
            }
            Opcode::CMC => {
                self.set_cy(!self.get_cy());
                4
            }
            Opcode::MOV => {
                let dst = disassemble_ddd(op);
                let src = disassemble_sss(op);
                let value = self.read_r(bus, &src);
                self.write_r(bus, &dst, value);
                if dst == Reg::M || src == Reg::M { 7 } else { 5 }
            }
            Opcode::HLT => {
                self.halted = true;
                7
            }
            Opcode::ADD
            | Opcode::ADI
            | Opcode::ADC
            | Opcode::ACI
            | Opcode::SUB
            | Opcode::SUI
            | Opcode::SBB
            | Opcode::SBI
            | Opcode::ANA
            | Opcode::ANI
            | Opcode::XRA
            | Opcode::XRI
            | Opcode::ORA
            | Opcode::ORI
            | Opcode::CMP
            | Opcode::CPI => {
                let (value, cycles) = if operand_bytes == 1 {
                    (self.fetch8(bus), 7)
                } else {
                    let src = disassemble_sss(op);
                    let cycles = if src == Reg::M { 7 } else { 4 };
                    (self.read_r(bus, &src), cycles)
                };
                match opcode {
                    Opcode::ADD | Opcode::ADI => self.add_to_a(value, false),
                    Opcode::ADC | Opcode::ACI => self.add_to_a(value, self.get_cy()),
                    Opcode::SUB | Opcode::SUI => self.subtract_from_a(value, false, true),
                    Opcode::SBB | Opcode::SBI => self.subtract_from_a(value, self.get_cy(), true),
                    Opcode::ANA | Opcode::ANI => {
                        // On the 8080, AC comes from bit 3 of either original operand.
                        let auxiliary_carry = (self.a | value) & 0x08 != 0;
                        self.set_logic_result(self.a & value, auxiliary_carry);
                    }
                    Opcode::XRA | Opcode::XRI => self.set_logic_result(self.a ^ value, false),
                    Opcode::ORA | Opcode::ORI => self.set_logic_result(self.a | value, false),
                    Opcode::CMP | Opcode::CPI => self.subtract_from_a(value, false, false),
                    _ => unreachable!(),
                }
                cycles
            }
            Opcode::RCC => {
                if self.condition_met((op >> 3) & 0x07) {
                    self.pc = self.pop_word(bus);
                    11
                } else {
                    5
                }
            }
            Opcode::POP => {
                let value = self.pop_word(bus);
                match disassemble_rp(op) {
                    // Stack opcodes encode PSW in place of SP.
                    RegPair::SP => {
                        let [flags, accumulator] = value.to_le_bytes();
                        self.a = accumulator;
                        self.flags = u8::from(Flags::from(flags));
                    }
                    pair => self.set_rp16(&pair, value),
                }
                10
            }
            Opcode::JCC => {
                let target = self.fetch16(bus);
                if self.condition_met((op >> 3) & 0x07) {
                    self.pc = target;
                }
                10
            }
            Opcode::JMP => {
                self.pc = self.fetch16(bus);
                10
            }
            Opcode::CCC => {
                let target = self.fetch16(bus);
                if self.condition_met((op >> 3) & 0x07) {
                    self.push_word(bus, self.pc);
                    self.pc = target;
                    17
                } else {
                    11
                }
            }
            Opcode::PUSH => {
                let value = match disassemble_rp(op) {
                    RegPair::SP => u16::from_le_bytes([self.flags, self.a]),
                    pair => self.get_rp16(&pair),
                };
                self.push_word(bus, value);
                11
            }
            Opcode::RST => {
                self.push_word(bus, self.pc);
                self.pc = (op & 0x38) as u16;
                11
            }
            Opcode::RET => {
                self.pc = self.pop_word(bus);
                10
            }
            Opcode::CALL => {
                let target = self.fetch16(bus);
                self.push_word(bus, self.pc);
                self.pc = target;
                17
            }
            Opcode::OUT | Opcode::IN => {
                let port = self.fetch8(bus);
                todo!("IN/OUT port I/O is not supported by Bus yet (port 0x{port:02X})")
            }
            Opcode::XTHL => {
                let stack_word = self.pop_word(bus);
                let hl = self.get_rp16(&RegPair::HL);
                self.push_word(bus, hl);
                self.set_rp16(&RegPair::HL, stack_word);
                18
            }
            Opcode::PCHL => {
                self.pc = self.get_rp16(&RegPair::HL);
                5
            }
            Opcode::XCHG => {
                let de = self.get_rp16(&RegPair::DE);
                let hl = self.get_rp16(&RegPair::HL);
                self.set_rp16(&RegPair::DE, hl);
                self.set_rp16(&RegPair::HL, de);
                4
            }
            Opcode::DI => {
                self.interrupts_enabled = false;
                self.ei_delay = 0;
                4
            }
            Opcode::SPHL => {
                self.sp = self.get_rp16(&RegPair::HL);
                5
            }
            Opcode::EI => {
                // 8080 enables interrupts only after the following instruction.
                self.ei_delay = 2;
                4
            }
        };

        self.finish_instruction();
        cycles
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
        assert!(!cpu.get_ac());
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

    #[test]
    fn add_sets_carry_auxiliary_carry_zero_and_parity() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x80]); // ADD B
        cpu.a = 0xFF;
        cpu.b = 0x01;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 4);
        assert_eq!(cpu.a, 0x00);
        assert_eq!(cpu.flags, 0x57); // Z, AC, P, CY, and reserved bit 1
    }

    #[test]
    fn adc_includes_carry_in_and_sets_auxiliary_carry() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x88]); // ADC B
        cpu.a = 0x0F;
        cpu.b = 0x00;
        cpu.set_cy(true);

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 4);
        assert_eq!(cpu.a, 0x10);
        assert!(cpu.get_ac());
        assert!(!cpu.get_cy());
    }

    #[test]
    fn sbb_uses_carry_as_borrow_and_sets_subtraction_flags() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x98]); // SBB B
        cpu.a = 0x00;
        cpu.b = 0x00;
        cpu.set_cy(true);

        cpu.step(&mut bus);

        assert_eq!(cpu.a, 0xFF);
        assert!(cpu.get_s());
        assert!(!cpu.get_ac());
        assert!(cpu.get_p());
        assert!(cpu.get_cy());
    }

    #[test]
    fn compare_updates_flags_without_changing_accumulator() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xB8]); // CMP B
        cpu.a = 0x80;
        cpu.b = 0x80;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 4);
        assert_eq!(cpu.a, 0x80);
        assert!(cpu.get_z());
        assert!(cpu.get_ac());
        assert!(cpu.get_p());
        assert!(!cpu.get_cy());
    }

    #[test]
    fn logical_and_uses_bit_three_of_either_operand_for_auxiliary_carry() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xA0, 0xE6, 0x0F, 0xE6, 0x07]); // ANA B; ANI 0F; ANI 07
        cpu.a = 0xF8;
        cpu.b = 0x07;
        cpu.set_cy(true);

        assert_eq!(cpu.step(&mut bus), 4);
        assert_eq!(cpu.a, 0x00);
        assert!(cpu.get_ac()); // Only the accumulator had bit 3 set.
        assert!(!cpu.get_cy());
        assert!(cpu.get_z());
        assert!(cpu.get_p());

        assert_eq!(cpu.step(&mut bus), 7);
        assert!(cpu.get_ac()); // Only the immediate value had bit 3 set.
        assert_eq!(cpu.step(&mut bus), 7);
        assert!(!cpu.get_ac()); // Neither operand had bit 3 set.
    }

    #[test]
    fn mvi_inr_and_dcr_support_memory_at_hl() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x36, 0x0F, 0x34, 0x35, 0x35]); // MVI M, 0F; INR M; DCR M twice
        cpu.set_rp16(&RegPair::HL, 0x2000);
        cpu.set_cy(true);

        assert_eq!(cpu.step(&mut bus), 10);
        assert_eq!(bus.read(0x2000), 0x0F);
        assert_eq!(cpu.step(&mut bus), 10);
        assert_eq!(bus.read(0x2000), 0x10);
        assert!(cpu.get_ac());
        assert!(cpu.get_cy()); // INR preserves carry
        assert_eq!(cpu.step(&mut bus), 10);
        assert_eq!(bus.read(0x2000), 0x0F);
        assert!(!cpu.get_ac());
        assert_eq!(cpu.step(&mut bus), 10);
        assert_eq!(bus.read(0x2000), 0x0E);
        assert!(cpu.get_ac());
        assert!(cpu.get_cy()); // DCR preserves carry too
    }

    #[test]
    fn daa_applies_both_decimal_adjustments_and_updates_flags() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x27]); // DAA
        cpu.a = 0x9B;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 4);
        assert_eq!(cpu.a, 0x01);
        assert!(cpu.get_ac());
        assert!(cpu.get_cy());
        assert!(!cpu.get_p());
    }

    #[test]
    fn ral_rotates_through_the_old_carry_and_sets_carry_from_bit_seven() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0x17]); // RAL
        cpu.a = 0x40;
        cpu.flags = 0x03; // CY set

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 4);
        assert_eq!(cpu.a, 0x81);
        assert!(!cpu.get_cy());
    }

    #[test]
    fn conditional_jump_fetches_target_and_branches_when_condition_is_true() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xCA, 0x34, 0x12]); // JZ 0x1234
        cpu.set_z(true);

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 10);
        assert_eq!(cpu.pc, 0x1234);
    }

    #[test]
    fn conditional_call_and_return_use_stack_and_take_correct_cycles() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xC4, 0x34, 0x12]); // CNZ 0x1234
        bus.load(0x1234, &[0xC0]); // RNZ
        cpu.sp = 0x2000;

        assert_eq!(cpu.step(&mut bus), 17);
        assert_eq!(cpu.pc, 0x1234);
        assert_eq!(cpu.sp, 0x1FFE);
        assert_eq!(bus.read(0x1FFE), 0x03);
        assert_eq!(cpu.step(&mut bus), 11);
        assert_eq!(cpu.pc, 0x0003);
        assert_eq!(cpu.sp, 0x2000);
    }

    #[test]
    fn not_taken_conditional_call_and_return_still_advance_correctly() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xC4, 0x34, 0x12, 0xC0]); // CNZ; RNZ
        cpu.sp = 0x2000;
        cpu.set_z(true);

        assert_eq!(cpu.step(&mut bus), 11);
        assert_eq!(cpu.pc, 0x0003);
        assert_eq!(cpu.sp, 0x2000);
        assert_eq!(cpu.step(&mut bus), 5);
        assert_eq!(cpu.pc, 0x0004);
        assert_eq!(cpu.sp, 0x2000);
    }

    #[test]
    fn call_and_return_push_and_pop_little_endian_return_address() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xCD, 0x34, 0x12]); // CALL 0x1234
        bus.load(0x1234, &[0xC9]); // RET
        cpu.sp = 0x2000;

        assert_eq!(cpu.step(&mut bus), 17);
        assert_eq!(cpu.pc, 0x1234);
        assert_eq!(cpu.sp, 0x1FFE);
        assert_eq!(bus.read(0x1FFE), 0x03);
        assert_eq!(bus.read(0x1FFF), 0x00);
        assert_eq!(cpu.step(&mut bus), 10);
        assert_eq!(cpu.pc, 0x0003);
        assert_eq!(cpu.sp, 0x2000);
    }

    #[test]
    fn pop_and_push_psw_preserve_accumulator_and_normalize_reserved_flag_bits() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xF1, 0xF5]); // POP PSW; PUSH PSW
        bus.load(0x1FFE, &[0xFD, 0xA5]); // Reserved bits 3 and 5 set, bit 1 clear
        cpu.sp = 0x1FFE;

        assert_eq!(cpu.step(&mut bus), 10);
        assert_eq!(cpu.a, 0xA5);
        assert_eq!(cpu.flags, 0xD7);
        assert_eq!(cpu.sp, 0x2000);
        assert_eq!(cpu.step(&mut bus), 11);
        assert_eq!(cpu.sp, 0x1FFE);
        assert_eq!(bus.read(0x1FFE), 0xD7);
        assert_eq!(bus.read(0x1FFF), 0xA5);
    }

    #[test]
    fn rst_pushes_return_address_and_jumps_to_restart_vector() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xEF]); // RST 5
        cpu.sp = 0x3000;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 11);
        assert_eq!(cpu.pc, 0x0028);
        assert_eq!(cpu.sp, 0x2FFE);
        assert_eq!(bus.read(0x2FFE), 0x01);
        assert_eq!(bus.read(0x2FFF), 0x00);
    }

    #[test]
    fn xthl_swaps_hl_with_stack_memory_across_address_wrap() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0100, &[0xE3]); // XTHL
        bus.load(0xFFFF, &[0x34]);
        bus.load(0x0000, &[0x12]);
        cpu.pc = 0x0100;
        cpu.sp = 0xFFFF;
        cpu.set_rp16(&RegPair::HL, 0xABCD);
        cpu.flags = 0xD7;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 18);
        assert_eq!(cpu.get_rp16(&RegPair::HL), 0x1234);
        assert_eq!(cpu.sp, 0xFFFF);
        assert_eq!(bus.read(0xFFFF), 0xCD);
        assert_eq!(bus.read(0x0000), 0xAB);
        assert_eq!(cpu.flags, 0xD7);
    }

    #[test]
    fn pchl_xchg_and_sphl_transfer_register_pairs() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xE9]); // PCHL
        cpu.set_rp16(&RegPair::HL, 0x1234);
        assert_eq!(cpu.step(&mut bus), 5);
        assert_eq!(cpu.pc, 0x1234);

        bus.load(0x0100, &[0xEB]); // XCHG
        cpu.pc = 0x0100;
        cpu.set_rp16(&RegPair::DE, 0x5678);
        cpu.set_rp16(&RegPair::HL, 0x9ABC);
        assert_eq!(cpu.step(&mut bus), 4);
        assert_eq!(cpu.get_rp16(&RegPair::DE), 0x9ABC);
        assert_eq!(cpu.get_rp16(&RegPair::HL), 0x5678);

        bus.load(0x0200, &[0xF9]); // SPHL
        cpu.pc = 0x0200;
        cpu.set_rp16(&RegPair::HL, 0xBEEF);
        assert_eq!(cpu.step(&mut bus), 5);
        assert_eq!(cpu.sp, 0xBEEF);
    }

    #[test]
    fn hlt_stops_execution_and_ei_is_delayed_until_the_next_instruction() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xFB, 0x00, 0xF3, 0x76]); // EI; NOP; DI; HLT

        assert_eq!(cpu.step(&mut bus), 4);
        assert!(!cpu.interrupts_enabled());
        assert_eq!(cpu.step(&mut bus), 4);
        assert!(cpu.interrupts_enabled());
        assert_eq!(cpu.step(&mut bus), 4);
        assert!(!cpu.interrupts_enabled());
        assert_eq!(cpu.step(&mut bus), 7);
        assert!(cpu.is_halted());
        assert_eq!(cpu.step(&mut bus), 0);
        assert_eq!(cpu.pc, 0x0004);
    }

    #[test]
    fn io_opcodes_are_explicitly_left_unimplemented_until_bus_has_ports() {
        let mut cpu = Cpu::new();
        let mut bus = FlatBus::new();
        bus.load(0x0000, &[0xDB, 0x01]); // IN 1

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cpu.step(&mut bus);
        }));

        assert!(result.is_err());
        assert_eq!(cpu.pc, 0x0002); // The port operand was fetched.
    }

    #[test]
    fn every_non_io_opcode_has_an_execution_path() {
        for opcode in 0_u8..=u8::MAX {
            if opcode == 0xD3 || opcode == 0xDB {
                continue; // OUT and IN deliberately remain TODOs.
            }

            let mut cpu = Cpu::new();
            let mut bus = FlatBus::new();
            bus.load(0x0000, &[opcode, 0x00, 0x00]);
            cpu.sp = 0x8000;

            let cycles = cpu.step(&mut bus);

            assert!(cycles > 0, "opcode 0x{opcode:02X} did not execute");
        }
    }
}
